//! ST0086 WP-01's SURFACE: `intent estate status`, `wip` and `prune`, and the
//! two MCP tools, driven through the real binary; and WP-03's `/estate` in the
//! explorer, driven through its key machine.
//!
//! **THE LOGIC IS `intentsvcs::estate`'s AND ITS OWN TESTS OWN IT** (vc's split,
//! 2026-10-24). These arms prove what only the surface can get wrong: that the
//! terminal form and `--format json` render the reader's answer, that an
//! unreadable session file is a warning and not a failure, that `wip` refuses
//! the two ambiguous forms with a remedy, that `prune` never touches Claude
//! Code's own files, and that the MCP tool answers the same value.
//!
//! The fixture is a whole host in a tempdir: a HOME, a Claude directory whose
//! `sessions/<pid>.json` files name REAL pids -- this test process, alive, and a
//! child that has already exited, gone, each with its start read through the
//! estate module -- and one Intent project with a board
//! whose session id matches a session file.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::common::level_three::INITIALIZE;
use crate::common::{RealDaemon, intent, mcp_session};

/// Session ids in the form Claude Code gives a session, the one form a session
/// record is written and read under (issue I2b4e015).
const COORDINATOR_SESSION: &str = "0a1b2c3d-0000-4000-8000-0000000000c0";
const ENDED_SESSION: &str = "0a1b2c3d-0000-4000-8000-0000000000e0";

/// `pid`'s start in the form Claude Code writes as `procStart` on THIS OS.
///
/// **TAKEN FROM THE ESTATE MODULE, NEVER RE-DERIVED HERE.** The form is per OS
/// (ps's `lstart` on macOS, the kernel's start time in clock ticks on Linux,
/// kovacs-sysadm's measurement of 2026-10-24), and it has one home. A fixture
/// that computed its own would agree with the reader only on the OS it was
/// written on. A pid that is not running has no start, and any value marks it.
fn proc_start(pid: u32) -> String {
  intentsvcs::estate::proc_start_of(pid)
    .expect("read a process's start")
    .unwrap_or_else(|| "not running".to_string())
}

/// A pid that has exited: a child spawned and waited for.
fn dead_pid() -> u32 {
  let mut child = Command::new("/usr/bin/true").spawn().expect("spawn true");
  let pid = child.id();
  child.wait().expect("wait for true");
  pid
}

struct Host {
  _dir: tempfile::TempDir,
  home: PathBuf,
  claude: PathBuf,
  project: PathBuf,
}

impl Host {
  fn new() -> Host {
    let dir = tempfile::tempdir().expect("the host's tempdir");
    let home = dir.path().join("home");
    let claude = home.join(".claude");
    let project = dir.path().join("proj");
    std::fs::create_dir_all(claude.join("sessions")).expect("mkdir sessions");
    std::fs::create_dir_all(&project).expect("mkdir project");
    let init = intent()
      .env("HOME", &home)
      .arg("init")
      .current_dir(&project)
      .output()
      .expect("run intent init");
    assert!(
      init.status.success(),
      "intent init: {}",
      String::from_utf8_lossy(&init.stderr)
    );
    Host {
      _dir: dir,
      home,
      claude,
      project,
    }
  }

  /// A `Command` for `intent` on this host: its HOME and its Claude directory.
  fn cmd(&self) -> Command {
    let mut c = intent();
    c.env("HOME", &self.home)
      .env("CLAUDE_CONFIG_DIR", &self.claude)
      .env_remove("CLAUDE_CODE_SESSION_ID");
    c
  }

  /// One Claude Code session file, in the shape Claude Code writes it.
  fn session(&self, pid: u32, session_id: &str, name: &str, cwd: &Path, status: &str) -> PathBuf {
    let path = self.claude.join("sessions").join(format!("{pid}.json"));
    let body = serde_json::json!({
      "pid": pid,
      "sessionId": session_id,
      "cwd": cwd,
      "startedAt": 1_792_820_660_805_u64,
      "procStart": proc_start(pid),
      "version": "2.1.310",
      "kind": "interactive",
      "entrypoint": "cli",
      "name": name,
      "status": status,
      "updatedAt": 1_792_848_120_372_u64,
      "statusUpdatedAt": 1_792_848_120_372_u64,
    });
    std::fs::write(&path, serde_json::to_vec_pretty(&body).unwrap()).expect("write a session file");
    path
  }

  /// A session file that a crash left, at a pid that another process holds
  /// now: the start it records is not that process's, so it reads as gone.
  fn crashed_session(&self, pid: u32, session_id: &str, name: &str) -> PathBuf {
    let path = self.session(pid, session_id, name, &self.project, "busy");
    let mut body: serde_json::Value =
      serde_json::from_slice(&std::fs::read(&path).expect("read it")).expect("json");
    body["procStart"] = serde_json::Value::from("not running");
    std::fs::write(&path, serde_json::to_vec_pretty(&body).unwrap()).expect("rewrite it");
    path
  }

  /// A board for `node` in the project, carrying `session_id` in its header.
  fn board(&self, node: &str, session_id: &str, focus: &str) {
    let dir = self.project.join("intent/whiteboard").join(node);
    std::fs::create_dir_all(&dir).expect("mkdir the board");
    let body = serde_json::json!({
      "schema": "intent/board@4.0",
      "node": {
        "moniker": node,
        "name": "Test Node",
        "role": "worker",
        "session_id": session_id,
        "heartbeat_at": "2026-10-24T13:00:00.000Z",
        "status": "active",
        "focus": focus,
        "claims": ["ST0001"],
        "recorded_at": "2026-10-24T13:00:00.000Z",
      },
      "items": [],
      "sent": [],
      "handled": [],
    });
    std::fs::write(
      dir.join("board.json"),
      serde_json::to_vec_pretty(&body).unwrap(),
    )
    .expect("write board.json");
  }

  fn status_json(&self) -> serde_json::Value {
    let out = self
      .cmd()
      .args(["estate", "status", "--format", "json"])
      .output()
      .expect("run estate status");
    assert!(
      out.status.success(),
      "estate status --format json: {}",
      String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).expect("estate status --format json prints one JSON value")
  }
}

fn row<'a>(v: &'a serde_json::Value, name: &str) -> &'a serde_json::Value {
  v["sessions"]
    .as_array()
    .expect("sessions is a list")
    .iter()
    .find(|r| r["name"] == name)
    .unwrap_or_else(|| panic!("no session row named {name} in {v:#}"))
}

/// AT-01.1: **the reader returns one value, schema `intent/estate-status@1`,
/// with every key present and typed, and a later package's keys at the empty
/// value of their shape.**
#[test]
fn status_json_carries_every_key_of_the_boundary_from_the_first_work_package() {
  let host = Host::new();
  let v = host.status_json();
  for key in [
    "schema",
    "host",
    "version",
    "taken_at",
    "census",
    "controller",
    "controller_unreadable",
    "controller_orphaned",
    "running_idle",
    "lanes",
    "queue",
    "recent",
    "usage",
    "sessions",
    "unreadable",
  ] {
    assert!(v.get(key).is_some(), "the boundary has no `{key}`: {v:#}");
  }
  assert_eq!(v["schema"], "intent/estate-status@1");
}

/// AT-01.3 and AT-01.5: **project, node, focus and claims are joined from
/// the board whose session id matches, never stored, and a session whose pid
/// is dead renders as gone.**
#[test]
fn status_renders_a_live_node_with_its_board_and_a_gone_session_as_gone() {
  let host = Host::new();
  let me = std::process::id();
  host.session(me, "sess-live", "proj-ic", &host.project, "busy");
  host.board("ic", "sess-live", "building the estate surface");
  let gone = dead_pid();
  host.session(gone, "sess-gone", "proj-dc", &host.project, "idle");

  let v = host.status_json();
  let live = row(&v, "proj-ic");
  assert_eq!(live["state"], "busy");
  assert_eq!(live["node"], "ic");
  assert_eq!(live["line"], "building the estate surface");
  assert_eq!(row(&v, "proj-dc")["state"], "gone");

  let out = host
    .cmd()
    .args(["estate", "status"])
    .output()
    .expect("run estate status");
  assert!(out.status.success());
  let text = String::from_utf8_lossy(&out.stdout);
  let line = text
    .lines()
    .find(|l| l.starts_with("proj-ic"))
    .unwrap_or_else(|| panic!("no proj-ic row in:\n{text}"));
  for cell in ["ic", "busy", "ST0001", "building the estate surface"] {
    assert!(
      line.contains(cell),
      "the proj-ic row lacks `{cell}`: {line}"
    );
  }
  assert!(
    text
      .lines()
      .next()
      .is_some_and(|h| h.starts_with("estate ")),
    "the terminal form opens with its header line:\n{text}"
  );
}

