//! **The DONE watermark is durable state, and v2 kept it in a disposable
//! file.** ic's WP-03 constraint, tested.
//!
//! `bin/intent_todo` writes the flush instant INTO `todo.md` and reads it back
//! out (`read_done_watermark`, :228), so the generated view is the watermark's
//! only store. Under the v3 truth model that is not a stylistic difference: a
//! generated view is disposable by construction -- `sync --to-disk` rewrites
//! it, `doctor` regenerates it to compare, and deleting it is supposed to be
//! safe -- so durable state living there means **deleting a derived file
//! silently resets the flush and resurrects every item ever flushed.**
//!
//! # SUPERSEDED, AND KEPT AS SUPERSEDED BECAUSE A CORRECTED SENTENCE READS
//! # EXACTLY LIKE ONE THAT WAS NEVER WRONG
//!
//! This doc used to read: *The v3 watermark is an EVENT.* **It is not, and it
//! stopped being one on hv's ruling of 2026-08-26 (WP-14): the cutoff is CANON
//! STATE.** The distinction that ruling turns on is that *a flush happened at
//! T* is HISTORY and *the current cutoff is T* is STATE -- one field doing both
//! jobs is what put the cutoff on the wrong side of D53, and a cutoff filed as
//! history cannot cross a clone.
//!
//! **So there are now two homes for two different questions, and neither is a
//! fallback for the other.** History stays in the log: the `todo.flush` event
//! keeps its stamp, every flush is kept, and two machines' logs still merge.
//! State lives in `intent/.canon/project.json`, which travels by git;
//! `ingest::carry_project_state` is the one door from there into the store, so
//! a command answers from the store and the store was filled from canon.
//! **Nothing derives the cutoff from the log** -- `the_cutoff_is_state_in_the_store_and_is_never_derived_from_the_log`
//! below is the assertion, and a fallback left in place would be two homes for
//! one value with both answers looking plausible.
//!
//! What the design buys is tested below rather than asserted here: the flush
//! survives losing the store, it is not in the view, and `doctor` agrees with
//! the renderer about it -- the last being a hazard this design introduces and
//! has to answer for.

//! # The rows this file carries (ST0057 WP-14)
//!
//! | AT      | AC      | test                                                        |
//! | ------- | ------- | ----------------------------------------------------------- |
//! | AT-14.1 | AC-14.1 | `a_flush_survives_a_machine_that_has_no_database`            |
//! | AT-14.2 | AC-14.2 | `the_cutoff_is_state_in_the_store_and_is_never_derived_from_the_log` |
//! | AT-14.3 | AC-14.3 | the history arm of the same test                            |
//! | AT-14.4 | AC-14.4 | `deleting_the_generated_view_does_not_undo_a_flush`          |
//! | AT-14.5 | AC-14.5 | `doctor_does_not_report_a_flushed_view_as_hand_edited`       |
//! | AT-14.6 | AC-14.6 | `an_absent_watermark_means_never_flushed_and_hides_nothing`  |
//!
//! **AC-14.7 (one transaction) and AC-14.8 (the migration) are NOT covered
//! here, and AC-14.8 is not built at all** -- `git log -S TODO_FLUSH --
//! migrate.rs` is empty.
//!
//! **The cold-store upgrade is covered separately, under issue 0485**, by
//! `an_upgrade_keeps_the_flush_on_a_clone_with_no_store`. It is not AC-14.8's
//! arm: that row, withdrawn by hv on 2026-08-27, was about recovering a cutoff
//! from the log, and this arm carries a cutoff canon already holds. Both are left unsatisfied and visible rather than
//! softened, on vc's word: an unsatisfied criterion naming a real absence is
//! worth more than a green work package.
//!
//! **AND THESE ROWS WERE AUTHORED AFTER THE CODE**, from the hv-ruled cover
//! rather than from the build, which is stated here because a reader cannot
//! otherwise tell them from criteria that drove it -- and that difference is
//! the whole of their evidential value.

use crate::common::{Fixture, changed, sample_thread, tree};
use intentsvcs::event;
use intentsvcs::model::{AcceptanceMode, Thread, ThreadStatus, WpStatus};

