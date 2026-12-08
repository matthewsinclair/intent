//! Slots, lanes and the controller (ST0086 WP-04 Part A).
//!
//! **ONE SESSION CONTROLS HOW MUCH RUNS AT ONCE, AND THE OTHERS ASK FOR A
//! SHARE.** The tool enforces capacity and records; which request goes first is
//! the controller's judgement, never the tool's (vc decision 88). A lane is a
//! scarce resource, and a run holds every lane it uses, so one `cargo` lane of
//! capacity one is one cargo run on the host however many lanes a run names.
//!
//! **THE FILES ARE THE PROTOCOL**, under `<state>/estate/slots/`: the
//! controller's `controller.json`, `lanes/<lane>.json` and `holds/<id>.json`,
//! and each request a directory of files that each have one writer and are
//! written once. A request's state is the fold of the files present, so no lock
//! exists.
//!
//! **NO RECORD CARRIES A CLOCK READING** (ST0056's D42): every stamp is the
//! file's own mtime, set by the atomic rename that wrote it, as the WIP
//! record's is. The reader reads each file's mtime, never its directory's.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;
use time::OffsetDateTime;

use super::{ClaudeSession, Unreadable, estate_dir, iso};
use crate::userstate::Dirs;
use crate::write_set::{WriteError, write_atomically};

/// The schema every slot record carries.
pub const SLOT_SCHEMA: &str = "intent/estate-slots@1";

/// The lane name a negligible run asks for and is granted into: no lane, so no
/// capacity.
pub const NO_LANE: &str = "none";

/// How long a finished request stays in `recent`.
pub(crate) const RECENT_SECONDS: i64 = 3600;

/// The width of one `finished/<bucket>/` directory, in seconds: a bucket is a
/// finish time's whole hours since the epoch, so the `recent` window, which is
/// no wider than one bucket, spans at most two of them.
const BUCKET_SECONDS: i64 = 3600;

/// How long `slots wait` and `slots watch` pause between reads of the
/// requests (ST0086 AC-04.4).
pub const PAUSE: Duration = Duration::from_millis(500);

#[derive(Debug, Error)]
pub enum SlotError {
  #[error("no Claude Code session file under `{}` names session `{session_id}`", dir.display())]
  NoSession { session_id: String, dir: PathBuf },
  /// The directory Claude Code keeps its session files in is not there, so no
  /// session can be read (issue 0680). `configured` is whether
  /// `CLAUDE_CONFIG_DIR` chose the directory it was looked for under.
  #[error("there is no Claude Code sessions directory at `{}`, so no session can be read", path.display())]
  NoSessionsDir { path: PathBuf, configured: bool },
  #[error("the Claude Code sessions directory `{}` could not be listed: {why}", path.display())]
  SessionsUnlistable { path: PathBuf, why: String },
  /// No readable session file names the session, and some could not be read,
  /// so one of them may be its own (issue 0680).
  #[error("no readable Claude Code session file names session `{session_id}`, and {} could not be read: {}", unreadable.len(), unreadable.join("; "))]
  SessionFileUnreadable {
    session_id: String,
    unreadable: Vec<String>,
  },
  #[error("`{verb}` is the controller's, and this session is not it ({controller})")]
  NotController { verb: String, controller: String },
  #[error("control is held by `{name}` (pid {pid}), which is still live")]
  ControllerLive { name: String, pid: u32 },
  #[error(
    "the controller was `{recorded}` and this session is `{caller}`: a take under another name needs hv's words"
  )]
  NeedsHv { recorded: String, caller: String },
  #[error(
    "this session sits as `{node}`, and the desk is worn by its board's mediator, `{mediator}`"
  )]
  NotMediator { node: String, mediator: String },
  /// Control is released only from a desk with nothing standing on it (issue
  /// If81de5f): a release over a hold or a live grant left the desk with work
  /// in flight and no controller to answer for it.
  #[error("control cannot be released while these stand on the desk: {}", blockers.iter().map(Blocker::to_string).collect::<Vec<_>>().join("; "))]
  ReleaseBlocked { blockers: Vec<Blocker> },
  #[error("no request `{id}`")]
  NoRequest { id: String },
  #[error("request `{id}` is {state}, so it cannot be {verb}")]
  WrongState {
    id: String,
    state: String,
    verb: String,
  },
  #[error("request `{id}` is held by session `{by}`, and this session may not start or release it")]
  NotHolder { id: String, by: String },
  #[error("no lane `{lane}` is open")]
  NoLane { lane: String },
  #[error("lane `{lane}` holds {held} of its capacity {capacity}, so one more is over it")]
  OverCapacity {
    lane: String,
    held: u32,
    capacity: u32,
  },
  #[error(
    "lane `{lane}` admits a grant only while the 1-minute load is under {under}, and it is {load}"
  )]
  LoadOver { lane: String, load: f64, under: f64 },
  #[error("lane `{lane}` admits by load, and the load could not be read: {why}")]
  LoadUnknown { lane: String, why: String },
  #[error("hold `{id}` stands ({scope}): {condition}")]
  Held {
    id: String,
    scope: String,
    condition: String,
  },
  #[error("request `{id}` is gated not before `{gate}`, which has not ended")]
  GateUnmet { id: String, gate: String },
  /// A grant the estate refused, whose refusal record could not be written
  /// (issue I5967805). Both are reported, so neither is lost: the failed
  /// write is the cause, with its own cause after it.
  #[error("{refusal}; and the refusal could not be recorded")]
  RefusalUnrecorded {
    refusal: Box<SlotError>,
    #[source]
    record: Box<SlotError>,
  },
  #[error("request `{id}` was granted pinned to {pinned}, and this names {given}")]
  PinUnmet {
    id: String,
    pinned: String,
    given: String,
  },
  #[error("request `{id}` was asked naming {asked}, so a pin to {pinned} could never start")]
  PinConflict {
    id: String,
    asked: String,
    pinned: String,
  },
  #[error("request `{id}` was asked naming {asked}, and this names {given}")]
  NamedMismatch {
    id: String,
    asked: String,
    given: String,
  },
  #[error("lane `{lane}` has {count} request(s) granted or running in it")]
  LaneBusy { lane: String, count: usize },
  #[error("`{name}` is not a {what} name")]
  BadName { what: String, name: String },
  #[error("--place-of `{id}` {why}")]
  BadPlaceOf { id: String, why: String },
  #[error("{why}")]
  BadArg { why: String },
  #[error("no standing hold `{id}`{scope}")]
  NoHold { id: String, scope: String },
  #[error("`{}` already exists, and a slot record is written once", path.display())]
  Exists { path: PathBuf },
  #[error("`{}` could not be read: {why}", path.display())]
  Unreadable { path: PathBuf, why: String },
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
  #[error("which sessions are alive could not be read: {why}")]
  NoLiveness { why: String },
  /// A request's id could not be minted: in the seeded build only, its sequence
  /// file gave no next id (ST0095 AC-03.3).
  #[error(transparent)]
  Mint(#[from] crate::id::MintError),
}

impl crate::remedy::Remedy for SlotError {
  fn remedy(&self) -> String {
    match self {
      Self::NoSession { .. } => "run it from inside the Claude Code session that asked, or a script that session started: the caller is the session `CLAUDE_CODE_SESSION_ID` names, read from its own session file. Nothing was written.".to_string(),
      Self::NoSessionsDir { configured, .. } => no_sessions_dir_remedy(*configured),
      Self::SessionsUnlistable { .. } => "fix the directory's permissions so this user can list it. Nothing was written.".to_string(),
      Self::SessionFileUnreadable { .. } => "one of the files named above may be this session's own: each carries why it could not be read, and only Claude Code writes them, so a file that stays unreadable is Claude Code's to rewrite. Nothing was written.".to_string(),
      Self::NotController { .. } => "ask the controller to do it, or take control with `intent estate control take` when the controller is gone. Nothing was written.".to_string(),
      Self::ControllerLive { .. } => "ask the controller to `intent estate control release`; a take succeeds over a gone controller only. Nothing was written.".to_string(),
      Self::NeedsHv { .. } => "take it under the recorded name, or pass `--hv \"<hv's words>\"` quoting hv's yes, which is recorded on the take. Nothing was written.".to_string(),
      Self::NotMediator { mediator, .. } => format!("take it from `{mediator}`'s session, or pass `--hv \"<hv's words>\"` quoting hv's yes, which is recorded on the take. Nothing was written."),
      Self::ReleaseBlocked { blockers } => format!(
        "clear each first: {}. Nothing was written.",
        blockers.iter().map(Blocker::clears).collect::<Vec<_>>().join("; ")
      ),
      Self::NoRequest { .. } => "check the id with `intent estate status`. Nothing was written.".to_string(),
      Self::WrongState { .. } => "check the request's state with `intent estate status`; a finished request takes no further step, and a new booking is a new `intent estate slots ask`. Nothing was written.".to_string(),
      Self::NotHolder { .. } => "run it from the session that holds it. Once that session is gone, the next session of the node that asked, in the same project, runs it: run `intent wb pickup --node <node>` first, so that the board records this session. A request whose asking session no board recorded, or one asked by an older intent, has no successor: the controller ends it with `revoke`, and the node asks again. Nothing was written.".to_string(),
      Self::NoLane { .. } => "open it with `intent estate lane open <lane> --type <type> --capacity <n>`, or name an open lane. Nothing was written.".to_string(),
      Self::OverCapacity { .. }
      | Self::LoadOver { .. }
      | Self::LoadUnknown { .. }
      | Self::Held { .. }
      | Self::GateUnmet { .. } => format!(
        "{} The attempt is recorded in the request's history, and the request stays asked.",
        self.refusal_action()
      ),
      Self::RefusalUnrecorded { refusal, record } => format!(
        "{} The request stays asked, and the attempt is not in its history: {}",
        refusal.refusal_action(),
        crate::remedy::Remedy::remedy(record.as_ref())
      ),
      Self::PinUnmet { .. } => "start it naming what the grant pinned, beside the set the ask named; a run on other bytes is a new booking, `intent estate slots ask`. Nothing was written.".to_string(),
      Self::PinConflict { .. } => "pin a key the ask does not name, or the value it names; a grant on other bytes than the ask's is a new booking, `intent estate slots ask`. Nothing was written.".to_string(),
      Self::NamedMismatch { .. } => "start it naming the same set the ask named, with what the grant pinned beside it; different bytes are a new booking, `intent estate slots ask`. Nothing was written.".to_string(),
      Self::LaneBusy { .. } => "wait for those requests to end, or revoke them, before closing the lane. Nothing was written.".to_string(),
      Self::BadName { .. } => "use letters, digits, `-` and `_`: the name is a file name. Nothing was written.".to_string(),
      Self::BadPlaceOf { .. } => "a hand-back keeps its place only from a request that was granted and then released or revoked before it started, naming the same set; otherwise ask afresh. Nothing was written.".to_string(),
      Self::BadArg { .. } => "check the verb's arguments with `--help`. Nothing was written.".to_string(),
      Self::NoHold { .. } => "list the standing holds with `intent estate status`. Nothing was written.".to_string(),
      Self::Exists { .. } => "the step this writes has already been taken; check the request's state with `intent estate status`. Nothing was written.".to_string(),
      Self::Unreadable { .. } => "check the file; a record that will not parse is listed by `intent estate status` too. Nothing was written.".to_string(),
      Self::Unwritable { .. } => "check that the estate's state directory is writable. The record was not changed.".to_string(),
      Self::Unremovable { .. } => "check the file's permissions. Nothing else was changed.".to_string(),
      Self::NoLiveness { .. } => "a take must read which processes are running (`/bin/ps` on macOS, `/proc` on Linux) to tell a gone controller from a live one. Nothing was written.".to_string(),
      Self::Mint(cause) => crate::remedy::Remedy::remedy(cause),
    }
  }
}

impl SlotError {
  /// What the controller does about a grant that the estate refused: the first
  /// part of the refusal's remedy, true whether or not the refusal was recorded
  /// (issue I5967805). Any other error answers with its own remedy.
  fn refusal_action(&self) -> String {
    let action = match self {
      Self::OverCapacity { .. } => {
        "wait for a holder to release, or raise the capacity with `intent estate lane open` if that is meant."
      }
      Self::LoadOver { .. } => {
        "wait for the load to fall, or change the lane's admission with `intent estate lane open --load-under`."
      }
      Self::LoadUnknown { .. } => {
        "the load comes from `sysctl` on macOS and `/proc/loadavg` on Linux; check it can be read."
      }
      Self::Held { .. } => {
        "release the hold with `intent estate control unhold <id>` or `intent estate lane unhold <lane> <id>` once its condition is met."
      }
      Self::GateUnmet { .. } => {
        "grant it after the gating request has ended, or revoke the gated one if the gate no longer applies."
      }
      other => return crate::remedy::Remedy::remedy(other),
    };
    action.to_string()
  }
}

/// One thing standing on the desk that a `control release` refuses over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Blocker {
  /// A standing hold: on the whole desk when `lane` is `None`.
  Hold {
    id: String,
    lane: Option<String>,
    condition: String,
  },
  /// A request granted or running.
  Request { id: String, state: ReqState },
}

impl Blocker {
  /// The verb that clears it.
  pub fn clears(&self) -> String {
    match self {
      Self::Hold { id, lane: None, .. } => format!("`intent estate control unhold {id}`"),
      Self::Hold {
        id, lane: Some(l), ..
      } => format!("`intent estate lane unhold {l} {id}`"),
      Self::Request { id, .. } => format!(
        "`intent estate slots revoke {id} \"<why>\"`, or its asker's `intent estate slots release {id}`"
      ),
    }
  }
}

impl std::fmt::Display for Blocker {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      Self::Hold {
        id,
        lane: None,
        condition,
      } => write!(f, "hold `{id}` (desk): {condition}"),
      Self::Hold {
        id,
        lane: Some(l),
        condition,
      } => write!(f, "hold `{id}` (lane `{l}`): {condition}"),
      Self::Request { id, state } => write!(f, "request `{id}` is {}", state.as_str()),
    }
  }
}

/// `<state>/estate/slots`.
pub fn slots_dir(dirs: &Dirs) -> PathBuf {
  estate_dir(dirs).join("slots")
}

fn controller_path(dirs: &Dirs) -> PathBuf {
  slots_dir(dirs).join("controller.json")
}

fn lanes_dir(dirs: &Dirs) -> PathBuf {
  slots_dir(dirs).join("lanes")
}

fn holds_dir(dirs: &Dirs) -> PathBuf {
  slots_dir(dirs).join("holds")
}

fn requests_dir(dirs: &Dirs) -> PathBuf {
  slots_dir(dirs).join("requests")
}

/// Where a finished request's directory goes when it retires (issue 0692):
/// `history/<id>/`, read by id and never listed.
fn history_dir(dirs: &Dirs) -> PathBuf {
  slots_dir(dirs).join("history")
}

/// `finished/<bucket>/<id>`: an empty file per retired request, in the bucket
/// of the hour it finished, which is how `recent` finds the requests of its
/// window without listing the history.
fn finished_dir(dirs: &Dirs) -> PathBuf {
  slots_dir(dirs).join("finished")
}

fn bucket_of(at: OffsetDateTime) -> i64 {
  at.unix_timestamp().div_euclid(BUCKET_SECONDS)
}

/// Who runs a verb: the Claude Code session `CLAUDE_CODE_SESSION_ID` names,
/// read from its own session file, and the node it says it is.
///
/// **THE NAME IS THE SESSION FILE'S, NEVER A FLAG** (vc decision 88): `--node`
/// is self-declared, so the handover's identity check reads the name Claude
/// Code itself recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller {
  pub session_id: String,
  pub name: String,
  pub pid: u32,
  pub node: Option<String>,
  /// The node the session sits as and its board's mediator, read from the
  /// board that records its session id (ST0092 WP-08); `None` for a session
  /// in no project or bound to no node.
  pub seat: Option<crate::seat::Seat>,
}

/// The remedy for a sessions directory that is not there, by whether
/// `CLAUDE_CONFIG_DIR` chose it: the one text a slot verb, a status and a prune
/// give (issue 0680).
pub(crate) fn no_sessions_dir_remedy(configured: bool) -> String {
  if configured {
    "`CLAUDE_CONFIG_DIR` chose that directory, and Claude Code keeps no sessions there: set it to the directory the Claude Code session running this was started with. Nothing was written.".to_string()
  } else {
    "`CLAUDE_CONFIG_DIR` is not set, so the default was read: where Claude Code runs with the variable set, a script that unsets it must set it back before an estate verb. Nothing was written.".to_string()
  }
}