/// AT-01.5: **a session file that cannot be read is listed as unreadable,
/// and nobody is called gone on its account.**
#[test]
fn an_unreadable_session_file_is_a_warning_on_stderr_and_the_verb_still_answers() {
  let host = Host::new();
  host.session(
    std::process::id(),
    "sess-ok",
    "readable",
    &host.project,
    "idle",
  );
  let bad = host.claude.join("sessions").join("99999999.json");
  // A session file missing a pinned field: `cwd` is gone.
  std::fs::write(
    &bad,
    r#"{"pid": 99999999, "sessionId": "x", "name": "broken"}"#,
  )
  .expect("write a malformed session file");

  let out = host
    .cmd()
    .args(["estate", "status"])
    .output()
    .expect("run estate status");
  assert!(
    out.status.success(),
    "one unreadable file must not fail the verb: {}",
    String::from_utf8_lossy(&out.stderr)
  );
  let err = String::from_utf8_lossy(&out.stderr);
  assert!(
    err
      .lines()
      .any(|l| l.starts_with("warning: ") && l.contains("99999999.json")),
    "the unreadable file is named on stderr:\n{err}"
  );
  assert!(String::from_utf8_lossy(&out.stdout).contains("readable"));

  let v = host.status_json();
  let unreadable = v["unreadable"].as_array().expect("unreadable is a list");
  assert!(
    unreadable.iter().any(|u| u["path"]
      .as_str()
      .is_some_and(|p| p.ends_with("99999999.json"))),
    "the json form carries the same file under `unreadable`: {v:#}"
  );
}

/// AT-01.4: **`estate wip` writes only Intent's own session record, whole,
/// and prints `wrote:`.**
#[test]
fn wip_writes_a_line_the_status_shows_and_clear_removes_it() {
  let host = Host::new();
  let outside = host.home.join("elsewhere");
  std::fs::create_dir_all(&outside).unwrap();
  host.session(
    std::process::id(),
    COORDINATOR_SESSION,
    "coordinator",
    &outside,
    "busy",
  );

  let set = host
    .cmd()
    .args([
      "estate",
      "wip",
      "judging asks on the slot desk",
      "--session",
      COORDINATOR_SESSION,
    ])
    .output()
    .expect("run estate wip");
  assert!(
    set.status.success(),
    "{}",
    String::from_utf8_lossy(&set.stderr)
  );
  let said = String::from_utf8_lossy(&set.stdout);
  let path = said
    .trim()
    .strip_prefix("wrote: ")
    .unwrap_or_else(|| panic!("estate wip names what it wrote: {said}"));
  assert!(
    Path::new(path).is_file(),
    "the record it named exists: {path}"
  );

  let v = host.status_json();
  let coord = row(&v, "coordinator");
  assert_eq!(coord["line"], "judging asks on the slot desk");
  assert_eq!(coord["line_is_wip"], true);
  assert!(coord["node"].is_null());

  let clear = host
    .cmd()
    .args(["estate", "wip", "--clear", "--session", COORDINATOR_SESSION])
    .output()
    .expect("run estate wip --clear");
  assert!(
    clear.status.success(),
    "{}",
    String::from_utf8_lossy(&clear.stderr)
  );
  assert_eq!(
    String::from_utf8_lossy(&clear.stdout).trim(),
    format!("removed: {path}")
  );
  assert!(!Path::new(path).exists(), "--clear removed the record");
}

/// AT-01.7: **an estate verb's error is typed and carries a remedy.**
#[test]
fn wip_refuses_with_a_remedy_when_it_cannot_tell_what_was_meant() {
  let host = Host::new();
  for args in [
    vec!["estate", "wip", "--session", "s"],
    vec!["estate", "wip", "a line", "--clear", "--session", "s"],
    vec!["estate", "wip", "a line"],
  ] {
    let out = host
      .cmd()
      .args(&args)
      .stdin(testkit::lifeline_for(&args))
      .output()
      .expect("run estate wip");
    assert_eq!(out.status.code(), Some(1), "{args:?} refuses at 1");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("remedy:"), "{args:?} names a remedy:\n{err}");
  }
}

/// AT-01.7: **an estate verb's error is typed and carries a remedy.**
///
/// ST0086 WP-02: `--browser` refuses rather than opening a page nothing serves,
/// and refuses alongside `--format`, which asks for the opposite thing; each
/// refusal names its remedy and no browser is opened by either.
#[test]
fn status_browser_refuses_with_no_daemon_and_beside_a_format() {
  let host = Host::new();
  let out = host
    .cmd()
    .args(["estate", "status", "--browser"])
    .output()
    .expect("run estate status --browser");
  assert_eq!(
    out.status.code(),
    Some(1),
    "no daemon answers, so it refuses"
  );
  let err = String::from_utf8_lossy(&out.stderr);
  assert!(
    err.contains("no `intentd` is answering") && err.contains("intent daemon start"),
    "the refusal does not say no daemon answers and how to start one:\n{err}"
  );

  let out = host
    .cmd()
    .args(["estate", "status", "--browser", "--format", "json"])
    .output()
    .expect("run estate status --browser --format json");
  assert_eq!(out.status.code(), Some(1), "the two flags together refuse");
  let err = String::from_utf8_lossy(&out.stderr);
  assert!(
    err.contains("--browser") && err.contains("--format") && err.contains("remedy:"),
    "the refusal does not name both flags and a remedy:\n{err}"
  );
  assert!(
    out.stdout.is_empty(),
    "it printed an answer as well as refusing"
  );
}

/// `--url` refuses as `--browser` does when no daemon is answering, and beside
/// `--browser` or `--format`, each of which asks for a different answer; no
/// refusal prints a URL.
#[test]
fn status_url_refuses_with_no_daemon_and_beside_another_answer() {
  let host = Host::new();
  let out = host
    .cmd()
    .args(["estate", "status", "--url"])
    .output()
    .expect("run estate status --url");
  assert_eq!(
    out.status.code(),
    Some(1),
    "no daemon answers, so it refuses"
  );
  let err = String::from_utf8_lossy(&out.stderr);
  assert!(
    err.contains("no `intentd` is answering") && err.contains("intent daemon start"),
    "the refusal does not say no daemon answers and how to start one:\n{err}"
  );
  assert!(
    out.stdout.is_empty(),
    "it printed a URL as well as refusing"
  );

  for other in [&["--browser"][..], &["--format", "json"][..]] {
    let argv = [&["estate", "status", "--url"][..], other].concat();
    let out = host
      .cmd()
      .args(&argv)
      .stdin(testkit::lifeline_for(&argv))
      .output()
      .expect("run estate status --url beside another answer");
    assert_eq!(
      out.status.code(),
      Some(1),
      "{other:?} beside `--url` refuses"
    );
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
      err.contains("--url") && err.contains(other[0]) && err.contains("remedy:"),
      "the refusal does not name both flags and a remedy:\n{err}"
    );
    assert!(
      out.stdout.is_empty(),
      "{other:?}: it printed an answer as well as refusing"
    );
  }
}

/// `--url` prints exactly the URL `--browser` opens, then one newline, and
/// nothing else on stdout, and opens no browser itself: Intent.app's Copy URL
/// item copies that stdout whole.
///
/// **THE OPENER IS A STUB ON A `PATH` THAT HOLDS NOTHING ELSE**, so both flags
/// run without a browser opening on the machine that runs this: `open` and
/// `xdg-open` each append the URL they are handed to a file, and with no other
/// directory on `PATH` a real opener cannot be reached even if a stub went
/// missing.
#[test]
fn status_url_prints_the_url_browser_opens_and_opens_nothing() {
  use std::os::unix::fs::PermissionsExt;

  let daemon = RealDaemon::start();
  let stubs = tempfile::tempdir().expect("the stub openers' directory");
  let opened = stubs.path().join("opened");
  for opener in ["open", "xdg-open"] {
    let stub = stubs.path().join(opener);
    std::fs::write(&stub, "#!/bin/sh\nprintf '%s\\n' \"$1\" >> \"$OPENED\"\n")
      .expect("write a stub opener");
    std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755))
      .expect("make the stub opener executable");
  }
  let run = |flag: &str| {
    intent()
      .args(["estate", "status", flag])
      .env("HOME", daemon.home())
      .env("PATH", stubs.path())
      .env("OPENED", &opened)
      .current_dir(daemon.home())
      .output()
      .expect("run estate status")
  };

  let url = run("--url");
  assert_eq!(
    url.status.code(),
    Some(0),
    "`--url` exits 0:\n{}",
    String::from_utf8_lossy(&url.stderr)
  );
  assert!(!opened.exists(), "`--url` ran an opener");

  let browser = run("--browser");
  assert_eq!(
    browser.status.code(),
    Some(0),
    "`--browser` exits 0 through the stub:\n{}",
    String::from_utf8_lossy(&browser.stderr)
  );
  let handed = std::fs::read_to_string(&opened).expect("`--browser` handed the stub a URL");
  assert_eq!(
    String::from_utf8(url.stdout).expect("`--url` prints UTF-8"),
    handed,
    "`--url` prints exactly the URL `--browser` opens, one newline after it, and nothing else"
  );

  let dirs = intentsvcs::userstate::Dirs::at_home(daemon.home());
  let addr = intentsvcs::daemon::answering_loopback_under(&dirs)
    .expect("read the daemon's published address")
    .expect("the daemon answers on its loopback port");
  let token = intentsvcs::daemon::Token::read_under(&dirs).expect("read the daemon's token");
  let page = format!(
    "{}/{}/{}#token={token}&root=",
    intentsvcs::daemon::loopback_base_url(&addr),
    intentsvcs::nav::ESTATE_SEGMENT,
    intentsvcs::nav::ESTATE_DEFAULT_ITEM,
  );
  assert!(
    handed.starts_with(&page),
    "the URL is the daemon's estate page with its token in the fragment:\n{handed}"
  );
}

