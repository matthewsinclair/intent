//! `intent doctor` -- the health report (AC-06.2).
//!
//! v2's doctor was a pile of greps over markdown, which is why it could only
//! ever find things that were textually wrong. v3's asks three kinds of
//! question, and they are kept apart because they have three different
//! remedies -- a report that mixed them would tell the operator what is broken
//! without telling them which lever to pull:
//!
//! - **Model integrity.** The canon parses and validates, but says two things
//!   that cannot both be true. The schema cannot catch these: each statement
//!   is individually well-formed and only the RELATIONSHIP is wrong. Remedy:
//!   change the canon, through the CLI.
//! - **DB integrity.** The rebuild-identity invariant: re-deriving the tables
//!   from the committed extract must reproduce what is in the store. Remedy:
//!   investigate the disagreement. **NOT "delete the cache"** -- that was the
//!   remedy while the DB was a rebuildable index, and under the reversed D01
//!   (hv, 2026-08-15) the DB is the durable SSOT and the files are a secondary
//!   artefact, so deleting it discards anything newer than the extract.
//!   Re-creating the DB from the extract is a CAPABILITY, not a licence to
//!   treat the DB as disposable.
//! - **File checks.** The working tree disagreeing with the model: a
//!   hand-edited generated view (skew), or a file that cannot be read as what
//!   it claims to be (unparsed). Remedy: regenerate, or fix the file.
//!
//! Everything reports through the one refusal grammar in [`crate::finding`].
//! A second report shape would be a second thing to learn for the same job,
//! and v2 shipped five spellings of one failure before the 0023 voice sweep.
//!
//! **What this deliberately does NOT check.** After [`crate::ingest::load`],
//! the DB has just been rebuilt from canon, so most "is the DB right" checks
//! are true by construction. Those are not written here. A check that cannot
//! fail is worse than no check: it costs the same to read, and it reports
//! confidence it did not earn. The one DB check that survives is
//! rebuild-identity, which is genuinely capable of failing -- it exercises the
//! store's write-then-read path and would catch a field that does not survive
//! the DDL round trip.

use crate::finding::{Finding, FindingClass};
use crate::ingest::Canon;
use crate::model::{AcKind, AcState, AtKind, AtStatus, Board, Thread, board_changes};
use crate::project::Project;
use crate::remedy::Remedy;
use crate::store::Store;
use crate::sync::{self, FileState};
use crate::views::{self, RenderContext};

/// Which threads a run is ABOUT.
///
/// **`doctor` reported every thread a project had ever carried, and on a mature
/// estate most of them are finished.** Measured 2026-09-07 across the fleet:
/// 96 of 331 findings sat on closed threads -- 50 on Conflab, 46 on Lamplight
/// -- and not one of them was work anybody was going to do. A completed thread
/// whose work packages predate a field, or whose scope was parked before it
/// closed, is not a defect; it is history, and reporting history as a fault
/// buries the live signal underneath it.
///
/// hv ruled the shape 2026-09-07, in these words: a narrow default is
/// sensible, *"but you should be able to specify the scope with a `--scope`
/// param"*. So the default NARROWS and the widening is one flag away --
/// [`Scope::All`] is the behaviour every build before this one had, and
/// [`Scope::Closed`] is the deliberate history audit, so what the default hides
/// stays reachable without re-reading everything.
///
/// **THE NARROWING MUST ANNOUNCE ITSELF OR IT IS A DENOMINATOR ATTACK.**
/// `0 finding(s)` over live threads is byte-identical to `0 finding(s)` over
/// everything, and a reader cannot tell a clean estate from a narrowed one.
/// That is why [`Report::out_of_scope`] exists and why the summary prints it:
/// the safety property is not the flag, it is the count of what the flag took
/// away.
///
/// **Not to be confused with [`crate::contract::Scope`]**, which selects
/// CRITERIA within one thread for a gate. This one selects THREADS for a run.
/// Two different questions that both got called scope by the surface they
/// answer to; each reads correctly at its own use site and neither is a copy of
/// the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scope {
  /// Threads still in play. **The default**, and the reason the default is safe
  /// is [`Report::out_of_scope`], not this variant.
  #[default]
  Live,
  /// Every thread, closed ones included -- the behaviour before the flag.
  All,
  /// Only the closed ones: the deliberate history audit.
  Closed,
}

impl Scope {
  /// Whether a run at this scope is about a thread in `status`.
  ///
  /// It asks `ThreadStatus::is_closed` rather than listing statuses, so a
  /// seventh state added to the machine is classified by the type that owns the
  /// vocabulary instead of by a match here that would silently admit it.
  pub fn admits(self, status: crate::model::ThreadStatus) -> bool {
    match self {
      Self::All => true,
      Self::Live => !status.is_closed(),
      Self::Closed => status.is_closed(),
    }
  }

  /// The wire spellings, in the order `--scope` declares them.
  ///
  /// Declared so a caller can take the POPULATION rather than an example of it.
  /// A round-trip test over three hand-typed literals passes on the day a
  /// fourth variant becomes unreachable, which is the shape of stale test this
  /// estate has met repeatedly -- it goes wrong by being RIGHT.
  pub const ALL: [Scope; 3] = [Self::Live, Self::All, Self::Closed];

  /// This scope's wire spelling -- the word `--scope` takes.
  pub fn wire(self) -> &'static str {
    match self {
      Self::Live => "live",
      Self::All => "all",
      Self::Closed => "closed",
    }
  }

  /// Read a wire spelling. `None` is an unknown word, which the surface
  /// refuses; the roster it refuses against comes from the dispatch table, so
  /// this is not a second place the vocabulary is written down.
  pub fn from_wire(s: &str) -> Option<Self> {
    Self::ALL.into_iter().find(|sc| sc.wire() == s)
  }
}

/// A doctor run: every finding, plus what was actually examined.
///
/// The counts are here so a clean report can say what it covered. "No problems
/// found" over an estate the checker never read is the same sentence as "no
/// problems found" over one it read completely, and only one of them is worth
/// anything.
#[derive(Debug, Clone, Default)]
pub struct Report {
  pub findings: Vec<Finding>,
  /// **THE CANON COULD NOT BE READ, SO NOTHING BELOW IT WAS CHECKED.** Set
  /// when the committed canon refuses -- mid-merge, conflict markers -- and
  /// the run returns with that refusal as its finding. Without it the counts
  /// read zero threads and zero files, which is what an EMPTY project says,
  /// and a reader could not tell the two apart.
  pub canon_unread: bool,
  pub threads_checked: usize,
  pub issues_checked: usize,
  pub files_checked: usize,
  pub views_checked: usize,
  /// The population this run was about. Carried on the report rather than left
  /// with the caller so that every face -- the summary line, the JSON, a test
  /// -- reads the run's own answer instead of re-deriving it from the argv that
  /// produced it.
  pub scope: Scope,
  /// **Findings this run's [`Scope`] took away. THE COUNT IS FINDINGS, NOT
  /// THREADS, and the difference is the whole point.**
  ///
  /// A thread count is a different quantity wearing the same words: *70 threads
  /// not examined* is equally true of an estate hiding nothing and one hiding
  /// five hundred faults, so it cannot do the job this field exists for.
  ///
  /// **What it exists for: `0 finding(s)` over live threads is BYTE-IDENTICAL
  /// to `0 finding(s)` over everything.** A narrowing that does not announce
  /// itself is the denominator attack wearing a flag -- vc committed exactly
  /// that on 2026-09-07 by reporting "15 of 18 estates pristine" off a count
  /// that could not see 372 lines of output. So the summary prints this
  /// whenever it is non-zero, and the flag is not shippable without it.
  pub out_of_scope: usize,
  /// Files under a thread that the store does not hold, by path.
  ///
  /// **NOT findings, and the distinction is the whole design.** A finding
  /// makes the project unhealthy and `doctor` exit 1; these files are outside
  /// the carried extensions BY DESIGN, so reporting them as faults would flag
  /// 100% of a population that is behaving correctly -- a rule describing the
  /// model rather than the data, which is the shape that gets a check deleted.
  ///
  /// **They are listed by path anyway, and that is not a compromise between
  /// the two.** The failure this exists to prevent is a disk becoming optional
  /// and something vanishing because no surface ever said it was uncovered.
  /// Silence and a clean bill of health are indistinguishable to a reader; a
  /// list is neither.
  pub unattached: Vec<String>,
  /// The classes this project acknowledges, each with its reason and the
  /// findings it would otherwise have counted (issue 0065, hv decision 14).
  ///
  /// **MOVED HERE OUT OF `findings`, WHICH IS HOW THEY LEAVE THE COUNT AND THE
  /// EXIT CODE WITHOUT LEAVING THE REPORT.** Every acknowledged class appears,
  /// including one with no findings this run, so a decision to keep something
  /// is visible on every run that honours it.
  pub acknowledged: Vec<Acknowledged>,
  /// **What the search index's probes read (issue 0442). NOT FINDINGS, AND
  /// NOT ADVISORIES EITHER, AND THE SECOND IS THE ONE THAT MATTERS.** A class
  /// that is not actionable prints only under `--verbose`, so a detector in
  /// that tier would report real FTS5 damage invisibly on a default run --
  /// which is 0442 itself, `doctor` and `index status` reading clean over a
  /// malformed index all night, rebuilt inside its own fix. So this sits with
  /// [`Report::unattached`]: shown unless `--quiet`, never counted, and the
  /// exit code does not move (hv decision 25, "advisory rather than blocking";
  /// the tier is vc decision 37's).
  pub search_index: SearchIndex,
}

/// Whether the search index was read, and what the probes saw.
#[derive(Debug, Clone, Default)]
pub enum SearchIndex {
  /// No store opened, so nothing was asked -- the backup check's rule.
  #[default]
  NotAsked,
  /// The store opened and the probes could not run.
  Unreadable(String),
  /// Every reading taken, each one reading per FTS5 search table: ONE when
  /// the first read clean, TWO when a dirty first reading was read again
  /// (issue 0450). Both are kept, because the pair is what the verdict is.
  Read(Vec<Vec<SearchIndexReading>>),
}

impl SearchIndex {
  /// Tables dirty on EVERY reading taken, as the last reading saw them.
  pub fn damaged(&self) -> Vec<&SearchIndexReading> {
    self.by_dirty_count(|dirty, taken| dirty == taken)
  }

  /// Tables dirty on one reading and clean on the other, as the DIRTY reading
  /// saw them. **A transient is information and not damage**: a write in flight
  /// or a store that is intermittently unreadable, which one re-read cannot
  /// tell apart, so it is reported rather than counted or dropped.
  pub fn transient(&self) -> Vec<&SearchIndexReading> {
    let Self::Read(passes) = self else {
      return Vec::new();
    };
    self
      .by_dirty_count(|dirty, taken| dirty > 0 && dirty < taken)
      .into_iter()
      .filter_map(|last| {
        passes
          .iter()
          .flatten()
          .find(|r| r.table == last.table && r.damaged())
      })
      .collect()
  }

  /// How many readings were taken: 0 when none was.
  pub fn readings_taken(&self) -> usize {
    match self {
      Self::Read(passes) => passes.len(),
      _ => 0,
    }
  }

  fn by_dirty_count(&self, keep: impl Fn(usize, usize) -> bool) -> Vec<&SearchIndexReading> {
    let Self::Read(passes) = self else {
      return Vec::new();
    };
    let Some(last) = passes.last() else {
      return Vec::new();
    };
    last
      .iter()
      .filter(|r| {
        let dirty = passes
          .iter()
          .filter(|pass| pass.iter().any(|p| p.table == r.table && p.damaged()))
          .count();
        keep(dirty, passes.len())
      })
      .collect()
  }
}

/// What the three probes read on one FTS5 table. Read by
/// [`crate::store::Store::read_search_index`]; judged here.
#[derive(Debug, Clone)]
pub struct SearchIndexReading {
  pub table: String,
  /// Docids the index holds with no row in the content table.
  pub orphaned: Orphans,
  /// What fts5's own per-table check objected to, or `None` for its single
  /// `ok`. **A READING, NOT AN ERROR**, so it is not carried as one: a check
  /// that reports damage has worked.
  pub structure: Option<String>,
  /// The two shadow tables against each other -- blind to 0442, and kept for
  /// the fault it CAN see.
  pub docsize_without_content: i64,
  pub content_without_docsize: i64,
}

/// What the index-side probe read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Orphans {
  /// The docids the index holds with no content row; empty is clean.
  Docids(Vec<i64>),
  /// The probe could not read the index, which on a damaged index is itself
  /// the damage speaking -- so it counts as dirty, never as clean.
  Unreadable(String),
}

/// What the two index probes say together. **A combination is a statement
/// about a PAIR, so no single probe can own it** -- which is why it has its own
/// line rather than living in either probe's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pair {
  BothDirty,
  OrphansOnly,
  StructureOnly,
  BothClean,
}

impl Pair {
  /// The one sentence the pair's line carries. It says which probe objects and
  /// nothing more: the lines under it say what each one read, including an
  /// index-side probe that could not read the index at all, which counts as
  /// dirty rather than as clean.
  pub fn meaning(self) -> &'static str {
    match self {
      Self::BothDirty => {
        "both index probes are dirty: the index-side probe and fts5's own check both object"
      }
      Self::OrphansOnly => {
        "the index-side probe is dirty while fts5's own check passes, and fts5's own check does not look for an indexed document with no content row"
      }
      Self::StructureOnly => {
        "fts5's own check objects to the segments while the index-side probe is clean: every document the index holds has a content row"
      }
      Self::BothClean => {
        "both index probes are clean, and they share one blind spot: both read the index's segments"
      }
    }
  }
}

impl SearchIndexReading {
  pub fn pair(&self) -> Pair {
    let orphans = self.orphaned != Orphans::Docids(Vec::new());
    match (orphans, self.structure.is_some()) {
      (true, true) => Pair::BothDirty,
      (true, false) => Pair::OrphansOnly,
      (false, true) => Pair::StructureOnly,
      (false, false) => Pair::BothClean,
    }
  }

  /// The shadow tables disagreeing with each other: the third probe's only
  /// statement. At zero it makes NO claim about the index.
  pub fn shadows_disagree(&self) -> bool {
    self.docsize_without_content != 0 || self.content_without_docsize != 0
  }

  pub fn damaged(&self) -> bool {
    self.pair() != Pair::BothClean || self.shadows_disagree()
  }

  /// What a dirty reading found, as a phrase for the transient advisory.
  pub fn found(&self) -> String {
    let mut parts = Vec::new();
    match &self.orphaned {
      Orphans::Docids(docs) if docs.is_empty() => {}
      Orphans::Docids(docs) => parts.push(format!("{} orphaned docid(s)", docs.len())),
      Orphans::Unreadable(_) => parts.push("an index its probe could not read".to_string()),
    }
    if self.structure.is_some() {
      parts.push("fts5's own check objecting".to_string());
    }
    if self.shadows_disagree() {
      parts.push("the shadow tables disagreeing".to_string());
    }
    parts.join(" and ")
  }
}

/// One acknowledged class: why it is kept, and what it found this run.
#[derive(Debug, Clone)]
pub struct Acknowledged {
  pub class: FindingClass,
  pub reason: String,
  pub findings: Vec<Finding>,
}

impl Report {
  /// Healthy means nothing ACTIONABLE: an advisory describes a state, not an
  /// obligation, and a report carrying only advisories exits 0 (hv, 2026-08-26).
  pub fn is_healthy(&self) -> bool {
    self.actionable() == 0
  }
  /// Findings that oblige nothing: pointed at, never counted.
  ///
  /// **IT WAS `advisories()` AND THE NAME LOST A MEMBER**, which is the same
  /// correction this estate already made when `reads_no_model` gained `critic`.
  /// The set is no longer *the class spelled `Advisory`* but *every class that
  /// owes nothing*, so a name asserting the first would be false of the second
  /// -- and would be false silently, since both return a number that looks
  /// right. The membership question lives on the class
  /// ([`FindingClass::is_actionable`]) so a new class answers it where it is
  /// defined rather than here.
  pub fn not_actionable(&self) -> usize {
    self
      .findings
      .iter()
      .filter(|f| !f.class.is_actionable())
      .count()
  }
  /// Uncounted findings a default run does not print; the ones `--verbose`
  /// adds. The class decides, through [`FindingClass::is_shown_by_default`].
  pub fn hidden_by_default(&self) -> usize {
    self
      .findings
      .iter()
      .filter(|f| !f.class.is_shown_by_default())
      .count()
  }
  /// Findings that demand an action; the number the summary line reports.
  pub fn actionable(&self) -> usize {
    self.findings.len() - self.not_actionable()
  }

  /// **THREE ANSWERS, BECAUSE *I COULD NOT JUDGE THIS ESTATE* AND *I JUDGED IT
  /// AND IT IS RED* ARE DIFFERENT ANSWERS** (vc, 2026-09-12, on issues `0308`
  /// and `0309`). 0 is clean, or advisory findings only. 1 is blocking findings
  /// in a project this run actually read. **4 is an estate this run could not
  /// judge**, and the CLI answers it, never this report: a project it cannot
  /// locate, or whose config it cannot read. So this answers 0 or 1.
  ///
  /// **4 RATHER THAN THE OBVIOUS 2**, because 2 is the CLI's *this build cannot
  /// answer* and this estate's ST0058 `AC-00.5` records it as already carrying
  /// four meanings told apart only by prose -- one consumer enumerates the
  /// not-implemented-yet population by the predicate *refuses at 2*, and a
  /// fifth meaning would have made `doctor` read as COMING SOON to it.
  ///
  /// Two codes stopped being enough when `doctor` joined the pre-commit gate,
  /// the moment a consumer had to ACT on the difference: a gate refusing on 1
  /// refuses every commit in every estate the tool cannot read. The gate now fails OPEN on 2 through the arm it has had
  /// since issue 0043, and says the estate went unenforced rather than pretending
  /// it passed. The release preflight aborts on any non-zero, which stays right
  /// from the other direction: a project the tool cannot judge does not cut.
  pub fn exit_code(&self) -> i32 {
    i32::from(!self.is_healthy())
  }

  /// Take one thread's findings under this run's [`Scope`] -- **the single
  /// place scope is applied.**
  ///
  /// **THE THREAD IS PASSED IN, AND THAT IS THE DESIGN AND NOT A CONVENIENCE.**
  /// The alternative is to decide membership afterwards by reading `STxxxx` back
  /// out of a finding's `intent/.canon/st/STxxxx.json` path -- which is issue
  /// 0256 exactly, a check that INFERS where it should READ, and which goes
  /// wrong in silence the first time a finding's file is not a thread file.
  /// Every producer already has the thread in hand at the moment it speaks, so
  /// attribution costs nothing here and cannot be recovered later.
  ///
  /// The findings are COMPUTED either way. That is not waste: the count of what
  /// was withheld is the safety property (see [`Report::out_of_scope`]), and it
  /// is not knowable without producing them. The run costs what it always cost;
  /// only the output narrows.
  fn admit(&mut self, thread: &Thread, mut found: Vec<Finding>) {
    if self.scope.admits(thread.status) {
      self.findings.append(&mut found);
    } else {
      self.out_of_scope += found.len();
    }
  }
}

/// Diagnose a project WITHOUT requiring that it can be opened.
///
/// **This is the entry point, and it takes no [`Store`] and no [`Canon`] --
/// deliberately.** Doctor has to be the most robust command in the tool,
/// because it is what you run when the others have stopped working, and the
/// first version of it was not: it went through `Facade::open`, which loads
/// canon into the DB, so a duplicate criterion id inside one thread tripped a
/// UNIQUE constraint and the whole command died with a SQLite message. The
/// tool then advised running `intent doctor` -- which is what had just failed.
///
/// Every stage therefore degrades into a finding rather than an error:
///
/// - canon that will not parse or validate becomes the ingest findings, and
///   the run stops there, because nothing further can be said about a model
///   that could not be read;
/// - canon that will not load into a store becomes a finding naming the
///   constraint, which is the diagnosis;
/// - a working tree that cannot be scanned becomes a finding.
///
/// A `Report` always comes back. Doctor never refuses.
/// **The store is OPTIONAL, and its absence is not a finding.** `doctor` has to
/// work on a project nothing else can open -- that is the whole reason it is a
/// static call rather than a facade method -- so a caller that could not open a
/// store passes `None` and every other check still runs. The backup half is
/// simply not answerable without one, and reporting "no backup" because the
/// store could not be read would be a confident wrong answer at the moment a
/// user is least able to check it.
///
/// **The project's acknowledgements are applied LAST, to whatever report the
/// checks produced** -- including the early returns below -- so no path out
/// of the checks can skip them.
pub fn diagnose(
  project: &Project,
  ctx: &RenderContext<'_>,
  store: Option<&crate::store::Store>,
  scope: Scope,
) -> Report {
  diagnose_with(project, ctx, store, scope, Access::Open)
}

/// [`diagnose`], with the checks that read the project's store opening it as
/// `access` says.
pub fn diagnose_with(
  project: &Project,
  ctx: &RenderContext<'_>,
  store: Option<&crate::store::Store>,
  scope: Scope,
  access: Access,
) -> Report {
  // **A READ-ONLY RUN JUDGES WITH THE STORE, OPENED READ-ONLY** (issue 0717,
  // critic finding). With no store handed in, the store-backed checks (the
  // backup, the search index, the render record view-skew reads) would be
  // skipped in silence; so a read-only run opens the one store it may, and an
  // open that fails is left to the checks, which report it.
  let read_only = match (access, store) {
    (Access::ReadOnly, None) => store_for_checks(project, access).and_then(Result::ok),
    _ => None,
  };
  let mut report = examine(project, ctx, store.or(read_only.as_ref()), scope, access);
  let config = project.relative(&Project::config_path(project.root()));
  acknowledge(&mut report, &project.config().doctor, &config);
  report
}

