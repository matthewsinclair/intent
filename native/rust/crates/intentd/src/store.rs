//! The ONLY way a request handler reaches a project's data.
//!
//! **THIS MODULE EXISTS TO MAKE `AC-08.11`'s STRUCTURAL OBLIGATION HOLD BY
//! CONSTRUCTION RATHER THAN BY DISCIPLINE.** The row requires that no blocking
//! store call ever occupies an async worker thread, and the reason is precise:
//! per-connection tasks order operations WITHIN a connection, while the
//! starvation that defeats the client's deadline happens BETWEEN them. The
//! accept loop is itself a task on the same runtime, so N concurrent blocking
//! `rusqlite` calls on N workers leave the probe's connection sitting in the
//! kernel backlog until its deadline expires -- and the client then routes
//! in-process against a store this daemon owns, which is the exact failure the
//! routing rule exists to prevent.
//!
//! **SO THE `Facade` NEVER LEAVES THIS FILE.** It is owned by a plain
//! `std::thread` and reached only through [`ProjectHandle`], whose methods are
//! all `async` and none of which can block a worker: the send is asynchronous,
//! the wait is a `oneshot`, and the blocking work happens on a thread the
//! runtime does not schedule. A handler cannot reach a blocking handle because
//! it is never given a type that has one.
//!
//! **THE COMPILER IS THEREFORE THE WITNESS, WHICH IS WHAT THE ROW ASKED FOR.**
//! A latency test would have measured the machine rather than the code and
//! passed with every line of this discipline deleted. What holds here is that
//! `Facade` does not appear in any other module of this crate -- checked
//! mechanically by `tests/one_store_door.rs`, in the shape `dep_graph_guard.rs`
//! uses for D06, so the arrangement cannot be quietly undone by someone who
//! reasonably wanted a store handle where they were working.
//!
//! **A THREAD PER PROJECT RATHER THAN `spawn_blocking`, AND THE REASON IS
//! OWNERSHIP.** `Facade`'s mutating methods take `&mut self`, so the handle
//! cannot be shared across tasks under any design -- something has to own it
//! exclusively. A dedicated thread makes that ownership the thread's, which
//! also serialises every operation on one project without a lock anywhere:
//! requests queue in the channel and are served in order. `spawn_blocking`
//! would have needed a mutex around the facade to achieve the same thing, and
//! a mutex held across a blocking call is the shape this module exists to avoid.

use crate::daemon_log::{elogln, logln};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use intentsvcs::facade::{Facade, FacadeContext, Origin};
use intentsvcs::project::Project;
use intentsvcs::remedy::Remedy;
use intentsvcs::wire::{Event, Op, Response, ThreadSummary};
use tokio::sync::{broadcast, mpsc, oneshot};

/// How many requests may be queued for one project before callers wait.
///
/// **BOUNDED, SO A CLIENT CANNOT MAKE THE DAEMON BUY MEMORY ON ITS BEHALF.** An
/// unbounded queue turns a slow store into unbounded growth; a bounded one
/// turns it into backpressure, where the caller waits and the daemon stays the
/// size it was. The wait is asynchronous, so a full queue delays the requests
/// for THAT project and no others -- and never the accept loop.
const QUEUE_DEPTH: usize = 64;

/// One unit of work for a project's store thread.
///
/// **TWO ARMS BECAUSE THERE ARE TWO ORIGINS, AND CONFLATING THEM WOULD BREAK
/// THE ONE DISCRIMINATOR `AC-08.2` RESTS ON.** A client request is counted,
/// answered and attributable; a watcher-driven ingest has no client, nobody to
/// answer, and must NOT move [`ProjectHandle::dispatched`] -- that counter says
/// *how many ops a CLIENT routed here*, and a background ingest landing inside
/// a harness's before-and-after bracket would report `+2` for a single verb and
/// make the conformance test flake against a mechanism it does not know about.
///
/// **THE SEPARATION IS STRUCTURAL RATHER THAN A BRANCH.** The count lives in
/// [`ProjectHandle::call`], which is the client door; the watcher reaches
/// [`ProjectHandle::ingest`], which is a different door and cannot increment
/// anything. A `skip if this was internal` branch inside one shared path is
/// exactly where such an exemption goes quietly wrong.
enum Work {
  /// A client asked something and is waiting for the answer.
  Client {
    op: Op,
    reply: oneshot::Sender<Response>,
  },
  /// The watcher saw the project's tree change (`AC-08.5`).
  Ingest,
  /// The watcher needs to know what the store last recorded on disk, to answer
  /// a directory-granularity event by reconciling rather than by guessing.
  ///
  /// **A READ DOOR, AND IT GOES THROUGH THIS CHANNEL FOR THE SAME REASON EVERY
  /// OTHER READ DOES.** The index lives in the project's SQLite store, and
  /// `one_store_door.rs` exists to stop a second connection to it being opened
  /// somewhere convenient. The watcher owns its own thread, so waiting here
  /// costs this runtime nothing -- the same reasoning that makes
  /// [`ProjectHandle::ingest`]'s `blocking_send` correct.
  ///
  /// **LIKE [`Work::Ingest`] AND [`Work::Backup`] IT IS INTERNAL AND NOT A WIRE
  /// `Op`.** No client asks for it, and it must not move
  /// [`ProjectHandle::dispatched`], which counts what CLIENTS routed here.
  FileIndex {
    reply: oneshot::Sender<Vec<intentsvcs::sync::FileEntry>>,
  },
  /// A path under the INDEX scope moved, and the index should reconcile it
  /// (`AC-18.4`, dc's half of WP-18).
  ///
  /// **THIS IS THE SECOND STREAM AND IT CANNOT REACH CANON INGEST**, which is
  /// the whole point of vc's two-registration ruling (2026-09-12). The canon
  /// watcher keeps the registration its tests pin -- the root at depth one and
  /// `intent/` recursively -- and this one covers the gitignore-aware
  /// repository. Widening the CANON registration instead was measured at three
  /// of four full-suite runs red against none of four: a coalesced root event
  /// made the canon reconcile answer against a lagging `file_index`, publish,
  /// and ingest, and the ingest's own writes coalesced back to the root.
  ///
  /// **IT CARRIES NO REPLY, DELIBERATELY.** Nothing waits on it: the index is a
  /// read model for `intent search`, and a watcher thread blocking on a
  /// subtree's re-read would delay the next batch for this project to no end.
  IndexRefresh { under: Vec<std::path::PathBuf> },
  /// The backup sweep came round and this project should decide (`AC-08.8`).
  ///
  /// **IT IS *CONSIDER*, NOT *DO*, AND THE DIFFERENCE IS WHERE THE DECISION
  /// LIVES.** The sweeper knows only that some time has passed; whether a
  /// backup is due is a question about this project's configured period and
  /// the age of its newest good snapshot, and BOTH of those are readable only
  /// here. A sweeper that decided would have to open the store to find out,
  /// which is the second engine this whole module exists to prevent.
  ///
  /// **LIKE [`Work::Ingest`] IT IS AN INTERNAL DOOR AND NOT A WIRE `Op`.** No
  /// client asks for it, so putting it on the wire would publish a verb whose
  /// only caller is in this process -- and it must not move
  /// [`ProjectHandle::dispatched`], which counts what CLIENTS routed here.
  Backup,
}