/// AT-01.4: **`estate prune` removes only Intent's own records for gone
/// sessions, prints `removed:` per file, and touches no Claude Code file.**
#[test]
fn prune_removes_a_gone_sessions_record_and_never_touches_the_claude_dir() {
  let host = Host::new();
  let gone = dead_pid();
  let file = host.session(gone, ENDED_SESSION, "ended", &host.home, "idle");
  let set = host
    .cmd()
    .args(["estate", "wip", "was here", "--session", ENDED_SESSION])
    .output()
    .expect("run estate wip");
  assert!(
    set.status.success(),
    "{}",
    String::from_utf8_lossy(&set.stderr)
  );
  let record = String::from_utf8_lossy(&set.stdout)
    .trim()
    .strip_prefix("wrote: ")
    .map(PathBuf::from)
    .expect("wip names its record");
  let before = std::fs::read(&file).expect("read the session file");

  let out = host
    .cmd()
    .args(["estate", "prune"])
    .output()
    .expect("run estate prune");
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  let said = String::from_utf8_lossy(&out.stdout);
  assert!(
    said
      .lines()
      .any(|l| l == format!("removed: {}", record.display())),
    "prune names the record it removed:\n{said}"
  );
  assert!(!record.exists(), "the gone session's record is removed");
  assert_eq!(
    std::fs::read(&file).expect("Claude Code's session file is still there"),
    before,
    "prune never touches Claude Code's own file"
  );
}

/// AT-01.6: **`estate status` on MCP answers the reader's value unchanged,
/// as `estate status --json` prints it.**
#[test]
fn the_mcp_tool_answers_the_same_boundary_as_the_cli() {
  let host = Host::new();
  host.session(
    std::process::id(),
    "sess-mcp",
    "proj-mcp",
    &host.project,
    "idle",
  );
  let call = r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"intent_estate_status","arguments":{}}}"#;
  let (out, frames) = mcp_session(&host.project, Some(&host.home), &[INITIALIZE, call]);
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  let answer = frames
    .iter()
    .find(|f| f["id"] == 2)
    .unwrap_or_else(|| panic!("no answer to the estate call in {frames:?}"));
  let text = answer["result"]["content"][0]["text"]
    .as_str()
    .unwrap_or_else(|| panic!("the tool answers text content: {answer:#}"));
  let v: serde_json::Value =
    serde_json::from_str(text).expect("the tool's text is the boundary JSON");
  assert_eq!(v["schema"], "intent/estate-status@1");
}

/// ST0086 WP-03: in the explorer `/estate` opens the estate view, as a push,
/// already being there pushes nothing, and an argument is refused rather than
/// guessed at.
#[test]
fn slash_estate_opens_the_estate_view_in_the_explorer() {
  use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
  use intent_cli::tui::app::{App, Step};
  use intent_cli::tui::nav::View;
  let explorer = || {
    let mut app = App::explore();
    app.commands = intent_cli::tui::commands::vocabulary(&intent_cli::spine::build(
      &intent_cli::dispatch::table(),
    ));
    app
  };
  let enter = |app: &mut App, line: &str| {
    for c in line.chars() {
      app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE), &[]);
    }
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE), &[])
  };

  let mut app = explorer();
  let step = enter(&mut app, "/estate");
  assert!(
    matches!(step, Step::Continue),
    "`/estate` is a push, not a lend: {step:?}"
  );
  assert_eq!(
    app.stack.current(),
    &View::Estate,
    "`/estate` did not open the estate"
  );
  let depth = app.stack.depth();
  enter(&mut app, "/estate");
  assert_eq!(
    app.stack.depth(),
    depth,
    "`/estate` on the estate pushed it again"
  );

  let mut app = explorer();
  enter(&mut app, "/estate rhadamanth");
  assert_ne!(
    app.stack.current(),
    &View::Estate,
    "an argument opened the view"
  );
  assert!(
    app.notice.contains("takes no argument"),
    "the refusal does not say why: {}",
    app.notice
  );
}

impl Host {
  /// `intent estate statusline` with `input` piped to it, as a statusline
  /// command pipes the JSON Claude Code hands it.
  fn statusline(&self, input: &str) -> std::process::Output {
    use std::io::Write as _;
    let mut child = self
      .cmd()
      .args(["estate", "statusline"])
      .stdin(std::process::Stdio::piped())
      .stdout(std::process::Stdio::piped())
      .stderr(std::process::Stdio::piped())
      .spawn()
      .expect("run estate statusline");
    child
      .stdin
      .take()
      .expect("the piped stdin")
      .write_all(input.as_bytes())
      .expect("write the statusline input");
    child
      .wait_with_output()
      .expect("wait for estate statusline")
  }
}

const STATUSLINE_SESSION: &str = "00000000-0000-4000-8000-000000000000";

/// AT-02.3: **`estate watch` writes the class's file and `estate unwatch`
/// removes it, each printing its `wrote:` or `removed:` line.**
#[test]
fn watch_declares_a_class_the_status_lists_and_unwatch_removes_it() {
  let host = Host::new();
  let out = host
    .cmd()
    .args(["estate", "watch", "cargo", "cargo|rustc"])
    .output()
    .expect("run estate watch");
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  let file = String::from_utf8_lossy(&out.stdout)
    .trim()
    .strip_prefix("wrote: ")
    .map(PathBuf::from)
    .expect("watch names the file it wrote");
  assert!(
    file.ends_with("census/watches/cargo.json"),
    "{}",
    file.display()
  );
  assert!(file.exists(), "the watch file is written");

  let removed = host
    .cmd()
    .args(["estate", "unwatch", "cargo"])
    .output()
    .expect("run estate unwatch");
  assert!(removed.status.success());
  assert_eq!(
    String::from_utf8_lossy(&removed.stdout).trim(),
    "removed: census class `cargo`"
  );
  assert!(!file.exists(), "unwatch removes the watch file");

  let again = host
    .cmd()
    .args(["estate", "unwatch", "cargo"])
    .output()
    .expect("run estate unwatch again");
  assert!(again.status.success(), "a repeat is a no-op, not a failure");
  assert!(
    String::from_utf8_lossy(&again.stdout).contains("was not declared; nothing changed"),
    "{}",
    String::from_utf8_lossy(&again.stdout)
  );
}

/// AT-01.7 and AT-02.3: **a bad class or a bad pattern is refused with a
/// remedy.**
#[test]
fn watch_refuses_a_bad_class_and_a_bad_pattern_with_a_remedy() {
  let host = Host::new();
  for argv in [
    ["estate", "watch", "../cargo", "cargo"],
    ["estate", "watch", "cargo", "("],
  ] {
    let out = host
      .cmd()
      .args(argv)
      .stdin(testkit::lifeline_for(&argv))
      .output()
      .expect("run estate watch");
    let said = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{argv:?}: {said}");
    assert!(said.contains("remedy:"), "{argv:?} names a remedy: {said}");
  }
}

/// AT-02.4: **`estate statusline` writes the session record's rate limits,
/// prints `wrote:` on stderr and nothing on stdout.**
#[test]
fn statusline_keeps_the_usage_and_leaves_stdout_to_the_status_line() {
  let host = Host::new();
  let input = format!(
    r#"{{"session_id":"{STATUSLINE_SESSION}","model":{{"id":"m"}},"rate_limits":{{"five_hour":{{"used_percentage":42.5,"resets_at":1792857600}}}}}}"#
  );
  let out = host.statusline(&input);
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  assert!(
    out.stdout.is_empty(),
    "stdout is the status line, so nothing goes there"
  );
  let record = String::from_utf8_lossy(&out.stderr)
    .trim()
    .strip_prefix("wrote: ")
    .map(PathBuf::from)
    .expect("the wrote: line goes to stderr");
  assert!(record.exists(), "the usage record is written");
}