/// A thread that finished long enough ago to be flushable.
///
/// Its work packages are finished too, and that is not tidiness: the view puts
/// a WIP work package in DOING regardless of its thread's status, so a
/// "completed" thread still carrying live work appears in DOING under its own
/// id -- and a test asserting on the id alone would then be measuring the work
/// package while claiming to measure the flush.
fn finished(id: &str, completed: &str) -> Thread {
  let mut t = sample_thread(id);
  t.status = ThreadStatus::Completed;
  t.status_reason = None;
  t.completed = Some(completed.to_string());
  for wp in &mut t.wps {
    wp.status = WpStatus::Done;
  }
  t
}

/// A thread whose completion date the DATABASE sets to today.
///
/// It goes all the way round through the real verbs -- triage, start, done --
/// because the point is the stamp, and the stamp only exists if the write that
/// makes it happens. A test supplying "today" would be confecting the one value
/// under test (D42).
///
/// `acceptance: exempt` because `st.done` is gate-guarded and a thread with
/// zero criteria BLOCKS. That is the gate working; exempting the fixture is the
/// declared way past it, and inventing criteria here would make this test
/// depend on the contract rules it has nothing to do with.
fn complete_today(fx: &Fixture, facade: &mut intentsvcs::facade::Facade, title: &str) -> String {
  let id = facade.st_new(title).expect("st_new");
  facade.st_triage(&id).expect("triage -> not-started");
  facade.st_start(&id).expect("start");

  let mut thread = facade.st_show(&id).expect("show").clone();
  thread.acceptance = Some(AcceptanceMode::Exempt);
  fx.write_thread(&thread);
  facade
    .sync_from_disk(&intentsvcs::sync::Scope::All)
    .expect("take the exemption into the store");

  facade.st_done(&id).expect("done");
  id
}

/// **THE property, and the reason the cutoff is canon rather than a settings
/// row or a line in the view.**
///
/// **CORRECTED:** this said *rather than an event* -- superseded by hv's ruling
/// of 2026-08-26, which moved the cutoff out of the log. The property it names
/// is unchanged and is the reason the ruling went the way it did.
///
/// A flush must survive the loss of the database, because losing the database
/// is a NORMAL state: `intent/.cache/` is gitignored (D21), so every fresh
/// clone starts without one. Under D34 the event log is the one durable thing
/// nothing else derives, so it travels in the extract and comes back.
///
/// The fixture reaches the no-store state by CLONING the extract rather than by
/// deleting a database, because deleting one is the idiom D36 rules out -- and
/// it is also the weaker fixture, proving something about a directory that had
/// a store when the case under test is a directory that never did.
#[test]
fn a_flush_survives_a_machine_that_has_no_database() {
  let fx = Fixture::new();
  fx.write_thread(&finished("ST0001", "2020-01-01"));
  let mut facade = fx.facade_on_disk();

  assert!(
    facade.todo_view().expect("view").contains("ST0001"),
    "precondition: the finished thread is in DONE before any flush"
  );
  facade.todo_flush().expect("flush");
  assert!(
    !facade.todo_view().expect("view").contains("ST0001"),
    "precondition: the flush cleared it on this machine"
  );

  // History reaches the extract on sync, like every other event.
  facade
    .sync_to_disk(&intentsvcs::sync::Scope::All)
    .expect("sync");

  // A different machine, holding only what git carries.
  let clone = fx.clone_extract();
  let cloned = clone.facade_on_disk();
  assert!(
    !cloned.todo_view().expect("view").contains("ST0001"),
    "the flush did not travel: a clone rebuilt from the extract has resurrected a flushed item, \
     which is exactly the v2 defect this design exists to prevent"
  );
}

/// **The view is not the watermark's store**, stated as the thing v2 got wrong.
///
/// Deleting `todo.md` is meant to be safe. If the watermark lived in it, the
/// regenerated file would come back unflushed -- and it would look completely
/// normal, because an unflushed view is a perfectly valid view.
#[test]
fn deleting_the_generated_view_does_not_undo_a_flush() {
  let fx = Fixture::new();
  fx.write_thread(&finished("ST0001", "2020-01-01"));
  let mut facade = fx.facade_on_disk();
  facade.todo_flush().expect("flush");
  facade.todo_update().expect("write todo.md");

  let flushed = fx.read("intent/todo.md");
  assert!(!flushed.contains("ST0001"), "precondition: flushed on disk");

  std::fs::remove_file(fx.path("intent/todo.md")).expect("rm todo.md");
  facade.todo_update().expect("regenerate");

  assert_eq!(
    fx.read("intent/todo.md"),
    flushed,
    "regenerating a deleted view brought a flushed item back, so the view was the watermark's \
     only store"
  );
}

