//! Test-only helpers shared across the workspace's integration tests.
//!
//! # Why this crate exists
//!
//! Rust gives integration tests no way to share a helper across crates: each
//! file under `tests/` is its own binary, and `mod common;` cannot cross a crate
//! boundary. So the only options are a dev-dependency crate or copy-paste, and
//! the estate had chosen copy-paste **nine times**.
//!
//! # What the nine copies actually were
//!
//! Not one helper duplicated nine times. **Two different functions returning two
//! different directories, wearing names similar enough that nobody noticed**:
//!
//! | name               | copies | returns                                    |
//! | ------------------ | ------ | ------------------------------------------ |
//! | `repo_root()`      | 5      | the repository root, carrying `schema/`    |
//! | `workspace_root()` | 4      | `native/rust`, the cargo workspace root    |
//!
//! They differ by two directory levels. The duplication was found by grepping
//! `repo_root`, which is why it was reported as four copies -- **the other five
//! were invisible to the search that found the first four.** Two names for
//! adjacent concepts is worse than nine copies of one name, because it defeats
//! the only tool anyone was going to use to look.
//!
//! Naming them apart is therefore load-bearing rather than cosmetic. Reaching
//! for "the root" and getting the wrong one of these fails as a missing file two
//! levels away from where you are looking.
//!
//! # Searched, never counted
//!
//! Both functions SEARCH for a structural marker; neither counts levels.
//!
//! `ancestors().nth(2)` and `.parent().parent()` were correct until `a1a949c`
//! moved every native source to `native/rust/`, at which point everything that
//! counted its way to the repository root broke at once -- and **a counted path
//! that is wrong does not fail where it was written; it fails as a file-not-found
//! somewhere else entirely.** One copy still counted when this crate replaced
//! them (`dep_graph_guard.rs`), which is the whole argument for having one home:
//! the fix was applied to the copies someone remembered.
//!
//! Counting is not *always* wrong -- `crates/<name>` sitting two levels under a
//! workspace root is a cargo convention, not a project choice. It is refused here
//! anyway, because the reason to prefer searching is that **the failure mode of a
//! search is a loud panic at the point of use, and the failure mode of a count is
//! a plausible wrong directory.**

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The REPOSITORY root: the directory carrying `schema/` and `surface/`.
///
/// Two levels above [`workspace_root`]. Use this to reach committed canon --
/// the schema faces, the surface dispatch table, `intent/`.
///
/// Deliberately not located by `.git`: a git worktree has a `.git` FILE rather
/// than a directory, and this estate runs sacrificial worktrees routinely, so a
/// `.git`-is-a-dir test would fail in exactly the environment used to verify
/// destructive changes.
pub fn repo_root() -> PathBuf {
  ancestor_where(|d| d.join("schema").is_dir() && d.join("surface").is_dir())
    .expect("a repository root carrying schema/ and surface/ above this crate")
}

/// The CARGO WORKSPACE root: `native/rust`, the directory holding `crates/`.
///
/// Two levels below [`repo_root`]. Use this to walk sources -- `crates/*/src`,
/// `crates/*/tests` -- and to read the workspace manifest.
///
/// Located by the `[workspace]` table, which is the definition of a workspace
/// root rather than a proxy for it. A `crates/`-is-a-dir test would also work
/// today and would silently pick the wrong directory the moment any crate grew
/// a `crates/` subdirectory of its own.
pub fn workspace_root() -> PathBuf {
  ancestor_where(|d| {
    let manifest = d.join("Cargo.toml");
    manifest.is_file()
      && std::fs::read_to_string(&manifest)
        .map(|s| s.lines().any(|l| l.trim_start().starts_with("[workspace]")))
        .unwrap_or(false)
  })
  .expect("a Cargo.toml declaring [workspace] above this crate")
}

