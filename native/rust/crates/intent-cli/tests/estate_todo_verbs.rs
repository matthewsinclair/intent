//! STae4f787 ic-2: `intent estate todo` has the verbs of `intent todo` over
//! every registered project. `list`, the default, writes nothing; `done`
//! prints the command to run in the record's own project and writes nothing
//! (hv decision 124); `update` is the Desk's alone; and `notdone` and `toggle`
//! refuse, naming the reopen route in that project.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

struct Estate {
  _dir: tempfile::TempDir,
  home: PathBuf,
  alpha: PathBuf,
  /// A thread in `alpha`, started, so the view has DOING work.
  thread: String,
}

fn run(home: &Path, cwd: &Path, args: &[&str]) -> (String, String, i32) {
  let out = crate::common::intent()
    .args(args)
    .env("HOME", home)
    .env_remove("XDG_CONFIG_HOME")
    .env_remove("XDG_STATE_HOME")
    .env_remove("CLAUDE_CODE_SESSION_ID")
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

/// One registered project, `alpha`, with one started thread.
fn estate() -> Estate {
  let dir = tempfile::tempdir().expect("tempdir");
  let base = std::fs::canonicalize(dir.path()).expect("canonical tempdir");
  let home = base.join("home");
  let alpha = base.join("alpha");
  std::fs::create_dir_all(&home).expect("home");
  std::fs::create_dir_all(&alpha).expect("project dir");
  let (_, err, code) = run(&home, &alpha, &["init", "alpha"]);
  assert_eq!(code, 0, "fixture init failed: {err}");
  let thread = crate::common::created(&run(&home, &alpha, &["st", "new", "Estate work"]).0);
  let (_, err, code) = run(&home, &alpha, &["st", "start", thread.as_str()]);
  assert_eq!(code, 0, "fixture start failed: {err}");
  let config = home.join(".config/intent");
  std::fs::create_dir_all(&config).expect("config dir");
  std::fs::write(
    config.join("projects.json"),
    serde_json::json!({ "schema": 1, "projects": [{ "root": alpha.display().to_string() }] })
      .to_string(),
  )
  .expect("write the registry");
  Estate {
    _dir: dir,
    home,
    alpha,
    thread,
  }
}

/// Every file under `root` but the store's cache, by path relative to it,
/// with its bytes, for "nothing moved".
fn files(root: &Path) -> BTreeMap<String, Vec<u8>> {
  fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
    for entry in std::fs::read_dir(dir).expect("read the dir") {
      let path = entry.expect("an entry").path();
      if path.is_dir() {
        walk(root, &path, out);
      } else {
        let rel = path
          .strip_prefix(root)
          .expect("under the root")
          .to_string_lossy()
          .into_owned();
        out.insert(rel, std::fs::read(&path).expect("read the file"));
      }
    }
  }
  let mut out = BTreeMap::new();
  walk(root, root, &mut out);
  out.retain(|path, _| !path.starts_with("intent/.cache/"));
  out
}

// STae4f787 AT-2a5dbcb7.1: the arm below.
#[test]
fn list_shows_a_registered_projects_work_and_writes_nothing() {
  let e = estate();
  let before = files(&e.alpha);

  let (out, err, code) = run(&e.home, &e.home, &["estate", "todo", "--format", "json"]);
  assert_eq!(code, 0, "{err}");
  let view: serde_json::Value = serde_json::from_str(&out).expect("the view is JSON");
  assert_eq!(view["schema"], "intent/estate-todo@1", "{view}");
  let project = &view["projects"][0];
  assert_eq!(project["root"], e.alpha.display().to_string(), "{view}");
  assert!(
    project["doing"]
      .as_array()
      .is_some_and(|doing| doing.iter().any(|item| item["id"] == e.thread.as_str())),
    "the started thread is DOING work: {view}"
  );

  let (out, err, code) = run(&e.home, &e.home, &["estate", "todo"]);
  assert_eq!(code, 0, "{err}");
  assert!(
    out.contains("Estate work"),
    "the text view names the thread: {out}"
  );

  assert_eq!(
    files(&e.alpha),
    before,
    "a list writes nothing in the project"
  );
  assert!(
    !e.home.join(".local/state/intent/estate/todo.json").exists(),
    "a list writes no view file"
  );
}

// STae4f787 AT-2a5dbcb7.4: the arm below.
#[test]
fn done_prints_the_command_to_run_in_that_project_and_writes_nothing() {
  let e = estate();
  let before = files(&e.alpha);
  let spec = format!("alpha:{}", e.thread);

  let (out, err, code) = run(&e.home, &e.home, &["estate", "todo", "done", spec.as_str()]);
  assert_eq!(code, 0, "{err}");
  // The command names the thread by its shown id, as every remedy does.
  let shown = crate::common::shown(&e.thread);
  assert!(
    out.contains("next: `cd ") && out.contains(&format!("intent todo done {shown}")),
    "done names the command that closes the thread in its own project: {out}"
  );
  assert_eq!(
    files(&e.alpha),
    before,
    "done writes nothing (hv decision 124)"
  );
}

// STae4f787 AT-2a5dbcb7.3: the arm below.
#[test]
fn update_outside_a_session_that_holds_the_desk_is_refused_and_writes_nothing() {
  let e = estate();
  let (_, err, code) = run(&e.home, &e.home, &["estate", "todo", "update"]);
  assert_eq!(code, 1, "update is the Desk's alone: {err}");
  assert!(
    err.contains("remedy:"),
    "the refusal says what to do: {err}"
  );
  assert!(
    !e.home.join(".local/state/intent/estate/todo.json").exists(),
    "a refused update writes no view file"
  );
}

// STae4f787 AT-2a5dbcb7.5: the arm below.
#[test]
fn notdone_and_toggle_refuse_and_name_the_reopen_route_in_that_project() {
  let e = estate();
  let spec = format!("alpha:{}", e.thread);
  let shown = crate::common::shown(&e.thread);
  for verb in ["notdone", "toggle"] {
    let (_, err, code) = run(&e.home, &e.home, &["estate", "todo", verb, spec.as_str()]);
    assert_eq!(code, 1, "`estate todo {verb}` refuses: {err}");
    assert!(
      err.contains("reopens finished work")
        && err.contains(&format!("intent st reopen {shown}"))
        && err.contains(&e.alpha.display().to_string()),
      "`estate todo {verb}` names the reopen route and the project's root: {err}"
    );
  }
}