/// **A FLUSH MOVES THE CUTOFF AND NO THREAD, AND IT WRITES THE LIST IT CHANGED**
/// (issue I6a03b0f). An entity verb writes the index views its act changed, so
/// this one is judged with the cutoff before the act on one side and the cutoff
/// after it on the other. Its text is the store's, so it holds what a peer wrote
/// after this facade opened, and the peer's other files stay.
#[test]
fn a_flush_writes_the_list_it_changed_and_leaves_a_peers_files() {
  let fx = Fixture::new();
  let (done, live) = ("ST0001", "ST0002");
  fx.write_thread(&finished(done, "2020-01-01"));
  fx.write_thread(&sample_thread(live));
  fx.facade_on_disk()
    .sync_to_disk(&intentsvcs::sync::Scope::All)
    .expect("render every file");
  let project = fx.project();
  let list = || fx.read_at(&project.todo_view());

  let mut facade = fx.facade_on_disk();
  let opened = list();
  fx.facade_on_disk()
    .st_hold(live, "held by a peer")
    .expect("the peer's hold");
  let peers = tree(fx.root());
  let unflushed = list();
  assert!(
    unflushed.contains(done) && unflushed != opened,
    "precondition: the list holds the finished thread, and the peer's hold moved it:\n{unflushed}"
  );

  facade.todo_flush().expect("flush");

  let own = [
    project.todo_view(),
    project.project_json(),
    project.cache_dir(),
    project.events_dir(),
  ]
  .map(|path| fx.rel(&path));
  let beyond: Vec<String> = changed(&peers, &tree(fx.root()))
    .into_iter()
    .filter(|path| !own.iter().any(|own| path.starts_with(own.as_str())))
    .collect();
  assert_eq!(
    beyond,
    Vec::<String>::new(),
    "the flush wrote a file its act did not change"
  );
  let flushed = list();
  assert!(
    !flushed.contains(done),
    "the flush left the finished thread on the list on disk:\n{flushed}"
  );
  fx.facade_on_disk()
    .sync_to_disk(&intentsvcs::sync::Scope::All)
    .expect("render every file from the store");
  assert_eq!(
    list(),
    flushed,
    "the list holds the flush and the peer's hold, as a sync renders it"
  );
}

/// **`doctor` and the renderer agree about the watermark.**
///
/// This is a hazard the design introduces rather than one it inherits, so it is
/// tested rather than reasoned about. `doctor` re-renders every view to detect
/// a hand-edited one, and it runs on projects with no database. If it computed
/// the watermark differently from the writer -- or not at all -- it would
/// re-render `todo.md` unflushed, disagree with the committed file, and report
/// skew on every project that had ever flushed, permanently, with nothing
/// wrong.
///
/// Both states are checked, because they fail for different reasons: with a
/// store the watermark comes from the event table, without one it comes from
/// `events.jsonl`, and the second path is the one a fresh clone takes.
#[test]
fn doctor_does_not_report_a_flushed_view_as_hand_edited() {
  let fx = Fixture::new();
  fx.write_thread(&finished("ST0001", "2020-01-01"));
  let mut facade = fx.facade_on_disk();
  facade.todo_flush().expect("flush");
  facade
    .sync_to_disk(&intentsvcs::sync::Scope::All)
    .expect("sync");

  let skew = |dir: &Fixture, store: Option<&intentsvcs::store::Store>| -> Vec<String> {
    intentsvcs::facade::Facade::doctor(
      &dir.project(),
      &crate::common::facade_ctx(),
      store,
      intentsvcs::doctor::Scope::All,
    )
    .findings
    .iter()
    .filter(|f| f.file.contains("todo.md"))
    .map(|f| format!("{}: {}", f.file, f.detail))
    .collect()
  };

  let store = intentsvcs::store::Store::open(&fx.project().db_path()).expect("store");
  assert!(
    skew(&fx, Some(&store)).is_empty(),
    "doctor reports the view it just wrote as skewed: {:?}",
    skew(&fx, Some(&store))
  );

  // The fresh-clone path: no database at all, watermark from the extract.
  let clone = fx.clone_extract();
  assert!(
    !clone.path("intent/.cache/intent.db").exists(),
    "precondition: the clone genuinely has no store"
  );
  assert!(
    skew(&clone, None).is_empty(),
    "with no store, doctor re-rendered todo.md without the watermark and called the committed \
     file hand-edited: {:?}",
    skew(&clone, None)
  );
}

