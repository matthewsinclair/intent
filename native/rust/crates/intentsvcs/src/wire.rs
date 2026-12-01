//! What the CLI and `intentd` say to each other.
//!
//! **IT LIVES HERE FOR THE REASON [`crate::daemon`] LIVES HERE: TWO BINARIES
//! MUST AGREE, AND `intentsvcs` IS THE ONLY CRATE BOTH DEPEND ON.** The CLI
//! serialises a request and the daemon deserialises it; two homes for that
//! shape is a client asking for something the server does not recognise, with
//! nothing comparing the two until a user meets it. The address had this
//! argument first and the protocol inherits it unchanged.
//!
//! **AND IT COSTS NO CRATE A DEPENDENCY, WHICH IS NOT WHY IT WAS PUT HERE BUT
//! IS WHY THE ALTERNATIVE WAS WORSE.** Defining these types in `intentd` would
//! have meant adding `serde` and `serde_json` there -- two more workspace
//! firsts, each owing a written rationale under `AC-08.10` -- to describe a
//! contract the CLI has to understand as well. The dependency question was the
//! symptom; the Highlander violation was the disease.
//!
//! **D56: JSON ONLY, OVER THE SOCKET AND OVER HTTP.** One object per line, the
//! same framing the liveness probe uses, because a daemon that framed its
//! probe one way and its requests another would need two readers on one
//! connection.
//!
//! ## What this is NOT
//!
//! **NOT THE GraphQL FACE, THOUGH IT NOW CARRIES ONE REQUEST TO IT.** The face
//! -- the schema and its resolvers -- is [`crate::graphql`]. This is the
//! envelope that carries a request to a project and an answer back --
//! addressing, binding and failure -- and it is deliberately separable from
//! what is being asked. [`Op::Graphql`](crate::wire::Op::Graphql) is that separation kept rather than
//! broken: ONE op whose payload is a document, answered by ONE value whose
//! shape the GraphQL specification owns, so the envelope learns nothing about
//! fields and a schema change never reaches this file.
//!
//! **AND NOT A SECOND RENDERER.** Nothing here formats anything for a human. A
//! response carries values; the CLI renders them, exactly as it renders the
//! in-process answer, which is what makes the two paths incapable of drifting
//! in their output.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::model::ThreadStatus;

/// One request from a client to the daemon.
///
/// **EVERY REQUEST NAMES ITS PROJECT ROOT, EVEN THOUGH A CONNECTION IS BOUND TO
/// ONE.** The redundancy is deliberate: it lets the daemon REFUSE a request
/// that has wandered to the wrong project rather than serve it against
/// whichever store the connection happened to open. A field that is usually
/// the same as the last one is how a mis-addressed request is caught; omitting
/// it would make the binding unverifiable from the request itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
  /// The project this request is about, as the client resolved it.
  ///
  /// The daemon canonicalises it before use -- two clients naming one project
  /// by different paths must reach one store, and a symlinked or relative root
  /// that opened a second store would be two engines on one database wearing
  /// different names.
  pub root: PathBuf,
  /// What is being asked.
  ///
  /// **FLATTENED, SO THE TAG LANDS AT THE TOP LEVEL AND THE LINE READS THE WAY
  /// A CLIENT WOULD WRITE IT BY HAND:** `{"root":"/p","op":"thread_list"}`.
  /// Without this the internally-tagged enum nests inside its own field and the
  /// real wire form is `{"root":"/p","op":{"op":"thread_list"}}` -- which is
  /// what this actually emitted until a hand-written client tried it. **Both
  /// tests passed while it was wrong**, because both sides of the round trip
  /// used serde, and a comparison whose two ends share a source is an identity
  /// rather than a measurement. The literal below is the control that was
  /// missing.
  #[serde(flatten)]
  pub op: Op,
}