/// A handle to one project's store.
///
/// Cloneable and shareable: it is a channel sender, not a database handle. That
/// difference is the whole design -- see the module note.
/// **NOT `Clone`, AND THE COUNTER IS WHY IT MUST NOT BE.** The handle is always
/// reached through an `Arc` -- the registry stores `Arc<ProjectHandle>` and hands
/// out clones of THAT -- so deriving `Clone` here was never used. It is removed
/// rather than left harmless: **a cloned handle would carry a fresh
/// [`ProjectHandle::dispatched`] while addressing the same store**, so one
/// project would have two independent counts and the registry would report
/// whichever copy it happened to hold. A discriminator that can be halved by an
/// `#[derive]` is not one.
#[derive(Debug)]
pub struct ProjectHandle {
  tx: mpsc::Sender<Work>,
  root: PathBuf,
  /// Ops this handle has dispatched to its store.
  ///
  /// **IT LIVES ON THE HANDLE AND IS INCREMENTED INSIDE [`ProjectHandle::call`],
  /// WHICH MAKES `counts dispatched ops and nothing else` STRUCTURAL RATHER THAN
  /// A RULE SOMEBODY FOLLOWS.** Counting in the connection handler would have
  /// needed a branch to skip liveness probes and the registry, and a branch is
  /// exactly where that exemption goes quietly wrong -- **if the probe
  /// incremented, every fallthrough would increment and the discriminator would
  /// be vacuous**, which is the defect the counter exists to catch, arriving
  /// through the mechanism built to avoid it.
  ///
  /// Nothing but a dispatched op reaches this line: probes are answered before
  /// dispatch, and `Op::Registry` never reaches a handle at all. See
  /// `intentsvcs::wire::UNCOUNTED`, which declares that set so the harness can
  /// form an expectation from it rather than from a list of its own.
  dispatched: std::sync::atomic::AtomicU64,
  /// Ingests this project's tree has driven (`AC-08.5`).
  ///
  /// **INCREMENTED WHERE THE WORK IS DONE, NOT WHERE IT IS REQUESTED, AND THAT
  /// IS THE OPPOSITE CHOICE FROM [`ProjectHandle::dispatched`].** The two
  /// counters answer different questions, so they are counted at different
  /// points on purpose. `dispatched` answers *did a client route here*, which
  /// is true the moment the request is sent and stays true if the store then
  /// fails. This one answers *how many times did the tree actually get
  /// re-read*, which is a claim about work performed -- and counting it at the
  /// send would make a full queue look like completed ingests.
  ingested: std::sync::Arc<std::sync::atomic::AtomicU64>,
  /// This project's identity, as `D20`'s events name it.
  ///
  /// **READ ONCE WHEN THE PROJECT OPENS, NEVER PER EVENT.** It comes off the
  /// project's config, which the store thread has already read to build its
  /// `FacadeContext` -- so asking again per event would be a second reader of
  /// one value, on the hot path, for a fact that cannot change while the handle
  /// lives.
  project_id: String,
  /// The live feed for this project (`AC-08.6`).
  ///
  /// **THE EVENT BUS SITS BESIDE THE STORE DOOR AND DOES NOT WIDEN IT.** This
  /// module's rule is that a `Facade` never leaves the file, and a
  /// `broadcast::Sender` is not one -- it reaches no store, blocks nothing, and
  /// is held here for the same reason `tx` is: **both the store thread and the
  /// watcher must publish, and a second home for the sender would be two feeds
  /// one subscriber could only be on one of.**
  events: broadcast::Sender<Event>,
}