/// The session file naming `session_id`, a live one first, `None` when every
/// file read and none names it.
///
/// **ONLY A READ THAT SAW EVERY FILE MAY SAY "NONE"** (issue 0680). A missing
/// sessions directory, one that will not list, and a file that will not read
/// are each refused with its own error, because a caller told its live session
/// does not exist goes looking in the wrong place: the measured case was a
/// script that had unset `CLAUDE_CONFIG_DIR`, so the default directory was
/// read, and it is not there on a host that sets the variable.
///
/// **A DEAD FILE DOES NOT HIDE A LIVE SESSION** (issue I362327f). Where more
/// than one file names the id, their liveness picks the live one, by
/// [`super::live_first`], and a liveness read that cannot answer refuses, as
/// `control take` does. One file is taken as found, with no liveness read.
fn session_named(claude_dir: &Path, session_id: &str) -> Result<Option<ClaudeSession>, SlotError> {
  let mut unreadable = Vec::new();
  let sessions = super::read_sessions(claude_dir, &mut unreadable).map_err(|e| match e {
    super::EstateError::NoSessionsDir { path, configured } => {
      SlotError::NoSessionsDir { path, configured }
    }
    other => SlotError::SessionsUnlistable {
      path: super::sessions_dir(claude_dir),
      why: other.to_string(),
    },
  })?;
  let pids: Vec<u32> = sessions
    .iter()
    .filter(|s| s.session_id == session_id)
    .map(|s| s.pid)
    .collect();
  let starts = if pids.len() > 1 {
    Some(super::read_liveness(&pids).map_err(|u| SlotError::NoLiveness { why: u.why })?)
  } else {
    None
  };
  let live = |s: &ClaudeSession| starts.as_ref().is_some_and(|st| super::alive(s, st));
  match super::live_first(&sessions, session_id, live) {
    Some(found) => Ok(Some(found.clone())),
    None if unreadable.is_empty() => Ok(None),
    None => Err(SlotError::SessionFileUnreadable {
      session_id: session_id.to_string(),
      unreadable: unreadable
        .into_iter()
        .map(|u| format!("`{}`: {}", u.path, u.why))
        .collect(),
    }),
  }
}

/// The caller, from the session files under `claude_dir`.
pub fn caller(
  claude_dir: &Path,
  session_id: &str,
  node: Option<&str>,
) -> Result<Caller, SlotError> {
  let found = session_named(claude_dir, session_id)?.ok_or_else(|| SlotError::NoSession {
    session_id: session_id.to_string(),
    dir: super::sessions_dir(claude_dir),
  })?;
  let seat = crate::seat::seat_of(&found.cwd, &found.session_id);
  Ok(Caller {
    session_id: found.session_id,
    name: found.name,
    pid: found.pid,
    node: node.map(str::to_string),
    seat,
  })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Predecessor {
  pub session_id: String,
  pub name: String,
  pub node: Option<String>,
}

/// `controller.json`: replaced whole by each take and by a release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControllerRecord {
  pub schema: String,
  pub session_id: String,
  pub name: String,
  pub pid: u32,
  pub node: Option<String>,
  pub predecessor: Option<Predecessor>,
  pub hv: Option<String>,
  pub released: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LaneRecord {
  pub schema: String,
  pub name: String,
  #[serde(rename = "type")]
  pub kind: String,
  pub capacity: u32,
  pub load_under: Option<f64>,
  pub node: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gate {
  /// `not-before`, which the tool enforces, or `hold`, which the controller
  /// judges.
  pub kind: String,
  pub text: String,
  #[serde(rename = "ref")]
  pub reference: Option<String>,
}

pub const GATE_NOT_BEFORE: &str = "not-before";
pub const GATE_HOLD: &str = "hold";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AskRecord {
  pub schema: String,
  pub id: String,
  #[serde(rename = "type")]
  pub kind: String,
  pub what: String,
  /// The lane the asker prefers, `none` for a negligible run, or null.
  pub lane: Option<String>,
  pub named: BTreeMap<String, String>,
  pub tags: Vec<String>,
  pub gates: Vec<Gate>,
  pub place_of: Option<String>,
  pub by: String,
  pub node: Option<String>,
  /// Where the asker sat: `None` for an asker whose session no board records,
  /// and in an ask written before the field. `None` is not written, so an
  /// earlier ask reads the same (issue I4a3fa16).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub seat: Option<AskSeat>,
}

/// Where the asker sat when it asked: the node its board records, and that
/// project's root (issue I4a3fa16). The node's next session in the same
/// project succeeds the holder once the holder's session is gone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AskSeat {
  pub node: String,
  pub project: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrantRecord {
  pub schema: String,
  /// Every lane the grant names; empty for a grant into no lane.
  pub lanes: Vec<String>,
  pub node: Option<String>,
  /// What the controller pinned the run to, as key=value pairs (issue
  /// I0005a5f): `start` must name them beside the ask's own set. Empty for an
  /// unpinned grant, and then not written, so an earlier grant reads the same.
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  pub pin: BTreeMap<String, String>,
}

/// `deny.json` and `revoke.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WhyRecord {
  pub schema: String,
  pub why: String,
  pub node: Option<String>,
}

/// `refused/<id>.json`: one grant that the estate refused (issue I5967805).
/// The controller writes it, once for each refusal, and it moves no state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefusedRecord {
  pub schema: String,
  /// Every lane the refused grant named; empty for a grant into no lane.
  pub lanes: Vec<String>,
  pub why: String,
  pub node: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartRecord {
  pub schema: String,
  pub named: BTreeMap<String, String>,
  pub relayed: bool,
  /// The session that started it, which holds it from then on: the asker or
  /// its successor (issue I4a3fa16). `None` in a start written before the
  /// field, whose starter was the asker; then not written.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EndRecord {
  pub schema: String,
  pub result: Option<String>,
  pub relayed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoldRecord {
  pub schema: String,
  pub id: String,
  /// `desk` or `lane`.
  pub scope: String,
  pub lane: Option<String>,
  pub condition: String,
  pub node: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnheldRecord {
  pub schema: String,
  pub node: Option<String>,
}

/// A record and the mtime of the file that holds it.
#[derive(Debug, Clone, PartialEq)]
pub struct Stamped<T> {
  pub record: T,
  pub at: Option<OffsetDateTime>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ReqState {
  Asked,
  Granted,
  Running,
  Ended,
  /// Its asker released it while it was still asked, so it ended with no
  /// grant (issue I7e52f0e).
  Withdrawn,
  Denied,
  Revoked,
}

impl ReqState {
  pub fn as_str(self) -> &'static str {
    match self {
      Self::Asked => "asked",
      Self::Granted => "granted",
      Self::Running => "running",
      Self::Ended => "ended",
      Self::Withdrawn => "withdrawn",
      Self::Denied => "denied",
      Self::Revoked => "revoked",
    }
  }
}

/// One request: its directory's files, folded.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
  pub ask: Stamped<AskRecord>,
  pub grant: Option<Stamped<GrantRecord>>,
  pub deny: Option<Stamped<WhyRecord>>,
  pub start: Option<Stamped<StartRecord>>,
  pub end: Option<Stamped<EndRecord>>,
  pub revoke: Option<Stamped<WhyRecord>>,
  /// The grants the estate refused, oldest first. The fold ignores them.
  pub refused: Vec<Stamped<RefusedRecord>>,
}

impl Request {
  /// The fold: revoked, else denied, else ended, which is withdrawn when no
  /// grant came before the end, else running, else granted, else asked.
  pub fn state(&self) -> ReqState {
    if self.revoke.is_some() {
      ReqState::Revoked
    } else if self.deny.is_some() {
      ReqState::Denied
    } else if self.end.is_some() {
      if self.grant.is_some() {
        ReqState::Ended
      } else {
        ReqState::Withdrawn
      }
    } else if self.start.is_some() {
      ReqState::Running
    } else if self.grant.is_some() {
      ReqState::Granted
    } else {
      ReqState::Asked
    }
  }

  /// Granted or running: counted against every lane its grant names.
  pub fn holding(&self) -> bool {
    matches!(self.state(), ReqState::Granted | ReqState::Running)
  }

  pub fn finished(&self) -> bool {
    matches!(
      self.state(),
      ReqState::Ended | ReqState::Withdrawn | ReqState::Denied | ReqState::Revoked
    )
  }

  /// The lanes its grant names.
  pub fn lanes(&self) -> &[String] {
    self
      .grant
      .as_ref()
      .map_or(&[], |g| g.record.lanes.as_slice())
  }

  /// When it finished: the mtime of its end, deny or revoke file.
  pub fn finished_at(&self) -> Option<OffsetDateTime> {
    match self.state() {
      ReqState::Revoked => self.revoke.as_ref().and_then(|r| r.at),
      ReqState::Denied => self.deny.as_ref().and_then(|r| r.at),
      ReqState::Ended | ReqState::Withdrawn => self.end.as_ref().and_then(|r| r.at),
      _ => None,
    }
  }

  pub fn id(&self) -> &str {
    &self.ask.record.id
  }

  /// The session that holds it: the one that started it, else the asker
  /// (issue I4a3fa16). A start written before the start record named its
  /// starter was the asker's.
  pub fn holder(&self) -> &str {
    self
      .start
      .as_ref()
      .and_then(|s| s.record.by.as_deref())
      .unwrap_or(&self.ask.record.by)
  }
}

/// Everything under `slots/`, read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Slots {
  pub controller: Option<Stamped<ControllerRecord>>,
  /// Why `controller.json` would not parse, when it is there and will not:
  /// then `controller` is `None` and nobody can tell who holds control, which
  /// every face says on its control line rather than NO CONTROLLER (vc's
  /// ruling, 2026-10-26).
  pub controller_unreadable: Option<Unreadable>,
  pub lanes: Vec<LaneRecord>,
  /// Standing holds only, oldest first.
  pub holds: Vec<Stamped<HoldRecord>>,
  /// Every request still open, in id order: a finished one is retired out of
  /// `requests/` by the read that finds it (issue 0692).
  pub requests: Vec<Request>,
  /// The retired requests an open one names, as its `--place-of` or a
  /// `not-before` gate: what the queue's order and a grant's gate read.
  pub referenced: Vec<Request>,
  /// The retired requests of the `recent` window, read by [`read_recent`] for
  /// the estate's reading alone; empty for every other reader.
  pub recent: Vec<Request>,
}

impl Slots {
  /// The controller, when one holds control.
  pub fn live_controller(&self) -> Option<&Stamped<ControllerRecord>> {
    self.controller.as_ref().filter(|c| !c.record.released)
  }

  /// The request by id, open, referenced or recent.
  pub fn request(&self, id: &str) -> Option<&Request> {
    self
      .requests
      .iter()
      .chain(&self.referenced)
      .chain(&self.recent)
      .find(|r| r.id() == id)
  }

  pub fn lane(&self, name: &str) -> Option<&LaneRecord> {
    self.lanes.iter().find(|l| l.name == name)
  }

  /// The requests granted or running in a lane.
  pub fn held_in(&self, lane: &str) -> usize {
    self
      .requests
      .iter()
      .filter(|r| r.holding() && r.lanes().iter().any(|l| l == lane))
      .count()
  }

  /// The request ids each session holds, granted or running, by
  /// [`Request::holder`].
  pub fn held_by(&self) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for r in self.requests.iter().filter(|r| r.holding()) {
      out
        .entry(r.holder().to_string())
        .or_default()
        .push(r.id().to_string());
    }
    out
  }

  /// The sessions holding a running request, by [`Request::holder`].
  pub fn running_by(&self) -> BTreeSet<String> {
    self
      .requests
      .iter()
      .filter(|r| r.state() == ReqState::Running)
      .map(|r| r.holder().to_string())
      .collect()
  }

  pub fn running(&self) -> usize {
    self
      .requests
      .iter()
      .filter(|r| r.state() == ReqState::Running)
      .count()
  }
}

fn mtime(path: &Path) -> Option<OffsetDateTime> {
  std::fs::metadata(path)
    .and_then(|m| m.modified())
    .ok()
    .map(OffsetDateTime::from)
}

fn unread(path: &Path, why: String) -> Unreadable {
  Unreadable {
    path: path.display().to_string(),
    why,
    pid: None,
  }
}

/// One record, or why not. An absent file is `Ok(None)`.
fn load<T: serde::de::DeserializeOwned>(path: &Path) -> Result<Option<Stamped<T>>, Unreadable> {
  let text = match std::fs::read_to_string(path) {
    Ok(text) => text,
    Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
    Err(e) => return Err(unread(path, e.to_string())),
  };
  let doc: Value =
    serde_json::from_str(&text).map_err(|e| unread(path, format!("not JSON: {e}")))?;
  let schema = doc
    .get("schema")
    .and_then(Value::as_str)
    .unwrap_or("(none)");
  if schema != SLOT_SCHEMA {
    return Err(unread(
      path,
      format!("schema `{schema}` is not `{SLOT_SCHEMA}`"),
    ));
  }
  let record =
    serde_json::from_value(doc).map_err(|e| unread(path, format!("not a record: {e}")))?;
  Ok(Some(Stamped {
    record,
    at: mtime(path),
  }))
}

/// The `.json` files directly in `dir`, sorted, or none when it is absent.
fn json_files(dir: &Path, unreadable: &mut Vec<Unreadable>) -> Vec<PathBuf> {
  let entries = match std::fs::read_dir(dir) {
    Ok(entries) => entries,
    Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
    Err(e) => {
      unreadable.push(unread(dir, format!("could not be listed: {e}")));
      return Vec::new();
    }
  };
  let mut paths: Vec<PathBuf> = entries
    .filter_map(Result::ok)
    .map(|e| e.path())
    .filter(|p| p.extension().is_some_and(|x| x == "json"))
    .collect();
  paths.sort();
  paths
}

/// Reads everything under `slots/`; a file that will not parse is listed and
/// left out, never dropped silently.
pub fn read(dirs: &Dirs, unreadable: &mut Vec<Unreadable>) -> Slots {
  let mut keep = |r: Result<Option<_>, Unreadable>| match r {
    Ok(v) => v,
    Err(u) => {
      unreadable.push(u);
      None
    }
  };
  let mut controller_unreadable = None;
  let controller = keep(
    load::<ControllerRecord>(&controller_path(dirs)).inspect_err(|u| {
      controller_unreadable = Some(u.clone());
    }),
  );
  let mut lane_errors = Vec::new();
  let lanes: Vec<LaneRecord> = json_files(&lanes_dir(dirs), &mut lane_errors)
    .iter()
    .filter_map(|p| match load::<LaneRecord>(p) {
      Ok(v) => v.map(|s| s.record),
      Err(u) => {
        lane_errors.push(u);
        None
      }
    })
    .collect();
  let mut hold_errors = Vec::new();
  let mut holds: Vec<Stamped<HoldRecord>> = json_files(&holds_dir(dirs), &mut hold_errors)
    .iter()
    .filter(|p| !p.to_string_lossy().ends_with(".unheld.json"))
    .filter_map(|p| match load::<HoldRecord>(p) {
      Ok(v) => v,
      Err(u) => {
        hold_errors.push(u);
        None
      }
    })
    .filter(|h| {
      !holds_dir(dirs)
        .join(format!("{}.unheld.json", h.record.id))
        .exists()
    })
    .collect();
  holds.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.record.id.cmp(&b.record.id)));
  let mut request_errors = Vec::new();
  let requests = read_requests(dirs, &mut request_errors);
  let referenced = read_referenced(dirs, &requests, &mut request_errors);
  unreadable.extend(lane_errors);
  unreadable.extend(hold_errors);
  unreadable.extend(request_errors);
  Slots {
    controller,
    controller_unreadable,
    lanes,
    holds,
    requests,
    referenced,
    recent: Vec::new(),
  }
}

/// The open requests under `requests/`, in id order, retiring each finished
/// one it finds there.
///
/// **A FINISHED REQUEST LEAVES THE LIVE READ** (issue 0692). `deny` answers an
/// ask alone, `revoke` refuses a finished request and `release` one not
/// holding, so a finished request's files never change again, and every live
/// question (the queue, the lanes, who holds what, the controller's waiting
/// asks) is about open ones. The read that finds one finished moves it to
/// `history/<id>/` ([`retire`]), so what every later read lists and parses is
/// the open requests, not the estate's history. A step that finishes a
/// request writes its file into `requests/<id>/` as it always has, and the
/// next read retires it; an estate written before this is retired by its
/// first read the same way, with no hand step.
fn read_requests(dirs: &Dirs, unreadable: &mut Vec<Unreadable>) -> Vec<Request> {
  let dir = requests_dir(dirs);
  let entries = match std::fs::read_dir(&dir) {
    Ok(entries) => entries,
    Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
    Err(e) => {
      unreadable.push(unread(&dir, format!("could not be listed: {e}")));
      return Vec::new();
    }
  };
  let mut paths: Vec<PathBuf> = entries
    .filter_map(Result::ok)
    .map(|e| e.path())
    .filter(|p| p.is_dir())
    .collect();
  paths.sort();
  paths
    .into_iter()
    .filter_map(|d| match read_request(&d) {
      Ok(Some(r)) if r.finished() => {
        if let Err(u) = retire(dirs, &d, &r) {
          unreadable.push(u);
        }
        None
      }
      Ok(r) => r,
      // Another reader retired it between the listing and this read.
      Err(_) if !d.exists() => None,
      Err(u) => {
        unreadable.push(u);
        None
      }
    })
    .collect()
}