/// How the checks that read the project's store open it (issue 0717).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Access {
  /// As every verb opens it, which makes a missing store and migrates an older
  /// one.
  #[default]
  Open,
  /// Only as it stands: `doctor --read-only`, through
  /// [`crate::store::Store::open_read_only`], so the run writes nothing to it.
  ReadOnly,
}

/// The store `doctor --read-only` did not open, because opening it would
/// write it (issue 0717): its project-relative path, the schema it holds where
/// it holds one, the schema this build writes, and what opening would do.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct StoreUnopened {
  pub path: String,
  pub schema: Option<i32>,
  pub build: i32,
  pub opening: &'static str,
  /// The decision itself, whose refusal [`crate::store::StoreError::WouldWrite`]
  /// is what a person reads: the sentence and its remedy have that one home.
  #[serde(skip)]
  pub plan: crate::store::Opening,
}

impl StoreUnopened {
  /// The store at `project`'s path that `opening` would write: the one place
  /// the object `--format json` prints is assembled, for `doctor --read-only`
  /// and `id --read-only` alike (AC-12.1), so the runner that reads it reads
  /// one shape.
  pub fn of(project: &Project, opening: crate::store::Opening) -> Self {
    Self {
      path: project.relative(&project.db_path()),
      schema: match opening {
        crate::store::Opening::Migrate { from } => Some(from),
        _ => None,
      },
      build: crate::store::SCHEMA_VERSION,
      opening: opening.word(),
      plan: opening,
    }
  }

  /// The refusal a person reads in place of a verdict.
  pub fn refusal(&self) -> crate::store::StoreError {
    crate::store::StoreError::WouldWrite {
      store: self.path.clone(),
      opening: self.plan,
    }
  }
}

/// Where `doctor --read-only` stops before judging anything: the store that
/// opening would make or migrate, or `None` when the run may go on. Asked of
/// the one decision [`crate::store::Opening::decide`], through the read-only
/// door, so no caller restates when a store migrates.
pub(crate) fn read_only_stop(
  project: &Project,
) -> Result<Option<StoreUnopened>, crate::store::StoreError> {
  let opening = Store::opening_at(&project.db_path())?;
  if !opening.writes() {
    return Ok(None);
  }
  Ok(Some(StoreUnopened::of(project, opening)))
}

/// The project's store for a check, or `None` when there is no file: a
/// diagnosis never makes the store it diagnoses (issue 0454). The one place a
/// check opens it, as `access` says. A probe the file system refuses is the
/// check's error to report, never "no file" (issue 0717).
fn store_for_checks(
  project: &Project,
  access: Access,
) -> Option<Result<crate::store::Store, crate::store::StoreError>> {
  let path = project.db_path();
  match Store::exists_at(&path) {
    Ok(false) => None,
    Ok(true) => Some(match access {
      Access::Open => Store::open(&path),
      Access::ReadOnly => Store::open_read_only(&path),
    }),
    Err(unprobed) => Some(Err(unprobed)),
  }
}

/// Move each acknowledged class's findings out of the verdict and into
/// [`Report::acknowledged`] (issue 0065, hv decision 14).
///
/// **The key must be a name `doctor` prints**, so it is read back through the
/// class's wire spelling and nothing looser. One that names no class
/// acknowledges nothing and is reported as a setting nothing can honour -- a
/// typo must not silence a check. **Those findings join the verdict AFTER the
/// loop**, so acknowledging `unhonourable-setting` cannot hide them.
fn acknowledge(report: &mut Report, doctor: &crate::project::DoctorConfig, config: &str) {
  let mut unknown = Vec::new();
  for (name, reason) in &doctor.acknowledged {
    let class = serde_json::from_value::<FindingClass>(serde_json::Value::String(name.clone()))
      .ok()
      .filter(|class| class.as_str() == name);
    let Some(class) = class else {
      unknown.push(Finding::new(
        config,
        FindingClass::UnhonourableSetting,
        format!(
          "`doctor.acknowledged` names `{name}`, which is not a class `doctor` reports, so it acknowledges nothing -- use the class name exactly as `doctor` prints it, eg `backup-stale`"
        ),
      ));
      continue;
    };
    let (findings, kept) = std::mem::take(&mut report.findings)
      .into_iter()
      .partition(|f| f.class == class);
    report.findings = kept;
    report.acknowledged.push(Acknowledged {
      class,
      reason: reason.clone(),
      findings,
    });
  }
  report.findings.extend(unknown);
}

/// Every check, before the project's acknowledgements are applied.
fn examine(
  project: &Project,
  ctx: &RenderContext<'_>,
  store: Option<&crate::store::Store>,
  scope: Scope,
  access: Access,
) -> Report {
  let mut report = Report {
    scope,
    ..Report::default()
  };

  // The REMEDY carries the instance arithmetic: the two honourable values
  // either side of a rejected window are true of this project only, and the
  // class's sentence that stays true of it is folded in, so one remedy prints
  // (issue 0738).
  if let Err(e) = project.config().todo.window() {
    report.findings.push(
      Finding::new(
        project.relative(&Project::config_path(project.root())),
        FindingClass::UnhonourableSetting,
        e.to_string(),
      )
      .with_remedy(format!("{}: {}", crate::finding::CANNOT_HONOUR, e.remedy())),
    );
  }

  if let Some(store) = store {
    report.findings.extend(backup_findings(project, store));
    report
      .findings
      .extend(undeclared_op_findings(project, store));
    report
      .findings
      .extend(index_unreadable_finding(project, store));
    report
      .findings
      .extend(duplicated_prose_finding(project, store));
    report.search_index = read_search_index(store);
  } else {
    report
      .findings
      .extend(index_unreadable_without_a_facade(project, access));
  }
  // **OUTSIDE THE STORE BLOCK, BECAUSE THE GATE IS NOT A PROPERTY OF THE
  // STORE.** A project whose store will not open is exactly one whose commit
  // gate an operator most wants reported, and putting this inside would skip it
  // on precisely those estates.
  report.findings.extend(hook_findings(project));
  // Beside the gate and for its reason: whether git tracks the store is a fact
  // about the repository, and a store that will not open is still tracked.
  report.findings.extend(store_tracked_finding(project));
  // Beside the store's tracking and for its reason: whether git tracks an
  // aggregate view is a fact about the repository (ST0096). Asked once, because
  // the view checks below read the same answer: a view git does not track is
  // the clone's own render, shown and never counted (AC-02.3).
  let tracked_views = crate::facade::tracked_aggregate_views(project);
  report
    .findings
    .extend(aggregate_view_tracked_findings(project, &tracked_views));
  report.findings.extend(canon_format_behind(project));
  // Beside it and for its reason: whether `intent/.cache` is marked for
  // Dropbox is a fact about the directory, and a store that will not open
  // still syncs (ST0083 WP-07).
  report.findings.extend(dropbox_cache_finding(project));
  // Beside the gate and for its reason: a root file behind its template is not
  // a property of the store, and an estate whose canon will not read still has
  // a `CLAUDE.md` worth comparing (issue `0496`).
  report.findings.extend(root_file_findings(project, ctx));
  report.findings.extend(gate_release_findings(project));
  // ST4ef9a52 WP c8587bcd, beside the root files and for their reason.
  report.findings.extend(mcp_server_finding(project));
  // ST0083 WP-04, beside the root files and for their reason: each is a fact
  // about files at the project root, and a store that will not open has them.
  report.findings.extend(contracts_doubled_findings(project));
  report
    .findings
    .extend(settings_hook_missing_finding(project));
  report.findings.extend(author_placeholder_finding(project));
  report
    .findings
    .extend(hook_script_orphaned_findings(project));
  // Beside the root files and for their reason: a sentence the contracts or
  // the memory notes repeat from a global file is a fact about files, and a
  // store that will not open has them (issue Ia87820b).
  report
    .findings
    .extend(restated_global_rule_findings(project));

  let canon = match crate::ingest::read(project) {
    Ok(canon) => canon,
    Err(e) => {
      report.findings.extend(ingest_findings(&e));
      report.canon_unread = true;
      return report;
    }
  };

  report.threads_checked = canon.threads.len();
  report.issues_checked = canon.issues.len();

  for thread in &canon.threads {
    let files = ThreadFiles::of(project, thread);
    // **`model_checks` PRODUCES; `Report::admit` DECIDES.** The check stays a
    // pure producer of findings about one thread and knows nothing about the
    // run's scope, so the policy has one home and the producer cannot drift
    // from it. That is this project's own PFIC in the small.
    let mut found = Vec::new();
    model_checks(thread, &canon, &files, &mut found);
    report.admit(thread, found);
  }

  // **ABOVE `db_checks` AND NOT INSIDE IT, BECAUSE THIS READS CANON AND NOTHING
  // ELSE.** `db_checks` returns early three ways -- canon that will not rebuild,
  // a store that will not open, a cold store -- and every one of those is a
  // NORMAL state for a fresh clone. A status arm hooked in there would be
  // silently skipped on exactly the estate a new reader is looking at, and a
  // check that does not run looks the same as one that found nothing.
  status_gate_disagreement(&canon, project, &mut report);
  closed_contract_drift(&canon, project, &mut report);
  followed_citations(&canon, project, &mut report);
  // The id checks that span records (ST0095 WP-09) read canon only, for the
  // reason above.
  id_family_findings(&canon, project, &mut report);
  db_checks(&canon, project, access, &mut report.findings);
  event_checks(project, access, &mut report.findings);
  // **THE FILE INDEX IS READ BEFORE THE VIEWS** (issue 0630), so a view a
  // peer's write has not reached yet is matched against its renderer's row.
  let before = match store.map(crate::store::Store::last_renders) {
    None => std::collections::BTreeMap::new(),
    Some(Ok(rows)) => rows,
    Some(Err(cause)) => {
      report.findings.push(Finding::new(
        project.relative(&project.db_path()),
        FindingClass::Advisory,
        format!(
          "the file index was not read ({cause}), so a view a write is still landing reads as a hand edit"
        ),
      ));
      std::collections::BTreeMap::new()
    }
  };
  file_checks(
    project,
    &canon,
    ctx,
    store,
    &before,
    &tracked_views,
    &mut report,
  );

  report
}

/// Every Completed thread's green test row whose cited file no longer carries
/// its literal id (issue 0665), one finding per row.
///
/// **IT READS CANON AND THE TREE AND NOTHING ELSE**, so it sits beside
/// [`status_gate_disagreement`] and above `db_checks` for the reason given at
/// the call: a cold store must not skip it. The rule is
/// [`crate::contract::completed_thread_drift`]; this attributes each finding to
/// its thread, and [`Report::admit`] scopes it, so the default run withholds it
/// and counts it.
fn closed_contract_drift(canon: &Canon, project: &Project, report: &mut Report) {
  let refs = crate::contract::ProjectRefs::new(project.root(), &canon.threads);
  for thread in &canon.threads {
    let files = ThreadFiles::of(project, thread);
    let found = crate::contract::completed_thread_drift(thread, &refs)
      .into_iter()
      .map(|(at, finding)| {
        Finding::new(
          files.at(&at),
          FindingClass::ClosedContractDrift,
          format!(
            "{}'s {at} is green on a completed thread, and {finding}",
            thread.id.shown()
          ),
        )
      })
      .collect();
    report.admit(thread, found);
  }
}

/// Every test row the gate follows to another line (3.5.4 attendee finding
/// A3(b)), one advisory per row until it is re-cited.
///
/// **SHOWN AND NOT COUNTED.** The gate counts the row where its id now stands
/// and passes, so nothing is wrong that blocks; the row's citation is still the
/// old line, and this says so with the command that records the move. The rule
/// is [`crate::contract::followed_rows`], and it reads canon and the tree only,
/// so it sits beside [`closed_contract_drift`] for the reason given there.
fn followed_citations(canon: &Canon, project: &Project, report: &mut Report) {
  let refs = crate::contract::ProjectRefs::new(project.root(), &canon.threads);
  for thread in &canon.threads {
    let files = ThreadFiles::of(project, thread);
    let found = crate::contract::followed_rows(thread, &refs)
      .into_iter()
      .map(|row| Finding::new(files.at(&row.at), FindingClass::Advisory, row.advisory()))
      .collect();
    report.admit(thread, found);
  }
}

/// **A unit's recorded status must agree with its gate** -- hv, ratified
/// 2026-08-15 (`data-model.md:472`), in these words: *`wp done` is refused on a
/// BLOCKED gate AND `doctor` reports any unit whose status disagrees with its
/// gate -- both, as recommended.*
///
/// **The refusal shipped and this half did not**, so the ruling sat half-built
/// for five days. vc found it on 2026-08-20 by auditing all 26 work packages by
/// hand and finding FOUR that disagreed -- which is the measurement this arm
/// exists to make unnecessary.
///
/// # It asks the gate rather than recomputing satisfaction
///
/// `contract::gate` is the single home for *is this scope closeable*, and it is
/// what `wp done` consults. Recomputing the same arithmetic here would be a
/// second answer to one question, and the two would disagree the first time
/// either changed -- with this arm reporting the disagreement as a defect in
/// the estate rather than in itself. `ProjectRefs` is passed for the same reason:
/// it is what the facade's own `gate` passes, so this reports what `wp done`
/// would decide and not what some other reference resolver would.
///
/// # Two directions, and only two, because the gate has only two answers
///
/// **`Done` over a blocked gate is the dangerous one** and it arrives with
/// nobody doing anything wrong: the gate is consulted at the moment of closing
/// and never again, so a legitimately-closed WP becomes a false green the
/// instant its contract grows. **Not-`Done` over a passing gate** is the
/// benign one -- the work is finished and the field understates it, which is
/// what makes a plan sequenced off these fields wrong.
///
/// **WHAT THIS DELIBERATELY DOES NOT REPORT: partial progress.** A
/// `NotStarted` WP at three criteria of four is visibly under way, and vc's
/// hand audit flagged one -- but the GATE cannot say it, because a gate answers
/// closeable or not. Inventing a third predicate here would put a claim in
/// `doctor` that no ruling backs and that `wp done` does not share, which is
/// the second-answer problem in a different direction. It is named here so the
/// gap is a stated limit rather than something a reader assumes is covered.
fn status_gate_disagreement(canon: &Canon, project: &Project, report: &mut Report) {
  let refs = crate::contract::ProjectRefs::new(project.root(), &canon.threads);
  for thread in &canon.threads {
    // Accumulated per THREAD, not per WP, because that is the unit
    // [`Report::admit`] scopes by and the unit whose status decides it.
    let mut found = Vec::new();
    // **A THREAD WITH NO CONTRACT IS NOT A DISAGREEMENT, AND THE FIRST CUT OF
    // THIS REPORTED NINETY-SIX OF THEM.** `gate` returns BLOCKED for a thread
    // with zero criteria -- correct for `wp done`, which must refuse to close
    // what has no contract -- and this estate carries 52 completed v2 threads
    // that were closed before criteria existed at all. Comparing a status
    // against a verdict that means "there is nothing to compare against"
    // produced a finding per work package, all of them false.
    //
    // Same for `acceptance: exempt`: the gate returns EXEMPT, which means the
    // thread declined to be judged, and reading that as "every criterion is
    // satisfied" would report a WIP work package as finished on a thread with
    // no criteria at all.
    //
    // **BOTH SKIPS ARE THE SAME RULE: this arm compares a status to a VERDICT,
    // and a gate that declines to judge has not returned one.**
    if thread.acceptance.is_some() || thread.criteria.is_empty() {
      continue;
    }
    let files = ThreadFiles::of(project, thread);
    for wp in &thread.wps {
      // **A WP WITH NO CRITERIA OF ITS OWN PASSES ITS GATE VACUOUSLY, AND THE
      // SECOND CUT OF THIS REPORTED TWO OF THEM.** `gate` filters the thread's
      // criteria to the WP's group and asks whether all of them are satisfied;
      // over an empty group that is true for the same reason `0 of 0` is always
      // green. ST0056/WP-15 and WP-16 are `Not Started` with zero criteria
      // each, and this arm called them work already done.
      //
      // **The skip is the same rule as the two above it, one level down: this
      // compares a status to a VERDICT ABOUT A CONTRACT, and an empty scope has
      // no contract to have a verdict about.** Three populations, one
      // sentence -- and each was found by driving the arm rather than by
      // reading it, which is why the count went 96, then 8, then this.
      let in_scope = thread
        .criteria
        .iter()
        .filter(|c| crate::id::group_of(&c.id) == crate::id::Group::Package(wp.seq))
        .count();
      if in_scope == 0 {
        continue;
      }
      let verdict =
        crate::contract::gate(thread, crate::contract::Scope::WorkPackage(wp.seq), &refs);
      // **`Exempt` IS NOT FOLDED IN WITH `Pass` HERE**, even though both mean
      // closeable to `wp done`. It cannot arise after the skip above, and
      // matching it anyway would leave a live arm nothing could reach -- which
      // reads as coverage and is not.
      let (class, detail) = match (wp.status, &verdict) {
        (crate::model::WpStatus::Done, crate::contract::Verdict::Blocked { .. }) => (
          FindingClass::StatusGateDisagreement,
          format!(
            "{} is recorded Done and its gate is BLOCKED -- it reads as finished work and would be refused if closed today",
            crate::id::wp_address_shown(&thread.id, wp.seq)
          ),
        ),
        (
          crate::model::WpStatus::NotStarted | crate::model::WpStatus::Wip,
          crate::contract::Verdict::Pass { fiat, .. },
        ) => {
          let recorded = match wp.status {
            crate::model::WpStatus::NotStarted => "Not Started",
            _ => "WIP",
          };
          // **THIS ARM REPORTED A FIAT-CLOSED SCOPE AS A SATISFIED ONE, AND
          // THE TWO RENDERS WERE BYTE-IDENTICAL.** Driven 2026-08-30: a WP
          // whose single criterion was `fc`'d and one whose single criterion
          // was satisfied by evidence produced the same line, to the byte,
          // while the close gate distinguished them in its own tally. So the
          // distinction was already computed and this surface was the one not
          // asking for it.
          //
          // **`fiat_close_is_visible_on_every_surface` EXCUSED `doctor` FROM
          // ITS CENSUS ON THE PREMISE THAT IT "reports inconsistencies, not
          // states".** True of the class and false of this arm: reporting that
          // a gate PASSES is a claim about the states underneath it. That row
          // of the census was the one with no test behind it, in the file
          // written because prose is the part the compiler does not read.
          if *fiat > 0 {
            (
              FindingClass::StatusGateDisagreementOverFiat,
              format!(
                "{} is recorded {recorded} and its gate PASSES with {fiat} of {in_scope} criterion(s) FIAT-CLOSED rather than satisfied -- the gate is unblocked by a ruling that the work was not worth finishing, which is what a fiat close is FOR, so it is this status field that is stale and not the close that is wrong",
                crate::id::wp_address_shown(&thread.id, wp.seq)
              ),
            )
          } else {
            (
              FindingClass::StatusGateDisagreement,
              // **IT STATES THE DISAGREEMENT AND NO LONGER INFERS THE CAUSE.**
              // This read `so anything sequencing off this field is planning
              // work that is already done` -- an inference from SATISFIED
              // CRITERIA to FINISHED WORK, and the two come apart on parked
              // scope: a park is recorded as its own satisfied criterion, so
              // the gate passes and the work has not started. Measured across
              // the fleet 2026-09-08: 9 work packages carry a park or defer
              // marker, and every one of the live ones is `not-started`, so
              // every one of them was being told its work was already done.
              //
              // **A REAL FINDING IS THE BEST POSSIBLE COVER FOR AN INVENTED
              // MECHANISM ATTACHED TO IT** -- the note two arms below already
              // says exactly that about this same detail line, and this is the
              // clause it did not catch.
              format!(
                "{} is recorded {recorded} and its gate PASSES -- every criterion in its scope is satisfied, so the status and the contract disagree about it",
                crate::id::wp_address_shown(&thread.id, wp.seq)
              ),
            )
          }
        }
        _ => continue,
      };
      // **THE DETAIL STATES WHAT WAS OBSERVED AND NOT WHY.** Its first version
      // said the close was consulted against a contract that has since GROWN --
      // which is the usual cause, is what happened to ST0056/04, and is not
      // something this arm measures. A real finding is the best possible cover
      // for an invented mechanism attached to it; the remedy on the class names
      // the causes as possibilities, where a detail line reads as a reading.
      found.push(Finding::new(files.wp(&wp.seq.stored()), class, detail));
    }
    report.admit(thread, found);
  }
}
/// Unwrap an ingest failure into findings. A refusal already carries them; any
/// other failure (an unreadable file, a bad directory) becomes one finding, so
/// the report shape does not change with the reason.
fn ingest_findings(e: &crate::ingest::IngestError) -> Vec<Finding> {
  match e {
    crate::ingest::IngestError::Refused(refusal) => refusal.findings.clone(),
    other => vec![Finding::new(
      "intent/",
      FindingClass::UnknownFileShape,
      format!("the committed canon could not be read: {other}"),
    )],
  }
}

// ---------------------------------------------------------------------------
// Model integrity
// ---------------------------------------------------------------------------

/// The file a finding about a thread or one of its children names (ST0096
/// WP-05): in the release's format a work package, criterion, test or
/// attachment is a record file of its own, and the finding names that file,
/// which is the one a person opens to fix it. In 3.4.0's format every child is
/// inside the thread's own file, so every finding names that.
///
/// **AND IT IS THE ONE ANSWER TO WHICH FILE HOLDS A CHILD** (ST1c2db93 close
/// sweep, A 1.2): `intent id` names a work package's canon file through it.
pub(crate) struct ThreadFiles {
  own: String,
  /// The intent directory, project-relative, and the thread's stored id, when
  /// the thread's own file is in the release's format.
  records: Option<(String, String)>,
}