/// **`intent upgrade` keeps the flush, on a clone that has never had a store.**
///
/// Issue 0485. The migrator rendered its views with no watermark, on the reasoning that a
/// conversion has never been flushed -- true of a v2 estate's first hop and
/// false of an upgrade re-run on a v3 project that has. On a clone of
/// Lamplight it wrote a `todo.md` of 122958 bytes against doctor's 24247, and
/// doctor refused the upgrade's own output. Its cold-store rebuild also carried
/// no project state, so the next `todo update` repeated the mistake.
///
/// **All three readings, because each was wrong on its own**: the file the
/// upgrade wrote, doctor's verdict on it, and the watermark in the store the
/// upgrade built -- the one later renders read.
#[test]
fn an_upgrade_keeps_the_flush_on_a_clone_with_no_store() {
  let fx = Fixture::new();
  fx.write_thread(&finished("ST0001", "2020-01-01"));
  let mut facade = fx.facade_on_disk();
  facade.todo_flush().expect("flush");
  facade
    .sync_to_disk(&intentsvcs::sync::Scope::All)
    .expect("sync");

  let clone = fx.clone_extract();
  assert!(
    !clone.path("intent/.cache/intent.db").exists(),
    "precondition: the clone genuinely has no store"
  );
  clone.git_init().git_commit_all();
  intentsvcs::facade::Facade::upgrade(&clone.project(), &crate::common::facade_ctx())
    .expect("the v3 project re-upgrades");

  let todo = clone.read("intent/todo.md");
  assert!(
    todo.contains("## DONE:") && !todo.contains("ST0001"),
    "the upgrade rendered todo.md without the flush, so a flushed item is back in DONE:\n{todo}"
  );

  let store = intentsvcs::store::Store::open(&clone.project().db_path()).expect("store");
  assert!(
    store
      .todo_watermark()
      .expect("read the watermark")
      .is_some(),
    "the upgrade's store carries no DONE watermark, so every later render reads none while doctor \
     reads canon's"
  );

  let skew: Vec<String> = intentsvcs::facade::Facade::doctor(
    &clone.project(),
    &crate::common::facade_ctx(),
    Some(&store),
    intentsvcs::doctor::Scope::All,
  )
  .findings
  .iter()
  .filter(|f| f.file.contains("todo.md"))
  .map(|f| format!("{}: {}", f.file, f.detail))
  .collect();
  assert!(
    skew.is_empty(),
    "doctor refuses the todo.md the upgrade wrote: {skew:?}"
  );
}

