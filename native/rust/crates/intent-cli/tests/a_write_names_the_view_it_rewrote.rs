//! **A PROJECTION THAT OVERWRITES A FILE SAYS WHICH FILE** (batch 4, hv's
//! silent-deletion gate, 2026-09-12).
//!
//! An entity verb renders the views of the records it changed, and each index
//! view it changed (issue I6a03b0f): `WriteSet` skips a path whose bytes already
//! match. **So a file it overwrites that does not hold what the store last put
//! there is one somebody edited by hand.** Before the note, the verb's whole
//! output was `ok: <id> <moved>`, naming nothing.
//!
//! **THIS IS NOT A REFUSAL AND MUST NOT BECOME ONE.** A generated view has one
//! writer and the store is the SSOT (D01, reversed 2026-08-15), so rewriting it
//! is the correct act; what was missing is the record of it. The note is what
//! makes the act visible, and it goes to stderr with the other notes because
//! INV-01 governs the `ok:` result line on stdout.
//!
//! **THE CONTROL IS THE FIRST ASSERTION, NOT A COMMENT.** This file tests an
//! ANNOUNCEMENT, so it is worthless unless the thing being announced really
//! happened: each case asserts the hand-edited bytes are gone before it asks
//! whether the verb said so. A run where the overwrite did not occur would
//! otherwise pass by printing nothing, which is the vacuous green this estate
//! keeps re-finding.

use std::path::Path;

fn run(args: &[&str], cwd: &Path) -> (String, String, i32) {
  let out = crate::common::intent()
    .args(args)
    .current_dir(cwd)
    .stdin(testkit::lifeline_for(args))
    .output()
    .expect("run the v3 binary");
  (
    String::from_utf8_lossy(&out.stdout).into_owned(),
    String::from_utf8_lossy(&out.stderr).into_owned(),
    out.status.code().unwrap_or(-1),
  )
}

/// **Built by the binary, never by hand**, for the reason
/// `cli_write_moves_only_what_changed.rs` states: a hand-written estate says
/// nothing about what the tool produces.
///
/// TWO threads, because what a write leaves alone is half of what it says: on a
/// one-thread estate every view is the subject's own.
///
/// It answers the project, the id of the thread that moves and the id of the
/// thread beside it, each as its mint printed it.
fn estate() -> (tempfile::TempDir, String, String) {
  let dir = tempfile::tempdir().expect("tempdir");
  let root = dir.path();
  let (_, err, code) = run(&["init", "rewrote-fixture"], root);
  assert_eq!(code, 0, "fixture init failed: {err}");
  let mint = |title: &str| {
    let (out, err, code) = run(&["st", "new", title], root);
    assert_eq!(code, 0, "fixture st new failed: {err}");
    crate::common::created(&out)
  };
  let moves = mint("The thread that moves");
  let beside = mint("The thread beside it");
  // `st new` writes the STORE; the tree is realised lazily, so the views this
  // case is about do not exist until something asks for them.
  for id in [moves.as_str(), beside.as_str()] {
    let (_, err, code) = run(&["edit", "st", id, "--path"], root);
    assert_eq!(code, 0, "fixture realise failed for {id}: {err}");
  }
  (dir, moves, beside)
}

/// Type a line at the end of the cover at `path`, below the banner, where
/// nothing carries it back into the store, and answer the path as a verb prints
/// it.
fn hand_edit(root: &Path, path: &Path) -> String {
  let text = std::fs::read_to_string(path).expect("read the realised view");
  std::fs::write(path, format!("{text}\n{TYPED}\n")).expect("hand-edit the view");
  intentsvcs::project::Project::open(root)
    .expect("the project opens")
    .relative(path)
}

const TYPED: &str = "A LINE SOMEBODY TYPED";