impl ProjectHandle {
  /// Open a project and start the thread that owns its store.
  ///
  /// **THE OPEN HAPPENS ON THE STORE THREAD, NOT HERE.** `Facade::open` runs
  /// migrations and reads canon; doing it on the caller's task would block a
  /// worker for exactly as long as the thing this module exists to keep off
  /// them. So the thread is started first and reports back whether it got a
  /// facade, which also means the failure path returns a `Response` a client
  /// can be told rather than an error only a log would see.
  pub async fn open(
    root: PathBuf,
    events: broadcast::Sender<Event>,
  ) -> Result<ProjectHandle, Response> {
    let (tx, mut rx) = mpsc::channel::<Work>(QUEUE_DEPTH);
    let (ready_tx, ready_rx) = oneshot::channel::<Result<String, Response>>();
    let thread_root = root.clone();
    // **SHARED WITH THE STORE THREAD BECAUSE THAT IS WHERE THE WORK HAPPENS.**
    // The handle reports the count and the thread increments it, so the two
    // must be the same cell -- a counter on the handle alone could only be
    // incremented at the send, which is the meaning this one deliberately does
    // not have.
    let ingested = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let thread_ingested = std::sync::Arc::clone(&ingested);
    let thread_events = events.clone();
    // **CAPTURED HERE BECAUSE HERE IS INSIDE THE RUNTIME AND THE STORE THREAD
    // IS NOT.** `Handle::current()` panics off a runtime thread; this `async
    // fn` runs on one, so the handle is taken once and moved across. The store
    // thread uses it for exactly one thing: entering THIS process's runtime
    // while it blocks on a GraphQL execution (`Op::Graphql`), rather than
    // starting a second one.
    let runtime = tokio::runtime::Handle::current();

    std::thread::spawn(move || {
      // **THE ID IS LEARNED ON THIS THREAD AND KEPT HERE, RATHER THAN READ BACK
      // OFF THE HANDLE.** The handle does not exist yet -- it is built from what
      // this thread reports -- and reaching back for it per event would make the
      // publisher depend on the thing it is publishing to.
      //
      // **BOUND FROM THE MATCH RATHER THAN PRE-DECLARED EMPTY, AND THAT IS THE
      // POINT RATHER THAN TIDINESS.** It was `let mut thread_project_id =
      // String::new()` assigned in the `Ok` arm, and rustc reported the initial
      // value as never read -- correctly, since the other arm returns. **The
      // warning was cosmetic and the SHAPE was not**: an identity with an empty
      // default is the precise defect this daemon's events were found carrying,
      // where `""` stood in for *absent* and made two projects compare equal.
      // Binding it out of the match means the store thread cannot hold an empty
      // id even transiently, because there is no state in which it has one.
      let (mut facade, thread_project_id) = match open_facade(&thread_root) {
        Ok((facade, project_id)) => {
          if ready_tx.send(Ok(project_id.clone())).is_err() {
            // Nobody is waiting any more: the caller went away between the
            // spawn and the open. Drop the facade rather than serve a queue no
            // one will read.
            return;
          }
          (facade, project_id)
        }
        Err(refusal) => {
          let _ = ready_tx.send(Err(refusal));
          return;
        }
      };

      // **PER-PROJECT STATE FOR A PER-PROJECT REPORT, AND IT LIVES EXACTLY AS
      // LONG AS THE PROJECT DOES.** A project the daemon is not backing up is
      // reconsidered on every sweep and would otherwise say so on every sweep
      // -- 288 identical lines a day, which is how the one log line that
      // matters becomes unfindable.
      //
      // **ONE FLAG FOR BOTH REASONS, BECAUSE THEY CANNOT BOTH BE TRUE.**
      // `Disabled` is decided before `schedule` is read, so a project reaches
      // at most one of these arms and the flag means *I have already said why
      // this project is not being backed up*. That is also why its NAME had to
      // change: `said_it_cannot_be_scheduled` was accurate for the only case
      // that existed and would have been quietly wrong for the second. Saying it once per store thread is the
      // whole of what an operator needs, and the lifetime is right by
      // construction: a project reopened is a project reported about again.
      let mut said_why_it_is_not_backing_up = false;

      // **A PROJECT THAT OPENS CONSIDERS A BACKUP, WHICH IS WHAT MAKES A
      // RESTART HARMLESS** (`AC-08.8`). The sweep alone would leave a daemon
      // restarted at login up to one sweep behind on every project it holds,
      // and a machine rebooted more often than the sweep interval would never
      // reach one -- the same permanently-one-boot-away failure that
      // `backup::due` reading the STORE rather than a timer exists to remove,
      // arriving one layer out.
      //
      // **AFTER THE READY SIGNAL, DELIBERATELY**: the caller is already
      // unblocked, so a snapshot cannot delay the OPEN. It does sit in front of
      // the first queued op, which is a real cost and a small one -- a
      // `VACUUM INTO` on a project store, once per project per period, against
      // the alternative of a daemon that holds a project and has not backed it
      // up.
      consider_backup(
        &mut facade,
        &thread_root,
        &mut said_why_it_is_not_backing_up,
      );

      // **THE INDEX IS BUILT WHEN THE PROJECT OPENS, AND NOT IN ONE PIECE.**
      // The watcher names only what changes after it starts, so without this a
      // project opened over a quiet tree is indexed at the root and nowhere
      // below it. One survey names what is stale -- nothing, on a current
      // index -- and each stale directory is refreshed on its own, only while
      // no client op is waiting: a whole-scope refresh is one transaction, and
      // on a fresh clone every client would queue behind all of it.
      // Issue 0366.
      let mut unbuilt: VecDeque<Piece> = match facade.index_stale_roots() {
        Ok(roots) => {
          let mut pieces: VecDeque<Piece> = roots.into_iter().map(Piece::Under).collect();
          // **AN INDEX WITH NO BUILD ON RECORD ENDS WITH ONE PASS OVER THE
          // WHOLE TREE** (ST4ef9a52, WP 6baaa180). After the pieces it is a
          // stat pass that finds nothing, and its stamp is what records the
          // build: no other door claims one. Until it ends, a search answers
          // `built: false`, which is true.
          match facade.index_built_at() {
            Ok(Some(_)) => {}
            Ok(None) => pieces.push_back(Piece::Whole),
            Err(error) => elogln!(
              "warning: intentd: could not read whether the index of `{}` was ever built: {error}\n  remedy: a search may say that the index is not built. Run `intent index rebuild` to build it.",
              thread_root.display()
            ),
          }
          pieces
        }
        Err(error) => {
          elogln!(
            "warning: intentd: could not survey the index of `{}` when opening it: {error}\n  remedy: files nobody has edited since the daemon started may not be reaching `intent search`. Run `intent index rebuild` to catch it up.",
            thread_root.display()
          );
          VecDeque::new()
        }
      };

      while let Some(work) = next_work(&mut rx, &mut unbuilt, &mut facade) {
        match work {
          Work::Client { op, reply } => {
            let response = serve(&mut facade, op, &runtime);
            // A dropped receiver means the client disconnected mid-request.
            // The work is already done and there is nobody to tell, which is a
            // state rather than a fault.
            let _ = reply.send(response);
          }
          Work::Ingest => {
            ingest(&mut facade, &thread_root);
            // **`projectChanged` IS EMITTED HERE AND NOWHERE ELSE, BECAUSE HERE
            // IS THE ONLY PLACE THAT KNOWS THE RE-READ FINISHED.** The watcher
            // knows a file moved and emits `fileChanged` for it; only the store
            // thread knows the MODEL moved. Emitting this from the watcher
            // would tell subscribers the project changed before it had, and a
            // subscriber redrawing on that reads the state it already had.
            //
            // **A SEND WITH NO SUBSCRIBERS IS AN `Err` AND IS NOT A FAILURE.**
            // `broadcast::Sender::send` refuses when nobody is listening, which
            // is the ordinary case for a daemon nobody has subscribed to.
            let _ = thread_events.send(Event::ProjectChanged {
              project_id: thread_project_id.clone(),
            });
            // **AFTER THE WORK, AND AFTER IT EVEN WHEN IT FAILED.** The
            // question this answers is *how many times did the watcher make
            // this store re-read the tree*, which is what `AC-08.5`'s
            // debounce and scope claims are about -- and a failed ingest was
            // still a trigger that fired. Counting only successes would make
            // a self-triggering loop over unreadable files invisible.
            thread_ingested.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
          }
          Work::IndexRefresh { under } => {
            // **REPORTED, NEVER SWALLOWED** (`IN-AG-NO-SILENT-001`). A subtree
            // the index cannot re-read is a subtree whose source edits stop
            // reaching `intent search`, and silence there is indistinguishable
            // from nobody editing.
            //
            // **NO `projectChanged`, AND THAT IS A CHOICE RATHER THAN AN
            // OMISSION.** `D20` has exactly two events and the index is not a
            // third; emitting `projectChanged` here would wake every subscriber
            // on every source edit in the repository, which is a behaviour
            // change well past what this package was asked for. Reported to vc
            // as a question rather than decided here.
            refresh_index(&mut facade, Some(&under));
          }
          Work::FileIndex { reply } => {
            // **AN UNREADABLE INDEX ANSWERS EMPTY RATHER THAN REFUSING, AND
            // THAT IS THE SAFE DIRECTION HERE.** Empty means the reconciler
            // treats every in-scope file as changed, so the watcher publishes
            // and ingests -- noisy, and correct. The opposite default would
            // silently stop delivering real external edits, which is the
            // failure nobody notices.
            let _ = reply.send(facade.store().file_index().unwrap_or_default());
          }
          Work::Backup => {
            consider_backup(
              &mut facade,
              &thread_root,
              &mut said_why_it_is_not_backing_up,
            );
          }
        }
        // **DRAINED AFTER EVERY UNIT OF WORK** (issue 0624): this facade lives
        // as long as the daemon, and an ingest lands views like any write, so
        // what it landed is taken here or it grows until the daemon stops.
        // `Op::Set` has already answered with its own.
        facade.take_landed();
      }
    });

    match ready_rx.await {
      Ok(Ok(project_id)) => Ok(ProjectHandle {
        tx,
        root,
        dispatched: std::sync::atomic::AtomicU64::new(0),
        ingested,
        project_id,
        events,
      }),
      Ok(Err(refusal)) => Err(refusal),
      // The thread ended without answering: it panicked. Report it as a
      // refusal rather than letting the caller wait on a channel nothing will
      // ever write to.
      Err(_) => Err(Response::error(
        format!(
          "the store thread for `{}` stopped before it could open the project",
          root.display()
        ),
        "this is a fault in intentd rather than in the project. Restart the daemon; if it recurs, the daemon's log names the panic.",
      )),
    }
  }

  /// How many ops have been dispatched to this store.
  pub fn dispatched(&self) -> u64 {
    self.dispatched.load(std::sync::atomic::Ordering::Relaxed)
  }

  /// How many times this project's tree has been re-read after a change.
  pub fn ingested(&self) -> u64 {
    self.ingested.load(std::sync::atomic::Ordering::Relaxed)
  }

  /// This project's identity, as `D20`'s events name it.
  pub fn project_id(&self) -> &str {
    &self.project_id
  }

  /// A live feed of this project's changes (`AC-08.6`).
  ///
  /// **A `broadcast` RECEIVER, SO EVERY SUBSCRIBER SEES EVERY EVENT.** An mpsc
  /// fan-out would give each event to exactly one of them, which is the
  /// opposite of what a subscription is -- and the failure would be invisible
  /// with one subscriber and silently wrong with two.
  pub fn subscribe(&self) -> broadcast::Receiver<Event> {
    self.events.subscribe()
  }

