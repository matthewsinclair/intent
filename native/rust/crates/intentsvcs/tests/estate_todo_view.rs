//! STae4f787, Estate Todo: the estate's todo view, `update` and `done`
//! (work packages 41b299a3, 914d81c9 and b5e5f443).
//!
//! Every project here is made by `intent init` in one folder that the test
//! owns, so the scan for unregistered projects reads that folder alone, and no
//! other test's project can become a row.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use intentsvcs::estate::slots::{self, Caller};
use intentsvcs::estate::todo::{self, DoneError, ProjectState, UpdateError};
use intentsvcs::facade::{Facade, FacadeContext};
use intentsvcs::project::Project;
use intentsvcs::userstate::Dirs;

/// A folder of projects that `intent init` made, and a registry beside them.
struct Estate {
  _dir: tempfile::TempDir,
  base: PathBuf,
  registry: PathBuf,
}

impl Estate {
  fn new() -> Self {
    let dir = tempfile::tempdir().expect("tempdir");
    let base = std::fs::canonicalize(dir.path()).expect("the tempdir resolves");
    let registry = base.join("projects.json");
    Self {
      _dir: dir,
      base,
      registry,
    }
  }

  /// A project that `intent init` made at `<base>/<name>`.
  fn project(&self, name: &str) -> PathBuf {
    let root = self.base.join(name);
    std::fs::create_dir_all(&root).expect("mkdir");
    intentsvcs::init::init(&root, name, "cc", "3.0.0").expect("init");
    root
  }

  /// The registry, listing `roots` in this order.
  fn register(&self, roots: &[&Path]) {
    let projects: Vec<serde_json::Value> = roots
      .iter()
      .map(|root| serde_json::json!({ "root": root.display().to_string() }))
      .collect();
    let doc = serde_json::json!({ "schema": 1, "projects": projects });
    std::fs::write(
      &self.registry,
      serde_json::to_string_pretty(&doc).expect("the registry renders"),
    )
    .expect("write the registry");
  }
}

/// A read-write facade over the project at `root`, as a verb opens one.
fn facade(root: &Path) -> Facade {
  Facade::open(
    Project::open(root).expect("open the project"),
    FacadeContext::for_tests("cc", "", "3.0.0"),
  )
  .expect("open the facade")
}

/// Every file of each project at `roots`, without its store, for "nothing
/// moved".
fn files(roots: &[&Path]) -> BTreeMap<String, Vec<u8>> {
  let mut all = BTreeMap::new();
  for root in roots {
    for (path, bytes) in crate::common::tree(root) {
      if !path.starts_with("intent/.cache/") {
        all.insert(format!("{}/{path}", root.display()), bytes);
      }
    }
  }
  all
}

/// The row whose root is `root`, and what the view holds for it.
fn state_of<'a>(view: &'a todo::EstateTodo, root: &Path) -> Option<&'a ProjectState> {
  let root = root.display().to_string();
  view
    .projects
    .iter()
    .find(|project| project.root == root)
    .map(|project| &project.state)
}

/// AC-41b299a3.1: each registered project in the registry's order, with its
/// DOING and TODO items as `intent todo --json` gives them and its
/// done_count, and nothing written.
// STae4f787 AT-41b299a3.1: the arm below.
#[test]
fn the_view_lists_each_registered_project_in_order_with_its_buckets_and_writes_nothing() {
  let estate = Estate::new();
  let alpha = estate.project("alpha");
  let beta = estate.project("beta");
  {
    let mut f = facade(&alpha);
    let doing = f.st_new("work in hand").expect("a thread");
    f.st_start(&doing).expect("the thread starts");
    f.st_new("work to come").expect("a second thread");
  }
  {
    let mut f = facade(&beta);
    let dropped = f.st_new("work dropped").expect("a thread");
    f.st_cancel(&dropped, "dropped for the test")
      .expect("the thread is cancelled");
  }
  let order = [beta.as_path(), alpha.as_path()];
  estate.register(&order);
  let before = files(&order);

  let view = todo::read(&estate.registry).expect("the view reads");

  assert_eq!(files(&order), before, "reading the view wrote in a project");
  let roots: Vec<String> = view.projects.iter().map(|p| p.root.clone()).collect();
  let registered: Vec<String> = order.iter().map(|r| r.display().to_string()).collect();
  assert_eq!(
    roots, registered,
    "the view does not keep the registry's order"
  );
  for root in order {
    let own = facade(root)
      .todo_buckets()
      .expect("the project's own buckets");
    let Some(ProjectState::Read {
      doing,
      todo,
      done_count,
      ..
    }) = state_of(&view, root)
    else {
      panic!("{} was not read: {view:?}", root.display());
    };
    assert_eq!(
      serde_json::to_value(doing).expect("doing"),
      serde_json::to_value(&own.doing).expect("own doing"),
      "DOING differs from intent todo --json in {}",
      root.display()
    );
    assert_eq!(
      serde_json::to_value(todo).expect("todo"),
      serde_json::to_value(&own.todo).expect("own todo"),
      "TODO differs from intent todo --json in {}",
      root.display()
    );
    assert_eq!(
      *done_count,
      own.done.len(),
      "done_count in {}",
      root.display()
    );
  }
  let text = intentsvcs::views::estate_todo(&view);
  assert!(
    text.contains("### alpha") && text.contains("- beta: "),
    "the text form lacks a project's heading or its DONE count:\n{text}"
  );
}