#[test]
fn a_mutation_names_the_hand_edit_it_overwrote() {
  let (dir, moves, beside) = estate();
  let root = dir.path();
  let own = crate::common::info_view(root, &moves);
  let others = crate::common::info_view(root, &beside);
  let own_named = hand_edit(root, &own);
  let others_named = hand_edit(root, &others);

  let (out, err, code) = run(&["st", "start", moves.as_str()], root);
  assert_eq!(code, 0, "the mutation itself failed: {err}");

  // THE CONTROL. If the hand-edited line survived, no overwrite happened and
  // everything below would be asking whether the verb announced a non-act.
  let after = std::fs::read_to_string(&own).expect("read the view back");
  assert!(
    !after.contains(TYPED),
    "the hand edit survived, so this run never exercised an overwrite and the \
     assertions below would pass for free"
  );

  assert!(
    err.contains(own_named.as_str()),
    "the verb overwrote {own_named} and did not name it. stdout: {out:?} stderr: {err:?}"
  );
  assert!(
    err.contains("were not the store's render"),
    "the overwrite is not reported through the notes channel. stderr: {err:?}"
  );
  // Issue I6a03b0f: a hand edit in another thread's view was overwritten and
  // named here too, and it is not this verb's to overwrite.
  let kept = std::fs::read_to_string(&others).expect("read the other view back");
  assert!(
    kept.contains(TYPED),
    "the verb rewrote {others_named}, a view of a thread it was not asked about"
  );
  // **THE DISCRIMINATION IS THE POINT.** The estate views held exactly what the
  // store last rendered, so nobody's work went under with them, and naming one
  // would be a receipt on every mutation: one finding printed so many times
  // that the reader skips the line that matters.
  assert!(
    !err.contains(others_named.as_str())
      && !err.contains("intent/todo.md")
      && !err.contains("steel_threads.md"),
    "the note named a view that holds nobody's lost work: {err:?}"
  );
  assert!(
    out.contains(&format!("ok: {moves} started")),
    "the result line moved or changed shape: {out:?}"
  );
}

/// **SILENT WHERE NOBODY'S WORK WENT UNDER, which is the ordinary case.** A
/// second `st start` moves nothing and writes nothing, and even a first one
/// over an estate that holds exactly what the store rendered has overwritten
/// nothing anybody typed. A note printed anyway is a warning about a loss that
/// did not happen, which is how an operator learns to skim the ones that did.
#[test]
fn a_mutation_that_rewrites_nothing_names_nothing() {
  let (dir, moves, _) = estate();
  let root = dir.path();
  for run_of in ["first", "repeat"] {
    let (_, err, code) = run(&["st", "start", moves.as_str()], root);
    assert_eq!(code, 0, "the {run_of} start failed: {err}");
    assert!(
      !err.contains("were not the store's render"),
      "the {run_of} start overwrote nobody's work and still warned about it: {err:?}"
    );
  }
}

/// **A VIEW AN OLDER INTENT RENDERED IS NOT A HAND EDIT.** Its footer names the
/// version that wrote it and nothing else differs, so rewriting it overwrites
/// nobody's work and says nothing.
#[test]
fn a_view_rendered_by_an_older_intent_is_rewritten_without_a_warning() {
  // Issue 0385: the first write after an upgrade warned for every view whose only difference was the footer's version.
  let (dir, moves, _) = estate();
  let root = dir.path();
  let path = crate::common::info_view(root, &moves);
  let rendered = std::fs::read_to_string(&path).expect("read the realised view");
  let marker = "_Generated by Intent v";
  let banner = |text: &str| -> String {
    let at = text.rfind(marker).expect("the view carries a banner");
    text[at..].to_string()
  };
  let at = rendered.rfind(marker).expect("the view carries a banner") + marker.len();
  let end = at
    + rendered[at..]
      .find(' ')
      .expect("the version ends at a space");
  std::fs::write(
    &path,
    format!("{}0.0.1{}", &rendered[..at], &rendered[end..]),
  )
  .expect("an older footer");

  let (_, err, code) = run(&["st", "start", moves.as_str()], root);
  assert_eq!(code, 0, "the mutation itself failed: {err}");
  assert_eq!(
    banner(&std::fs::read_to_string(&path).expect("read the view back")),
    banner(&rendered),
    "the control: the older footer was rewritten to this binary's render"
  );
  assert!(
    !err.contains("were not the store's render"),
    "a footer-only difference was reported as a lost hand edit: {err:?}"
  );
}