  /// Publish one event to this project's subscribers.
  ///
  /// **THE WATCHER PUBLISHES THROUGH THE HANDLE RATHER THAN HOLDING ITS OWN
  /// SENDER**, so there is one feed per project and not one per publisher. A
  /// watcher with its own channel would deliver `fileChanged` to subscribers of
  /// a different channel from the one carrying `projectChanged`, and each half
  /// would look correct in isolation.
  ///
  /// The `Err` case is *nobody is subscribed*, which is the ordinary state of a
  /// daemon nobody has asked for a feed, so callers discard it deliberately
  /// rather than by omission.
  pub fn publish(&self, event: Event) -> Result<usize, broadcast::error::SendError<Event>> {
    self.events.send(event)
  }

  /// Ask the store, without occupying a worker while it answers.
  pub async fn call(&self, op: Op) -> Response {
    // Counted BEFORE the send, so a request the store never answers still
    // registers as having been dispatched: the harness's question is whether
    // the CLIENT routed, and a store that then failed does not un-route it.
    self
      .dispatched
      .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (reply_tx, reply_rx) = oneshot::channel();
    if self
      .tx
      .send(Work::Client {
        op,
        reply: reply_tx,
      })
      .await
      .is_err()
    {
      return Response::error(
        format!(
          "the store for `{}` is no longer running",
          self.root.display()
        ),
        "the project's store thread has ended, which it does only on a panic. Restart the daemon.",
      );
    }
    match reply_rx.await {
      Ok(response) => response,
      Err(_) => Response::error(
        format!(
          "the store for `{}` stopped while serving this request",
          self.root.display()
        ),
        "the request was accepted and the store thread ended before answering. Restart the daemon; the log names the panic.",
      ),
    }
  }

  /// Ask the store to re-read the project from disk (`AC-08.5`).
  ///
  /// **SYNCHRONOUS, BECAUSE ITS ONLY CALLER IS NOT ON THE RUNTIME.** The
  /// debouncer owns its own thread, so `blocking_send` is correct here for the
  /// same reason blocking is correct on the store thread and would be a defect
  /// anywhere else in this crate: neither is a runtime worker.
  ///
  /// **IT DOES NOT TOUCH [`ProjectHandle::dispatched`], AND THAT IS THE POINT
  /// OF ITS BEING A SEPARATE DOOR.** See [`Work`].
  ///
  /// **BLOCKING RATHER THAN DROPPING WHEN THE QUEUE IS FULL.** A duplicate
  /// ingest costs a scan and writes nothing, because the sync is driven by
  /// content hashes; a DROPPED one leaves the store behind the disk until
  /// somebody happens to edit again. The wait delays the next batch for this
  /// project and nothing else.
  /// **THE REFUSAL IS A `Response`, NOT A `String`** (`IN-RS-CODE-004`, caught
  /// by the pre-commit critic). It is the same shape every other fallible entry
  /// in this crate returns, so the message and the remedy stay two fields
  /// rather than one string a caller has to take apart to report.
  /// Ask the store thread to reconcile the index under every path of one batch,
  /// in one refresh.
  ///
  /// **`blocking_send` FOR THE SAME REASON [`ProjectHandle::ingest`] USES IT**:
  /// the caller is the debouncer's own thread, so waiting here delays the next
  /// batch for this project and nothing else, and a dropped refresh leaves the
  /// index behind the disk until somebody happens to edit again.
  pub fn index_refresh(&self, under: Vec<std::path::PathBuf>) -> Result<(), Response> {
    self
      .tx
      .blocking_send(Work::IndexRefresh { under })
      .map_err(|_| {
        Response::error(
          "the project's store thread has stopped, so the index cannot be refreshed",
          "source edits will not reach `intent search` for this project. Restart the daemon, and run `intent index rebuild` to catch the index up.",
        )
      })
  }

  pub fn ingest(&self) -> Result<(), Response> {
    self.tx.blocking_send(Work::Ingest).map_err(|_| {
      Response::error(
        format!(
          "the store for `{}` is no longer running, so external edits are not being ingested",
          self.root.display()
        ),
        "the project's store thread has ended, which it does only on a panic. Restart the daemon.",
      )
    })
  }

  /// What the store last recorded for each file it has read.
  ///
  /// **SYNCHRONOUS, AND ONLY THE WATCHER'S THREAD MAY CALL IT** -- see
  /// [`Work::FileIndex`]. A store thread that has ended answers empty, which
  /// makes the reconciler treat everything as changed: the daemon is already
  /// broken at that point, and the direction that publishes too much is the
  /// one that does not hide external edits.
  pub fn file_index(&self) -> Vec<intentsvcs::sync::FileEntry> {
    let (reply, wait) = oneshot::channel();
    if self.tx.blocking_send(Work::FileIndex { reply }).is_err() {
      return Vec::new();
    }
    wait.blocking_recv().unwrap_or_default()
  }

  /// Ask this project whether a scheduled backup is due, and take one if it is.
  ///
  /// **`async` WHERE [`ProjectHandle::ingest`] IS BLOCKING, AND THE SPLIT IS
  /// ABOUT THE CALLER RATHER THAN THE WORK.** The watcher owns its own thread,
  /// so blocking there costs nothing this runtime cares about; the backup sweep
  /// is a tokio task, and a `blocking_send` from one would park a runtime worker
  /// on a full queue -- the exact defect this module's whole arrangement exists
  /// to avoid, arrived at through the mechanism added to be careful.
  ///
  /// **IT DOES NOT WAIT FOR THE OUTCOME AND HAS NOTHING TO RETURN.** There is
  /// nobody to answer: the sweep is a timer. The store thread reports what
  /// happened where a daemon reports things, and what an OPERATOR meets is
  /// `intent doctor`, which reads the same rows the backup wrote.
  ///
  /// **A CLOSED CHANNEL IS SILENT HERE, DELIBERATELY, AND IT IS NOT A SWALLOWED
  /// ERROR.** A store thread ends only on a panic, which has already printed;
  /// the sweep re-sends every five minutes, so a second message per project per
  /// sweep would turn one panic into a permanent stream. The state is reported
  /// where it is actionable -- the project stops being backed up, and `doctor`
  /// says the store is stale.
  pub async fn consider_backup(&self) {
    let _ = self.tx.send(Work::Backup).await;
  }
}