/// **A flush clears the work finished TODAY, which is the whole complaint that
/// reopened this.**
///
/// This test asserted the opposite until 2026-08-26, and it was not wrong about
/// the code -- it was faithful to a design hv overruled. The watermark was
/// truncated to a date, so a completion recorded today compared EQUAL to it and
/// stayed in DONE; `--prune` on a day's work cleared nothing and the command
/// explained why. **A todo file whose DONE bucket cannot be emptied on the day
/// you did the work is the file that grew to thousands of lines.**
///
/// The instant plus midnight-widening ([`views`]' `completed_instant`) is what
/// makes it work, and this is where that is proved rather than described:
/// `ST0002` finishes today, through the real verbs, and the flush takes it.
///
/// **The old completion is here as the control.** Without it a build that
/// cleared everything unconditionally -- or one whose DONE bucket was empty for
/// some unrelated reason -- would pass the assertion that matters.
#[test]
fn a_flush_clears_work_completed_today() {
  let fx = Fixture::new();
  fx.write_thread(&finished("ST0001", "2020-01-01"));
  let mut facade = fx.facade_on_disk();

  // A thread completed TODAY, by the database's own reckoning -- no clock is
  // read here either. `st_done` stamps `completed` at the write.
  let today = complete_today(&fx, &mut facade, "finished today");
  // A cleared line prints the thread's shown form, which for a git-style id is
  // shorter than the stored one the mint returned (ST0095 WP-06).
  let today = intentsvcs::id::ThreadId::parse(&today)
    .expect("st new names a thread")
    .shown();

  let flushed = facade.todo_flush().expect("flush");
  assert!(
    flushed.cleared.iter().any(|l| l.contains("ST0001")),
    "the old completion is cleared -- the control, so that the assertion below cannot pass \
     because DONE was empty to begin with: {:?}",
    flushed.cleared
  );
  assert!(
    flushed.cleared.iter().any(|l| l.contains(&today)),
    "TODAY's completion is cleared: a date-granular watermark left it sitting in DONE until \
     tomorrow, and that is the behaviour hv reversed on 2026-08-26: {flushed:?}"
  );
  assert!(
    flushed.remaining.is_empty(),
    "nothing survives a flush but a completion dated at or after it, and this fixture has \
     none: {flushed:?}"
  );
  assert!(
    flushed.watermark.is_some(),
    "a flush that clears nothing still sets a watermark"
  );
}

/// **AC-14.6 -- ABSENT MEANS NEVER FLUSHED, AND v2 COULD NOT REPRESENT IT.**
///
/// v2 read the cutoff back out of the generated file, so an absent file had to
/// fall back to a CLOCK -- and a clock cutoff hides everything completed before
/// now, silently, on a project that has never flushed. The model now holds
/// "never flushed" as a value of its own, and this is what that buys.
///
/// **THE ANCIENT COMPLETION IS THE SUBJECT, NOT THE WATERMARK.** Asserting only
/// that the watermark is `None` would pass under a build that read absent as
/// "now" and emptied DONE, because that build sets no watermark either. The
/// question is what an absent cutoff MEANS, and only the bucket answers it.
///
/// **THE SECOND HALF IS A CONTROL AND NOT A DUPLICATE OF
/// [`a_flush_clears_work_completed_today`].** That test asks what a flush
/// clears; this one asks whether DONE membership responds to the cutoff at all
/// -- because if it did not, the first half would be green under a build that
/// ignored the watermark entirely, which is the same shape of vacuous pass.
#[test]
fn an_absent_watermark_means_never_flushed_and_hides_nothing() {
  let fx = Fixture::new();
  fx.write_thread(&finished("ST0001", "2020-01-01"));
  let mut facade = fx.facade_on_disk();

  assert!(
    facade.store().todo_watermark().expect("store").is_none(),
    "a project that has never flushed has no cutoff, and ABSENT is the representation \
     rather than a default standing in for one"
  );
  assert!(
    facade
      .todo_buckets()
      .expect("buckets")
      .done
      .iter()
      .any(|i| i.label.contains("ST0001")),
    "with no cutoff, a completion from 2020 is still in DONE -- an absent watermark read \
     as `now` would hide it, which is exactly the v2 fallback this replaces"
  );

  // The control: DONE membership does respond to the cutoff, so the assertion
  // above is about the absence and not about a bucket that ignores it.
  facade.todo_flush().expect("flush");
  assert!(
    facade.store().todo_watermark().expect("store").is_some(),
    "the flush set one"
  );
  assert!(
    !facade
      .todo_buckets()
      .expect("buckets")
      .done
      .iter()
      .any(|i| i.label.contains("ST0001")),
    "and now the same thread is gone from DONE, so the bucket reads the cutoff"
  );
}

