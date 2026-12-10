//! ST0087 WP-03: `intent use [dev|opt|brew]` points the link set in a link
//! directory at one tree, or removes it for brew, and its shadow check names a
//! link that is not first on PATH and a set split across trees (devbin's
//! `docs/dev-opt-brew.md`, T5).
//!
//! **EVERY TREE IS PLANTED AND PATH IS A STUB**, so no arm reads the real
//! `~/.local/bin`, the real PATH or a real daemon. The pair is two shell
//! scripts that log how they were called, which is how the restart's arm sees
//! that it ran the NEW link by its own path.

use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use intentsvcs::finding::FindingClass;
use intentsvcs::install::{MANIFEST, Tree};
use intentsvcs::launchagent;
use intentsvcs::remedy::Remedy;
use intentsvcs::switch::{
  self, Fault, LinkState, RESTING, Repointed, Serving, SwitchError, Target,
};
use intentsvcs::userstate::Dirs;

/// A fake binary that logs `$0 $*` to `log`, prints a line for `--version`,
/// and answers `daemon status` with a live daemon.
fn script(at: &Path, log: &Path) {
  script_answering(at, log, "live");
}

/// [`script`], whose `daemon status` answers with `state`.
fn script_answering(at: &Path, log: &Path, state: &str) {
  std::fs::create_dir_all(at.parent().expect("a parent")).expect("dir");
  std::fs::write(
    at,
    format!(
      "#!/bin/sh\nprintf '%s %s\\n' \"$0\" \"$*\" >> '{}'\n[ \"$1\" = --version ] && echo 'intent 9.9.9 (planted)'\n[ \"$1 $2\" = 'daemon status' ] && echo '{{\"state\":\"{state}\"}}'\nexit 0\n",
      log.display()
    ),
  )
  .expect("script");
  std::fs::set_permissions(at, std::fs::Permissions::from_mode(0o755)).expect("chmod");
}

struct Plant {
  _dir: tempfile::TempDir,
  base: PathBuf,
  bin: PathBuf,
  log: PathBuf,
}

impl Plant {
  fn new() -> Self {
    let dir = tempfile::tempdir().expect("tempdir");
    let base = std::fs::canonicalize(dir.path()).expect("canonical");
    Plant {
      bin: base.join("home/.local/bin"),
      log: base.join("calls.log"),
      _dir: dir,
      base,
    }
  }

  /// A dev checkout: `lib/templates`, a `.git`, and its release pair.
  fn dev(&self, name: &str, with_pair: bool) -> PathBuf {
    let root = self.base.join(name);
    std::fs::create_dir_all(root.join(intentsvcs::install::MARKER)).expect("templates");
    std::fs::create_dir_all(root.join(".git")).expect("git");
    if with_pair {
      for b in switch::LINKS {
        script(&root.join(intentsvcs::switch::DEV_PAIR).join(b), &self.log);
      }
    }
    root
  }

  /// A published tree: `lib/templates`, a manifest naming `managed_by`, and
  /// `bin/{intent,intentd}`.
  fn published(&self, name: &str, managed_by: &str) -> PathBuf {
    let root = self.base.join(name);
    std::fs::create_dir_all(root.join(intentsvcs::install::MARKER)).expect("templates");
    std::fs::write(
      root.join(MANIFEST),
      format!(
        "# tool: intent\n# version: 9.9.9\n# source_commit: {}\n# managed_by: {managed_by}\n",
        "a".repeat(40)
      ),
    )
    .expect("manifest");
    for b in switch::LINKS {
      script(&root.join("bin").join(b), &self.log);
    }
    root
  }

  fn link_into(&self, name: &str, to: &Path) {
    std::fs::create_dir_all(&self.bin).expect("bin");
    symlink(to, self.bin.join(name)).expect("link");
  }

  /// A dev checkout with its pair, and both links of the set pointed at it.
  fn on_dev(&self) -> PathBuf {
    let dev = self.dev("dev", true);
    let pair = dev.join(intentsvcs::switch::DEV_PAIR);
    for name in switch::LINKS {
      self.link_into(name, &pair.join(name));
    }
    dev
  }

  /// A Homebrew prefix with its `brew`, and no intent keg in it.
  fn homebrew(&self) -> PathBuf {
    let prefix = self.base.join(PREFIX);
    script(&prefix.join("bin/brew"), &self.log);
    prefix
  }