impl ThreadFiles {
  /// The files that hold `thread`'s children, **BY THE THREAD FILE'S OWN
  /// FORMAT**, as ingest reads it. A thread file that does not read is the
  /// caller's error: the facade returns it, and never gives 3.4.0's answer in
  /// its place (close sweep, critic C1).
  pub(crate) fn read(project: &Project, thread: &Thread) -> Result<Self, Vec<Finding>> {
    let format = crate::ingest::thread_file_format(project, &thread.id)?;
    Ok(Self::in_format(project, thread, format))
  }

  /// [`Self::read`] for a finding. The canon was read whole before any check
  /// runs, so this second read of the schema fails only if the file changed
  /// under the run; the finding then names the thread's own file, which still
  /// holds the thread.
  fn of(project: &Project, thread: &Thread) -> Self {
    let format = crate::ingest::thread_file_format(project, &thread.id)
      .unwrap_or(crate::canon_format::CanonFormat::V3);
    Self::in_format(project, thread, format)
  }

  fn in_format(
    project: &Project,
    thread: &Thread,
    format: crate::canon_format::CanonFormat,
  ) -> Self {
    let records = match format {
      crate::canon_format::CanonFormat::V4 => {
        Some((project.relative(&project.intent_dir()), thread.id.stored()))
      }
      crate::canon_format::CanonFormat::V3 => None,
    };
    Self {
      own: project.relative(&project.thread_json(&thread.id)),
      records,
    }
  }

  fn child(&self, rel: impl FnOnce(&str) -> String) -> String {
    match &self.records {
      Some((intent, thread)) => format!("{intent}/{}", rel(thread)),
      None => self.own.clone(),
    }
  }

  pub(crate) fn wp(&self, id: &str) -> String {
    self.child(|thread| crate::project::canon_wp_rel(thread, id))
  }

  fn ac(&self, label: &str) -> String {
    self.child(|thread| crate::project::canon_ac_rel(thread, label))
  }

  fn at(&self, label: &str) -> String {
    self.child(|thread| crate::project::canon_at_rel(thread, label))
  }

  fn attachment(&self, path: &str) -> String {
    self.child(|thread| crate::project::canon_attachment_rel(thread, path))
  }

  /// Where the thread carries its attachments: their records' directory in
  /// the release's format, its own file in 3.4.0's (close sweep row A4.6).
  pub(crate) fn attachments(&self) -> String {
    self.child(|thread| {
      crate::project::canon_children_rel(thread, crate::project::CANON_ATTACHMENTS_DIR)
    })
  }
}

fn model_checks(thread: &Thread, canon: &Canon, files: &ThreadFiles, out: &mut Vec<Finding>) {
  let mut add = |file: String, detail: String, class: FindingClass| {
    out.push(Finding::new(file, class, detail));
  };

  // **An attachment's `bytes` and `sha256` DESCRIBE its `text`, and this is
  // where that stops being guaranteed.**
  //
  // `Attachment::new` is the only constructor and derives both, so nothing in
  // this codebase can make them disagree. **Deserialisation is not in this
  // codebase's gift**: `thread.json` is a file, a file can be edited, and serde
  // will happily read three fields that contradict each other.
  //
  // Reported rather than recomputed, for the reason the whole estate keeps
  // relearning. Silently fixing the hash makes the record agree with itself and
  // destroys the only evidence that something wrote a value it should not have
  // -- and a stored hash that no longer describes its content is exactly what
  // the skew check will later trust.
  for a in &thread.attachments {
    // **An OPAQUE attachment reaches here with NEITHER half when its sidecar
    // was never loaded, and that is a finding rather than a skip.** Canon
    // names bytes at `.canon/st/<ID>/<path>`; if nothing put them in the
    // model, the record describes a file this process cannot produce. Passing
    // over it would report the one attachment whose content nobody can eyeball
    // as the one with nothing to say about it.
    let Some(content) = a.as_bytes() else {
      add(
        files.attachment(&a.path),
        format!(
          "attachment {} is opaque and carries no bytes -- canon names {} byte(s) at sha256 {} \
           and the sidecar was not loaded",
          a.path, a.bytes, a.sha256
        ),
        FindingClass::ModelInconsistent,
      );
      continue;
    };
    let actual = crate::model::sha256_hex(content);
    if actual != a.sha256 {
      add(
        files.attachment(&a.path),
        format!(
          "attachment {} carries sha256 {} and its content hashes to {actual}",
          a.path, a.sha256
        ),
        FindingClass::ModelInconsistent,
      );
    } else if a.bytes as usize != content.len() {
      add(
        files.attachment(&a.path),
        format!(
          "attachment {} records {} bytes and its content is {}",
          a.path,
          a.bytes,
          content.len()
        ),
        FindingClass::ModelInconsistent,
      );
    }
  }

  // **The marked-legacy scope form's two rules, which the TYPE cannot state.**
  //
  // `scope` and `scope_legacy` are two optional fields, so the type permits
  // four combinations and only three of them mean anything: a recorded size, a
  // carried v2 value, or a field nobody ever wrote. **Carrying BOTH is the
  // contradiction** -- it says the work package is an `L` and also that its
  // size could not be expressed -- and a shape that can represent a
  // contradiction eventually stores one.
  //
  // And the carry policy is a rule about WHERE a legacy value may appear, not
  // about its shape: hv ratified that CLOSED threads convert
  // lossless-by-carrying while LIVE threads stay BLOCKED-until-clean.
  // Ingest's `record` applies that split at migration time; this catches one
  // that arrived any other way, including by hand.
  //
  // **BOTH OF THESE ARE ADVISORY AND THE FIRST WORDING SAID OTHERWISE, WHICH
  // COST TWO READERS AN EVENING.** It read "a live one is fixed, not carried"
  // -- an OBLIGATION, indistinguishable in tone from `broken-reference`, which
  // genuinely does refuse. Baize emits 66 of these and migrates at exit 0, so
  // vc read 66 refusals that had not happened and went looking for a hole in
  // AC-10.2's block arm; ic then read the `Blocked` enum, the nine residue
  // classes and the class gate's output to establish there was none. **The
  // estate did not send them, the sentence did**, and it fired toward
  // suspecting the migrator both times.
  //
  // vc has since ruled these do NOT block (D47): the reference RESOLVES, so
  // migrating one loses nothing, and `broken-reference` is the different
  // predicate that earns a refusal. A blocking class that fires on well-formed
  // estates is the guard that gets worked around.
  //
  // **So: a hygiene note describes a STATE, a refusal describes an OBLIGATION**
  // (ic). The policy explanation is kept deliberately -- it is the only place
  // the output says what the carry policy IS -- and losing that to gain the
  // tone would be the wrong trade.
  //
  // **IT IS KEPT AND IT IS SHORTER, 2026-09-07, AND THE TRADE THAT SENTENCE
  // FEARED IS NO LONGER THE ONE ON OFFER.** hv drove `-v` across the fleet:
  // Conflab printed 186 of these notes and Baize 66, each repeating ~150
  // characters of class policy that is identical on every instance. The report
  // now GROUPS by class and prints the class remedy once, so what remains here
  // is the per-instance fact plus the short form of the policy -- which is what
  // `FindingClass::Advisory`'s own doc demands in its own words: *what is per
  // instance goes in the detail, the class string carries only what is true of
  // the class*. The policy is not lost, it is not repeated at length, and the
  // check still says what the carry means.
  for wp in &thread.wps {
    if wp.scope.is_some() && wp.scope_legacy.is_some() {
      add(
        files.wp(&wp.seq.stored()),
        format!(
          "{} records a scope AND carries a legacy one ({:?}) -- these are alternatives, not a pair",
          wp.seq.heading(),
          wp.scope_legacy.as_ref().map(|l| &l.raw)
        ),
        FindingClass::ModelInconsistent,
      );
    }
    if wp.scope_legacy.is_some() && !thread.status.is_closed() {
      add(
        files.wp(&wp.seq.stored()),
        format!(
          "{} carries a legacy scope and its thread is still {} -- well-formed, nothing blocked; worth rewriting in the v3 vocabulary next time the thread is touched",
          wp.seq.heading(),
          thread.status.display()
        ),
        FindingClass::Advisory,
      );
    }
  }

  // **THE SAME TWO RULES ON THE ACCEPTANCE TEST'S OWN MARKED-LEGACY FORM, which
  // had the precedent and not the guard.**
  //
  // `file` and `legacy` are the same shape as `scope` / `scope_legacy` one type
  // over: the model generates both independently, so all four combinations are
  // constructible and only three mean anything. **Carrying BOTH says the row
  // cites a resolvable test path AND that its v2 reference could not be
  // expressed in the 0017 grammar** -- and a reference that is both migrated
  // and unmigratable is the state `--fix` produced when it destroyed one end of
  // a two-ended migration, which is the whole reason `Legacy` exists.
  //
  // Guarding one of two structurally identical invariants is the shape this
  // thread keeps finding: the uncovered one is not less likely to break, it is
  // only less likely to be looked at.
  for at in &thread.tests {
    if at.file.is_some() && at.legacy.is_some() {
      add(
        files.at(&at.id),
        format!(
          "{} cites a test file AND carries a legacy reference ({:?}) -- these are alternatives, not a pair",
          at.id,
          at.legacy.as_ref().map(|l| &l.raw)
        ),
        FindingClass::ModelInconsistent,
      );
    }
    if at.legacy.is_some() && !thread.status.is_closed() {
      add(
        files.at(&at.id),
        format!(
          "{} carries a legacy reference and its thread is still {} -- it RESOLVES, nothing blocked; worth rewriting in the v3 grammar next time the thread is touched",
          at.id,
          thread.status.display()
        ),
        FindingClass::Advisory,
      );
    }
  }

  // Duplicate natural ids WITHIN a thread. Across threads is ingest's job; a
  // thread that names the same criterion twice validates fine, because the
  // schema constrains each element and not the collection.
  for (kind, ids) in [
    (
      crate::id::IdKind::WorkPackage.as_str(),
      // The WHOLE id, never `heading()`'s short form (ST0095 WP-09): two
      // packages that share a short form are two packages, named as an
      // advisory below, not one declared twice.
      thread
        .wps
        .iter()
        .map(|w| w.seq.stored())
        .collect::<Vec<_>>(),
    ),
    (
      "criterion",
      thread.criteria.iter().map(|c| c.id.clone()).collect(),
    ),
    (
      "acceptance test",
      thread.tests.iter().map(|t| t.id.clone()).collect(),
    ),
  ] {
    let mut seen: Vec<&String> = Vec::new();
    for id in &ids {
      if seen.contains(&id) {
        add(
          files.own.clone(),
          format!(
            "{kind} {id} is declared more than once in {}",
            thread.id.shown()
          ),
          FindingClass::DuplicateId,
        );
      } else {
        seen.push(id);
      }
    }
  }

  // **A HASHED ID ANSWERS TO THE EVENT THAT MADE IT** (ST0095 WP-09, AC-09.2),
  // through `id::verify`, the design's one check: the thread's own id and each
  // of its packages'. And two of its packages whose short forms are equal are
  // named, advisory (AC-09.3); a package pair is compared only within its thread.
  if let Some(detail) = unverified(
    crate::id::IdKind::Thread.as_str(),
    &thread.id,
    thread.origin.as_deref(),
  ) {
    add(files.own.clone(), detail, FindingClass::IdNotFromOrigin);
  }
  for wp in &thread.wps {
    if let Some(detail) = unverified(
      crate::id::IdKind::WorkPackage.as_str(),
      &wp.seq,
      wp.origin.as_deref(),
    ) {
      add(
        files.wp(&wp.seq.stored()),
        format!("{} in {}", detail, thread.id.shown()),
        FindingClass::IdNotFromOrigin,
      );
    }
  }
  for (detail, _) in shared_short_forms(
    crate::id::IdKind::WorkPackage.plural(),
    thread.wps.iter().map(|wp| &wp.seq),
  ) {
    add(
      files.own.clone(),
      format!("{detail}, in {}", thread.id.shown()),
      FindingClass::ShortFormShared,
    );
  }

  // An acceptance test covering a criterion that does not exist. This is the
  // one that matters most: the close gate reads `covers` to decide whether a
  // criterion is satisfied, so a typo'd id means a test that proves nothing
  // while looking exactly like one that does.
  for test in &thread.tests {
    if test.covers.is_empty() {
      add(
        files.at(&test.id),
        format!(
          "{} covers nothing, so no criterion can ever be satisfied by it",
          test.id
        ),
        FindingClass::ModelInconsistent,
      );
    }
    for ac in &test.covers {
      if !thread.criteria.iter().any(|c| &c.id == ac) {
        add(
          files.at(&test.id),
          format!(
            "{} covers {ac}, which is not a criterion of {}",
            test.id,
            thread.id.shown()
          ),
          FindingClass::ModelInconsistent,
        );
      }
    }
    // A test-kind row with neither a file nor a legacy carry names nothing
    // runnable, so its green cannot be checked by anyone.
    if test.kind == AtKind::Test
      && test.file.is_none()
      && test.legacy.is_none()
      && test.status != AtStatus::ToWrite
    {
      add(
        files.at(&test.id),
        format!(
          "{} is a test row at {} with no file reference",
          test.id,
          crate::model::enum_str(&test.status)
        ),
        FindingClass::ModelInconsistent,
      );
    }

    // **Kind and status must agree, and this is the AT-side mirror of the
    // `Criterion` check below -- with ONE of its three enforcement points, not
    // three.** There the facade refuses the transition, the schema face refuses
    // the file, and doctor reports an estate that already carries one. Here
    // only the last exists, so this is not the backstop it is over there: it is
    // the whole of it, and it reports rather than prevents.
    //
    // **The DECISION is `AtStatus::permitted_for`, not this match**, for the
    // reason the `Criterion` arm records: a match that decides needs a `_` arm,
    // and a `_` arm goes quiet about the sixth variant nobody taught it.
    //
    // **WHAT MAKES THE OTHER TWO POINTS A TABLE AMENDMENT RATHER THAN MORE
    // CODE.** `at_set` writes any status onto any row and asks nothing about
    // kind, so the API is the door the nine rows came through -- and shutting
    // it means declaring a guard on Machine 5's four `at.set` edges, which hv
    // ratified on 2026-08-29 carrying `--` in every Guard cell. Enforcing it in
    // the verb body without the declaration is the shape `data-model.md`
    // already names and rejects. Landing the face clause first is worse still:
    // it would refuse a file the API can still write.
    if !test.status.permitted_for(test.kind) {
      let complaint = match (test.kind, test.status) {
        (AtKind::NonTest, AtStatus::ToWrite | AtStatus::Red | AtStatus::Green) =>
          "is `(non-test)` and carries a test result, which claims an outcome nothing ran -- a doc, eyeball or gate row records `n/a` and its satisfaction lives on the criterion's own line".to_string(),
        (AtKind::Test, AtStatus::Na) =>
          "is test-backed and records `n/a`, which is the doc / eyeball status -- a test row either has a result or is still `to-write`".to_string(),
        (kind, status) => format!(
          "records a status its kind cannot hold: {status:?} on a {kind:?} row"
        ),
      };
      add(
        files.at(&test.id),
        format!("{} {complaint}", test.id),
        FindingClass::ModelInconsistent,
      );
    }
  }

  // A criterion whose group names a work package that does not exist. Group
  // `00` is thread-level and always legitimate.
  //
  // **A THREAD WITH NO WORK PACKAGES AT ALL IS EXEMPT, and that is a model
  // correction rather than a suppression.** Grouping criteria BY work package
  // is a convention used where work packages exist; in a thread that has none,
  // the group number is a bare grouping device and `AC-01.1` never referenced a
  // WP-01, because there was never one to reference. Six threads in this estate
  // are built that way -- ST0043, ST0044, ST0045, ST0046, ST0050, ST0051 --
  // carrying 72 such rows between them, and v2 accepted every one.
  //
  // **The check keeps the value it actually had.** Measured on the hoisted
  // estate before the clause landed: of 72 orphan-group findings, 72 came from
  // threads with zero work packages and NONE came from the 37 threads that
  // carry them. So a group naming a missing WP in a thread that uses WPs is
  // still a genuine inconsistency and is still reported -- the clause removes
  // no finding this estate was ever entitled to raise.
  //
  // vc is correcting `data-model.md:193` ("group = WP seq or `00` for
  // ST-level") to match, which was written from ST0056's shape rather than
  // from the estate's.
  // **A criterion that is no longer being asked for is exempt, and this is the
  // same model correction as the clause above rather than a suppression.** The
  // check infers a criterion's work package from its ID prefix and, before this
  // clause, consulted no state at all -- so there was no way to record a work
  // package descoped TOGETHER WITH its criteria. Withdrawing the criteria left
  // them pointing at a WP that, by the act of withdrawing them, would never
  // exist.
  //
  // **Measured on Lamplight, 2026-09-07: 62 of 154 findings -- 40% of the whole
  // report -- were one estate's withdrawn rows.** 61 came from ST0356, where hv
  // withdrew WP-04..13's criteria in a ruling the store itself records with a
  // reason and a `by`; the gate reads `PASS 17/17, 65 withdrawn` while doctor
  // called the same 61 rows model-inconsistent. **The tool was reporting a
  // decision it had recorded as a defect.**
  //
  // `in_scope()` is the existing predicate and deliberately keeps `Fiat` IN
  // scope: a fiat-closed requirement is still being asked for and was closed
  // unmet, so its group naming a missing WP is still a real inconsistency.
  // Only `Descoped` and `Withdrawn` -- the two states that mean the requirement
  // stopped being asked for -- go quiet here.
  for criterion in &thread.criteria {
    // The rule and its words are `Thread::absent_package`'s, which `ac new`
    // and `at new` ask before they write (issue I81ecc7f).
    if criterion.state.in_scope()
      && let Some(seq) = thread.absent_package(&criterion.id)
    {
      add(
        files.ac(&criterion.id),
        thread.absent_package_words(&criterion.id, seq),
        FindingClass::ModelInconsistent,
      );
    }

    // **Kind and recorded state must agree, and the collapse made this
    // checkable in BOTH directions.** It used to ask one question -- does a
    // test-backed AC carry a stored `satisfied`? -- because that was the only
    // way the two-field model could contradict itself that anyone had named.
    // With one enum the rule is total: a test-backed criterion in scope records
    // `Computed` and nothing else, and an authored one never records
    // `Computed`.
    //
    // **The DECISION is `AcState::permitted_for`, not this match.** What lives
    // here is only the wording, because a finding has to read like something a
    // person can act on. The match below used to make the decision too, with a
    // `_ => None` arm -- so a sixth variant would have been consistent with
    // every kind and this check would have gone quiet about it. Now the model
    // decides, exhaustively, and the worst this can do is describe a real
    // mismatch generically.
    //
    // Three enforcement points, one rule: the facade refuses the transition,
    // the schema face refuses the file, and this reports an estate that already
    // carries it.
    //
    // **Which road is left, now that the first two are shut?** This used to say
    // "canon written by hand or carried from v2", and the hand-written half
    // stopped being true the moment the cross-field clause reached the schema
    // face -- such a file is refused at ingest and never becomes a model. What
    // remains is the CARRIED half, and it is enough on its own: the migration
    // reader (WP-10) is deliberately lenient where ingest is strict, so a v2 AC
    // that carried a satisfaction flag without a `(non-test)` marker arrives as
    // exactly this pair, having never met a schema. That road has no other
    // watcher.
    if !criterion.state.permitted_for(criterion.kind) {
      let complaint = match (criterion.kind, &criterion.state) {
        (AcKind::Test, AcState::Satisfied { .. } | AcState::Unsatisfied { .. }) =>
          "is test-backed but records its own satisfaction, which is double truth -- satisfaction comes from its covering tests, so its recorded state must be `computed`".to_string(),
        (AcKind::NonTest, AcState::Computed {}) =>
          "is `(non-test)` but records `computed`, which claims a satisfaction nothing computes -- an authored criterion has no covering tests to derive one from".to_string(),
        (kind, state) => format!(
          "records a state its kind cannot hold: {state:?} on a {kind:?} criterion"
        ),
      };
      add(
        files.ac(&criterion.id),
        format!("{} {complaint}", criterion.id),
        FindingClass::ModelInconsistent,
      );
    }

    // **A satisfaction with nothing behind it, on the one road still open to
    // it.** Same three enforcement points as the kind/state rule above and the
    // same division of labour: `Guard::EvidenceRecorded` refuses the API call,
    // `minLength` on the face refuses the file, and this reports an estate that
    // already carries one. What that leaves is the CARRIED half -- the
    // migration reader (WP-10) is deliberately lenient where ingest is strict,
    // so a v2 AC marked satisfied whose evidence text was blank arrives here
    // having never met a schema.
    //
    // **Reported rather than refused, because refusing it is a migration-policy
    // decision and not this module's.** The ruled policy is that a closed
    // thread converts lossless-by-carrying and a live one stays blocked until
    // clean; which of those a blank evidence makes it is hv's and vc's call, so
    // the estate says what it found and does not pre-empt them.
    if let AcState::Satisfied { evidence } = &criterion.state
      && evidence.trim().is_empty()
    {
      add(
        files.ac(&criterion.id),
        format!(
          "{} records satisfied with no evidence, and a non-test criterion has nothing else to show -- there is no test to re-run to find out whether it holds",
          criterion.id
        ),
        FindingClass::ModelInconsistent,
      );
    }

    // A descoped criterion naming a thread this project does not have is a
    // dangling promise: the requirement was moved somewhere that does not
    // exist, so nobody is holding it.
    if let AcState::Descoped { to, .. } = &criterion.state
      && !canon.threads.iter().any(|t| &t.id == to)
    {
      add(
        files.ac(&criterion.id),
        format!(
          "{} is descoped to {}, which is not a steel thread in this project",
          criterion.id,
          to.shown()
        ),
        FindingClass::ModelInconsistent,
      );
    }
  }

  // Related threads that do not exist.
  for related in &thread.related {
    if !canon.threads.iter().any(|t| t.id == related.id) {
      add(
        files.own.clone(),
        format!(
          "{} names {} as related, and there is no such steel thread",
          thread.id.shown(),
          related.id.shown()
        ),
        FindingClass::ModelInconsistent,
      );
    }
  }

  // Completion and status must agree in both directions, and the predicate on
  // both sides is `is_closed` rather than an equality with `Completed`. The
  // field records an END, and `Cancelled` is an end -- the facade already says
  // so by CLEARING the date on reopen (`cli_end_to_end.rs:329`), which is a
  // statement about ending rather than about completing.
  //
  // Asking the same question on both arms is what gains the dateless-cancelled
  // case, which an equality could not reach: it sat between the arms, flagged
  // by neither, because one arm asked only about `Completed` and the other
  // excluded everything else. A thread cancelled with no date recorded when
  // is a real inconsistency and nothing reported it.
  match (thread.status, &thread.completed) {
    // **THIS ARM IS `FieldNotRecorded` AND THE OTHER STAYS
    // `ModelInconsistent`, BECAUSE THEY ARE NOT THE SAME KIND OF WRONG.**
    // `ModelInconsistent`'s remedy reads *the canon says two things that cannot
    // both be true*. Of a closed thread with no date that is FALSE: the canon
    // says one thing and omits another. The omission is not the migration's
    // and not the operator's -- v2 never recorded the value, so there was
    // nothing to carry, and no command can author it without inventing data
    // about finished work. `FieldNotRecorded`'s remedy already reads exactly
    // right: *nothing to fix -- the artefact predates the field*.
    //
    // **MEASURED BEFORE IT WAS CHANGED, ON A REAL ESTATE** (vc's fleet audit,
    // handed to cc 2026-09-07): this single arm is 50 of Conflab's 53 counted
    // findings, on an estate that USES the field where it has it -- 64 threads
    // dated, 49 not -- so it is not *the convention is unknown there*. Two
    // source shapes, both checked in the v2 markdown: `completed:` absent
    // entirely, and `completed:` present with an empty value.
    //
    // **THE RECLASSIFICATION ALONE WOULD HAVE CHANGED NOTHING VISIBLE**, which
    // is why it landed with the counting fix above rather than before it: the
    // count and the exit code keyed on the class being spelled `Advisory`, so
    // a correctly-relabelled finding would still have been counted.
    (status, None) if status.is_closed() => add(
      files.own.clone(),
      format!(
        "{} is {} with no completion date",
        thread.id.shown(),
        status.display()
      ),
      FindingClass::FieldNotRecorded,
    ),
    (status, Some(date)) if !status.is_closed() => add(
      files.own.clone(),
      format!(
        "{} carries a completion date ({date}) while its status is {}",
        thread.id.shown(),
        crate::model::enum_str(&status)
      ),
      FindingClass::ModelInconsistent,
    ),
    _ => {}
  }
}