/// What a client is asking for.
///
/// **A NEW OPERATION IS A VARIANT, NEVER AN EDIT.** The daemon matches on this
/// exhaustively, so an operation the server does not know cannot be silently
/// dropped -- it fails to deserialise and is refused by name, which is the
/// behaviour a version skew needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
  /// Every steel thread in the project, in the order the model holds them.
  ThreadList,
  /// Execute one GraphQL document against the project -- the escape hatch
  /// (`AC-00.4`, `AC-09.2`), READS ONLY in 3.0.x.
  ///
  /// **THE ONE OP WHOSE PAYLOAD IS A QUESTION RATHER THAN A NAME, AND THE
  /// REASON IT IS AN OP AT ALL.** Executing a document needs an async runtime
  /// and the CLI carries none (vc, 2026-08-31, under hv's pen): the terminal
  /// and MCP faces both ship the document here and intentd executes it on its
  /// own runtime. **There is no in-process twin**, which is why this variant is
  /// project-scoped request-response and still not a member of the CLI's
  /// `SERVED_BY_DAEMON` -- the dual-path identity claim cannot be made for a
  /// verb with one path, and the CLI declares it under `hatch::DAEMON_ONLY`.
  ///
  /// **`variables` IS ABSENT ON THE WIRE WHEN IT IS `None`**, so the
  /// hand-written line stays what a client would type:
  /// `{"root":"/p","op":"graphql","query":"{ threads { id } }"}`. The document
  /// travels verbatim and is validated by the schema, never here --
  /// `EmptyMutation` is what makes the reads-only bound a property of the face
  /// rather than a check on the envelope.
  Graphql {
    query: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    variables: Option<serde_json::Value>,
  },
  /// Set one field of one addressed entity (`AC-17.1`).
  ///
  /// **THE WRITE DOOR IS DERIVED, NOT ENUMERATED, AND THAT IS THE WHOLE
  /// DESIGN.** There is no `Op::StDone`, no `Op::WpStart`, and there must not
  /// be: a per-verb op is a second home for the mutation surface
  /// [`crate::facade::Facade::set`] already owns, and it goes stale the day a
  /// verb is added -- the failure `AC-17.2` names one layer up for the form's
  /// field set. This op carries an ADDRESS, a FIELD and a VALUE, and what may
  /// be written is decided where it was always decided.
  ///
  /// **IT IS THE SAME DOOR THE IN-PROCESS REALISER USES, WHICH IS WHAT MAKES
  /// `AC-17.1` ASSERTABLE AT ALL.** The criterion wants an edit through EACH
  /// realiser to reach an identical store state. Two doors would make that a
  /// claim about two implementations agreeing; one door makes it a claim about
  /// one implementation reached two ways, and the test diffs the model rather
  /// than comparing renderers for similarity.
  ///
  /// **THE READS-ONLY BOUND WAS NEVER ABOUT WRITES BEING UNWANTED -- IT IS
  /// [`Op::Graphql`]'s BOUND AND IT STAYS.** `EmptyMutation` keeps the
  /// document face reads-only as a property of the SCHEMA, and vc's 2026-08-31
  /// ruling leaves GraphQL mutations UNBUILT -- on architectural grounds and not
  /// a release boundary, the wording having been corrected 2026-09-08 when a
  /// scope claim in it outlived the question it answered. This op is why that ruling
  /// costs nothing: the escape hatch does not become the write path, and the
  /// write path is not a document.
  ///
  /// **`value` IS `serde_json::Value` BECAUSE THE FIELD'S TYPE IS THE
  /// ENTITY'S, NOT THE WIRE'S.** The facade re-parses it against the schema
  /// face and refuses by name; typing it here would put a second copy of the
  /// model's field types on the wire. **A null CLEARS an optional field** and
  /// is refused by name on a required one -- the facade's rule, not a
  /// convention this op invents.
  Set {
    url: String,
    field: String,
    value: serde_json::Value,
  },
  /// One addressed entity as the generic form description every renderer
  /// consumes (`AC-17.6`, `tui-design.md` §10a).
  ///
  /// **IT TAKES A `nav` PATH AND NOT AN `intent://` ADDRESS, WHICH IS THE
  /// OPPOSITE OF [`Op::Set`] AND IS DELIBERATE.** The asymmetry buys the
  /// property `AC-17.12` actually asks for. `Op::Set`'s caller is the thing
  /// doing the editing and already holds an address; **this op's caller is a
  /// BROWSER, and all a browser has is its own URL.** Handing it an address
  /// instead would mean the page turning `/thread/ST0056` into
  /// `intent:///threads/ST0056` itself -- a singular-to-plural mapping, which
  /// is DOMAIN KNOWLEDGE, in the renderer, which is the one thing §10a says a
  /// renderer must never acquire. The daemon resolves the path with
  /// [`crate::nav::View::parse`] and [`crate::nav::entity_for_item`], **the
  /// same two functions the terminal walks**, so the two faces agree about what
  /// a path names by construction rather than by two people reading §9.
  ///
  /// **IT EXISTS BECAUSE THE ESCAPE HATCH STRUCTURALLY CANNOT SERVE IT.**
  /// §10a's diagram says *GraphQL / JSON, one output contract*, which reads as
  /// though a `form(url:)` field on the schema would do -- and it would have
  /// cost nothing to add. [`Op::Graphql`] has NO IN-PROCESS TWIN, which is why
  /// it is `DAEMON_ONLY` and not a member of the CLI's `SERVED_BY_DAEMON`;
  /// `AC-17.6` asks that `edit` and `browse` reach ONE MODEL through ONE
  /// SERVICE, and a door with one path cannot carry a claim about two agreeing.
  /// **This op is answered by the same [`crate::form::triples`] the in-process
  /// realiser already calls**, so the agreement is one function reached two
  /// ways rather than two implementations that match today.
  ///
  /// **NOT A MEMBER OF `SERVED_BY_DAEMON`, AND IT COULD NOT BE.** That table
  /// is a `const` mapping a CLI verb path to a payload-free op; a `String`
  /// field is not const-constructible, and there is no `intent form` verb for
  /// the left column anyway. Its consumers are the browser and the menubar,
  /// which reach the daemon directly. [`Op::Set`] is absent for both reasons
  /// too, which is the check that this one is not special.
  ///
  /// **THE DESCRIPTION IS RESOLVED SERVER-SIDE AND CARRIES NO DOMAIN.** The
  /// renderer receives `{entity, title, fields}` and never sees the form DSL,
  /// so what makes a renderer generic is the wire boundary rather than the
  /// discipline of whoever writes the next one.
  Form { view: String },
  /// The projects this daemon has opened, and whether their roots still exist.
  ///
  /// **NOT SCOPED TO ONE PROJECT, WHICH IS WHY IT IS ANSWERED WITHOUT BINDING
  /// TO ONE.** `AC-08.1` requires a moved or deleted root to surface rather
  /// than crash, and something has to be able to ask across projects for that
  /// to be visible at all.
  Registry,
  /// A text search over this project's index (`AC-22.3`).
  ///
  /// **IT CARRIES THE OWNER'S TYPES RATHER THAN A SECOND SPELLING OF THEM.**
  /// `SearchQuery` and `SearchAnswer` live in `crate::search`, which owns the
  /// envelope; re-declaring their shape here would mint a second contract that
  /// agrees today and drifts the first time a tier is added. Same reasoning as
  /// [`Op::Graphql`] carrying one value rather than two fields.
  ///
  /// **AND IT IS WHY THE DAEMON ROSTER GREW A CONSTRUCTOR.**
  /// `serving_op_from_name` admitted only payload-free variants, because a
  /// roster projected from a static table has nothing to fill a payload with.
  /// This op's payload comes from the parsed command line, so the table
  /// declares the NAME and the code builds the op (vc's ruling, 2026-09-12) --
  /// which keeps the one roster and the load-time refusal of an undeclared
  /// `serving_op`, rather than giving search a private route no roster test can
  /// see.
  Search {
    query: String,
    ask: crate::search::SearchQuery,
  },
  /// Turn this connection into a live feed of the project's changes (`D20`,
  /// `AC-08.6`).
  ///
  /// **IT CHANGES THE CONNECTION'S MODE, WHICH IS WHY IT IS NOT SERVED LIKE
  /// EVERY OTHER OP.** A request connection is a sequence of question-and-
  /// answer pairs; this one answers once, with [`Response::Subscribed`], and
  /// then writes [`Event`] lines until one side goes away. **A client must
  /// therefore stop asking questions on this connection** -- the daemon is no
  /// longer reading it.
  Subscribe,
  /// Ask the daemon to stop.
  ///
  /// **THE PRIMARY PATH FOR `intent daemon stop`, AND IT EXISTS TO REMOVE A
  /// RACE RATHER THAN TO SAVE A SIGNAL** (vc, 2026-08-30). Signalling requires
  /// a third party to learn the daemon's pid and then act on it, and the pid
  /// can stop being the daemon's between the two. **Asking over the wire has no
  /// such window: the daemon shuts ITSELF down, so the thing acting and the
  /// thing being acted on are the same process.**
  ///
  /// **IT DOES NOT REPLACE THE SIGNAL AND MUST NOT.** `launchd` sends `SIGTERM`
  /// regardless, and a wedged daemon will not answer its own socket -- which is
  /// exactly when stopping it matters most. Wire first, signal as the fallback.
  Shutdown,
  /// Which build this daemon is (issue `0235`).
  ///
  /// **ANSWERED WITHOUT BINDING, FOR [`Op::Registry`]'s REASON**: it is a
  /// question about the daemon rather than about any project. It exists
  /// because the daemon knew the answer all along -- its commit is embedded at
  /// build time -- and a running image could not be asked for it, so a restart
  /// that relaunched a stale binary read exactly like one that picked up a fix.
  Build,
  /// Every Claude Code session on this host, joined to the project and node
  /// each stands in (ST0086 WP-02).
  ///
  /// **ANSWERED WITHOUT BINDING, FOR [`Op::Registry`]'s REASON**: the estate
  /// is the host's, not any project's, and the page that asks for it is the
  /// one an operator opens when they cannot tell which project is stuck. The
  /// answer is [`crate::estate::host_status`], the reader `intent estate
  /// status` calls, so the two faces render one value.
  EstateStatus,
}