/// Re-read the project from disk, on the store thread.
///
/// **THE SAME ENGINE `intent sync --to-store` RUNS, WHICH IS D32 APPLIED TO A
/// TRIGGER NOBODY TYPED.** A daemon with its own ingest path would be a second
/// sync engine in the literal sense the design warns about -- not two processes
/// racing, but two implementations that agree today.
///
/// **BUT NOT THE RESTORE** (issue `0216`). `sync --to-store` is the declared
/// destructive direction; this pass was never declared anything, and running
/// the restore here reverted a peer's landed write whenever its canon file had
/// not caught up. `ingest_from_disk` takes the disk only where it says
/// something the store did not write.
///
/// **A FAILURE IS PRINTED BECAUSE THERE IS NOBODY TO RETURN IT TO, AND SILENCE
/// IS THE ONE THING IT MUST NOT BE** (`IN-AG-NO-SILENT-001`). An ingest that
/// failed quietly leaves a daemon that looks healthy and a store that is
/// behind the disk, and the operator's first symptom is a stale answer to an
/// unrelated question. `AC-08.4` names where daemon logs live; until that
/// lands this is stderr, which is where `intent daemon run` puts it in front
/// of whoever started it.
/// The store thread's next piece of work, building the index between client
/// ops while any of it is unbuilt.
///
/// **A WAITING OP ALWAYS GOES FIRST**, so a client queues behind one
/// directory's refresh at most, never behind the whole build. With nothing
/// unbuilt it blocks in [`block_on`] until work arrives, which is correct HERE
/// and would be a defect anywhere else in this crate: this is not a runtime
/// worker, it is a thread whose entire job is to block.
fn next_work(
  rx: &mut mpsc::Receiver<Work>,
  unbuilt: &mut VecDeque<Piece>,
  facade: &mut Facade,
) -> Option<Work> {
  loop {
    if unbuilt.is_empty() {
      return block_on(rx.recv());
    }
    match rx.try_recv() {
      Ok(work) => return Some(work),
      Err(mpsc::error::TryRecvError::Disconnected) => return None,
      Err(mpsc::error::TryRecvError::Empty) => match unbuilt.pop_front() {
        Some(Piece::Under(under)) => refresh_index(facade, Some(std::slice::from_ref(&under))),
        Some(Piece::Whole) => refresh_index(facade, None),
        None => {}
      },
    }
  }
}

/// One piece of the index build that a daemon runs when it opens a project
/// (issue 0366).
enum Piece {
  /// A directory that the survey at open named as stale.
  Under(PathBuf),
  /// The whole tree, after the pieces, for an index with no build on record
  /// (ST4ef9a52, WP 6baaa180).
  Whole,
}

/// Drive `future` to completion on THIS thread, parked on the standard
/// library's thread parker between polls.
///
/// **NOT tokio's `block_on`, AND THE PARKER IS THE REASON.** tokio's parker
/// waits on a pthread condition variable, and an idle store thread was seen
/// returning from that wait with nothing to wake it, over and over, holding a
/// core. `std::thread::park` does not wait on that condition variable. Every
/// future driven here is woken by a tokio channel or completes without
/// waiting, so a waker that unparks this thread is the whole executor.
// Issue 0354.
fn block_on<F: std::future::Future>(future: F) -> F::Output {
  let waker = std::task::Waker::from(std::sync::Arc::new(ThreadWaker(std::thread::current())));
  let mut cx = std::task::Context::from_waker(&waker);
  let mut future = std::pin::pin!(future);
  loop {
    if let std::task::Poll::Ready(output) = std::future::Future::poll(future.as_mut(), &mut cx) {
      return output;
    }
    std::thread::park();
  }
}

/// Wakes the thread parked in [`block_on`].
struct ThreadWaker(std::thread::Thread);

impl std::task::Wake for ThreadWaker {
  fn wake(self: std::sync::Arc<Self>) {
    self.0.unpark();
  }

  fn wake_by_ref(self: &std::sync::Arc<Self>) {
    self.0.unpark();
  }
}

/// Reconcile the index under the paths one piece of work named, reporting a
/// failure rather than swallowing it.
///
/// **REPORTED, NEVER SWALLOWED** (`IN-AG-NO-SILENT-001`). A subtree the index
/// cannot re-read is a subtree whose files stop reaching `intent search`, and
/// silence there is indistinguishable from nobody editing.
///
/// A watch batch names its paths, and each piece of the build at open names
/// one directory. `None` is the whole tree, which only the last piece of the
/// build at open asks for, and only for an index with no build on record.
fn refresh_index(facade: &mut Facade, under: Option<&[PathBuf]>) {
  let named = || -> String {
    match under {
      Some(under) => {
        let named: Vec<String> = under.iter().map(|p| p.display().to_string()).collect();
        format!("under `{}`", named.join("`, `"))
      }
      None => "of the whole tree".to_string(),
    }
  };
  match facade.index_refresh(under) {
    // A repair is a fault that happened, so it is logged even though the
    // refresh succeeded.
    Ok(refreshed) => {
      if let Some(repair) = refreshed.repaired {
        elogln!(
          "note: intentd: refreshing the index {}: {}",
          named(),
          repair.sentence()
        );
      }
    }
    Err(error) => elogln!(
      "warning: intentd: could not refresh the index {}: {error}\n  remedy: files there may not be reaching `intent search`. Run `intent index rebuild` to catch it up.",
      named()
    ),
  }
}

fn ingest(facade: &mut Facade, root: &Path) {
  if let Err(e) = facade.ingest_from_disk(&intentsvcs::sync::Scope::All) {
    elogln!(
      "warning: intentd: ingesting `{}` after an external edit failed: {}",
      root.display(),
      e.render()
    );
  }
}

/// Take a scheduled backup if this project is due one, on the store thread.
///
/// **THE SAME CALL `intent backup` MAKES, WHICH IS D32 APPLIED TO A SECOND
/// TRIGGER NOBODY TYPED** -- the argument [`ingest`] above makes for sync,
/// made for backups, which is `AC-08.8`. The retention policy, the period and
/// the never-taken rule all live in `intentsvcs::backup`; this file holds none
/// of them and must not, or the scheduled path and the typed path become two
/// implementations that agree today.
///
/// **THE OUTCOME IS PRINTED BECAUSE THERE IS NOBODY TO RETURN IT TO**
/// (`IN-AG-NO-SILENT-001`). A success is one line a day on a daily schedule and
/// it is worth having: the alternative is a daemon that says nothing whether it
/// is working or not.
///
/// **AND A FAILURE IS ALREADY RECORDED IN THE STORE BEFORE THIS PRINTS IT.**
/// `backup::take` writes the failed attempt with its reason, so what an
/// operator meets is `intent doctor` reading those rows -- the log line is the
/// convenience and the row is the record. That ordering is the criterion's
/// *never only in a log nobody reads*, and it is the reason this function can
/// print without that being the whole of its reporting.
fn consider_backup(facade: &mut Facade, root: &Path, said_why_it_is_not_backing_up: &mut bool) {
  // **`if_due` IS THE COMPOSITION, SO THE DAEMON HOLDS NONE OF IT** (ST0080).
  // Until `intent explore` became a second door, this function called `due`
  // and then `cycle` itself; two doors composing the same pair is two
  // implementations that agree today.
  let outcome = intentsvcs::backup::if_due(facade.project(), facade.store(), || {});
  // A backup that keeps failing must not also stop the index check that
  // rides the same sweep.
  let check_index = matches!(outcome, Ok(intentsvcs::backup::Ran::Took(_)) | Err(_));
  say_backup(root, outcome, said_why_it_is_not_backing_up);
  if check_index {
    check_prose_index(facade, root);
  }
}