/// A `HOME` for any test that spawns the `intent` binary.
///
/// **A TEST BINARY INHERITS THE OPERATOR'S REAL `HOME`, AND SOME VERBS WRITE
/// THERE.** `intent bootstrap` publishes `~/.local/share/intent/home`, the machine-global
/// install pointer the pre-commit shim resolves on every commit. On 2026-08-27
/// two arms of `dispatch_ssot` published it to a scratch worktree that was later
/// deleted, and the estate spent an evening with a pointer naming a directory
/// that did not exist.
///
/// **NEITHER ARM WAS WRONG WHEN IT WAS WRITTEN.** Both drive every shipped
/// family bare, looking for the ones that answer *is a known command that is not
/// implemented yet*, and `bootstrap` answered exactly that until it was
/// implemented. **The subject changed underneath the test** -- so this is not a
/// helper for tests that touch per-user state, it is a helper for tests that
/// cannot know whether they do.
///
/// **UNDER `target/` RATHER THAN THE SYSTEM TEMP DIRECTORY**, on purpose: it is
/// already build output, `cargo clean` removes it, and it never accumulates in
/// `/tmp` where nothing prunes it. Per-process, so parallel test binaries do not
/// share one.
///
/// **std ONLY.** This crate declares no dependencies, so no `tempfile` here.
/// Only review holds that: `dep_graph_guard.rs` checks rusqlite alone (D06).
pub fn fixture_home() -> &'static Path {
  static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
  DIR
    .get_or_init(|| {
      let dir = workspace_root()
        .join("target/test-home")
        .join(std::process::id().to_string());
      std::fs::create_dir_all(&dir).expect("create the fixture HOME");
      dir
    })
    .as_path()
}

/// The variables that move per-user state out from under `HOME` when set: the
/// XDG base-directory ones, each moving a slice of it.
///
/// Removed rather than pointed at the fixture: a variable the operator never
/// set is absent in their shell, and absent is the state the binary's own
/// fallback to `HOME` was written for.
///
/// `CLAUDE_CONFIG_DIR` is here for the same reason (issue 0604): set, it
/// moves `~/.claude`, where skills install and the prompt gate looks.
///
/// `INTENT_INSTALL_PREFIX` is here because, set, it names the operator's opt
/// tree, which `intent install` publishes into and `intent use opt` points the
/// links at when no `--prefix` is given (ST0087). No `HOME` scopes it, so a
/// sweep driving bare `install` with it inherited publishes into the real
/// tree. Absent, both refuse, which is the state a test naming no prefix was
/// written for.
const MOVERS: &[&str] = &[
  "XDG_CONFIG_HOME",
  "XDG_DATA_HOME",
  "XDG_STATE_HOME",
  "XDG_CACHE_HOME",
  "XDG_RUNTIME_DIR",
  "CLAUDE_CONFIG_DIR",
  "INTENT_INSTALL_PREFIX",
];

/// A `Command` for `program` whose per-user state is the fixture's, never the
/// operator's: `HOME` at [`fixture_home`] and every variable in `MOVERS` removed.
///
/// **THE ONE DOOR FOR SPAWNING A BINARY UNDER TEST (issue 0493).**
/// [`fixture_home`] existed and a third of the spawns used it. The rest
/// inherited the operator's `HOME`, a population that was latent, not
/// demonstrated: none of its verbs reached per-user state on the day it was
/// counted. So the fix is a door rather than a sweep. A helper that
/// every spawn goes through cannot be forgotten by the next file, and the
/// literal census in intent-cli's suite refuses a spawn that goes round it.
///
/// A caller that wants its own temp `HOME` sets it afterwards, and the later
/// `env` wins. So a test that needs a HOME of its own still gets one, and a test
/// that forgets gets the fixture rather than the operator's.
pub fn fixtured_command(program: impl AsRef<std::ffi::OsStr>) -> Command {
  let mut command = Command::new(program);
  command.env("HOME", fixture_home());
  for var in MOVERS {
    command.env_remove(var);
  }
  command
}

/// The nearest ancestor of this crate's manifest directory satisfying `pred`.
///
/// `CARGO_MANIFEST_DIR` is the compiling crate's directory, which cargo sets for
/// every test binary, so this resolves relative to the caller rather than to the
/// process's working directory -- tests that `cd` into a tempdir still find the
/// tree they were built from.
fn ancestor_where(pred: impl Fn(&Path) -> bool) -> Option<PathBuf> {
  Path::new(env!("CARGO_MANIFEST_DIR"))
    .ancestors()
    .find(|d| pred(d))
    .map(Path::to_path_buf)
}