/// Ops the daemon answers WITHOUT reaching a project's store, and which
/// therefore never increment that project's dispatched-op count.
///
/// **DECLARED HERE RATHER THAN IMPLIED BY A BRANCH IN THE DISPATCHER** (vc's
/// ruling, 2026-08-30). Two consumers need this fact and neither may re-derive
/// it: `intentd` must not count these, and the conformance harness must not
/// expect them to. **An exemption that lives only in control flow is the
/// prose-only exclusion with worse visibility** -- no instrument can tell it
/// from an oversight, and a future op landing on the non-counting path would
/// leave the harness's partition quietly open.
///
/// **[`Op::Registry`] IS HERE FOR A REASON THE COUNTER ITSELF CREATES.** The
/// harness reads the registry to take its before-and-after delta, so a counting
/// registry would move the number it is measuring -- the instrument perturbing
/// its own subject.
pub const UNCOUNTED: &[Op] = &[
  Op::Registry,
  Op::Subscribe,
  Op::Shutdown,
  Op::Build,
  Op::EstateStatus,
];

/// One thread, as much of it as a listing needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreadSummary {
  pub id: String,
  pub title: String,
  /// **THE TYPE, NOT A STRING, SO THE WIRE MINTS NO THIRD SPELLING.**
  /// [`ThreadStatus`] already owns two vocabularies for two audiences -- serde's
  /// kebab-case for `thread.json` and `display()` for a person -- and that
  /// separation was earned: the human spelling used to exist twice, in
  /// `views.rs` and `render.rs`, each held in place by its own test against its
  /// own literals so neither could see the other. A `String` here would be a
  /// third home with the same defect available, and the renderer at the far end
  /// would have to parse words back into a type it could have been handed.
  pub status: ThreadStatus,

  /// When the thread was created.
  ///
  /// **CARRIED BECAUSE THE RENDERER RENDERS IT, NOT BECAUSE A LISTING MIGHT
  /// WANT IT.** `AC-08.2` requires the in-process and daemon paths to return
  /// IDENTICAL results over the verb surface, and `st_rows` puts this column in
  /// the table -- **so a wire that cannot carry it makes the identity claim
  /// unsatisfiable by construction.** The field is a consequence of the
  /// criterion rather than a convenience (vc, 2026-08-30).
  pub created: String,
  /// When the thread completed, where it has.
  ///
  /// `Option` rather than an empty string, because the renderer's
  /// `unwrap_or_default` is a RENDERING decision and the wire must not make it
  /// first -- a thread completed on no date and a thread not completed would
  /// otherwise arrive identical.
  pub completed: Option<String>,
}

impl ThreadSummary {
  /// The thread's id as every table shows it (ST0095 AC-10.3): a hashed thread
  /// by its short form, an ordinal as it is stored. The wire carries the stored
  /// id, and the short form is read from it here, in the library, so no face
  /// spells it. Both builders write a typed id's stored form, so an id that
  /// does not read as one is a damaged summary, and it is refused rather than
  /// printed as if it were an id.
  pub fn shown_id(&self) -> Result<String, crate::id::Refusal> {
    crate::id::ThreadId::parse(&self.id)
      .map(|id| id.shown())
      .map_err(|e| crate::id::Refusal {
        message: format!(
          "the thread list carried `{}`, which is not a thread id ({e})",
          self.id
        ),
        remedy: "run `intent doctor`, which names a thread record the store cannot read"
          .to_string(),
      })
  }
}

/// One project the daemon has opened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegisteredProject {
  /// The canonical root, as the daemon holds it.
  pub root: PathBuf,
  /// **DOES THE ROOT STILL EXIST?** A registered project whose directory has
  /// been moved or deleted is a STATE the operator needs reported, never a
  /// panic and never a silent omission from the list. `AC-08.1` names exactly
  /// this, and a listing that quietly dropped the missing ones would satisfy
  /// the words while hiding the thing they were written for.
  pub root_exists: bool,
  /// How many ops this daemon has DISPATCHED to this project's store.
  ///
  /// **THE DISCRIMINATOR `AC-08.2` RESTS ON, AND IT COUNTS DISPATCHES -- NEVER
  /// CONNECTIONS AND NEVER LIVENESS PROBES.** A harness comparing an
  /// in-process route against a daemon route agrees with itself by construction
  /// wherever the CLI falls through, so "both answered" cannot tell a working
  /// client from one that routes nothing. Reading this before and after a single
  /// verb gives per-verb attribution with no per-verb wire surface: a served
  /// verb moves it by exactly 1, an unserved verb leaves it untouched, and
  /// **the second arm is what proves fallthrough is fallthrough rather than a
  /// silent route.**
  ///
  /// **IF THE PROBE INCREMENTED THIS, EVERY FALLTHROUGH WOULD INCREMENT AND THE
  /// INSTRUMENT WOULD BE VACUOUS AGAIN** -- the exact defect it exists to catch,
  /// one layer down, arriving through the mechanism built to avoid it. See
  /// [`UNCOUNTED`].
  pub dispatched: u64,
  /// How many times this daemon has re-read this project from disk because its
  /// tree changed (`AC-08.5`).
  ///
  /// **A SECOND COUNTER RATHER THAN A WIDER FIRST ONE, BECAUSE THEY ANSWER
  /// DIFFERENT QUESTIONS AND ONE OF THEM IS LOAD-BEARING ELSEWHERE.**
  /// [`RegisteredProject::dispatched`] is `AC-08.2`'s discriminator -- *did the
  /// CLIENT route?* -- and a watcher-driven ingest landing inside a harness's
  /// before-and-after bracket would report `+2` for a single verb and make that
  /// test flake against a mechanism it knows nothing about. Merging them would
  /// have been one field and two meanings.
  ///
  /// **AND WITHOUT IT `AC-08.5` HAS NO OBSERVABLE FOR ITS OWN ADJECTIVES.**
  /// *Debounced* means a burst of writes produces FEWER ingests than writes,
  /// and *gitignore-aware* means a change to an ignored path produces NONE --
  /// both are claims about how many times something happened, and neither can
  /// be seen from the store's contents. **The self-triggering loop is the
  /// sharpest case**: an ingest writes `intent/.cache/intent.db`, inside the
  /// watched tree, so a watcher that ignored scope would ingest forever on an
  /// idle machine -- and the store's ANSWERS would be correct throughout.
  pub ingested: u64,
  /// **IS THIS DAEMON WATCHING THIS PROJECT'S TREE?**
  ///
  /// **IT EXISTS SO THAT THE CLI'S SYNC CARVE-OUT CAN ASK THE QUESTION IT IS
  /// ACTUALLY ABOUT.** The prohibition is that two sync engines must not both
  /// watch and both ingest one tree -- a statement about THIS project -- and
  /// the client could only ask *is any daemon alive?*, which is a strictly
  /// wider question. **A predicate answering a wider question than its rule
  /// refuses runs the rule has no reason to refuse**: `intent sync` on project
  /// B was declined because a daemon three directories away had project A open.
  ///
  /// The daemon has always known: `Registry` holds each project's watch
  /// beside its handle, so its lifetime is the registration's. What was missing
  /// was any way to ASK, and a fact the answering side knows and the asking
  /// side cannot reach is not a design boundary, it is an omission.
  ///
  /// **`false` HERE MEANS SERVED-AND-NOT-WATCHED, WHICH IS A REAL AND
  /// DELIBERATE STATE** rather than a placeholder: a project whose watcher
  /// failed to start is still served, because watching is an enhancement to a
  /// store that is correct without it. Such a project has no second engine on
  /// its tree, so the carve-out has nothing to refuse.
  pub watched: bool,
  /// **IS THIS PROJECT IN THE OPERATOR'S PROJECT REGISTRY?** (ST0074 `AC-03.4`)
  ///
  /// A listed project the daemon has not opened is reported too, with nothing
  /// dispatched and nothing watched: listing never opens a store, so a picker can
  /// offer every known project without the daemon holding all of them.
  /// `default` so a client reading an older daemon's answer sees `false`.
  #[serde(default)]
  pub listed: bool,
}