  /// The intent keg in [`Plant::homebrew`]'s prefix, laid out as the formula
  /// in `brew.lib` lays it out: the tree under `libexec` with its manifest,
  /// the keg's own `bin/intent` link into it, and `opt/intent` linked to the
  /// keg. It is not linked into the prefix's `bin` until [`Plant::brew_link`].
  fn keg(&self) -> PathBuf {
    let keg = self.base.join(PREFIX).join(KEG);
    self.published(&format!("{PREFIX}/{KEG}/libexec"), "brew");
    std::fs::create_dir_all(keg.join("bin")).expect("keg bin");
    symlink("../libexec/bin/intent", keg.join("bin/intent")).expect("keg link");
    std::fs::create_dir_all(self.base.join(PREFIX).join("opt")).expect("opt");
    symlink(
      format!("../{KEG}"),
      self.base.join(PREFIX).join("opt/intent"),
    )
    .expect("opt link");
    keg
  }

  /// `brew link`: the prefix's `bin/intent` linked into the keg.
  fn brew_link(&self) {
    symlink(
      format!("../{KEG}/bin/intent"),
      self.base.join(PREFIX).join("bin/intent"),
    )
    .expect("brew link");
  }
}

/// Where [`Plant::homebrew`] puts its prefix.
const PREFIX: &str = "homebrew";

/// Where [`Plant::keg`] puts the keg inside the prefix.
const KEG: &str = "Cellar/intent/9.9.9";

/// A refusal removed nothing: every link of the set is still there.
fn nothing_was_removed(p: &Plant) {
  for name in switch::LINKS {
    assert!(
      std::fs::symlink_metadata(p.bin.join(name)).is_ok(),
      "{name} was removed by a refusal"
    );
  }
}

/// A PATH stub over `dirs`, in order: every executable `name` in them.
fn path_of(dirs: Vec<PathBuf>) -> impl Fn(&str) -> Result<Vec<PathBuf>, SwitchError> {
  move |name| {
    Ok(
      dirs
        .iter()
        .map(|d| d.join(name))
        .filter(|p| p.is_file())
        .collect(),
    )
  }
}

/// AT-03.1: bare `use` reports the set and changes nothing; no link is brew,
/// and brew carries no resting note.
#[test]
fn no_link_is_brew_and_the_report_writes_nothing() {
  let p = Plant::new();
  let report = switch::read_at(&p.bin, &path_of(vec![])).expect("read");
  assert_eq!(report.serving, Serving::Brew);
  assert!(report.faults.is_empty(), "{:?}", report.faults);
  assert_eq!(
    report.resting_note(),
    None,
    "brew is the resting state, so it says nothing"
  );
  assert!(
    report.links.iter().all(|l| l.state == LinkState::Absent),
    "{:?}",
    report.links
  );
  assert!(!p.bin.exists(), "a bare report created the link directory");
}

/// AT-03.1: `use dev` from inside the checkout points both links at its
/// release pair, and bare `use` then reports dev with the resting note.
#[test]
fn use_dev_points_both_links_at_the_checkouts_pair() {
  let p = Plant::new();
  let root = p.dev("dev", true);
  let cwd = root.join(intentsvcs::install::MARKER);
  let lookup = path_of(vec![p.bin.clone()]);
  let pointed = switch::point_at(Target::Dev, &p.bin, &cwd, None, None, &lookup).expect("use dev");
  let pair = root.join(intentsvcs::switch::DEV_PAIR);
  for name in switch::LINKS {
    assert_eq!(
      std::fs::read_link(p.bin.join(name)).expect("a link"),
      pair.join(name),
      "{name} does not point at the checkout's pair"
    );
  }
  assert_eq!(pointed.root, root);
  assert_eq!(pointed.restart_with, p.bin.join("intent"));
  let report = switch::read_at(&p.bin, &lookup).expect("read");
  assert_eq!(
    report.serving,
    Serving::Tree {
      tree: Tree::Dev,
      root: root.clone()
    }
  );
  assert_eq!(report.resting_note(), Some(RESTING));
  assert!(report.faults.is_empty(), "{:?}", report.faults);
}