/// Moves a finished request's directory to `history/<id>/`, first writing its
/// `finished/<bucket>/<id>` marker, so a crash between the two leaves it in
/// `requests/` for the next read to retire again rather than in the history
/// with no marker. A rename another reader already made is not a failure.
fn retire(dirs: &Dirs, dir: &Path, r: &Request) -> Result<(), Unreadable> {
  let bucket = finished_dir(dirs).join(r.finished_at().map_or(0, bucket_of).to_string());
  let history = history_dir(dirs);
  for made in [&bucket, &history] {
    std::fs::create_dir_all(made).map_err(|e| {
      unread(
        made,
        format!("could not be made to retire `{}`: {e}", r.id()),
      )
    })?;
  }
  let marker = bucket.join(r.id());
  std::fs::write(&marker, b"").map_err(|e| {
    unread(
      &marker,
      format!("could not be written to retire `{}`: {e}", r.id()),
    )
  })?;
  match std::fs::rename(dir, history.join(r.id())) {
    Ok(()) => Ok(()),
    Err(_) if !dir.exists() && history.join(r.id()).is_dir() => Ok(()),
    Err(e) => Err(unread(
      dir,
      format!(
        "finished, and could not be retired into `{}`: {e}",
        history.display()
      ),
    )),
  }
}

/// A retired request, from `history/<id>/`; `Ok(None)` when there is none.
fn read_retired(dirs: &Dirs, id: &str) -> Result<Option<Request>, Unreadable> {
  let dir = history_dir(dirs).join(id);
  if !valid_name(id) || !dir.is_dir() {
    return Ok(None);
  }
  read_request(&dir)
}

/// The retired requests the open ones name, as a `--place-of` or a
/// `not-before` gate: one read by id each, so the cost is the open requests'.
fn read_referenced(
  dirs: &Dirs,
  open: &[Request],
  unreadable: &mut Vec<Unreadable>,
) -> Vec<Request> {
  let live: BTreeSet<&str> = open.iter().map(Request::id).collect();
  let named: BTreeSet<&str> = open
    .iter()
    .flat_map(|r| {
      let gates = r
        .ask
        .record
        .gates
        .iter()
        .filter(|g| g.kind == GATE_NOT_BEFORE)
        .filter_map(|g| g.reference.as_deref());
      r.ask.record.place_of.as_deref().into_iter().chain(gates)
    })
    .filter(|id| !live.contains(id))
    .collect();
  named
    .into_iter()
    .filter_map(|id| match read_retired(dirs, id) {
      Ok(r) => r,
      Err(u) => {
        unreadable.push(u);
        None
      }
    })
    .collect()
}

/// The ids marked finished in one `finished/<bucket>/`, sorted; none when the
/// bucket is absent.
fn marked_in(dirs: &Dirs, bucket: i64, unreadable: &mut Vec<Unreadable>) -> Vec<String> {
  let dir = finished_dir(dirs).join(bucket.to_string());
  let entries = match std::fs::read_dir(&dir) {
    Ok(entries) => entries,
    Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
    Err(e) => {
      unreadable.push(unread(&dir, format!("could not be listed: {e}")));
      return Vec::new();
    }
  };
  let mut ids: Vec<String> = entries
    .filter_map(Result::ok)
    .filter_map(|e| e.file_name().to_str().map(str::to_string))
    .collect();
  ids.sort();
  ids
}

/// The request a `finished/` marker names: from the history, or, since a
/// marker is written before its rename, from `requests/` while it is mid-retire.
fn read_marked(dirs: &Dirs, id: &str) -> Result<Option<Request>, Unreadable> {
  match read_retired(dirs, id)? {
    Some(r) => Ok(Some(r)),
    None => read_request(&requests_dir(dirs).join(id)),
  }
}

/// The ids marked finished in the bucket `requests/` last changed in and the
/// one before: every request finished within an hour of now.
///
/// **THE TIME IS THE DIRECTORY'S OWN STAMP, AND NO CLOCK IS READ** (D42).
/// `requests/` changes when a request is asked and when one retires, and a
/// retire comes no sooner than the finish its marker's bucket is taken from.
/// So a request that finished within the hour, once a read has retired it,
/// finished no earlier than an hour before that change and no later than it,
/// which is these two buckets. The read lists their markers' names, the hour's
/// finished requests, and never the history.
fn recently_marked(dirs: &Dirs, unreadable: &mut Vec<Unreadable>) -> BTreeSet<String> {
  let Some(at) = mtime(&requests_dir(dirs)) else {
    return BTreeSet::new();
  };
  let last = bucket_of(at);
  (last - 1..=last)
    .flat_map(|bucket| marked_in(dirs, bucket, unreadable))
    .collect()
}

/// The retired requests of the last hour, for the estate's `recent`
/// (`recently_marked`), each read by id: the window's requests and never the
/// history (issue 0692). Run it after a [`read`], which retires what has
/// finished; [`recent_value`] judges each one's finish against the window.
pub fn read_recent(dirs: &Dirs, unreadable: &mut Vec<Unreadable>) -> Vec<Request> {
  let mut out = Vec::new();
  for id in recently_marked(dirs, unreadable) {
    match read_marked(dirs, &id) {
      Ok(Some(r)) => out.push(r),
      Ok(None) => {}
      Err(u) => unreadable.push(u),
    }
  }
  out
}

/// One request, read from its own directory alone, through the parse [`read`]
/// gives every request, under `requests/` or, once retired, `history/`: what
/// `slots wait` reads each tick, so a waiter's cost does not grow with the
/// estate's history (issue 0692). An id that is not a name, or names no
/// request, is [`SlotError::NoRequest`]; a request directory that will not
/// parse is [`SlotError::Unreadable`].
pub fn read_one(dirs: &Dirs, id: &str) -> Result<Request, SlotError> {
  if !valid_name(id) {
    return Err(SlotError::NoRequest { id: id.to_string() });
  }
  let live = requests_dir(dirs).join(id);
  let read = if live.is_dir() {
    match read_request(&live) {
      // Retired between the check and the read.
      Err(_) if !live.exists() => read_retired(dirs, id),
      other => other,
    }
  } else {
    read_retired(dirs, id)
  };
  match read {
    Ok(Some(r)) => Ok(r),
    Ok(None) => Err(SlotError::NoRequest { id: id.to_string() }),
    Err(u) => Err(unreadable_request(u)),
  }
}

fn read_request(dir: &Path) -> Result<Option<Request>, Unreadable> {
  let Some(ask) = load::<AskRecord>(&dir.join("ask.json"))? else {
    return Err(unread(
      dir,
      "a request directory with no `ask.json`".to_string(),
    ));
  };
  Ok(Some(Request {
    ask,
    grant: load(&dir.join("grant.json"))?,
    deny: load(&dir.join("deny.json"))?,
    start: load(&dir.join("start.json"))?,
    end: load(&dir.join("end.json"))?,
    revoke: load(&dir.join("revoke.json"))?,
    refused: load_refused(&dir.join("refused"))?,
  }))
}

/// The refusal records in a request's `refused/` directory, oldest first: by
/// stamp, and by id where two stamps are equal (issue I5967805). A request with
/// no `refused/` directory has none.
fn load_refused(dir: &Path) -> Result<Vec<Stamped<RefusedRecord>>, Unreadable> {
  let mut unlisted = Vec::new();
  let paths = json_files(dir, &mut unlisted);
  if let Some(u) = unlisted.pop() {
    return Err(u);
  }
  let mut refused = Vec::new();
  for path in &paths {
    refused.extend(load::<RefusedRecord>(path)?);
  }
  refused.sort_by_key(|f| f.at);
  Ok(refused)
}

fn valid_name(name: &str) -> bool {
  !name.is_empty()
    && name
      .chars()
      .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn name_ok(what: &str, name: &str) -> Result<(), SlotError> {
  if valid_name(name) {
    Ok(())
  } else {
    Err(SlotError::BadName {
      what: what.to_string(),
      name: name.to_string(),
    })
  }
}

/// A one-line, non-empty text argument.
fn one_line(what: &str, text: &str) -> Result<(), SlotError> {
  if text.trim().is_empty() {
    return Err(SlotError::BadArg {
      why: format!("the {what} is empty"),
    });
  }
  if text.contains(['\n', '\r']) {
    return Err(SlotError::BadArg {
      why: format!("the {what} spans more than one line"),
    });
  }
  Ok(())
}

fn write<T: Serialize>(path: &Path, record: &T) -> Result<(), SlotError> {
  let unwritable = |cause: WriteError| SlotError::Unwritable {
    path: path.to_path_buf(),
    cause,
  };
  let mut text = serde_json::to_string_pretty(record).map_err(|e| {
    unwritable(WriteError::Io {
      path: path.display().to_string(),
      source: std::io::Error::other(e),
    })
  })?;
  text.push('\n');
  if let Some(parent) = path.parent() {
    std::fs::create_dir_all(parent).map_err(|e| {
      unwritable(WriteError::Io {
        path: parent.display().to_string(),
        source: e,
      })
    })?;
  }
  write_atomically(path, text.as_bytes()).map_err(unwritable)
}

/// A record written once: an existing file is refused.
fn write_once<T: Serialize>(path: &Path, record: &T) -> Result<(), SlotError> {
  if path.exists() {
    return Err(SlotError::Exists {
      path: path.to_path_buf(),
    });
  }
  write(path, record)
}

/// Refuses unless the caller is the live controller, read from `dirs` now: the
/// check every slot verb runs, for a verb outside the slots that only the Desk
/// runs, eg `estate todo update` (STae4f787). One check, so one refusal.
pub(crate) fn require_controller(
  dirs: &Dirs,
  caller: &Caller,
  verb: &str,
) -> Result<(), SlotError> {
  ensure_controller(&read_strict(dirs), caller, verb)
}

/// Refuses unless the caller is the live controller.
fn ensure_controller(slots: &Slots, caller: &Caller, verb: &str) -> Result<(), SlotError> {
  match slots.live_controller() {
    Some(c) if c.record.session_id == caller.session_id => Ok(()),
    Some(c) => Err(SlotError::NotController {
      verb: verb.to_string(),
      controller: format!("the controller is `{}`", c.record.name),
    }),
    None => Err(SlotError::NotController {
      verb: verb.to_string(),
      controller: "no session holds control".to_string(),
    }),
  }
}

fn read_strict(dirs: &Dirs) -> Slots {
  let mut ignored = Vec::new();
  read(dirs, &mut ignored)
}

/// A request directory that will not parse, as a verb's refusal.
pub(crate) fn unreadable_request(u: Unreadable) -> SlotError {
  SlotError::Unreadable {
    path: PathBuf::from(u.path),
    why: u.why,
  }
}

/// The request a verb names: from the read when it is open or one an open
/// request names, else from the history, so a verb on a retired request is
/// refused for its state as it always was, not as missing.
fn request_of(dirs: &Dirs, slots: &Slots, id: &str) -> Result<Request, SlotError> {
  if let Some(r) = slots.request(id) {
    return Ok(r.clone());
  }
  match read_retired(dirs, id) {
    Ok(Some(r)) => Ok(r),
    Ok(None) => Err(SlotError::NoRequest { id: id.to_string() }),
    Err(u) => Err(unreadable_request(u)),
  }
}

fn wrong_state(r: &Request, verb: &str) -> SlotError {
  SlotError::WrongState {
    id: r.id().to_string(),
    state: r.state().as_str().to_string(),
    verb: verb.to_string(),
  }
}

/// Whether a session is alive by the page's ORPHANED test: its session file is
/// present and its pid is still the process Claude Code recorded.
///
/// **A READ THAT COULD NOT SEE EVERY FILE IS AN ERROR, NEVER `false`** (issue
/// 0680): `false` lets a take succeed over a controller that may be live, so
/// an absent directory or an unreadable file answers no liveness at all.
pub(crate) fn session_live(claude_dir: &Path, session_id: &str) -> Result<bool, SlotError> {
  let Some(found) = session_named(claude_dir, session_id)? else {
    return Ok(false);
  };
  let starts =
    super::read_liveness(&[found.pid]).map_err(|u| SlotError::NoLiveness { why: u.why })?;
  Ok(super::alive(&found, &starts))
}

/// What a take wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Taken {
  pub path: PathBuf,
  pub predecessor: Option<Predecessor>,
  /// The caller already held control, and nothing was written.
  pub unchanged: bool,
}

/// `control take`: a handover (vc decision 88, amended on molt-vc's read).
///
/// It succeeds when no controller was ever recorded, when the recorded one
/// released, or when its session is gone. A take under a name other than the
/// recorded controller's needs hv's words, recorded verbatim; a first take
/// needs none. While the recorded controller is live it is refused, naming it.
pub fn control_take(
  dirs: &Dirs,
  claude_dir: &Path,
  caller: &Caller,
  hv: Option<&str>,
) -> Result<Taken, SlotError> {
  if let Some(words) = hv {
    one_line("hv's words", words)?;
  }
  // **A SEAT TAKES THE DESK AS ITS BOARD'S MEDIATOR, OR ON hv'S WORDS**
  // (ST0092 AC-08.2). TERMS.md: "One mediator on a host wears it, on hv's
  // word." A session bound to no node, such as a coordinator standing in no
  // project, takes it as before.
  if hv.is_none()
    && let Some(seat) = caller.seat.as_ref().filter(|s| !s.mediates())
  {
    return Err(SlotError::NotMediator {
      node: seat.node.clone(),
      mediator: seat.mediator.clone(),
    });
  }
  let path = controller_path(dirs);
  let slots = read_strict(dirs);
  // **A SAME-NAME RE-TAKE KEEPS hv'S RECORDED WORDS** (issue I4debbb5): `--hv`
  // is for a take under another name, so the usual re-take after a restart
  // passes none, and writing that absence dropped hv's yes from the record.
  let carried = slots
    .controller
    .as_ref()
    .filter(|c| c.record.name == caller.name)
    .and_then(|c| c.record.hv.clone());
  let predecessor = match &slots.controller {
    None => None,
    Some(current) => {
      let rec = &current.record;
      if !rec.released {
        if rec.session_id == caller.session_id {
          return Ok(Taken {
            path,
            predecessor: rec.predecessor.clone(),
            unchanged: true,
          });
        }
        if session_live(claude_dir, &rec.session_id)? {
          return Err(SlotError::ControllerLive {
            name: rec.name.clone(),
            pid: rec.pid,
          });
        }
      }
      if rec.name != caller.name && hv.is_none() {
        return Err(SlotError::NeedsHv {
          recorded: rec.name.clone(),
          caller: caller.name.clone(),
        });
      }
      Some(Predecessor {
        session_id: rec.session_id.clone(),
        name: rec.name.clone(),
        node: rec.node.clone(),
      })
    }
  };
  write(
    &path,
    &ControllerRecord {
      schema: SLOT_SCHEMA.to_string(),
      session_id: caller.session_id.clone(),
      name: caller.name.clone(),
      pid: caller.pid,
      node: caller.node.clone(),
      predecessor: predecessor.clone(),
      hv: hv.map(str::to_string).or(carried),
      released: false,
    },
  )?;
  Ok(Taken {
    path,
    predecessor,
    unchanged: false,
  })
}

/// `control release`: hands over cleanly. The record stays, marked released,
/// so the reader shows NO CONTROLLER from a record and not from an absence.
///
/// **ONLY FROM A DESK WITH NOTHING STANDING ON IT** (issue If81de5f): a
/// standing hold, or a request granted or running, refuses it, each named
/// with the verb that clears it.
pub fn control_release(dirs: &Dirs, caller: &Caller) -> Result<PathBuf, SlotError> {
  let slots = read_strict(dirs);
  ensure_controller(&slots, caller, "control release")?;
  let blockers = standing(&slots);
  if !blockers.is_empty() {
    return Err(SlotError::ReleaseBlocked { blockers });
  }
  let path = controller_path(dirs);
  let Some(current) = slots.controller else {
    return Err(SlotError::NotController {
      verb: "control release".to_string(),
      controller: "no session holds control".to_string(),
    });
  };
  write(
    &path,
    &ControllerRecord {
      released: true,
      node: caller.node.clone().or(current.record.node),
      ..current.record
    },
  )?;
  Ok(path)
}

