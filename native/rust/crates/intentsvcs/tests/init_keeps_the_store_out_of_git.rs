//! Issue 0323: **`intent init` keeps the store out of git from the first
//! commit.** A fresh project had no `.gitignore` rule for `intent/.cache/`, so
//! `git add .` staged `intent.db`, which D34 says never enters history. The
//! migration converged the rule and init did not, so a project BORN on v3 was
//! the one shape that never got it.
//!
//! The rules come from the one converger both doors call, so this asserts the
//! same path rules `migrate_v2_project.rs` asserts after a migration --
//! and then asks GIT, because the property is that git ignores the store, and a
//! line in a file is only evidence of that until something asks.

use std::process::Command;

#[test]
fn a_fresh_init_ignores_the_store_by_path_as_a_migration_does() {
  let fresh = tempfile::tempdir().expect("tempdir");
  let root = fresh.path();
  intentsvcs::init::init(root, "Probe", "dc", "3.0.0").expect("init");

  let ignored = std::fs::read_to_string(root.join(".gitignore"))
    .expect("init wrote no .gitignore, so the store is staged by the first `git add .`");
  for rule in ["intent/.cache/", "intent/.backup/"] {
    assert!(
      ignored.lines().any(|l| l.trim() == rule),
      "a fresh init does not ignore `{rule}`: {ignored:?}"
    );
  }
  // ST0078 P1 reverses D53: the event log travels as committed files under
  // `.canon/events/`, so its old single-file form is no longer ignored.
  assert!(
    !ignored.lines().any(|l| l.trim() == "intent/events.jsonl"),
    "a fresh init still ignores the retired `intent/events.jsonl` rule: {ignored:?}"
  );
  assert!(
    !ignored.contains("*.db"),
    "the rule is a PATH rule, as the migration's is -- `*.db` would swallow a database the \
     operator wants tracked: {ignored:?}"
  );

  // Git's own answer, on the file the defect staged.
  let git = |args: &[&str]| {
    Command::new("git")
      .args(args)
      .current_dir(root)
      .output()
      .expect("run git")
  };
  assert!(git(&["init", "-q"]).status.success(), "git init");
  std::fs::create_dir_all(root.join("intent/.cache")).expect("mkdir");
  std::fs::write(root.join("intent/.cache/intent.db"), b"a store").expect("write");
  assert!(
    git(&["check-ignore", "-q", "intent/.cache/intent.db"])
      .status
      .success(),
    "git does not ignore intent/.cache/intent.db in a freshly initialised project"
  );
}

/// Issue I61ca708: Finder writes a `.DS_Store` into each directory that a
/// window shows, and the corpus honours only the project's committed ignore
/// rules, so in a project whose `.gitignore` lacked the rule, doctor read the
/// file as residue and the gate refused every commit. Init converges the rule
/// through the one converger that an upgrade also calls, so git ignores the
/// file at each depth under the intent directory, and the scan that doctor
/// reads lists none of them.
#[test]
fn a_fresh_init_ignores_finders_files_at_each_depth_under_the_intent_directory() {
  // Not valid UTF-8, as a real `.DS_Store` is, so a scan that read one would
  // report it.
  const FINDER: &[u8] = b"\xff\xfe\x00Bud1\xff\xfe";
  let fresh = tempfile::tempdir().expect("tempdir");
  let root = fresh.path();
  intentsvcs::init::init(root, "Probe", "dc", "3.0.0").expect("init");
  let git = |args: &[&str]| {
    Command::new("git")
      .args(args)
      .current_dir(root)
      .output()
      .expect("run git")
  };
  assert!(git(&["init", "-q"]).status.success(), "git init");

  for dir in ["intent", "intent/.canon", "intent/whiteboard/cc"] {
    std::fs::create_dir_all(root.join(dir)).expect("mkdir");
    let file = format!("{dir}/.DS_Store");
    std::fs::write(root.join(&file), FINDER).expect("write");
    assert!(
      git(&["check-ignore", "-q", file.as_str()]).status.success(),
      "git does not ignore {file} in a freshly initialised project"
    );
  }
  let read: Vec<String> = intentsvcs::sync::scan(root, &[])
    .expect("the scan doctor reads")
    .into_iter()
    .map(|entry| entry.path)
    .filter(|path| path.ends_with(".DS_Store"))
    .collect();
  assert!(
    read.is_empty(),
    "the scan doctor reads still lists Finder's files: {read:?}"
  );
}