/// What the daemon answers.
///
/// **FAILURE IS A VARIANT AND NOT A SEPARATE CHANNEL**, because a client
/// reading one line has to get an answer or nothing, and "nothing" is already
/// spoken for -- it is what a dead daemon looks like. An error that arrived as
/// a closed connection would be indistinguishable from the daemon dying
/// mid-request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Response {
  /// The threads a [`Op::ThreadList`] found.
  Threads { threads: Vec<ThreadSummary> },
  /// The answer to an [`Op::Graphql`]: the spec-shaped `{data, errors}` object
  /// exactly as the face serialised it.
  ///
  /// **ONE VALUE, NOT TWO FIELDS, BECAUSE THE SHAPE HAS AN OWNER AND IT IS NOT
  /// THIS MODULE.** Splitting `data` from `errors` here would mint a third
  /// spelling of a response the GraphQL specification already fixes and every
  /// client already parses. A schema-side refusal -- a mutation document
  /// against `EmptyMutation`, an unknown field -- travels INSIDE this value on
  /// the spec's own channel: it is an answer about the document, not a failure
  /// to serve, so it is never [`Response::Error`].
  Graphql { response: serde_json::Value },
  /// What a [`Op::Set`] DID, in the projection
  /// [`crate::facade::outcome_json`] renders.
  ///
  /// **THE NOTES TRAVEL WITH THE ACT, WHICH IS WHY THIS IS NOT A BARE
  /// BOOLEAN.** `Outcome::MovedWith` exists so a non-CLI caller cannot skip a
  /// warning in silence, and a wire response carrying only *did it move* would
  /// be exactly that caller. The projection is the one the MCP face already
  /// answers with, shared rather than re-spelled: two machine faces mapping
  /// one `Outcome` from two places is how they come to disagree about what a
  /// note is.
  ///
  /// **UNTYPED HERE ON PURPOSE.** The alternative is a wire-local mirror of
  /// `Outcome` and `Note`, which is a second home for both, in the crate whose
  /// job is to not have one.
  ///
  /// `written` is what the write landed, as [`crate::facade::written_json`]
  /// renders it (issue 0624), drained from the daemon's long-lived facade so
  /// the next request does not inherit it.
  Set {
    outcome: serde_json::Value,
    written: serde_json::Value,
  },
  /// The generic form description an [`Op::Form`] resolved.
  ///
  /// **`fields` IS [`crate::form::Triple`] ITSELF, NOT A WIRE-LOCAL MIRROR OF
  /// IT.** A second struct with the same five members is the exact shape this
  /// crate exists to refuse: the renderers agree because ONE derivation feeds
  /// them, and re-declaring its output here would put a copy of the row
  /// vocabulary on the wire that could drift from the one the TUI reads.
  ///
  /// **`entity` IS THE INSTANCE, NOT THE KIND** -- `ST0056`, not `thread` --
  /// which is §10a's own example and is what a heading needs. It is the id in
  /// its shown form, as every face prints one: `ST0056` or `ST3f9a2c1`, never
  /// a git-style id's stored sixteen hex (ST1c2db93 close sweep, A 1.6). The
  /// web shell only displays it, so no client reads it back. The KIND is
  /// deliberately absent: the caller named it in the url it sent, so putting
  /// it in the answer would be the response restating the question.
  Form {
    entity: String,
    title: String,
    fields: Vec<crate::form::Triple>,
  },
  /// The projects a [`Op::Registry`] found.
  Registry { projects: Vec<RegisteredProject> },
  /// The envelope an [`Op::Search`] found, exactly as `search_all` built it.
  ///
  /// **ONE VALUE, NOT THE TYPED ENVELOPE, AND FOR [`Response::Graphql`]'s OWN
  /// REASON.** A hit carries `score: f64`, and `Response` derives `Eq` -- which
  /// a raw `f64` cannot satisfy, because Rust's float admits NaN.
  /// `serde_json::Value` can, because JSON has no NaN, which is why
  /// `serde_json::Number` implements `Eq` by hand. So the envelope travels as
  /// the JSON its owner produced: one serialisation, by `crate::search`, and no
  /// second spelling of a shape this module does not own.
  ///
  /// **`complete` DOES NOT SURVIVE THE JOURNEY AS A VALUE, AND THAT IS THE
  /// POINT.** `IndexFreshness` computes it from `skipped` and `stale`, and its
  /// hand-written `Deserialize` recomputes it when the caller reads this back
  /// into the envelope rather than trusting what arrived -- so a peer cannot
  /// send a `complete: true` that contradicts the lists beside it.
  Search { answer: serde_json::Value },
  /// What an [`Op::Build`] asked: this running image's version and commit,
  /// read from what the binary embedded, so `dirty-` and `unknown` survive.
  Build { version: String, commit: String },
  /// The estate an [`Op::EstateStatus`] read, as [`Response::estate_status`]
  /// serialised it.
  ///
  /// **ONE VALUE, FOR [`Response::Search`]'s REASON.** The schema
  /// ([`crate::estate::STATUS_SCHEMA`]) is owned by `crate::estate`, whose
  /// type is written and never read back, and `census.load` is three `f64`s,
  /// which `Eq` cannot carry. So the value travels as the JSON its owner
  /// produced.
  ///
  /// `path_line` is the page's path line ([`crate::nav::path_line`]) when the
  /// answer is an estate page's form, set by [`Response::on_page`], and is
  /// absent for an [`Op::EstateStatus`], which is no page (STae4f787, ic-3).
  /// It is boxed so that the answer stays small: each `Result<_, Response>`
  /// in intentd carries the whole enum (`clippy::result_large_err`).
  EstateStatus {
    status: serde_json::Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    path_line: Option<Box<crate::nav::PathLine>>,
  },
  /// The estate's todo view as the Desk last wrote it (STae4f787, WP
  /// b1805650), from [`Response::estate_todo`]: `todo` is the view file whole,
  /// with its `written_at`, and `taken_at` is when intentd read it.
  ///
  /// **ONE VALUE, FOR [`Response::EstateStatus`]'s REASON**: the schema
  /// (`crate::estate::todo::SCHEMA`) is its owner's, and the file travels as
  /// the JSON its writer produced.
  ///
  /// `path_line` is the page's path line, boxed, as on
  /// [`Response::EstateStatus`].
  EstateTodo {
    todo: serde_json::Value,
    taken_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    path_line: Option<Box<crate::nav::PathLine>>,
  },
  /// This connection is now a feed (`AC-08.6`).
  ///
  /// **THE SUBSCRIPTION IS ACKNOWLEDGED BEFORE ANY EVENT ARRIVES, AND THE
  /// ACKNOWLEDGEMENT CARRIES THE `project_id`.** Without it a client cannot
  /// distinguish *subscribed to a quiet project* from *the daemon did not
  /// understand the request and is about to close* -- two states with identical
  /// observable behaviour, which is silence. And every event names a project by
  /// id rather than by path (`D20`), so a subscriber that never learned the id
  /// would receive events it could not attribute.
  Subscribed { project_id: String },
  /// The daemon has accepted [`Op::Shutdown`] and will stop.
  ///
  /// **SENT BEFORE THE PROCESS GOES, WHICH IS THE WHOLE CONTRACT.** A daemon
  /// that stopped first and replied never would be indistinguishable, to the
  /// client, from one that died mid-request -- and `intent daemon stop` would
  /// have to report "it either worked or it crashed".
  Stopping,
  /// The request was understood and could not be served.
  ///
  /// **IT CARRIES A REMEDY BECAUSE EVERY OTHER REFUSAL IN THIS ESTATE DOES.**
  /// A daemon-side failure that reached the operator without one would be the
  /// only error in the tool that says what went wrong and not what to do, and
  /// it would arrive at exactly the moment they have least context: something
  /// they cannot see failed in a process they did not start.
  Error { message: String, remedy: String },
}

