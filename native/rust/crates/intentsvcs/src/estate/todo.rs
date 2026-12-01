//! The estate's todo view (STae4f787): one DOING / TODO / DONE view of the
//! threads and work packages of every Intent project in this host's registry,
//! and the two verbs that act on it.
//!
//! **ONE BUCKET RULE, ONE ROW SERIALISER, ONE ROW RENDERER.** Each project is
//! opened through [`Facade::open_read_only`], which writes nothing on disk and
//! stops before a store that would have to migrate, and asked
//! [`Facade::todo_buckets`], so [`crate::views::todo_buckets`] buckets every
//! project as `intent todo` buckets it, with each project's own DONE cutoff.
//! The DOING and TODO items are the [`TodoItem`]s that call returns,
//! serialised by their own derive as `intent todo --json` serialises them, and
//! this schema only wraps them. The text form is [`crate::views::estate_todo`],
//! on the todo view's own row writer. DONE is one count for each project (hv
//! decision 124): a project's full DONE list stays `intent todo` in it.
//!
//! **THE REGISTRY IS THE ONE HOME OF THE ESTATE'S PROJECTS**
//! ([`crate::projects`]), read in its own order. The view names the registry's
//! gap and never fills it: an Intent project that [`crate::projects::find`],
//! the finder `intent discover` uses, finds near a registered root, and that
//! the registry lacks, is a row whose remedy is the command that registers it.
//!
//! **ONLY THE DESK WRITES THE VIEW FILE, AND IT WRITES NOTHING ELSE.**
//! [`update`] runs the controller check that every slot verb runs, and writes
//! one file in the estate's state directory. [`done`] writes nothing: it gives
//! the command that closes a record in its own project, whose seats keep their
//! own closes (hv decision 124).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::ser::SerializeMap;
use serde_json::Value;
use thiserror::Error;

use super::slots::{Caller, SlotError};
use crate::facade::{Facade, FacadeContext, Origin, ReadOnly};
use crate::project::Project;
use crate::projects::{ProjectsError, ResolveError};
use crate::remedy::Remedy;
use crate::userstate::Dirs;
use crate::views::TodoItem;
use crate::write_set::{WriteError, write_atomically};

/// The schema of the view, as `intent estate todo --json` prints it and the
/// view file holds it.
pub const SCHEMA: &str = "intent/estate-todo@1";

/// The view file's name in the estate's state directory.
const FILE: &str = "todo.json";

/// How many directory levels under the parent of each registered root the
/// scan for unregistered projects reads. A registered project's sibling is one
/// level down, and a project in a sibling folder that holds no project of its
/// own, eg `Ficton/ficton-content` beside a registered project's folder, is
/// two.
const SCAN_DEPTH: usize = 2;

/// The principal a read opens a project with. The view acts for no person and
/// records no event, so it names the mechanism, as intentd names itself.
const PRINCIPAL: &str = "intent estate todo";

/// The estate's view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EstateTodo {
  pub schema: &'static str,
  /// Each registered project in the registry's order, then each unregistered
  /// one the scan found, in the finder's order.
  pub projects: Vec<ProjectTodo>,
  /// Each path the scan for unregistered projects could not read, so a gap
  /// the view cannot see is said and never taken for none.
  #[serde(skip_serializing_if = "Vec::is_empty")]
  pub unscanned: Vec<String>,
}

/// One project's part of the view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectTodo {
  /// Its directory's name, which tells two checkouts of one project apart.
  pub name: String,
  pub root: String,
  pub state: ProjectState,
}

/// What the view holds for one project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectState {
  /// Read: its DOING and TODO whole, and DONE as one count under its own
  /// cutoff.
  Read {
    watermark: Option<String>,
    doing: Vec<TodoItem>,
    todo: Vec<TodoItem>,
    done_count: usize,
  },
  /// Registered and not read, with why and what to do about it.
  Unread(Unread),
  /// An Intent project the registry lacks, with the command that registers it.
  Unregistered(Unregistered),
}

/// Why a registered project was not read, in its error's own words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Unread {
  pub why: String,
  pub remedy: String,
}