/// Whether a store snapshot holds nothing at all -- a cold cache.
///
/// Every table empty, not merely the threads table: a snapshot with rows in
/// `issues` and none in `threads` is a populated cache that disagrees, which
/// is exactly what the caller wants to hear about.
fn is_empty_snapshot(snapshot: &serde_json::Value) -> bool {
  snapshot.as_object().is_some_and(|tables| {
    tables
      .values()
      .all(|rows| rows.as_array().is_some_and(Vec::is_empty))
  })
}

// ---------------------------------------------------------------------------
// DB integrity -- the D01 rebuild-identity invariant
// ---------------------------------------------------------------------------

/// Rebuild the derived tables from canon into a throwaway in-memory store and
/// require the result to equal what is on disk.
///
/// This is the one DB check that can actually fail, and it is worth having
/// because it exercises the store's write-then-read path end to end: a model
/// field that does not survive the DDL round trip shows up here and nowhere
/// else. It uses an in-memory store so a health check never writes to the
/// project's own cache -- a doctor that repaired what it was measuring would
/// report on a state that no longer existed by the time anyone read it.
fn db_checks(canon: &Canon, project: &Project, access: Access, out: &mut Vec<Finding>) {
  // Rebuild into a throwaway in-memory store FIRST. If canon cannot be loaded
  // at all -- a duplicate id tripping a UNIQUE constraint is the live case --
  // that is the finding, and it is a far better diagnosis than the constraint
  // message the operator would otherwise meet through some unrelated command.
  let rebuilt = match Store::open_in_memory()
    .and_then(|mut fresh| fresh.rebuild(&canon.threads, &canon.issues).map(|()| fresh))
    .and_then(|fresh| fresh.derived_dump())
  {
    Ok(snapshot) => snapshot,
    Err(e) => {
      out.push(Finding::new(
        "intent/",
        FindingClass::ModelInconsistent,
        format!(
          "the committed canon cannot be loaded into a store, so no command that needs the DB can run: {e}"
        ),
      ));
      return;
    }
  };

  // Only now compare against what is on disk -- and ONLY IF THERE IS A DISK
  // STORE TO COMPARE AGAINST (issue 0454). `Store::open` creates the database
  // when there is none, so opening unconditionally meant a diagnosis WROTE a
  // store into a project that had none: a diagnostic verb creating the thing
  // it diagnoses, which no command asked for. The comment here reasoned from
  // D01's cache era, when the store was disposable and rebuilt by the next
  // command; D01 is reversed and the store is the source of truth. With no
  // file there is nothing to be stale, so this returns before opening, the
  // way `index_unreadable_without_a_facade` already does.
  //
  // **A STORE THAT EXISTS AND WILL NOT OPEN IS A FINDING** (issue 0455). It
  // used to return here without one, which was the cache era's reasoning left
  // in place after 0454. Driven: every other verb refused on such a store, and
  // each remedy sent the reader to `doctor`, which printed `0 finding(s)`.
  let Some(opened) = store_for_checks(project, access) else {
    return;
  };
  let unreadable = |out: &mut Vec<Finding>, cause: crate::store::StoreError| {
    out.push(store_unreadable_finding(project, &cause));
  };
  let store = match opened {
    Ok(store) => store,
    Err(cause) => return unreadable(out, cause),
  };
  let on_disk = match store.derived_dump() {
    Ok(on_disk) => on_disk,
    Err(cause) => return unreadable(out, cause),
  };
  let held_boards = match store.hydrate_boards() {
    Ok(boards) => boards,
    Err(cause) => return unreadable(out, cause),
  };

  // **THE BOARDS ARE COMPARED HERE AND NOT THROUGH THE DUMP BELOW** (issue
  // 0495). The dump carries the thread and issue tables and no whiteboard row,
  // so a board write whose render was refused left the row in the store and out
  // of `board.json`, and this arm said nothing while the same failure on a
  // thread was reported. The dump is the wrong instrument for a board: its rows
  // carry an INTEGER id that a rebuild renumbers, so every estate whose nodes
  // wrote interleaved would read as stale forever. `board_changes` is the keyed
  // comparison a restore already applies, so this arm and the write cannot
  // disagree about what differs. A store holding no board row is cold for the
  // reason given below, and is skipped on the same terms.
  //
  // **EXCEPT A STORE THAT HOLDS THE ESTATE AND NOT ITS BOARDS, WHICH IS NOT
  // COLD** (issue 0535). A cold warm carries the boards now, so a store holding
  // threads, issues or nodes and not the migrated board a `board.json` records
  // was warmed by an Intent before 0535, or took `wb register` over a board it
  // never held. Every write that renders boards refuses that state, so it is
  // named here before anyone runs one, in this arm's class and with the
  // refusal's own remedy. A node named here is left out of the stale-board
  // finding below, whose remedy is a re-render: that is the write that empties
  // this board.
  //
  // **AND A BOARD THE STORE HOLDS DIFFERENTLY FROM A FILE THAT MOVED IS NAMED
  // THE SAME WAY** (issue 0554 (b)): a pull brought it, and the stale-board
  // finding's re-render is the write that would discard it.
  let moved = match store
    .file_index()
    .map_err(|e| e.to_string())
    .and_then(|index| {
      crate::ingest::boards_moved_on_disk(project, &index).map_err(|e| e.to_string())
    }) {
    Ok(moved) => moved,
    Err(cause) => {
      out.push(Finding::new(
        project.relative(&project.db_path()),
        FindingClass::Advisory,
        format!("whether a board.json moved since the store recorded it was not read: {cause}"),
      ));
      std::collections::BTreeSet::new()
    }
  };
  let lacking = crate::model::boards_ahead_of_the_store(&held_boards, &canon.boards, &moved);
  if !lacking.is_empty() && (!held_boards.is_empty() || !is_empty_snapshot(&on_disk)) {
    out.push(Finding::new(
      project.relative(&project.db_path()),
      FindingClass::StoreStale,
      format!(
        "board.json on disk records a migrated board the runtime store does not hold, or holds differently from a file that changed after the store last wrote it, for {} -- {}",
        lacking.join(", "),
        crate::facade::BOARDS_NOT_IN_THE_STORE_REMEDY
      ),
    ));
  }
  if !held_boards.is_empty() {
    let stale: Vec<String> = stale_boards(&held_boards, &canon.boards)
      .into_iter()
      .filter(|node| !lacking.contains(node))
      .collect();
    if !stale.is_empty() {
      out.push(Finding::new(
        project.relative(&project.db_path()),
        FindingClass::StoreStale,
        format!(
          "the runtime store's whiteboard rows do not match the board.json on disk for {} -- where the store is ahead, {}; where the file is ahead, the next ingest takes it. On a shared tree this is also the normal state for the duration of ANOTHER node's board write, so it is reported and never counted",
          stale.join(", "),
          crate::facade::BOARD_RERENDER_REMEDY
        ),
      ));
    }
  }

  // A COLD store is not a stale one. `intent/.cache/` is gitignored (D21), so
  // an empty store is the normal state of every fresh clone, and the extract
  // on disk is what it is re-created from. Reporting it would fire on the
  // commonest healthy state there is, which is how a health check teaches
  // people to ignore health checks.
  //
  // Note the reasoning changed under the reversed D01 even though the
  // behaviour did not: this is silent because a cold store is EXPECTED and
  // re-creatable from the committed extract, NOT because losing a store is
  // harmless. It is not harmless once the store holds anything the extract
  // does not.
  //
  // A cache with CONTENT that disagrees is different: it was written by an
  // older binary or by something out of band, and reads served from it would
  // be answering from a model nobody committed.
  if is_empty_snapshot(&on_disk) {
    return;
  }

  // **`StoreStale` AND NOT `ModelInconsistent`, WHICH IS A CLASS CHANGE AND NOT
  // A WORDING ONE** (issue `0313`, ruled by vc 2026-09-13). What this arm
  // measures is whether COMMANDS will answer from a stale model -- its own
  // detail says so in as many words -- and the commit's integrity is judged by
  // the canon-based arms beside it. Under the blocking class it refused a
  // commit on a shared tree every time a peer was mid canon write, and cleared
  // itself with nobody acting.
  if on_disk != rebuilt {
    out.push(Finding::new(
      project.relative(&project.db_path()),
      FindingClass::StoreStale,
      "the runtime store does not match a rebuild from committed canon -- commands are answering from the store and will report the stale model until it is refreshed. On a shared tree this is also the normal state for the duration of ANOTHER node's canon write, so it is reported and never counted",
    ));
  }
}

/// The migrated nodes whose boards differ between the store and `board.json`
/// on disk, by moniker.
///
/// **A NODE NOT YET MIGRATED IS LEFT OUT ON BOTH SIDES**, for the reason
/// `views::skew_against` skips it: its markdown is still the board, so it has no
/// `board.json` to be behind. Each node is diffed on its own so the finding
/// can name it.
fn stale_boards(held: &[Board], on_disk: &[Board]) -> Vec<String> {
  fn migrated(boards: &[Board]) -> std::collections::BTreeMap<&str, &Board> {
    boards
      .iter()
      .filter(|b| b.node.migrated_at.is_some())
      .map(|b| (b.node.moniker.as_str(), b))
      .collect()
  }
  fn side<'a>(boards: &std::collections::BTreeMap<&str, &'a Board>, node: &str) -> &'a [Board] {
    boards.get(node).map_or(&[], |b| std::slice::from_ref(*b))
  }
  let (held, on_disk) = (migrated(held), migrated(on_disk));
  let nodes: std::collections::BTreeSet<&str> =
    held.keys().chain(on_disk.keys()).copied().collect();
  nodes
    .into_iter()
    .filter(|node| !board_changes(side(&held, node), side(&on_disk, node)).is_empty())
    .map(str::to_string)
    .collect()
}

/// The committed event files (ST0078 P1): each must read as an envelope under
/// its own id, and the store must hold every one.
///
/// **WHAT THIS DOES NOT DO IS THE BOUNDARY THAT KEEPS D01 INTACT.** Nothing here
/// rebuilds state from events, and nothing compares canon against them: canon
/// is the state extract and the events are the act record, so a disagreement
/// between the two is history, not a defect. Only the files' own integrity and
/// whether the store has taken them are checked.
///
/// A file that is not JSON at all is not reported here: the tree scan reports
/// every such `.json` file as `malformed-json` already.
///
/// **A committed event the store lacks is store-stale**, the same reading as a
/// store behind its canon: the next ingest takes it, since ingest is additive. A
/// cold store is skipped for the reason [`db_checks`] gives -- an empty store
/// is every fresh clone's healthy state -- and so is a store that will not
/// open, which that function also leaves unreported.
fn event_checks(project: &Project, access: Access, out: &mut Vec<Finding>) {
  use crate::event::EventFileError;
  let files = match crate::ingest::read_event_files(project) {
    Ok(files) => files,
    Err(e) => {
      out.push(Finding::new(
        project.relative(&project.events_dir()),
        FindingClass::UnknownFileShape,
        format!("the committed event files could not be read: {e}"),
      ));
      return;
    }
  };
  let mut committed = Vec::new();
  for (path, read) in files {
    let rel = project.relative(&path);
    match read {
      Ok(event) => committed.push((rel, event.id)),
      Err(EventFileError::NotJson(_)) => {}
      // A file that is not an envelope, and a stamp outside the pattern the
      // schema publishes (issue 0735), are schema violations. Each event-file
      // finding here carries the error's own remedy in place of its class's
      // (issue 0738): the classes say "correct the field" and "move or rename
      // it", and an event file is written once by the store, so it is
      // restored, never mended by hand.
      Err(e @ (EventFileError::NotAnEnvelope(_) | EventFileError::Misstamped { .. })) => {
        out.push(
          Finding::new(rel, FindingClass::SchemaInvalid, e.to_string()).with_remedy(e.remedy()),
        );
      }
      Err(e @ (EventFileError::NameDisagrees { .. } | EventFileError::Unstamped { .. })) => {
        out.push(
          Finding::new(rel, FindingClass::UnknownFileShape, e.to_string()).with_remedy(e.remedy()),
        );
      }
    }
  }
  if committed.is_empty() {
    return;
  }
  let Some(Ok(store)) = store_for_checks(project, access) else {
    return;
  };
  let (Ok(held), Ok(derived)) = (store.event_ids(), store.derived_dump()) else {
    return;
  };
  if held.is_empty() && is_empty_snapshot(&derived) {
    return;
  }
  let missing: Vec<&str> = committed
    .iter()
    .filter(|(_, id)| !held.contains(id))
    .map(|(rel, _)| rel.as_str())
    .collect();
  if let Some(first) = missing.first() {
    out.push(Finding::new(
      project.relative(&project.db_path()),
      FindingClass::StoreStale,
      format!(
        "the store does not hold {} committed event file(s), first {first} -- they arrived by a pull or a checkout the store has not ingested, and the next ingest of the tree takes them, since event ingest only ever adds",
        missing.len()
      ),
    ));
  }
}

// ---------------------------------------------------------------------------
// File checks
// ---------------------------------------------------------------------------

/// The roster README against what `wb init --apply` would render now (ST0092
/// WP-07): `roster-readme-edited` for a hand edit outside its block or wrong
/// markers, and `roster-readme-behind` for a README a newer render would
/// change. **SHOWN, NEVER COUNTED** (vc's rulings on WP-07): the block is the
/// project's, and the hard stop is the apply's refusal. A board that declares no
/// profile, or a README never rendered, has nothing to judge.
fn roster_readme_advisories(
  project: &Project,
  canon: &crate::ingest::Canon,
  ctx: &RenderContext<'_>,
) -> Vec<Finding> {
  let Some(declared) = canon.declaration.as_ref() else {
    return Vec::new();
  };
  if declared.readme_baseline.is_none() {
    return Vec::new();
  }
  let path = project.whiteboard_dir().join(crate::roster_readme::FILE);
  let file = project.relative(&path);
  let advisory = |why: String| {
    vec![Finding::new(
      file.clone(),
      FindingClass::Advisory,
      format!("the roster README could not be judged against its render: {why}"),
    )]
  };
  let teams = match crate::teams::installed() {
    Ok(teams) => teams,
    Err(e) => return advisory(e.to_string()),
  };
  let resolved = match teams.resolve(&[], Some(declared), false) {
    Ok(resolved) => resolved,
    Err(e) => return advisory(e.to_string()),
  };
  let brief = match teams.profile(&resolved.base) {
    Ok(profile) => profile.brief,
    Err(e) => return advisory(e.to_string()),
  };
  let template = match crate::install::home()
    .map(|home| {
      home
        .join(crate::install::MARKER)
        .join(crate::roster_readme::TEMPLATE)
    })
    .map_err(|e| e.to_string())
    .and_then(|source| std::fs::read_to_string(source).map_err(|e| e.to_string()))
  {
    Ok(text) => text,
    Err(why) => return advisory(why),
  };
  let registered: Vec<crate::roster_readme::Registered<'_>> = canon
    .boards
    .iter()
    .map(|b| {
      (
        b.node.moniker.as_str(),
        b.node.name.as_str(),
        b.node.role.as_str(),
        b.node.remit.as_deref(),
      )
    })
    .collect();
  let roster = crate::roster_readme::Roster::of(&resolved, &registered, &brief);
  let rendered = match crate::roster_readme::render(&template, &roster, project.config(), ctx) {
    Ok(text) => text,
    Err(fault) => return advisory(fault.to_string()),
  };
  let existing = match std::fs::read_to_string(&path) {
    Ok(text) => Some(text),
    Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
    Err(e) => return advisory(e.to_string()),
  };
  match crate::roster_readme::standing(
    existing.as_deref(),
    declared.readme_baseline.as_deref(),
    &rendered,
  ) {
    crate::roster_readme::Standing::Current | crate::roster_readme::Standing::NeverRendered => {
      Vec::new()
    }
    crate::roster_readme::Standing::Behind => vec![Finding::new(
      file,
      FindingClass::RosterReadmeBehind,
      "this build renders it differently: only text the renderer owns differs".to_string(),
    )],
    crate::roster_readme::Standing::Edited(e) => vec![Finding::new(
      file,
      FindingClass::RosterReadmeEdited,
      e.to_string(),
    )],
  }
}

/// A board that has left the profile it declares (ST0092 WP-09): a declared
/// seat registered with another name or role, a declared seat not registered,
/// and an inbox view on disk for a pair the declaration closes. **SHOWN, NEVER
/// COUNTED** (vc's ruling): each reports from the day it ships, and whether any
/// gates is hv's to say once the fleet census has measured it. A board that
/// declares no profile has nothing to measure against, and is no finding.
///
/// **THE SAME ANSWERS `wb init` ACTS ON**, so a finding names what its remedy's
/// dry run prints: the seats come from [`crate::teams::plan`], and the views
/// from the one function the apply removes them by.
fn team_drift_advisories(project: &Project, canon: &Canon) -> Vec<Finding> {
  let Some(declared) = canon.declaration.as_ref() else {
    return Vec::new();
  };
  let declaration_file = project.relative(&project.declaration_json());
  let advisory = |why: String| {
    vec![Finding::new(
      declaration_file.clone(),
      FindingClass::Advisory,
      format!("the board could not be measured against the profile it declares: {why}"),
    )]
  };
  let resolved = match crate::teams::installed() {
    Ok(teams) => match teams.resolve(&[], Some(declared), false) {
      Ok(resolved) => resolved,
      Err(e) => return advisory(e.to_string()),
    },
    Err(e) => return advisory(e.to_string()),
  };
  let profile = std::iter::once(resolved.base.as_str())
    .chain(resolved.layers.iter().map(String::as_str))
    .collect::<Vec<_>>()
    .join(" + ");
  let roster: Vec<crate::teams::RosterRow<'_>> = canon
    .boards
    .iter()
    .map(|b| {
      (
        b.node.moniker.as_str(),
        b.node.name.as_str(),
        b.node.role.as_str(),
        b.node.remit.as_deref(),
      )
    })
    .collect();
  // A retired seat is planned as retired, so it reads neither as registered
  // nor as missing; doctor plans no change of base, so nothing is retiring.
  let retired = crate::teams::retirements(&canon.boards);
  let mut out = Vec::new();
  for seat in crate::teams::plan(&resolved, &roster, &retired, &[]) {
    match seat.verdict {
      crate::teams::Verdict::Register => out.push(Finding::new(
        declaration_file.clone(),
        FindingClass::SeatNotRegistered,
        format!(
          "profile `{profile}` declares seat `{}` ({}, {}), and no board registers it",
          seat.moniker, seat.name, seat.role
        ),
      )),
      crate::teams::Verdict::Correct {
        held_name,
        held_role,
      } => out.push(Finding::new(
        project.relative(&project.board_json(&seat.moniker)),
        FindingClass::SeatDiffersFromProfile,
        format!(
          "seat `{}` is registered as {held_name}, {held_role}, and profile `{profile}` declares it {}, {}",
          seat.moniker, seat.name, seat.role
        ),
      )),
      // Named as retired only where the profile declares the seat; a retired
      // node the profile does not name is no drift from it.
      crate::teams::Verdict::Retired { reason }
        if resolved.seats.iter().any(|s| s.moniker == seat.moniker) =>
      {
        out.push(Finding::new(
          project.relative(&project.board_json(&seat.moniker)),
          FindingClass::SeatRetired,
          format!(
            "profile `{profile}` declares seat `{}` ({}, {}), and it is retired: {reason}; `{}` reinstates it",
            seat.moniker,
            seat.name,
            seat.role,
            crate::model::register_form(&seat.moniker)
          ),
        ));
      }
      crate::teams::Verdict::Unchanged
      | crate::teams::Verdict::Outside
      | crate::teams::Verdict::Retired { .. }
      | crate::teams::Verdict::Retire => {}
    }
  }
  for view in crate::facade::Facade::closed_pair_views(project, &canon.boards, declared) {
    out.push(Finding::new(
      project.relative(&view),
      FindingClass::ClosedPairView,
      format!(
        "profile `{profile}` reaches `{}` only through `{}`, so no render writes this view: it is left from before the board declared its team",
        declared.human, declared.mediator
      ),
    ));
  }
  out
}