/// What stands on the desk: every standing hold, then every request granted
/// or running.
fn standing(slots: &Slots) -> Vec<Blocker> {
  let holds = slots.holds.iter().map(|h| Blocker::Hold {
    id: h.record.id.clone(),
    lane: h.record.lane.clone(),
    condition: h.record.condition.clone(),
  });
  let requests = slots
    .requests
    .iter()
    .filter(|r| r.holding())
    .map(|r| Blocker::Request {
      id: r.id().to_string(),
      state: r.state(),
    });
  holds.chain(requests).collect()
}

/// `control hold` (no lane) or `lane hold` (a lane): returns the hold's id
/// and the file written.
pub fn hold(
  dirs: &Dirs,
  caller: &Caller,
  lane: Option<&str>,
  condition: &str,
) -> Result<(String, PathBuf), SlotError> {
  let verb = if lane.is_some() {
    "lane hold"
  } else {
    "control hold"
  };
  let slots = read_strict(dirs);
  ensure_controller(&slots, caller, verb)?;
  one_line("condition", condition)?;
  if let Some(l) = lane
    && slots.lane(l).is_none()
  {
    return Err(SlotError::NoLane {
      lane: l.to_string(),
    });
  }
  let id = crate::event::next_id()?;
  let path = holds_dir(dirs).join(format!("{id}.json"));
  write_once(
    &path,
    &HoldRecord {
      schema: SLOT_SCHEMA.to_string(),
      id: id.clone(),
      scope: if lane.is_some() { "lane" } else { "desk" }.to_string(),
      lane: lane.map(str::to_string),
      condition: condition.to_string(),
      node: caller.node.clone(),
    },
  )?;
  Ok((id, path))
}

/// `control unhold <id>` or `lane unhold <lane> <id>`.
pub fn unhold(
  dirs: &Dirs,
  caller: &Caller,
  lane: Option<&str>,
  id: &str,
) -> Result<PathBuf, SlotError> {
  let verb = if lane.is_some() {
    "lane unhold"
  } else {
    "control unhold"
  };
  let slots = read_strict(dirs);
  ensure_controller(&slots, caller, verb)?;
  let standing = slots
    .holds
    .iter()
    .find(|h| h.record.id == id && h.record.lane.as_deref() == lane);
  if standing.is_none() {
    return Err(SlotError::NoHold {
      id: id.to_string(),
      scope: lane.map_or(" on the desk".to_string(), |l| format!(" on lane `{l}`")),
    });
  }
  let path = holds_dir(dirs).join(format!("{id}.unheld.json"));
  write_once(
    &path,
    &UnheldRecord {
      schema: SLOT_SCHEMA.to_string(),
      node: caller.node.clone(),
    },
  )?;
  Ok(path)
}

/// `lane open`: opens a lane, or changes its type, capacity or admission.
pub fn lane_open(
  dirs: &Dirs,
  caller: &Caller,
  name: &str,
  kind: &str,
  capacity: u32,
  load_under: Option<f64>,
) -> Result<PathBuf, SlotError> {
  let slots = read_strict(dirs);
  ensure_controller(&slots, caller, "lane open")?;
  name_ok("lane", name)?;
  name_ok("lane type", kind)?;
  if name == NO_LANE {
    return Err(SlotError::BadArg {
      why: format!("`{NO_LANE}` is the name of no lane, for a negligible run"),
    });
  }
  if capacity == 0 {
    return Err(SlotError::BadArg {
      why: "a lane's capacity is at least one; close it to end it".to_string(),
    });
  }
  if let Some(under) = load_under
    && !(under.is_finite() && under > 0.0)
  {
    return Err(SlotError::BadArg {
      why: format!("--load-under {under} is not a positive load"),
    });
  }
  let path = lanes_dir(dirs).join(format!("{name}.json"));
  write(
    &path,
    &LaneRecord {
      schema: SLOT_SCHEMA.to_string(),
      name: name.to_string(),
      kind: kind.to_string(),
      capacity,
      load_under,
      node: caller.node.clone(),
    },
  )?;
  Ok(path)
}

/// `lane close`: refused while anything is granted or running in it.
pub fn lane_close(dirs: &Dirs, caller: &Caller, name: &str) -> Result<PathBuf, SlotError> {
  let slots = read_strict(dirs);
  ensure_controller(&slots, caller, "lane close")?;
  if slots.lane(name).is_none() {
    return Err(SlotError::NoLane {
      lane: name.to_string(),
    });
  }
  let count = slots.held_in(name);
  if count > 0 {
    return Err(SlotError::LaneBusy {
      lane: name.to_string(),
      count,
    });
  }
  let path = lanes_dir(dirs).join(format!("{name}.json"));
  std::fs::remove_file(&path).map_err(|cause| SlotError::Unremovable {
    path: path.clone(),
    cause,
  })?;
  Ok(path)
}

/// What an ask carries beyond its type and what.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AskArgs {
  pub lane: Option<String>,
  pub named: BTreeMap<String, String>,
  pub tags: Vec<String>,
  pub not_before: Vec<String>,
  pub holds: Vec<String>,
  pub place_of: Option<String>,
}

/// `slots ask`: queues a request and returns its id and the file written.
pub fn ask(
  dirs: &Dirs,
  caller: &Caller,
  kind: &str,
  what: &str,
  args: AskArgs,
) -> Result<(String, PathBuf), SlotError> {
  name_ok("request type", kind)?;
  one_line("what", what)?;
  if let Some(l) = &args.lane
    && l != NO_LANE
  {
    name_ok("lane", l)?;
  }
  for tag in &args.tags {
    name_ok("tag", tag)?;
  }
  for (k, v) in &args.named {
    name_ok("--named key", k)?;
    one_line("--named value", v)?;
  }
  for condition in &args.holds {
    one_line("hold condition", condition)?;
  }
  let slots = read_strict(dirs);
  for gate in &args.not_before {
    request_of(dirs, &slots, gate)?;
  }
  if let Some(prior) = &args.place_of {
    let r = &request_of(dirs, &slots, prior)?;
    // A grant ended before its start keeps its place, whether its holder
    // released it or the controller revoked it (issue 0668).
    let unrun = r.grant.is_some() && r.start.is_none() && (r.end.is_some() || r.revoke.is_some());
    let why = if !unrun {
      Some("was not granted and then released or revoked before it started")
    } else if r.ask.record.named != args.named {
      Some("named a different set")
    } else {
      None
    };
    if let Some(why) = why {
      return Err(SlotError::BadPlaceOf {
        id: prior.clone(),
        why: why.to_string(),
      });
    }
  }
  let gates = args
    .not_before
    .iter()
    .map(|id| Gate {
      kind: GATE_NOT_BEFORE.to_string(),
      text: format!("not before {id}"),
      reference: Some(id.clone()),
    })
    .chain(args.holds.iter().map(|c| Gate {
      kind: GATE_HOLD.to_string(),
      text: c.clone(),
      reference: None,
    }))
    .collect();
  let id = crate::event::next_id()?;
  let path = requests_dir(dirs).join(&id).join("ask.json");
  write_once(
    &path,
    &AskRecord {
      schema: SLOT_SCHEMA.to_string(),
      id: id.clone(),
      kind: kind.to_string(),
      what: what.to_string(),
      lane: args.lane,
      named: args.named,
      tags: args.tags,
      gates,
      place_of: args.place_of,
      by: caller.session_id.clone(),
      node: caller.node.clone(),
      seat: caller.seat.as_ref().map(|s| AskSeat {
        node: s.node.clone(),
        project: s.project.clone(),
      }),
    },
  )?;
  Ok((id, path))
}

/// `slots grant`: into every lane named, or into no lane with `none`.
///
/// Refused while a desk hold stands, a hold on a named lane stands, a
/// `not-before` gate is unmet, a named lane's load admission is not met, or
/// any named lane would go over its capacity. `load1` is asked only when a
/// named lane admits by load. Each of these refusals is recorded in the
/// request's history (issue I5967805). A refusal of a malformed grant, of a
/// request that is not asked, of a lane that is not open or of a caller that
/// is not the controller writes nothing.
pub fn grant(
  dirs: &Dirs,
  caller: &Caller,
  id: &str,
  lanes: &[String],
  load1: &dyn Fn() -> Result<f64, Unreadable>,
) -> Result<PathBuf, SlotError> {
  grant_pinned(dirs, caller, id, lanes, BTreeMap::new(), load1)
}

/// `slots grant --pin k=v,...`: a grant the controller pins to what it has
/// confirmed itself (issue I0005a5f), which `start` then holds the run to. A
/// pin the ask's own set contradicts is refused, since no start could meet
/// both.
pub fn grant_pinned(
  dirs: &Dirs,
  caller: &Caller,
  id: &str,
  lanes: &[String],
  pin: BTreeMap<String, String>,
  load1: &dyn Fn() -> Result<f64, Unreadable>,
) -> Result<PathBuf, SlotError> {
  let slots = read_strict(dirs);
  ensure_controller(&slots, caller, "slots grant")?;
  let r = &request_of(dirs, &slots, id)?;
  if r.state() != ReqState::Asked {
    return Err(wrong_state(r, "granted"));
  }
  if lanes.is_empty() {
    return Err(SlotError::BadArg {
      why: format!("a grant names at least one lane, or `--lane {NO_LANE}`"),
    });
  }
  let asked = &r.ask.record.named;
  if pin
    .iter()
    .any(|(k, v)| asked.get(k).is_some_and(|a| a != v))
  {
    return Err(SlotError::PinConflict {
      id: id.to_string(),
      asked: show_named(asked),
      pinned: show_named(&pin),
    });
  }
  let none = lanes.iter().any(|l| l == NO_LANE);
  if none && lanes.len() > 1 {
    return Err(SlotError::BadArg {
      why: format!("`--lane {NO_LANE}` grants into no lane, so it names no other"),
    });
  }
  let named: Vec<String> = if none { Vec::new() } else { lanes.to_vec() };
  let mut seen = BTreeSet::new();
  for l in &named {
    if !seen.insert(l.as_str()) {
      return Err(SlotError::BadArg {
        why: format!("lane `{l}` is named twice"),
      });
    }
  }
  let open = named
    .iter()
    .map(|l| {
      slots
        .lane(l)
        .ok_or_else(|| SlotError::NoLane { lane: l.clone() })
    })
    .collect::<Result<Vec<_>, _>>()?;
  if let Some(refused) = refusal(&slots, r, &open, load1) {
    return Err(refuse(dirs, caller, id, named, refused));
  }
  let path = requests_dir(dirs).join(id).join("grant.json");
  write_once(
    &path,
    &GrantRecord {
      schema: SLOT_SCHEMA.to_string(),
      lanes: named,
      node: caller.node.clone(),
      pin,
    },
  )?;
  Ok(path)
}

/// Why the estate refuses a well-formed grant into `open` now, or nothing: a
/// hold on the desk or on a named lane, an unmet `not-before` gate, a lane's
/// load admission, or a lane at its capacity, in that order. `load1` is asked
/// only when a named lane admits by load.
fn refusal(
  slots: &Slots,
  r: &Request,
  open: &[&LaneRecord],
  load1: &dyn Fn() -> Result<f64, Unreadable>,
) -> Option<SlotError> {
  let hold_on = |lane: Option<&str>| {
    slots
      .holds
      .iter()
      .find(|h| h.record.lane.as_deref() == lane)
  };
  if let Some(h) = hold_on(None).or_else(|| {
    open
      .iter()
      .find_map(|lane| hold_on(Some(lane.name.as_str())))
  }) {
    return Some(held(&h.record));
  }
  for gate in &r.ask.record.gates {
    if gate.kind == GATE_NOT_BEFORE
      && let Some(gating) = &gate.reference
      && !slots.request(gating).is_some_and(|g| g.end.is_some())
    {
      return Some(SlotError::GateUnmet {
        id: r.id().to_string(),
        gate: gating.clone(),
      });
    }
  }
  let mut load = None;
  for lane in open {
    if let Some(under) = lane.load_under {
      let reading = match load {
        Some(v) => v,
        None => match load1() {
          Ok(v) => *load.insert(v),
          Err(u) => {
            return Some(SlotError::LoadUnknown {
              lane: lane.name.clone(),
              why: u.why,
            });
          }
        },
      };
      if reading >= under {
        return Some(SlotError::LoadOver {
          lane: lane.name.clone(),
          load: reading,
          under,
        });
      }
    }
  }
  open.iter().find_map(|lane| {
    let held = slots.held_in(&lane.name);
    (held + 1 > lane.capacity as usize).then(|| SlotError::OverCapacity {
      lane: lane.name.clone(),
      held: u32::try_from(held).unwrap_or(u32::MAX),
      capacity: lane.capacity,
    })
  })
}

/// Records a grant that the estate refused in the request's `refused/`
/// directory (issue I5967805), and gives the refusal back. A refusal whose
/// record cannot be written comes back with the reason, never alone.
fn refuse(
  dirs: &Dirs,
  caller: &Caller,
  id: &str,
  lanes: Vec<String>,
  refusal: SlotError,
) -> SlotError {
  let record = RefusedRecord {
    schema: SLOT_SCHEMA.to_string(),
    lanes,
    why: refusal.to_string(),
    node: caller.node.clone(),
  };
  let written = crate::event::next_id()
    .map_err(SlotError::from)
    .and_then(|name| {
      let path = requests_dir(dirs)
        .join(id)
        .join("refused")
        .join(format!("{name}.json"));
      write_once(&path, &record)
    });
  match written {
    Ok(()) => refusal,
    Err(unwritten) => SlotError::RefusalUnrecorded {
      refusal: Box::new(refusal),
      record: Box::new(unwritten),
    },
  }
}

fn held(h: &HoldRecord) -> SlotError {
  SlotError::Held {
    id: h.id.clone(),
    scope: h
      .lane
      .as_ref()
      .map_or("the desk".to_string(), |l| format!("lane `{l}`")),
    condition: h.condition.clone(),
  }
}

/// `slots deny`: refuses a request still asked.
pub fn deny(dirs: &Dirs, caller: &Caller, id: &str, why: &str) -> Result<PathBuf, SlotError> {
  let slots = read_strict(dirs);
  ensure_controller(&slots, caller, "slots deny")?;
  one_line("reason", why)?;
  let r = &request_of(dirs, &slots, id)?;
  if r.state() != ReqState::Asked {
    return Err(wrong_state(r, "denied"));
  }
  let path = requests_dir(dirs).join(id).join("deny.json");
  write_once(
    &path,
    &WhyRecord {
      schema: SLOT_SCHEMA.to_string(),
      why: why.to_string(),
      node: caller.node.clone(),
    },
  )?;
  Ok(path)
}

/// `slots revoke`: ends an asked, granted or running request, freeing what it
/// held. The tool kills no process. A grant it revokes before its start is
/// one a `--place-of` ask re-asks from, as from an unrun release.
pub fn revoke(dirs: &Dirs, caller: &Caller, id: &str, why: &str) -> Result<PathBuf, SlotError> {
  let slots = read_strict(dirs);
  ensure_controller(&slots, caller, "slots revoke")?;
  one_line("reason", why)?;
  let r = &request_of(dirs, &slots, id)?;
  if r.finished() {
    return Err(wrong_state(r, "revoked"));
  }
  let path = requests_dir(dirs).join(id).join("revoke.json");
  write_once(
    &path,
    &WhyRecord {
      schema: SLOT_SCHEMA.to_string(),
      why: why.to_string(),
      node: caller.node.clone(),
    },
  )?;
  Ok(path)
}

/// Whether `caller` may start or release `r`: its holder, or a successor.
///
/// **A BOUNCE ORPHANS NO REQUEST** (issue I4a3fa16). A successor sits as the
/// node that the ask recorded, in the same project, while the holder's session
/// is not live. The liveness test is `control take`'s, so a read that cannot
/// answer refuses (issue 0680). An ask that recorded no seat keeps the rule
/// from before the fix: only its holder.
fn ensure_holder(r: &Request, caller: &Caller, claude_dir: &Path) -> Result<(), SlotError> {
  let holder = r.holder();
  if holder == caller.session_id {
    return Ok(());
  }
  let successor = match (&r.ask.record.seat, &caller.seat) {
    (Some(asked), Some(sits)) => asked.node == sits.node && asked.project == sits.project,
    _ => false,
  };
  if successor && !session_live(claude_dir, holder)? {
    return Ok(());
  }
  Err(SlotError::NotHolder {
    id: r.id().to_string(),
    by: holder.to_string(),
  })
}

fn show_named(named: &BTreeMap<String, String>) -> String {
  if named.is_empty() {
    "nothing".to_string()
  } else {
    named
      .iter()
      .map(|(k, v)| format!("{k}={v}"))
      .collect::<Vec<_>>()
      .join(" ")
  }
}