impl Response {
  /// The envelope, serialised by the module that owns it.
  ///
  /// **THE DAEMON DOES NOT SERIALISE THIS ITSELF, AND THE REASON IS NOT
  /// TIDINESS.** `intentd` has no `serde_json` dependency, and adding one so a
  /// handler could call `to_value` would mean a new third-party crate in the
  /// daemon's manifest -- with a written rationale under `AC-08.10` -- to do a
  /// job the envelope's own crate already does. It would also put a second
  /// place that decides how a `SearchAnswer` becomes JSON, next to
  /// `report_search`'s `--json`, which is the drift this constructor exists to
  /// prevent.
  ///
  /// A failure here is a fault in the build rather than in the project: the
  /// envelope is plain data, so this returns the refusal rather than panicking
  /// on a path a daemon is serving.
  pub fn search(answer: &crate::search::SearchAnswer) -> Response {
    match serde_json::to_value(answer) {
      Ok(value) => Response::Search { answer: value },
      Err(cause) => Response::error(
        format!("the search answer could not be serialised: {cause}"),
        "this is a fault in this build rather than in the project. Run `intent search` without `--daemon` to answer it in your own process.",
      ),
    }
  }

  /// The estate, or the reader's refusal with its remedy, serialised here for
  /// [`Response::search`]'s reason: `intentd` has no `serde_json`.
  pub fn estate_status(
    read: Result<crate::estate::EstateStatus, crate::estate::EstateError>,
  ) -> Response {
    use crate::remedy::Remedy;
    match read.map(|status| serde_json::to_value(&status)) {
      Ok(Ok(value)) => Response::EstateStatus {
        status: value,
        path_line: None,
      },
      Ok(Err(cause)) => Response::error(
        format!("the estate could not be serialised: {cause}"),
        "this is a fault in this build rather than in the estate. Run `intent estate status` to read it in your own process.",
      ),
      Err(refusal) => Response::error(refusal.to_string(), refusal.remedy()),
    }
  }

  /// The estate's todo view as the Desk last wrote it, or why it cannot be
  /// served with its remedy: before the first update, that the Desk runs
  /// `intent estate todo update`.
  pub fn estate_todo(
    read: Result<crate::estate::todo::ServedView, crate::estate::EstateError>,
  ) -> Response {
    use crate::remedy::Remedy;
    match read {
      Ok(view) => Response::EstateTodo {
        todo: view.todo,
        taken_at: view.taken_at,
        path_line: None,
      },
      Err(refusal) => Response::error(refusal.to_string(), refusal.remedy()),
    }
  }

  /// The answer to an estate page's form, with that page's path line from
  /// [`crate::nav::path_line`] (STae4f787, ic-3). The page draws its last
  /// segment and that segment's link from it, so it learns no address
  /// grammar and holds no address written by hand. Any other answer, a
  /// refusal included, comes back as it went in.
  pub fn on_page(self, view: &crate::nav::View) -> Response {
    let line = crate::nav::path_line(view).map(Box::new);
    match self {
      Response::EstateStatus { status, .. } => Response::EstateStatus {
        status,
        path_line: line,
      },
      Response::EstateTodo { todo, taken_at, .. } => Response::EstateTodo {
        todo,
        taken_at,
        path_line: line,
      },
      other => other,
    }
  }