/// AC-41b299a3.2: a registered root that is gone, a store that would have to
/// migrate, and an Intent project the registry lacks are each a row with its
/// remedy, and every other project is still read. The store is left as it was.
// STae4f787 AT-41b299a3.2: the arm below.
#[test]
fn a_gone_root_an_older_store_and_an_unregistered_project_are_rows_with_remedies() {
  let estate = Estate::new();
  let alpha = estate.project("alpha");
  let older = estate.project("older");
  let loose = estate.project("loose");
  let gone = estate.base.join("gone");
  let db = Project::open(&older).expect("older opens").db_path();
  {
    let conn = rusqlite::Connection::open(&db).expect("open older's store");
    conn
      .pragma_update(None, "user_version", intentsvcs::store::SCHEMA_VERSION - 1)
      .expect("stamp the store one schema back");
  }
  estate.register(&[alpha.as_path(), gone.as_path(), older.as_path()]);

  let view = todo::read(&estate.registry).expect("the view reads");

  assert!(
    matches!(state_of(&view, &alpha), Some(ProjectState::Read { .. })),
    "alpha was not read: {view:?}"
  );
  // A gone root names both ways out: register the project where it moved, or
  // run discover over its parent at depth 0, which removes the entry and
  // registers nothing under the parent (issue I542bd9c).
  let removes = format!("intent discover {} --depth 0", estate.base.display());
  assert!(
    matches!(
      state_of(&view, &gone),
      Some(ProjectState::Unread(u))
        if u.remedy.contains("--depth 0`; if it is gone") && u.remedy.contains(&removes)
    ),
    "a gone root is not a row whose remedy names both ways out: {view:?}"
  );
  assert!(
    matches!(state_of(&view, &older), Some(ProjectState::Unread(u)) if !u.remedy.is_empty()),
    "a store that would migrate is not a row with a remedy: {view:?}"
  );
  assert!(
    matches!(
      state_of(&view, &loose),
      Some(ProjectState::Unregistered(u)) if u.remedy.contains("intent discover")
    ),
    "an Intent project the registry lacks is not named: {view:?}"
  );
  let conn = rusqlite::Connection::open(&db).expect("reopen older's store");
  let stamp: i32 = conn
    .pragma_query_value(None, "user_version", |row| row.get(0))
    .expect("read the stamp");
  assert_eq!(
    stamp,
    intentsvcs::store::SCHEMA_VERSION - 1,
    "the view migrated a store it only reads"
  );
}

/// AC-b5e5f443.1: `done` writes nothing and gives the command that closes the
/// record in its own project; a spec that names nothing there, and a project
/// the registry does not hold, are refused.
// STae4f787 AT-b5e5f443.1: the arm below.
#[test]
fn done_gives_the_command_to_run_in_the_project_and_writes_nothing() {
  let estate = Estate::new();
  let alpha = estate.project("alpha");
  let id = facade(&alpha).st_new("work in hand").expect("a thread");
  estate.register(&[alpha.as_path()]);
  let before = files(&[alpha.as_path()]);

  let there = todo::done(&estate.registry, "alpha", &id).expect("done names the thread");

  assert_eq!(
    files(&[alpha.as_path()]),
    before,
    "done wrote in the project"
  );
  let shown = facade(&alpha)
    .resolve_thread(&id)
    .expect("the thread resolves")
    .shown();
  assert_eq!(there.subject, shown);
  assert_eq!(
    there.command,
    format!("cd {} && intent todo done {shown}", alpha.display())
  );
  assert!(
    matches!(
      todo::done(&estate.registry, "alpha", "STfffffff"),
      Err(DoneError::NoRecord { .. })
    ),
    "a spec that names nothing in the project was not refused"
  );
  assert!(
    matches!(
      todo::done(&estate.registry, "nowhere", &id),
      Err(DoneError::Resolve(_))
    ),
    "a project the registry does not hold was not refused"
  );
}

/// The estate's state directories under `base`.
fn dirs(base: &Path) -> Dirs {
  Dirs {
    home: base.join("home"),
    config: base.join("config"),
    data: base.join("data"),
    state: base.join("state"),
    runtime: base.join("run"),
  }
}