#[cfg(unix)]
fn read_only(path: &Path) -> u32 {
  use std::os::unix::fs::PermissionsExt;
  let mode = std::fs::metadata(path)
    .expect("the directory exists")
    .permissions()
    .mode();
  std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o555)).expect("read-only");
  mode
}

#[cfg(unix)]
fn restore(path: &Path, mode: u32) {
  use std::os::unix::fs::PermissionsExt;
  std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).expect("restore");
}

/// **A BOARD WRITE THAT LANDS SAYS SO, EVEN WHEN ITS VIEW CANNOT BE WRITTEN.**
/// The store holds the row, so the exit code says the write happened and the
/// failed step is a warning.
#[cfg(unix)]
#[test]
fn a_board_write_whose_view_cannot_land_exits_zero_and_names_the_step() {
  // Issue 0376: the row committed and the view write's failure came back as the verb's own, so a retry doubled the row.
  let (dir, _, _) = estate();
  let root = dir.path();
  let (_, err, code) = run(
    &[
      "wb",
      "register",
      "cc",
      "--name",
      "Control Claude",
      "--role",
      "control",
    ],
    root,
  );
  assert_eq!(code, 0, "precondition: the node registers: {err}");
  let board = root.join("intent/whiteboard/cc");
  let mode = read_only(&board);
  let (_, err, code) = run(
    &[
      "wb",
      "add",
      "hold",
      "held until the view can land",
      "--node",
      "cc",
    ],
    root,
  );
  restore(&board, mode);
  assert_eq!(code, 0, "the row landed, so the verb exits zero: {err}");
  assert!(
    err.contains("the write landed"),
    "and the step that did not run is named: {err}"
  );
  let (out, err, code) = run(&["wb", "show", "cc"], root);
  assert_eq!(code, 0, "{err}");
  assert!(
    out.contains("held until the view can land"),
    "the store holds the row: {out}"
  );
}

/// **A MUTATION THAT LANDS SAYS SO, EVEN WHEN ITS VIEW CANNOT BE WRITTEN.**
#[cfg(unix)]
#[test]
fn a_mutation_whose_view_cannot_land_exits_zero_and_names_the_step() {
  // Issue 0376: the store committed the edit and the view write's failure came back as the verb's own.
  let (dir, _, _) = estate();
  let root = dir.path();
  let (out, err, code) = run(
    &[
      "issues",
      "add",
      "a title before the edit",
      "--body",
      "the body",
    ],
    root,
  );
  assert_eq!(code, 0, "precondition: the issue files: {err}");
  let issue = crate::common::created(&out);
  let project = intentsvcs::project::Project::open(root).expect("the project opens");
  let issues = project.issues_view_dir();
  assert!(
    project
      .issue_view(intentsvcs::id::IssueId::parse(&issue).expect("a stored issue id"))
      .is_file(),
    "precondition: the issue's view is realised, so the edit has a view to write"
  );
  let mode = read_only(&issues);
  let (_, err, code) = run(
    &[
      "issues",
      "edit",
      issue.as_str(),
      "--title",
      "a title after the edit",
    ],
    root,
  );
  restore(&issues, mode);
  assert_eq!(code, 0, "the edit landed, so the verb exits zero: {err}");
  assert!(
    err.contains("the write landed"),
    "and the step that did not run is named: {err}"
  );
  let (out, err, code) = run(&["issues", "show", issue.as_str()], root);
  assert_eq!(code, 0, "{err}");
  assert!(
    out.contains("a title after the edit"),
    "the store holds the edit: {out}"
  );
}