/// What the daemon says about one project's scheduled backup, open or not
/// (issue I53c0c22): the one renderer of an [`intentsvcs::backup::Ran`], so a
/// project says the same thing whether the daemon holds it open or the sweep
/// reached it through its listing.
///
/// **THE OUTCOME IS PRINTED BECAUSE THERE IS NOBODY TO RETURN IT TO**
/// (`IN-AG-NO-SILENT-001`). A success is one line a day on a daily schedule.
/// `told` holds whether this project's standing reason for taking none has
/// been said, so it is said once a run and not once a sweep.
pub(crate) fn say_backup(
  root: &Path,
  outcome: Result<intentsvcs::backup::Ran, intentsvcs::backup::BackupError>,
  told: &mut bool,
) {
  match outcome {
    Ok(intentsvcs::backup::Ran::Took(ran)) => {
      logln!(
        "intentd: backed up `{}` to {}{}",
        root.display(),
        intentsvcs::project::relative(root, &ran.written),
        match ran.removed.len() {
          0 => String::new(),
          n => format!(" ({n} expired snapshot(s) removed)"),
        }
      );
    }
    Ok(intentsvcs::backup::Ran::NotYet) => {}
    // **ANNOUNCED, NOT SILENT, THOUGH IT IS NOT AN ERROR.** The operator asked
    // for this, so there is no remedy to offer and none is offered. What the
    // line buys is the answer to *why is my daemon not backing this up*
    // WITHOUT having to go and read a config file to find out -- and the
    // sentence deliberately says what remains true, because the setting stops
    // the sweep and stops nothing else.
    Ok(intentsvcs::backup::Ran::Disabled) => {
      if !*told {
        *told = true;
        logln!(
          "intentd: `{}` has backup.enabled = false, so no scheduled backup is being taken. `intent backup` still takes one when you ask, and `intent doctor` still reports a stale one.",
          root.display()
        );
      }
    }
    // **SAID ONCE, NOT ONCE A SWEEP.** `doctor` is what an operator actually
    // meets, which reports the same setting from the same config with the
    // remedy attached.
    Ok(intentsvcs::backup::Ran::Unschedulable(value)) => {
      if !*told {
        *told = true;
        elogln!(
          "warning: intentd: `{}` is NOT being backed up: backup.schedule is {value:?}, which is not one of {}\n  remedy: correct backup.schedule in the project's config.json. `intent doctor` reports this too, with the estate's other findings.",
          root.display(),
          intentsvcs::backup::SCHEDULE_FORMS
        );
      }
    }
    // A due backup that failed, or a store that could not say whether one was
    // due. The error names which, and a failed snapshot is already recorded as
    // failed for `doctor`. Reported rather than retried silently: the sweep
    // comes round again, and a reader of this log needs to know.
    Err(e) => {
      elogln!(
        "warning: intentd: the scheduled backup of `{}` did not complete: {}\n  remedy: {}",
        root.display(),
        e,
        e.remedy()
      );
    }
  }
}

/// The prose index's check, which rides a due backup's sweep rather than each
/// watcher refresh: it holds the writer lock for about 330 ms.
fn check_prose_index(facade: &mut Facade, root: &Path) {
  match facade.index_repair_prose() {
    Ok(None) => {}
    Ok(Some(repair)) => elogln!(
      "note: intentd: checking `{}`'s index: {}",
      root.display(),
      repair.sentence()
    ),
    Err(e) => elogln!(
      "warning: intentd: could not check `{}`'s prose index: {e}\n  remedy: `intent doctor` reads it, and `intent index rebuild` rebuilds it.",
      root.display()
    ),
  }
}

/// Open the facade for a root, turning every failure into something sayable.
fn open_facade(root: &Path) -> Result<(Facade, String), Response> {
  let project = Project::open(root).map_err(|e| {
    let remedy = match &e {
      // Issue 0609: `intent init` is refused in a bare repository, so the
      // general remedy below would send the operator to a second refusal.
      intentsvcs::project::ProjectError::BareRepository(_) => e.remedy(),
      _ => format!(
        "`{}` is registered with this daemon and is not an Intent project. Run `intent init` there, or the directory has been replaced since the daemon first opened it.",
        root.display()
      ),
    };
    Response::error(format!("{e}"), remedy)
  })?;
  // **THE ID IS TAKEN HERE BECAUSE HERE IS WHERE THE CONFIG IS ALREADY OPEN**,
  // and `D20`'s events name a project by id rather than by root: a root is
  // where a project sits today and moves (`AC-08.1` exists because they do),
  // while the id is what it is.
  let project_id = project.config().project_id.clone().unwrap_or_default();
  let ctx = FacadeContext {
    // **THE DAEMON IS NOT THE AUTHOR AND MUST NOT CLAIM TO BE.** `principal`
    // reaches the event log, so a daemon writing "local" would attribute every
    // client's work to itself. Naming the daemon is honest today, when no
    // request carries an identity; when one does, it comes off the request.
    principal: "intentd".to_string(),
    project_id: project.config().project_id.clone().unwrap_or_default(),
    version: env!("CARGO_PKG_VERSION").to_string(),
    // No request carries a caller either, so a write the human seat must make
    // from the mediator's session or hv's terminal is refused here (ST0092
    // WP-05, INV-12).
    origin: Origin::Unattributed,
  };
  let facade =
    Facade::open(project, ctx).map_err(|e| Response::error(format!("{e}"), e.remedy()))?;
  Ok((facade, project_id))
}

/// The item paths both of [`resolve_view`]'s refusals name, with each kind's
/// id in the waist's own sentence of its form (ST0095 WP-11, AC-11.2): an
/// ordinal and a hashed id, for a thread and for an issue, spelled nowhere
/// here, so the remedies follow the waist and the two cannot drift apart.
/// Each refusal carries the whole of it, since each is read alone.
fn item_paths() -> String {
  format!(
    "`/thread/<id>` or `/issue/<id>`, where {}; and {}",
    intentsvcs::id::THREAD_ID_FORM,
    intentsvcs::id::ISSUE_ID_FORM
  )
}

/// One `nav` path as the address it names.
///
/// **BOTH STEPS ARE `nav`'s, AND NEITHER IS RE-SPELLED HERE.** `View::parse`
/// owns the path grammar and `entity_for_item` owns the view-to-entity
/// mapping; a `match` on path segments in this file would be a second copy of
/// both, and the browser would drift from the terminal one segment at a time.
///
/// **THE TWO REFUSALS ARE DIFFERENT FACTS AND SAY SO.** A path that parses to
/// nothing is a spelling error; a path that parses to a view with no entity
/// behind it is a real view the FORM op does not answer -- a collection, or
/// the settings screen. Collapsing them into *not found* would send someone
/// checking an id that was never the problem.
fn resolve_view(path: &str) -> Result<intentsvcs::address::Address, Response> {
  let view = intentsvcs::nav::View::parse(path).ok_or_else(|| {
    Response::error(
      format!("`{path}` is not a path this project can name"),
      format!(
        "paths are `/<kind>/<id>`: {}. A spelling that names nothing is refused as a spelling rather than resolved to something near it.",
        item_paths()
      ),
    )
  })?;
  let entity = intentsvcs::nav::entity_for_item(&view)
    .map_err(|r| Response::error(r.message, r.remedy))?
    .ok_or_else(|| {
    Response::error(
      format!("`{path}` does not name a single entity with a form"),
      format!(
        "a form is one item, {}. A collection, a child collection and the settings screen are views this operation does not answer.",
        item_paths()
      ),
    )
  })?;
  Ok(intentsvcs::address::Address::local(entity))
}