/// `slots start`: the holder starts a granted request, naming the set the ask
/// named. The asker holds it, or its successor once the asker's session is
/// gone, read from the session files under `claude_dir` (`ensure_holder`).
/// The start record names the starter, which holds it from then on.
pub fn start(
  dirs: &Dirs,
  claude_dir: &Path,
  caller: &Caller,
  id: &str,
  named: BTreeMap<String, String>,
  relayed: bool,
) -> Result<PathBuf, SlotError> {
  let slots = read_strict(dirs);
  let r = &request_of(dirs, &slots, id)?;
  ensure_holder(r, caller, claude_dir)?;
  if r.state() != ReqState::Granted {
    return Err(wrong_state(r, "started"));
  }
  let pin = r.grant.as_ref().map(|g| &g.record.pin);
  if let Some(pin) = pin.filter(|p| p.iter().any(|(k, v)| named.get(k) != Some(v))) {
    return Err(SlotError::PinUnmet {
      id: id.to_string(),
      pinned: show_named(pin),
      given: show_named(&named),
    });
  }
  let mut expected = r.ask.record.named.clone();
  expected.extend(
    pin
      .into_iter()
      .flatten()
      .map(|(k, v)| (k.clone(), v.clone())),
  );
  if expected != named {
    let asked = match pin.filter(|p| !p.is_empty()) {
      Some(p) => format!(
        "{} with the grant's pin {}",
        show_named(&r.ask.record.named),
        show_named(p)
      ),
      None => show_named(&r.ask.record.named),
    };
    return Err(SlotError::NamedMismatch {
      id: id.to_string(),
      asked,
      given: show_named(&named),
    });
  }
  let path = requests_dir(dirs).join(id).join("start.json");
  write_once(
    &path,
    &StartRecord {
      schema: SLOT_SCHEMA.to_string(),
      named,
      relayed,
      by: Some(caller.session_id.clone()),
    },
  )?;
  Ok(path)
}

/// `slots release`: the holder ends its request while it is asked, granted or
/// running (`ensure_holder`). Before a start, a granted one ends unrun, which
/// a `--place-of` ask re-asks from. One still asked is withdrawn: it ends with
/// no grant, so it leaves the queue and a re-ask asks afresh (issue 0692).
pub fn release(
  dirs: &Dirs,
  claude_dir: &Path,
  caller: &Caller,
  id: &str,
  result: Option<&str>,
  relayed: bool,
) -> Result<PathBuf, SlotError> {
  if let Some(text) = result {
    one_line("result", text)?;
  }
  let slots = read_strict(dirs);
  let r = &request_of(dirs, &slots, id)?;
  ensure_holder(r, caller, claude_dir)?;
  if !(r.holding() || r.state() == ReqState::Asked) {
    return Err(wrong_state(r, "released"));
  }
  let path = requests_dir(dirs).join(id).join("end.json");
  write_once(
    &path,
    &EndRecord {
      schema: SLOT_SCHEMA.to_string(),
      result: result.map(str::to_string),
      relayed,
    },
  )?;
  Ok(path)
}

fn stamp(at: Option<OffsetDateTime>) -> Value {
  at.and_then(iso).map_or(Value::Null, Value::String)
}

/// The reader's `controller`: null when no session holds control.
///
/// **A LIVE HOLDER IS NAMED AS IT IS NOW** (issue I86c2768). `holder` is the
/// name and pid of the holder's session file, given when the reader finds the
/// desk worn and finds that file. They replace the name and pid that the record
/// stored at the take: a session that restarts keeps its id and gets a new pid
/// and name, and `control take` knows it by its id. With no `holder`, the
/// record's name and pid stand, as for an orphaned desk.
pub fn controller_value(slots: &Slots, holder: Option<(&str, u32)>) -> Value {
  slots.live_controller().map_or(Value::Null, |c| {
    let (name, pid) = holder.unwrap_or((c.record.name.as_str(), c.record.pid));
    json!({
      "session_id": c.record.session_id,
      "name": name,
      "pid": pid,
      "node": c.record.node,
      "taken_at": stamp(c.at),
      "predecessor": c.record.predecessor,
      "hv": c.record.hv,
    })
  })
}

/// The reader's `controller_unreadable`: null, or the path and reason of a
/// `controller.json` that is there and will not parse, so a face says on its
/// control line that nobody can tell who holds control, never NO CONTROLLER
/// (vc's ruling, 2026-10-26).
pub fn controller_unreadable_value(slots: &Slots) -> Value {
  slots
    .controller_unreadable
    .as_ref()
    .map_or(Value::Null, |u| json!({ "path": u.path, "why": u.why }))
}

/// The reader's `lanes`, by name.
///
/// **EACH LANE CARRIES THE QUEUE FOR ITS TYPE** (AC-04.6): the ids of the
/// requests asked for the lane's type and not yet answered, oldest first in
/// the queue's own order. A request asks by type, so a heavy ask waits on
/// every heavy lane and shows under each; membership and order are decided
/// here, once, and every face only draws them.
pub fn lanes_value(slots: &Slots) -> Value {
  let asked = waiting(slots);
  Value::Array(
    slots
      .lanes
      .iter()
      .map(|l| {
        let in_lane = |state: ReqState| {
          slots
            .requests
            .iter()
            .filter(|r| r.state() == state && r.lanes().contains(&l.name))
            .count()
        };
        let queue: Vec<&str> = asked
          .iter()
          .filter(|r| r.ask.record.kind == l.kind)
          .map(|r| r.id())
          .collect();
        json!({
          "name": l.name,
          "type": l.kind,
          "capacity": l.capacity,
          "load_under": l.load_under,
          "granted": in_lane(ReqState::Granted),
          "running": in_lane(ReqState::Running),
          "queue": queue,
        })
      })
      .collect(),
  )
}

/// The reader's `holds`: every hold standing, oldest first.
pub fn holds_value(slots: &Slots) -> Value {
  Value::Array(
    slots
      .holds
      .iter()
      .map(|h| {
        json!({
          "id": h.record.id,
          "scope": h.record.scope,
          "lane": h.record.lane,
          "condition": h.record.condition,
          "node": h.record.node,
          "held_at": stamp(h.at),
        })
      })
      .collect(),
  )
}

fn row(r: &Request) -> Value {
  let a = &r.ask.record;
  let relayed = r.start.as_ref().is_some_and(|s| s.record.relayed)
    || r.end.as_ref().is_some_and(|e| e.record.relayed);
  json!({
    "id": a.id,
    "type": a.kind,
    "what": a.what,
    "state": r.state().as_str(),
    "lanes": r.lanes(),
    "named": a.named,
    "tags": a.tags,
    "gates": a.gates,
    "asked_at": stamp(r.ask.at),
    "started_at": stamp(r.start.as_ref().and_then(|s| s.at)),
    "ended_at": stamp(r.finished_at()),
    "relayed": relayed,
    "by": a.by,
    "refusals": r
      .refused
      .iter()
      .map(|f| {
        json!({
          "at": stamp(f.at),
          "lanes": f.record.lanes,
          "why": f.record.why,
          "node": f.record.node,
        })
      })
      .collect::<Vec<_>>(),
  })
}

/// The reader's `running_idle`: each running request whose holder `idle_name`
/// names, which is the holder's session name when that session is alive and
/// idle, oldest start first (issue 0680). The holder is the session that
/// started it ([`Request::holder`]), and `by` stays the asker. Liveness and
/// status are the caller's, read once with every other session row.
pub fn running_idle_value(slots: &Slots, idle_name: impl Fn(&str) -> Option<String>) -> Value {
  let mut running: Vec<(&Request, String)> = slots
    .requests
    .iter()
    .filter(|r| r.state() == ReqState::Running)
    .filter_map(|r| idle_name(r.holder()).map(|name| (r, name)))
    .collect();
  running.sort_by(|(a, _), (b, _)| {
    let at = |r: &Request| r.start.as_ref().and_then(|s| s.at);
    at(a).cmp(&at(b)).then_with(|| a.id().cmp(b.id()))
  });
  Value::Array(
    running
      .into_iter()
      .map(|(r, name)| {
        json!({
          "id": r.id(),
          "by": r.ask.record.by,
          "name": name,
          "lanes": r.lanes(),
          "started_at": stamp(r.start.as_ref().and_then(|s| s.at)),
        })
      })
      .collect(),
  )
}

/// Every request not finished, oldest first by its sort key, which is its own
/// `asked_at` or, for a hand-back, the `--place-of` request's: the one order
/// the queue and every lane's queue share.
///
/// **A HAND-BACK TAKES THE PRIOR REQUEST'S ID AS ITS TIE-BREAK TOO, NOT ITS
/// OWN.** `asked_at` is the ask file's mtime, and Linux stamps it from the
/// coarse clock, so two asks a few milliseconds apart can carry the same one;
/// ids are minted in order, so the tie falls to the id. A hand-back's own id
/// is newer than everything asked before it, so with its own id a tie put it
/// behind the request its place was ahead of.
fn queue_order(slots: &Slots) -> Vec<&Request> {
  let mut open: Vec<&Request> = slots.requests.iter().filter(|r| !r.finished()).collect();
  open.sort_by(|a, b| {
    let (a_place, b_place) = (place_in_queue(slots, a), place_in_queue(slots, b));
    (a_place.ask.at, a_place.id())
      .cmp(&(b_place.ask.at, b_place.id()))
      .then_with(|| a.id().cmp(b.id()))
  });
  open
}

/// The request whose place `r` takes in the queue: its `--place-of` request
/// where it has one still on record, else itself.
fn place_in_queue<'a>(slots: &'a Slots, r: &'a Request) -> &'a Request {
  r.ask
    .record
    .place_of
    .as_deref()
    .and_then(|p| slots.request(p))
    .unwrap_or(r)
}

/// The reader's `queue`: every request not finished, in `queue_order`.
pub fn queue_value(slots: &Slots) -> Value {
  Value::Array(queue_order(slots).into_iter().map(row).collect())
}

/// The requests asked and not yet answered, oldest first in `queue_order`:
/// what the controller has to judge.
pub fn waiting(slots: &Slots) -> Vec<&Request> {
  queue_order(slots)
    .into_iter()
    .filter(|r| r.state() == ReqState::Asked)
    .collect()
}

/// The reader's `recent`: the requests that ended, were denied or were revoked
/// at a moment `in_window` admits, oldest end first.
///
/// **THE WINDOW IS THE CALLER'S, AND NO TIME IS HANDED IN** (D42: no
/// intentsvcs function takes a time). `estate::join` builds `in_window` from
/// its one reading of the estate's clock, `RECENT_SECONDS` back from it, so
/// this judges only the moments its own records carry. The requests it judges
/// are `slots.recent`, which [`read_recent`] fills (issue 0692).
pub fn recent_value(slots: &Slots, in_window: impl Fn(OffsetDateTime) -> bool) -> Value {
  let mut done: Vec<&Request> = slots
    .recent
    .iter()
    .filter(|r| r.finished_at().is_some_and(&in_window))
    .collect();
  done.sort_by(|a, b| {
    a.finished_at()
      .cmp(&b.finished_at())
      .then_with(|| a.id().cmp(b.id()))
  });
  Value::Array(done.into_iter().map(row).collect())
}

/// The controller's answer to an ask, which `slots wait` waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
  Granted,
  Denied,
  Revoked,
  /// Its asker released it while it was still asked (issue 0692).
  Withdrawn,
}

/// The answer a request carries, or `None` while it is still asked.
///
/// **A REVOKE ANSWERS WHENEVER IT LANDS**: the controller may end an ask it
/// never granted, and the asker learns it the way it learns a denial. A
/// request that has started or ended was granted first. One that its asker
/// withdrew has the fold's own state for it (issue I7e52f0e).
pub fn answer(r: &Request) -> Option<Answer> {
  match r.state() {
    ReqState::Asked => None,
    ReqState::Denied => Some(Answer::Denied),
    ReqState::Revoked => Some(Answer::Revoked),
    ReqState::Withdrawn => Some(Answer::Withdrawn),
    ReqState::Granted | ReqState::Running | ReqState::Ended => Some(Answer::Granted),
  }
}

/// `slots wait`: re-reads the request every `pause` until the controller has
/// answered it, and returns it as it then stands with the answer; `None` when
/// `limit` passed with it still asked. An answer already there returns at
/// once, and with no limit it waits as long as the ask stands.
///
/// **EACH TICK READS THE REQUEST'S OWN DIRECTORY AND NOTHING ELSE**
/// ([`read_one`]): reading all of `slots/` cost every waiter a parse of the
/// estate's whole history twice a second (issue 0692).
///
/// **NO CLOCK IS READ** (D42): the time waited is the pauses counted, as the
/// daemon's lock wait counts its own, so `limit` is reached by counting and
/// the reads in between add a little to it.
pub fn wait(
  dirs: &Dirs,
  id: &str,
  limit: Option<Duration>,
  pause: Duration,
) -> Result<Option<(Request, Answer)>, SlotError> {
  let mut waited = Duration::ZERO;
  loop {
    let r = read_one(dirs, id)?;
    if let Some(said) = answer(&r) {
      return Ok(Some((r, said)));
    }
    if limit.is_some_and(|l| waited >= l) {
      return Ok(None);
    }
    std::thread::sleep(pause);
    waited += pause;
  }
}

/// One state change under `slots/requests/`: the file a step wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
  Asked,
  Granted,
  Denied,
  Started,
  Ended,
  Revoked,
}

impl Step {
  /// The word a `slots watch` line opens with, so a reader filters on it.
  pub fn as_str(self) -> &'static str {
    match self {
      Self::Asked => "asked",
      Self::Granted => "granted",
      Self::Denied => "denied",
      Self::Started => "started",
      Self::Ended => "ended",
      Self::Revoked => "revoked",
    }
  }
}

/// The steps a request's files record, in the order they are written.
fn taken(r: &Request) -> Vec<Step> {
  let mut out = vec![Step::Asked];
  for (present, step) in [
    (r.grant.is_some(), Step::Granted),
    (r.deny.is_some(), Step::Denied),
    (r.start.is_some(), Step::Started),
    (r.end.is_some(), Step::Ended),
    (r.revoke.is_some(), Step::Revoked),
  ] {
    if present {
      out.push(step);
    }
  }
  out
}

/// Every state change between two reads of `slots/`: each file that appeared
/// is one step, in request id order and, within a request, in the order its
/// files are written (vc's ruling, 2026-10-26: `slots watch` reports every
/// change, the controller's own grants, denials and revokes among them, and a
/// reader filters by the step).
pub fn steps<'a>(before: &Slots, after: &'a Slots) -> Vec<(Step, &'a Request)> {
  let had_by_id: BTreeMap<&str, &Request> = before.requests.iter().map(|r| (r.id(), r)).collect();
  let mut out = Vec::new();
  for r in &after.requests {
    let had = had_by_id
      .get(r.id())
      .copied()
      .map(taken)
      .unwrap_or_default();
    for step in taken(r) {
      if !had.contains(&step) {
        out.push((step, r));
      }
    }
  }
  out
}

/// One read for [`watch`]: the open requests, with what they name, and each
/// request finished since the watch last read that it has not yet seen
/// finished.
///
/// **A REQUEST CAN FINISH AND RETIRE BETWEEN TWO TICKS**, asked and denied
/// inside one pause and moved to the history by another reader, so the open
/// read alone would never show it. Its `finished/` marker does
/// ([`recently_marked`]): the tick reads by id each marker `known` does not
/// hold, and `known` becomes this tick's markers, so a request is read
/// finished once and the cost is the hour's finished requests' names, not the
/// history.
fn watch_read(dirs: &Dirs, known: &mut BTreeSet<String>) -> Slots {
  let mut ignored = Vec::new();
  let mut requests = read_requests(dirs, &mut ignored);
  let referenced = read_referenced(dirs, &requests, &mut ignored);
  let marked = recently_marked(dirs, &mut ignored);
  for id in marked.difference(known) {
    if let Ok(Some(r)) = read_marked(dirs, id) {
      requests.push(r);
    }
  }
  *known = marked;
  requests.sort_by(|a, b| a.id().cmp(b.id()));
  Slots {
    requests,
    referenced,
    ..Slots::default()
  }
}

/// `slots watch`: hands `emit` every state change under `slots/requests/`,
/// re-reading every `pause`, and returns when `emit` says to stop.
///
/// **IT OPENS WITH AN `Asked` STEP FOR EACH ASK ALREADY WAITING**, oldest
/// first, so a watch armed after an ask still hears of it; from then on every
/// file a step writes is one call, in [`steps`] order. `emit` returns `false`
/// when its reader has gone, which is the one way a watch ends by itself.
///
/// **A TICK READS THE OPEN REQUESTS AND THE NEWLY FINISHED, NOT THE HISTORY**
/// (`watch_read`, issue 0692).
pub fn watch(dirs: &Dirs, pause: Duration, mut emit: impl FnMut(Step, &Request) -> bool) {
  let mut known = BTreeSet::new();
  let mut before = watch_read(dirs, &mut known);
  for r in waiting(&before) {
    if !emit(Step::Asked, r) {
      return;
    }
  }
  loop {
    std::thread::sleep(pause);
    let after = watch_read(dirs, &mut known);
    for (step, r) in steps(&before, &after) {
      if !emit(step, r) {
        return;
      }
    }
    before = after;
  }
}