/// Mutation-proven. Replacing `workspace_root`'s body with `repo_root()` --
/// collapsing the distinction this crate exists to keep -- fails
/// `the_two_roots_are_not_the_same_directory` and
/// `each_root_carries_what_its_callers_reach_for`.
///
/// **`the_workspace_root_sits_under_the_repo_root` PASSES under that mutation**,
/// and is kept knowing so: it catches the different failure of a root escaping
/// the repository entirely (a search that ran off the top and returned `/`),
/// which neither of the others would notice. Recorded rather than quietly
/// retained -- a test that survives the obvious mutation needs its own reason.
///
/// The first attempt at this mutation did not apply: it computed the wrong root
/// as a discarded statement and returned the right one, so all three tests
/// passed. **An unapplied mutation reports "nothing failed", which is
/// indistinguishable from a test that does not check.** The map above was taken
/// only after printing the mutated function body and seeing it change.
/// Run a JUST-COPIED binary, retrying while Linux reports it busy.
///
/// **ETXTBSY IS A PROPERTY OF THIS HARNESS, NOT OF THE THING UNDER TEST.**
/// `fs::copy` closes its own destination handle, but a test binary is
/// multi-threaded and several of its tests fork (`Command::output`). A child
/// forked between another thread's open and close inherits that write fd, and
/// between `fork` and `execve` it still holds it -- Linux refuses to `execve`
/// a file any process has open for writing. macOS does not enforce that, which
/// is exactly why the macOS leg stays green while ubuntu reddens on
/// `Os { code: 26, kind: ExecutableFileBusy }`.
///
/// Bounded retry rather than a mutex: the window is microseconds, it belongs to
/// the harness, and serialising these tests would slow them to buy determinism
/// these assertions do not need. A retry that never succeeds still fails, and
/// says why.
///
/// Matched on `raw_os_error() == 26` rather than `ErrorKind::ExecutableFileBusy`
/// so this does not depend on that variant's stabilisation.
///
/// # Why it lives HERE rather than beside one of its callers
///
/// **It was written correctly, reasoned correctly, and applied to a population
/// of one when the population was three.** `eb4fe67c` fixed the site that had
/// just reddened CI, and its commit message says "the ONE
/// exec-of-a-just-copied-binary". Three integration tests copy
/// `CARGO_BIN_EXE_intent` out and exec the copy -- `embedded_init`,
/// `info_exit_code` and `migrated_guards_still_refuse` -- and over the twelve
/// `rust` runs to 2026-08-24 **four failed, all on this error, across two of
/// those three files**. The third has the identical exposure and had simply not
/// lost the race yet.
///
/// **The set came from what was in hand rather than from what the property
/// reaches**, and one grep for the copy call settles it. That is the same class
/// this crate's own header describes: a duplication found by grepping one name,
/// which could not see the copies wearing the other.
pub fn output_retrying_busy(mut build: impl FnMut() -> Command, what: &str) -> Output {
  const ETXTBSY: i32 = 26;
  let mut last = String::new();
  for _ in 0..100 {
    match build().output() {
      Ok(out) => return out,
      Err(e) if e.raw_os_error() == Some(ETXTBSY) => {
        last = e.to_string();
        std::thread::sleep(std::time::Duration::from_millis(20));
      }
      Err(e) => panic!("{what}: {e}"),
    }
  }
  panic!(
    "{what}: still busy after 100 attempts over ~2s ({last}) -- that is no longer a fork race"
  );
}

/// **A TEST FILE NOBODY DECLARES IS NEVER COMPILED AND SAYS NOTHING.**
///
/// `autotests = false` bought one linked binary instead of one per file, and it
/// inverted the failure rather than removing it. Before: a stray `tests/quick.rs`
/// silently became another target. After: a stray `tests/quick.rs` silently
/// becomes NOTHING -- not compiled, not run, not reported. **Both are silent;
/// only the second can lose coverage that someone believed they had**, which is
/// why TN001 refuses to ship the consolidation without this check.
///
/// Adopted from Laksa, which hit the same inversion taking hv's 2026-08-27
/// ruling and built the guard the same morning (`01c00c91f`).
///
/// **IT LIVES HERE BECAUSE IT WAS COPY-PASTED THREE TIMES AND NOTHING HELD THE
/// COPIES TOGETHER.** `intent-cli`, `intentd` and `intentsvcs` each carried a
/// byte-identical 93-line file with no drift test between them -- the exact
/// shape this crate's own header was written about, arriving in the guard that
/// TN001 calls non-optional. A guard is an IMPLEMENTATION, not an index, so a
/// drift test would not have licensed the copies.
///
/// **KEYED ON `#[path]`, NEVER ON THE MOD NAME.** Only the path decides what
/// gets compiled: `#[path = "a.rs"] mod b;` compiles `a.rs`, and a guard reading
/// `mod b` would report `b.rs` -- a file that need not exist -- as covered while
/// `a.rs` went unchecked. The two agree by convention everywhere in this tree
/// today, which is exactly the condition under which reading the wrong one
/// passes.
///
/// Call it from a crate's suite with its own `CARGO_MANIFEST_DIR`.
pub fn assert_no_orphan_suite_members(manifest_dir: &str) {
  let root = Path::new(manifest_dir);
  let (declared, orphans) = suite_members(root);

  assert!(
    orphans.is_empty(),
    "these files under tests/ are compiled by NOTHING and run NOWHERE. Declare each in \
     tests/suite.rs by a `#[path = \"<name>\"]` line with `mod <stem>;` after it, or give \
     it its own [[test]] in Cargo.toml if it must stay a separate process: {orphans:?}"
  );

  // The guard's own positive control. A guard over a set it cannot read is a
  // guard that passes over an empty directory, and an empty `declared` would
  // make every branch above vacuous while reporting exactly the same green.
  assert!(
    !declared.is_empty(),
    "no `#[path]` declarations parsed out of {}: this guard was reading nothing \
     and would have passed over any orphan at all",
    root.join("tests").join("suite.rs").display()
  );
}