/// How to register an Intent project that the registry lacks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Unregistered {
  pub remedy: String,
}

impl Serialize for ProjectTodo {
  /// The shape ic's front end reads (2026-12-01): `name` and `root`, then a
  /// read project's `watermark`, `doing`, `todo` and `done_count`, or one
  /// `unread` or `unregistered` object. Written out because the shape is
  /// flat, where a derive would nest the state under a key of its own.
  fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
    let mut map = serializer.serialize_map(None)?;
    map.serialize_entry("name", &self.name)?;
    map.serialize_entry("root", &self.root)?;
    match &self.state {
      ProjectState::Read {
        watermark,
        doing,
        todo,
        done_count,
      } => {
        map.serialize_entry("watermark", watermark)?;
        map.serialize_entry("doing", doing)?;
        map.serialize_entry("todo", todo)?;
        map.serialize_entry("done_count", done_count)?;
      }
      ProjectState::Unread(unread) => map.serialize_entry("unread", unread)?,
      ProjectState::Unregistered(unregistered) => {
        map.serialize_entry("unregistered", unregistered)?;
      }
    }
    map.end()
  }
}

/// The estate's view, read now from each project in the registry at
/// `registry`. It writes nothing: each store is opened read-only.
///
/// # Errors
///
/// [`ProjectsError`] when the registry cannot be read. A project that cannot
/// be read is a row of the view, never an error of it.
pub fn read(registry: &Path) -> Result<EstateTodo, ProjectsError> {
  let roots = crate::projects::load(registry)?.roots();
  let mut projects: Vec<ProjectTodo> = roots
    .iter()
    .map(|root| registered(root, registry))
    .collect();
  let (unlisted, unscanned) = unregistered(&roots);
  projects.extend(unlisted);
  Ok(EstateTodo {
    schema: SCHEMA,
    projects,
    unscanned,
  })
}

/// One registered project's row: its buckets, or why it was not read.
///
/// **A ROOT WITH NO PROJECT AT IT IS SAID AS THAT, NOT AS AN OS ERROR** (ic's
/// read of the live view, 2026-12-01). The registry names a root where no
/// Intent project is now, because the project moved or is gone. The test is
/// discover's own, [`crate::projects::holds_no_project`], and `discover` over
/// the root's parent at depth 0 unregisters the root and registers nothing
/// under the parent (issue I542bd9c, hv decision 126). So the remedy names a
/// verb, and no hand edit of the registry at `registry`. A root that could not
/// be read is no proof, so it goes to `Project::open`, which says why.
fn registered(root: &Path, registry: &Path) -> ProjectTodo {
  let shown = root.display().to_string();
  if matches!(crate::projects::holds_no_project(root), Ok(true)) {
    let parent = root.parent().unwrap_or(root);
    return ProjectTodo {
      name: directory_name(root),
      root: shown,
      state: ProjectState::Unread(Unread {
        why: format!(
          "no Intent project is at this root now: {} is not a file",
          Project::config_path(root).display()
        ),
        remedy: format!(
          "if the project moved, register it where it is now with `intent discover <its path> --depth 0`; if it is gone, `intent discover {} --depth 0` removes it from the registry at {}",
          shell_word(parent),
          registry.display()
        ),
      }),
    };
  }
  let project = match Project::open(root) {
    Ok(project) => project,
    Err(e) => {
      return ProjectTodo {
        name: directory_name(root),
        root: shown,
        state: unread(&e),
      };
    }
  };
  let name = project
    .directory_name()
    .unwrap_or_else(|| project.config().project_name.clone());
  let ctx = context(&project);
  let state = match Facade::open_read_only(project, ctx) {
    Ok(ReadOnly::Opened(facade)) => match facade.todo_buckets() {
      Ok(buckets) => ProjectState::Read {
        done_count: buckets.done.len(),
        watermark: buckets.watermark,
        doing: buckets.doing,
        todo: buckets.todo,
      },
      Err(e) => unread(&e),
    },
    Ok(ReadOnly::Stopped(stop)) => unread(&stop.refusal()),
    Err(e) => unread(&e),
  };
  ProjectTodo {
    name,
    root: shown,
    state,
  }
}