/// The cutoff is an ISO 8601 INSTANT at second resolution, and **it is STATE
/// rather than history**.
///
/// `2026-08-26T21:40:25Z` -- hv's ruling and v2's `date -u '+%Y-%m-%dT%H:%M:%SZ'`.
/// Asserted on shape and on RELATION, never on a value: a test that knew the
/// value would have had to read a clock, which is what the database stamp
/// exists to avoid (D42).
///
/// **THE THIRD ARM IS THE ONE THAT MATTERS AND IT IS WHY THIS TEST EXISTS AT
/// ALL.** The cutoff used to be the maximum `todo.flush` stamp in the log --
/// which made it history, and D53 keeps history out of the working tree, so it
/// could not cross a clone. Moving it into the `project` table is only a fix if
/// NOTHING still derives it from the log; a fallback left in place would be two
/// homes for one value, and both answers would look plausible. So a flush event
/// is appended to the log DIRECTLY, dated far in the future, and the cutoff must
/// not move. **Under the old rule that event would have become the cutoff.**
#[test]
fn the_cutoff_is_state_in_the_store_and_is_never_derived_from_the_log() {
  let fx = Fixture::new();
  fx.write_thread(&finished("ST0001", "2020-01-01"));
  let mut facade = fx.facade_on_disk();
  facade.todo_flush().expect("flush");

  // History is still recorded -- the event did not go away, it stopped being
  // the answer to a different question.
  let events = facade.store().events().expect("events");
  let flushes: Vec<_> = events
    .iter()
    .filter(|e| e.op == event::TODO_FLUSH)
    .collect();
  assert_eq!(flushes.len(), 1, "one flush, one event");
  assert!(
    flushes[0].ts.len() == 24 && flushes[0].ts.ends_with('Z'),
    "the event still carries the full instant the database set: {:?}",
    flushes[0].ts
  );

  let mark = facade
    .store()
    .todo_watermark()
    .expect("store")
    .expect("a cutoff");
  assert_eq!(
    mark.len(),
    20,
    "a full instant at second resolution -- `2026-08-26T21:40:25Z` is 20 characters, and the \
     DATE this used to be was 10: {mark:?}"
  );
  assert!(
    mark.ends_with('Z') && mark.contains('T') && !mark.contains('.'),
    "ISO 8601 UTC, fraction dropped, because the cutoff is compared against a DATE and is read \
     and retyped by people: {mark:?}"
  );

  // **THE ARM THAT PROVES THE LOG IS NOT CONSULTED.**
  facade
    .store()
    .append_event(&intentsvcs::event::Envelope {
      id: "01ZZZZZZZZZZZZZZZZZZZZZZZZ".to_string(),
      ts: String::new(),
      principal: "test".to_string(),
      project_id: "test".to_string(),
      op: event::TODO_FLUSH.to_string(),
      subject: intentsvcs::event::Subject {
        kind: "todo".to_string(),
        id: "watermark".to_string(),
      },
      payload: serde_json::json!({ "cleared": 0 }),
    })
    .expect("append a second flush event straight into the log");

  assert_eq!(
    facade.store().todo_watermark().expect("store"),
    Some(mark),
    "a `todo.flush` event appended directly to the log MOVED the cutoff, so something still \
     derives it from history -- which is the two-homes defect this design removes"
  );
}

/// The JSON buckets and the markdown view are one bucketing.
///
/// Every label the structured form carries appears in the rendered view, and
/// the counts match. Two traversals applying the same status rules would agree
/// on the day they were written and not afterwards.
#[test]
fn the_structured_buckets_and_the_rendered_view_say_the_same_thing() {
  let fx = Fixture::new();
  fx.write_thread(&sample_thread("ST0001"));
  fx.write_thread(&finished("ST0002", "2020-01-01"));
  let facade = fx.facade_on_disk();

  let buckets = facade.todo_buckets().expect("buckets");
  let view = facade.todo_view().expect("view");

  let all: Vec<_> = buckets
    .doing
    .iter()
    .chain(buckets.todo.iter())
    .chain(buckets.done.iter())
    .collect();
  assert!(
    !all.is_empty(),
    "the fixture must put something in a bucket, or this compares two empty sets"
  );
  for item in &all {
    assert!(
      view.contains(&item.label),
      "{:?} is in the structured form and not in the view",
      item.label
    );
    assert!(
      item.label.contains(&item.title),
      "a label carries its own title: {item:?}"
    );
  }
  // **Top-level rows only, and by GLYPH-AGNOSTIC prefix.** This counted
  // `- [ ] ` -- an unchecked box -- and was written before rows carried a
  // status glyph, so it now matches nothing at all and reports 0 against a
  // populated view. It also has to exclude nested work packages, which are
  // indented and are not members of `all`.
  assert_eq!(
    view.lines().filter(|l| l.starts_with("- [")).count(),
    all.len(),
    "the view renders exactly the items the buckets carry, and no others"
  );
}