/// AT-03.1: `use dev` refuses a checkout with no pair, naming the build, and a
/// place with no checkout, writing nothing either time.
#[test]
fn use_dev_refuses_a_tree_that_is_not_there() {
  let p = Plant::new();
  let root = p.dev("bare", false);
  let lookup = path_of(vec![]);
  let e = switch::point_at(Target::Dev, &p.bin, &root, None, None, &lookup).expect_err("no pair");
  assert!(matches!(e, SwitchError::NoDevPair { .. }), "{e}");
  assert!(
    e.remedy().contains("bin/devbin build all"),
    "{}",
    e.remedy()
  );
  let e =
    switch::point_at(Target::Dev, &p.bin, &p.base, None, None, &lookup).expect_err("no checkout");
  assert!(matches!(e, SwitchError::NoDevTree { .. }), "{e}");
  assert!(!p.bin.exists(), "a refusal wrote a link");
}

/// AT-03.1: `use opt` points both links at the opt tree's pair.
#[test]
fn use_opt_points_both_links_at_the_opt_tree() {
  let p = Plant::new();
  let opt = p.published("opt", "intent");
  let lookup = path_of(vec![p.bin.clone()]);
  switch::point_at(Target::Opt, &p.bin, &p.base, None, Some(&opt), &lookup).expect("use opt");
  for name in switch::LINKS {
    assert_eq!(
      std::fs::read_link(p.bin.join(name)).expect("a link"),
      opt.join("bin").join(name)
    );
  }
  let report = switch::read_at(&p.bin, &lookup).expect("read");
  assert_eq!(
    report.serving,
    Serving::Tree {
      tree: Tree::Opt,
      root: opt
    }
  );
  assert_eq!(report.resting_note(), Some(RESTING));
}

/// AT-03.5: `use opt` refuses a prefix with no manifest by name, and names
/// `intent install --prefix <dir>`; with no prefix at all it refuses too.
#[test]
fn use_opt_refuses_a_prefix_with_no_manifest() {
  let p = Plant::new();
  let bare = p.base.join("not-published");
  std::fs::create_dir_all(bare.join("bin")).expect("dir");
  let lookup = path_of(vec![]);
  let e = switch::point_at(Target::Opt, &p.bin, &p.base, None, Some(&bare), &lookup)
    .expect_err("no manifest");
  assert!(matches!(e, SwitchError::NoManifest { .. }), "{e}");
  assert!(e.to_string().contains(MANIFEST), "{e}");
  assert!(
    e.remedy().contains("intent install --prefix <dir>"),
    "{}",
    e.remedy()
  );
  let e =
    switch::point_at(Target::Opt, &p.bin, &p.base, None, None, &lookup).expect_err("no prefix");
  assert!(matches!(e, SwitchError::NoPrefix), "{e}");
  assert!(!p.bin.exists(), "a refusal wrote a link");
}

/// AT-03.6: `use opt` refuses a tree whose manifest says `managed_by: brew`,
/// naming brew, and writes nothing.
#[test]
fn use_refuses_to_point_into_a_brew_managed_tree() {
  let p = Plant::new();
  let keg = p.published("keg", "brew");
  let lookup = path_of(vec![]);
  let e = switch::point_at(Target::Opt, &p.bin, &p.base, None, Some(&keg), &lookup)
    .expect_err("brew-managed");
  assert!(matches!(e, SwitchError::BrewManaged { .. }), "{e}");
  assert!(e.to_string().contains("brew"), "{e}");
  assert!(e.remedy().contains("brew"), "{}", e.remedy());
  assert!(!p.bin.exists(), "a refusal wrote a link");
}

/// AT-03.1: `use brew` removes the whole set and nothing else, once a
/// Homebrew intent answers after it.
#[test]
fn use_brew_removes_the_set_and_nothing_else() {
  let p = Plant::new();
  let dev = p.dev("dev", true);
  let keg = p.published("keg", "brew");
  let pair = dev.join(intentsvcs::switch::DEV_PAIR);
  for name in switch::LINKS {
    p.link_into(name, &pair.join(name));
  }
  std::fs::write(p.bin.join("other"), "not intent's").expect("other");
  let lookup = path_of(vec![p.bin.clone(), keg.join("bin")]);
  let pointed =
    switch::point_at(Target::Brew, &p.bin, &p.base, None, None, &lookup).expect("use brew");
  for name in switch::LINKS {
    assert!(
      std::fs::symlink_metadata(p.bin.join(name)).is_err(),
      "{name} is still there"
    );
  }
  assert!(
    p.bin.join("other").is_file(),
    "use brew removed a file not in the set"
  );
  assert_eq!(pointed.restart_with, keg.join("bin/intent"));
  let report = switch::read_at(&p.bin, &lookup).expect("read");
  assert_eq!(report.serving, Serving::Brew);
  assert_eq!(report.resting_note(), None);
}