/// AT-02.4: **an input with no rate_limits exits 0 and writes nothing.**
#[test]
fn statusline_with_no_rate_limits_writes_and_prints_nothing() {
  let host = Host::new();
  let out = host.statusline(&format!(
    r#"{{"session_id":"{STATUSLINE_SESSION}","model":{{"id":"m"}}}}"#
  ));
  assert!(out.status.success());
  assert!(
    out.stdout.is_empty() && out.stderr.is_empty(),
    "nothing to keep, nothing said"
  );
}

/// AT-01.7 and AT-02.4: **an input that is not JSON is refused with a
/// remedy.**
#[test]
fn statusline_refuses_an_input_that_is_not_json_with_a_remedy() {
  let host = Host::new();
  let out = host.statusline("not json");
  let said = String::from_utf8_lossy(&out.stderr);
  assert_eq!(out.status.code(), Some(1), "{said}");
  assert!(said.contains("remedy:"), "{said}");
  assert!(
    out.stdout.is_empty(),
    "a refusal never reaches the status line"
  );
}

/// Runs `intent estate <args>` as the Claude Code session `session_id`.
fn slot(host: &Host, session_id: &str, args: &[&str]) -> std::process::Output {
  let argv = [&["estate"][..], args].concat();
  host
    .cmd()
    .env("CLAUDE_CODE_SESSION_ID", session_id)
    .args(&argv)
    .stdin(testkit::lifeline_for(&argv))
    .output()
    .expect("run an estate slot verb")
}

fn ok_out(o: &std::process::Output) -> String {
  assert!(
    o.status.success(),
    "stdout: {}\nstderr: {}",
    String::from_utf8_lossy(&o.stdout),
    String::from_utf8_lossy(&o.stderr)
  );
  String::from_utf8_lossy(&o.stdout).into_owned()
}

/// ST0086 AT-04.6
///
/// AC-04.1 to AC-04.3 and AC-04.6 through the binary: a controller takes
/// control and opens lanes, a session asks, the controller grants into two
/// lanes, the holder starts and releases, and `estate status` shows each step
/// in the reader's keys and, in its terminal form, the host's lines.
#[test]
fn a_booking_goes_from_ask_to_release_and_the_status_shows_every_step() {
  let host = Host::new();
  let me = std::process::id();
  host.session(me, "s-ctl", "molt-vc", &host.project, "idle");

  let took = ok_out(&slot(&host, "s-ctl", &["control", "take", "--node", "vc"]));
  assert!(took.contains("ok: control taken by `molt-vc`"), "{took}");
  for lane in ["heavy", "cargo"] {
    ok_out(&slot(
      &host,
      "s-ctl",
      &["lane", "open", lane, "--type", "heavy", "--capacity", "1"],
    ));
  }
  let asked = ok_out(&slot(
    &host,
    "s-ctl",
    &[
      "slots",
      "ask",
      "heavy",
      "0648 judge",
      "--named",
      "tip=7a3552f1e,patch_id=7c704836",
      "--tag",
      "security",
    ],
  ));
  let id = asked
    .lines()
    .find_map(|l| l.strip_prefix("asked: "))
    .expect("ask prints the id")
    .to_string();

  ok_out(&slot(
    &host,
    "s-ctl",
    &["slots", "grant", &id, "--lane", "heavy,cargo"],
  ));
  let v = host.status_json();
  assert_eq!(v["controller"]["name"], "molt-vc");
  assert_eq!(v["controller"]["node"], "vc");
  assert_eq!(v["queue"][0]["state"], "granted");
  assert_eq!(
    v["queue"][0]["lanes"],
    serde_json::json!(["heavy", "cargo"])
  );
  assert_eq!(v["queue"][0]["tags"], serde_json::json!(["security"]));
  assert_eq!(v["queue"][0]["named"]["tip"], "7a3552f1e");
  assert_eq!(v["lanes"][1]["granted"], 1);

  // AT-04.6, the verb's share: the terminal form ends with the host's lines,
  // the controller and the lane the grant fills among them, with its holder.
  let status = host
    .cmd()
    .env("COLUMNS", "200")
    .args(["estate", "status"])
    .output()
    .expect("run estate status");
  let text = ok_out(&status);
  // Lanes are read in name order, so `cargo` carries the label and `heavy`,
  // the second, an empty one padded to it.
  for start in [
    "control  molt-vc in ",
    "lanes    cargo  heavy  1/1  full",
    "         heavy  heavy  1/1  full",
  ] {
    assert!(
      text.lines().any(|l| l.starts_with(start)),
      "no line opening `{start}` in:\n{text}"
    );
  }
  assert!(text.contains("granted  molt-vc  0648 judge"), "{text}");

  let refused = slot(
    &host,
    "s-ctl",
    &[
      "slots",
      "start",
      &id,
      "--named",
      "tip=deadbeef,patch_id=7c704836",
    ],
  );
  assert!(
    !refused.status.success(),
    "a start on other bytes is refused"
  );
  ok_out(&slot(
    &host,
    "s-ctl",
    &[
      "slots",
      "start",
      &id,
      "--named",
      "tip=7a3552f1e,patch_id=7c704836",
    ],
  ));
  let v = host.status_json();
  assert_eq!(v["queue"][0]["state"], "running");
  assert!(v["queue"][0]["started_at"].is_string(), "{v}");
  assert_eq!(row(&v, "molt-vc")["state"], "heavy");
  assert_eq!(
    row(&v, "molt-vc")["slots"],
    serde_json::json!([id.as_str()])
  );

  ok_out(&slot(
    &host,
    "s-ctl",
    &["slots", "release", &id, "--result", "every leg rc 0"],
  ));
  let v = host.status_json();
  assert_eq!(v["queue"], serde_json::json!([]));
  assert_eq!(v["recent"][0]["id"], id.as_str());
  assert_eq!(v["recent"][0]["state"], "ended");
  assert!(v["recent"][0]["ended_at"].is_string(), "{v}");
  assert_eq!(v["holds"], serde_json::json!([]));
}

/// vc decision 88: a flag foreign to the chosen verb is refused by name, and a
/// slot verb run in no Claude Code session is refused before it writes.
#[test]
fn a_foreign_flag_and_a_run_outside_any_session_are_refused() {
  let host = Host::new();
  let me = std::process::id();
  host.session(me, "s-ctl", "molt-vc", &host.project, "idle");

  let foreign = slot(
    &host,
    "s-ctl",
    &["slots", "grant", "01X", "--tag", "security"],
  );
  assert!(!foreign.status.success());
  assert!(
    String::from_utf8_lossy(&foreign.stderr)
      .contains("`--tag` is not a flag of `estate slots grant`"),
    "{}",
    String::from_utf8_lossy(&foreign.stderr)
  );
  // Part B's verbs keep the rule: `--timeout` is `wait`'s alone, and `watch`
  // names no request.
  let timeout = slot(&host, "s-ctl", &["slots", "grant", "01X", "--timeout", "5"]);
  assert!(
    String::from_utf8_lossy(&timeout.stderr)
      .contains("`--timeout` is not a flag of `estate slots grant`"),
    "{}",
    String::from_utf8_lossy(&timeout.stderr)
  );
  let named = slot(&host, "s-ctl", &["slots", "watch", "01X"]);
  assert!(!named.status.success());
  assert!(
    String::from_utf8_lossy(&named.stderr).contains("`estate slots watch` takes no argument"),
    "{}",
    String::from_utf8_lossy(&named.stderr)
  );

  let outside = host
    .cmd()
    .args(["estate", "control", "take"])
    .output()
    .expect("run control take outside a session");
  assert!(!outside.status.success());
  assert!(
    String::from_utf8_lossy(&outside.stderr).contains("runs in no Claude Code session"),
    "{}",
    String::from_utf8_lossy(&outside.stderr)
  );
  assert!(
    !host
      .home
      .join(".local/state/intent/estate/slots/controller.json")
      .exists(),
    "nothing was written"
  );
}

/// Issue 0661: a flag a sibling verb declares is refused at parse now that
/// each verb's leaf carries only its own flags, and the refusal keeps the two
/// lines and the exit it had when render made it. One verb of each slot row.
#[test]
fn a_sibling_verbs_flag_is_refused_with_both_lines_at_exit_1() {
  let host = Host::new();
  let me = std::process::id();
  host.session(me, "s-ctl", "molt-vc", &host.project, "idle");
  for (args, verb, flag) in [
    (
      &["slots", "release", "01X", "--named", "tip=x"][..],
      "estate slots release",
      "--named",
    ),
    (
      &["control", "release", "--hv", "words"][..],
      "estate control release",
      "--hv",
    ),
    (
      &["lane", "close", "builds", "--capacity", "1"][..],
      "estate lane close",
      "--capacity",
    ),
  ] {
    let out = slot(&host, "s-ctl", args);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{args:?}: {stderr}");
    assert!(
      stderr.contains(&format!("error: `{flag}` is not a flag of `{verb}`")),
      "{args:?}: {stderr}"
    );
    assert!(
      stderr.contains(&format!("remedy: `{verb}` takes ")),
      "{args:?}: {stderr}"
    );
    assert!(
      stderr.contains(&format!(
        "; `intent {verb} --help` names the flags it reads"
      )),
      "{args:?}: {stderr}"
    );
  }
}