/// Every `board.json` still in the old shape, and every old message no board
/// can carry, as uncounted advisories (issue 0612).
///
/// **NAMED, NEVER COUNTED.** A board in the old shape is read and converted by
/// the one reader, so nothing is wrong with the estate: it is waiting for the
/// re-render that one board write does, and a commit refused for that would be
/// an outage on the day it upgrades. A message whose sender has no board is
/// not carried, because a message lives on its sender's board now, and the old
/// file keeps it in git; saying so is the whole of the remedy.
fn board_shape_advisories(project: &Project) -> Vec<Finding> {
  let on_disk = match crate::ingest::boards_on_disk(project) {
    Ok(on_disk) => on_disk,
    Err(e) => {
      return vec![Finding::new(
        project.relative(&project.whiteboard_dir()),
        FindingClass::Advisory,
        format!("the boards could not be read to say which are in the old shape: {e}"),
      )];
    }
  };
  let mut out = Vec::new();
  for node in &on_disk.behind {
    out.push(Finding::new(
      project.relative(&project.board_json(node)),
      FindingClass::BoardSchemaBehind,
      format!(
        "in `{}`, the shape before a seat's remit: this binary reads it unchanged, and the next board write re-renders it in `{}`",
        crate::model::BOARD_SCHEMA_V4_0,
        crate::model::BOARD_SCHEMA
      ),
    ));
  }
  for node in &on_disk.old_shape {
    out.push(Finding::new(
      project.relative(&project.board_json(node)),
      FindingClass::Advisory,
      format!(
        "in the old shape (`{}`), where a message sat with its recipient: this binary reads it, and the next board write re-renders every `board.json` and inbox view in `{}` -- one mechanical commit, the coordinating node's or hv's",
        crate::model::BOARD_SCHEMA_V3,
        crate::model::BOARD_SCHEMA
      ),
    ));
  }
  for m in &on_disk.uncarried {
    out.push(Finding::new(
      project.relative(&project.board_json(&m.board)),
      FindingClass::Advisory,
      format!(
        "carries a message from `{}` recorded {} whose sender has no board: a message lives on its sender's board now, so this one is not carried, and the old file keeps it in git",
        m.sender, m.recorded_at
      ),
    ));
  }
  out
}

fn file_checks(
  project: &Project,
  canon: &Canon,
  ctx: &RenderContext<'_>,
  store: Option<&crate::store::Store>,
  before: &std::collections::BTreeMap<String, String>,
  tracked_views: &Result<Option<Vec<String>>, crate::gitstate::GitStateError>,
  report: &mut Report,
) {
  // **`doctor` ASKS THE MANIFEST, and until now it did not.** The three-state
  // answer already existed for exactly this reader -- `realised_threads`'s own
  // doc said *"the value exists here so that `doctor` can ask; that it does not
  // yet ask is a gap, not a design"* -- and the gap cost 234 false findings the
  // evening the estate dehydrated.
  //
  // Fail-open by construction: an absent OR unreadable manifest declares
  // everything, so a project that has never run `organize` is checked exactly as
  // it was before this landed.
  //
  // ST0096 WP-01: an upgraded project answers from its records, through the one
  // owner. A project state that does not read is reported by
  // `canon_format_behind` as its own finding, so this reporter reads it as
  // 3.4.0's format, the manifest's, and keeps checking.
  let format = crate::intentfiles::reported_format(project);
  let realised = crate::intentfiles::of_project(project, format, &canon.threads, &canon.issues);
  // **AND READ ONCE MORE, AFTER A VIEW THE FIRST READ DOES NOT EXCUSE**
  // (issue 0630), so a write that lands and records its views while this reads
  // them is matched too. Lazily, so a tree with no difference reads the index
  // once, and once only, so a tree full of hand edits does not read it per
  // view. What stays counted is a write read between its last rename and its
  // record: a false refusal in that window, never a hand edit excused.
  let after: std::cell::OnceCell<Result<std::collections::BTreeMap<String, String>, String>> =
    std::cell::OnceCell::new();
  let last_render = |rel: &str, sha: &str| {
    before.get(rel).is_some_and(|recorded| recorded == sha)
      || store.is_some_and(|store| {
        after
          .get_or_init(|| store.last_renders().map_err(|cause| cause.to_string()))
          .as_ref()
          .is_ok_and(|now| now.get(rel).is_some_and(|recorded| recorded == sha))
      })
  };
  // **AN AGGREGATE VIEW GIT DOES NOT TRACK IS THIS CLONE'S OWN RENDER** (ST0096,
  // AC-02.3; cc's meaning, 2026-11-20): a commit carries it neither missing
  // nor stale, so it is shown and never counted, and a fresh clone's first
  // commit passes the gate. **ASKED ONLY INSIDE A WORK TREE**: outside one no
  // commit gate refuses anything, and a git that could not be asked may be
  // hiding a tracked one, so either way each view is checked as before this
  // release, and the advisory beside the store's says when git was not asked.
  let aggregate = project.aggregate_view_matcher();
  let own_render = |rel: &str| {
    aggregate(rel)
      && matches!(tracked_views, Ok(Some(tracked)) if !tracked.iter().any(|path| path == rel))
  };
  let skew = views::skew_against(
    project,
    canon,
    ctx,
    format,
    &realised,
    &last_render,
    &own_render,
  );
  if let Some(Err(cause)) = after.get() {
    report.findings.push(Finding::new(
      project.relative(&project.db_path()),
      FindingClass::Advisory,
      format!(
        "the file index was not read again after the views ({cause}), so a view whose write landed while doctor read it reads as a hand edit"
      ),
    ));
  }
  report.views_checked = views::render_all(project, canon, ctx).len();
  report.findings.extend(skew);
  report.findings.extend(board_shape_advisories(project));
  report
    .findings
    .extend(roster_readme_advisories(project, canon, ctx));
  report
    .findings
    .extend(team_drift_advisories(project, canon));

  // **Every file under a thread that nothing in the model holds, named.** The
  // classifier is `Project::classify` rather than a list repeated here: a
  // second opinion about what an attachment is would let a file be carried by
  // ingest and reported as uncovered by this, or the reverse and worse.
  for thread in &canon.threads {
    // A tree that does not read is said, never taken for one that holds
    // nothing the model does not.
    let files = match project.thread_files(&thread.id) {
      Ok(files) => files,
      Err(e) => {
        report.findings.push(Finding::new(
          project.relative(&project.thread_dir(&thread.id)),
          FindingClass::Advisory,
          format!("the thread's tree was not read, so a file in it that nothing holds is not named here: {e}"),
        ));
        continue;
      }
    };
    for rel in files {
      match crate::project::Project::classify(&rel) {
        crate::project::ThreadFile::Attachment => {}
        crate::project::ThreadFile::GeneratedView | crate::project::ThreadFile::Canon => continue,
        // **COUNTED, BECAUSE A COMMIT CARRIES IT AND A DISK THAT FOLDS CASE
        // BREAKS ON IT** (issue 0719): no door carries it, so nothing else in
        // this report would name it.
        crate::project::ThreadFile::CaseVariant { of } => {
          report.findings.push(Finding::new(
            project.relative(&project.thread_dir(&thread.id).join(&rel)),
            FindingClass::CaseVariant,
            crate::project::Project::case_variant_detail(&of),
          ));
          continue;
        }
      }
      let path = project.thread_dir(&thread.id).join(&rel);
      // **THE SAME QUESTION, ASKED OF THE SAME FUNCTION AS THE CARRIER.**
      // `within_attachment_cap` has one home for exactly this pair of callers:
      // if this surface and `collect_attachments` ever disagreed, a file would
      // be refused by the carrier and unlisted here -- the silent gap this
      // report exists to close, arriving through the door built to close it.
      // A comparison written out twice is that disagreement waiting to happen.
      let Ok(meta) = std::fs::metadata(&path) else {
        continue;
      };
      if !crate::project::within_attachment_cap(meta.len()) {
        report.unattached.push(format!(
          "{} ({} bytes, over the {}-byte cap)",
          project.relative(&path),
          meta.len(),
          crate::project::ATTACHMENT_CAP_BYTES
        ));
      }
    }
  }
  report.unattached.sort();

  // **WHAT A COMMIT HOLDS, READ ONLY WHILE GIT MAKES ONE** (issue I841398a).
  // git names the index of the commit it is making in `GIT_INDEX_FILE` for
  // every commit hook, a plain `git commit`, `--only` and `-a` alike, and each
  // git read here then reads that index. So the gate judges the commit, and
  // its hook does not change (hv decision 107). Outside a commit nothing
  // staged is judged: the index is work in progress there. A repair that
  // writes a thread's views while a merge has staged its record, as
  // `sync --apply` does after a pull, ends in a doctor run of its own, and
  // that run must not fail the repair for a state no commit holds (dc's
  // booking, 2026-12-01). The commit that follows is judged at the gate.
  let staged = if commit_index_named() {
    staged_paths(project, report)
  } else {
    std::collections::BTreeSet::new()
  };
  half_staged(project, canon, &staged, report);

  // The working tree, scanned fresh. `previous` is empty deliberately: doctor
  // asks "can every modelled file be read as what it claims to be", which does
  // not depend on what changed since last time, and passing the stored index
  // would make the answer depend on when doctor last ran.
  match sync::scan(project.root(), &[]) {
    Ok(entries) => {
      report.files_checked = entries.len();
      for entry in entries.iter().filter(|e| e.state == FileState::Unparsed) {
        report.findings.extend(entry.findings.iter().cloned());
      }
      // **THE FOLD IS READ HERE, ONCE, AND HANDED IN** (issue 0722), so the
      // check below stays a function of what it is given; an unread fold is
      // said, by `Project::disk_folds_case`'s rule, and claims nothing.
      let (fold, unread) = crate::project::fold_or_finding(project);
      report.findings.extend(unread);
      attachment_drift(project, canon, &entries, fold, &staged, report);
    }
    Err(e) => report.findings.push(Finding::new(
      project.relative(project.root()),
      FindingClass::UnknownFileShape,
      format!("the working tree could not be scanned: {e}"),
    )),
  }
}

/// Whether git is making a commit and has named its index: git sets
/// `GIT_INDEX_FILE` for every commit hook (issue I841398a). Read once, here,
/// so the staged checks belong to the commit gate and to nothing else.
fn commit_index_named() -> bool {
  std::env::var_os("GIT_INDEX_FILE").is_some()
}

/// Every path the commit being made changes, project-relative (issue
/// I841398a). Outside a work tree nothing is staged. A git that refuses is
/// said, and nothing is taken as staged, so neither staged check claims a pass
/// it did not make.
fn staged_paths(project: &Project, report: &mut Report) -> std::collections::BTreeSet<String> {
  match crate::gitstate::staged(project.root(), &[".".to_string()]) {
    Ok(paths) => paths.into_iter().collect(),
    Err(e) => {
      report.findings.push(Finding::new(
        project.relative(project.root()),
        FindingClass::Advisory,
        format!(
          "git did not say what the next commit stages ({e}), so a commit that holds half of a pair, or an attachment its record does not hold, is not refused here"
        ),
      ));
      std::collections::BTreeSet::new()
    }
  }
}

/// Each pair of files one verb writes together, project-relative (issue
/// I841398a): a board's `board.json` with its `wip.md` and with each inbox
/// view rendered from it, a thread's record with its cover, a work package's
/// record with its cover, an issue's record with its view, and an
/// attachment's file with its record.
///
/// **PAIRS, NOT A THREAD'S WHOLE SET OF FILES.** Two seats in one checkout
/// work on one thread's packages, and each commits its own. A check over the
/// whole set would refuse each seat's commit for the other seat's work.
fn written_pairs(project: &Project, canon: &Canon, report: &mut Report) -> Vec<(String, String)> {
  let rel = |path: std::path::PathBuf| project.relative(&path);
  let mut pairs = Vec::new();
  match project.board_nodes() {
    Ok(nodes) => {
      for node in &nodes {
        let board = rel(project.board_json(node));
        pairs.push((board.clone(), rel(project.wb_board_view(node))));
        for recipient in nodes.iter().filter(|r| *r != node) {
          pairs.push((board.clone(), rel(project.wb_inbox_view(recipient, node))));
        }
      }
    }
    Err(e) => report.findings.push(Finding::new(
      rel(project.whiteboard_dir()),
      FindingClass::Advisory,
      format!(
        "the whiteboard was not read ({e}), so a commit that holds half of a board's files is not refused here"
      ),
    )),
  }
  for thread in &canon.threads {
    let files = ThreadFiles::of(project, thread);
    pairs.push((
      rel(project.thread_json(&thread.id)),
      rel(project.info_view(&thread.id)),
    ));
    for wp in &thread.wps {
      pairs.push((
        files.wp(&wp.seq.stored()),
        rel(project.wp_info_view(&thread.id, wp.seq)),
      ));
    }
    for att in &thread.attachments {
      pairs.push((
        rel(project.thread_dir(&thread.id).join(&att.path)),
        files.attachment(&att.path),
      ));
    }
  }
  for issue in &canon.issues {
    pairs.push((
      rel(project.issue_json(issue.number)),
      rel(project.issue_view(issue.number)),
    ));
  }
  pairs
}

/// **A COMMIT THAT HOLDS ONE HALF OF A PAIR IS REFUSED, AND THE OTHER HALF IS
/// NAMED** (issue I841398a, the issue's own smaller step): a staged half whose
/// other half is changed and not staged. Where both halves are staged, the
/// commit holds the two as they were staged together, so nothing is said.
fn half_staged(
  project: &Project,
  canon: &Canon,
  staged: &std::collections::BTreeSet<String>,
  report: &mut Report,
) {
  if staged.is_empty() {
    return;
  }
  // Each half that is not staged, with the staged halves it is written with.
  let mut lacks: std::collections::BTreeMap<String, std::collections::BTreeSet<String>> =
    std::collections::BTreeMap::new();
  for (one, other) in written_pairs(project, canon, report) {
    for (held, lacked) in [(&one, &other), (&other, &one)] {
      if staged.contains(held) && !staged.contains(lacked) {
        lacks
          .entry(lacked.clone())
          .or_default()
          .insert(held.clone());
      }
    }
  }
  if lacks.is_empty() {
    return;
  }
  let asked: Vec<String> = lacks.keys().cloned().collect();
  let Some(changed) = sync::uncommitted(project.root(), &asked) else {
    report.findings.push(Finding::new(
      project.relative(project.root()),
      FindingClass::Advisory,
      "git did not say which files are changed and not staged, so a commit that holds half of a pair is not refused here",
    ));
    return;
  };
  for lacked in changed {
    let Some(held) = lacks.get(&lacked.path) else {
      continue;
    };
    let verb = if held.len() == 1 { "is" } else { "are" };
    let held = held
      .iter()
      .map(|h| format!("`{h}`"))
      .collect::<Vec<_>>()
      .join(" and ");
    report.findings.push(
      Finding::new(
        &lacked.path,
        FindingClass::HalfStaged,
        format!(
          "{held} {verb} staged, and this file, which the same verb writes, is {}: the commit holds one half of the pair",
          lacked.state.describe()
        ),
      )
      .with_remedy(format!(
        "stage `{}` too, so the commit holds the pair whole, or unstage {held}",
        lacked.path
      )),
    );
  }
}

/// **WHAT THE COMMIT CARRIES OF AN ATTACHMENT, AGAINST ITS RECORD** (issue
/// I841398a, hv decision 124): the bytes the index holds, hashed by the one
/// hasher, so a file staged and then edited again is judged as it is staged.
/// True when it made a finding, so the working copy's advisory does not say
/// the same thing a second time.
fn staged_drift(
  project: &Project,
  thread: &Thread,
  att: &crate::model::Attachment,
  rel: &str,
  report: &mut Report,
) -> bool {
  let held = match crate::gitstate::blob(project.root(), "", rel) {
    Ok(Some(bytes)) => crate::model::sha256_hex(&bytes),
    // The commit removes the file, and absence is not drift.
    Ok(None) => return false,
    Err(e) => {
      report.findings.push(Finding::new(
        rel,
        FindingClass::Advisory,
        format!(
          "the bytes the commit stages were not read ({e}), so whether it carries a file its record does not hold is not checked"
        ),
      ));
      return false;
    }
  };
  if held == att.sha256 {
    return false;
  }
  let record = ThreadFiles::of(project, thread).attachment(&att.path);
  report.findings.push(
    Finding::new(
      rel,
      FindingClass::StagedDrift,
      format!(
        "the commit stages bytes that hash to {held}, and the file's record `{record}` holds {}",
        att.sha256
      ),
    )
    .with_remedy(format!(
      "run `intent sync --to-store {}` to carry the file into its record, then stage `{rel}` and `{record}` together; or unstage `{rel}`, if the record holds the bytes you meant",
      thread.id.stored()
    )),
  );
  true
}

/// **An attachment whose working copy no longer matches the bytes canon
/// records for it, reported BY PATH** (ST0057 AC-03.4).
///
/// # By comparison, which is the criterion's own word
///
/// The hash on disk against the hash in canon. Nothing here consults mtime,
/// size, or whether anything was recently written -- every one of those infers
/// change from a proxy, and a proxy that says "unchanged" is exactly the answer
/// that lets a divergence through. `sync::scan` has already hashed every file
/// in the corpus, so this costs no read: the SOLE identity test its own
/// docstring names is the one being compared.
///
/// **One hasher, and it is not this function.** `organize::observe` builds its
/// `sha256` map from the same `scan`, so doctor and organize cannot come to
/// different views of whether a file has moved. A second hash computed here
/// would be a second opinion about identity, which is how one surface reports
/// drift and the other silently plans a removal over it.
///
/// # An ABSENT attachment is not drift, and getting that wrong would be worse
/// than missing the drift
///
/// Under `.intentfiles` a dehydrated thread's attachments are legitimately gone
/// from disk -- that is the feature, not a fault. Reporting absence as
/// divergence would make `doctor` unhealthy for every dehydrated thread in the
/// estate, which is a check that flags a population behaving correctly, and the
/// shape that gets a check deleted rather than fixed.
///
/// **So absence is silence here, and that silence is bounded rather than
/// blanket**: `Report::unattached` and the ship gate speak to files that ought
/// to be present, and AC-03.1 refuses a canon whose opaque bytes cannot be
/// obtained. This function answers one question -- of the attachments that ARE
/// realised, do they still say what canon says they say.
fn attachment_drift(
  project: &Project,
  canon: &Canon,
  entries: &[crate::sync::FileEntry],
  fold: Option<bool>,
  staged: &std::collections::BTreeSet<String>,
  report: &mut Report,
) {
  let on_disk: std::collections::BTreeMap<&str, &crate::sync::FileEntry> =
    entries.iter().map(|e| (e.path.as_str(), e)).collect();
  // **A ROW'S FILE MAY BE SPELLED IN ANOTHER CASE** (issue 0722): on a disk
  // that folds it is the row's working copy, and on one that does not, or
  // where the fold is unread, a pair that is named and never compared.
  let keyed =
    crate::project::DiskKeys::new(entries.iter().map(|e| &e.path), std::path::Path::new(""));
  for thread in &canon.threads {
    // **A PAIR ALREADY IN CANON IS DOCTOR'S FINDING** (issue 0722, cc's meaning):
    // the store keeps no key column, so this is where one is seen, whatever
    // this disk does, since the next clone may be made on a Mac.
    if let Some((held, path)) =
      crate::project::key_pair(thread.attachments.iter().map(|a| a.path.as_str()))
    {
      // The record of the second of the pair, as the other attachment
      // findings name theirs (close sweep A 1.2): in the release's format an
      // attachment is a record of its own, not a line of the thread's file.
      report.findings.push(Finding::new(
        ThreadFiles::of(project, thread).attachment(path),
        FindingClass::CasePair,
        format!(
          "canon holds `{held}` and `{path}` for {}, which differ only in case, so a case-insensitive disk (macOS's default) would realise them as one file",
          thread.id.shown()
        ),
      ));
    }
    let rows: std::collections::BTreeSet<String> = thread
      .attachments
      .iter()
      .map(|a| project.relative(&project.thread_dir(&thread.id).join(&a.path)))
      .collect();
    for att in &thread.attachments {
      let rel = project.relative(&project.thread_dir(&thread.id).join(&att.path));
      // A twin that is itself a row is that row's own file, and the pair is
      // canon's, named once above.
      let twins: Vec<&String> = keyed
        .twins(std::path::Path::new(&rel))
        .filter(|twin| !rows.contains(twin.as_str()))
        .collect();
      for twin in &twins {
        report.findings.extend(crate::project::case_pair_finding(
          fold,
          twin.as_str(),
          twin,
          &rel,
        ));
      }
      // **A STAGED FILE IS JUDGED AS THE COMMIT HOLDS IT, AND REFUSES** (issue
      // I841398a, hv decision 124). The working copy's drift below stays
      // advisory, for a file the commit does not carry.
      if staged.contains(&rel) && staged_drift(project, thread, att, &rel, report) {
        continue;
      }
      // The row's own spelling first; on a disk that folds, a twin IS the
      // row's working copy and is compared as it (no rename is inferred).
      // Dehydrated, or outside the corpus: neither is this check's business.
      let working_copy = match fold {
        Some(true) => twins.first().and_then(|twin| on_disk.get(twin.as_str())),
        _ => None,
      };
      let Some(entry) = on_disk.get(rel.as_str()).or(working_copy) else {
        continue;
      };
      if entry.sha256 == att.sha256 {
        continue;
      }
      report.findings.push(Finding::new(
        &entry.path,
        FindingClass::AttachmentDrift,
        format!(
          "the working copy hashes to {} and canon records {} for it. An attachment is authored, \
           so nothing can re-derive either side: one of them is an edit somebody made and the \
           other is what the store will write over it",
          entry.sha256, att.sha256
        ),
      ));
    }
  }
}