/// Intent's addition to T5 (vc, 2026-10-25): `use brew` refuses before
/// removing anything when no Homebrew intent would answer afterwards. With no
/// `brew` on PATH, as under a launchd PATH, whether Homebrew's intent is
/// installed or linked cannot be read, so the refusal says that rather than
/// guess (A4, issue 0655).
#[test]
fn use_brew_refuses_when_nothing_brew_would_answer() {
  let p = Plant::new();
  p.on_dev();
  let lookup = path_of(vec![p.bin.clone()]);
  let e =
    switch::point_at(Target::Brew, &p.bin, &p.base, None, None, &lookup).expect_err("no brew");
  assert!(matches!(e, SwitchError::NoBrew { .. }), "{e}");
  let text = e.to_string();
  assert!(text.contains("Homebrew's `brew` is not on PATH"), "{text}");
  assert!(!text.contains("not installed"), "a guess: {text}");
  assert!(
    text.contains("nothing else would answer `intent` on PATH"),
    "{text}"
  );
  assert!(
    e.remedy().contains("put Homebrew's bin on PATH"),
    "{}",
    e.remedy()
  );
  assert!(e.remedy().contains("stay on dev or opt"), "{}", e.remedy());
  nothing_was_removed(&p);
}

/// A4 (issue 0655): with `brew` on PATH and no keg of the formula, the
/// refusal says the formula is not installed, where it looked, and what would
/// answer instead. Its remedy installs the formula and never links it.
#[test]
fn use_brew_names_a_formula_that_is_not_installed() {
  let p = Plant::new();
  p.on_dev();
  let prefix = p.homebrew();
  let opt = p.published("opt", "intent");
  let lookup = path_of(vec![p.bin.clone(), opt.join("bin"), prefix.join("bin")]);
  let e = switch::point_at(Target::Brew, &p.bin, &p.base, None, None, &lookup)
    .expect_err("not installed");
  assert!(matches!(e, SwitchError::NoBrew { .. }), "{e}");
  let text = e.to_string();
  assert!(
    text.contains(&format!(
      "the intent formula is not installed (there is no keg at {})",
      prefix.join("opt/intent").display()
    )),
    "{text}"
  );
  assert!(
    text.contains(&format!(
      "{} (the opt tree at {}) would answer instead",
      opt.join("bin/intent").display(),
      opt.display()
    )),
    "{text}"
  );
  assert!(e.remedy().contains("brew install intent"), "{}", e.remedy());
  assert!(!e.remedy().contains("brew link intent"), "{}", e.remedy());
  assert!(e.remedy().contains("stay on dev or opt"), "{}", e.remedy());
  nothing_was_removed(&p);
}

/// A4 (issue 0655): with the keg installed and not linked, as `brew unlink`
/// leaves it, the refusal names the keg, the link it lacks, and that nothing
/// else would answer. Its remedy links the formula and never installs it.
#[test]
fn use_brew_names_a_keg_that_is_not_linked() {
  let p = Plant::new();
  p.on_dev();
  let prefix = p.homebrew();
  let keg = p.keg();
  let lookup = path_of(vec![p.bin.clone(), prefix.join("bin")]);
  let e =
    switch::point_at(Target::Brew, &p.bin, &p.base, None, None, &lookup).expect_err("not linked");
  assert!(matches!(e, SwitchError::NoBrew { .. }), "{e}");
  let text = e.to_string();
  assert!(
    text.contains(&format!(
      "the intent formula's keg at {} is not linked ({} does not lead into it)",
      keg.display(),
      prefix.join("bin/intent").display()
    )),
    "{text}"
  );
  assert!(
    text.contains("nothing else would answer `intent` on PATH"),
    "{text}"
  );
  assert!(e.remedy().contains("brew link intent"), "{}", e.remedy());
  assert!(
    !e.remedy().contains("brew install intent"),
    "{}",
    e.remedy()
  );
  assert!(e.remedy().contains("stay on dev or opt"), "{}", e.remedy());
  nothing_was_removed(&p);
}