/// The context a read opens a project with: no person acts and no event is
/// recorded, so the principal names the mechanism and no origin is claimed.
fn context(project: &Project) -> FacadeContext {
  FacadeContext {
    principal: PRINCIPAL.to_string(),
    project_id: project.config().project_id.clone().unwrap_or_default(),
    version: crate::VERSION.to_string(),
    origin: Origin::Unattributed,
  }
}

/// A row's state for a project that was not read, in the error's own words
/// and with its own remedy.
fn unread(e: &(impl std::fmt::Display + Remedy)) -> ProjectState {
  ProjectState::Unread(Unread {
    why: e.to_string(),
    remedy: e.remedy(),
  })
}

/// A path's last component, the name of a row whose project did not open.
fn directory_name(root: &Path) -> String {
  root.file_name().map_or_else(
    || root.display().to_string(),
    |name| name.to_string_lossy().into_owned(),
  )
}

/// Each Intent project near a registered root that the registry does not list,
/// as a row with the command that registers it, and each path that the scan
/// could not read.
///
/// **NEAR IS THE PARENT OF A REGISTERED ROOT, TO [`SCAN_DEPTH`] LEVELS**: where
/// the host's projects already live. The finder is `intent discover`'s own and
/// writes nothing, so the registry stays the one home of the set.
fn unregistered(roots: &[PathBuf]) -> (Vec<ProjectTodo>, Vec<String>) {
  let listed: BTreeSet<PathBuf> = roots.iter().map(|root| canonical(root)).collect();
  let parents: BTreeSet<PathBuf> = roots
    .iter()
    .filter_map(|root| root.parent())
    .filter(|parent| parent.is_dir())
    .map(Path::to_path_buf)
    .collect();
  let mut found: BTreeSet<PathBuf> = BTreeSet::new();
  let mut unscanned = Vec::new();
  for parent in &parents {
    let (projects, unreadable) = crate::projects::find(parent, SCAN_DEPTH);
    found.extend(projects);
    unscanned.extend(unreadable);
  }
  let rows: Vec<ProjectTodo> = found
    .into_iter()
    .filter(|root| !listed.contains(&canonical(root)))
    .map(|root| ProjectTodo {
      name: directory_name(&root),
      root: root.display().to_string(),
      state: ProjectState::Unregistered(Unregistered {
        remedy: format!(
          "register it with `intent discover {} --depth 0`, which adds this project alone to the registry",
          shell_word(&root)
        ),
      }),
    })
    .collect();
  (rows, unscanned)
}

/// A root as the registry keys it: its canonical path. A root that does not
/// resolve, a gone one, is compared as written: it is a row of its own, and it
/// can match no project the scan finds on disk.
fn canonical(root: &Path) -> PathBuf {
  std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf())
}

/// `path` as one shell word: as it is when it holds only characters a shell
/// reads literally, else in single quotes.
fn shell_word(path: &Path) -> String {
  let text = path.display().to_string();
  if text
    .chars()
    .all(|c| c.is_ascii_alphanumeric() || "/._-+@:,".contains(c))
  {
    text
  } else {
    format!("'{}'", text.replace('\'', r"'\''"))
  }
}

/// What `intent estate todo done <project>:<spec>` gives: the record the spec
/// names in that project, and the command that closes it there. It writes
/// nothing (hv decision 124).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DoneThere {
  /// The project's directory name.
  pub project: String,
  pub root: String,
  /// The record, as that project's `intent todo done` names it.
  pub subject: String,
  /// The command to run, which closes it in its own project.
  pub command: String,
}

/// What `intent estate todo done --flush`, or `--prune`, gives for one project
/// whose DONE count is not zero: the command that moves its own cutoff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FlushThere {
  pub project: String,
  pub root: String,
  pub done_count: usize,
  pub command: String,
}