/// A session as the slot verbs read one.
fn caller(session: &str) -> Caller {
  Caller {
    session_id: session.to_string(),
    name: format!("desk-{session}"),
    pid: std::process::id(),
    node: None,
    seat: None,
  }
}

/// AC-914d81c9.1 and AC-914d81c9.2: `update` writes the view file for the live
/// controller alone, refuses any other caller with nothing written, and reads
/// again only the stores whose files moved since the last update.
// STae4f787 AT-914d81c9.1 AT-914d81c9.2: the arm below.
#[test]
fn update_is_the_desks_alone_and_reads_again_only_the_stores_that_moved() {
  let estate = Estate::new();
  let alpha = estate.project("alpha");
  let beta = estate.project("beta");
  let order = [alpha.as_path(), beta.as_path()];
  for root in order {
    facade(root).st_new("work in hand").expect("a thread");
  }
  estate.register(&order);
  let state = tempfile::tempdir().expect("tempdir");
  let dirs = dirs(state.path());
  let desk = caller("s-desk");
  slots::control_take(&dirs, &state.path().join("claude"), &desk, None).expect("the desk is taken");

  assert!(
    matches!(
      todo::update(&dirs, &caller("s-other"), &estate.registry),
      Err(UpdateError::Slot(_))
    ),
    "a caller that is not the controller was not refused"
  );
  assert!(
    !todo::file(&dirs).exists(),
    "a refused update wrote the view file"
  );

  let first = todo::update(&dirs, &desk, &estate.registry).expect("the desk updates");
  assert_eq!((first.read, first.kept), (order.len(), 0));
  let doc: serde_json::Value =
    serde_json::from_str(&std::fs::read_to_string(&first.path).expect("read the view file"))
      .expect("the view file is JSON");
  assert_eq!(doc["schema"], todo::SCHEMA);
  assert_eq!(doc["written_by"], desk.name.as_str());

  let quiet = todo::update(&dirs, &desk, &estate.registry).expect("a second update");
  assert_eq!(
    (quiet.read, quiet.kept),
    (0, order.len()),
    "an update over unmoved stores read one again"
  );

  facade(&beta).st_new("new work").expect("a thread");
  let moved = todo::update(&dirs, &desk, &estate.registry).expect("a third update");
  assert_eq!(
    (moved.read, moved.kept),
    (1, order.len() - 1),
    "an update after one store moved did not read that store alone"
  );
}

/// The session that the scrubbed Claude Code session fixture records.
const FIXTURE_SESSION: &str = "00000000-0000-4000-8000-000000000000";

/// A Claude Code directory under `base` holding the scrubbed session fixture,
/// read where it lives rather than copied into this file.
fn claude_dir(base: &Path) -> PathBuf {
  let claude = base.join("claude");
  std::fs::create_dir_all(claude.join("sessions")).expect("the sessions directory");
  let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("tests/fixtures/estate/claude-session-2.1.310-macos.json");
  std::fs::copy(&fixture, claude.join("sessions/12345.json")).expect("the session fixture");
  claude
}

/// AC-bdd64f8e.2: `slots pending`, which the prompt hook runs at every
/// prompt, runs the estate's todo update for the session that holds the Desk,
/// and for no other session.
// STae4f787 AT-bdd64f8e.2: the arm below.
#[test]
fn slots_pending_runs_the_update_for_the_desk_alone() {
  let estate = Estate::new();
  let alpha = estate.project("alpha");
  facade(&alpha).st_new("work in hand").expect("a thread");
  estate.register(&[alpha.as_path()]);
  let state = tempfile::tempdir().expect("tempdir");
  let dirs = dirs(state.path());
  let claude = claude_dir(state.path());
  let desk = slots::caller(&claude, FIXTURE_SESSION, None).expect("the fixture's session reads");
  slots::control_take(&dirs, &claude, &desk, None).expect("the desk is taken");

  let registry =
    || -> Result<PathBuf, intentsvcs::userstate::UserStateError> { Ok(estate.registry.clone()) };
  let other = intentsvcs::estate::slots_pending(&dirs, &claude, registry, "s-other");
  assert!(
    other.asks.is_none() && other.todo.is_none(),
    "pending ran the Desk's work for a session that is not the Desk"
  );
  assert!(
    !todo::file(&dirs).exists(),
    "pending wrote the view for a session that is not the Desk"
  );

  let wearer = intentsvcs::estate::slots_pending(&dirs, &claude, registry, FIXTURE_SESSION);
  assert!(
    matches!(wearer.todo, Some(Ok(_))),
    "pending did not update the view for the Desk: {:?}",
    wearer.todo
  );
  assert!(
    todo::file(&dirs).exists(),
    "the Desk's pending wrote no view file"
  );
}