/// A4 (issue 0655): with Homebrew's intent linked behind another copy on
/// PATH, the refusal names that copy with its tree, and Homebrew's behind it.
/// Its remedy is the PATH, since installing or linking would change nothing.
#[test]
fn use_brew_names_the_copy_that_comes_first_on_path() {
  let p = Plant::new();
  p.on_dev();
  let prefix = p.homebrew();
  p.keg();
  p.brew_link();
  let opt = p.published("opt", "intent");
  let lookup = path_of(vec![p.bin.clone(), opt.join("bin"), prefix.join("bin")]);
  let e = switch::point_at(Target::Brew, &p.bin, &p.base, None, None, &lookup)
    .expect_err("another copy first");
  assert!(matches!(e, SwitchError::NoBrew { .. }), "{e}");
  let text = e.to_string();
  assert!(
    text.contains(&format!(
      "another copy comes first on PATH: {} (the opt tree at {}), ahead of Homebrew's {}",
      opt.join("bin/intent").display(),
      opt.display(),
      prefix.join("bin/intent").display()
    )),
    "{text}"
  );
  assert!(e.remedy().contains("off PATH"), "{}", e.remedy());
  assert!(
    !e.remedy().contains("brew install intent"),
    "{}",
    e.remedy()
  );
  assert!(!e.remedy().contains("brew link intent"), "{}", e.remedy());
  assert!(e.remedy().contains("stay on dev or opt"), "{}", e.remedy());
  nothing_was_removed(&p);
}

/// A4 (issue 0655): the refusal names each link it would have removed with
/// the tree that link serves, so a set split across trees names both.
#[test]
fn use_brew_names_each_link_it_would_have_removed_with_its_tree() {
  let p = Plant::new();
  let dev = p.dev("dev", true);
  let opt = p.published("opt", "intent");
  p.link_into(
    "intent",
    &dev.join(intentsvcs::switch::DEV_PAIR).join("intent"),
  );
  p.link_into("intentd", &opt.join("bin/intentd"));
  let lookup = path_of(vec![p.bin.clone()]);
  let e =
    switch::point_at(Target::Brew, &p.bin, &p.base, None, None, &lookup).expect_err("no brew");
  assert!(matches!(e, SwitchError::NoBrew { .. }), "{e}");
  let text = e.to_string();
  for (link, tree, root) in [("intent", "dev", &dev), ("intentd", "opt", &opt)] {
    assert!(
      text.contains(&format!(
        "{} serves the {tree} tree at {}",
        p.bin.join(link).display(),
        root.display()
      )),
      "{text}"
    );
  }
  nothing_was_removed(&p);
}

/// A file in the set that is not Intent's link is never replaced.
#[test]
fn a_link_that_is_not_ours_is_left_and_refused() {
  let p = Plant::new();
  let root = p.dev("dev", true);
  std::fs::create_dir_all(&p.bin).expect("bin");
  std::fs::write(p.bin.join("intent"), "someone else's").expect("file");
  let lookup = path_of(vec![p.bin.clone()]);
  let e = switch::point_at(Target::Dev, &p.bin, &root, None, None, &lookup).expect_err("not ours");
  assert!(matches!(e, SwitchError::NotOurs { .. }), "{e}");
  assert_eq!(
    std::fs::read_to_string(p.bin.join("intent")).expect("still there"),
    "someone else's"
  );
  assert!(std::fs::symlink_metadata(p.bin.join("intentd")).is_err());
}