/// Why `done` gives no command. Nothing was written in any case.
#[derive(Debug, Error)]
pub enum DoneError {
  #[error(transparent)]
  Resolve(#[from] ResolveError),
  #[error("`{project}` could not be read: {why}")]
  Unread {
    project: String,
    why: String,
    remedy: String,
  },
  #[error("`{spec}` names no thread or work package in `{project}`: {why}")]
  NoRecord {
    project: String,
    spec: String,
    why: String,
    remedy: String,
  },
}

impl Remedy for DoneError {
  fn remedy(&self) -> String {
    match self {
      Self::Resolve(e) => e.remedy(),
      Self::Unread { remedy, .. } | Self::NoRecord { remedy, .. } => remedy.clone(),
    }
  }
}

/// The record `spec` names in the registered project `project`, and the
/// command that closes it there. It writes nothing: `project` is resolved by
/// [`crate::projects::resolve`], the resolver `issues --project` uses, and its
/// store is read through [`Facade::open_read_only`].
///
/// # Errors
///
/// [`DoneError`]: the registry names no such project or several, the
/// project's store cannot be read as it stands, or `spec` names no thread or
/// work package there.
pub fn done(registry: &Path, project: &str, spec: &str) -> Result<DoneThere, DoneError> {
  let found = crate::projects::resolve(registry, project)?;
  let root = found.root().to_path_buf();
  let name = found
    .directory_name()
    .unwrap_or_else(|| found.config().project_name.clone());
  let ctx = context(&found);
  let facade = match Facade::open_read_only(found, ctx) {
    Ok(ReadOnly::Opened(facade)) => facade,
    Ok(ReadOnly::Stopped(stop)) => {
      let refusal = stop.refusal();
      return Err(DoneError::Unread {
        project: name,
        why: refusal.to_string(),
        remedy: refusal.remedy(),
      });
    }
    Err(e) => {
      return Err(DoneError::Unread {
        project: name,
        why: e.to_string(),
        remedy: e.remedy(),
      });
    }
  };
  let no_record = |why: String, remedy: String| DoneError::NoRecord {
    project: name.clone(),
    spec: spec.to_string(),
    why,
    remedy,
  };
  // `id::target` is the one classifier of a thread-or-package spelling. A
  // package spelled whole is not looked up by it, so the package arm resolves
  // the spelling here, as a prefix is resolved, and a package that is not
  // there is refused like one.
  let target = crate::id::target(
    spec,
    || {
      facade
        .resolve_wp(spec)
        .map_err(|e| no_record(e.to_string(), e.remedy()))
    },
    |refusal| no_record(refusal.message, refusal.remedy),
  )?;
  let subject = match target {
    crate::id::Target::Thread(typed) => facade
      .resolve_thread(&typed)
      .map_err(|e| no_record(e.to_string(), e.remedy()))?
      .shown(),
    crate::id::Target::Package(..) => {
      let (thread, wp) = facade
        .resolve_wp(spec)
        .map_err(|e| no_record(e.to_string(), e.remedy()))?;
      crate::id::wp_address_shown(&thread, wp)
    }
  };
  let command = format!("cd {} && intent todo done {subject}", shell_word(&root));
  Ok(DoneThere {
    project: name,
    root: root.display().to_string(),
    subject,
    command,
  })
}

/// The command `done --flush`, or `done --prune`, gives for each project of
/// `view` whose DONE count is not zero. A project's DONE cutoff is its own, so
/// the estate moves none and writes nothing (hv decision 124).
pub fn flushes(view: &EstateTodo, prune: bool) -> Vec<FlushThere> {
  let flag = if prune { "--prune" } else { "--flush" };
  view
    .projects
    .iter()
    .filter_map(|project| match &project.state {
      ProjectState::Read { done_count, .. } if *done_count > 0 => Some(FlushThere {
        project: project.name.clone(),
        root: project.root.clone(),
        done_count: *done_count,
        command: format!(
          "cd {} && intent todo done {flag}",
          shell_word(Path::new(&project.root))
        ),
      }),
      _ => None,
    })
    .collect()
}

/// Where [`update`] writes the view: beside the slots and the census watches,
/// through the one helper that names the estate's state directory.
pub fn file(dirs: &Dirs) -> PathBuf {
  super::estate_dir(dirs).join(FILE)
}

/// What one [`update`] did: the file it wrote, and how many registered
/// projects it read again and how many it kept from the last update.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Updated {
  pub path: PathBuf,
  pub read: usize,
  pub kept: usize,
}