/// What doctor says of a hashed id that does not answer to its origin (ST0095
/// WP-09, AC-09.2), or nothing: `id::verify` is the one check, and an ordinal
/// has no origin to answer to.
fn unverified<I: crate::id::Mintable>(kind: &str, id: &I, origin: Option<&str>) -> Option<String> {
  match (id.hashed() && !crate::id::verify(id, origin), origin) {
    (false, _) => None,
    (true, Some(origin)) => Some(format!(
      "{kind} {} is not the hash of its origin `{origin}`",
      id.whole()
    )),
    (true, None) => Some(format!(
      "{kind} {} is hashed and names no origin to answer to",
      id.whole()
    )),
  }
}

/// Every short form two or more hashed records of one kind share (ST0095 WP-09,
/// AC-09.3), as one line each naming the whole ids. Ordinals are never
/// shortened, so they never share one.
fn shared_short_forms<'a, I: crate::id::Mintable + 'a>(
  kind: &str,
  ids: impl Iterator<Item = &'a I>,
) -> Vec<(String, Vec<String>)> {
  let mut by_short: std::collections::BTreeMap<String, Vec<String>> =
    std::collections::BTreeMap::new();
  for id in ids.filter(|id| id.hashed()) {
    by_short.entry(id.short()).or_default().push(id.whole());
  }
  by_short
    .into_iter()
    .filter(|(_, whole)| whole.len() > 1)
    .map(|(short, whole)| {
      let detail = format!(
        "{} {kind} share the short form {short}: {}",
        whole.len(),
        whole.join(", ")
      );
      (detail, whole)
    })
    .collect()
}

/// The id checks that span records (ST0095 WP-09): each issue's id against its
/// origin, and the short forms threads share and issues share. A thread's own
/// id and its packages are `model_checks`', under the run's scope.
fn id_family_findings(canon: &Canon, project: &Project, report: &mut Report) {
  for issue in &canon.issues {
    if let Some(detail) = unverified(
      crate::id::IdKind::Issue.as_str(),
      &issue.number,
      issue.origin.as_deref(),
    ) {
      report.findings.push(Finding::new(
        project.relative(&project.issue_json(issue.number)),
        FindingClass::IdNotFromOrigin,
        detail,
      ));
    }
  }
  // **A THREAD PAIR IS ADMITTED BY THE RUN'S SCOPE, AS EVERY THREAD CHECK IS**:
  // named when any member is in scope, since a door's resolver meets a closed
  // thread too, and counted out of scope when none is.
  for (detail, whole) in shared_short_forms(
    crate::id::IdKind::Thread.plural(),
    canon.threads.iter().map(|t| &t.id),
  ) {
    let members: Vec<&Thread> = canon
      .threads
      .iter()
      .filter(|t| whole.contains(&t.id.stored()))
      .collect();
    let Some(admitting) = members
      .iter()
      .find(|t| report.scope.admits(t.status))
      .or(members.first())
    else {
      continue;
    };
    let finding = Finding::new(
      project.relative(&project.st_dir()),
      FindingClass::ShortFormShared,
      detail,
    );
    report.admit(admitting, vec![finding]);
  }
  for (detail, _) in shared_short_forms(
    crate::id::IdKind::Issue.plural(),
    canon.issues.iter().map(|i| &i.number),
  ) {
    report.findings.push(Finding::new(
      project.relative(&project.issues_view_dir()),
      FindingClass::ShortFormShared,
      detail,
    ));
  }
}

/// **Backup health, as the two-sided test.**
///
/// The question is not "did a backup fail" -- a schedule that never fires
/// produces no failure to report, so waiting for an error cannot distinguish a
/// working backup from one that has silently never started. It is "how does
/// the newest good snapshot compare to the schedule", which is two recorded
/// values compared to each other and needs nothing to have gone wrong.
///
/// Nothing here learns the time. `hours_since_last_good_snapshot` returns an
/// interval computed inside SQLite, and an interval cannot be written into a
/// record or mistaken for a moment.
/// Ops the LOG holds that this binary does not DECLARE (vc's F1, the live half).
///
/// **THIS CONVERTS AN OPEN DESIGN QUESTION FROM A FORECAST INTO A NUMBER.**
/// Whether the op vocabulary should become a type is hv's to rule on, and the
/// argument for it turns on whether a parse would ever meet a string it does
/// not know. Nobody could answer that from the source, because the answer lives
/// in the logs of real estates -- so it kept being re-derived by hand. This
/// answers it on every `doctor` run, on whatever estate is in front of you.
///
/// # Why it is an advisory and not a fault
///
/// An op this binary does not declare is not a broken estate. History is
/// append-only and correct: the row records what really happened, under a name
/// some earlier build used. Nothing is blocked, nothing needs repairing, and
/// there is no remedy to offer -- so counting it would make `doctor` exit 1 on
/// an estate with nothing wrong with it, which is the failure mode hv already
/// ruled on for the 66 advisory notes on Baize.
///
/// # Why it can never be a commit gate, stated so nobody moves it
///
/// It reads `intent/.cache/`, which is gitignored and per-machine. No clone
/// inherits a single one of these rows and a fresh machine has none, so a gate
/// keyed on this would pass or fail according to whose laptop ran it. `doctor`
/// is the home for a per-machine truth check; CI is not.
///
/// # What a clean result does and does not mean
///
/// It means every op in THIS store is one Intent has written, this build's or a
/// retired one ([`crate::event::is_known_op`], issue I998bb84). It does NOT
/// mean the roster is complete -- see [`crate::event::KNOWN_OPS`] for the gap
/// it cannot see and for the two source-side tests that cover the directions
/// this cannot.
fn undeclared_op_findings(project: &Project, store: &crate::store::Store) -> Vec<Finding> {
  // **A STORE THAT WILL NOT ANSWER IS SILENT, NOT A FINDING.** Every other
  // stage of `diagnose` degrades rather than refuses, and an unreadable event
  // table is a normal state on a store mid-migration. Reporting "0 undeclared"
  // would be worse than saying nothing: it is a clean bill of health from a
  // query that never ran.
  let Ok(census) = store.op_census() else {
    return Vec::new();
  };
  census
    .into_iter()
    .filter(|(op, _)| !crate::event::is_known_op(op))
    .map(|(op, count)| {
      Finding::new(
        project.relative(&project.db_path()),
        FindingClass::Advisory,
        format!(
          "the event log holds {count} row(s) under the op `{op}`, which this build does not declare. \
           Two things produce that and they are told apart by looking, not by this line: an op that was \
           RENAMED OR RETIRED and left history behind it, which belongs in `event::RETIRED_OPS`, or one \
           this build writes and has not been added to `event::KNOWN_OPS`. Nothing is broken either way -- the log is append-only and the row is a \
           true record of what happened. It is reported because the first case is the one open question \
           about the op vocabulary that could not be answered from source."
        ),
      )
    })
    .collect()
}

/// What the gate's state is, decided from TEXT alone.
///
/// **SEPARATED FROM THE IO SO THE VERDICT CAN BE DRIVEN TO EVERY ARM** -- the
/// estate's thin-coordinator rule (`IN-AG-THIN-COORD-001`) applied where it
/// pays rather than where it is tidy. Two arms are otherwise unreachable from a
/// test: one needs a machine with no resolvable install, and one needs a
/// carrier byte-identical to whatever template that machine happens to hold. **A
/// check about estates being silently unprotected must not itself have arms
/// verified only by inspection.**
#[derive(Debug, PartialEq, Eq)]
pub enum GateState {
  /// No carrier and nothing referencing one: no Intent gate here, which is a
  /// choice rather than a fault.
  NotInstalled,
  /// The chain calls a carrier that does not exist.
  ChainCallsAMissingCarrier,
  /// A carrier that names no guard runner. The Baize state.
  CarrierRunsNoGuards,
  /// Guards are read live from an install this machine cannot resolve.
  NoResolvableInstall,
  /// Installed, running, and older than the template it was copied from.
  BehindTheTemplate { carrier: usize, template: usize },
  /// Installed and current.
  Current,
}

/// Which of the two carrier shapes a carrier is.
///
/// **THE ARCHITECTURE GREW A SECOND CARRIER AND THE CHECKS DID NOT** (issue
/// 0105). `canon::install_carrier` writes `hooks/pre-commit-shim.sh`; the older
/// monolithic carrier is a copy of `hooks/pre-commit.sh`. They differ in kind,
/// not in generation: **a shim is a LOCATOR** -- it resolves `~/.local/share/intent/home`
/// and execs the gate, and the gate is what reaches the guard runner.
///
/// **THE DISCRIMINATOR IS MEASURED AND TWO-SIDED**, on the shipped templates
/// 2026-08-28: `--where` is 2 in the shim and 0 in the gate body;
/// `pre-commit-guards.sh` is 0 in the shim and 6 in the gate body. Disjoint in
/// both directions, which is what makes this a discriminator rather than a
/// heuristic that happens to fire.
///
/// **MATCHED, NOT RE-AUTHORED**: `carrier_is_shim` in `bin/.devbin/cmd/hooks`
/// asks the same question the same way and is the authority for it. The two
/// cannot share a body across languages, so they share a spelling and say so --
/// the convention this codebase already uses for the gate remedy wording.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum CarrierShape {
  /// Carries the guards itself; must name the runner to run anything.
  Monolithic,
  /// Locates the gate and execs it; names no guard content BY DESIGN.
  Shim,
}

pub fn carrier_shape(carrier: &str) -> CarrierShape {
  if carrier.contains("--where") {
    CarrierShape::Shim
  } else {
    CarrierShape::Monolithic
  }
}

/// The two templates a carrier can be a copy of.
///
/// **A STRUCT RATHER THAN TWO MORE `Option<&str>` ARGUMENTS.** Adjacent
/// same-typed parameters transpose silently, and the failure they would produce
/// here -- every shim estate compared against the gate body -- is exactly the
/// bug this change exists to remove.
#[derive(Debug, Default, Clone, Copy)]
pub struct GateTemplates<'a> {
  /// `lib/templates/hooks/pre-commit.sh` in the resolved install.
  pub gate: Option<&'a str>,
  /// `lib/templates/hooks/pre-commit-shim.sh` in the resolved install.
  pub shim: Option<&'a str>,
}

pub fn gate_state(
  carrier: Option<&str>,
  chain: Option<&str>,
  templates: GateTemplates<'_>,
) -> GateState {
  let Some(carrier) = carrier else {
    // **THE DISCRIMINATOR IS WHETHER ANYTHING REFERENCES THE CARRIER**, not
    // whether it exists. Two absent files are an estate that opted out; a chain
    // calling a file that is not there is an estate that believes it is
    // protected and is not.
    return if chain.is_some_and(|t| t.contains("pre-commit.intent")) {
      GateState::ChainCallsAMissingCarrier
    } else {
      GateState::NotInstalled
    };
  };
  // **THE QUESTION IS ASKED OF THE RIGHT SHAPE, AND WHICH TEMPLATE IT IS A COPY
  // OF FOLLOWS FROM THE SAME ANSWER.** Both halves were wrong for a shim (0105)
  // and fixing either alone leaves the estate red anyway: the runner test failed
  // it as the Baize state, and the comparison then failed it against a template
  // it is not a copy of.
  let template = match carrier_shape(carrier) {
    // **THE MARKER IS THE GUARD RUNNER THE CARRIER MUST REACH**, not a version
    // string and not a banner. A monolithic carrier can carry every comment the
    // template has and still run nothing; what makes guards execute is this path.
    CarrierShape::Monolithic => {
      if !carrier.contains("pre-commit-guards.sh") {
        return GateState::CarrierRunsNoGuards;
      }
      templates.gate
    }
    // A shim names no runner BY CONSTRUCTION, so the runner test cannot be
    // applied to it -- it would fail every correctly-installed v3 estate, which
    // is what it did. **WHAT A SHIM CAN BE BROKEN IN IS ITS POINTER**, and that
    // is not decidable from text: it needs the filesystem, so it is not this
    // function's to answer and is deliberately not guessed at here. `int hooks`
    // asks it by running the carrier with `--where`.
    CarrierShape::Shim => templates.shim,
  };
  let Some(template) = template else {
    return GateState::NoResolvableInstall;
  };
  // **BYTES, NOT A VERSION.** The carrier is an untracked per-machine copy,
  // taken again by each `claude upgrade --apply`, so the only thing that says whether it is the
  // current one is whether it IS the current one.
  if template != carrier {
    return GateState::BehindTheTemplate {
      carrier: carrier.len(),
      template: template.len(),
    };
  }
  GateState::Current
}

/// What [`gate_not_running_detail`] reads beside the state, as one struct for
/// the reason [`GateTemplates`] is one: the shown path and three facts about
/// the machine are easy to transpose as bare arguments.
#[derive(Debug, Clone, Copy)]
pub struct GateAt<'a> {
  /// The carrier's path as the finding shows it.
  pub carrier: &'a str,
  /// The carrier's shape, when there is a carrier.
  pub shape: Option<CarrierShape>,
  /// What the install pointer the shim reads answers.
  pub pointer: &'a crate::install::PointerState,
  /// The root the pointer names carries `lib/templates/hooks/pre-commit.sh`,
  /// the gate body the shim execs.
  pub gate_body: bool,
  /// When this binary belongs to no install: that error with its remedy.
  pub own_install: Option<&'a str>,
}

/// What a gate-not-running finding says, per state (issue 0570): what happens
/// to a commit -- REFUSED, or through with no guard run -- and the verb that
/// repairs it. `None` for a state that is not a gate-not-running.
///
/// **THE CONSEQUENCE IS THE HALF THAT WAS WRONG MOST OFTEN.** A missing carrier
/// and every pointer fault REFUSE the commit, because the chain block and the
/// shim both refuse rather than skip; only a carrier that runs no guards, and a
/// monolithic carrier whose install cannot be found, let a commit through.
pub fn gate_not_running_detail(state: &GateState, at: GateAt<'_>) -> Option<String> {
  use crate::install::PointerState;
  const UPGRADE: &str = "`intent claude upgrade --apply`";
  let pointer_fault = match at.pointer {
    PointerState::Resolves { .. } => None,
    PointerState::Absent => Some("this machine has no install pointer recorded".to_string()),
    PointerState::Unusable { root } => Some(format!(
      "the install pointer names `{root}`, which is not an Intent install"
    )),
  };
  Some(match state {
    GateState::ChainCallsAMissingCarrier => format!(
      "the pre-commit chain calls `{}` and no such file exists, so every commit is REFUSED (\"GATE ABSENT\") until it does -- {UPGRADE} writes it",
      at.carrier
    ),
    GateState::CarrierRunsNoGuards => {
      let then = pointer_fault.map_or_else(String::new, |fault| {
        format!(
          ", and because {fault}, the shim it installs refuses every commit until `intent bootstrap` records one"
        )
      });
      format!(
        "the hook carrier is present and names no guard runner at all, so every commit goes through with no guard run -- this is the Baize state, in which every surface reports health while nothing is enforced. {UPGRADE} replaces it with the shim{then}"
      )
    }
    GateState::NoResolvableInstall => match (at.shape, at.pointer, pointer_fault) {
      (Some(CarrierShape::Monolithic), _, _) => {
        let why = at.own_install.map_or_else(
          || "the install this binary belongs to has no `lib/templates/hooks/pre-commit.sh` -- reinstall Intent".to_string(),
          |e| format!("this binary resolves no install: {e}"),
        );
        format!(
          "the hook carrier reads its guard roster live out of the install `intent info` names, and finds none, so every commit goes through with no guard run; {why}, then {UPGRADE} replaces this carrier with the shim"
        )
      }
      (_, _, Some(fault)) => {
        let this = at.own_install.map_or_else(String::new, |e| {
          format!("; this binary cannot be the one: {e}")
        });
        format!(
          "the hook carrier is the shim, which runs the gate of the install its pointer names, and {fault}, so every commit is REFUSED until `intent bootstrap` is run from a complete Intent install{this}"
        )
      }
      (_, PointerState::Resolves { root }, None) if !at.gate_body => format!(
        "the install pointer names `{}`, which has no `lib/templates/hooks/pre-commit.sh`, so every commit is REFUSED by the shim -- reinstall Intent there, or run `intent bootstrap` from a complete install",
        root.display()
      ),
      (_, PointerState::Resolves { root }, None) => format!(
        "the install pointer names `{}`, whose gate runs, and which has no `lib/templates/hooks/pre-commit-shim.sh` to say whether this carrier is current -- reinstall Intent there",
        root.display()
      ),
      (_, PointerState::Absent | PointerState::Unusable { .. }, None) => return None,
    },
    GateState::NotInstalled | GateState::BehindTheTemplate { .. } | GateState::Current => {
      return None;
    }
  })
}

/// The root files canon writes, compared with what the running Intent's
/// templates would write (issue `0496`).
///
/// **ONE RENDERER, NOT TWO.** It asks [`crate::canon::apply`] in report mode --
/// the path `intent claude upgrade` without `--apply` already takes -- so the
/// comparison and the write cannot disagree about what is behind. It adds no
/// view: `the_generator_is_not_a_view_and_must_not_become_one` keeps these
/// files out of `render_all`, and this arm reads them beside it.
///
/// **ONLY A FILE THAT IS THERE.** Report mode also lists every seed and hook
/// that was never installed, which on a fresh `intent init` is ten paths of
/// twelve; reporting those would put a permanent advisory on every project
/// that never ran `claude upgrade`. A held or preserved file is the project's
/// and is never listed as written, so it is never reported.
///
/// **THE PRE-COMMIT CARRIER IS LEFT TO [`hook_findings`]**, which already
/// reports it behind its template and knows which template it is compared
/// with. Reporting it here too would be one fact under two classes.
///
/// **`.mcp.json` IS LEFT TO [`mcp_server_finding`]** (ST4ef9a52), for the same
/// reason. Report mode lists it as written when canon would add the `intent`
/// server to it, and that is the other check's fact. This comparison does not
/// read `.claude/settings.json`, so it would also report a project that
/// declined the server with `--skip-settings` (AC-c8587bcd.2).
fn root_file_findings(project: &Project, ctx: &RenderContext<'_>) -> Vec<Finding> {
  let root = project.root();
  let unchecked = |cause: String| {
    vec![Finding::new(
      ".",
      FindingClass::Advisory,
      format!("the root files were not compared with their templates: {cause}"),
    )]
  };
  // The binary is named beside its templates (3.5.5 item 4, attendee finding
  // 2): `install::home` resolves from the running binary, so two `intent`s
  // on one machine compare against two template sets, and a file one leaves
  // current the other reads behind.
  let exe = match std::env::current_exe() {
    Ok(exe) => exe,
    Err(e) => return unchecked(crate::install::InstallError::Exe(e).to_string()),
  };
  let home = match crate::install::resolve(&exe) {
    Ok(home) => home,
    Err(e) => return unchecked(e.to_string()),
  };
  let binary = format!("{} (Intent {})", exe.display(), crate::VERSION);
  let hooks = crate::canon::hooks_dir(root);
  let render = RenderContext {
    version: ctx.version,
    todo_watermark: None,
    devbin: crate::rootfiles::has_devbin(root),
    canon_format: crate::intentfiles::reported_format(project),
  };
  let opts = crate::canon::Options {
    report: true,
    ..crate::canon::Options::default()
  };
  let applied = match crate::canon::apply(
    root,
    &home,
    project.config(),
    &render,
    hooks.as_deref(),
    opts,
    None,
  ) {
    Ok(applied) => applied,
    Err(e) => return unchecked(e.to_string()),
  };
  let carrier = hooks.map(|h| h.join("pre-commit.intent"));
  let mcp = root.join(".mcp.json");
  // Each written file with what its write keeps, which the write itself
  // recorded (issue 0706): the line says whether the remedy costs an edit.
  applied
    .written
    .iter()
    .filter(|w| {
      w.path.exists() && Some(w.path.as_path()) != carrier.as_deref() && w.path != mcp
    })
    .map(|w| {
      Finding::new(
        project.relative(&w.path),
        FindingClass::RootFileBehind,
        format!(
          "differs from what the templates in {} would write, as read by {binary} -- {} {}",
          home.display(),
          upgrade_door(root, &w.path),
          w.keeps.clause()
        ),
      )
      .with_remedy(format!(
        "{}. Run it with {binary}, the binary that made this comparison: another `intent` reads the templates of its own install",
        FindingClass::RootFileBehind.remedy()
      ))
    })
    .collect()
}

