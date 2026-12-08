//! The estate: every Claude Code session on this host, joined to the Intent
//! project, node, focus and claims it stands in (ST0086 WP-01).
//!
//! **ONE READER, THREE RENDERERS.** [`status`] returns one serialisable
//! [`EstateStatus`] (schema [`STATUS_SCHEMA`]), and `intent estate status`,
//! intentd's `/op` and the TUI all render that value. The join is pure
//! ([`join`]); [`status`] only gathers what it joins.
//!
//! **CLAUDE CODE'S OWN SESSION FILES ARE THE PRESENCE RECORD, READ AND NEVER
//! WRITTEN** (hv's ruling, 2026-10-24). Claude Code keeps
//! `<claude dir>/sessions/<pid>.json` current for every session. Its format is
//! not a published contract, so [`PINNED`] names exactly the fields read, a
//! test pins them against a scrubbed real fixture, and a file that lacks one is
//! listed as unreadable with the field named, never dropped.
//!
//! **NOTHING IT CAN JOIN IS STORED.** Node, focus, claims and paused come from
//! the board header whose session id matches the session's, so one fact keeps
//! one home. Intent writes only what nothing else holds: a WIP line for a
//! session with no board, in `<state>/estate/<session-id>.json`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;
use time::OffsetDateTime;

use crate::project::{Project, ProjectError};
use crate::userstate::{Dirs, UserStateError};
use crate::write_set::{WriteError, write_atomically};

pub mod census;
pub mod clock;
pub mod coordinator;
pub mod slots;
pub mod todo;
pub mod usage;

/// The schema of the value [`status`] returns.
pub const STATUS_SCHEMA: &str = "intent/estate-status@1";

/// The schema of Intent's own per-session record.
pub const RECORD_SCHEMA: &str = "intent/estate-session@1";

/// The board schemas whose node header this build reads. The header carries
/// the same keys under both, so one narrow read serves a fleet that has not
/// all migrated.
const BOARD_SCHEMAS: &[&str] = &["intent/board@3.0", "intent/board@4.0", "intent/board@4.1"];

/// The session-file fields the reader relies on, and nothing else.
pub const PINNED: &[&str] = &[
  "pid",
  "procStart",
  "sessionId",
  "cwd",
  "name",
  "status",
  "startedAt",
  "updatedAt",
];

/// `ps` by absolute path: a judging run's PATH holds only the tools it links.
#[cfg(not(target_os = "linux"))]
const PS: &str = "/bin/ps";

/// `uname` by absolute path, for the same reason.
const UNAME: &str = "/usr/bin/uname";