/// The paths that `tests/suite.rs` under `root` declares, and the test sources
/// under `root/tests/` that nothing compiles, sorted. A test source is
/// compiled when the suite declares it, or when the manifest gives it a
/// `[[test]]` target of its own.
fn suite_members(root: &Path) -> (BTreeSet<String>, Vec<String>) {
  let dir = root.join("tests");
  let suite = std::fs::read_to_string(dir.join("suite.rs")).expect("the suite must exist");
  let manifest = std::fs::read_to_string(root.join("Cargo.toml")).expect("the manifest must exist");

  let declared = declared_suite_paths(&suite);
  let independent = independently_declared_targets(&manifest);
  let orphans = test_target_sources(&dir)
    .into_iter()
    .filter(|name| name != "suite.rs" && !declared.contains(name) && !independent.contains(name))
    .collect();
  (declared, orphans)
}

/// The files that cargo's discovery takes as test targets in `dir`: each `.rs`
/// file in it, and each `main.rs` one directory down, named `<dir>/main.rs`.
/// The list is sorted, and it is empty when `dir` does not exist.
/// `autotests = false` turns the discovery off, so nothing compiles one of
/// these files unless the suite or the manifest declares it (issue I3140d68).
///
/// THE one statement of cargo's rule for this workspace's guards: the orphan
/// guard and `test_target_topology_guard.rs` both read it.
pub fn test_target_sources(dir: &Path) -> Vec<String> {
  let listing = match std::fs::read_dir(dir) {
    Ok(listing) => listing,
    Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
    Err(e) => panic!("{} could not be listed: {e}", dir.display()),
  };
  let mut sources = Vec::new();
  for entry in listing {
    let entry = entry.expect("a readable dir entry");
    let kind = entry.file_type().expect("a file type");
    let name = entry.file_name().to_string_lossy().to_string();
    if kind.is_file() && name.ends_with(".rs") {
      sources.push(name);
    } else if kind.is_dir() && entry.path().join("main.rs").is_file() {
      sources.push(format!("{name}/main.rs"));
    }
  }
  sources.sort();
  sources
}

/// Files that legitimately are not suite members: anything carrying its OWN
/// `[[test]]` target in the manifest -- read from the manifest rather than
/// listed here, so adding an isolated target cannot desynchronise from the
/// guard.
fn independently_declared_targets(manifest: &str) -> BTreeSet<String> {
  let mut out = BTreeSet::new();
  for line in manifest.lines() {
    let line = line.trim();
    if let Some(rest) = line.strip_prefix("path = \"tests/")
      && let Some(name) = rest.strip_suffix("\"")
    {
      out.insert(name.to_string());
    }
  }
  out
}

/// The paths that the suite declares. A `#[path = "<name>"]` line declares
/// `<name>` only when the item after it is a file module, `mod <ident>;`.
/// Blank lines, comment lines and other attribute lines can come between the
/// two (issue I3140d68).
///
/// An item with two `#[path]` lines declares neither, and the guard reports
/// both. This is the layout that a removed `mod` line leaves when the next pair
/// follows: the stale `#[path]` line and the next pair's `#[path]` line apply
/// to the same `mod` item.
///
/// The guard reads lines and has no lexer, so a pair inside a block comment
/// still counts as a declaration.
fn declared_suite_paths(suite: &str) -> BTreeSet<String> {
  let mut declared = BTreeSet::new();
  let mut paths: Vec<&str> = Vec::new();
  for line in suite.lines().map(str::trim) {
    if let Some(path) = path_attribute(line) {
      paths.push(path);
    } else if is_item(line) {
      if let [path] = paths.as_slice()
        && is_file_module(line)
      {
        declared.insert((*path).to_string());
      }
      paths.clear();
    }
  }
  declared
}

/// The file that a `#[path = "<name>"]` line names.
fn path_attribute(line: &str) -> Option<&str> {
  line.strip_prefix("#[path = \"")?.strip_suffix("\"]")
}