/// Why `update` wrote nothing.
#[derive(Debug, Error)]
pub enum UpdateError {
  #[error(transparent)]
  Slot(#[from] SlotError),
  #[error(transparent)]
  Registry(#[from] ProjectsError),
  #[error("the view could not be written as JSON: {0}")]
  Json(#[from] serde_json::Error),
  #[error(transparent)]
  Write(#[from] WriteError),
}

impl Remedy for UpdateError {
  fn remedy(&self) -> String {
    match self {
      Self::Slot(e) => e.remedy(),
      Self::Registry(e) => e.remedy(),
      Self::Json(_) => {
        "this is a fault in Intent, not in any project: report it. The view file was not changed."
          .to_string()
      }
      Self::Write(e) => e.remedy(),
    }
  }
}

/// Write the estate's view to [`file()`], for the Desk alone.
///
/// **THE CONTROLLER CHECK IS THE SLOT VERBS' OWN**
/// (`slots::require_controller`), so only the session that holds the
/// Desk writes the view, and its refusal is theirs.
///
/// **A STORE IS READ AGAIN ONLY WHEN ITS FILES MOVED.** Each read row keeps the
/// stamp of its store's files (`store_seen`) as `seen`, taken before the
/// read, and a row whose store still has that stamp is kept from the last
/// file. So an update over a quiet estate costs one stat for each project, and
/// the prompt hook can run it in line (hv's approval, 2026-12-01). The stamp is
/// a cache key and not state: a missing or unreadable last file costs one full
/// read and loses nothing, which is why it may sit in the view file (the v2
/// defect `views::todo` names was state kept only in its own output).
///
/// # Errors
///
/// [`UpdateError`]: the caller is not the live controller, the registry cannot
/// be read, or the file cannot be written. Nothing is written on any of them.
pub fn update(dirs: &Dirs, caller: &Caller, registry: &Path) -> Result<Updated, UpdateError> {
  super::slots::require_controller(dirs, caller, "estate todo update")?;
  let roots = crate::projects::load(registry)?.roots();
  let path = file(dirs);
  let last = last_rows(&path);
  let mut rows = Vec::new();
  let (mut read, mut kept) = (0, 0);
  for root in &roots {
    let seen = store_seen(root);
    let key = root.display().to_string();
    let same = |row: &Value| row.get("seen").and_then(Value::as_str) == seen.as_deref();
    match (seen.is_some(), last.get(&key)) {
      (true, Some(row)) if same(row) => {
        rows.push(row.clone());
        kept += 1;
      }
      _ => {
        let mut row = serde_json::to_value(registered(root, registry))?;
        if let (Some(seen), Some(fields)) = (seen, row.as_object_mut()) {
          fields.insert("seen".to_string(), Value::String(seen));
        }
        rows.push(row);
        read += 1;
      }
    }
  }
  let (unlisted, unscanned) = unregistered(&roots);
  for row in unlisted {
    rows.push(serde_json::to_value(row)?);
  }
  let mut doc = serde_json::Map::new();
  doc.insert("schema".to_string(), Value::from(SCHEMA));
  doc.insert("written_by".to_string(), Value::from(caller.name.clone()));
  doc.insert("projects".to_string(), Value::Array(rows));
  if !unscanned.is_empty() {
    doc.insert("unscanned".to_string(), Value::from(unscanned));
  }
  let mut text = serde_json::to_string_pretty(&Value::Object(doc))?;
  text.push('\n');
  let dir = super::estate_dir(dirs);
  std::fs::create_dir_all(&dir).map_err(|source| WriteError::Io {
    path: dir.display().to_string(),
    source,
  })?;
  write_atomically(&path, text.as_bytes())?;
  Ok(Updated { path, read, kept })
}

/// The rows of the last view file that carry a store's stamp, by root. A file
/// that is absent, not JSON or of another schema gives none, and the update
/// then reads every store: a cache miss, which costs time and loses nothing.
fn last_rows(path: &Path) -> BTreeMap<String, Value> {
  let Some(doc) = std::fs::read_to_string(path)
    .ok()
    .and_then(|text| serde_json::from_str::<Value>(&text).ok())
  else {
    return BTreeMap::new();
  };
  if doc.get("schema").and_then(Value::as_str) != Some(SCHEMA) {
    return BTreeMap::new();
  }
  doc
    .get("projects")
    .and_then(Value::as_array)
    .into_iter()
    .flatten()
    .filter(|row| row.get("seen").is_some())
    .filter_map(|row| {
      let root = row.get("root").and_then(Value::as_str)?;
      Some((root.to_string(), row.clone()))
    })
    .collect()
}

/// The stamp of the store files under `root`, `intent.db` and its WAL, as
/// [`crate::sync::stamp_of`] spells a file's size and modified time. `None`
/// when the project does not open or has no store, so its row is read again
/// at every update.
///
/// **AN EMPTY WAL AND NO WAL ARE ONE STAMP.** An empty WAL holds nothing to
/// read, and a read-only open over a store whose WAL its last writer removed
/// may make an empty one, so counting it would read every such store again at
/// the next update. A write fills the WAL and a checkpoint moves `intent.db`,
/// so either moves the stamp.
fn store_seen(root: &Path) -> Option<String> {
  let db = Project::open(root).ok()?.db_path();
  let (size, modified) = crate::sync::stamp_of(&db).ok()?;
  let wal = PathBuf::from(format!("{}-wal", db.display()));
  let wal = match crate::sync::stamp_of(&wal) {
    Ok((size, modified)) if size > 0 => format!("{size}@{modified}"),
    _ => "-".to_string(),
  };
  Some(format!("{size}@{modified},{wal}"))
}

/// The view file as intentd serves it at `/estate/todo` (STae4f787, WP
/// b1805650): the file whole, as the Desk last wrote it, with `written_at`
/// read from the file's own modified time, and `taken_at`, when it was read.
///
/// **NO RECORD OF THE ESTATE CARRIES A CLOCK READING** (D42): the write's time
/// is the file's, set by the atomic rename that wrote it, as a slot record's
/// is, and `taken_at` is [`super::taken_at`], the estate's one clock.
#[derive(Debug, Clone, PartialEq)]
pub struct ServedView {
  pub todo: Value,
  pub taken_at: String,
}

/// Why the view file cannot be served. Nothing was written in any case.
#[derive(Debug, Error)]
pub enum ServeError {
  #[error("the estate's todo view has not been written yet: there is no file at `{}`", path.display())]
  Unwritten { path: PathBuf },
  #[error("`{}` could not be read: {why}", path.display())]
  Unreadable { path: PathBuf, why: String },
}

impl Remedy for ServeError {
  fn remedy(&self) -> String {
    match self {
      Self::Unwritten { .. } => "the Desk writes it: run `intent estate todo update` in the session that holds the Desk. Nothing was written.".to_string(),
      Self::Unreadable { .. } => "the Desk writes the file whole at each update: run `intent estate todo update` in the session that holds the Desk to write it again. Nothing was written.".to_string(),
    }
  }
}

/// The view file under `dirs` as intentd serves it, read and never written.
///
/// # Errors
///
/// [`ServeError`]: no update has written the file yet, or it does not read
/// as JSON.
pub fn served(dirs: &Dirs) -> Result<ServedView, ServeError> {
  let path = file(dirs);
  let text = match std::fs::read_to_string(&path) {
    Ok(text) => text,
    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
      return Err(ServeError::Unwritten { path });
    }
    Err(e) => {
      return Err(ServeError::Unreadable {
        path,
        why: e.to_string(),
      });
    }
  };
  let mut todo: Value = match serde_json::from_str(&text) {
    Ok(todo) => todo,
    Err(e) => {
      return Err(ServeError::Unreadable {
        path,
        why: format!("not JSON: {e}"),
      });
    }
  };
  let written_at = super::stamped_at(&path).map_or(Value::Null, Value::String);
  if let Some(fields) = todo.as_object_mut() {
    fields.insert("written_at".to_string(), written_at);
  }
  Ok(ServedView {
    todo,
    taken_at: super::taken_at(),
  })
}