/// The asks waiting for the controller, oldest first, when `session_id` holds
/// control; `None` when it does not. A file that will not parse is pushed to
/// `unreadable`, as [`read`] does.
///
/// **IT READS `controller.json` AND STOPS THERE FOR ANY OTHER SESSION** (vc's
/// ruling, 2026-10-26): the prompt hook asks this on every prompt of every
/// session on the host, so a session that is not the controller pays one small
/// read and no more. It takes no lock and asks no daemon.
pub fn pending(
  dirs: &Dirs,
  session_id: &str,
  unreadable: &mut Vec<Unreadable>,
) -> Option<Vec<Request>> {
  let controller = match load::<ControllerRecord>(&controller_path(dirs)) {
    Ok(controller) => controller,
    Err(u) => {
      unreadable.push(u);
      return None;
    }
  };
  if !controller.is_some_and(|c| !c.record.released && c.record.session_id == session_id) {
    return None;
  }
  let slots = read(dirs, unreadable);
  Some(waiting(&slots).into_iter().cloned().collect())
}

/// Each session's name by its id, from Claude Code's own session files: how
/// `slots wait`, `slots watch` and `slots pending` name an asker. A session
/// file that will not parse is left out, and its session's lines show its id;
/// so is every session when there is no sessions directory, since a name only
/// labels a line and no wait should refuse for want of one.
pub fn names(claude_dir: &Path) -> Result<BTreeMap<String, String>, super::EstateError> {
  let mut ignored = Vec::new();
  let sessions = match super::read_sessions(claude_dir, &mut ignored) {
    Ok(sessions) => sessions,
    Err(super::EstateError::NoSessionsDir { .. }) => Vec::new(),
    Err(e) => return Err(e),
  };
  Ok(
    sessions
      .into_iter()
      .map(|s| (s.session_id, s.name))
      .collect(),
  )
}

#[cfg(test)]
mod tests {
  use super::*;

  struct Host {
    _dir: tempfile::TempDir,
    dirs: Dirs,
    claude: PathBuf,
  }

  fn host() -> Host {
    let dir = tempfile::tempdir().expect("tempdir");
    let dirs = Dirs::at_home(dir.path());
    let claude = dir.path().join("claude");
    std::fs::create_dir_all(claude.join("sessions")).expect("mkdir sessions");
    Host {
      _dir: dir,
      dirs,
      claude,
    }
  }

  fn who(session_id: &str, name: &str, pid: u32) -> Caller {
    Caller {
      session_id: session_id.to_string(),
      name: name.to_string(),
      pid,
      node: Some("cc".to_string()),
      seat: None,
    }
  }

  /// A Claude Code session file for `pid`, its start read through the estate
  /// module so liveness agrees with the reader on this OS.
  fn session_file(h: &Host, pid: u32, session_id: &str, name: &str) {
    let start = super::super::proc_start_of(pid)
      .expect("read a start")
      .unwrap_or_else(|| "not running".to_string());
    let body = json!({
      "pid": pid,
      "sessionId": session_id,
      "cwd": "/",
      "name": name,
      "status": "idle",
      "procStart": start,
      "startedAt": 1_792_820_660_805_u64,
      "updatedAt": 1_792_848_120_372_u64,
    });
    std::fs::write(
      h.claude.join("sessions").join(format!("{pid}.json")),
      serde_json::to_vec(&body).expect("json"),
    )
    .expect("write a session file");
  }

  fn dead_pid() -> u32 {
    let mut child = std::process::Command::new("/usr/bin/true")
      .spawn()
      .expect("spawn true");
    let pid = child.id();
    child.wait().expect("wait for true");
    pid
  }

  fn quiet() -> Result<f64, Unreadable> {
    Ok(1.0)
  }

  /// The controller on a host with `heavy`, `cargo` and `bats` lanes of
  /// capacity one.
  fn desk(h: &Host) -> Caller {
    let ctl = who("ctl", "molt-vc", std::process::id());
    session_file(h, ctl.pid, "ctl", "molt-vc");
    control_take(&h.dirs, &h.claude, &ctl, None).expect("first take");
    for lane in ["heavy", "cargo", "bats"] {
      lane_open(&h.dirs, &ctl, lane, "heavy", 1, None).expect("open a lane");
    }
    ctl
  }

  fn named(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
      .iter()
      .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
      .collect()
  }

  fn state(h: &Host, id: &str) -> ReqState {
    read_one(&h.dirs, id).expect("the request").state()
  }

  fn lanes(names: &[&str]) -> Vec<String> {
    names.iter().map(|s| (*s).to_string()).collect()
  }

  /// ST0086 AT-04.3
  /// ST0086 AT-04.8
  /// ST0086 AT-04.12
  ///
  /// AC-04.3, AC-04.8 and AC-04.12: a request folds through its files, a grant
  /// is checked against every lane it names, and a start must name the set the
  /// ask named.
  #[test]
  fn a_request_folds_through_its_files_and_capacity_holds_in_every_lane_named() {
    let h = host();
    let ctl = desk(&h);
    let me = who("me", "intent-cc", 1);
    let set = named(&[("tip", "7a3552f1e")]);
    let (a, _) = ask(
      &h.dirs,
      &me,
      "heavy",
      "0648 judge",
      AskArgs {
        named: set.clone(),
        ..AskArgs::default()
      },
    )
    .expect("ask a");
    let (b, _) = ask(&h.dirs, &me, "heavy", "dc's judge", AskArgs::default()).expect("ask b");
    assert_eq!(state(&h, &a), ReqState::Asked);

    grant(
      &h.dirs,
      &ctl,
      &a,
      &lanes(&["heavy", "cargo", "bats"]),
      &quiet,
    )
    .expect("grant a");
    assert_eq!(state(&h, &a), ReqState::Granted);
    match grant(&h.dirs, &ctl, &b, &lanes(&["cargo"]), &quiet) {
      Err(SlotError::OverCapacity {
        lane,
        held,
        capacity,
      }) => assert_eq!((lane.as_str(), held, capacity), ("cargo", 1, 1)),
      other => panic!("a second cargo grant must be over capacity: {other:?}"),
    }

    let wrong = named(&[("tip", "deadbeef")]);
    match start(&h.dirs, &h.claude, &me, &a, wrong, false) {
      Err(e @ SlotError::NamedMismatch { .. }) => assert_eq!(
        e.to_string(),
        format!("request `{a}` was asked naming tip=7a3552f1e, and this names tip=deadbeef")
      ),
      other => panic!("a start on another set must be refused naming both: {other:?}"),
    }
    start(&h.dirs, &h.claude, &me, &a, set, false).expect("start a");
    assert_eq!(state(&h, &a), ReqState::Running);
    let slots = read_strict(&h.dirs);
    assert_eq!(slots.running_by(), BTreeSet::from(["me".to_string()]));
    let lanes_now = lanes_value(&slots);
    assert_eq!(lanes_now[1]["name"], "cargo");
    assert_eq!(lanes_now[1]["running"], 1);

    release(&h.dirs, &h.claude, &me, &a, Some("fmt rc=0"), false).expect("release a");
    assert_eq!(state(&h, &a), ReqState::Ended);
    grant(&h.dirs, &ctl, &b, &lanes(&["cargo"]), &quiet).expect("a freed lane grants");
    assert!(matches!(
      release(&h.dirs, &h.claude, &me, &a, None, false),
      Err(SlotError::WrongState { .. })
    ));
  }

  /// ST0086 AT-04.8
  ///
  /// AC-04.8: `--lane none` grants a negligible run into no lane, counting
  /// against no capacity.
  #[test]
  fn a_grant_into_no_lane_counts_against_no_capacity() {
    let h = host();
    let ctl = desk(&h);
    let me = who("me", "intent-cc", 1);
    let (busy, _) = ask(&h.dirs, &me, "heavy", "busy", AskArgs::default()).expect("ask");
    grant(&h.dirs, &ctl, &busy, &lanes(&["cargo"]), &quiet).expect("fill cargo");
    let (small, _) = ask(&h.dirs, &me, "negligible", "a landing", AskArgs::default()).expect("ask");
    grant(&h.dirs, &ctl, &small, &lanes(&[NO_LANE]), &quiet).expect("grant into none");
    let slots = read_strict(&h.dirs);
    assert!(slots.request(&small).expect("small").lanes().is_empty());
    assert_eq!(slots.held_in("cargo"), 1);
    assert!(matches!(
      grant(&h.dirs, &ctl, &busy, &lanes(&[NO_LANE, "cargo"]), &quiet),
      Err(SlotError::WrongState { .. } | SlotError::BadArg { .. })
    ));
  }

  /// ST0086 AT-04.9
  ///
  /// AC-04.9: a desk hold refuses every grant and a lane hold every grant
  /// naming its lane, each naming the hold, until released.
  #[test]
  fn a_hold_refuses_grants_naming_it_until_it_is_released() {
    let h = host();
    let ctl = desk(&h);
    let me = who("me", "intent-cc", 1);
    let (a, _) = ask(&h.dirs, &me, "heavy", "a", AskArgs::default()).expect("ask");
    let (desk_hold, _) = hold(&h.dirs, &ctl, None, "until hv says continue").expect("hold");
    match grant(&h.dirs, &ctl, &a, &lanes(&["bats"]), &quiet) {
      Err(SlotError::Held { id, condition, .. }) => {
        assert_eq!(id, desk_hold);
        assert_eq!(condition, "until hv says continue");
      }
      other => panic!("a desk hold refuses every grant: {other:?}"),
    }
    assert_eq!(holds_value(&read_strict(&h.dirs))[0]["scope"], "desk");
    unhold(&h.dirs, &ctl, None, &desk_hold).expect("unhold");
    assert_eq!(holds_value(&read_strict(&h.dirs)), json!([]));

    let (lane_hold, _) = hold(&h.dirs, &ctl, Some("bats"), "bats is broken").expect("hold bats");
    assert!(matches!(
      grant(&h.dirs, &ctl, &a, &lanes(&["bats"]), &quiet),
      Err(SlotError::Held { .. })
    ));
    grant(&h.dirs, &ctl, &a, &lanes(&["cargo"]), &quiet).expect("another lane grants");
    assert!(matches!(
      unhold(&h.dirs, &ctl, None, &lane_hold),
      Err(SlotError::NoHold { .. })
    ));
    unhold(&h.dirs, &ctl, Some("bats"), &lane_hold).expect("unhold the lane");
  }

  /// ST0086 AT-04.13
  ///
  /// AC-04.13: a not-before gate refuses a grant until its request has ended.
  #[test]
  fn a_not_before_gate_refuses_a_grant_until_its_request_has_ended() {
    let h = host();
    let ctl = desk(&h);
    let me = who("me", "intent-cc", 1);
    let (first, _) = ask(&h.dirs, &me, "heavy", "build all", AskArgs::default()).expect("ask");
    let (after, _) = ask(
      &h.dirs,
      &me,
      "light",
      "the drive",
      AskArgs {
        not_before: vec![first.clone()],
        ..AskArgs::default()
      },
    )
    .expect("ask gated");
    match grant(&h.dirs, &ctl, &after, &lanes(&["bats"]), &quiet) {
      Err(SlotError::GateUnmet { gate, .. }) => assert_eq!(gate, first),
      other => panic!("an unmet gate refuses: {other:?}"),
    }
    grant(&h.dirs, &ctl, &first, &lanes(&["heavy"]), &quiet).expect("grant first");
    release(&h.dirs, &h.claude, &me, &first, None, false).expect("end first");
    grant(&h.dirs, &ctl, &after, &lanes(&["bats"]), &quiet).expect("the gate is met");
  }

  /// ST0086 AT-04.1
  /// ST0086 AT-04.10
  ///
  /// AC-04.1 and AC-04.10: the controller's writes are refused from any other
  /// session, and a holder's from any session but the asker.
  #[test]
  fn only_the_controller_grants_and_only_the_asker_starts() {
    let h = host();
    let ctl = desk(&h);
    let me = who("me", "intent-cc", 1);
    let other = who("other", "intent-dc", 2);
    let (a, _) = ask(&h.dirs, &me, "heavy", "a", AskArgs::default()).expect("ask");
    assert!(matches!(
      grant(&h.dirs, &other, &a, &lanes(&["cargo"]), &quiet),
      Err(SlotError::NotController { .. })
    ));
    assert!(matches!(
      deny(&h.dirs, &other, &a, "not yours"),
      Err(SlotError::NotController { .. })
    ));
    assert!(matches!(
      revoke(&h.dirs, &other, &a, "not yours"),
      Err(SlotError::NotController { .. })
    ));
    assert!(matches!(
      lane_open(&h.dirs, &other, "cargo", "heavy", 9, None),
      Err(SlotError::NotController { .. })
    ));
    assert!(matches!(
      lane_close(&h.dirs, &other, "cargo"),
      Err(SlotError::NotController { .. })
    ));
    assert!(matches!(
      hold(&h.dirs, &other, None, "mine now"),
      Err(SlotError::NotController { .. })
    ));
    grant(&h.dirs, &ctl, &a, &lanes(&["cargo"]), &quiet).expect("grant");
    assert!(matches!(
      start(&h.dirs, &h.claude, &other, &a, BTreeMap::new(), false),
      Err(SlotError::NotHolder { .. })
    ));
    start(&h.dirs, &h.claude, &me, &a, BTreeMap::new(), false).expect("the asker starts");
    assert!(matches!(
      release(&h.dirs, &h.claude, &other, &a, None, false),
      Err(SlotError::NotHolder { .. })
    ));
  }

  /// Issue I4a3fa16: **a bounce orphans no request.** The node's next session
  /// in the same project starts a request that its gone session asked, and
  /// releases one that its gone session started. While the asker's session is
  /// live the request stays its own, and another node, the node in another
  /// project, and every session for an ask that recorded no seat are refused.
  /// A liveness read that cannot answer refuses.
  #[test]
  fn a_bounce_orphans_no_request() {
    let h = host();
    let ctl = desk(&h);
    let sat = |session_id: &str, node: &str, project: &str| Caller {
      node: Some(node.to_string()),
      seat: Some(crate::seat::Seat {
        node: node.to_string(),
        mediator: crate::seat::UNDECLARED_MEDIATOR.to_string(),
        project: PathBuf::from(project),
      }),
      ..who(session_id, &format!("intent-{node}"), 1)
    };
    // dc's session before the bounce is a live process.
    let mut before_bounce = std::process::Command::new("/bin/sleep")
      .arg("60")
      .spawn()
      .expect("spawn the session before the bounce");
    let asker = Caller {
      pid: before_bounce.id(),
      ..sat("before", "dc", "/p")
    };
    session_file(&h, asker.pid, "before", "intent-dc");
    let unseated = who("unseated", "intent-dc", 1);
    let (a, _) = ask(
      &h.dirs,
      &asker,
      "heavy",
      "the D1 drives",
      AskArgs::default(),
    )
    .expect("a");
    let (b, _) = ask(
      &h.dirs,
      &asker,
      "heavy",
      "a run under way",
      AskArgs::default(),
    )
    .expect("b");
    let (c, _) = ask(&h.dirs, &unseated, "heavy", "no seat", AskArgs::default()).expect("c");
    grant(&h.dirs, &ctl, &a, &lanes(&["cargo"]), &quiet).expect("grant a");
    grant(&h.dirs, &ctl, &b, &lanes(&["bats"]), &quiet).expect("grant b");
    grant(&h.dirs, &ctl, &c, &lanes(&["heavy"]), &quiet).expect("grant c");
    start(&h.dirs, &h.claude, &asker, &b, BTreeMap::new(), false).expect("the asker starts b");

    let next = sat("after", "dc", "/p");
    let refused = |caller: &Caller, id: &str| {
      matches!(
        start(&h.dirs, &h.claude, caller, id, BTreeMap::new(), false),
        Err(SlotError::NotHolder { .. })
      )
    };
    assert!(refused(&next, &a), "the asker's session is live");

    before_bounce
      .kill()
      .expect("end the session before the bounce");
    before_bounce.wait().expect("reap it");
    assert!(refused(&sat("cc-next", "cc", "/p"), &a), "another node");
    assert!(
      refused(&sat("dc-there", "dc", "/q"), &a),
      "the node in another project"
    );
    assert!(refused(&next, &c), "an ask that recorded no seat");

    let sessions = h.claude.join("sessions");
    let away = h.claude.join("sessions-away");
    std::fs::rename(&sessions, &away).expect("take the sessions directory away");
    assert!(
      matches!(
        start(&h.dirs, &h.claude, &next, &a, BTreeMap::new(), false),
        Err(SlotError::NoSessionsDir { .. })
      ),
      "a liveness read that cannot answer refuses"
    );
    std::fs::rename(&away, &sessions).expect("put the sessions directory back");

    start(&h.dirs, &h.claude, &next, &a, BTreeMap::new(), false).expect("the successor starts a");
    release(&h.dirs, &h.claude, &next, &b, Some("rc 0"), false).expect("the successor ends b");
    let slots = read_strict(&h.dirs);
    assert_eq!(slots.held_by().get("after"), Some(&vec![a.clone()]));
    assert!(slots.running_by().contains("after"));
    release(&h.dirs, &h.claude, &next, &a, None, false).expect("the holder ends a");
  }