/// Whether a trimmed line holds an item: it is not blank, a comment or an
/// attribute. The attribute lines above an item apply to it.
fn is_item(line: &str) -> bool {
  !(line.is_empty() || line.starts_with("//") || line.starts_with("#["))
}

/// Whether an item line declares a module whose source is a file:
/// `mod <ident>;`, with or without a visibility, and with or without a comment
/// after it.
fn is_file_module(line: &str) -> bool {
  let code = line.split("//").next().unwrap_or_default().trim_end();
  let Some(item) = code.strip_suffix(';') else {
    return false;
  };
  let item = match item.strip_prefix("pub") {
    Some(rest) if rest.starts_with('(') => rest.split_once(')').map_or("", |(_, after)| after),
    Some(rest) if rest.starts_with(' ') => rest,
    _ => item,
  };
  item
    .trim_start()
    .strip_prefix("mod ")
    .is_some_and(|name| is_ident(name.trim()))
}

/// Whether a name is a plain Rust identifier.
fn is_ident(name: &str) -> bool {
  let mut chars = name.chars();
  chars
    .next()
    .is_some_and(|c| c == '_' || c.is_ascii_alphabetic())
    && chars.all(|c| c == '_' || c.is_ascii_alphanumeric())
}

/// What a sweep did, so a caller can assert on it rather than trust it.
///
/// A `()`-returning sweep is indistinguishable from a sweep that matched
/// nothing, which is the failure this estate keeps meeting: an instrument whose
/// silence and whose success look identical.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SweepReport {
  /// Directories whose NAME said they were an abandoned-fixture candidate.
  pub examined: usize,
  /// Candidates whose creating process is gone, and which were removed.
  pub removed: usize,
  /// Candidates whose creating process is still alive, deliberately left.
  pub kept_live: usize,
  /// The live-process set could not be read, so NOTHING was removed.
  pub refused: bool,
}

/// Remove `/tmp` fixture directories whose creating process is gone.
///
/// # Why this runs at START and never at exit
///
/// Every fixture home already has a `Drop` that removes it, and `/tmp` held
/// **902 of them** when this was written. `Drop` is the exit path, and the exit
/// path is exactly the one that does not run when a test binary is killed --
/// which is the condition that produced the whole population. **A cleanup that
/// only runs on the happy path cleans up only what did not need cleaning.**
///
/// So this is called before the first fixture of a run is created. It cleans up
/// after the PREVIOUS run's corpses rather than its own, which is the only
/// ordering that survives its own process being killed.
///
/// # The discriminator is STRUCTURAL, not a list of prefixes
///
/// A candidate is a directory whose name ends `-<pid>-<counter>` and begins
/// `intent`. **A prefix list would have been wrong on the day it was written:**
/// the six creation sites spell four families (`intent-fixture-*`,
/// `intentd-proj`, `intentd-home`, and the `execwitness` variant that wears an
/// `intent-fixture-` prefix), and reading the code found fewer families than
/// reading the disk did. The trailing `-<pid>-<counter>` is what every creation
/// site actually produces, so matching on it catches families nobody listed.
///
/// **AND IT IS WHAT EXCLUDES THE THINGS THAT ARE NOT FIXTURES.** `/tmp/intent`
/// is the `in-session` gate's sentinel directory and `/tmp/intentfiles.new` is
/// a stray file; both start with `intent` and neither carries the suffix, so
/// neither is a candidate. A prefix-only match would have deleted the sentinel
/// directory out from under every running Claude Code session on this machine.
///
/// # Refusing beats guessing
///
/// If the live-process set cannot be read, this removes NOTHING and says so in
/// [`SweepReport::refused`]. **A sweep that cannot tell live from dead and
/// deletes anyway is worse than the leak**: the live fixtures belong to test
/// runs in progress, including other developers' on a shared machine.
///
/// # The candidates are listed BEFORE the live set is read
///
/// **That order is what makes "never delete a live fixture" true.** A fixture
/// the listing finds already existed, so the process that created it was born
/// before the live set is read, and if it is still alive the set names it. The
/// other order loses exactly the newest processes' fixtures, and this sweep ran
/// in it until 2026-11-01: a process born after the snapshot is missing from it,
/// so a fixture it planted before the listing reached that entry named a pid the
/// sweep read as dead, and was removed while its process ran.
/// `a_fixture_planted_by_a_process_born_mid_sweep_survives_it` plants exactly
/// that fixture through [`sweep_abandoned_fixtures_around`].
///
/// Pid reuse can still only make this KEEP an abandoned directory (its dead pid
/// now names some live process) for one more round, never delete a live one.
/// The failure direction is a leak that persists, which is safe.
///
/// # `/tmp` literally, not `temp_dir()`
///
/// The creation sites hardcode `PathBuf::from("/tmp")`, and on macOS
/// `std::env::temp_dir()` honours `TMPDIR`, which is a per-user directory and
/// NOT `/tmp`. Reading a different directory than the writers write to is the
/// population-mismatch defect; this deliberately matches the writers. When
/// `WP-03` gives spawning one home, this constant collapses with theirs.
pub fn sweep_abandoned_fixtures() -> SweepReport {
  sweep_abandoned_fixtures_around(|| ()).0
}