  /// Build a refusal, so the two fields are never assembled ad hoc at a call
  /// site and one of them forgotten.
  pub fn error(message: impl Into<String>, remedy: impl Into<String>) -> Response {
    Response::Error {
      message: message.into(),
      remedy: remedy.into(),
    }
  }
}

/// What a subscriber is told (`D20`, `AC-08.6`).
///
/// **EXACTLY TWO VARIANTS IN 3.0.0, AND THAT IS A RATIFIED CEILING RATHER THAN
/// A STARTING POINT.** D20: *3.0.0 subscriptions are exactly two --
/// `projectChanged(project_id)` and `fileChanged(project_id, path)`. Nothing
/// more ships until a consumer (TUI/bus) exists to need it.* A third variant is
/// a decision, so `subscriptions_are_exactly_the_two_d20_names` asserts the
/// count and adding one is a red test rather than a quiet widening.
///
/// **THE TWO ARE NOT REDUNDANT AND THE DIFFERENCE IS WHICH LAYER MOVED.**
/// [`Event::FileChanged`] says the DISK moved and is emitted by the watcher,
/// which is the thing that knows the paths. [`Event::ProjectChanged`] says the
/// MODEL moved and is emitted by the store thread after an ingest completes,
/// which is the only place that knows the re-read finished. A subscriber
/// redrawing from the store wants the second; one mirroring files wants the
/// first. **Collapsing them into one event would deliver `the model changed`
/// before it had.**
///
/// **EVENTS NAME A PROJECT BY `project_id`, NEVER BY ROOT** (D20's own
/// spelling). A root is where a project sits today and moves; the id is what it
/// is. `AC-08.1` exists because roots move out from under this daemon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
  /// The project's model was re-read after its tree changed.
  ProjectChanged { project_id: String },
  /// One in-scope file changed on disk.
  FileChanged { project_id: String, path: PathBuf },
}

/// Render a value as one newline-terminated JSON line.
///
/// **THE FRAMING IS WRITTEN ONCE AND BOTH ENDS CALL IT.** A newline appended by
/// hand at one end and forgotten at the other is a reader that blocks forever
/// on a response that was fully sent -- the failure looks like a hung daemon
/// and is a missing byte.
pub fn frame<T: Serialize>(value: &T) -> Result<Vec<u8>, serde_json::Error> {
  let mut out = serde_json::to_vec(value)?;
  out.push(b'\n');
  Ok(out)
}

/// Read one framed request, or a refusal that can be sent straight back.
///
/// **THE PARSE LIVES WITH THE FRAMING, FOR THE FRAMING'S REASON.** A caller
/// doing its own `serde_json::from_slice` would have to invent the refusal
/// message too, and the message for an unrecognised operation is the one place
/// a version skew becomes legible to a human -- so it is written once, here,
/// beside the enum whose variants define what is recognised.
///
/// **AND IT KEEPS `serde_json` OUT OF THE DAEMON'S MANIFEST**, which is not the
/// reason but is the confirmation: a crate that never names the format is a
/// crate that cannot grow a second opinion about it.
pub fn parse_request(line: &[u8]) -> Result<Request, Response> {
  serde_json::from_slice(line.trim_ascii_end()).map_err(|e| {
    Response::error(
      format!("this request could not be read: {e}"),
      "the daemon accepts one JSON object per line. An operation this daemon does not recognise is refused rather than guessed at -- if the client is newer than the daemon, restart the daemon so the pair match.",
    )
  })
}

/// The daemon said something this build cannot read.
///
/// **A TYPE RATHER THAN A `String`, WHICH THE RUST CRITIC IS RIGHT ABOUT AND
/// THE FIRST DRAFT GOT WRONG.** `IN-RS-CODE-004` refuses a stringly-typed error
/// in a library API, and the reason bites here specifically: the caller is the
/// CLI, which has to decide an exit code and a remedy, and a `String` forces it
/// to either re-parse prose or invent its own advice. The sibling
/// [`parse_request`] already returned a structured [`Response`]; this returning
/// text was an asymmetry with no argument behind it.
#[derive(Debug, Error)]
#[error("the daemon's answer could not be read: {source}")]
pub struct UnreadableResponse {
  #[source]
  source: serde_json::Error,
}

impl crate::remedy::Remedy for UnreadableResponse {
  fn remedy(&self) -> String {
    "this build and the running intentd disagree about the response format, which happens when one of the pair has been upgraded and the other has not. Stop the daemon and start it again from the same build as this CLI.".to_string()
  }
}

/// Read one framed response.
///
/// The client's half of [`parse_request`]. A daemon that answered something
/// this build cannot read is a version skew, and it is reported as one rather
/// than as a parse error the operator has to interpret.
pub fn parse_response(line: &[u8]) -> Result<Response, UnreadableResponse> {
  serde_json::from_slice(line.trim_ascii_end()).map_err(|source| UnreadableResponse { source })
}

/// Read one framed event from a subscription (`AC-08.6`).
///
/// **THE SUBSCRIBER'S HALF OF [`parse_response`], AND IT IS HERE FOR THE REASON
/// THE FRAMING IS HERE.** A client reading a feed with its own
/// `serde_json::from_slice` would own a second opinion about what an event line
/// is -- the trailing newline, what an unreadable line means, whether a version
/// skew is a parse error or a skew -- and the first consumer to hand-roll it
/// was this estate's own test, which is exactly how a wire grows two readers.
///
/// It shares [`UnreadableResponse`] deliberately: a line this build cannot read
/// on a feed means the same thing it means on a reply, and inventing a second
/// error type would give the same version skew two remedies.
pub fn parse_event(line: &[u8]) -> Result<Event, UnreadableResponse> {
  serde_json::from_slice(line.trim_ascii_end()).map_err(|source| UnreadableResponse { source })
}

/// Ask a daemon one question and read its answer.
///
/// **THE ROUND TRIP LIVES BESIDE THE FRAMING, WHICH IS THE SAME ARGUMENT THAT
/// PUT THE FRAMING HERE.** A caller doing its own connect-write-read would own
/// a third opinion about the wire -- the deadline, the newline, what a closed
/// connection means -- and the failure when those drift is a client that hangs
/// rather than one that errors.
///
/// **A CLOSED CONNECTION IS A FAULT, NOT AN EMPTY ANSWER.** Reading zero bytes
/// means the daemon accepted and went away, which is exactly what a crash looks
/// like; treating it as "no result" would report a dead daemon as a project
/// with nothing in it.
pub fn ask(endpoint: &crate::daemon::Endpoint, request: &Request) -> Result<Response, AskError> {
  use std::io::{BufRead, BufReader, Write};

  let framed = frame(request).map_err(AskError::Unsendable)?;
  let mut stream = connect(endpoint).map_err(AskError::Unreachable)?;
  stream.write_all(&framed).map_err(AskError::Unreachable)?;
  stream.flush().map_err(AskError::Unreachable)?;

  let mut line = Vec::new();
  BufReader::new(&mut stream)
    .read_until(b'\n', &mut line)
    .map_err(AskError::Unreachable)?;

  if line.is_empty() {
    return Err(AskError::ClosedWithoutAnswering);
  }
  parse_response(&line).map_err(AskError::Unreadable)
}