/// Issue 0661: a flag given before the verb used to be parsed onto the slot's
/// parent, where no verb read it, and the verb ran without it. It is refused
/// by name at parse now, before anything is written.
#[test]
fn a_flag_given_before_the_verb_is_refused_by_name() {
  let host = Host::new();
  let me = std::process::id();
  host.session(me, "s-ctl", "molt-vc", &host.project, "idle");
  let out = slot(
    &host,
    "s-ctl",
    &["slots", "--named", "tip=x", "release", "01X"],
  );
  let stderr = String::from_utf8_lossy(&out.stderr);
  assert_eq!(out.status.code(), Some(1), "{stderr}");
  assert!(
    stderr.contains("error: `--named` is not a flag of `estate slots`"),
    "{stderr}"
  );
  assert!(
    stderr.contains(
      "remedy: a flag goes after the verb that reads it; `intent estate slots <verb> --help` names that verb's flags"
    ),
    "{stderr}"
  );
}

/// A controller with one heavy lane on `host`, and an ask for each `what`,
/// whose ids come back in order.
fn desk_with_asks(host: &Host, whats: &[&str]) -> Vec<String> {
  host.session(
    std::process::id(),
    "s-ctl",
    "molt-vc",
    &host.project,
    "idle",
  );
  ok_out(&slot(host, "s-ctl", &["control", "take"]));
  ok_out(&slot(
    host,
    "s-ctl",
    &[
      "lane",
      "open",
      "heavy",
      "--type",
      "heavy",
      "--capacity",
      "1",
    ],
  ));
  whats
    .iter()
    .map(|&what| {
      ok_out(&slot(host, "s-ctl", &["slots", "ask", "heavy", what]))
        .lines()
        .find_map(|l| l.strip_prefix("asked: "))
        .expect("ask prints the id")
        .to_string()
    })
    .collect()
}

/// Issue I0005a5f through the binary: `grant --pin` holds the run to what the
/// controller confirmed, `start` refuses a set that does not name it, a pin
/// the ask's own set contradicts is refused at the grant, and grant's
/// positionals carry help.
#[test]
fn a_grant_pins_the_run_and_its_arguments_say_what_they_are() {
  let host = Host::new();
  let ids = desk_with_asks(&host, &["pinned"]);
  let id = &ids[0];
  ok_out(&slot(
    &host,
    "s-ctl",
    &[
      "slots",
      "grant",
      id,
      "--lane",
      "heavy",
      "--pin",
      "tip=7a3552f1e",
    ],
  ));
  let unpinned = slot(&host, "s-ctl", &["slots", "start", id]);
  assert!(
    !unpinned.status.success(),
    "a start naming no pin is refused"
  );
  let stderr = String::from_utf8_lossy(&unpinned.stderr);
  assert!(
    stderr.contains(&format!(
      "request `{id}` was granted pinned to tip=7a3552f1e"
    )),
    "{stderr}"
  );
  ok_out(&slot(
    &host,
    "s-ctl",
    &["slots", "start", id, "--named", "tip=7a3552f1e"],
  ));
  assert_eq!(host.status_json()["queue"][0]["state"], "running");

  let asked = ok_out(&slot(
    &host,
    "s-ctl",
    &["slots", "ask", "heavy", "named", "--named", "tip=7a3552f1e"],
  ));
  let other = asked
    .lines()
    .find_map(|l| l.strip_prefix("asked: "))
    .expect("ask prints the id");
  let conflict = slot(
    &host,
    "s-ctl",
    &[
      "slots",
      "grant",
      other,
      "--lane",
      "none",
      "--pin",
      "tip=deadbeef",
    ],
  );
  assert!(
    !conflict.status.success(),
    "a pin the ask contradicts is refused"
  );
  let stderr = String::from_utf8_lossy(&conflict.stderr);
  assert!(
    stderr.contains("so a pin to tip=deadbeef could never start"),
    "{stderr}"
  );
  let v = host.status_json();
  let still = v["queue"]
    .as_array()
    .expect("a queue")
    .iter()
    .find(|r| r["id"] == other)
    .expect("the refused ask is still queued");
  assert_eq!(still["state"], "asked");

  let help = ok_out(&slot(&host, "s-ctl", &["slots", "grant", "--help"]));
  for slot_name in ["[SUBJECT]", "[TEXT]"] {
    let line = help
      .lines()
      .find(|l| l.trim_start().starts_with(slot_name))
      .unwrap_or_else(|| panic!("grant --help lists {slot_name}:\n{help}"));
    assert!(
      !line.trim_start()[slot_name.len()..].trim().is_empty(),
      "{slot_name} carries help: {line}"
    );
  }
}

/// ST0086 AT-04.4
///
/// AC-04.4, `slots wait` through the binary: an ask still standing at the
/// timeout says so and exits 4, and an answered one prints its line and exits
/// 0 when granted and 1 when denied (vc's ruling: INV-04's codes).
#[test]
fn wait_prints_the_answer_and_exits_by_it() {
  let host = Host::new();
  let ids = desk_with_asks(&host, &["a judge", "a second judge", "a third judge"]);
  let (kept, refused, left) = (&ids[0], &ids[1], &ids[2]);

  let waited = slot(&host, "s-ctl", &["slots", "wait", left, "--timeout", "0"]);
  assert_eq!(
    waited.status.code(),
    Some(4),
    "{}",
    String::from_utf8_lossy(&waited.stderr)
  );
  assert_eq!(
    String::from_utf8_lossy(&waited.stdout).trim(),
    format!("waiting: {left} is still asked after 0s")
  );

  ok_out(&slot(
    &host,
    "s-ctl",
    &["slots", "grant", kept, "--lane", "heavy"],
  ));
  let granted = ok_out(&slot(&host, "s-ctl", &["slots", "wait", kept]));
  assert_eq!(
    granted.trim(),
    format!("granted: {kept} heavy by molt-vc -- a judge (into heavy)")
  );

  ok_out(&slot(
    &host,
    "s-ctl",
    &["slots", "deny", refused, "not today"],
  ));
  let denied = slot(&host, "s-ctl", &["slots", "wait", refused]);
  assert_eq!(denied.status.code(), Some(1));
  assert_eq!(
    String::from_utf8_lossy(&denied.stdout).trim(),
    format!("denied: {refused} heavy by molt-vc -- a second judge (why: not today)")
  );
}

/// A child the arm kills if it ends while the child still runs, so a watch
/// that failed to stop cannot outlive the test.
struct Running(std::process::Child);

impl Drop for Running {
  fn drop(&mut self) {
    let _ = self.0.kill();
    let _ = self.0.wait();
  }
}

/// ST0086 AT-04.4
///
/// AC-04.4, `slots watch` through the binary: it opens with the ask already
/// waiting and prints the controller's grant as its next line, and when its
/// reader goes away, as a stopped Monitor's or `| head -n 1`'s does, the next
/// write ends it with exit 0 and no panic (vc's ruling, the broken-pipe class).
#[test]
fn watch_prints_each_change_and_ends_cleanly_when_its_reader_goes() {
  use std::io::{BufRead, BufReader, Read};
  let host = Host::new();
  let ids = desk_with_asks(&host, &["a judge"]);
  let id = &ids[0];

  let mut watch = Running(
    host
      .cmd()
      .args(["estate", "slots", "watch"])
      .stdin(std::process::Stdio::null())
      .stdout(std::process::Stdio::piped())
      .stderr(std::process::Stdio::piped())
      .spawn()
      .expect("start the watch"),
  );
  let stdout = watch.0.stdout.take().expect("the watch's stdout");
  let (tx, rx) = std::sync::mpsc::channel();
  let reader = std::thread::spawn(move || {
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
      if tx.send(line).is_err() {
        break;
      }
    }
  });
  let next = |rx: &std::sync::mpsc::Receiver<String>| {
    rx.recv_timeout(std::time::Duration::from_secs(20))
      .expect("a line from the watch")
  };
  assert_eq!(
    next(&rx),
    format!("asked: {id} heavy by molt-vc -- a judge")
  );
  ok_out(&slot(
    &host,
    "s-ctl",
    &["slots", "grant", id, "--lane", "heavy"],
  ));
  assert_eq!(
    next(&rx),
    format!("granted: {id} heavy by molt-vc -- a judge (into heavy)")
  );

  // The reader goes: the forwarding thread stops at the next line it is
  // handed and closes the pipe, so the write after that one meets no reader.
  drop(rx);
  ok_out(&slot(&host, "s-ctl", &["slots", "start", id]));
  let pause = std::time::Duration::from_millis(50);
  for _ in 0..400 {
    if reader.is_finished() {
      break;
    }
    std::thread::sleep(pause);
  }
  assert!(reader.is_finished(), "the reader never saw the start");
  ok_out(&slot(&host, "s-ctl", &["slots", "release", id]));
  let status = (0..400)
    .find_map(|_| {
      let done = watch.0.try_wait().expect("poll the watch");
      if done.is_none() {
        std::thread::sleep(pause);
      }
      done
    })
    .expect("the watch ended once its reader had gone");
  let mut err = String::new();
  watch
    .0
    .stderr
    .take()
    .expect("the watch's stderr")
    .read_to_string(&mut err)
    .expect("read the watch's stderr");
  assert!(status.success(), "{status:?}: {err}");
  assert!(!err.contains("panicked"), "{err}");
}