/// [`sweep_abandoned_fixtures`] with `between` run after the candidates are
/// listed and before the live set is read, handing back what it returns.
///
/// **The seam the ordering test plants through, and the only sweep body**: the
/// plain sweep is this with nothing between, so the order the test proves is the
/// order every caller runs.
pub fn sweep_abandoned_fixtures_around<T>(between: impl FnOnce() -> T) -> (SweepReport, T) {
  let mut report = SweepReport::default();
  let candidates = fixture_candidates();
  let seam = between();
  let Some(live) = live_pids() else {
    report.refused = true;
    return (report, seam);
  };
  for (dir, pid) in candidates {
    report.examined += 1;
    if live.contains(&pid) {
      report.kept_live += 1;
    } else if std::fs::remove_dir_all(&dir).is_ok() {
      report.removed += 1;
    }
  }
  (report, seam)
}

/// Every directory in `/tmp` whose name is a fixture's, with the pid its name
/// carries. A `/tmp` that cannot be read lists nothing, so nothing is swept.
fn fixture_candidates() -> Vec<(PathBuf, u32)> {
  let Ok(entries) = std::fs::read_dir("/tmp") else {
    return Vec::new();
  };
  entries
    .flatten()
    .filter_map(|entry| {
      let pid = entry.file_name().to_str().and_then(abandoned_fixture_pid)?;
      let dir = entry.path();
      dir.is_dir().then_some((dir, pid))
    })
    .collect()
}

/// The creating pid of a fixture directory name, or `None` if the name is not
/// one.
///
/// Split out so the naming contract is testable WITHOUT touching `/tmp`: the
/// exclusions above (`intent`, `intentfiles.new`) are assertions about this
/// function, and a test that had to plant real directories to check them would
/// be slower and would race every other suite on the machine.
pub fn abandoned_fixture_pid(name: &str) -> Option<u32> {
  if !name.starts_with("intent") {
    return None;
  }
  let (rest, counter) = name.rsplit_once('-')?;
  let (_family, pid) = rest.rsplit_once('-')?;
  // BOTH trailing segments must be numeric. `intent-fixture-browse-wp-absent`
  // ends in a word, and reading `absent` as a counter would make its parent
  // segment the "pid" -- a name-shaped match on a directory that is not one.
  counter.parse::<u32>().ok()?;
  pid.parse().ok()
}

/// Every live pid on this machine, or `None` if the question could not be
/// answered.
///
/// `ps` rather than `/proc`, which does not exist on macOS, and rather than
/// `kill -0` per candidate, which would be one process spawn per directory --
/// 902 of them on the day this was written.
fn live_pids() -> Option<BTreeSet<u32>> {
  let out = Command::new("ps").args(["-Ao", "pid="]).output().ok()?;
  if !out.status.success() {
    return None;
  }
  let set: BTreeSet<u32> = String::from_utf8_lossy(&out.stdout)
    .split_whitespace()
    .filter_map(|p| p.parse().ok())
    .collect();
  // An EMPTY set means `ps` answered and told us nothing, which cannot be true
  // -- this process is alive. Treating it as "no pid is live" would sweep every
  // fixture on the machine, including running ones.
  if set.is_empty() { None } else { Some(set) }
}

/// The at-START hook every `/tmp` fixture creation site calls before it creates
/// its first directory.
///
/// Separate from [`sweep_abandoned_fixtures`] on purpose: the worker returns a
/// [`SweepReport`] and is therefore assertable, while this one is idempotent per
/// process and returns nothing, which is what a hook wants and what a test
/// cannot check. **Collapsing them would make the worker unassertable after its
/// first call** -- the second call would report zero removals and a test could
/// not tell that from a sweep that does nothing.
pub fn sweep_once() {
  static ONCE: std::sync::Once = std::sync::Once::new();
  ONCE.call_once(|| {
    let _ = sweep_abandoned_fixtures();
  });
}