  /// ST0086 AT-04.2
  ///
  /// AC-04.2: a repeated open changes the lane's capacity, a close is refused
  /// while anything is granted in the lane and naming the count, a close of an
  /// idle lane removes it, and a lane's type is whatever the controller names.
  #[test]
  fn a_lane_reopens_to_a_new_capacity_and_closes_only_when_idle() {
    let h = host();
    let ctl = desk(&h);
    let me = who("me", "intent-cc", 1);
    let lane_named = |name: &str| -> Value {
      let all = lanes_value(&read_strict(&h.dirs));
      all
        .as_array()
        .expect("lanes is an array")
        .iter()
        .find(|l| l["name"] == name)
        .cloned()
        .unwrap_or(Value::Null)
    };

    lane_open(&h.dirs, &ctl, "cargo", "heavy", 2, None).expect("re-open at two");
    assert_eq!(lane_named("cargo")["capacity"], 2);

    lane_open(&h.dirs, &ctl, "zebra", "zebra", 1, None).expect("open a lane of any type");
    assert_eq!(lane_named("zebra")["type"], "zebra");

    let (a, _) = ask(&h.dirs, &me, "heavy", "a", AskArgs::default()).expect("ask");
    grant(&h.dirs, &ctl, &a, &lanes(&["cargo"]), &quiet).expect("grant into cargo");
    match lane_close(&h.dirs, &ctl, "cargo") {
      Err(SlotError::LaneBusy { lane, count }) => assert_eq!((lane.as_str(), count), ("cargo", 1)),
      other => panic!("a busy lane must refuse its close: {other:?}"),
    }
    assert_eq!(
      lane_named("cargo")["capacity"],
      2,
      "a refused close writes nothing"
    );

    release(&h.dirs, &h.claude, &me, &a, None, false).expect("end a");
    lane_close(&h.dirs, &ctl, "cargo").expect("an idle lane closes");
    assert_eq!(lane_named("cargo"), Value::Null);
    assert!(matches!(
      lane_close(&h.dirs, &ctl, "cargo"),
      Err(SlotError::NoLane { .. })
    ));
  }

  /// ST0086 AT-04.1
  /// ST0086 AT-04.11
  ///
  /// AC-04.1 and AC-04.11: a take is refused while the controller is live,
  /// passes over a gone one under its own name, and needs hv's words under
  /// another; the record names its predecessor.
  #[test]
  fn a_take_is_a_handover_over_a_gone_controller_under_its_own_name() {
    let h = host();
    let gone = dead_pid();
    let old = who("old", "molt-vc", gone);
    session_file(&h, gone, "old", "molt-vc");
    control_take(&h.dirs, &h.claude, &old, None).expect("a first take needs no words");

    let fresh = who("fresh", "molt-vc", std::process::id());
    session_file(&h, fresh.pid, "fresh", "molt-vc");
    let peer = who("peer", "intent-dc", 3);
    assert!(matches!(
      control_take(&h.dirs, &h.claude, &peer, None),
      Err(SlotError::NeedsHv { .. })
    ));
    let taken =
      control_take(&h.dirs, &h.claude, &fresh, None).expect("same name over a gone controller");
    assert_eq!(taken.predecessor.expect("a predecessor").session_id, "old");

    match control_take(&h.dirs, &h.claude, &peer, Some("hv: dc takes the desk")) {
      Err(SlotError::ControllerLive { name, .. }) => assert_eq!(name, "molt-vc"),
      other => panic!("a live controller refuses every take: {other:?}"),
    }

    control_release(&h.dirs, &fresh).expect("release");
    assert_eq!(controller_value(&read_strict(&h.dirs), None), Value::Null);
    assert!(matches!(
      control_take(&h.dirs, &h.claude, &peer, None),
      Err(SlotError::NeedsHv { .. })
    ));
    control_take(&h.dirs, &h.claude, &peer, Some("hv: dc takes the desk")).expect("hv's words");
    let ctl = controller_value(&read_strict(&h.dirs), None);
    assert_eq!(ctl["name"], "intent-dc");
    assert_eq!(ctl["hv"], "hv: dc takes the desk");
    assert_eq!(ctl["predecessor"]["name"], "molt-vc");
  }

  /// Issue I4debbb5: a same-name re-take with no `--hv` keeps the words hv
  /// gave the recorded controller, and a take under another name still needs
  /// its own.
  #[test]
  fn a_same_name_retake_keeps_hvs_recorded_words() {
    let h = host();
    let words = "hv: dc takes the desk";
    let gone = dead_pid();
    let old = who("old", "intent-dc", gone);
    session_file(&h, gone, "old", "intent-dc");
    control_take(&h.dirs, &h.claude, &old, Some(words)).expect("a take with hv's words");

    let fresh = who("fresh", "intent-dc", std::process::id());
    session_file(&h, fresh.pid, "fresh", "intent-dc");
    control_take(&h.dirs, &h.claude, &fresh, None).expect("same name over a gone controller");
    let ctl = controller_value(&read_strict(&h.dirs), None);
    assert_eq!(ctl["predecessor"]["session_id"], "old");
    assert_eq!(ctl["hv"], words);

    control_release(&h.dirs, &fresh).expect("release");
    let peer = who("peer", "molt-vc", 3);
    assert!(matches!(
      control_take(&h.dirs, &h.claude, &peer, None),
      Err(SlotError::NeedsHv { .. })
    ));
  }

  /// Issue If81de5f: a release is refused while a hold stands or a request is
  /// granted or running, naming each with the verb that clears it, and goes
  /// through once they are cleared.
  #[test]
  fn control_is_released_only_from_a_desk_with_nothing_standing_on_it() {
    let h = host();
    let ctl = desk(&h);
    let me = who("me", "intent-cc", 1);
    let (running, _) = ask(&h.dirs, &me, "heavy", "running", AskArgs::default()).expect("ask");
    grant(&h.dirs, &ctl, &running, &lanes(&["cargo"]), &quiet).expect("grant");
    start(&h.dirs, &h.claude, &me, &running, BTreeMap::new(), false).expect("start");
    let (granted, _) = ask(&h.dirs, &me, "heavy", "granted", AskArgs::default()).expect("ask");
    grant(&h.dirs, &ctl, &granted, &lanes(&["bats"]), &quiet).expect("grant");
    let (desk_hold, _) = hold(&h.dirs, &ctl, None, "until hv says go").expect("hold");
    let (lane_hold, _) = hold(&h.dirs, &ctl, Some("heavy"), "heavy is broken").expect("hold");

    let refused = control_release(&h.dirs, &ctl).expect_err("a release over a standing desk");
    let text = refused.to_string();
    for blocker in [
      format!("hold `{desk_hold}` (desk): until hv says go"),
      format!("hold `{lane_hold}` (lane `heavy`): heavy is broken"),
      format!("request `{running}` is running"),
      format!("request `{granted}` is granted"),
    ] {
      assert!(
        text.contains(&blocker),
        "the refusal names `{blocker}`: {text}"
      );
    }
    let remedy = crate::remedy::Remedy::remedy(&refused);
    for verb in [
      format!("intent estate control unhold {desk_hold}"),
      format!("intent estate lane unhold heavy {lane_hold}"),
      format!("intent estate slots revoke {running}"),
      format!("intent estate slots release {granted}"),
    ] {
      assert!(
        remedy.contains(&verb),
        "the remedy names `{verb}`: {remedy}"
      );
    }
    assert!(
      read_strict(&h.dirs).live_controller().is_some(),
      "a refused release writes nothing"
    );

    unhold(&h.dirs, &ctl, None, &desk_hold).expect("unhold the desk");
    unhold(&h.dirs, &ctl, Some("heavy"), &lane_hold).expect("unhold the lane");
    release(&h.dirs, &h.claude, &me, &running, None, false).expect("end the run");
    revoke(&h.dirs, &ctl, &granted, "the desk is closing").expect("revoke the grant");
    control_release(&h.dirs, &ctl).expect("an idle desk releases");
    assert_eq!(controller_value(&read_strict(&h.dirs), None), Value::Null);
  }

  /// A hand-back keeps its place: `--place-of` re-asks from a request granted
  /// and released before it started, and sorts by its `asked_at`.
  #[test]
  fn a_hand_back_keeps_its_place_from_a_request_released_unrun() {
    let h = host();
    let ctl = desk(&h);
    let me = who("me", "intent-cc", 1);
    let (first, _) = ask(&h.dirs, &me, "heavy", "first", AskArgs::default()).expect("ask");
    let (later, _) = ask(&h.dirs, &me, "heavy", "later", AskArgs::default()).expect("ask");
    assert!(matches!(
      ask(
        &h.dirs,
        &me,
        "heavy",
        "too soon",
        AskArgs {
          place_of: Some(first.clone()),
          ..AskArgs::default()
        }
      ),
      Err(SlotError::BadPlaceOf { .. })
    ));
    grant(&h.dirs, &ctl, &first, &lanes(&["heavy"]), &quiet).expect("grant");
    release(&h.dirs, &h.claude, &me, &first, Some("handed back"), false).expect("hand back");
    let (again, _) = ask(
      &h.dirs,
      &me,
      "heavy",
      "first again",
      AskArgs {
        place_of: Some(first.clone()),
        ..AskArgs::default()
      },
    )
    .expect("re-ask in place");
    let queue = queue_value(&read_strict(&h.dirs));
    let order: Vec<&str> = queue
      .as_array()
      .expect("rows")
      .iter()
      .filter_map(|r| r["id"].as_str())
      .collect();
    assert_eq!(order, vec![again.as_str(), later.as_str()]);
    let since = super::super::clock::now() - time::Duration::seconds(RECENT_SECONDS);
    let mut slots = read_strict(&h.dirs);
    slots.recent = read_recent(&h.dirs, &mut Vec::new());
    let recent = recent_value(&slots, |at| at >= since);
    assert_eq!(recent[0]["id"], first.as_str());
    assert_eq!(recent[0]["state"], "ended");
  }

  /// Issue 0668: a controller's revoke before a start keeps the place as the
  /// holder's own release does. `--place-of` re-asks from a grant the
  /// controller revoked unrun and sorts by its `asked_at`; a request revoked
  /// while still asked, or once it has started, still asks afresh.
  #[test]
  fn a_hand_back_keeps_its_place_from_a_grant_revoked_before_its_start() {
    let h = host();
    let ctl = desk(&h);
    let me = who("me", "intent-cc", 1);
    let re_ask = |prior: &str| {
      ask(
        &h.dirs,
        &me,
        "heavy",
        "again",
        AskArgs {
          place_of: Some(prior.to_string()),
          ..AskArgs::default()
        },
      )
    };
    let (first, first_file) = ask(&h.dirs, &me, "heavy", "first", AskArgs::default()).expect("ask");
    let (later, later_file) = ask(&h.dirs, &me, "heavy", "later", AskArgs::default()).expect("ask");
    // The two asks share one mtime, as Linux's coarse clock gives two asks a
    // few milliseconds apart, so the order below rests on the tie-break.
    let asked = std::fs::metadata(&first_file)
      .and_then(|m| m.modified())
      .expect("the first ask's mtime");
    std::fs::File::options()
      .write(true)
      .open(&later_file)
      .and_then(|f| f.set_modified(asked))
      .expect("pin the later ask to the first's mtime");
    grant(&h.dirs, &ctl, &first, &lanes(&["heavy"]), &quiet).expect("grant");
    revoke(&h.dirs, &ctl, &first, "the load moved").expect("revoke before the start");
    let (again, _) = re_ask(first.as_str()).expect("re-ask in place");
    let queue = queue_value(&read_strict(&h.dirs));
    let order: Vec<&str> = queue
      .as_array()
      .expect("rows")
      .iter()
      .filter_map(|r| r["id"].as_str())
      .collect();
    assert_eq!(order, vec![again.as_str(), later.as_str()]);

    let (pulled, _) = ask(&h.dirs, &me, "heavy", "pulled", AskArgs::default()).expect("ask");
    revoke(&h.dirs, &ctl, &pulled, "never granted").expect("revoke while asked");
    assert!(matches!(
      re_ask(pulled.as_str()),
      Err(SlotError::BadPlaceOf { .. })
    ));

    let (ran, _) = ask(&h.dirs, &me, "heavy", "ran", AskArgs::default()).expect("ask");
    grant(&h.dirs, &ctl, &ran, &lanes(&["heavy"]), &quiet).expect("grant");
    start(&h.dirs, &h.claude, &me, &ran, BTreeMap::new(), false).expect("start");
    revoke(&h.dirs, &ctl, &ran, "pulled mid-run").expect("revoke once started");
    assert!(matches!(
      re_ask(ran.as_str()),
      Err(SlotError::BadPlaceOf { .. })
    ));
  }

  /// ST0086 AT-04.6
  ///
  /// AC-04.6, in the reader: every lane carries the queue for its type, the
  /// asks not yet answered, oldest first in the queue's own order, so a heavy
  /// ask waits on every heavy lane and on no lane of another type, and a
  /// granted request has left every queue.
  #[test]
  fn every_lane_carries_the_queue_for_its_type_oldest_first() {
    let h = host();
    let ctl = desk(&h);
    lane_open(&h.dirs, &ctl, "light", "light", 1, None).expect("open a light lane");
    let me = who("me", "intent-cc", 1);
    let (first, _) = ask(&h.dirs, &me, "heavy", "first", AskArgs::default()).expect("ask");
    let (drive, _) = ask(&h.dirs, &me, "light", "a drive", AskArgs::default()).expect("ask");
    let (second, _) = ask(&h.dirs, &me, "heavy", "second", AskArgs::default()).expect("ask");
    let (held, _) = ask(&h.dirs, &me, "heavy", "held", AskArgs::default()).expect("ask");
    grant(&h.dirs, &ctl, &held, &lanes(&["bats"]), &quiet).expect("grant");

    let lanes_now = lanes_value(&read_strict(&h.dirs));
    let queue_of = |name: &str| -> Vec<String> {
      lanes_now
        .as_array()
        .expect("lanes")
        .iter()
        .find(|l| l["name"] == name)
        .expect("the lane")["queue"]
        .as_array()
        .expect("a queue")
        .iter()
        .map(|id| id.as_str().expect("an id").to_string())
        .collect()
    };
    for heavy in ["heavy", "cargo", "bats"] {
      assert_eq!(
        queue_of(heavy),
        vec![first.clone(), second.clone()],
        "{heavy}"
      );
    }
    assert_eq!(queue_of("light"), vec![drive]);
  }

  /// ST0086 AT-04.4
  ///
  /// AC-04.4: every file a step writes is one state change between two reads,
  /// the controller's own among them, and a request's answer is its grant,
  /// denial or revoke, which a start or an end does not undo.
  #[test]
  fn every_file_a_step_writes_is_one_state_change_and_answers_follow_the_fold() {
    let h = host();
    let ctl = desk(&h);
    let me = who("me", "intent-cc", 1);
    let mut known = BTreeSet::new();
    let mut before = watch_read(&h.dirs, &mut known);
    let mut changes = |h: &Host| -> Vec<(Step, String)> {
      let after = watch_read(&h.dirs, &mut known);
      let out = steps(&before, &after)
        .into_iter()
        .map(|(step, r)| (step, r.id().to_string()))
        .collect();
      before = after;
      out
    };

    let (a, _) = ask(&h.dirs, &me, "heavy", "a judge", AskArgs::default()).expect("ask a");
    assert_eq!(changes(&h), vec![(Step::Asked, a.clone())]);
    let asked = read_strict(&h.dirs);
    assert_eq!(answer(asked.request(&a).expect("a")), None);

    grant(&h.dirs, &ctl, &a, &lanes(&["cargo"]), &quiet).expect("grant a");
    assert_eq!(changes(&h), vec![(Step::Granted, a.clone())]);
    start(&h.dirs, &h.claude, &me, &a, BTreeMap::new(), false).expect("start a");
    assert_eq!(changes(&h), vec![(Step::Started, a.clone())]);
    release(&h.dirs, &h.claude, &me, &a, Some("rc 0"), false).expect("release a");
    assert_eq!(changes(&h), vec![(Step::Ended, a.clone())]);

    let (b, _) = ask(&h.dirs, &me, "heavy", "b", AskArgs::default()).expect("ask b");
    deny(&h.dirs, &ctl, &b, "not today").expect("deny b");
    let (c, _) = ask(&h.dirs, &me, "heavy", "c", AskArgs::default()).expect("ask c");
    revoke(&h.dirs, &ctl, &c, "the holder is gone").expect("revoke c");
    assert_eq!(
      changes(&h),
      vec![
        (Step::Asked, b.clone()),
        (Step::Denied, b.clone()),
        (Step::Asked, c.clone()),
        (Step::Revoked, c.clone()),
      ]
    );
    assert_eq!(
      changes(&h),
      Vec::<(Step, String)>::new(),
      "nothing new, nothing reported"
    );

    let answer_of = |id: &str| answer(&read_one(&h.dirs, id).expect("the request"));
    assert_eq!(
      answer_of(a.as_str()),
      Some(Answer::Granted),
      "an ended run was granted"
    );
    assert_eq!(answer_of(b.as_str()), Some(Answer::Denied));
    assert_eq!(answer_of(c.as_str()), Some(Answer::Revoked));
  }