/// AT-03.2: a link that is not the first hit on PATH is named with what
/// shadows it, and doctor fails on it.
#[test]
fn a_shadowed_link_is_named_with_what_shadows_it() {
  let p = Plant::new();
  let dev = p.dev("dev", true);
  let keg = p.published("keg", "brew");
  let pair = dev.join(intentsvcs::switch::DEV_PAIR);
  for name in switch::LINKS {
    p.link_into(name, &pair.join(name));
  }
  let lookup = path_of(vec![keg.join("bin"), p.bin.clone()]);
  let report = switch::read_at(&p.bin, &lookup).expect("read");
  assert!(
    report.faults.iter().any(|f| matches!(
      f,
      Fault::Shadowed { link, by: Some(by) } if link == &p.bin.join("intent") && by == &keg.join("bin/intent")
    )),
    "{:?}",
    report.faults
  );
  let findings = switch::findings(&report);
  assert!(
    findings
      .iter()
      .any(|f| f.class == FindingClass::InstallLinkShadowed && f.detail.contains("brew")),
    "the shadowing brew binary is not named as brew's: {findings:?}"
  );
  // vc's ruling (2026-10-25): reported, never counted, so the gate does not
  // refuse a commit for the PATH of the process running the check.
  assert!(!FindingClass::InstallLinkShadowed.is_actionable());
  assert!(!FindingClass::InstallLinkSplit.is_actionable());
}

/// AT-03.2: the comparison is of resolved directories, so a PATH entry that
/// is a link to the link directory does not shadow it.
#[test]
fn the_shadow_check_compares_resolved_directories() {
  let p = Plant::new();
  let dev = p.dev("dev", true);
  let pair = dev.join(intentsvcs::switch::DEV_PAIR);
  for name in switch::LINKS {
    p.link_into(name, &pair.join(name));
  }
  let alias = p.base.join("alias-bin");
  symlink(&p.bin, &alias).expect("alias");
  let report = switch::read_at(&p.bin, &path_of(vec![alias])).expect("read");
  assert!(report.faults.is_empty(), "{:?}", report.faults);
}

/// AT-03.2: a set split across trees fails, naming how each link stands.
#[test]
fn a_split_set_fails_naming_each_link() {
  let p = Plant::new();
  let dev = p.dev("dev", true);
  let opt = p.published("opt", "intent");
  p.link_into(
    "intent",
    &dev.join(intentsvcs::switch::DEV_PAIR).join("intent"),
  );
  p.link_into("intentd", &opt.join("bin/intentd"));
  let report = switch::read_at(&p.bin, &path_of(vec![p.bin.clone()])).expect("read");
  assert_eq!(report.serving, Serving::Split);
  let split = report
    .faults
    .iter()
    .find_map(|f| match f {
      Fault::Split { detail } => Some(detail.clone()),
      _ => None,
    })
    .expect("a split fault");
  assert!(
    split.contains("dev tree") && split.contains("opt tree"),
    "{split}"
  );
  assert!(
    switch::findings(&report)
      .iter()
      .any(|f| f.class == FindingClass::InstallLinkSplit)
  );
}

/// AT-03.3: the restart runs the NEW link's `intent daemon restart` by the
/// link's own path, then prints that binary's line.
#[test]
fn the_restart_runs_the_new_link_by_its_own_path() {
  let p = Plant::new();
  let root = p.dev("dev", true);
  let lookup = path_of(vec![p.bin.clone()]);
  let pointed = switch::point_at(Target::Dev, &p.bin, &root, None, None, &lookup).expect("use dev");
  let restarted = switch::restart_through(&pointed.restart_with).expect("restart");
  assert!(restarted.ran);
  assert_eq!(restarted.code, Some(0));
  assert_eq!(restarted.version, "intent 9.9.9 (planted)");
  let log = std::fs::read_to_string(&p.log).expect("the pair logged its calls");
  assert!(
    log
      .lines()
      .any(|l| l == format!("{} daemon restart", p.bin.join("intent").display())),
    "the restart did not run the new link by its own path:\n{log}"
  );
}

/// I379750f: where the new link says that no daemon runs, the switch starts
/// none. It asks `daemon status` by the link's own path, and never runs
/// `daemon restart`.
#[test]
fn the_restart_starts_no_daemon_where_none_runs() {
  let p = Plant::new();
  let root = p.dev("dev", true);
  script_answering(
    &root.join(switch::DEV_PAIR).join("intent"),
    &p.log,
    "absent",
  );
  let lookup = path_of(vec![p.bin.clone()]);
  let pointed = switch::point_at(Target::Dev, &p.bin, &root, None, None, &lookup).expect("use dev");
  let restarted = switch::restart_through(&pointed.restart_with).expect("restart");
  assert!(!restarted.ran);
  assert_eq!(restarted.code, None);
  assert_eq!(restarted.version, "intent 9.9.9 (planted)");
  let log = std::fs::read_to_string(&p.log).expect("the pair logged its calls");
  let link = p.bin.join("intent");
  assert!(
    log
      .lines()
      .any(|l| l == format!("{} daemon status --format json", link.display())),
    "the switch did not ask the new link for the daemon's state:\n{log}"
  );
  assert!(
    !log.lines().any(|l| l.ends_with(" daemon restart")),
    "the switch restarted a daemon where none ran:\n{log}"
  );
}