/// A connected stream, whichever transport carried it.
///
/// **ONE ROUND TRIP RATHER THAN ONE PER TRANSPORT, WHICH IS THIS FUNCTION'S OWN
/// DOC COMMENT APPLIED TO ITSELF.** The first build wrote the deadline, the
/// write, the flush and the read once per [`crate::daemon::Endpoint`] variant --
/// two opinions about the wire inside the function that exists so callers do not
/// have one. They agreed on the day they were written, which is the only day
/// duplicated code ever does, and the failure when they stop is a client that
/// behaves differently depending on which transport it happened to reach.
///
/// **THE TRANSPORT-SPECIFIC PART IS THE CONNECT AND NOTHING ELSE**, so that is
/// all that stays behind a `match`.
fn connect(endpoint: &crate::daemon::Endpoint) -> Result<Box<dyn ReadWrite>, std::io::Error> {
  match endpoint {
    crate::daemon::Endpoint::Unix(path) => {
      let stream = std::os::unix::net::UnixStream::connect(path)?;
      stream.set_read_timeout(Some(REQUEST_DEADLINE))?;
      Ok(Box::new(stream))
    }
    crate::daemon::Endpoint::Tcp(addr) => {
      let stream = std::net::TcpStream::connect(*addr)?;
      stream.set_read_timeout(Some(REQUEST_DEADLINE))?;
      Ok(Box::new(stream))
    }
  }
}

/// Both halves of a connection, so one body can drive either transport.
trait ReadWrite: std::io::Read + std::io::Write {}
impl<T: std::io::Read + std::io::Write> ReadWrite for T {}

/// How long a request may take before the client gives up.
///
/// **MUCH LONGER THAN THE LIVENESS PROBE'S, AND THE DIFFERENCE IS THE POINT.**
/// The probe's 250ms asks *is anything there*, where a wrong answer costs one
/// redundant in-process run. This asks *do the work*, where giving up early
/// abandons a request the daemon may already have committed. A read this slow
/// means the store is genuinely busy, and waiting is the correct response to
/// that.
const REQUEST_DEADLINE: std::time::Duration = std::time::Duration::from_secs(120);