/// Serve one project-scoped operation.
///
/// **THE ONLY FUNCTION IN THIS CRATE THAT TOUCHES A `Facade`, AND IT RUNS ON
/// THE STORE THREAD.** Adding an operation means adding an arm here; there is
/// nowhere else it could be added, which is the property the door is for.
///
/// `runtime` is the daemon's own tokio handle, and it is here for one arm:
/// the store thread is a plain `std::thread`, so a future produced by the
/// facade is driven by [`block_on`] inside this handle's context, and no
/// second runtime starts.
fn serve(facade: &mut Facade, op: Op, runtime: &tokio::runtime::Handle) -> Response {
  match op {
    // **THE ARM IS THIN BECAUSE THE DOOR IS ELSEWHERE, WHICH IS THE POINT OF
    // THE OP.** Parse the address, hand the field and value to the facade,
    // project what it did. Every question about what may be written -- does
    // the field exist, is it settable, does the value re-parse, does a null
    // clear it -- is answered by `Facade::set` and is not re-asked here. A
    // second opinion in this arm is the second home `AC-17.1` is about.
    //
    // **THE REFUSALS CARRY THE FACADE'S OWN REMEDY** rather than a wire-local
    // one: an operator who reaches this door through a browser gets the same
    // sentence they would get in the terminal, because it is the same error
    // rendered by the same `Remedy` impl.
    Op::Set { url, field, value } => match intentsvcs::address::parse(&url) {
      Err(e) => Response::error(e.to_string(), e.remedy()),
      Ok(address) => match facade.set(&address, &field, value) {
        Ok(outcome) => Response::Set {
          outcome: intentsvcs::facade::outcome_json(&outcome, &url),
          written: intentsvcs::facade::written_json(&facade.take_landed()),
        },
        Err(e) => Response::error(e.to_string(), e.remedy()),
      },
    },
    // **THE ARM IS THIN FOR THE SAME REASON `Op::Set`'s IS.** It parses the
    // address, asks the facade for the entity, asks the shared derivation for
    // the rows, and names the answer. Every question about WHAT A FORM IS --
    // which fields, in what order, with which widget, editable or not -- is
    // answered by `surface/forms.json` through `form::triples`, and re-asking
    // any of it here would be the second home that makes `AC-17.12`'s
    // *terminal and browser agree* a coincidence instead of a property.
    //
    // **THE REFUSALS CARRY THE FACADE'S OWN REMEDY**, so an operator who
    // mistypes an id in a browser reads the same sentence the terminal would
    // have given them.
    Op::Form { view } => match resolve_view(&view) {
      Err(response) => response,
      Ok(address) => {
        // **THE DECLARATION IS LOADED PER REQUEST AND THAT IS NOT A COST WORTH
        // REMOVING YET.** It is an `include_str!` parsed into a few hundred
        // bytes of structs; caching it would add a lifetime to this thread's
        // state to save microseconds, and the measurement that would justify
        // it has not been taken. Recorded so the next reader knows it was a
        // choice rather than an oversight.
        let declaration = match intentsvcs::form::Loaded::load() {
          Ok(loaded) => loaded,
          Err(e) => {
            return Response::error(
              format!("the form declaration will not load: {e}"),
              "this is a fault in Intent rather than in the address: `surface/forms.json` ships inside the binary, so no project state can cause it."
                .to_string(),
            );
          }
        };
        let kind = address.entity.form();
        let Some(form) = declaration.form(kind) else {
          return Response::error(
            format!("`{kind}` is not an entity this project renders a form for"),
            format!(
              "this project declares forms for {}. A criterion, a test or an attachment is read through its thread.",
              declaration
                .forms()
                .iter()
                .map(|f| format!("`{}`", f.entity))
                .collect::<Vec<_>>()
                .join(", ")
            ),
          );
        };
        match facade.entity_json(&address.entity) {
          Err(e) => Response::error(e.to_string(), e.remedy()),
          Ok(entity) => {
            use intentsvcs::address::Entity;
            // **THE INSTANCE NAME IS SPELLED THE WAY THE OPERATOR SPELLS IT**
            // -- `ST0056/17` for a work package, because that is what
            // `intent edit wp` refuses with when you get it wrong. The
            // catch-all cannot be reached today (`entity_json` refused every
            // other form above) and falls back to the address's own form name
            // rather than inventing one, so a fourth declared form degrades
            // instead of lying.
            // Each id in its shown form, as every face prints it (ST1c2db93
            // close sweep, A 1.6): an address may carry the stored sixteen
            // hex, and the browser only displays this name.
            let instance = match &address.entity {
              Entity::Thread { id } => intentsvcs::nav::shown_or_as_is(id),
              // The parse read the segment, so `.../wp/2` is named `ST0056/02`,
              // as every door names it, and not echoed back as typed.
              Entity::Wp { thread, wp } => match wp {
                intentsvcs::id::Spelled::Whole(seq) => {
                  intentsvcs::nav::shown_or_as_is(&intentsvcs::id::wp_address(thread, *seq))
                }
                intentsvcs::id::Spelled::Prefix(_) => address.entity.form().to_string(),
              },
              Entity::Issue { id } => intentsvcs::nav::shown_or_as_is(id),
              other => other.form().to_string(),
            };
            // **THE TITLE IS READ THE WAY EVERY OTHER VALUE IS READ.** Going
            // through `form::field` rather than indexing the JSON keeps one
            // rule for turning a stored value into a displayed one -- the same
            // reason `children_of` routes its detail rows through it.
            let title = intentsvcs::form::field(&entity, "title");
            Response::Form {
              entity: instance,
              title,
              fields: intentsvcs::form::triples(form, &entity),
            }
          }
        }
      }
    },
    // **THE DAEMON CALLS THE SAME `search_all` THE DAEMONLESS PATH CALLS, AND
    // THAT IS WHAT MAKES PARITY A PROPERTY RATHER THAN A PROMISE** (`AC-22.1`,
    // `AC-22.3`). There is one query engine and one envelope; the only
    // difference between the two paths is WHEN the index was last reconciled,
    // which is what the envelope's freshness block already reports.
    //
    // **AND IT DOES NOT RECONCILE HERE, DELIBERATELY.** The daemonless path
    // reconciles before it queries because nothing else is keeping its index
    // current; this daemon's watcher does that continuously, so reconciling on
    // every query would re-walk the repository to discover what the watcher
    // told it a moment ago.
    //
    // The envelope travels as its owner's JSON -- see `Response::Search` for
    // why the typed value cannot cross a wire whose enum derives `Eq`.
    Op::Search { query, ask } => match facade.search_all(&query, &ask) {
      // Serialised by the envelope's own crate -- see `Response::search`.
      Ok(answer) => Response::search(&answer),
      Err(cause) => Response::error(
        format!("the search failed: {cause}"),
        "run `intent search` without `--daemon` to see whether this process answers it, and `intent index status` to see what the index holds.",
      ),
    },
    Op::ThreadList => Response::Threads {
      threads: facade
        .st_list()
        .into_iter()
        .map(|thread| ThreadSummary {
          id: thread.id.stored(),
          title: thread.title.clone(),
          status: thread.status,
          created: thread.created.clone(),
          completed: thread.completed.clone(),
        })
        .collect(),
    },
    // **THE STORE THREAD BLOCKS ON THIS, AND IT IS THE RIGHT THREAD TO DO IT
    // ON.** Executing a document is async because async-graphql's resolvers
    // are; the future awaits nothing outside itself -- the snapshot was taken
    // through the facade BEFORE the future existed -- so [`block_on`] costs
    // this thread exactly the resolver work and costs no worker anything. It
    // parks on this thread's own parker, inside the context of tokio's handle
    // taken in `open`: no second runtime starts in the daemon, and none may
    // start in the CLI, which is why the CLI ships the document here at all
    // (vc's ruling, 2026-08-31, recorded on the op).
    //
    // A refusal the SCHEMA makes -- a mutation against `EmptyMutation`, an
    // unknown field -- is inside `response`, on the spec's channel; the only
    // `Response::Error` this arm can produce is a serialisation fault, which
    // is intentd's and says so.
    Op::Graphql { query, variables } => {
      let _runtime = runtime.enter();
      match block_on(facade.graphql(&query, variables)) {
        Ok(response) => Response::Graphql { response },
        Err(e) => Response::error(
          format!("the GraphQL answer could not be serialised: {e}"),
          "this is a fault in intentd rather than in the document or the project; the daemon's log names it.",
        ),
      }
    }
    // **UNREACHABLE BY DISPATCH AND ANSWERED ANYWAY.** The registry is not
    // scoped to a project, so the connection handler answers it before any
    // handle is involved. If that dispatch ever changes, a caller arriving here
    // gets a refusal that names the mistake rather than a panic or a wrong
    // answer -- the arm costs two lines and removes a whole class of silent
    // misrouting.
    // **UNREACHABLE FOR THE SAME REASON AND ANSWERED FOR THE SAME REASON.**
    // A subscription changes the CONNECTION's mode, so it is handled where
    // connections are, before any handle is involved. Reaching here would be a
    // routing fault, and it says so rather than answering something plausible.
    Op::Subscribe => Response::error(
      "a subscription changes the connection's mode and reached a project's store",
      "this is a routing fault inside intentd. `Op::Subscribe` is handled on the connection, not by any project's store thread.",
    ),
    // **UNREACHABLE FOR A THIRD TIME, AND THE ARM EARNS ITS LINES HERE MOST OF
    // ALL.** Stopping is a request about the DAEMON, so it is answered on the
    // connection before any project is opened. Reaching a store thread would
    // mean the daemon had been asked to stop and had instead dispatched the
    // question to one project -- which would consume the request, answer
    // something plausible, and leave the daemon running.
    Op::Shutdown => Response::error(
      "stopping the daemon is not a project-scoped operation and reached a project's store",
      "this is a routing fault inside intentd. `Op::Shutdown` is handled on the connection, not by any project's store thread, so the daemon is still running.",
    ),
    Op::Registry => Response::error(
      "the registry is not a project-scoped operation and reached a project's store",
      "this is a routing fault inside intentd. The registry is answered by the daemon itself, not by any project.",
    ),
    Op::Build => Response::error(
      "the build question is not a project-scoped operation and reached a project's store",
      "this is a routing fault inside intentd. `Op::Build` is answered by the daemon itself, from the build it embedded.",
    ),
    Op::EstateStatus => Response::error(
      "the estate is not a project-scoped operation and reached a project's store",
      "this is a routing fault inside intentd. The estate is answered by the daemon itself, not by any project.",
    ),
  }
}