/// I15f72d5: where no daemon runs on an enrolled Mac, the switch rewrites the
/// LaunchAgent to name the `intentd` beside the new link, and the plist keeps
/// the `CLAUDE_CONFIG_DIR` it carries.
#[test]
fn an_enrolled_launch_agent_follows_the_switch_where_no_daemon_runs() {
  let p = Plant::new();
  let root = p.dev("dev", true);
  let lookup = path_of(vec![p.bin.clone()]);
  let pointed = switch::point_at(Target::Dev, &p.bin, &root, None, None, &lookup).expect("use dev");
  let dirs = Dirs::at_home(&p.base.join("home"));
  let old = p.base.join("old/intentd");
  let plist =
    launchagent::write_plist(&dirs, &old, Some("/planted/claude")).expect("the old tree's plist");
  let repointed =
    switch::repoint_enrolment_at(&dirs, "macos", &pointed.restart_with, None).expect("repoint");
  let daemon = p.bin.join("intentd");
  assert_eq!(
    repointed,
    Some(Repointed {
      plist: plist.clone(),
      daemon: daemon.clone(),
    })
  );
  let body = std::fs::read_to_string(&plist).expect("the plist");
  assert!(
    body.contains(&format!("<string>{}</string>", daemon.display())),
    "the plist does not name the new link's intentd:\n{body}"
  );
  assert!(
    !body.contains(&old.display().to_string()),
    "the plist still names the old tree:\n{body}"
  );
  assert_eq!(
    launchagent::carried_claude_config_dir(&dirs).as_deref(),
    Some("/planted/claude")
  );
}

/// I15f72d5: a machine with no LaunchAgent is not enrolled, so the switch
/// writes none.
#[test]
fn the_switch_writes_no_launch_agent_where_none_was() {
  let p = Plant::new();
  let root = p.dev("dev", true);
  let lookup = path_of(vec![p.bin.clone()]);
  let pointed = switch::point_at(Target::Dev, &p.bin, &root, None, None, &lookup).expect("use dev");
  let dirs = Dirs::at_home(&p.base.join("home"));
  let repointed = switch::repoint_enrolment_at(
    &dirs,
    "macos",
    &pointed.restart_with,
    Some("/planted/claude"),
  )
  .expect("repoint");
  assert_eq!(repointed, None);
  assert!(
    !launchagent::is_enrolled(&dirs),
    "the switch enrolled a machine that was not enrolled"
  );
}

/// I15f72d5: where no `intentd` is beside the new first hit, the switch
/// refuses, and the LaunchAgent stays as it was.
#[test]
fn a_tree_with_no_intentd_leaves_the_launch_agent_as_it_was() {
  let p = Plant::new();
  let lone = p.base.join("lone/bin/intent");
  script(&lone, &p.log);
  let dirs = Dirs::at_home(&p.base.join("home"));
  let plist = launchagent::write_plist(&dirs, &p.base.join("old/intentd"), None)
    .expect("the old tree's plist");
  let before = std::fs::read_to_string(&plist).expect("the plist");
  let refused = switch::repoint_enrolment_at(&dirs, "macos", &lone, None)
    .expect_err("no intentd is beside the new intent");
  assert_eq!(
    refused.to_string(),
    format!(
      "no intentd is beside {}, so the LaunchAgent at {} is left as it was",
      lone.display(),
      plist.display()
    )
  );
  let remedy = refused.remedy();
  assert!(remedy.contains("`brew reinstall intent`"), "{remedy}");
  assert!(
    remedy.contains("`intent daemon stop --at-login`"),
    "{remedy}"
  );
  assert_eq!(std::fs::read_to_string(&plist).expect("the plist"), before);
}