/// A project that wires Claude Code and declares no `intent` MCP server for it
/// (ST4ef9a52 WP c8587bcd): one [`FindingClass::McpServerUndeclared`] finding
/// on `.mcp.json`, which a default run shows and does not count
/// (AC-c8587bcd.1).
///
/// **ONLY WHERE `.claude/settings.json` CARRIES INTENT'S HOOK DOOR**, the mark
/// that `claude upgrade --apply` leaves on a project it wired. A project that
/// declined with `--skip-settings` carries no door, so it gets no finding
/// (AC-c8587bcd.2).
///
/// **ONE READER OF THE FILE.** [`crate::canon::mcp_declaration`] is also the
/// reader of canon's upgrade step, so this check and the step that clears it
/// agree about every file. A file whose bytes cannot be read is said as an
/// advisory, and never read as one that declares the server.
fn mcp_server_finding(project: &Project) -> Option<Finding> {
  use crate::canon::McpDeclaration;
  let root = project.root();
  let wired = std::fs::read_to_string(root.join(".claude/settings.json"))
    .is_ok_and(|text| crate::canon::carries_hook_door(&text));
  if !wired {
    return None;
  }
  let rel = ".mcp.json";
  let (detail, remedy) = match std::fs::read(root.join(rel)) {
    Err(e) if e.kind() == std::io::ErrorKind::NotFound => (
      "is absent, so the project declares no `intent` server for Claude Code".to_string(),
      None,
    ),
    Err(e) => {
      return Some(Finding::new(
        rel,
        FindingClass::Advisory,
        format!("its servers were not read: {e}"),
      ));
    }
    Ok(bytes) => match crate::canon::mcp_declaration(&bytes) {
      McpDeclaration::NamesIntent => return None,
      McpDeclaration::LacksIntent { .. } => (
        "names no `intent` server, so the project declares none for Claude Code".to_string(),
        None,
      ),
      McpDeclaration::Unreadable(fault) => (
        format!("{fault}, so Claude Code reads no `intent` server from it"),
        Some(crate::canon::MCP_FAULT_REMEDY),
      ),
    },
  };
  let finding = Finding::new(rel, FindingClass::McpServerUndeclared, detail);
  Some(match remedy {
    Some(remedy) => finding.with_remedy(remedy),
    None => finding,
  })
}

/// The prompt gate wired with nothing on this machine to release it (issue
/// `0601`).
///
/// **AN ADVISORY, NOT A FAULT, AND UNCOUNTED.** It is a fact about the
/// MACHINE, not the project: the same committed settings file is right on a
/// machine with `in-session` installed and passes every prompt on one without
/// it, where the gate fails open. Counting it would refuse a commit for the
/// state of someone's `~/.claude`. It names the verb that installs the skill,
/// and reads the releaser at the one path [`crate::canon::GATE_RELEASER`]
/// names, which is the path the gate itself checks.
fn gate_release_findings(project: &Project) -> Vec<Finding> {
  let settings = project.root().join(".claude/settings.json");
  let wires_gate = std::fs::read_to_string(&settings)
    .map(|text| text.contains(crate::canon::GATE_HOOK))
    .unwrap_or(false);
  if !wires_gate {
    return Vec::new();
  }
  let skills = match crate::userstate::payload_target(crate::payload::Kind::Skills) {
    Ok(dir) => dir,
    Err(e) => {
      return vec![Finding::new(
        project.relative(&settings),
        FindingClass::Advisory,
        format!(
          "this file wires the prompt gate, and whether this machine can release it was not checked: {e}"
        ),
      )];
    }
  };
  let releaser = crate::canon::releaser_under(&skills);
  if releaser.is_file() {
    return Vec::new();
  }
  vec![Finding::new(
    project.relative(&settings),
    FindingClass::Advisory,
    format!(
      "this file wires the prompt gate, and this machine has no {} to release it, so the gate passes every prompt here -- `intent claude skills install {}` installs it",
      releaser.display(),
      crate::canon::GATE_SKILL
    ),
  )]
}

/// The `claude upgrade` spelling that rewrites `path`: `--skip-settings` leaves
/// the two harness-wiring files alone, so naming it for them would be a remedy
/// that runs clean and changes nothing.
fn upgrade_door(root: &std::path::Path, path: &std::path::Path) -> &'static str {
  if path == root.join(".claude/settings.json") || path == root.join(".mcp.json") {
    "`intent claude upgrade --apply`"
  } else {
    "`intent claude upgrade --apply --skip-settings`"
  }
}

/// **AN ESTATE HAS NO WAY TO LEARN THAT ITS COMMIT GATE IS NOT RUNNING** (vc,
/// 2026-08-27), and until this landed `doctor` was one of the surfaces telling
/// it everything was fine.
///
/// Found on Baize: config `3.0.0`, canon present, fully ported, four whiteboard
/// nodes, and a `pre-commit.intent` carrying no guard block whatsoever. `doctor
/// --verbose` there printed 139 lines with ZERO mentions of `hook`, `gate`,
/// `guard`, `INTENT_HOME` or `pre-commit`. Nobody noticed, because an unwired
/// guard does not fail -- it reports NOTHING, which is indistinguishable from
/// having nothing to report.
///
/// # The severity is split by PROPERTY, and that split is the whole design
///
/// The four properties do not share one severity, and giving them one is what
/// would have made this check useless:
///
/// - **installed and cannot execute -> [`FindingClass::GateNotRunning`], which
///   is ACTIONABLE.** Reds 2 of 17 across the fleet. Something is broken and
///   the operator is committing ungated.
/// - **behind the template -> [`FindingClass::Advisory`], printed and not
///   counted.** Reds **17 of 17** today: dc proved by `cmp` that the current
///   template is installed in ZERO estates, Intent's own carrier included. **A
///   check that reds every estate in the fleet permanently is one operators
///   learn to skip**, and a skipped check is not there for the two estates that
///   are actually broken either.
///
/// # An ABSENT carrier is deliberately not a finding at all
///
/// Nothing here demands that a project HAVE a gate. A project that never
/// installed one is not broken, and reporting it would fault every
/// non-adopting estate for a choice it made. **The discriminator is whether
/// something REFERENCES the carrier**: a chain that calls `pre-commit.intent`
/// while no such file exists is broken; two absent files are a project that
/// opted out.
///
/// # Each state names what happens to a commit and the verb that repairs it
///
/// **THIS SECTION SAID "NO VERB REPAIRS ANY OF IT" UNTIL ISSUE 0570, AND BOTH
/// HALVES OF THE FINDING IT PRODUCED HAD STOPPED BEING TRUE.** `canon::install_carrier`
/// now writes the carrier, so `intent claude upgrade --apply` repairs a missing
/// one and replaces one that runs no guards; and the chain block refuses a
/// commit whose carrier is missing, so "commits are going through ungated" was
/// true of one state in three. Driven on the pair at `4c687eaad`: the missing
/// carrier refused the commit and the verb wrote it back. So the detail is per
/// state, from [`gate_not_running_detail`], and the one thing it still must
/// not do is offer a command that does not work -- running a remedy that
/// changes nothing reads as repair.
///
/// **THE SHIM'S TEMPLATE IS READ FROM THE ROOT THE SHIM EXECS**, which is the
/// root the install pointer names ([`crate::install::gate_resolution`]), not
/// the root this binary belongs to. They differ whenever doctor runs from a
/// binary other than the one the pointer names, and reading the binary's own
/// root reported a gate that runs every guard as one that cannot run (0570's
/// drive, a copy of the pair outside any install). A MONOLITHIC carrier reads
/// its roster through `intent info`'s `INTENT_HOME`, which is this binary's
/// root, so its template still comes from there.
fn hook_findings(project: &Project) -> Vec<Finding> {
  let root = project.root();
  // `--git-path hooks` rather than `config core.hooksPath` or a literal
  // `.git/hooks`: it honours the redirect AND a linked worktree in one call,
  // and it is the same resolution the shipped chain itself uses. A hand-rolled
  // version would agree with git on the common case and disagree in exactly the
  // layouts that produce an unwired guard.
  let Ok(out) = std::process::Command::new("git")
    .args([
      "-C",
      &root.display().to_string(),
      "rev-parse",
      "--git-path",
      "hooks",
    ])
    .output()
  else {
    // **NOT A FINDING.** No git, or no repository: `doctor` runs on trees that
    // are neither, and a missing gate is not a defect of a directory that
    // cannot have hooks in the first place.
    return Vec::new();
  };
  if !out.status.success() {
    return Vec::new();
  }
  let hooks = root.join(String::from_utf8_lossy(&out.stdout).trim());
  let carrier_path = crate::canon::chain_carrier(root, &hooks, "pre-commit");
  let chain_path = hooks.join("pre-commit");
  let shown = |p: &std::path::Path| project.relative(p);

  let carrier = std::fs::read_to_string(&carrier_path).ok();
  let chain = std::fs::read_to_string(&chain_path).ok();
  // **BOTH TEMPLATES ARE READ, because which one is the comparand is a property
  // of the carrier and is decided inside `gate_state`.** Reading only the gate
  // body is the second half of 0105: `install_carrier` writes the SHIM to this
  // path, so `template != carrier` was permanently true for a shim estate and it
  // reported `BehindTheTemplate` forever.
  // **THE INSTALL ERROR IS CARRIED, NOT DROPPED**: a binary outside any install
  // is the reason a monolithic carrier's roster is empty, and its remedy is the
  // one the finding has to name.
  let home = crate::install::home();
  let own_install = home
    .as_ref()
    .err()
    .map(|e| format!("{e} -- {}", crate::remedy::Remedy::remedy(e)));
  let gate = crate::install::gate_resolution(home.as_deref().ok());
  let gate_root = match &gate.state {
    crate::install::PointerState::Resolves { root } => Some(root.as_path()),
    crate::install::PointerState::Absent | crate::install::PointerState::Unusable { .. } => None,
  };
  // A template that is absent is a state `gate_state` judges; one that is
  // present and unreadable is a fault, and it is said rather than read as
  // absent.
  let mut unreadable = Vec::new();
  let mut read_template = |root: Option<&std::path::Path>, name: &str| {
    let path = root?.join("lib/templates/hooks").join(name);
    match std::fs::read_to_string(&path) {
      Ok(text) => Some(text),
      Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
      Err(e) => {
        unreadable.push(format!("cannot read `{}`: {e}", path.display()));
        None
      }
    }
  };
  let gate_template = read_template(home.as_deref().ok(), "pre-commit.sh");
  let shim_template = read_template(gate_root, "pre-commit-shim.sh");
  let gate_body = gate.gate().is_some_and(|p| p.is_file());
  let templates = GateTemplates {
    gate: gate_template.as_deref(),
    shim: shim_template.as_deref(),
  };

  let carrier_shown = shown(&carrier_path);
  let state = gate_state(carrier.as_deref(), chain.as_deref(), templates);
  let at = GateAt {
    carrier: &carrier_shown,
    shape: carrier.as_deref().map(carrier_shape),
    pointer: &gate.state,
    gate_body,
    own_install: own_install.as_deref(),
  };
  let mut findings = match state {
    GateState::NotInstalled | GateState::Current => Vec::new(),
    GateState::ChainCallsAMissingCarrier
    | GateState::CarrierRunsNoGuards
    | GateState::NoResolvableInstall => {
      let file = if state == GateState::ChainCallsAMissingCarrier {
        shown(&chain_path)
      } else {
        carrier_shown.clone()
      };
      let mut detail = gate_not_running_detail(&state, at).unwrap_or_default();
      for fault in &unreadable {
        detail.push_str(&format!("; {fault}"));
      }
      vec![Finding::new(file, FindingClass::GateNotRunning, detail)]
    }
    GateState::BehindTheTemplate { carrier, template } => vec![Finding::new(
      shown(&carrier_path),
      FindingClass::Advisory,
      format!(
        "the hook carrier is {carrier} byte(s) and the template in the resolved install is {template} -- the carrier is a copy of that template, so the guards it runs are the generation it was last copied from, and `intent claude upgrade --apply --skip-settings` copies it again. Reported and NOT counted: an estate reads behind from the day its install moves until that run reaches it, which the fleet sweep does for every estate at once"
      ),
    )],
  };

  // **A PROJECT'S OWN WIRING, beside Intent's** (issue 0426). Both findings are
  // advisories: the commit still runs every guard this checkout wired, and what
  // they report is the set a fresh clone will not.
  let guards = &project.config().guards;
  if let Some(chain) = chain.as_deref() {
    let wiring = hook_wiring(chain, guards);
    let at = shown(&chain_path);
    if !wiring.doubled.is_empty() {
      findings.push(Finding::new(
        at.clone(),
        FindingClass::Advisory,
        format!(
          "the pre-commit chain runs {} by hand and each is also a declared guard, so it runs twice on every commit -- remove the hand-wired line; the declaration in `intent/.config/config.json` is the one a fresh clone receives",
          listing(&wiring.doubled)
        ),
      ));
    }
    if !wiring.undeclared.is_empty() && !is_tracked(root, &chain_path) {
      findings.push(Finding::new(
        at,
        FindingClass::Advisory,
        format!(
          "the pre-commit chain is untracked, so a fresh clone does not receive it, and it runs {} outside Intent's chain block that no guard declares -- a clone commits without them and nothing says so. Declare each in `intent/.config/config.json` as `\"guards\": [{{\"run\": [\"<tracked path>\", \"<arg>\"]}}]`, so Intent's hook runs it from a tracked declaration, then remove the hand-wired line",
          listing(&wiring.undeclared)
        ),
      ));
    }
  }
  if !git_succeeds(root, &["config", "--get", "core.hooksPath"]) {
    for dir in [".githooks", "bin/hooks"] {
      let rel = format!("{dir}/pre-commit");
      // A chain in `.git/hooks` that calls the tracked file already wires it.
      if chain.as_deref().is_some_and(|c| c.contains(&rel)) || !is_tracked(root, &root.join(&rel)) {
        continue;
      }
      findings.push(Finding::new(
        rel.clone(),
        FindingClass::Advisory,
        format!(
          "`{rel}` is tracked and `core.hooksPath` is unset, so git never runs it. `core.hooksPath` lives in `.git/config`, which no clone receives, so a tracked hooks directory is lost on a fresh clone exactly as `.git/hooks` is -- run `git config core.hooksPath {dir}` in this checkout, or declare its guards in `intent/.config/config.json` so Intent's hook runs them"
        ),
      ));
    }
  }
  findings
}

/// What a pre-commit chain runs OUTSIDE Intent's chain block, read against the
/// project's declared guards (issue 0426).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct HookWiring {
  /// Command lines that name no declared guard: line number and text.
  pub undeclared: Vec<(usize, String)>,
  /// Command lines that run a declared guard by hand, which the hook then runs
  /// a second time from the declaration.
  pub doubled: Vec<(usize, String)>,
}

/// Sort a chain's own command lines into undeclared and doubled.
///
/// **SHELL STRUCTURE IS NOT A GUARD.** The shebang, comments, blank lines, `set`
/// and `exit` discipline and the bare keywords that close an `if` or a loop run
/// nothing of their own, and listing them would bury the one line that does.
/// A line names a guard when it contains that guard's `run[0]`, the path the
/// hook itself would execute.
pub fn hook_wiring(chain: &str, guards: &[crate::project::GuardDecl]) -> HookWiring {
  const STRUCTURE: &[&str] = &["fi", "then", "else", "do", "done", "esac", "{", "}", ";;"];
  let mut wiring = HookWiring::default();
  for (n, line) in crate::canon::lines_outside_chain_block(chain) {
    let t = line.trim();
    if t.is_empty()
      || t.starts_with('#')
      || t.starts_with("set ")
      || t == "exit"
      || t.starts_with("exit ")
      || STRUCTURE.contains(&t)
    {
      continue;
    }
    let names_a_guard = guards
      .iter()
      .filter_map(|g| g.run.first())
      .any(|first| !first.is_empty() && t.contains(first.as_str()));
    let bucket = if names_a_guard {
      &mut wiring.doubled
    } else {
      &mut wiring.undeclared
    };
    bucket.push((n, t.to_string()));
  }
  wiring
}

/// `line 4 `x``, the first three, then how many more.
fn listing(lines: &[(usize, String)]) -> String {
  let shown: Vec<String> = lines
    .iter()
    .take(3)
    .map(|(n, t)| format!("line {n} `{t}`"))
    .collect();
  match lines.len().saturating_sub(3) {
    0 => shown.join(", "),
    more => format!("{} and {more} more", shown.join(", ")),
  }
}

/// A project whose committed canon is in 3.4.0's ordinal format (ST0095
/// WP-06): one finding on its `project.json`, present or not, read from the
/// files as a clone reads them. A project state that does not read is reported
/// as its own findings rather than taken for either format.
fn canon_format_behind(project: &Project) -> Vec<Finding> {
  // The files' format by the one rule that reads it; the state is read again
  // only to word the line, which names the schema the file carries.
  match crate::ingest::canon_format(project) {
    Err(findings) => return findings,
    Ok(crate::canon_format::CanonFormat::V4) => return Vec::new(),
    Ok(crate::canon_format::CanonFormat::V3) => {}
  }
  let state = match crate::ingest::read_project_state(project) {
    Ok(state) => state,
    Err(findings) => return findings,
  };
  let said = match state.as_ref().map(|state| state.schema.as_str()) {
    Some(schema) => format!("schema {schema} is the ordinal format"),
    None => "is absent, so the canon is in the ordinal format".to_string(),
  };
  vec![Finding::new(
    project.relative(&project.project_json()),
    FindingClass::CanonFormatBehind,
    format!(
      "{said}, so every mint refuses here: `st new`, `wp new`, `issues add` and the re-mints"
    ),
  )]
}

/// The store, when git tracks it (issue 0551): one finding naming the path, whose
/// class carries the command that takes it out of the index. A git that could
/// not be asked is said so, as the upgrade says it, never read as untracked.
///
/// **NOT [`is_tracked`] BELOW**, whose `false` covers a git it could not ask:
/// that suits its callers' hook paths, which may sit outside the work tree, and
/// would hide exactly the answer this finding exists to give.
fn store_tracked_finding(project: &Project) -> Option<Finding> {
  match crate::facade::store_tracking(project) {
    crate::facade::StoreTracking::Untracked => None,
    // **THE COMMAND IS IN THE DETAIL, NOT THE CLASS REMEDY**: every class
    // remedy is held off naming `rm` or the store file
    // (`no_remedy_proposes_an_operation_wider_than_the_fault`), and this one
    // takes the path out of the index only, which is exactly this fault's width.
    crate::facade::StoreTracking::Tracked(path) => Some(Finding::new(
      path.clone(),
      FindingClass::StoreTracked,
      format!(
        "git tracks the store, so every commit carries this machine's copy of it and a teammate's pull collides with it -- `.gitignore` keeps out a file git does not track yet, and does not untrack one it already does; `git rm --cached {path}` untracks it and leaves the file on disk"
      ),
    )),
    crate::facade::StoreTracking::Unasked(cause) => Some(git_unasked(
      project.relative(&project.db_path()),
      "the store",
      cause,
      &format!("git ls-files {}", project.relative(&project.cache_dir())),
    )),
  }
}

/// The advisory for a question doctor put to git and could not ask: what it
/// asked about, why, and the command that answers it by hand. One builder for
/// every such question, so they read alike and a reader learns one sentence.
fn git_unasked(file: String, about: &str, cause: impl std::fmt::Display, asks: &str) -> Finding {
  Finding::new(
    file,
    FindingClass::Advisory,
    format!("git was not asked whether it tracks {about}: {cause} -- `{asks}` answers it"),
  )
}

/// Every aggregate view git tracks (ST0096, AC-02.2): one finding each, whose
/// class names `intent upgrade`, which takes it out of the index and leaves it
/// on disk. A git that could not be asked is said so, as the store's is, never
/// read as untracked.
///
/// **SHOWN AND NOT COUNTED, FOR `StoreTracked`'s REASON**: a project made before
/// the release that untracks them carries them from its first commit rather
/// than from anything done since, and its next upgrade takes them out.
fn aggregate_view_tracked_findings(
  project: &Project,
  tracked: &Result<Option<Vec<String>>, crate::gitstate::GitStateError>,
) -> Vec<Finding> {
  match tracked {
    Ok(None) => Vec::new(),
    Ok(Some(tracked)) => tracked
      .iter()
      .map(|path| {
        Finding::new(
          path.clone(),
          FindingClass::AggregateViewTracked,
          "git tracks this view, which every clone renders from its own store: a change to one record rewrites it, so of two open merge requests that change different records only the first merges without a hand step",
        )
      })
      .collect(),
    Err(cause) => {
      let patterns = project.aggregate_view_patterns();
      let quoted: Vec<String> = patterns.iter().map(|p| format!("'{p}'")).collect();
      vec![git_unasked(
        patterns.join(", "),
        "the aggregate views",
        cause,
        &format!("git ls-files -- {}", quoted.join(" ")),
      )]
    }
  }
}

/// `intent/.cache` under a Dropbox folder without the attributes that tell the
/// client to ignore it (ST0083 WP-07): one finding whose detail carries the
/// command that marks it. A question that could not be answered is said as an
/// advisory, never read as "not under Dropbox".
///
/// **NOTHING TO SAY WITHOUT THE DIRECTORY OR WITHOUT `$HOME`**: no directory
/// is nothing to sync, and the client's `info.json` lives under `$HOME`, so a
/// process without one has no client to ask about.
fn dropbox_cache_finding(project: &Project) -> Option<Finding> {
  let dir = project.db_path().parent()?.to_path_buf();
  if !dir.is_dir() {
    return None;
  }
  let home = crate::userstate::home().ok()?;
  let file = project.relative(&dir);
  let unread = |cause: crate::dropbox::DropboxError| {
    Some(Finding::new(
      file.clone(),
      FindingClass::Advisory,
      format!("whether {file} is marked ignored by Dropbox was not read: {cause}"),
    ))
  };
  let root = match crate::dropbox::under_dropbox(&dir, &home) {
    Ok(None) => return None,
    Ok(Some(root)) => root,
    Err(cause) => return unread(cause),
  };
  match crate::dropbox::is_marked(&dir) {
    Ok(true) => None,
    Ok(false) => Some(Finding::new(
      file.clone(),
      FindingClass::DropboxCacheUnmarked,
      format!(
        "{file} is under the Dropbox folder {} and is not marked ignored, so the client syncs the live store and its WAL to every device that shares the folder; `{}` marks it",
        root.display(),
        crate::dropbox::command(&file)
      ),
    )),
    Err(cause) => unread(cause),
  }
}