/// ST0086 AT-04.4
///
/// AC-04.4, the prompt hook's verb through the binary: `slots pending` names
/// the waiting ask to the session holding control, prints nothing to any other
/// session or outside one, and exits 0 every time.
#[test]
fn pending_names_the_waiting_ask_to_the_controller_and_nothing_to_others() {
  let host = Host::new();
  let ids = desk_with_asks(&host, &["a judge"]);
  let id = &ids[0];

  let to_ctl = ok_out(&slot(&host, "s-ctl", &["slots", "pending"]));
  assert!(
    to_ctl
      .lines()
      .any(|l| l == format!("asked: {id} heavy by molt-vc -- a judge")),
    "{to_ctl}"
  );
  let to_other = ok_out(&slot(&host, "s-other", &["slots", "pending"]));
  assert!(to_other.is_empty(), "{to_other}");
  let outside = host
    .cmd()
    .args(["estate", "slots", "pending"])
    .output()
    .expect("run pending outside a session");
  assert!(outside.status.success());
  assert!(
    outside.stdout.is_empty() && outside.stderr.is_empty(),
    "{}{}",
    String::from_utf8_lossy(&outside.stdout),
    String::from_utf8_lossy(&outside.stderr)
  );
}

/// STae4f787 (WP bdd64f8e), through the binary: the prompt hook drops stderr,
/// so a request file the Desk could not read is said on stdout with its
/// remedy, and a session that is not the Desk is told nothing.
#[test]
fn an_unreadable_request_is_said_to_the_desk_on_stdout_with_its_remedy() {
  let host = Host::new();
  desk_with_asks(&host, &["a judge"]);
  let ask = host
    .home
    .join(".local/state/intent/estate/slots/requests/planted/ask.json");
  std::fs::create_dir_all(ask.parent().expect("the request's dir"))
    .expect("mkdir the request's dir");
  std::fs::write(&ask, "not json").expect("plant a broken ask");

  let to_ctl = ok_out(&slot(&host, "s-ctl", &["slots", "pending"]));
  assert!(
    to_ctl.lines().any(|l| l.starts_with("intent estate: `")
      && l.contains("planted/ask.json` could not be read: not JSON")),
    "{to_ctl}"
  );
  assert!(
    to_ctl
      .lines()
      .any(|l| l.starts_with("  remedy: check the file")),
    "{to_ctl}"
  );
  let to_other = ok_out(&slot(&host, "s-other", &["slots", "pending"]));
  assert!(to_other.is_empty(), "{to_other}");
}

/// ST0086 AT-04.5
///
/// AC-04.5 through the binary: `estate init` renders a coordinator's working
/// directory from the install's templates, the contract and the hooks, the
/// hooks byte for byte the template every project gets; a re-run writes
/// nothing, a file there that differs refuses the run, and so does a directory
/// inside an Intent project (vc's rulings, 2026-10-26).
#[test]
fn estate_init_renders_a_coordinator_and_never_overwrites() {
  let host = Host::new();
  let desk = host.home.join("coordinator");
  let first = host
    .cmd()
    .args(["estate", "init"])
    .arg(&desk)
    .output()
    .expect("run estate init");
  let out = ok_out(&first);
  for name in ["AGENTS.md", "CLAUDE.md", ".claude/settings.json"] {
    let line = format!("wrote: {}", desk.join(name).display());
    assert!(out.lines().any(|l| l == line), "no `{line}` in:\n{out}");
  }
  assert_eq!(
    std::fs::read(desk.join(".claude/settings.json")).expect("read the coordinator's settings"),
    std::fs::read(testkit::repo_root().join("lib/templates/.claude/settings.json"))
      .expect("read the project template's settings"),
    "the coordinator's hooks are the project template's"
  );
  let agents = std::fs::read_to_string(desk.join("AGENTS.md")).expect("read AGENTS.md");
  assert!(agents.contains("`intent estate control take`"), "{agents}");
  assert!(!agents.contains("[["), "a token reached the file: {agents}");

  let again = ok_out(
    &host
      .cmd()
      .args(["estate", "init"])
      .arg(&desk)
      .output()
      .expect("run estate init again"),
  );
  assert!(again.starts_with("ok: nothing changed"), "{again}");
  assert!(!again.contains("wrote: "), "{again}");

  std::fs::write(desk.join("CLAUDE.md"), "my own\n").expect("edit CLAUDE.md by hand");
  let refused = host
    .cmd()
    .args(["estate", "init"])
    .arg(&desk)
    .output()
    .expect("run estate init over an edit");
  assert!(!refused.status.success());
  assert!(
    String::from_utf8_lossy(&refused.stderr)
      .contains("differ from what `intent estate init` renders"),
    "{}",
    String::from_utf8_lossy(&refused.stderr)
  );
  assert_eq!(
    std::fs::read_to_string(desk.join("CLAUDE.md")).expect("read CLAUDE.md"),
    "my own\n",
    "the edit stands"
  );

  let project_agents = std::fs::read(host.project.join("AGENTS.md")).ok();
  let inside = host
    .cmd()
    .args(["estate", "init"])
    .current_dir(&host.project)
    .output()
    .expect("run estate init inside a project");
  assert!(!inside.status.success());
  assert!(
    String::from_utf8_lossy(&inside.stderr).contains("is inside an Intent project"),
    "{}",
    String::from_utf8_lossy(&inside.stderr)
  );
  assert_eq!(
    std::fs::read(host.project.join("AGENTS.md")).ok(),
    project_agents,
    "nothing was written in the project"
  );
}

/// ST0086 AT-04.6
///
/// vc's condition on the prompt hook, through the binary: a controller record
/// that will not parse is the reader's `controller_unreadable` and the
/// terminal form's control line, never NO CONTROLLER, so dropping the hook's
/// stderr is never the only place it lands.
#[test]
fn an_unreadable_controller_record_is_named_where_a_person_looks() {
  let host = Host::new();
  let record = host
    .home
    .join(".local/state/intent/estate/slots/controller.json");
  std::fs::create_dir_all(record.parent().expect("the slots dir")).expect("mkdir the slots dir");
  std::fs::write(&record, "not json").expect("plant a broken record");

  let v = host.status_json();
  assert_eq!(v["controller"], serde_json::Value::Null);
  assert!(
    v["controller_unreadable"]["why"]
      .as_str()
      .is_some_and(|w| w.contains("not JSON")),
    "{v:#}"
  );
  let status = host
    .cmd()
    .env("COLUMNS", "200")
    .args(["estate", "status"])
    .output()
    .expect("run estate status");
  let text = ok_out(&status);
  assert!(
    text
      .lines()
      .any(|l| l.starts_with("control  controller record UNREADABLE at ")),
    "{text}"
  );
  assert!(!text.contains("NO CONTROLLER"), "{text}");
}

// ST0092 WP-08: the Desk is a hat. The duties have one template source, a
// node that is not its board's mediator takes control only on hv's words, the
// wearer's pickup and `wb status` show the hat, and a desk whose controller's
// session is gone reads orphaned and shows on no board.

/// Runs `intent wb <args>` in the host's project as the Claude Code session
/// `session_id`.
fn wb(host: &Host, session_id: &str, args: &[&str]) -> std::process::Output {
  let argv = [&["wb"][..], args].concat();
  host
    .cmd()
    .env("CLAUDE_CODE_SESSION_ID", session_id)
    .current_dir(&host.project)
    .args(&argv)
    .stdin(testkit::lifeline_for(&argv))
    .output()
    .expect("run an intent wb verb")
}

/// Registers `node` and picks it up as `session_id`, whose session file is
/// written with `pid`, so the board records the session the way a real node's
/// pickup does.
fn seat(host: &Host, node: &str, session_id: &str, pid: u32) {
  host.session(
    pid,
    session_id,
    &format!("intent-{node}"),
    &host.project,
    "idle",
  );
  ok_out(&wb(
    host,
    session_id,
    &["register", node, "--name", "Test Node", "--role", "worker"],
  ));
  ok_out(&wb(host, session_id, &["pickup", "--node", node]));
}