#[derive(Debug, Error)]
pub enum EstateError {
  #[error(transparent)]
  Dirs(#[from] UserStateError),
  #[error("`{}` could not be listed", path.display())]
  Unlistable {
    path: PathBuf,
    #[source]
    cause: std::io::Error,
  },
  #[error("`{session_id}` is not a session id")]
  BadSessionId { session_id: String },
  #[error("the WIP line {why}")]
  BadLine { why: String },
  #[error("`{}` could not be written", path.display())]
  Unwritable {
    path: PathBuf,
    #[source]
    cause: WriteError,
  },
  #[error("`{}` could not be removed", path.display())]
  Unremovable {
    path: PathBuf,
    #[source]
    cause: std::io::Error,
  },
  /// The directory Claude Code keeps its session files in is not there (issue
  /// 0680). Never read as "no sessions": that answer calls every live session
  /// gone. `configured` is whether `CLAUDE_CONFIG_DIR` chose the directory.
  #[error("there is no Claude Code sessions directory at `{}`, so no session can be read", path.display())]
  NoSessionsDir { path: PathBuf, configured: bool },
  #[error("which sessions are alive could not be read: {why}")]
  NoLiveness { why: String },
  #[error("`{class}` is not a census class name")]
  BadClass { class: String },
  #[error("`{pattern}` is not a pattern: {why}")]
  BadPattern { pattern: String, why: String },
  #[error("the statusline input {why}")]
  BadStatusline { why: String },
  /// What intentd kept of the endpoint across a restart would not read
  /// (issue 0691).
  #[error("`{path}` would not read: {why}")]
  UnreadableKept { path: String, why: String },
  #[error(transparent)]
  Slot(#[from] slots::SlotError),
  #[error(transparent)]
  Coordinator(#[from] coordinator::InitError),
  /// The project registry the estate's todo view reads (STae4f787).
  #[error(transparent)]
  Registry(#[from] crate::projects::ProjectsError),
  #[error(transparent)]
  TodoUpdate(#[from] todo::UpdateError),
  #[error(transparent)]
  TodoDone(#[from] todo::DoneError),
  #[error(transparent)]
  TodoServe(#[from] todo::ServeError),
}

impl crate::remedy::Remedy for EstateError {
  fn remedy(&self) -> String {
    match self {
      Self::Dirs(e) => e.remedy(),
      Self::Unlistable { .. } => "check the directory's permissions. Nothing was read or written.".to_string(),
      Self::BadSessionId { .. } => "pass the session's own id, as Claude Code records it in `sessionId`, eg `dfa4c175-e7e5-44cc-836b-a7c0b0461ec7`. Nothing was written.".to_string(),
      Self::BadLine { .. } => "give one non-empty line, or `--clear` to remove the record. Nothing was written.".to_string(),
      Self::Unwritable { .. } => "check that the estate directory is writable. The record was not changed.".to_string(),
      Self::Unremovable { .. } => "check the file's permissions and remove it by hand if it should go. Nothing else was removed.".to_string(),
      Self::BadClass { .. } => "name the class with letters, digits, `-` and `_` only: it is the watch file's name. Nothing was written.".to_string(),
      Self::BadPattern { .. } => "give a regular expression in Rust's `regex` syntax, matched against the process's whole command line. Nothing was written.".to_string(),
      Self::BadStatusline { .. } => "hand it the JSON Claude Code gives a statusline command, unchanged, on stdin. Nothing was written.".to_string(),
      Self::UnreadableKept { .. } => "intentd starts holding no endpoint reading, as a daemon that never kept one does, and its next read writes the file whole again. Nothing was removed.".to_string(),
      Self::Slot(e) => e.remedy(),
      Self::Coordinator(e) => e.remedy(),
      Self::Registry(e) => e.remedy(),
      Self::TodoUpdate(e) => e.remedy(),
      Self::TodoDone(e) => e.remedy(),
      Self::TodoServe(e) => e.remedy(),
      Self::NoSessionsDir { configured, .. } => slots::no_sessions_dir_remedy(*configured),
      Self::NoLiveness { .. } => "prune must read which processes are running (`/bin/ps` on macOS, `/proc` on Linux) to tell a gone session from a live one, so nothing was removed. Run `intent estate status` to see what `ps` reported.".to_string(),
    }
  }
}

/// One Claude Code session file, as far as the reader relies on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaudeSession {
  pub path: PathBuf,
  pub pid: u32,
  /// UTC ctime, as Claude Code writes it.
  pub proc_start: String,
  pub session_id: String,
  pub cwd: PathBuf,
  pub name: String,
  /// Kept as found: `busy` and `idle`, and `shell` on 2026-10-24.
  pub status: String,
  pub started_at: String,
  pub updated_at: String,
}

/// A file or a tool the reader could not read, listed rather than dropped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Unreadable {
  pub path: String,
  pub why: String,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub pid: Option<u32>,
}

/// Intent's own record for one session: what nothing else holds.
///
/// **ITS STAMP IS THE FILE'S MTIME, NOT A FIELD** (D42): the record is stamped
/// BY the atomic rename that writes it, so nothing asks what time it is.
/// `wip_at` is filled from that mtime when the record is read, and never
/// written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WipRecord {
  pub schema: String,
  pub session_id: String,
  pub wip: String,
  #[serde(skip)]
  pub wip_at: Option<String>,
}

/// The node header of one board, read narrowly.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct BoardHeader {
  pub moniker: String,
  #[serde(default)]
  pub session_id: Option<String>,
  pub status: String,
  pub focus: String,
  #[serde(default)]
  pub claims: Vec<String>,
}

/// The project a session's cwd stands in, with its boards' headers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectAt {
  pub root: PathBuf,
  pub name: String,
  /// The cwd was in a git worktree, folded to its main checkout.
  pub worktree: bool,
  pub boards: Vec<BoardHeader>,
}

/// What [`join`] joins: everything [`status`] read, and nothing it computed.
#[derive(Debug, Clone, Default)]
pub struct Gathered {
  pub host: Option<String>,
  pub sessions: Vec<ClaudeSession>,
  /// Each live pid's start time, or why `ps` could not say.
  pub liveness: Option<Result<BTreeMap<u32, String>, Unreadable>>,
  /// Keyed by the session's cwd; `None` where it stands in no project.
  pub projects: BTreeMap<PathBuf, Option<ProjectAt>>,
  pub records: BTreeMap<String, WipRecord>,
  pub census: census::Census,
  pub usage: usage::Usage,
  /// The slot records ([`slots::read`]).
  pub slots: slots::Slots,
  /// The sessions directory and whether `CLAUDE_CONFIG_DIR` chose it, when it
  /// is not there (issue 0680); `None` when it was read.
  pub no_sessions_dir: Option<(PathBuf, bool)>,
  pub unreadable: Vec<Unreadable>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
  Gone,
  Paused,
  Heavy,
  Busy,
  Idle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectRef {
  pub root: PathBuf,
  pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SessionRow {
  pub session_id: String,
  pub name: String,
  pub pid: u32,
  pub project: Option<ProjectRef>,
  pub worktree: bool,
  pub node: Option<String>,
  pub claude_status: String,
  pub state: State,
  pub started_at: String,
  pub updated_at: String,
  /// The ids of the requests this session holds, granted or running (WP-04).
  pub slots: Vec<String>,
  pub claims: Vec<String>,
  pub line: Option<String>,
  pub line_is_wip: bool,
  pub line_at: Option<String>,
}

/// The estate, as every renderer receives it.
///
/// **EVERY KEY IS PRESENT FROM WP-01**, so a renderer never branches on a
/// missing one: `controller`, `controller_unreadable`, `lanes`, `holds`,
/// `queue` and `recent` are filled from the slot records ([`slots`], WP-04),
/// and hold their empty shapes where there are none. `recent` has `queue`'s row
/// shape and holds what ended, was denied or was revoked in the last hour,
/// oldest end first, so the page's pipeline draws its finished cells from the
/// reader rather than keeping history of its own (AC-04.7).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EstateStatus {
  pub schema: String,
  pub host: Option<String>,
  pub version: String,
  pub taken_at: String,
  pub census: census::Census,
  /// Null, or the controller. While the desk is worn and the reader finds its
  /// session file, `name` and `pid` are that session's as it is now, not the
  /// take's (issue I86c2768).
  pub controller: Value,
  /// Null, or the path and reason of a `controller.json` that will not parse
  /// (ST0086 WP-04 Part B).
  pub controller_unreadable: Value,
  /// Null, or the recorded controller whose session is gone, with the step
  /// that takes the desk (ST0092 AC-08.4).
  pub controller_orphaned: Value,
  /// Every running request whose asker's session is alive and idle: a start
  /// with no end and nobody running it, which the desk shows rather than waits
  /// on (issue 0680). A session whose status is `shell` is between turns with
  /// a background shell running, a wrapper mid-run, and is not shown.
  pub running_idle: Value,
  /// Null, or `{path, configured}` when there is no Claude Code sessions
  /// directory to read (issue 0680). Unset and absent is a host Claude Code
  /// has never run on, and a face says so as a note; set and absent is the
  /// variable naming the wrong place, and a face warns. Either way no session
  /// is called gone, because none could be seen.
  pub no_sessions_dir: Value,
  pub lanes: Value,
  pub queue: Value,
  pub recent: Value,
  pub holds: Value,
  pub usage: usage::Usage,
  pub sessions: Vec<SessionRow>,
  pub unreadable: Vec<Unreadable>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WipWritten {
  pub path: PathBuf,
  pub cleared: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pruned {
  pub removed: Vec<PathBuf>,
}

/// `<state>/estate`: Intent's own records, one per session.
pub fn estate_dir(dirs: &Dirs) -> PathBuf {
  dirs.state.join("estate")
}

/// `<claude dir>/sessions`: Claude Code's own session files.
pub fn sessions_dir(claude_dir: &Path) -> PathBuf {
  claude_dir.join("sessions")
}

/// An epoch-millisecond stamp as ISO-8601 UTC with a `Z`.
fn iso_ms(ms: i64) -> Option<String> {
  let at = OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000).ok()?;
  iso(at)
}

/// When a reading of this host was taken, from the estate's one clock, as
/// ISO-8601 UTC with a `Z`: the reference every age in that reading is measured
/// from, so a face computes an age from the answer and reads no clock (D42, vc
/// decision 72). `wb pickup` and `wb status` carry one for the last-pickup age
/// (issue 0675), as `estate status` carries its own.
pub fn taken_at() -> String {
  iso(clock::now()).unwrap_or_default()
}

fn iso(at: OffsetDateTime) -> Option<String> {
  at.format(time::macros::format_description!(
    "[year]-[month]-[day]T[hour]:[minute]:[second].[subsecond digits:3]Z"
  ))
  .ok()
}

/// When a file was last written, as the filesystem recorded it: data about
/// when something happened, not a clock reading (D42).
fn stamped_at(path: &Path) -> Option<String> {
  let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
  iso(OffsetDateTime::from(modified))
}

/// Runs of whitespace as one space, so `Oct  4` and `Oct 4` compare equal.
fn squeeze(text: &str) -> String {
  text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// One session file, or why it is unreadable, naming the field.
pub fn parse_session(path: &Path, text: &str) -> Result<ClaudeSession, Unreadable> {
  let pid_from_name = path
    .file_stem()
    .and_then(|s| s.to_str())
    .and_then(|s| s.parse().ok());
  let unreadable = |why: String| Unreadable {
    path: path.display().to_string(),
    why,
    pid: pid_from_name,
  };
  let doc: Value = serde_json::from_str(text).map_err(|e| unreadable(format!("not JSON: {e}")))?;
  let field = |key: &str| {
    doc
      .get(key)
      .ok_or_else(|| unreadable(format!("missing `{key}`")))
  };
  let string = |key: &str| {
    field(key)?
      .as_str()
      .map(str::to_string)
      .ok_or_else(|| unreadable(format!("`{key}` is not a string")))
  };
  let stamp = |key: &str| {
    field(key)?
      .as_i64()
      .and_then(iso_ms)
      .ok_or_else(|| unreadable(format!("`{key}` is not a time in epoch milliseconds")))
  };
  let pid = field("pid")?
    .as_u64()
    .and_then(|p| u32::try_from(p).ok())
    .ok_or_else(|| unreadable("`pid` is not a process id".to_string()))?;
  Ok(ClaudeSession {
    path: path.to_path_buf(),
    pid,
    proc_start: string("procStart")?,
    session_id: string("sessionId")?,
    cwd: PathBuf::from(string("cwd")?),
    name: string("name")?,
    status: string("status")?,
    started_at: stamp("startedAt")?,
    updated_at: stamp("updatedAt")?,
  })
}

/// `ps -o pid=,lstart=` output as each pid's start time: macOS's form.
///
/// **MEASURED ON BOTH OSES, AND THE FORMS DIFFER** (2026-10-24, Claude Code
/// 2.1.310). On macOS `procStart` is UTC ctime and equalled `ps -o lstart=`
/// under `LC_ALL=C` and `TZ=UTC`, spaces squeezed, for every session on the
/// host; under local time or another locale it never does. On Linux it is the
/// kernel's start time in clock ticks since boot, read by [`parse_proc_stat`].
pub fn parse_ps(out: &str) -> BTreeMap<u32, String> {
  out
    .lines()
    .filter_map(|line| {
      let line = line.trim();
      let (pid, start) = line.split_once(char::is_whitespace)?;
      Some((pid.parse().ok()?, squeeze(start)))
    })
    .collect()
}

/// Field 22 of a `/proc/<pid>/stat` line, the start time in clock ticks since
/// boot: Linux's form of `procStart`.
///
/// **READ FROM AFTER THE LAST `)`**, because field 2, the command name, sits in
/// parentheses and may itself carry spaces and parentheses. Field 3 is the
/// first after it, so field 22 is the twentieth.
pub fn parse_proc_stat(line: &str) -> Option<String> {
  let (_, after) = line.rsplit_once(')')?;
  after.split_whitespace().nth(22 - 3).map(str::to_string)
}

/// This OS's form of `procStart` for one pid, or `None` when it is gone. One
/// owner of the form, so a test that builds a session file for a live pid
/// writes exactly what the reader compares.
pub fn proc_start_of(pid: u32) -> Result<Option<String>, EstateError> {
  read_liveness(&[pid])
    .map(|mut starts| starts.remove(&pid))
    .map_err(|u| EstateError::NoLiveness { why: u.why })
}

/// Each pid's start time, in this OS's form. On Linux one `/proc` read per pid,
/// an absent entry being a gone pid.
#[cfg(target_os = "linux")]
fn read_liveness(pids: &[u32]) -> Result<BTreeMap<u32, String>, Unreadable> {
  let mut starts = BTreeMap::new();
  for pid in pids {
    let path = format!("/proc/{pid}/stat");
    match std::fs::read_to_string(&path) {
      Ok(line) => {
        let start = parse_proc_stat(&line)
          .ok_or_else(|| liveness_unreadable(format!("`{path}` has no start time")))?;
        starts.insert(*pid, start);
      }
      Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
      Err(e) => {
        return Err(liveness_unreadable(format!(
          "`{path}` could not be read: {e}"
        )));
      }
    }
  }
  Ok(starts)
}

/// Each pid's start time, in this OS's form. Elsewhere one `ps` call however
/// many pids there are.
#[cfg(not(target_os = "linux"))]
fn read_liveness(pids: &[u32]) -> Result<BTreeMap<u32, String>, Unreadable> {
  if pids.is_empty() {
    return Ok(BTreeMap::new());
  }
  let pids: Vec<String> = pids.iter().map(u32::to_string).collect();
  let out = Command::new(PS)
    .args(["-o", "pid=,lstart=", "-p", &pids.join(",")])
    .env("LC_ALL", "C")
    .env("TZ", "UTC")
    .output()
    .map_err(|e| liveness_unreadable(format!("`{PS}` could not run: {e}")))?;
  // `ps` exits 1 with nothing on stderr when no listed pid is alive, which is
  // an answer; anything on stderr is not.
  let stderr = String::from_utf8_lossy(&out.stderr);
  if !out.status.success() && !stderr.trim().is_empty() {
    return Err(liveness_unreadable(format!(
      "`{PS}` failed: {}",
      stderr.trim()
    )));
  }
  Ok(parse_ps(&String::from_utf8_lossy(&out.stdout)))
}

/// What a liveness failure is listed against.
#[cfg(target_os = "linux")]
const LIVENESS_SOURCE: &str = "/proc";
#[cfg(not(target_os = "linux"))]
const LIVENESS_SOURCE: &str = PS;

/// A liveness read that could not answer, listed against its source.
fn liveness_unreadable(why: String) -> Unreadable {
  Unreadable {
    path: LIVENESS_SOURCE.to_string(),
    why,
    pid: None,
  }
}

/// Whether the pid is alive and still the process Claude Code recorded.
pub fn alive(session: &ClaudeSession, starts: &BTreeMap<u32, String>) -> bool {
  starts.get(&session.pid) == Some(&squeeze(&session.proc_start))
}

/// The session file that names `session_id`: a live one first, else the
/// first file that names it, and `None` when no file names it. `live` says
/// whether a file's session runs.
///
/// **A DEAD FILE DOES NOT HIDE A LIVE SESSION** (issue I362327f). A crash can
/// leave a dead file with the id of a session that runs again, and the files
/// are read in path order, so the first file that names an id is not always
/// the live one. The reader, the caller of a slot verb and `control take`'s
/// liveness test each ask this.
pub fn live_first<'a>(
  sessions: &'a [ClaudeSession],
  session_id: &str,
  live: impl Fn(&ClaudeSession) -> bool,
) -> Option<&'a ClaudeSession> {
  let mut named = sessions.iter().filter(|s| s.session_id == session_id);
  let first = named.next()?;
  if live(first) {
    return Some(first);
  }
  Some(named.find(|s| live(s)).unwrap_or(first))
}

/// One board's node header, under a schema this build reads.
pub fn parse_board_header(path: &Path, text: &str) -> Result<BoardHeader, Unreadable> {
  let unreadable = |why: String| Unreadable {
    path: path.display().to_string(),
    why,
    pid: None,
  };
  let doc: Value = serde_json::from_str(text).map_err(|e| unreadable(format!("not JSON: {e}")))?;
  let schema = doc
    .get("schema")
    .and_then(Value::as_str)
    .unwrap_or("(none)");
  if !BOARD_SCHEMAS.contains(&schema) {
    return Err(unreadable(format!(
      "board schema `{schema}` is not one this build reads ({})",
      BOARD_SCHEMAS.join(", ")
    )));
  }
  let node = doc
    .get("node")
    .cloned()
    .ok_or_else(|| unreadable("missing `node`".to_string()))?;
  serde_json::from_value(node).map_err(|e| unreadable(format!("`node`: {e}")))
}

/// The status Claude Code writes for a session between turns with nothing
/// running: the one reading of it, for a row's state and for `running_idle`.
pub const IDLE: &str = "idle";

/// The row's state, most decisive first.
///
/// **ANY STATUS BUT `idle` IS BUSY**, so a status Claude Code adds later still
/// renders, and the row keeps it verbatim beside this.
pub fn state_of(alive: bool, paused: bool, heavy: bool, claude_status: &str) -> State {
  if !alive {
    State::Gone
  } else if paused {
    State::Paused
  } else if heavy {
    State::Heavy
  } else if claude_status == IDLE {
    State::Idle
  } else {
    State::Busy
  }
}

/// The estate from what was gathered. Pure.
pub fn join(gathered: Gathered, now: OffsetDateTime) -> EstateStatus {
  let Gathered {
    host,
    sessions,
    liveness,
    projects,
    records,
    census,
    usage,
    slots,
    no_sessions_dir,
    mut unreadable,
  } = gathered;
  let starts = match liveness {
    Some(Ok(starts)) => Some(starts),
    Some(Err(u)) => {
      unreadable.push(u);
      None
    }
    None => None,
  };
  // The desk is read from the sessions and their starts already gathered, so
  // the orphaned state answers to the same liveness every session row does.
  let desk = crate::seat::desk_given(&slots, |id| {
    let starts = starts.as_ref()?;
    let live = |s: &ClaudeSession| alive(s, starts);
    Some(live_first(&sessions, id, live).is_some_and(live))
  });
  // A liveness read that could not answer leaves liveness unknown, which renders
  // as alive: the failure is listed, and nobody is called gone on it.
  let runs = |s: &ClaudeSession| starts.as_ref().is_none_or(|st| alive(s, st));
  // **THE HOLDER IS NAMED BY ITS SESSION AS IT IS NOW** (issue I86c2768): the
  // session file that made the desk worn gives `controller` its name and pid,
  // so every face names the session that `control take` knows by its id.
  let holder = match &desk {
    crate::seat::Desk::Worn(record) => live_first(&sessions, &record.session_id, runs),
    crate::seat::Desk::Free | crate::seat::Desk::Orphaned(_) => None,
  }
  .map(|s| (s.name.clone(), s.pid));
  let running_idle = slots::running_idle_value(&slots, |by| {
    live_first(&sessions, by, runs)
      .filter(|s| s.status == IDLE && runs(s))
      .map(|s| s.name.clone())
  });
  let held_by = slots.held_by();
  let running_by = slots.running_by();
  // `recent` keeps the hour back from this one reading of the clock (D42).
  let since = now - time::Duration::seconds(slots::RECENT_SECONDS);
  let mut rows: Vec<SessionRow> = sessions
    .into_iter()
    .map(|session| {
      let is_alive = runs(&session);
      let at = projects.get(&session.cwd).cloned().flatten();
      let board = at.as_ref().and_then(|p| {
        p.boards
          .iter()
          .find(|b| b.session_id.as_deref() == Some(session.session_id.as_str()))
      });
      let record = records.get(&session.session_id);
      let (line, line_is_wip, line_at) = match (board, record) {
        (Some(b), _) => (Some(b.focus.clone()), false, None),
        (None, Some(r)) => (Some(r.wip.clone()), true, r.wip_at.clone()),
        (None, None) => (None, false, None),
      };
      let held = held_by
        .get(&session.session_id)
        .cloned()
        .unwrap_or_default();
      SessionRow {
        state: state_of(
          is_alive,
          board.is_some_and(|b| b.status == "paused"),
          // AC-04.6: a session holding a running slot in any lane is heavy.
          running_by.contains(&session.session_id),
          &session.status,
        ),
        node: board.map(|b| b.moniker.clone()),
        claims: board.map(|b| b.claims.clone()).unwrap_or_default(),
        worktree: at.as_ref().is_some_and(|p| p.worktree),
        project: at.map(|p| ProjectRef {
          root: p.root,
          name: p.name,
        }),
        session_id: session.session_id,
        name: session.name,
        pid: session.pid,
        claude_status: session.status,
        started_at: session.started_at,
        updated_at: session.updated_at,
        slots: held,
        line,
        line_is_wip,
        line_at,
      }
    })
    .collect();
  rows.sort_by(|a, b| {
    let key = |r: &SessionRow| {
      (
        r.project.is_none(),
        r.project.as_ref().map(|p| p.name.to_lowercase()),
      )
    };
    key(a).cmp(&key(b)).then_with(|| a.name.cmp(&b.name))
  });
  EstateStatus {
    schema: STATUS_SCHEMA.to_string(),
    host,
    version: crate::VERSION.to_string(),
    taken_at: iso(now).unwrap_or_default(),
    census,
    controller: slots::controller_value(
      &slots,
      holder.as_ref().map(|(name, pid)| (name.as_str(), *pid)),
    ),
    controller_unreadable: slots::controller_unreadable_value(&slots),
    controller_orphaned: crate::seat::orphaned_value(&desk),
    running_idle,
    no_sessions_dir: no_sessions_dir.map_or(
      Value::Null,
      |(path, configured)| json!({ "path": path.display().to_string(), "configured": configured }),
    ),
    lanes: slots::lanes_value(&slots),
    queue: slots::queue_value(&slots),
    recent: slots::recent_value(&slots, |at| at >= since),
    holds: slots::holds_value(&slots),
    usage,
    sessions: rows,
    unreadable,
  }
}

/// The main checkout a git worktree at `root` belongs to, read from its `.git`
/// file and the git dir's `commondir`. Reads files only; runs no git.
pub fn main_checkout(root: &Path) -> Option<PathBuf> {
  let dotgit = std::fs::read_to_string(root.join(".git")).ok()?;
  let gitdir = root.join(dotgit.strip_prefix("gitdir:")?.trim());
  let common = std::fs::read_to_string(gitdir.join("commondir")).ok()?;
  let common = std::fs::canonicalize(gitdir.join(common.trim())).ok()?;
  common.parent().map(Path::to_path_buf)
}

/// Every board header under the project, and every board it could not read.
fn read_boards(root: &Path, unreadable: &mut Vec<Unreadable>) -> Vec<BoardHeader> {
  let Ok(entries) = std::fs::read_dir(root.join("intent").join("whiteboard")) else {
    return Vec::new();
  };
  let mut paths: Vec<PathBuf> = entries
    .filter_map(Result::ok)
    .map(|e| e.path().join("board.json"))
    .filter(|p| p.is_file())
    .collect();
  paths.sort();
  paths
    .into_iter()
    .filter_map(|path| {
      let read = std::fs::read_to_string(&path).map_err(|e| Unreadable {
        path: path.display().to_string(),
        why: e.to_string(),
        pid: None,
      });
      match read.and_then(|text| parse_board_header(&path, &text)) {
        Ok(header) => Some(header),
        Err(u) => {
          unreadable.push(u);
          None
        }
      }
    })
    .collect()
}

/// The project a cwd stands in, folded out of a worktree, with whether it
/// was one; `Err` when a project is there and could not be opened.
fn locate(cwd: &Path) -> Result<Option<(Project, bool)>, ProjectError> {
  let project = match Project::discover(cwd) {
    Ok(project) => project,
    Err(ProjectError::NotFound(_)) => return Ok(None),
    Err(e) => return Err(e),
  };
  Ok(Some(
    match main_checkout(project.root()).map(|main| Project::open(&main)) {
      Some(Ok(main)) => (main, true),
      _ => (project, false),
    },
  ))
}

fn name_of(project: &Project) -> String {
  project
    .directory_name()
    .unwrap_or_else(|| project.root().display().to_string())
}

/// The name of the project a cwd stands in, for the census. A project that
/// cannot be opened counts as none: the session rows list it unreadable.
fn project_name_at(cwd: &Path) -> Option<String> {
  locate(cwd).ok().flatten().map(|(p, _)| name_of(&p))
}

/// The project a cwd stands in, folded out of a worktree.
pub(crate) fn project_at(cwd: &Path, unreadable: &mut Vec<Unreadable>) -> Option<ProjectAt> {
  let (project, worktree) = match locate(cwd) {
    Ok(found) => found?,
    Err(e) => {
      unreadable.push(Unreadable {
        path: cwd.display().to_string(),
        why: e.to_string(),
        pid: None,
      });
      return None;
    }
  };
  let root = project.root().to_path_buf();
  Some(ProjectAt {
    name: name_of(&project),
    boards: read_boards(&root, unreadable),
    worktree,
    root,
  })
}

/// Every session file under `claude_dir`, and every one it could not read.
///
/// **AN ABSENT DIRECTORY IS AN ERROR, NEVER AN EMPTY LIST** (issue 0680): an
/// empty list reads every live session as gone, so a status would draw a live
/// controller orphaned and a prune would remove every session's record. Each
/// caller says what the absence means to it.
fn read_sessions(
  claude_dir: &Path,
  unreadable: &mut Vec<Unreadable>,
) -> Result<Vec<ClaudeSession>, EstateError> {
  let dir = sessions_dir(claude_dir);
  let entries = match std::fs::read_dir(&dir) {
    Ok(entries) => entries,
    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
      return Err(EstateError::NoSessionsDir {
        path: dir,
        configured: crate::userstate::claude_dir_configured(),
      });
    }
    Err(cause) => return Err(EstateError::Unlistable { path: dir, cause }),
  };
  let mut paths: Vec<PathBuf> = entries
    .filter_map(Result::ok)
    .map(|e| e.path())
    .filter(|p| p.extension().is_some_and(|x| x == "json"))
    .collect();
  paths.sort();
  Ok(
    paths
      .into_iter()
      .filter_map(|path| {
        let read = std::fs::read_to_string(&path).map_err(|e| Unreadable {
          path: path.display().to_string(),
          why: e.to_string(),
          pid: None,
        });
        match read.and_then(|text| parse_session(&path, &text)) {
          Ok(session) => Some(session),
          Err(u) => {
            unreadable.push(u);
            None
          }
        }
      })
      .collect(),
  )
}

fn pids_of(sessions: &[ClaudeSession]) -> Vec<u32> {
  sessions.iter().map(|s| s.pid).collect()
}

fn read_host() -> Result<String, Unreadable> {
  let unreadable = |why: String| Unreadable {
    path: UNAME.to_string(),
    why,
    pid: None,
  };
  let out = Command::new(UNAME)
    .arg("-n")
    .output()
    .map_err(|e| unreadable(format!("`{UNAME}` could not run: {e}")))?;
  let host = String::from_utf8_lossy(&out.stdout).trim().to_string();
  if out.status.success() && !host.is_empty() {
    Ok(host)
  } else {
    Err(unreadable(format!("`{UNAME} -n` named no host")))
  }
}

/// Intent's own records, keyed by session id, and every one it could not read.
fn read_records(dirs: &Dirs, unreadable: &mut Vec<Unreadable>) -> BTreeMap<String, WipRecord> {
  record_paths(dirs)
    .into_iter()
    .filter_map(|(session_id, path)| {
      let unread = |why: String| Unreadable {
        path: path.display().to_string(),
        why,
        pid: None,
      };
      let parsed = std::fs::read_to_string(&path)
        .map_err(|e| unread(e.to_string()))
        .and_then(|text| {
          serde_json::from_str::<WipRecord>(&text).map_err(|e| unread(format!("not a record: {e}")))
        })
        .and_then(|r| {
          if r.schema == RECORD_SCHEMA {
            Ok(WipRecord {
              wip_at: stamped_at(&path),
              ..r
            })
          } else {
            Err(unread(format!(
              "record schema `{}` is not `{RECORD_SCHEMA}`",
              r.schema
            )))
          }
        });
      match parsed {
        Ok(record) => Some((session_id, record)),
        Err(u) => {
          unreadable.push(u);
          None
        }
      }
    })
    .collect()
}

/// `<session-id>.json` under the estate directory, skipping a write's temp file.
///
/// **A FILE IS A SESSION RECORD ONLY WHEN ITS STEM IS A SESSION ID IN THE UUID
/// FORM** (issue I2b4e015): other files share this directory, eg the estate's
/// todo view, and [`prune`] deletes each record whose session is gone, so it
/// must delete only what it can prove is a record. [`wip`] writes a record
/// only under such an id, so every record it writes is read here.
fn record_paths(dirs: &Dirs) -> Vec<(String, PathBuf)> {
  let Ok(entries) = std::fs::read_dir(estate_dir(dirs)) else {
    return Vec::new();
  };
  let mut paths: Vec<(String, PathBuf)> = entries
    .filter_map(Result::ok)
    .map(|e| e.path())
    .filter_map(|path| {
      let id = path
        .file_name()?
        .to_str()?
        .strip_suffix(".json")?
        .to_string();
      is_record_session_id(&id).then_some((id, path))
    })
    .collect();
  paths.sort();
  paths
}

fn valid_session_id(id: &str) -> bool {
  !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// A session id in the form Claude Code gives every session, eg
/// `dfa4c175-e7e5-44cc-836b-a7c0b0461ec7`: five groups of lowercase hex, of 8,
/// 4, 4, 4 and 12 digits, joined by dashes. The one form a session record is
/// written and read under ([`record_paths`]).
fn is_record_session_id(id: &str) -> bool {
  const GROUPS: [usize; 5] = [8, 4, 4, 4, 12];
  let groups: Vec<&str> = id.split('-').collect();
  groups.len() == GROUPS.len()
    && groups.iter().zip(GROUPS).all(|(g, n)| {
      g.len() == n
        && g
          .chars()
          .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
    })
}

/// The estate on this host. Reads only: no store is opened and nothing is
/// written, so a reader never disturbs the sessions it reports.
pub fn status(dirs: &Dirs, claude_dir: &Path) -> Result<EstateStatus, EstateError> {
  status_with(dirs, claude_dir, Held::default())
}

/// What only a long-lived reader holds, and so only intentd hands over: the
/// census ring and the last endpoint reading, both taken on its census tick.
#[derive(Debug, Clone, Default)]
pub struct Held {
  pub history: Vec<census::Sample>,
  pub endpoint: usage::Reading,
}

/// [`status`] with what a long-lived caller held.
pub fn status_with(
  dirs: &Dirs,
  claude_dir: &Path,
  held: Held,
) -> Result<EstateStatus, EstateError> {
  let mut unreadable = Vec::new();
  let host = read_host().map_err(|u| unreadable.push(u)).ok();
  // **A STATUS WITH NO SESSIONS DIRECTORY NAMES IT AND CALLS NOBODY GONE**
  // (issue 0680): liveness stays unknown, which the desk reads as worn, so a
  // read from an environment naming the wrong directory never draws a live
  // controller ORPHANED.
  let (sessions, liveness, no_sessions_dir) = match read_sessions(claude_dir, &mut unreadable) {
    Ok(sessions) => {
      let liveness = Some(read_liveness(&pids_of(&sessions)));
      (sessions, liveness, None)
    }
    Err(EstateError::NoSessionsDir { path, configured }) => {
      (Vec::new(), None, Some((path, configured)))
    }
    Err(e) => return Err(e),
  };
  let cwds: BTreeSet<PathBuf> = sessions.iter().map(|s| s.cwd.clone()).collect();
  let projects = cwds
    .into_iter()
    .map(|cwd| {
      let at = project_at(&cwd, &mut unreadable);
      (cwd, at)
    })
    .collect();
  let records = read_records(dirs, &mut unreadable);
  let census = census::read(dirs, held.history, &mut unreadable);
  let usage = usage::resolve(&held.endpoint, dirs, &mut unreadable);
  let mut slots = slots::read(dirs, &mut unreadable);
  slots.recent = slots::read_recent(dirs, &mut unreadable);
  Ok(join(
    Gathered {
      host,
      sessions,
      liveness,
      projects,
      records,
      census,
      usage,
      slots,
      no_sessions_dir,
      unreadable,
    },
    clock::now(),
  ))
}

/// [`status`] over the operator's own directories: the one place the CLI's
/// facade and intentd's [`crate::wire::Op::EstateStatus`] both resolve them,
/// so the two faces cannot read two different estates.
pub fn host_status() -> Result<EstateStatus, EstateError> {
  host_status_with(Held::default())
}

/// [`host_status`] with what intentd held.
pub fn host_status_with(held: Held) -> Result<EstateStatus, EstateError> {
  let dirs = crate::userstate::dirs()?;
  let claude = crate::userstate::claude_dir()?;
  status_with(&dirs, &claude, held)
}

/// [`prune`] over the operator's own directories, for intentd's census tick
/// (vc decision 73: a gone session's WIP record is reaped there).
pub fn host_prune() -> Result<Pruned, EstateError> {
  let dirs = crate::userstate::dirs()?;
  let claude = crate::userstate::claude_dir()?;
  prune(&dirs, &claude)
}

/// [`wip`] under the operator's own directories, for the CLI's verb and the
/// facade, so neither resolves them.
pub fn host_wip(session_id: &str, line: Option<&str>) -> Result<WipWritten, EstateError> {
  wip(&crate::userstate::dirs()?, session_id, line)
}

/// [`census::watch`] under the operator's own directories.
pub fn host_census_watch(class: &str, pattern: &str) -> Result<PathBuf, EstateError> {
  census::watch(&crate::userstate::dirs()?, class, pattern)
}

/// [`census::unwatch`] under the operator's own directories.
pub fn host_census_unwatch(class: &str) -> Result<bool, EstateError> {
  census::unwatch(&crate::userstate::dirs()?, class)
}

/// The operator's state and Claude directories, for the slot verbs: the one
/// place they resolve, so the CLI and the facade cannot write two estates.
pub fn host_slot_dirs() -> Result<(Dirs, PathBuf), EstateError> {
  Ok((crate::userstate::dirs()?, crate::userstate::claude_dir()?))
}

/// The estate's todo view on this host, read now from its project registry
/// (STae4f787, [`todo::read`]). It writes nothing.
pub fn host_todo() -> Result<todo::EstateTodo, EstateError> {
  Ok(todo::read(&crate::userstate::project_registry()?)?)
}

/// `estate todo update` on this host for the session `session_id`, read as
/// the slot verbs read their caller, so only the Desk writes ([`todo::update`]).
pub fn host_todo_update(session_id: &str) -> Result<todo::Updated, EstateError> {
  let (dirs, claude) = host_slot_dirs()?;
  let caller = slots::caller(&claude, session_id, None)?;
  Ok(todo::update(
    &dirs,
    &caller,
    &crate::userstate::project_registry()?,
  )?)
}

/// `estate todo done <project>:<spec>` on this host ([`todo::done`]): the
/// command that closes the record in its own project. It writes nothing.
pub fn host_todo_done(project: &str, spec: &str) -> Result<todo::DoneThere, EstateError> {
  Ok(todo::done(
    &crate::userstate::project_registry()?,
    project,
    spec,
  )?)
}

/// The view file this host's Desk last wrote, as intentd serves it at
/// `/estate/todo` ([`todo::served`]).
pub fn host_todo_served() -> Result<todo::ServedView, EstateError> {
  Ok(todo::served(&crate::userstate::dirs()?)?)
}

/// What `intent estate slots pending` answers (STae4f787, WP bdd64f8e): the
/// asks waiting for the Desk, and the estate's todo view brought up to date.
#[derive(Debug)]
pub struct SlotsPending {
  /// The asks waiting for the Desk, oldest first. `None` when the session
  /// does not hold it, and then nothing else was read or written.
  pub asks: Option<Vec<slots::Request>>,
  /// Each slot file that would not parse, as the refusal a slot verb gives for
  /// it, so its words and its remedy are the slots' own.
  pub unreadable: Vec<slots::SlotError>,
  /// The Desk's update of the estate's todo view: `None` for any other
  /// session, else what it wrote or why it wrote nothing.
  pub todo: Option<Result<todo::Updated, EstateError>>,
}

/// `slots pending`, then, for the session that holds the Desk, the estate's
/// todo update.
///
/// **ONE FUNCTION, SO THE PROMPT HOOK'S TEXT DOES NOT CHANGE** (vc, 2026-12-01,
/// on hv's approval of the hook's run). The hook already runs `intent estate
/// slots pending` at every prompt, and brew's binary answers it as it always
/// has, so the update reaches the Desk's prompts with the release that carries
/// it and breaks nothing before. The update is [`todo::update`] itself, so
/// there is no second path to the view file, and it runs only where
/// [`slots::pending`] found the Desk, so every other session still pays one
/// small read.
///
/// **THE REGISTRY IS RESOLVED INSIDE THE UPDATE** (vc, 2026-12-01): `registry`
/// is asked only for the Desk, and a failure to resolve it is the update's
/// failure, in [`SlotsPending::todo`], so the asks are still answered and the
/// failure reaches the Desk with them.
pub fn slots_pending(
  dirs: &Dirs,
  claude_dir: &Path,
  registry: impl FnOnce() -> Result<PathBuf, crate::userstate::UserStateError>,
  session_id: &str,
) -> SlotsPending {
  let mut unreadable = Vec::new();
  let asks = slots::pending(dirs, session_id, &mut unreadable);
  let todo = asks
    .is_some()
    .then(|| -> Result<todo::Updated, EstateError> {
      let caller = slots::caller(claude_dir, session_id, None)?;
      Ok(todo::update(dirs, &caller, &registry()?)?)
    });
  SlotsPending {
    asks,
    unreadable: unreadable
      .into_iter()
      .map(slots::unreadable_request)
      .collect(),
    todo,
  }
}

/// [`slots_pending`] on this host's own directories and project registry.
pub fn host_slots_pending(session_id: &str) -> Result<SlotsPending, EstateError> {
  let (dirs, claude) = host_slot_dirs()?;
  Ok(slots_pending(
    &dirs,
    &claude,
    crate::userstate::project_registry,
    session_id,
  ))
}

/// [`coordinator::init`] from the running install's templates (ST0086
/// AC-04.5), `version` being the running tool's.
pub fn host_coordinator_init(
  dir: &Path,
  version: &str,
) -> Result<Vec<coordinator::Rendered>, EstateError> {
  let home = crate::install::home().map_err(coordinator::InitError::from)?;
  Ok(coordinator::init(dir, &home, version)?)
}

/// The Desk on this host (ST0092 WP-08): the control record read with the
/// session files, as free, worn or orphaned. Nothing is stored about it.
pub fn host_desk() -> Result<crate::seat::Desk, EstateError> {
  let (dirs, claude) = host_slot_dirs()?;
  let mut ignored = Vec::new();
  Ok(crate::seat::desk(
    &slots::read(&dirs, &mut ignored),
    &claude,
  ))
}

/// What a pickup by `session_id` says about the desk (ST0092 AC-08.3), read
/// once from the control record and the session files: `None` when it does not
/// wear the desk, and [`crate::seat::PickupDesk::Unreadable`] when that cannot
/// be told.
pub fn host_pickup_desk(session_id: &str) -> Option<crate::seat::PickupDesk> {
  pickup_desk(session_id)
    .unwrap_or_else(|e| Some(crate::seat::PickupDesk::Unreadable { why: e.to_string() }))
}

fn pickup_desk(session_id: &str) -> Result<Option<crate::seat::PickupDesk>, EstateError> {
  let (dirs, claude) = host_slot_dirs()?;
  let mut unreadable = Vec::new();
  let slots = slots::read(&dirs, &mut unreadable);
  if !crate::seat::wears(&crate::seat::desk(&slots, &claude), session_id) {
    return Ok(None);
  }
  Ok(Some(crate::seat::PickupDesk::Wears {
    duties: host_duties()?,
    asks: slots::waiting(&slots)
      .into_iter()
      .map(|r| r.ask.record.clone())
      .collect(),
    unreadable,
  }))
}

/// The controller's duties from the running install's template (ST0092
/// AC-08.1), the text `intent estate init` puts in a coordinator's AGENTS.md.
pub fn host_duties() -> Result<String, EstateError> {
  let home = crate::install::home().map_err(coordinator::InitError::from)?;
  Ok(coordinator::duties(&home)?)
}

/// How many slot requests are running now, for intentd's census ring.
pub fn host_slots_running() -> Result<u32, EstateError> {
  let mut ignored = Vec::new();
  let running = slots::read(&crate::userstate::dirs()?, &mut ignored).running();
  Ok(u32::try_from(running).unwrap_or(u32::MAX))
}

/// The 1-minute load for [`slots::grant`]'s load admission.
pub fn host_load1() -> Result<f64, Unreadable> {
  census::load1()
}

/// [`usage::report`] under the operator's own directories.
pub fn host_statusline_report(text: &str) -> Result<Option<PathBuf>, EstateError> {
  usage::report(&crate::userstate::dirs()?, text)
}

/// One endpoint reading over the operator's Claude directory, for intentd's
/// census tick.
pub fn host_endpoint() -> Result<usage::Endpoint, EstateError> {
  Ok(usage::read_endpoint(
    &usage::EndpointTools::host(),
    &crate::userstate::claude_dir()?,
    crate::userstate::claude_dir_configured(),
  ))
}

/// Keeps what intentd holds of the endpoint just after a read, with the wait
/// before the next, under the operator's own directories (issue 0691). The
/// file's modification time is when that wait began.
pub fn host_keep_endpoint(
  carried: &usage::Endpoint,
  wait: std::time::Duration,
) -> Result<PathBuf, EstateError> {
  usage::keep(&crate::userstate::dirs()?, &usage::to_keep(carried, wait))
}

/// What a starting intentd resumes of the endpoint from what it kept under
/// the operator's own directories, aged against the estate's clock; `None`
/// when it kept nothing. A file kept after the clock's reading, a clock set
/// back, has used none of its wait.
pub fn host_resume_endpoint() -> Result<Option<usage::Resumed>, EstateError> {
  let dirs = crate::userstate::dirs()?;
  let kept = usage::kept(&dirs).map_err(|u| EstateError::UnreadableKept {
    path: u.path,
    why: u.why,
  })?;
  Ok(kept.map(|(k, kept_at)| {
    let elapsed = u64::try_from((clock::now() - kept_at).whole_seconds()).unwrap_or(0);
    usage::resume(&k, std::time::Duration::from_secs(elapsed))
  }))
}

/// Writes this session's WIP line, or with `None` removes its record.
///
/// Written whole by atomic rename, by the session it names alone.
pub fn wip(dirs: &Dirs, session_id: &str, line: Option<&str>) -> Result<WipWritten, EstateError> {
  if !is_record_session_id(session_id) {
    return Err(EstateError::BadSessionId {
      session_id: session_id.to_string(),
    });
  }
  let path = estate_dir(dirs).join(format!("{session_id}.json"));
  let Some(line) = line else {
    return match std::fs::remove_file(&path) {
      Ok(()) => Ok(WipWritten {
        path,
        cleared: true,
      }),
      Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(WipWritten {
        path,
        cleared: true,
      }),
      Err(cause) => Err(EstateError::Unremovable { path, cause }),
    };
  };
  if line.trim().is_empty() {
    return Err(EstateError::BadLine {
      why: "is empty".to_string(),
    });
  }
  if line.contains(['\n', '\r']) {
    return Err(EstateError::BadLine {
      why: "spans more than one line".to_string(),
    });
  }
  let record = WipRecord {
    schema: RECORD_SCHEMA.to_string(),
    session_id: session_id.to_string(),
    wip: line.to_string(),
    wip_at: None,
  };
  let mut text = serde_json::to_string_pretty(&record).map_err(|e| EstateError::Unwritable {
    path: path.clone(),
    cause: WriteError::Io {
      path: path.display().to_string(),
      source: std::io::Error::other(e),
    },
  })?;
  text.push('\n');
  let written = estate_dir(dirs);
  std::fs::create_dir_all(&written)
    .map_err(|e| WriteError::Io {
      path: written.display().to_string(),
      source: e,
    })
    .and_then(|()| write_atomically(&path, text.as_bytes()))
    .map_err(|cause| EstateError::Unwritable {
      path: path.clone(),
      cause,
    })?;
  Ok(WipWritten {
    path,
    cleared: false,
  })
}

/// The session ids whose records must stay: every live session's, and every
/// session whose file could not be read but names an id, since nobody can say
/// it is gone.
pub fn kept_ids(
  sessions: &[ClaudeSession],
  starts: &BTreeMap<u32, String>,
  unparsed: &[String],
) -> BTreeSet<String> {
  sessions
    .iter()
    .filter(|s| alive(s, starts))
    .map(|s| s.session_id.clone())
    .chain(unparsed.iter().cloned())
    .collect()
}

/// Removes Intent's own records for sessions that are gone. Claude Code's
/// files are never touched.
pub fn prune(dirs: &Dirs, claude_dir: &Path) -> Result<Pruned, EstateError> {
  let mut unreadable = Vec::new();
  // **NO SESSIONS DIRECTORY REMOVES NOTHING** (issue 0680): it read as no
  // sessions, so every record was a gone session's and was removed. Unset and
  // absent is a host Claude Code never ran on, quiet and with nothing to do;
  // set and absent is the variable naming the wrong place, refused.
  let sessions = match read_sessions(claude_dir, &mut unreadable) {
    Ok(sessions) => sessions,
    Err(EstateError::NoSessionsDir {
      configured: false, ..
    }) => {
      return Ok(Pruned {
        removed: Vec::new(),
      });
    }
    Err(e) => return Err(e),
  };
  let starts =
    read_liveness(&pids_of(&sessions)).map_err(|u| EstateError::NoLiveness { why: u.why })?;
  let unparsed: Vec<String> = unreadable
    .iter()
    .filter_map(|u| std::fs::read_to_string(&u.path).ok())
    .filter_map(|text| serde_json::from_str::<Value>(&text).ok())
    .filter_map(|doc| {
      doc
        .get("sessionId")
        .and_then(Value::as_str)
        .map(str::to_string)
    })
    .collect();
  let kept = kept_ids(&sessions, &starts, &unparsed);
  let mut removed = Vec::new();
  for (session_id, path) in record_paths(dirs) {
    if kept.contains(&session_id) {
      continue;
    }
    std::fs::remove_file(&path).map_err(|cause| EstateError::Unremovable {
      path: path.clone(),
      cause,
    })?;
    removed.push(path);
  }
  Ok(Pruned { removed })
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  /// Session ids in the form Claude Code gives a session, the one form a
  /// session record is written and read under (issue I2b4e015).
  const WRITER: &str = "0a1b2c3d-0000-4000-8000-000000000001";
  const GONE: &str = "0a1b2c3d-0000-4000-8000-000000000002";
  const CONTROLLER: &str = "0a1b2c3d-0000-4000-8000-000000000003";

  fn session(pid: u32, id: &str, cwd: &str, status: &str) -> ClaudeSession {
    ClaudeSession {
      path: PathBuf::from(format!("/c/sessions/{pid}.json")),
      pid,
      proc_start: "Sat Oct 24 05:28:00 2026".to_string(),
      session_id: id.to_string(),
      cwd: PathBuf::from(cwd),
      name: format!("s-{pid}"),
      status: status.to_string(),
      started_at: "2026-10-24T05:28:00.000Z".to_string(),
      updated_at: "2026-10-24T13:00:00.000Z".to_string(),
    }
  }

  fn board(moniker: &str, id: &str, status: &str) -> BoardHeader {
    BoardHeader {
      moniker: moniker.to_string(),
      session_id: Some(id.to_string()),
      status: status.to_string(),
      focus: format!("{moniker}'s focus"),
      claims: vec!["ST0086/01".to_string()],
    }
  }

  fn project(root: &str, boards: Vec<BoardHeader>) -> Option<ProjectAt> {
    Some(ProjectAt {
      root: PathBuf::from(root),
      name: Path::new(root)
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned(),
      worktree: false,
      boards,
    })
  }

  fn starts(pids: &[u32]) -> Option<Result<BTreeMap<u32, String>, Unreadable>> {
    Some(Ok(
      pids
        .iter()
        .map(|p| (*p, "Sat Oct 24 05:28:00 2026".to_string()))
        .collect(),
    ))
  }

  fn now() -> OffsetDateTime {
    time::macros::datetime!(2026-10-24 14:00:00 UTC)
  }

  fn row<'a>(status: &'a EstateStatus, id: &str) -> &'a SessionRow {
    status
      .sessions
      .iter()
      .find(|r| r.session_id == id)
      .expect("row")
  }

  #[test]
  fn a_session_file_missing_a_pinned_field_is_unreadable_and_names_it() {
    let text = r#"{"pid": 7, "sessionId": "a", "cwd": "/p", "name": "n", "status": "idle", "startedAt": 1, "updatedAt": 2}"#;
    let err = parse_session(Path::new("/c/sessions/7.json"), text).unwrap_err();
    assert_eq!(err.why, "missing `procStart`");
    assert_eq!(err.pid, Some(7));
  }

  #[test]
  fn epoch_milliseconds_become_iso_utc_stamps() {
    assert_eq!(
      iso_ms(1792850200406).as_deref(),
      Some("2026-10-24T13:56:40.406Z")
    );
  }

  #[test]
  fn ps_output_is_read_by_pid_with_spaces_squeezed() {
    let parsed = parse_ps("89875 Sat Oct 24 05:27:40 2026    \n 9208 Sat Oct  4 01:02:03 2026\n");
    assert_eq!(
      parsed.get(&89875).map(String::as_str),
      Some("Sat Oct 24 05:27:40 2026")
    );
    assert_eq!(
      parsed.get(&9208).map(String::as_str),
      Some("Sat Oct 4 01:02:03 2026")
    );
  }

  #[test]
  fn the_proc_stat_start_time_is_read_after_the_last_paren() {
    let line = "692155 (claude (x) y) S 1 692155 692155 0 -1 4194560 1 2 3 4 5 6 7 8 20 0 12 0 12448223 1000 99";
    assert_eq!(parse_proc_stat(line).as_deref(), Some("12448223"));
    assert_eq!(parse_proc_stat("no paren here"), None);
  }

  #[test]
  fn this_process_reads_as_alive_through_its_own_start_time() {
    let pid = std::process::id();
    let start = proc_start_of(pid)
      .unwrap()
      .expect("this process is running");
    let mut me = session(pid, "me", "/x", "busy");
    me.proc_start = start.clone();
    assert!(alive(&me, &BTreeMap::from([(pid, start)])));
  }

  #[test]
  fn a_reused_pid_is_gone() {
    let s = session(7, "a", "/p", "busy");
    let other_start = BTreeMap::from([(7, "Fri Oct 23 01:00:00 2026".to_string())]);
    assert!(!alive(&s, &other_start));
  }

  #[test]
  fn the_state_order_is_gone_paused_heavy_busy_idle() {
    assert_eq!(state_of(false, true, true, "busy"), State::Gone);
    assert_eq!(state_of(true, true, true, "busy"), State::Paused);
    assert_eq!(state_of(true, false, true, "idle"), State::Heavy);
    assert_eq!(state_of(true, false, false, "idle"), State::Idle);
    assert_eq!(state_of(true, false, false, "shell"), State::Busy);
  }

  #[test]
  fn a_board_whose_session_id_matches_supplies_node_focus_and_claims() {
    let status = join(
      Gathered {
        sessions: vec![session(7, "a", "/p/Intent", "idle")],
        liveness: starts(&[7]),
        projects: BTreeMap::from([(
          PathBuf::from("/p/Intent"),
          project("/p/Intent", vec![board("cc", "a", "active")]),
        )]),
        ..Gathered::default()
      },
      now(),
    );
    let r = row(&status, "a");
    assert_eq!(r.node.as_deref(), Some("cc"));
    assert_eq!(r.line.as_deref(), Some("cc's focus"));
    assert!(!r.line_is_wip);
    assert_eq!(r.claims, vec!["ST0086/01".to_string()]);
    assert_eq!(r.state, State::Idle);
  }

  #[test]
  fn a_paused_board_renders_paused() {
    let status = join(
      Gathered {
        sessions: vec![session(7, "a", "/p/Intent", "busy")],
        liveness: starts(&[7]),
        projects: BTreeMap::from([(
          PathBuf::from("/p/Intent"),
          project("/p/Intent", vec![board("cc", "a", "paused")]),
        )]),
        ..Gathered::default()
      },
      now(),
    );
    assert_eq!(row(&status, "a").state, State::Paused);
  }

  #[test]
  fn an_unknown_claude_status_is_busy_and_kept_verbatim() {
    let status = join(
      Gathered {
        sessions: vec![session(7, "a", "/x", "shell")],
        liveness: starts(&[7]),
        ..Gathered::default()
      },
      now(),
    );
    let r = row(&status, "a");
    assert_eq!(r.state, State::Busy);
    assert_eq!(r.claude_status, "shell");
  }

  #[test]
  fn a_boardless_session_shows_its_wip_record() {
    let record = WipRecord {
      schema: RECORD_SCHEMA.to_string(),
      session_id: "a".to_string(),
      wip: "sorting the estate".to_string(),
      wip_at: Some("2026-10-24T13:00:00.000Z".to_string()),
    };
    let status = join(
      Gathered {
        sessions: vec![session(7, "a", "/x", "idle")],
        liveness: starts(&[7]),
        records: BTreeMap::from([("a".to_string(), record)]),
        ..Gathered::default()
      },
      now(),
    );
    let r = row(&status, "a");
    assert_eq!(r.line.as_deref(), Some("sorting the estate"));
    assert!(r.line_is_wip);
    assert_eq!(r.line_at.as_deref(), Some("2026-10-24T13:00:00.000Z"));
    assert!(r.project.is_none());
  }

  #[test]
  fn a_failed_ps_is_unreadable_and_calls_nobody_gone() {
    let status = join(
      Gathered {
        sessions: vec![session(7, "a", "/x", "idle")],
        liveness: Some(Err(liveness_unreadable(
          "`/bin/ps` could not run".to_string(),
        ))),
        ..Gathered::default()
      },
      now(),
    );
    assert_eq!(row(&status, "a").state, State::Idle);
    assert_eq!(status.unreadable[0].path, LIVENESS_SOURCE);
  }

  #[test]
  fn a_dead_pid_is_gone() {
    let status = join(
      Gathered {
        sessions: vec![session(7, "a", "/x", "busy")],
        liveness: starts(&[]),
        ..Gathered::default()
      },
      now(),
    );
    assert_eq!(row(&status, "a").state, State::Gone);
  }

  #[test]
  fn rows_sort_by_project_then_name_with_no_project_last() {
    let status = join(
      Gathered {
        sessions: vec![
          session(3, "c", "/x", "idle"),
          session(2, "b", "/p/Laksa", "idle"),
          session(1, "a", "/p/Devbin", "idle"),
        ],
        liveness: starts(&[1, 2, 3]),
        projects: BTreeMap::from([
          (PathBuf::from("/p/Laksa"), project("/p/Laksa", vec![])),
          (PathBuf::from("/p/Devbin"), project("/p/Devbin", vec![])),
          (PathBuf::from("/x"), None),
        ]),
        ..Gathered::default()
      },
      now(),
    );
    let order: Vec<&str> = status
      .sessions
      .iter()
      .map(|r| r.session_id.as_str())
      .collect();
    assert_eq!(order, vec!["a", "b", "c"]);
  }

  #[test]
  fn every_boundary_key_is_present_from_wp_01() {
    let value = serde_json::to_value(join(Gathered::default(), now())).unwrap();
    for key in [
      "schema",
      "host",
      "version",
      "taken_at",
      "census",
      "controller",
      "lanes",
      "queue",
      "recent",
      "holds",
      "usage",
      "sessions",
      "unreadable",
    ] {
      assert!(value.get(key).is_some(), "missing `{key}`");
    }
    assert_eq!(value["schema"], STATUS_SCHEMA);
    assert_eq!(value["taken_at"], "2026-10-24T14:00:00.000Z");
    assert_eq!(
      value["census"],
      json!({ "load": [], "procs": [], "history": [] })
    );
    assert_eq!(
      value["usage"],
      json!({
        "source": null, "error": null, "read_at": null,
        "five_hour": null, "seven_day": null, "models": null
      })
    );
  }

  #[test]
  fn a_board_in_schema_3_0_is_read_and_another_schema_is_unreadable() {
    let node = r#""node": {"moniker": "vc", "name": "V", "role": "validation", "session_id": "a", "status": "active", "focus": "f", "claims": [], "heartbeat_at": "x"}"#;
    let old = format!(r#"{{"schema": "intent/board@3.0", "items": [], "messages": [], {node}}}"#);
    assert_eq!(
      parse_board_header(Path::new("b.json"), &old)
        .unwrap()
        .moniker,
      "vc"
    );
    let new = format!(r#"{{"schema": "intent/board@5.0", {node}}}"#);
    let err = parse_board_header(Path::new("b.json"), &new).unwrap_err();
    assert!(err.why.contains("`intent/board@5.0`"), "{}", err.why);
  }

  #[test]
  fn a_worktree_folds_to_its_main_checkout() {
    let tmp = tempfile::tempdir().unwrap();
    let main = tmp.path().join("Intent");
    let gitdir = main.join(".git/worktrees/wt-x");
    let wt = main.join("tmp/wt-x");
    std::fs::create_dir_all(&gitdir).unwrap();
    std::fs::create_dir_all(&wt).unwrap();
    std::fs::write(gitdir.join("commondir"), "../..\n").unwrap();
    std::fs::write(wt.join(".git"), format!("gitdir: {}\n", gitdir.display())).unwrap();
    assert_eq!(
      main_checkout(&wt),
      Some(std::fs::canonicalize(&main).unwrap())
    );
    assert_eq!(main_checkout(&main), None);
  }

  #[test]
  fn wip_writes_a_whole_record_and_clear_removes_it() {
    let tmp = tempfile::tempdir().unwrap();
    let dirs = Dirs::at_home(tmp.path());
    let written = wip(&dirs, WRITER, Some("measuring")).unwrap();
    let record: WipRecord =
      serde_json::from_str(&std::fs::read_to_string(&written.path).unwrap()).unwrap();
    assert_eq!(record.schema, RECORD_SCHEMA);
    assert_eq!(record.wip, "measuring");
    let text = std::fs::read_to_string(&written.path).unwrap();
    assert!(
      !text.contains("wip_at"),
      "the stamp is the mtime, never a field: {text}"
    );
    let mut unreadable = Vec::new();
    let read = read_records(&dirs, &mut unreadable);
    assert_eq!(read[WRITER].wip_at, stamped_at(&written.path));
    assert!(read[WRITER].wip_at.is_some());
    assert!(wip(&dirs, WRITER, None).unwrap().cleared);
    assert!(!written.path.exists());
  }

  #[test]
  fn wip_refuses_a_path_as_a_session_id_and_a_second_line() {
    let tmp = tempfile::tempdir().unwrap();
    let dirs = Dirs::at_home(tmp.path());
    assert!(matches!(
      wip(&dirs, "../x", Some("l")),
      Err(EstateError::BadSessionId { .. })
    ));
    // Issue I2b4e015: a name that is not a session id in Claude Code's form
    // gets no record, since no read would take it for one.
    assert!(matches!(
      wip(&dirs, "todo", Some("l")),
      Err(EstateError::BadSessionId { .. })
    ));
    assert!(!estate_dir(&dirs).join("todo.json").exists());
    assert!(matches!(
      wip(&dirs, WRITER, Some("one\ntwo")),
      Err(EstateError::BadLine { .. })
    ));
  }

  /// Issue I2b4e015: a prune beside the estate's todo view leaves the view,
  /// and still removes the record of a session that is gone. intentd prunes
  /// on each census tick, so a view it took for a record was gone within
  /// seconds of each write.
  #[test]
  fn issue_i2b4e015_a_prune_leaves_the_todo_view_and_removes_a_gone_record() {
    let tmp = tempfile::tempdir().unwrap();
    let dirs = Dirs::at_home(tmp.path());
    let claude = tmp.path().join(".claude");
    std::fs::create_dir_all(sessions_dir(&claude)).unwrap();
    let view = todo::file(&dirs);
    std::fs::create_dir_all(view.parent().unwrap()).unwrap();
    std::fs::write(&view, "{}\n").unwrap();
    let gone = wip(&dirs, GONE, Some("left behind")).unwrap().path;
    let pruned = prune(&dirs, &claude).unwrap();
    assert_eq!(pruned.removed, vec![gone.clone()]);
    assert!(!gone.exists(), "the gone session's record was not removed");
    assert!(view.exists(), "the prune removed the estate's todo view");
  }

  #[test]
  fn prune_keeps_live_and_unparsed_sessions_records() {
    let live = session(7, "live", "/x", "idle");
    let gone = session(8, "gone", "/x", "idle");
    let kept = kept_ids(
      &[live, gone],
      &BTreeMap::from([(7, squeeze("Sat Oct 24 05:28:00 2026"))]),
      &["unparsed".to_string()],
    );
    assert_eq!(
      kept,
      BTreeSet::from(["live".to_string(), "unparsed".to_string()])
    );
  }

  #[test]
  fn prune_removes_only_records_and_never_a_claude_code_file() {
    let tmp = tempfile::tempdir().unwrap();
    let dirs = Dirs::at_home(tmp.path());
    let claude = tmp.path().join(".claude");
    std::fs::create_dir_all(sessions_dir(&claude)).unwrap();
    let theirs = sessions_dir(&claude).join("999999.json");
    std::fs::write(&theirs, "{}").unwrap();
    let mine = wip(&dirs, GONE, Some("left behind")).unwrap().path;
    let pruned = prune(&dirs, &claude).unwrap();
    assert_eq!(pruned.removed, vec![mine.clone()]);
    assert!(!mine.exists());
    assert!(theirs.exists());
  }

  /// A host whose live controller is this test process, read through the slot
  /// verbs as a door reads it, then with its sessions directory gone.
  fn controller_then_no_sessions_dir() -> (tempfile::TempDir, Dirs, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let dirs = Dirs::at_home(tmp.path());
    let claude = tmp.path().join("claude");
    std::fs::create_dir_all(sessions_dir(&claude)).unwrap();
    let pid = std::process::id();
    let body = json!({
      "pid": pid,
      "sessionId": CONTROLLER,
      "cwd": "/",
      "name": "intent-vc",
      "status": "idle",
      "procStart": proc_start_of(pid).unwrap().unwrap(),
      "startedAt": 1_792_820_660_805_u64,
      "updatedAt": 1_792_848_120_372_u64,
    });
    std::fs::write(
      sessions_dir(&claude).join(format!("{pid}.json")),
      body.to_string(),
    )
    .unwrap();
    let ctl = slots::caller(&claude, CONTROLLER, Some("vc")).unwrap();
    slots::control_take(&dirs, &claude, &ctl, None).unwrap();
    wip(&dirs, CONTROLLER, Some("judging")).unwrap();
    std::fs::remove_dir_all(sessions_dir(&claude)).unwrap();
    (tmp, dirs, claude)
  }

  /// Issue 0680: a status read where there is no sessions directory names the
  /// directory and draws a live controller as nothing but worn, never
  /// ORPHANED, whose next take would succeed over it.
  #[test]
  fn issue_0680_a_status_with_no_sessions_dir_names_it_and_orphans_nobody() {
    let (_tmp, dirs, claude) = controller_then_no_sessions_dir();
    let read = status(&dirs, &claude).unwrap();
    assert_eq!(
      read.controller_orphaned,
      Value::Null,
      "{}",
      read.controller_orphaned
    );
    let named = sessions_dir(&claude).display().to_string();
    // Read as it serialises, so the arm compiles on the code before the key.
    let sent = serde_json::to_value(&read).unwrap();
    assert_eq!(
      sent["no_sessions_dir"]["path"],
      named.as_str(),
      "{}",
      sent["no_sessions_dir"]
    );
  }

  /// Issue 0680: a prune where there is no sessions directory removes nothing,
  /// because it cannot tell a live session from a gone one. Whether it refuses
  /// turns on `CLAUDE_CONFIG_DIR` in this process, so the arm holds what is
  /// true either way: every record is still there.
  #[test]
  fn issue_0680_a_prune_with_no_sessions_dir_removes_nothing() {
    let (_tmp, dirs, claude) = controller_then_no_sessions_dir();
    let held: Vec<PathBuf> = record_paths(&dirs).into_iter().map(|(_, p)| p).collect();
    assert!(!held.is_empty(), "precondition: a record to keep");
    let removed = prune(&dirs, &claude).map(|p| p.removed).unwrap_or_default();
    assert!(removed.is_empty(), "{removed:?}");
    assert!(held.iter().all(|p| p.exists()), "{held:?}");
  }
}