#[cfg(test)]
mod tests {
  use super::{open_facade, resolve_view};
  use intentsvcs::address::Entity;
  use intentsvcs::facade::{Facade, FacadeContext, FacadeError};
  use intentsvcs::id::{
    EXAMPLE_HEX, ISSUE_ID_FORM, ISSUE_MARKER, IssueId, THREAD_ID_FORM, THREAD_PREFIX, ThreadId,
  };
  use intentsvcs::model::WbItemKind;
  use intentsvcs::project::Project;
  use intentsvcs::wire::Response;

  /// The message and the remedy of a refused path.
  fn refusal_of(path: &str) -> (String, String) {
    match resolve_view(path) {
      Err(Response::Error { message, remedy }) => (message, remedy),
      other => panic!("`{path}` must be refused, got {other:?}"),
    }
  }

  // ST0095 AT-11.2: the arm below.
  /// ST0095 WP-11 (AC-11.2): the served page's two refusals each name both id
  /// families for both kinds, in the waist's own sentences of a thread's and
  /// an issue's id, and a hashed path resolves as an ordinal one does, its id
  /// carried unchanged.
  #[test]
  fn the_served_pages_refusals_name_both_families_and_a_hashed_path_resolves() {
    // One path the grammar refuses (an empty segment), and one real view that
    // is not a single item (a collection), each pinned to its own refusal by
    // that refusal's message, so neither can quietly stand in for the other.
    for (refused, which) in [
      ("/thread//x", "is not a path this project can name"),
      ("/thread", "does not name a single entity with a form"),
    ] {
      let (message, remedy) = refusal_of(refused);
      assert!(
        message.contains(which),
        "`{refused}` reached another refusal: {message}"
      );
      for form in [THREAD_ID_FORM, ISSUE_ID_FORM] {
        assert!(
          remedy.contains(form),
          "`{refused}`'s remedy does not carry `{form}`: {remedy}"
        );
      }
      // The two sentences are each whole, so a semicolon parts them (ic's nit).
      assert!(
        remedy.contains(&format!("{THREAD_ID_FORM}; and {ISSUE_ID_FORM}")),
        "`{refused}`'s remedy does not part the two forms with a semicolon: {remedy}"
      );
    }

    let thread = ThreadId::parse(&format!("{THREAD_PREFIX}{EXAMPLE_HEX}"))
      .expect("the worked example is a hashed thread id")
      .shown();
    match resolve_view(&format!("/thread/{thread}")) {
      Ok(address) => assert!(
        matches!(&address.entity, Entity::Thread { id } if *id == thread),
        "`/thread/{thread}` resolved to {:?}",
        address.entity
      ),
      Err(refused) => panic!("`/thread/{thread}` was refused: {refused:?}"),
    }
    let issue = IssueId::parse(&format!("{ISSUE_MARKER}{EXAMPLE_HEX}"))
      .expect("the worked example is a hashed issue id")
      .shown();
    match resolve_view(&format!("/issue/{issue}")) {
      Ok(address) => assert!(
        matches!(&address.entity, Entity::Issue { id } if *id == issue),
        "`/issue/{issue}` resolved to {:?}",
        address.entity
      ),
      Err(refused) => panic!("`/issue/{issue}` was refused: {refused:?}"),
    }
  }

  /// ST0092 WP-05 (vc's ruling on INV-12, condition 3): the facade the daemon
  /// opens carries no caller, so on a board that declares a team a write as the
  /// human seat through it is refused, with the remedy that says to run it
  /// without `--daemon`; a write as any other seat is not the check's.
  #[test]
  fn the_daemons_facade_refuses_a_write_as_the_human_seat_on_a_declared_board() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().join("p");
    std::fs::create_dir_all(&root).expect("mkdir");
    intentsvcs::init::init(&root, "daemonhv", "test", env!("CARGO_PKG_VERSION"))
      .expect("the shipped initialiser creates a project");
    let declared = {
      let project = Project::open(&root).expect("open");
      let ctx = FacadeContext::for_tests("test", "", env!("CARGO_PKG_VERSION"));
      let mut f = Facade::open(project, ctx).expect("a terminal's facade");
      f.wb_init(&["team".to_string()], true, false)
        .expect("declare the team");
      f.canon().declaration.clone().expect("the declaration")
    };
    let Ok((mut f, _)) = open_facade(&root) else {
      panic!("the daemon could not open the project");
    };
    let err = f
      .wb_add(&declared.human, WbItemKind::Todo, "through the daemon")
      .expect_err("a write as hv through the daemon");
    assert!(
      matches!(
        err,
        FacadeError::WbHumanSeatNotYours {
          unattributed: true,
          ..
        }
      ),
      "{err:?}"
    );
    assert!(
      intentsvcs::remedy::Remedy::remedy(&err).contains("without `--daemon`"),
      "the remedy names the door that can write it"
    );
    f.wb_add(&declared.mediator, WbItemKind::Todo, "the mediator's own")
      .expect("a write as another seat through the daemon is not the check's");
  }
}