/// One lifeline for this test process, handed to every child that runs the CLI
/// (`ST0073`).
///
/// # WHY EVERY CHILD AND NOT JUST THE ONES THAT START A DAEMON
///
/// **A HELPER THAT TAKES A CALLER'S ARGV CANNOT KNOW WHETHER IT STARTS A
/// DAEMON.** `remedies_are_reachable.rs` sweeps the whole declared surface to
/// collect remedy lines, so it drives `daemon start` without those words ever
/// appearing in the file. It leaked four daemons per run, and no reap written
/// in that file could have caught them, because nothing there knows a daemon
/// was created. Deciding per call site which argv deserves a lifeline puts a
/// copy of `daemon start`'s own rule in a test fixture, where it rots the first
/// time another verb learns to spawn.
///
/// Handing one to everything costs nothing: a verb that starts no daemon simply
/// never reads it.
///
/// # ONE PIPE FOR THE PROCESS, HELD FOR THE PROCESS'S LIFE
///
/// The write end lives in a `OnceLock` and is never dropped, so it closes when
/// and only when this test binary dies -- by return, by panic, by an
/// interrupted `cargo test`, or by `SIGKILL`. **That last case is the whole
/// point**: `Drop` covers the first two and it is the other two that put 64
/// orphaned daemons on one machine on 2026-09-10.
///
/// A per-fixture pipe would work too and would be wrong here: a free `fn
/// run(root, args)` has nowhere to hold one, and those are most of the estate's
/// helpers.
/// The lifeline, but only for an argv that can actually start a daemon.
///
/// **A PIPE NOBODY WRITES TO BLOCKS ANY VERB THAT READS STDIN**, so the first
/// build of this handed one to every child and hung the suite. The helper has
/// the argv in hand, so it can look: a `daemon` verb gets the lifeline and
/// everything else gets `null`, which is what these call sites had before.
///
/// This is the shape a free `fn run(root, args)` can use. A fixture that owns a
/// struct can hold its own pipe instead; both are the same property.
pub fn lifeline_for<S: AsRef<str>>(argv: &[S]) -> std::process::Stdio {
  match argv.first().map(AsRef::as_ref) {
    Some("daemon") => lifeline(),
    _ => std::process::Stdio::null(),
  }
}

pub fn lifeline() -> std::process::Stdio {
  use std::io::{PipeReader, PipeWriter};
  use std::sync::OnceLock;
  static PIPE: OnceLock<(PipeReader, PipeWriter)> = OnceLock::new();
  let (read, _write) = PIPE.get_or_init(|| std::io::pipe().expect("a lifeline pipe"));
  std::process::Stdio::from(read.try_clone().expect("clone the lifeline"))
}

/// Four creation-event ULIDs, in creation order, one millisecond apart: the
/// one table every test that orders records by creation draws from.
pub const CREATION_ORIGINS: [&str; 4] = [
  "01M7SQ544Q2FK5BNMYAMXV3Z4Z",
  "01M7SQ544Q2FK5BNMYAMXV3Z50",
  "01M7SQ544Q2FK5BNMYAMXV3Z51",
  "01M7SQ544Q2FK5BNMYAMXV3Z52",
];

/// **THE PAIR THAT TELLS CREATION ORDER FROM ID ORDER** (issue Ib383ad5 made
/// it a third copy, so it lives here once): two of [`CREATION_ORIGINS`],
/// earlier first, whose ids of one kind, as `id` mints them, run the other
/// way. A listing that orders by id fails an assertion built on the pair; one
/// that orders by creation passes. Panics when no adjacent pair is inverted,
/// which, adjacent pairs being enough to find any inversion, means the table
/// no longer holds one for that kind.
pub fn against_creation<I: Ord>(id: impl Fn(&str) -> I) -> (&'static str, &'static str) {
  CREATION_ORIGINS
    .iter()
    .zip(CREATION_ORIGINS.iter().skip(1))
    .map(|(e, l)| (*e, *l))
    .find(|(e, l)| id(e) > id(l))
    .expect("two origins whose ids run against their creation")
}

// ---------------------------------------------------------------------------
// A store at another schema, made without SQLite
// ---------------------------------------------------------------------------

/// Bytes 60 to 63 of an SQLite header, `user_version`, big-endian: the stamp
/// `Store::opening_at` reads. No test crate links SQLite (design D06), so a
/// store at another schema is made by stamping it.
const USER_VERSION: std::ops::Range<usize> = 60..64;