/// The controller's duties as their one template holds them (AC-08.1).
fn duties() -> String {
  let path =
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../lib/templates/estate/_DUTIES.md");
  std::fs::read_to_string(&path)
    .unwrap_or_else(|e| panic!("the duties template at {}: {e}", path.display()))
    .trim()
    .to_string()
}

/// The `hats` a `wb status --json` row carries for `node`.
fn hats(host: &Host, session_id: &str, node: &str) -> serde_json::Value {
  let rows: serde_json::Value =
    serde_json::from_str(&ok_out(&wb(host, session_id, &["status", "--json"])))
      .expect("wb status --json is one JSON value");
  rows
    .as_array()
    .expect("an array of nodes")
    .iter()
    .find(|r| r["moniker"] == node)
    .unwrap_or_else(|| panic!("no row for {node}: {rows}"))["hats"]
    .clone()
}

/// ST0092 AT-08.2
///
/// ST0092 AC-08.2: a session bound to a node that is not its board's mediator
/// (an undeclared board's mediator is vc) is refused control with a remedy
/// naming who may take it, and nothing is written; with `--hv` it takes it and
/// the words are recorded.
#[test]
fn a_node_that_is_not_its_boards_mediator_takes_the_desk_only_on_hvs_words() {
  let host = Host::new();
  seat(&host, "cc", "s-cc", std::process::id());

  let refused = slot(&host, "s-cc", &["control", "take"]);
  let stderr = String::from_utf8_lossy(&refused.stderr);
  assert!(
    !refused.status.success(),
    "a non-mediator's take is refused: {stderr}"
  );
  assert!(
    stderr.contains("`cc`") && stderr.contains("`vc`") && stderr.contains("--hv"),
    "the refusal names the node, the mediator and `--hv`: {stderr}"
  );
  assert!(
    host.status_json()["controller"].is_null(),
    "nothing was written"
  );

  let words = "hv: cc takes the desk";
  ok_out(&slot(&host, "s-cc", &["control", "take", "--hv", words]));
  assert_eq!(host.status_json()["controller"]["hv"], words);
}

/// ST0092 AT-08.1
///
/// ST0092 AC-08.1 and AC-08.3: the mediator takes control without words, its
/// pickup prints that it wears the desk, the duties from their one template
/// and the asks waiting, and `wb status` shows the hat in text and json;
/// `estate init`'s AGENTS.md carries the same duties text.
#[test]
fn the_wearers_pickup_prints_the_hat_the_duties_and_the_asks_waiting() {
  let host = Host::new();
  seat(&host, "vc", "s-vc", std::process::id());
  ok_out(&slot(&host, "s-vc", &["control", "take"]));
  ok_out(&slot(
    &host,
    "s-vc",
    &[
      "lane",
      "open",
      "heavy",
      "--type",
      "heavy",
      "--capacity",
      "1",
    ],
  ));
  let asked = ok_out(&slot(&host, "s-vc", &["slots", "ask", "heavy", "a build"]));
  let id = asked
    .lines()
    .find_map(|l| l.strip_prefix("asked: "))
    .expect("ask prints the id");

  let pickup = ok_out(&wb(&host, "s-vc", &["pickup", "--node", "vc"]));
  assert!(pickup.contains("wears the desk"), "{pickup}");
  assert!(
    pickup.contains(&duties()),
    "the pickup carries the duties: {pickup}"
  );
  assert!(
    pickup.contains(id),
    "the pickup names the ask waiting: {pickup}"
  );

  let status = ok_out(&wb(&host, "s-vc", &["status"]));
  let vc_line = status
    .lines()
    .find(|l| l.starts_with("vc "))
    .unwrap_or_else(|| panic!("no vc line: {status}"));
  assert!(vc_line.contains("wears the desk"), "{status}");
  assert_eq!(hats(&host, "s-vc", "vc"), serde_json::json!(["desk"]));

  let coordinator = tempfile::tempdir().expect("a coordinator dir");
  ok_out(
    &host
      .cmd()
      .args(["estate", "init"])
      .arg(coordinator.path())
      .output()
      .expect("run estate init"),
  );
  let agents = std::fs::read_to_string(coordinator.path().join("AGENTS.md")).expect("AGENTS.md");
  assert!(
    agents.contains(&duties()),
    "the coordinator's AGENTS.md carries the duties"
  );
}

/// ST0092 AT-08.3
///
/// ST0092 AC-08.4: once the recorded controller's session is gone, `estate
/// status` says the desk is orphaned and prints the step that takes it, and no
/// board shows the hat, neither `wb status` nor a later pickup.
#[test]
fn a_desk_whose_controllers_session_is_gone_reads_orphaned_and_shows_on_no_board() {
  let host = Host::new();
  let me = std::process::id();
  seat(&host, "vc", "s-vc", me);
  ok_out(&slot(&host, "s-vc", &["control", "take"]));

  // The session ends: its file now names a pid that has exited.
  std::fs::remove_file(host.claude.join("sessions").join(format!("{me}.json")))
    .expect("remove the live session file");
  host.session(dead_pid(), "s-vc", "intent-vc", &host.project, "idle");

  let status = host.status_json();
  let orphaned = &status["controller_orphaned"];
  assert!(
    orphaned.is_object(),
    "the json carries the orphaned desk: {status}"
  );
  assert!(
    orphaned["take"]
      .as_str()
      .is_some_and(|t| t.starts_with("intent estate control take")),
    "{orphaned}"
  );
  let text = ok_out(
    &host
      .cmd()
      .args(["estate", "status"])
      .output()
      .expect("estate status"),
  );
  assert!(text.contains("ORPHANED"), "{text}");
  assert!(text.contains("intent estate control take"), "{text}");

  host.session(me, "s-vc2", "intent-vc", &host.project, "idle");
  assert_eq!(hats(&host, "s-vc2", "vc"), serde_json::json!([]));
  let pickup = ok_out(&wb(&host, "s-vc2", &["pickup", "--node", "vc"]));
  assert!(!pickup.contains("wears the desk"), "{pickup}");
}

/// Issue I86c2768: **a live holder that restarted is named by its session as
/// it is now.** The Desk took control under one name and pid, then restarted
/// with the same session id, a new pid and its own name, and `control take`
/// said that it already held control. The control row and the json still gave
/// the take's name and its dead pid, and two seats read the row as orphaned.
#[test]
fn a_live_holder_that_restarted_is_named_as_its_session_is_now() {
  let host = Host::new();
  let then = dead_pid();
  host.session(then, "s-desk", "done (Branch)", &host.project, "idle");
  ok_out(&slot(&host, "s-desk", &["control", "take"]));

  // The restart: the same session, a new pid and its own name.
  std::fs::remove_file(host.claude.join("sessions").join(format!("{then}.json")))
    .expect("remove the session file of the take");
  let me = std::process::id();
  host.session(me, "s-desk", "gladstone-desk", &host.project, "idle");

  let status = host.status_json();
  assert!(status["controller_orphaned"].is_null(), "{status}");
  assert_eq!(status["controller"]["name"], "gladstone-desk", "{status}");
  assert_eq!(status["controller"]["pid"], me, "{status}");
  let text = ok_out(
    &host
      .cmd()
      .args(["estate", "status"])
      .output()
      .expect("estate status"),
  );
  let row = text
    .lines()
    .find(|l| l.starts_with("control"))
    .unwrap_or_else(|| panic!("no control row: {text}"));
  assert!(
    row["control".len()..]
      .trim_start()
      .starts_with("gladstone-desk in "),
    "{row}"
  );
  assert!(row.ends_with(&format!(", pid {me}")), "{row}");
  assert!(!text.contains("done (Branch)"), "{text}");
}

/// Issue I362327f: **a dead session file with the holder's id hides no live
/// holder.** A crash can leave a dead file with the id of a session that runs
/// again, and the files are read in path order. Here the dead file comes
/// first: `1.json` sorts before the file of every other pid. The take names
/// the live file, the reader reads the desk as worn, and a take under the same
/// name over the live holder is refused.
#[test]
fn a_dead_file_with_the_holders_id_hides_no_live_holder() {
  let host = Host::new();
  let me = std::process::id();
  host.crashed_session(1, "s-desk", "done (Branch)");
  host.session(me, "s-desk", "gladstone-desk", &host.project, "idle");
  ok_out(&slot(&host, "s-desk", &["control", "take"]));
  let path = host
    .home
    .join(".local/state/intent/estate/slots/controller.json");
  let record: serde_json::Value =
    serde_json::from_slice(&std::fs::read(&path).expect("read the record")).expect("json");
  assert_eq!(record["name"], "gladstone-desk", "{record}");
  assert_eq!(record["pid"], me, "{record}");

  let status = host.status_json();
  assert!(status["controller_orphaned"].is_null(), "{status}");

  host.session(
    dead_pid(),
    "s-peer",
    "gladstone-desk",
    &host.project,
    "idle",
  );
  let refused = slot(&host, "s-peer", &["control", "take"]);
  let err = String::from_utf8_lossy(&refused.stderr);
  assert_eq!(refused.status.code(), Some(1), "{err}");
  assert!(err.contains("which is still live"), "{err}");
}