  /// ST0086 AT-04.4
  ///
  /// AC-04.4: `wait` returns at the limit with the ask still standing, and at
  /// once with the request when the controller has answered it.
  #[test]
  fn wait_returns_at_the_limit_unanswered_and_at_once_answered() {
    let h = host();
    let ctl = desk(&h);
    let me = who("me", "intent-cc", 1);
    let (a, _) = ask(&h.dirs, &me, "heavy", "a judge", AskArgs::default()).expect("ask");
    let tick = Duration::from_millis(1);
    assert_eq!(
      wait(&h.dirs, &a, Some(Duration::ZERO), tick).expect("wait"),
      None,
      "still asked at a zero limit"
    );
    grant(&h.dirs, &ctl, &a, &lanes(&["heavy"]), &quiet).expect("grant");
    let (answered, said) = wait(&h.dirs, &a, None, tick)
      .expect("wait")
      .expect("answered");
    assert_eq!(said, Answer::Granted);
    assert_eq!(answered.state(), ReqState::Granted);
    assert_eq!(answered.lanes().to_vec(), vec!["heavy".to_string()]);
    assert!(matches!(
      wait(&h.dirs, "01NOSUCHREQUEST", Some(Duration::ZERO), tick),
      Err(SlotError::NoRequest { .. })
    ));
  }

  /// A FIFO with no writer at `path`: any reader that opens it blocks, so a
  /// read that must not touch a file is proved by putting one there.
  fn fifo_at(path: &Path) {
    let _ = std::fs::remove_file(path);
    let made = std::process::Command::new("mkfifo")
      .arg(path)
      .status()
      .expect("run mkfifo");
    assert!(made.success(), "mkfifo {}", path.display());
  }

  /// `read` run on a thread, and its answer if it comes: a read blocked on a
  /// FIFO never answers, which is the failure, rather than a hung test.
  fn answered<T: Send + 'static>(read: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
      let _ = tx.send(read());
    });
    rx.recv_timeout(Duration::from_secs(10))
      .expect("the read answered without opening a file it has no business with")
  }

  /// Issue 0692: `wait` reads its own request and nothing else. Another
  /// request's `ask.json` is a FIFO, so a wait that read the rest of `slots/`
  /// would never answer.
  #[test]
  fn wait_reads_its_own_request_and_no_other() {
    let h = host();
    let ctl = desk(&h);
    let me = who("me", "intent-cc", 1);
    let (a, _) = ask(&h.dirs, &me, "heavy", "a judge", AskArgs::default()).expect("ask");
    grant(&h.dirs, &ctl, &a, &lanes(&["heavy"]), &quiet).expect("grant");
    let other = requests_dir(&h.dirs).join("01UNRELATEDREQUEST");
    std::fs::create_dir_all(&other).expect("mkdir another request");
    fifo_at(&other.join("ask.json"));

    let (dirs, id) = (h.dirs.clone(), a.clone());
    let (answered, said) = answered(move || wait(&dirs, &id, None, Duration::from_millis(1)))
      .expect("wait")
      .expect("answered");
    assert_eq!(said, Answer::Granted);
    assert_eq!(answered.id(), a);
  }

  /// Issue 0692: an asker withdraws its own ask with `release` before any
  /// answer. It ends with no grant, leaves the queue, and `wait` answers it
  /// withdrawn rather than granted; nobody else can withdraw it, and a
  /// withdrawn ask is not a place a re-ask keeps.
  #[test]
  fn an_asker_withdraws_its_own_ask_with_release() {
    let h = host();
    let _ctl = desk(&h);
    let me = who("me", "intent-ic", 1);
    let other = who("other", "intent-cc", 2);
    let (a, _) = ask(&h.dirs, &me, "heavy", "a gate", AskArgs::default()).expect("ask");
    assert!(matches!(
      release(&h.dirs, &h.claude, &other, &a, None, false),
      Err(SlotError::NotHolder { .. })
    ));
    release(&h.dirs, &h.claude, &me, &a, None, false).expect("the asker withdraws");
    let r = read_one(&h.dirs, &a).expect("the request");
    // Issue I7e52f0e: the reader's row names the state, with no result text.
    assert_eq!(row(&r)["state"], "withdrawn");
    assert_eq!(answer(&r), Some(Answer::Withdrawn));
    // A withdrawn ask is finished: it has its end's stamp, and it leaves the
    // queue, which holds every request not finished. `waiting` alone holds only
    // asked requests, so it could not see a withdrawn ask that stayed.
    assert!(row(&r)["ended_at"].is_string(), "{}", row(&r));
    assert_eq!(queue_value(&read_strict(&h.dirs)), json!([]));
    assert!(matches!(
      release(&h.dirs, &h.claude, &me, &a, None, false),
      Err(SlotError::WrongState { .. })
    ));
    let again = AskArgs {
      place_of: Some(a.clone()),
      ..AskArgs::default()
    };
    assert!(matches!(
      ask(&h.dirs, &me, "heavy", "a gate", again),
      Err(SlotError::BadPlaceOf { .. })
    ));
  }

  /// Issue I5967805: each grant that the estate refuses is recorded in the
  /// request's history, oldest first, and the request stays asked. A grant
  /// into a lane that is not open is an argument fault and records nothing.
  #[test]
  fn a_refused_grant_is_recorded_and_an_argument_fault_is_not() {
    let h = host();
    let ctl = desk(&h);
    let me = who("me", "intent-dc", 1);
    let (a, _) = ask(&h.dirs, &me, "heavy", "holds cargo", AskArgs::default()).expect("ask a");
    let (b, _) = ask(&h.dirs, &me, "heavy", "waits", AskArgs::default()).expect("ask b");
    grant(&h.dirs, &ctl, &a, &lanes(&["cargo"]), &quiet).expect("grant a");
    let cargo_full =
      grant(&h.dirs, &ctl, &b, &lanes(&["cargo"]), &quiet).expect_err("cargo is full");
    assert!(
      matches!(cargo_full, SlotError::OverCapacity { .. }),
      "{cargo_full}"
    );
    hold(&h.dirs, &ctl, None, "the desk is held").expect("hold the desk");
    let desk_held =
      grant(&h.dirs, &ctl, &b, &lanes(&["heavy"]), &quiet).expect_err("the desk is held");
    assert!(matches!(desk_held, SlotError::Held { .. }), "{desk_held}");
    let shut =
      grant(&h.dirs, &ctl, &b, &lanes(&["shut"]), &quiet).expect_err("no lane `shut` is open");
    assert!(matches!(shut, SlotError::NoLane { .. }), "{shut}");

    let queue = queue_value(&read_strict(&h.dirs));
    let waits = queue
      .as_array()
      .and_then(|rows| rows.iter().find(|r| r["id"] == b.as_str()))
      .expect("b's row");
    assert_eq!(waits["state"], "asked");
    assert_eq!(
      waits["refusals"],
      json!([
        {"at": waits["refusals"][0]["at"], "lanes": ["cargo"], "why": cargo_full.to_string(), "node": "cc"},
        {"at": waits["refusals"][1]["at"], "lanes": ["heavy"], "why": desk_held.to_string(), "node": "cc"},
      ])
    );
    assert!(
      waits["refusals"]
        .as_array()
        .is_some_and(|all| all.iter().all(|f| f["at"].is_string())),
      "each refusal carries its stamp: {waits}"
    );
  }

  /// Issue 0692: the read that finds a request finished retires it to the
  /// history, and no live read opens it again, while `wait`, a verb and the
  /// estate's `recent` still find it by id. The retired request's `ask.json`
  /// then becomes a FIFO, so a live read that opened it would never answer.
  #[test]
  fn a_finished_request_retires_and_no_live_read_opens_it_again() {
    let h = host();
    let ctl = desk(&h);
    let me = who("me", "intent-cc", 1);
    let (done, _) = ask(&h.dirs, &me, "heavy", "done", AskArgs::default()).expect("ask done");
    grant(&h.dirs, &ctl, &done, &lanes(&["heavy"]), &quiet).expect("grant done");
    let (open, _) = ask(&h.dirs, &me, "heavy", "open", AskArgs::default()).expect("ask open");
    release(&h.dirs, &h.claude, &me, &done, Some("rc 0"), false).expect("release done");
    assert!(
      requests_dir(&h.dirs).join(&done).is_dir(),
      "a finishing step writes where it always has"
    );

    let live = read_strict(&h.dirs);
    let ids: Vec<&str> = live.requests.iter().map(Request::id).collect();
    assert_eq!(
      ids,
      vec![open.as_str()],
      "the live read holds the open request alone"
    );
    assert!(!requests_dir(&h.dirs).join(&done).exists());
    assert!(history_dir(&h.dirs).join(&done).is_dir());
    assert_eq!(state(&h, &done), ReqState::Ended);
    assert!(matches!(
      release(&h.dirs, &h.claude, &me, &done, None, false),
      Err(SlotError::WrongState { .. })
    ));
    let recent: Vec<String> = read_recent(&h.dirs, &mut Vec::new())
      .iter()
      .map(|r| r.id().to_string())
      .collect();
    assert_eq!(recent, vec![done.clone()]);

    fifo_at(&history_dir(&h.dirs).join(&done).join("ask.json"));
    let dirs = h.dirs.clone();
    let (ids, unreadable) = answered(move || {
      let mut unreadable = Vec::new();
      let slots = read(&dirs, &mut unreadable);
      let ids: Vec<String> = slots.requests.iter().map(|r| r.id().to_string()).collect();
      (ids, unreadable)
    });
    assert_eq!(ids, vec![open]);
    assert!(unreadable.is_empty(), "nothing unreadable: {unreadable:?}");
  }

  /// ST0086 AT-04.4
  ///
  /// AC-04.4: `watch` opens with the asks already waiting, reports the next
  /// change it reads, and returns when its reader says stop.
  #[test]
  fn watch_opens_with_the_waiting_asks_and_ends_when_its_reader_stops() {
    let h = host();
    let ctl = desk(&h);
    let me = who("me", "intent-cc", 1);
    let (granted, _) = ask(&h.dirs, &me, "heavy", "running", AskArgs::default()).expect("ask");
    grant(&h.dirs, &ctl, &granted, &lanes(&["cargo"]), &quiet).expect("grant");
    let (a, _) = ask(&h.dirs, &me, "heavy", "a judge", AskArgs::default()).expect("ask");

    let mut heard: Vec<(Step, String)> = Vec::new();
    watch(&h.dirs, Duration::from_millis(5), |step, r| {
      heard.push((step, r.id().to_string()));
      if step == Step::Asked {
        // A change made while the watch runs, which its next read reports.
        grant(&h.dirs, &ctl, &a, &lanes(&["heavy"]), &quiet).expect("grant a");
        return true;
      }
      false
    });
    assert_eq!(heard, vec![(Step::Asked, a.clone()), (Step::Granted, a)]);
  }

  /// ST0086 AT-04.4
  ///
  /// AC-04.4, the prompt hook's question: the waiting asks go to the session
  /// holding control and to no other, and a controller record that will not
  /// parse is reported and names nothing.
  #[test]
  fn pending_names_the_waiting_asks_to_the_controller_alone() {
    let h = host();
    let ctl = desk(&h);
    let me = who("me", "intent-cc", 1);
    let (a, _) = ask(&h.dirs, &me, "heavy", "a judge", AskArgs::default()).expect("ask");
    let mut unreadable = Vec::new();
    let to_ctl = pending(&h.dirs, &ctl.session_id, &mut unreadable).expect("the controller");
    assert_eq!(
      to_ctl.iter().map(Request::id).collect::<Vec<_>>(),
      [a.as_str()]
    );
    assert_eq!(pending(&h.dirs, &me.session_id, &mut unreadable), None);
    assert!(unreadable.is_empty(), "{unreadable:?}");
    assert_eq!(
      names(&h.claude).expect("names").get(&ctl.session_id),
      Some(&"molt-vc".to_string())
    );

    std::fs::write(controller_path(&h.dirs), "not json").expect("break the record");
    assert_eq!(pending(&h.dirs, &ctl.session_id, &mut unreadable), None);
    assert_eq!(unreadable.len(), 1, "{unreadable:?}");
  }

  /// ST0086 AT-04.6
  ///
  /// vc's condition on the prompt hook: a `controller.json` that will not
  /// parse is carried as `controller_unreadable`, so the control line names it,
  /// while `controller` stays null and the record is still listed unreadable.
  #[test]
  fn an_unparsable_controller_record_is_carried_as_unreadable() {
    let h = host();
    desk(&h);
    assert_eq!(
      controller_unreadable_value(&read_strict(&h.dirs)),
      Value::Null
    );
    std::fs::write(controller_path(&h.dirs), "not json").expect("break the record");
    let mut unreadable = Vec::new();
    let slots = read(&h.dirs, &mut unreadable);
    assert!(slots.controller.is_none());
    let u = controller_unreadable_value(&slots);
    assert!(
      u["path"]
        .as_str()
        .is_some_and(|p| p.ends_with("controller.json")),
      "{u}"
    );
    assert!(
      u["why"].as_str().is_some_and(|w| w.contains("not JSON")),
      "{u}"
    );
    assert_eq!(unreadable.len(), 1, "{unreadable:?}");
  }

  /// The refusal and its remedy, as a caller reads them.
  fn said(e: &SlotError) -> String {
    format!("{e} {}", crate::remedy::Remedy::remedy(e))
  }

  /// Issue 0680: a caller whose sessions directory is not there is told so,
  /// with the path it read and the variable that chooses it, never that its
  /// live session does not exist.
  #[test]
  fn issue_0680_an_absent_sessions_directory_is_named_as_absent() {
    let h = host();
    let sessions = h.claude.join("sessions");
    std::fs::remove_dir(&sessions).expect("remove the sessions directory");
    let said = said(&caller(&h.claude, "me", None).expect_err("no directory"));
    assert!(said.contains(&sessions.display().to_string()), "{said}");
    assert!(said.contains("CLAUDE_CONFIG_DIR"), "{said}");
  }

  /// Issue 0680: a session file that will not read is named with why, because
  /// it may be the caller's own; and when every file reads and none names the
  /// session, the refusal names the directory it read.
  #[test]
  fn issue_0680_an_unreadable_session_file_is_named_and_an_absent_session_names_its_directory() {
    let h = host();
    let sessions = h.claude.join("sessions");
    session_file(&h, std::process::id(), "someone", "intent-dc");
    let said_absent = said(&caller(&h.claude, "me", None).expect_err("no file names it"));
    assert!(
      said_absent.contains(&sessions.display().to_string()),
      "{said_absent}"
    );
    let torn = sessions.join("4242.json");
    std::fs::write(&torn, "{\"pid\":").expect("write a torn file");
    let said_torn = said(&caller(&h.claude, "me", None).expect_err("a torn file"));
    assert!(
      said_torn.contains(&torn.display().to_string()),
      "{said_torn}"
    );
  }

  /// Issue 0680: a take whose caller reads its own session file, and cannot
  /// read the live controller's, cannot tell that controller from a gone one,
  /// so it is refused, never taken over it. The caller is read as a door reads
  /// it, through [`caller`].
  #[test]
  fn issue_0680_a_take_that_cannot_read_the_controllers_file_takes_nothing() {
    let h = host();
    let ctl = desk(&h);
    let other_pid = dead_pid();
    session_file(&h, other_pid, "other", "intent-vc");
    let other = caller(&h.claude, "other", None).expect("the caller's own file reads");
    std::fs::write(
      h.claude.join("sessions").join(format!("{}.json", ctl.pid)),
      "{\"pid\":",
    )
    .expect("tear the controller's file");
    control_take(&h.dirs, &h.claude, &other, Some("hv's words"))
      .expect_err("a take that cannot read liveness");
  }
}