/// Why a request to the daemon did not produce an answer.
#[derive(Debug, Error)]
pub enum AskError {
  /// The request could not be serialised. A fault in this build.
  #[error("this request could not be serialised: {0}")]
  Unsendable(#[source] serde_json::Error),
  /// The daemon could not be reached, or went silent mid-request.
  #[error("intentd could not be reached: {0}")]
  Unreachable(#[source] std::io::Error),
  /// The daemon accepted the connection and closed it without answering.
  #[error("intentd accepted the request and closed the connection without answering")]
  ClosedWithoutAnswering,
  /// The daemon answered something this build cannot read.
  #[error("{0}")]
  Unreadable(#[source] UnreadableResponse),
}

impl crate::remedy::Remedy for AskError {
  fn remedy(&self) -> String {
    match self {
      AskError::Unsendable(_) => {
        "this is a fault in the CLI rather than in the project or the daemon.".to_string()
      }
      AskError::Unreachable(_) => {
        "the daemon answered the liveness probe a moment ago and is not answering now, so it has stopped or is no longer reachable. Run `intent daemon status`; with no daemon running, this command executes in-process.".to_string()
      }
      AskError::ClosedWithoutAnswering => {
        "the daemon took the request and died before replying, which its log will name. Restart it with `intent daemon run`, and note the request may or may not have been applied -- check before retrying anything that writes.".to_string()
      }
      AskError::Unreadable(inner) => inner.remedy(),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_framed_value_ends_in_exactly_one_newline() {
    let framed = frame(&Op::Registry).expect("serialisable");
    assert_eq!(framed.iter().filter(|b| **b == b'\n').count(), 1);
    assert!(framed.ends_with(b"\n"));
  }

  #[test]
  fn the_build_question_and_its_answer_have_the_hand_written_shape() {
    // Issue `0235`. Typed out rather than round-tripped, for the reason the
    // test below gives: serde agreeing with itself is not a wire form.
    let line = br#"{"root":"/tmp/project","op":"build"}"#;
    let parsed: Request = serde_json::from_slice(line).expect("the build line parses");
    assert_eq!(parsed.op, Op::Build);
    assert!(
      UNCOUNTED.contains(&Op::Build),
      "a question about the daemon must not count as a project's dispatch"
    );

    let answer = Response::Build {
      version: "3.0.0".to_string(),
      commit: "dirty-abc".to_string(),
    };
    assert_eq!(
      serde_json::to_string(&answer).expect("serialisable"),
      r#"{"result":"build","version":"3.0.0","commit":"dirty-abc"}"#
    );
  }

  #[test]
  fn the_estate_question_and_its_answer_have_the_hand_written_shape() {
    // ST0086 WP-02, the shape agreed with ic for the estate page.
    let line = br#"{"root":"/tmp/project","op":"estate_status"}"#;
    let parsed: Request = serde_json::from_slice(line).expect("the estate line parses");
    assert_eq!(parsed.op, Op::EstateStatus);
    assert!(
      UNCOUNTED.contains(&Op::EstateStatus),
      "a question about the host must not count as a project's dispatch"
    );

    let answer = Response::EstateStatus {
      status: serde_json::json!({"schema": crate::estate::STATUS_SCHEMA}),
      path_line: None,
    };
    assert_eq!(
      serde_json::to_string(&answer).expect("serialisable"),
      r#"{"result":"estate_status","status":{"schema":"intent/estate-status@1"}}"#
    );
  }

  /// An estate page's form carries the page's path line, and its last
  /// segment links to the other page; the op answer, which is no page,
  /// carries none (STae4f787, ic-3).
  #[test]
  fn an_estate_pages_answer_carries_its_path_line_and_the_op_answer_does_not() {
    use crate::nav::View;
    let status = || Response::EstateStatus {
      status: serde_json::json!({"schema": crate::estate::STATUS_SCHEMA}),
      path_line: None,
    };
    let page = serde_json::to_value(status().on_page(&View::Estate)).expect("serialisable");
    assert_eq!(
      page["path_line"],
      serde_json::json!({"item": "status", "next": {"item": "todo", "path": "/estate/todo"}})
    );
    let todo = Response::EstateTodo {
      todo: serde_json::json!({}),
      taken_at: "2026-12-01T10:00:00Z".to_string(),
      path_line: None,
    };
    let page = serde_json::to_value(todo.on_page(&View::EstateTodo)).expect("serialisable");
    assert_eq!(
      page["path_line"],
      serde_json::json!({"item": "todo", "next": {"item": "status", "path": "/estate/status"}})
    );
    let op = serde_json::to_value(status()).expect("serialisable");
    assert!(
      op.get("path_line").is_none(),
      "the op answer is no page: {op}"
    );
    let refusal = Response::error("no view yet", "run it").on_page(&View::EstateTodo);
    assert!(
      matches!(refusal, Response::Error { .. }),
      "a refusal comes back as it went in"
    );
  }

  #[test]
  fn an_estate_refusal_reaches_the_wire_with_its_remedy() {
    use crate::remedy::Remedy;
    let refusal = crate::estate::EstateError::NoLiveness {
      why: "ps exited 1".to_string(),
    };
    let remedy = refusal.remedy();
    let Response::Error {
      message,
      remedy: sent,
    } = Response::estate_status(Err(refusal))
    else {
      panic!("a refused read must answer as an error");
    };
    assert_eq!(
      message,
      "which sessions are alive could not be read: ps exited 1"
    );
    assert_eq!(sent, remedy);
  }

  #[test]
  fn a_hand_written_line_is_what_this_actually_accepts() {
    // **THE ONE TEST HERE THAT DOES NOT USE `serde` ON BOTH SIDES.** Everything
    // else round-trips through the derive, so all of it passed while the real
    // wire form was `{"root":"/p","op":{"op":"thread_list"}}` -- serde was
    // agreeing with itself about a shape no client could produce. This types
    // the line out the way a person would and requires it to parse.
    let line = br#"{"root":"/tmp/project","op":"thread_list"}"#;
    let parsed: Request = serde_json::from_slice(line).expect("the documented wire form parses");
    assert_eq!(parsed.op, Op::ThreadList);
    assert_eq!(parsed.root, PathBuf::from("/tmp/project"));

    let registry = br#"{"root":"/tmp/project","op":"registry"}"#;
    let parsed: Request = serde_json::from_slice(registry).expect("parses");
    assert_eq!(parsed.op, Op::Registry);

    // The hatch's line, as an agent or a person would write it: no
    // `variables` key at all when there are none.
    let graphql = br#"{"root":"/tmp/project","op":"graphql","query":"{ threads { id } }"}"#;
    let parsed: Request =
      serde_json::from_slice(graphql).expect("the documented hatch line parses");
    assert_eq!(
      parsed.op,
      Op::Graphql {
        query: "{ threads { id } }".to_string(),
        variables: None,
      }
    );
  }

  #[test]
  fn a_graphql_request_carries_variables_only_when_it_has_them() {
    // **ABSENT, NOT `null`, ON THE WIRE.** A client that never sends variables
    // must be able to write the line by hand without knowing the key exists,
    // and a daemon must read that line back into `None` -- both directions,
    // because the round trip is the only thing that proves the two agree.
    let bare = Request {
      root: PathBuf::from("/tmp/project"),
      op: Op::Graphql {
        query: "{ threads { id } }".to_string(),
        variables: None,
      },
    };
    let emitted = String::from_utf8(frame(&bare).expect("serialisable")).expect("utf8");
    assert_eq!(
      emitted.trim_end(),
      r#"{"root":"/tmp/project","op":"graphql","query":"{ threads { id } }"}"#,
      "the emitted form drifted from the documented one"
    );

    let with = Request {
      root: PathBuf::from("/tmp/project"),
      op: Op::Graphql {
        query: "query($id: String!) { thread(id: $id) { id } }".to_string(),
        variables: Some(serde_json::json!({"id": "ST0001"})),
      },
    };
    let framed = frame(&with).expect("serialisable");
    let back: Request = serde_json::from_slice(framed.trim_ascii_end()).expect("parses");
    assert_eq!(back, with);

    let answer = Response::Graphql {
      response: serde_json::json!({"data": {"threads": []}}),
    };
    let framed = frame(&answer).expect("serialisable");
    assert_eq!(
      parse_response(&framed).expect("readable"),
      answer,
      "the face's answer must survive the wire unchanged"
    );
  }

  #[test]
  fn what_is_emitted_is_what_is_accepted() {
    // The other half: the bytes this crate WRITES must be bytes it reads. A
    // format that parses a hand-written line and emits a different one would
    // fail only between two versions of ourselves.
    let sent = Request {
      root: PathBuf::from("/tmp/project"),
      op: Op::ThreadList,
    };
    let emitted = String::from_utf8(frame(&sent).expect("serialisable")).expect("utf8");
    assert_eq!(
      emitted.trim_end(),
      r#"{"root":"/tmp/project","op":"thread_list"}"#,
      "the emitted form drifted from the documented one"
    );
  }

  #[test]
  fn an_unknown_operation_is_refused_rather_than_defaulted() {
    // **A VERSION SKEW MUST NOT DEGRADE INTO A DIFFERENT REQUEST.** If an
    // unknown tag deserialised into some default, a newer client asking for
    // something this daemon cannot do would be answered as though it had asked
    // for something else -- and the answer would look valid.
    let unknown = br#"{"root":"/x","op":"undo_everything"}"#;
    let parsed: Result<Request, _> = serde_json::from_slice(unknown);
    assert!(
      parsed.is_err(),
      "an operation this build does not know deserialised into one it does"
    );
  }

  #[test]
  fn an_unreadable_request_comes_back_as_a_sendable_refusal() {
    // **THE REFUSAL IS A `Response`, NOT AN ERROR TYPE THE CALLER MUST DRESS.**
    // A daemon that had to compose its own message for this would be composing
    // it at the one moment a human has least context: something they cannot see
    // rejected something they did not send by hand.
    let refusal = parse_request(b"{ not json").expect_err("unreadable");
    match refusal {
      Response::Error { message, remedy } => {
        assert!(!message.is_empty(), "the refusal says what happened");
        assert!(!remedy.is_empty(), "and what to do about it");
      }
      other => panic!("an unreadable request produced {other:?}"),
    }
  }

  #[test]
  fn the_round_trip_preserves_what_was_sent() {
    let sent = Request {
      root: PathBuf::from("/tmp/somewhere"),
      op: Op::ThreadList,
    };
    let framed = frame(&sent).expect("serialisable");
    let back: Request = serde_json::from_slice(framed.trim_ascii_end()).expect("parses");
    assert_eq!(back, sent);
  }
}