/// One MCP tool call on the host's project, its answer's text parsed as JSON.
fn mcp_tool(host: &Host, tool: &str, arguments: serde_json::Value) -> serde_json::Value {
  let call = serde_json::json!({
    "jsonrpc": "2.0",
    "id": 2,
    "method": "tools/call",
    "params": { "name": tool, "arguments": arguments },
  })
  .to_string();
  let (out, frames) = mcp_session(&host.project, Some(&host.home), &[INITIALIZE, &call]);
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  let answer = frames
    .iter()
    .find(|f| f["id"] == 2)
    .unwrap_or_else(|| panic!("no answer to {tool} in {frames:?}"));
  let text = answer["result"]["content"][0]["text"]
    .as_str()
    .unwrap_or_else(|| panic!("{tool} answers text content: {answer:#}"));
  serde_json::from_str(text).unwrap_or_else(|e| panic!("{tool}'s text is JSON: {e}: {text}"))
}

/// A `wb status` row for `node`, from an array of rows.
fn status_row<'a>(rows: &'a serde_json::Value, node: &str) -> &'a serde_json::Value {
  rows
    .as_array()
    .expect("an array of rows")
    .iter()
    .find(|r| r["node"]["moniker"] == node || r["moniker"] == node)
    .unwrap_or_else(|| panic!("no row for {node}: {rows}"))
}

/// ST0092 AT-08.4
///
/// ST0092 AC-08.3 through MCP: the hat is joined in the library, so MCP's
/// `wb pickup` and `wb status` carry the desk exactly as the CLI's `--json`
/// does for the same board, the brief with the duties and the asks waiting,
/// and the wearer's `hats`.
#[test]
fn mcp_pickup_and_status_carry_the_desk_as_the_cli_json_does() {
  let host = Host::new();
  seat(&host, "vc", "s-vc", std::process::id());
  ok_out(&slot(&host, "s-vc", &["control", "take"]));
  ok_out(&slot(
    &host,
    "s-vc",
    &[
      "lane",
      "open",
      "heavy",
      "--type",
      "heavy",
      "--capacity",
      "1",
    ],
  ));
  let asked = ok_out(&slot(&host, "s-vc", &["slots", "ask", "heavy", "a build"]));
  let id = asked
    .lines()
    .find_map(|l| l.strip_prefix("asked: "))
    .expect("ask prints the id")
    .to_string();

  let cli_pickup: serde_json::Value = serde_json::from_str(&ok_out(&wb(
    &host,
    "s-vc",
    &["pickup", "--node", "vc", "--json"],
  )))
  .expect("wb pickup --json is one JSON value");
  let desk = &cli_pickup["desk"];
  assert_eq!(
    desk["state"], "wears",
    "the CLI's pickup json carries the desk: {cli_pickup:#}"
  );
  assert_eq!(desk["duties"].as_str(), Some(duties().as_str()));
  assert_eq!(desk["asks"][0]["id"], id.as_str(), "{desk:#}");

  let mcp_pickup = mcp_tool(
    &host,
    "intent_wb_pickup",
    serde_json::json!({ "node": "vc", "session": "s-vc" }),
  );
  assert_eq!(
    &mcp_pickup["desk"], desk,
    "MCP's pickup carries the same desk"
  );

  let cli_status: serde_json::Value =
    serde_json::from_str(&ok_out(&wb(&host, "s-vc", &["status", "--json"])))
      .expect("wb status --json is one JSON value");
  let mcp_status = mcp_tool(&host, "intent_wb_status", serde_json::json!({}));
  assert_eq!(
    status_row(&cli_status, "vc")["hats"],
    serde_json::json!(["desk"])
  );
  assert_eq!(
    status_row(&mcp_status, "vc")["hats"],
    status_row(&cli_status, "vc")["hats"],
    "MCP's status row carries the same hats"
  );
}

/// Issue 0680 through the binary. A request started and not ended, whose
/// asker's session is alive and idle, is the reader's `running_idle` and a line
/// under the controller; an asker between turns with a background shell
/// running (`shell`) is a wrapper mid-run and is neither. A status read with
/// no sessions directory names it, and calls the live controller nothing that
/// says its next take succeeds.
#[test]
fn issue_0680_a_start_whose_asker_is_idle_is_shown_and_no_sessions_dir_orphans_nobody() {
  let host = Host::new();
  let me = std::process::id();
  host.session(me, "s-ctl", "molt-vc", &host.project, "idle");
  ok_out(&slot(&host, "s-ctl", &["control", "take", "--node", "vc"]));
  ok_out(&slot(
    &host,
    "s-ctl",
    &[
      "lane",
      "open",
      "cargo",
      "--type",
      "heavy",
      "--capacity",
      "1",
    ],
  ));
  let asked = ok_out(&slot(&host, "s-ctl", &["slots", "ask", "heavy", "a judge"]));
  let id = asked
    .lines()
    .find_map(|l| l.strip_prefix("asked: "))
    .expect("ask prints the id")
    .to_string();
  ok_out(&slot(
    &host,
    "s-ctl",
    &["slots", "grant", &id, "--lane", "cargo"],
  ));
  ok_out(&slot(&host, "s-ctl", &["slots", "start", &id]));

  let v = host.status_json();
  assert_eq!(v["running_idle"][0]["id"], id.as_str(), "{v:#}");
  assert_eq!(v["running_idle"][0]["name"], "molt-vc");
  assert_eq!(v["running_idle"][0]["lanes"], serde_json::json!(["cargo"]));
  let text = ok_out(
    &host
      .cmd()
      .env("COLUMNS", "200")
      .args(["estate", "status"])
      .output()
      .expect("run estate status"),
  );
  assert!(
    text.contains(&format!("RUNNING, ASKER IDLE: {id} (molt-vc, cargo")),
    "{text}"
  );

  host.session(me, "s-ctl", "molt-vc", &host.project, "shell");
  let v = host.status_json();
  assert_eq!(v["running_idle"], serde_json::json!([]), "{v:#}");

  let elsewhere = host.home.join("no-claude-here");
  let blind = host
    .cmd()
    .env("CLAUDE_CONFIG_DIR", &elsewhere)
    .env("COLUMNS", "200")
    .args(["estate", "status"])
    .output()
    .expect("run estate status with no sessions directory");
  assert_eq!(blind.status.code(), Some(0), "a blind read still answers");
  let said = format!(
    "{}{}",
    String::from_utf8_lossy(&blind.stdout),
    String::from_utf8_lossy(&blind.stderr)
  );
  assert!(!said.contains("ORPHANED"), "{said}");
  assert!(!said.contains("the next take succeeds"), "{said}");
  assert!(
    said.contains(&elsewhere.join("sessions").display().to_string()),
    "the read names the directory it found no sessions in: {said}"
  );
}

/// Issue 0680, vc's case: a host Claude Code has never run on has no sessions
/// directory, and that is no fault. `estate status` exits 0 and says so once,
/// as a note naming the path; `estate prune` exits 0 and removes nothing.
#[test]
fn issue_0680_a_host_claude_code_never_ran_on_is_a_note_and_nothing_fails() {
  let host = Host::new();
  let bare = host.home.join("never-ran");
  std::fs::create_dir_all(&bare).expect("a home with no Claude directory");
  let run = |args: &[&str]| {
    host
      .cmd()
      .env("HOME", &bare)
      .env_remove("CLAUDE_CONFIG_DIR")
      .args(args)
      .stdin(testkit::lifeline_for(args))
      .output()
      .expect("run an estate verb")
  };
  let status = run(&["estate", "status"]);
  let err = String::from_utf8_lossy(&status.stderr).into_owned();
  assert_eq!(status.status.code(), Some(0), "{err}");
  let notes: Vec<&str> = err.lines().filter(|l| l.starts_with("note: ")).collect();
  assert_eq!(notes.len(), 1, "one note: {err}");
  assert!(
    notes[0].contains(&bare.join(".claude").join("sessions").display().to_string()),
    "{err}"
  );
  assert!(!err.contains("warning:"), "{err}");
  let pruned = run(&["estate", "prune"]);
  assert_eq!(
    pruned.status.code(),
    Some(0),
    "{}",
    String::from_utf8_lossy(&pruned.stderr)
  );
}
