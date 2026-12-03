//! Issue If6a6873: **DOCTOR JUDGES A HALF OF A PAIR BY ITS BYTES, AND STAT DATA
//! IS NOT BYTES.** While git makes a commit, doctor refuses one that stages one
//! half of a pair whose other half is edited (issue I841398a). It asked
//! `git diff-files`, which reads the index's stat data and no content. An index
//! that `git read-tree` made holds no stat data until something refreshes it,
//! so a guard that posed a commit in one was refused for a `board.json` equal
//! to HEAD. `git diff-files` also spells each path from the repository's top
//! level, so in a project that is a subdirectory of its repository doctor
//! refused nothing.
//!
//! The arms drive the binary, because the index is named by the CHILD's
//! environment: a library arm would have to set the test process's own, which
//! every parallel test shares. The arms on `sync::uncommitted` itself are in
//! `intentsvcs/tests/sync_reports_uncommitted_attachment.rs`.

use std::path::PathBuf;

use crate::common::{git_commit_all, git_init, ok};
use intentsvcs::project::{Project, relative};

/// A committed project whose one board is `cc`'s, and a second index that
/// `git read-tree HEAD` made and nothing refreshed, with the board's view staged
/// in it and nothing else: the pose of a guard that asks what a commit of one
/// half would get.
struct Posed {
  repo: tempfile::TempDir,
  /// The posed index and the posed view, outside the work tree.
  scratch: tempfile::TempDir,
  root: PathBuf,
  /// The two halves, relative to the project.
  board: String,
  view: String,
}

impl Posed {
  /// The pose, for a project at `place` in its repository. The empty place is
  /// the repository's top level.
  fn at(place: &str) -> Self {
    let repo = tempfile::tempdir().expect("tempdir");
    git_init(repo.path());
    let root = repo.path().join(place);
    std::fs::create_dir_all(&root).expect("the project's directory");
    ok(&root, &["init", "halves"]);
    ok(
      &root,
      &[
        "wb", "register", "cc", "--name", "Control", "--role", "control",
      ],
    );
    git_commit_all(repo.path());
    let project = Project::open(&root).expect("the project opens");
    let posed = Self {
      board: project.relative(&project.board_json("cc")),
      view: project.relative(&project.wb_board_view("cc")),
      scratch: tempfile::tempdir().expect("tempdir"),
      root,
      repo,
    };
    posed.git(&["read-tree", "HEAD"]);
    posed.stage_the_view();
    posed
  }

  fn index(&self) -> PathBuf {
    self.scratch.path().join("posed.index")
  }

  /// git at the repository's top level, reading and writing the posed index:
  /// its stdout, failing the test unless it exits 0.
  fn git(&self, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
      .args(args)
      .current_dir(self.repo.path())
      .env_remove("GIT_DIR")
      .env_remove("GIT_WORK_TREE")
      .env("GIT_INDEX_FILE", self.index())
      .stdin(testkit::lifeline_for(args))
      .output()
      .expect("run git");
    assert!(
      out.status.success(),
      "git {args:?}: {}",
      String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
  }

  /// `rel`, relative to the project, as git spells it from the repository's top
  /// level.
  fn in_repo(&self, rel: &str) -> String {
    relative(self.repo.path(), &self.root.join(rel))
  }

  /// Stage the board's view with one more line. Nothing on disk changes.
  fn stage_the_view(&self) {
    let mut text = std::fs::read_to_string(self.root.join(&self.view)).expect("read the view");
    text.push_str("a posed line\n");
    let posed = self.scratch.path().join("wip.md");
    std::fs::write(&posed, text).expect("write the posed view");
    let blob = self.git(&["hash-object", "-w", &posed.display().to_string()]);
    let entry = format!("100644,{blob},{}", self.in_repo(&self.view));
    self.git(&["update-index", "--cacheinfo", &entry]);
  }

  /// A write that moves both halves on disk, with neither staged.
  fn edit_both_halves_on_disk(&self) {
    ok(
      &self.root,
      &["wb", "add", "doing", "carry the boards", "--node", "cc"],
    );
  }

  /// Doctor's half-staged findings while the posed index is the commit's: the
  /// file each one names, and what it says of it.
  fn half_staged(&self) -> Vec<(String, String)> {
    let args = ["doctor", "--format", "json"];
    let out = crate::common::intent()
      .args(args)
      .current_dir(&self.root)
      .env("GIT_INDEX_FILE", self.index())
      .stdin(testkit::lifeline_for(&args))
      .output()
      .expect("run doctor");
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
      panic!(
        "doctor printed no JSON ({e}):\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
      )
    });
    let said = |value: &serde_json::Value| value.as_str().unwrap_or_default().to_string();
    json["findings"]
      .as_array()
      .expect("doctor lists its findings")
      .iter()
      .filter(|f| f["class"] == "half-staged")
      .map(|f| (said(&f["file"]), said(&f["detail"])))
      .collect()
  }

  /// Fail unless doctor names the board, and only the board, as the edited half.
  fn assert_the_board_is_half_staged(&self) {
    let found = self.half_staged();
    let [(file, detail)] = found.as_slice() else {
      panic!("one half is edited and not staged, and doctor found: {found:?}");
    };
    assert_eq!(file, &self.board);
    assert!(
      detail.contains("edited in the working tree and not staged"),
      "the finding does not say what the half is: {detail}"
    );
  }
}

/// The half that is not staged equals HEAD, so the commit holds the pair whole.
#[test]
fn a_half_equal_to_head_is_not_half_staged_in_an_unrefreshed_index() {
  let posed = Posed::at("");

  // THE POSE IS THE FAULT'S: the view is the one path staged, and the board's
  // stat data is stale, or doctor would have nothing to get wrong.
  assert_eq!(
    posed.git(&["diff", "--cached", "--name-only"]),
    posed.in_repo(&posed.view),
    "the pose stages the view and nothing else"
  );
  assert!(
    posed
      .git(&["diff-files", "--name-only"])
      .lines()
      .any(|path| path == posed.in_repo(&posed.board)),
    "the posed index holds fresh stat data for the board, so this arm poses nothing"
  );

  assert_eq!(
    posed.half_staged(),
    Vec::new(),
    "a board equal to HEAD is reported as the edited half of a pair"
  );
}

/// The control: the same index, and the other half is really edited.
#[test]
fn an_edited_half_is_half_staged_in_an_unrefreshed_index() {
  let posed = Posed::at("");
  posed.edit_both_halves_on_disk();

  posed.assert_the_board_is_half_staged();
}

/// The same refusal for a project that is a subdirectory of its repository.
#[test]
fn an_edited_half_is_half_staged_in_a_project_in_a_subdirectory() {
  let posed = Posed::at("project");
  posed.edit_both_halves_on_disk();

  posed.assert_the_board_is_half_staged();
}