/// The command that removes `rel` from the project: `git rm` when git tracks
/// it, `rm` when it does not.
fn removal_command(root: &std::path::Path, rel: &str) -> String {
  if is_tracked(root, std::path::Path::new(rel)) {
    format!("git rm {rel}")
  } else {
    format!("rm {rel}")
  }
}

/// An agent contract Intent generated, in both layouts (ST0083 WP-04,
/// AC-04.1): one counted finding per contract, on the stray copy.
///
/// **THE STRAY COUNTS ONLY WHEN CANON'S ONE PREDICATE READS IT AS OURS**
/// ([`crate::canon::is_generated_contract`]): Claude Code reads
/// `.claude/CLAUDE.md` natively, so a root-layout project may keep one of its
/// own, and counting it would refuse that project's commits.
fn contracts_doubled_findings(project: &Project) -> Vec<Finding> {
  use crate::project::Contracts;
  let root = project.root();
  let keyed = project.config().contracts;
  let (keyed_name, other, other_name) = match keyed {
    Contracts::Root => ("root", Contracts::Dotclaude, "dotclaude"),
    Contracts::Dotclaude => ("dotclaude", Contracts::Root, "root"),
  };
  ["AGENTS.md", "CLAUDE.md"]
    .into_iter()
    .filter_map(|name| {
      let kept = sync::root_file_path(name, keyed);
      let stray = sync::root_file_path(name, other);
      if !root.join(&kept).is_file() {
        return None;
      }
      let text = std::fs::read_to_string(root.join(&stray)).ok()?;
      if !crate::canon::is_generated_contract(name, &text) {
        return None;
      }
      let (kept, stray) = (kept.display().to_string(), stray.display().to_string());
      Some(Finding::new(
        stray.clone(),
        FindingClass::ContractsDoubled,
        format!(
          "{name} is at {kept}, which the `contracts` key ({keyed_name}) reads, and an Intent-generated copy is also at {stray}, which nothing regenerates; `{}` removes the stray, or, if the {other_name} layout is the one meant, remove {kept} and run `intent agents layout {other_name}`",
          removal_command(root, &stray)
        ),
      ))
    })
    .collect()
}

/// A `.claude/settings.json` canon holds whose hook commands name paths that
/// do not exist on this machine (ST0083 WP-04, AC-04.2): one finding naming
/// each missing path. A file canon owns is not this check's: canon rewrites it.
/// A file that does not parse is said as an advisory, never read as clean.
fn settings_hook_missing_finding(project: &Project) -> Option<Finding> {
  let root = project.root();
  let rel = ".claude/settings.json";
  let text = std::fs::read_to_string(root.join(rel)).ok()?;
  if crate::canon::carries_hook_door(&text) {
    return None;
  }
  let settings: serde_json::Value = match serde_json::from_str(&text) {
    Ok(settings) => settings,
    Err(cause) => {
      return Some(Finding::new(
        rel,
        FindingClass::Advisory,
        format!("its hook commands were not read, because it does not parse as JSON: {cause}"),
      ));
    }
  };
  let home = crate::userstate::home().ok()?;
  let missing: Vec<String> = crate::canon::hook_commands(&settings)
    .iter()
    .flat_map(|command| crate::canon::command_paths(command, root, &home))
    .filter(|path| !path.exists())
    .map(|path| path.display().to_string())
    .collect();
  if missing.is_empty() {
    return None;
  }
  Some(Finding::new(
    rel,
    FindingClass::SettingsHookMissing,
    format!(
      "Intent does not manage this file (it carries no `intent claude hook`), and its hook commands name {} that do not exist on this machine, so Claude Code runs a hook that cannot start: {}",
      if missing.len() == 1 {
        "a path"
      } else {
        "paths"
      },
      missing.join(", ")
    ),
  ))
}

/// The config's `author` empty or the placeholder `Author Unknown` (ST0083
/// WP-04, AC-04.3), naming the field and the file.
fn author_placeholder_finding(project: &Project) -> Option<Finding> {
  let author = project.config().author.trim();
  let what = match author {
    "" => "is empty".to_string(),
    "Author Unknown" => format!("reads the placeholder \"{author}\""),
    _ => return None,
  };
  let file = project.relative(&Project::config_path(project.root()));
  Some(Finding::new(
    file.clone(),
    FindingClass::AuthorPlaceholder,
    format!("`author` in {file} {what}, so the records this project writes name nobody"),
  ))
}

/// Each sentence of the project's contracts or Claude Code memory notes that a
/// global Claude file already says (issue Ia87820b): one finding at the
/// project's line, naming the global line. The comparison is
/// [`crate::restated`]'s.
///
/// **A CHECK THAT DID NOT RUN DOES NOT READ AS ONE THAT FOUND NOTHING.** With
/// no Claude dir and no `CLAUDE_CONFIG_DIR` there is nothing to compare, and
/// nothing is said. A Claude dir that cannot be found, a `CLAUDE_CONFIG_DIR`
/// naming no directory, and each file that is there and could not be read are
/// each said as an advisory.
fn restated_global_rule_findings(project: &Project) -> Vec<Finding> {
  let not_compared = |subject: String, why: String| {
    Finding::new(
      subject,
      FindingClass::Advisory,
      format!("{why}, so no project line was compared with the global Claude files"),
    )
  };
  let claude = match crate::userstate::claude_dir() {
    Ok(claude) => claude,
    Err(e) => {
      return vec![
        not_compared(
          "CLAUDE_CONFIG_DIR".to_string(),
          format!("the Claude dir was not found ({e})"),
        )
        .with_remedy(crate::remedy::Remedy::remedy(&e)),
      ];
    }
  };
  if !claude.is_dir() {
    if !crate::userstate::claude_dir_configured() {
      return Vec::new();
    }
    return vec![not_compared(
      claude.display().to_string(),
      format!(
        "`CLAUDE_CONFIG_DIR` names {}, which is not a directory",
        claude.display()
      ),
    )];
  }
  // A memory note sits under the Claude dir, outside the project, so it is
  // named whole rather than relative to a root it is not under.
  let named = |path: &std::path::Path| match path.strip_prefix(project.root()) {
    Ok(_) => project.relative(path),
    Err(_) => path.display().to_string(),
  };
  let global = crate::restated::global_files(&claude);
  let local = crate::restated::project_files(project, &claude);
  let unread = global.unread.iter().chain(&local.unread).map(|u| {
    Finding::new(
      named(&u.path),
      FindingClass::Advisory,
      format!(
        "{} could not be read ({}), so its lines were not compared with the global Claude files",
        u.path.display(),
        u.cause
      ),
    )
  });
  let found = crate::restated::restatements(&global.texts, &local.texts)
    .into_iter()
    .map(|found| {
      Finding::new(
        named(&found.project.path),
        FindingClass::RestatedGlobalRule,
        format!(
          "line {} repeats {}:{}, a global Claude file every session loads",
          found.project.line,
          found.global.path.display(),
          found.global.line
        ),
      )
      .at_line(u32::try_from(found.project.line).unwrap_or(u32::MAX))
    });
  unread.chain(found).collect()
}

/// Each `.claude/scripts/*.sh` whose header names Intent and that no hook
/// command references (ST0083 WP-04, AC-04.4): one finding per file, with the
/// command that removes it. A settings file that does not parse leaves the
/// question open, so it is said as an advisory rather than every script being
/// read as unreferenced.
fn hook_script_orphaned_findings(project: &Project) -> Vec<Finding> {
  let root = project.root();
  let Ok(entries) = std::fs::read_dir(root.join(".claude/scripts")) else {
    return Vec::new();
  };
  let mut scripts: Vec<String> = entries
    .filter_map(Result::ok)
    .map(|entry| entry.file_name().to_string_lossy().into_owned())
    .filter(|name| name.ends_with(".sh"))
    .filter(|name| {
      std::fs::read_to_string(root.join(".claude/scripts").join(name))
        .is_ok_and(|text| crate::canon::names_intent(&text))
    })
    .collect();
  if scripts.is_empty() {
    return Vec::new();
  }
  scripts.sort();
  let mut commands = Vec::new();
  for rel in [".claude/settings.json", ".claude/settings.local.json"] {
    let Ok(text) = std::fs::read_to_string(root.join(rel)) else {
      continue;
    };
    match serde_json::from_str::<serde_json::Value>(&text) {
      Ok(settings) => commands.extend(crate::canon::hook_commands(&settings)),
      Err(cause) => {
        return vec![Finding::new(
          rel,
          FindingClass::Advisory,
          format!(
            "whether the Intent hook scripts in .claude/scripts/ are still run was not read, because this file does not parse as JSON: {cause}"
          ),
        )];
      }
    }
  }
  scripts
    .into_iter()
    .filter(|name| !commands.iter().any(|command| command.contains(name.as_str())))
    .map(|name| {
      let rel = format!(".claude/scripts/{name}");
      let detail = format!(
        "a hook script v2 wrote, whose header names Intent and which no hook command in .claude/settings.json or .claude/settings.local.json runs; `{}` removes it",
        removal_command(root, &rel)
      );
      Finding::new(rel, FindingClass::HookScriptOrphaned, detail)
    })
    .collect()
}

fn git_succeeds(root: &std::path::Path, args: &[&str]) -> bool {
  std::process::Command::new("git")
    .arg("-C")
    .arg(root)
    .args(args)
    .output()
    .is_ok_and(|out| out.status.success())
}

/// Whether git tracks `path`. A path outside the work tree -- `.git/hooks` in a
/// linked worktree -- is not tracked, which is the answer wanted.
fn is_tracked(root: &std::path::Path, path: &std::path::Path) -> bool {
  let path = path.display().to_string();
  git_succeeds(root, &["ls-files", "--error-unmatch", "--", &path])
}

/// The read every command's open makes, made here too (issue 0447).
///
/// A store whose search-index table cannot be read refuses every verb, and
/// `doctor` read such a store at rc 0 with nothing to say. The finding's detail
/// is the ingest's own sentence, so the operator reads the same thing from
/// `doctor` as from any verb that refused.
fn index_unreadable_finding(project: &Project, store: &crate::store::Store) -> Option<Finding> {
  let Err(crate::ingest::IngestError::IndexUnreadable {
    table,
    cause,
    newest_snapshot,
    snapshot_dir,
  }) = crate::ingest::read_sections(project, store)
  else {
    return None;
  };
  // The ingest's own remedy is the whole of the class's and names this
  // store's table and snapshot, so it replaces the class's (issue 0738).
  Some(
    Finding::new(
      project.relative(&project.db_path()),
      FindingClass::IndexUnreadable,
      format!("the `{table}` table could not be read ({cause})"),
    )
    .with_remedy(crate::ingest::unreadable_index_remedy(
      table,
      newest_snapshot.as_deref(),
      &snapshot_dir,
    )),
  )
}

/// Prose sections the index holds more than one row for (issue 0605), shown
/// and not counted.
///
/// **A COUNT THAT CANNOT BE READ IS SAID, NOT DROPPED**: the class went
/// unmeasured for every 3.1 release because nothing asked, so a check that
/// went quiet when its query failed would be that silence again.
fn duplicated_prose_finding(project: &Project, store: &crate::store::Store) -> Option<Finding> {
  let file = project.relative(&project.db_path());
  match store.duplicated_section_keys() {
    Ok(0) => None,
    Ok(keys) => Some(Finding::new(
      file,
      FindingClass::ProseIndexDuplicated,
      format!("the prose index holds more than one row for each of {keys} section(s)"),
    )),
    Err(cause) => Some(Finding::new(
      file,
      FindingClass::Advisory,
      format!("whether the prose index holds duplicated sections was not read: {cause}"),
    )),
  }
}

/// A store file that exists and could not be opened or read back (issue 0455).
///
/// **A BUSY STORE IS NOT AN UNREADABLE ONE** (issue 0436's rule, which
/// [`crate::ingest::read_sections`] follows too): a lock held past the wait
/// means a peer is writing, and counting it would refuse a commit on a shared
/// tree for someone else's write. It is still said, as an uncounted advisory,
/// because the comparison this run skipped is a comparison nobody made.
fn store_unreadable_finding(project: &Project, cause: &crate::store::StoreError) -> Finding {
  let file = project.relative(&project.db_path());
  if cause.is_busy() {
    return Finding::new(
      file,
      FindingClass::Advisory,
      format!(
        "the store was held by another writer past the wait ({cause}), so this run did not compare it against the committed canon -- run `intent doctor` again once that write lands"
      ),
    );
  }
  let snapshot = match crate::backup::newest_snapshot_on_disk(project) {
    Some(path) => format!("the newest snapshot is {}", project.relative(&path)),
    None => format!(
      "there is no snapshot of this store in {}",
      project.relative(&crate::backup::snapshot_dir(project))
    ),
  };
  Finding::new(
    file,
    FindingClass::StoreUnreadable,
    format!(
      "the store could not be read ({cause}) -- {snapshot}. Do NOT delete the store to get past this: it is the source of truth, and the committed extract may be older than it"
    ),
  )
}

/// The same question when the caller had no store to hand in.
///
/// **THE CLI OPENS THE STORE THROUGH THE FACADE, AND THE FACADE'S OPEN FAILS ON
/// EXACTLY THIS TABLE** -- so on the one store this check exists for, `doctor`
/// was handed no store and the question went unasked: driven, rc 0 and zero
/// findings over a store every verb refused. So when no store was given and one
/// EXISTS on disk, it is opened here for this one read. **THIS PROBE NEVER
/// CREATES ONE**: with no file it returns before opening anything, which is
/// the rule the store-stale check in `db_checks` now follows too (issue 0454).
fn index_unreadable_without_a_facade(project: &Project, access: Access) -> Option<Finding> {
  let store = store_for_checks(project, access)?.ok()?;
  index_unreadable_finding(project, &store)
}

/// Read the search index, and read it AGAIN once if the first reading is
/// dirty (issue 0450), keeping both.
///
/// **ONCE, THE WAY AN EVENT-WAIT RED IS RE-RUN ONCE.** A dirty reading taken
/// while another process writes the index can be the write in flight rather
/// than damage -- measured 2026-09-18 on the live store: one dirty reading,
/// then two clean ones, while the 3.46.0 daemon ingested regenerated pages.
/// Two dirty readings are damage as before; a dirty reading and a clean one are
/// a transient, which [`SearchIndex::transient`] reports rather than drops.
///
/// **A RE-READ THAT CANNOT RUN DOES NOT LOSE THE FIRST READING**: its refusal
/// names what the first reading found, because a check that turned a damage
/// reading into "not checked" would be the silence this detector exists to end.
fn read_search_index(store: &crate::store::Store) -> SearchIndex {
  let first = match store.read_search_index() {
    Ok(first) => first,
    Err(e) => return SearchIndex::Unreadable(e.to_string()),
  };
  if !first.iter().any(SearchIndexReading::damaged) {
    return SearchIndex::Read(vec![first]);
  }
  match store.read_search_index() {
    Ok(second) => SearchIndex::Read(vec![first, second]),
    Err(e) => {
      let dirty: Vec<String> = first
        .iter()
        .filter(|r| r.damaged())
        .map(|r| format!("{} ({})", r.table, r.found()))
        .collect();
      SearchIndex::Unreadable(format!(
        "the first reading found {} and the re-read could not run: {e}",
        dirty.join(", ")
      ))
    }
  }
}

fn backup_findings(project: &Project, store: &crate::store::Store) -> Vec<Finding> {
  let Ok(age) = store.hours_since_last_good_snapshot() else {
    // The store is open but the query failed, which is not a backup problem
    // and must not be reported as one.
    return Vec::new();
  };
  let where_ = project.relative(&crate::backup::snapshot_dir(project));
  let mut findings = Vec::new();

  // **The schedule is read first and reported on its own terms.** A value
  // outside the closed vocabulary silences the staleness COMPARISON and nothing
  // else -- "no snapshot has ever been taken" is not a lateness claim, needs no
  // period to be true, and so must not be gated on reading one. Suppressing it
  // here would be the switch that silences backup failure, arrived at by
  // accident instead of by a key.
  let every = match crate::backup::schedule(project) {
    crate::backup::Schedule::Hours(hours) => Some(f64::from(hours)),
    crate::backup::Schedule::Unrecognised(value) => {
      findings.push(Finding::new(
        where_.clone(),
        FindingClass::SchemaInvalid,
        // **THE SENTENCE GREW WHEN THE DAEMON GAINED A SCHEDULER**
        // (`AC-08.8`). Until then the only consequence of an unreadable
        // period was that this check could not judge an age, which is a
        // statement about the INSTRUMENT. Now it is also the reason no backup
        // is being taken, which is a statement about the ESTATE -- and
        // `backup::due` returns `Unschedulable` rather than falling back to
        // the default precisely so that stays true. Reporting only the
        // instrument's difficulty would leave the operator with the
        // impression that the mechanism runs and cannot be assessed.
        format!(
          "backup.schedule is {value:?}, which is not one of {} \
           -- no scheduled backup is being taken, and the newest snapshot's age \
           cannot be judged, until it is corrected",
          crate::backup::SCHEDULE_FORMS
        ),
      ));
      None
    }
  };

  // **`keep` DECIDES ALONE, SO A `retain` BESIDE IT IS READ AND NOT
  // HONOURED** (ST0080). Named rather than refused: the tiers look configured
  // and prune nothing, which is exactly the setting-that-reads-as-honoured this
  // subsystem keeps refusing to leave silent.
  let backup = &project.config().backup;
  if let (Some(keep), Some(_)) = (backup.keep, backup.retain) {
    findings.push(Finding::new(
      where_.clone(),
      FindingClass::UnhonourableSetting,
      format!(
        "backup.keep is {keep} and backup.retain is also set: keep prunes to the newest \
         {keep} snapshot(s) on its own and retain is ignored -- remove whichever you did \
         not mean"
      ),
    ));
  }

  match age {
    // **Never is its own message, not a very large number.** "no restorable
    // snapshot has ever been taken" and "the last one is old" call for
    // different actions -- the first says the mechanism has never run, the
    // second says it has stopped -- and collapsing them loses exactly the
    // distinction this check was added for.
    None => findings.push(Finding::new(
      where_,
      FindingClass::BackupStale,
      "no restorable snapshot has ever been taken of this store".to_string(),
    )),
    // A schedule is a period, not a deadline, so a backup is not late the
    // instant the period elapses. Twice the period is late by any reading, and
    // it keeps a daily schedule from reporting RED every morning before it
    // runs.
    Some(hours) => {
      if let Some(every) = every
        && hours > every * 2.0
      {
        findings.push(Finding::new(
          where_,
          FindingClass::BackupStale,
          format!(
            "the newest restorable snapshot is {hours:.0}h old against a {every:.0}h schedule"
          ),
        ));
      }
    }
  }

  // **THE CAUSE, REPORTED BESIDE THE SYMPTOM AND NOT INSTEAD OF IT**
  // (`AC-08.8`: a backup that failed is reported where an operator will meet
  // it, never only in a log nobody reads). Every failed attempt has been
  // recorded since D35 landed, and until now the ONLY place it surfaced was
  // `intent backup --list` -- which is the history command, reached by
  // somebody who already suspects. `doctor` is the health command, reached by
  // somebody who does not.
  //
  // **A FAILING QUERY SKIPS THIS FINDING AND NOTHING ELSE.** The staleness
  // finding above is already formed and is not the reader's to lose because a
  // second query failed.
  if let Ok(failed) = store.failures_since_last_good_snapshot()
    && failed.attempts > 0
  {
    let attempts = failed.attempts;
    // **THE COUNT IS PHRASED AS ONE-OR-MANY BECAUSE THE TWO MEAN DIFFERENT
    // THINGS.** A single failure is an incident; a run of them is the
    // mechanism being broken, and "1 attempts" would report the first as
    // though the instrument could not tell.
    let how_many = if attempts == 1 {
      "the newest backup attempt failed".to_string()
    } else {
      format!("the newest {attempts} backup attempts have all failed")
    };
    findings.push(Finding::new(
      project.relative(&crate::backup::snapshot_dir(project)),
      FindingClass::BackupFailing,
      match failed.newest_detail {
        Some(detail) => format!("{how_many}: {detail}"),
        // **NOT SILENCE, AND NOT A GUESS.** An attempt recorded as failed with
        // no detail is a real failure whose reason was not captured; saying so
        // is worth more than omitting the finding, because the operator can
        // still see that the mechanism is not working.
        None => format!("{how_many}, recording no reason"),
      },
    ));
  }

  // **A ROW WHOSE FILE IS GONE, AS AN ADVISORY** (issue I4da7c22). A snapshot
  // removed by hand leaves its row, and the row still reads as restorable,
  // so a registry of mostly dead rows looked healthy. Advisory and never
  // counted, so no project's verdict moves on it; a registry whose every row
  // has its file says nothing at all.
  if let Ok(gone) = crate::backup::missing(project, store)
    && let Some(newest) = gone.first()
  {
    let rows = if gone.len() == 1 {
      "1 recorded snapshot is".to_string()
    } else {
      format!("{} recorded snapshots are", gone.len())
    };
    findings.push(Finding::new(
      project.relative(&crate::backup::snapshot_dir(project)),
      FindingClass::Advisory,
      format!(
        "{rows} missing from disk, the newest taken {} -- `intent backup --list` marks each, and `intent backup --prune-missing` drops their rows",
        newest.taken_at
      ),
    ));
  }

  findings
}