/// Stamp the checkpointed store at `db` as schema `version`, and return its
/// bytes as stamped.
pub fn stamp_schema(db: &Path, version: i32) -> Vec<u8> {
  let mut bytes = std::fs::read(db).unwrap_or_else(|e| panic!("read {}: {e}", db.display()));
  bytes[USER_VERSION].copy_from_slice(&version.to_be_bytes());
  std::fs::write(db, &bytes).unwrap_or_else(|e| panic!("stamp {}: {e}", db.display()));
  bytes
}

/// The store at `db` is checkpointed, so its header is its stamp and its bytes
/// are all it holds: no write-ahead log beside it.
pub fn assert_checkpointed(db: &Path) {
  assert!(
    db.is_file() && !wal_of(db).exists(),
    "the verbs leave a checkpointed store at {}, so its header is its stamp",
    db.display()
  );
}

/// No write reached the store at `db` by way of its write-ahead log.
///
/// **A WAL STORE TAKES A WRITE IN ITS LOG FIRST**, so a byte comparison of the
/// main file alone stays green under the write it exists to catch. A read-only
/// open may create the side files where they are absent, and a log with no
/// frame in it holds no write: absent or empty is the clean answer.
pub fn assert_no_wal_frames(db: &Path, after: &str) {
  let wal = wal_of(db);
  let frames = match std::fs::metadata(&wal) {
    Ok(meta) => meta.len(),
    Err(e) if e.kind() == std::io::ErrorKind::NotFound => 0,
    Err(e) => panic!(
      "{after}: the write-ahead log at {} was not read: {e}",
      wal.display()
    ),
  };
  assert!(
    frames == 0,
    "{after} left a write-ahead log of {frames} byte(s) at {}: a write reached the store",
    wal.display()
  );
}

fn wal_of(db: &Path) -> PathBuf {
  let mut name = db.as_os_str().to_os_string();
  name.push("-wal");
  PathBuf::from(name)
}

#[cfg(test)]
mod tests {
  use super::*;

  /// Issue I3140d68, case 1: a `#[path]` line declares a suite member only
  /// when a file module item comes after it.
  #[test]
  fn a_path_line_declares_a_member_only_when_a_file_module_follows_it() {
    let suite = [
      "#[path = \"plain.rs\"]",
      "mod plain;",
      "",
      "#[path = \"stacked.rs\"]",
      "#[cfg(unix)]",
      "",
      "/// A note.",
      "pub(crate) mod stacked; // a note",
      "",
      "#[path = \"removed.rs\"]",
      "// mod removed;",
      "",
      "#[path = \"next.rs\"]",
      "mod next;",
      "",
      "#[path = \"func.rs\"]",
      "fn func() {}",
      "",
      "#[path = \"inline.rs\"]",
      "mod inline {}",
      "",
      "#[path = \"last.rs\"]",
    ]
    .join("\n");
    assert_eq!(
      declared_suite_paths(&suite),
      BTreeSet::from(["plain.rs".to_string(), "stacked.rs".to_string()])
    );
  }

  /// Issue I3140d68, case 2: with `autotests = false`, nothing compiles a
  /// `tests/<dir>/main.rs` that neither the suite nor the manifest declares.
  /// The guard's message must name that file and no other: a `main.rs` that a
  /// `[[test]]` target declares, and a directory with no `main.rs`, are not
  /// orphans.
  #[test]
  #[should_panic(expected = "[\"cli/main.rs\"]")]
  fn a_main_one_directory_down_that_nothing_declares_is_an_orphan() {
    let root = fixture_home().join("orphan-guard").join("dir-main");
    if root.exists() {
      std::fs::remove_dir_all(&root).expect("remove the crate that an earlier run planted");
    }
    let manifest = "[package]\nname = \"planted\"\nautotests = false\n\n\
                    [[test]]\nname = \"suite\"\npath = \"tests/suite.rs\"\n\n\
                    [[test]]\nname = \"own\"\npath = \"tests/own/main.rs\"\n";
    let files = [
      ("Cargo.toml", manifest),
      ("tests/suite.rs", "#[path = \"kept.rs\"]\nmod kept;\n"),
      ("tests/kept.rs", ""),
      ("tests/own/main.rs", ""),
      ("tests/cli/main.rs", ""),
      ("tests/data/input.txt", ""),
    ];
    for (path, text) in files {
      let file = root.join(path);
      std::fs::create_dir_all(file.parent().expect("a planted file has a parent"))
        .expect("create the planted file's directory");
      std::fs::write(&file, text).expect("plant the file");
    }
    assert_no_orphan_suite_members(root.to_str().expect("the fixture path is UTF-8"));
  }
}
