//! **`.mcp.json` declares `intent mcp` to Claude Code** (ST0069 AC-24.1 and AT-24.1,
//! then ST4ef9a52's AC-1044351f on hv's decision (e) of 2026-12-08).
//!
//! **SEEDED WHEN ABSENT, AND GIVEN THE SERVER WHEN IT NAMES NONE.** Under
//! AC-24.1 a project with servers of its own kept its file, and its Claudes
//! had no `mcp__intent__` tools. Canon now adds the template's `intent` entry
//! to such a file and keeps every other server and key (AC-1044351f.1). A file
//! that names an `intent` server stays byte for byte, whatever its command,
//! because that is a choice the project made (AC-1044351f.2). A file in which
//! no reader finds a server is held with its fault, and stays (AC-1044351f.3).
//! `--force` reaches none of these: its help names `CLAUDE.md`,
//! `.claude/settings.json` and `.intent_critic.yml`, and stops there.
//!
//! **AND REMOVING THE SERVER IS NOT A WAY TO DECLINE IT**, which is why
//! `--skip-settings` covers the file (vc's ruling, 2026-09-12, and
//! AC-1044351f.4). The next `--apply` seeds the file again, or adds the server
//! again, so without that flag a project that wants no MCP server declared in
//! its editor has no way to say so. One flag for the harness-wiring class,
//! because `.claude/settings.json` and this file exist only to wire Claude
//! Code.

use std::path::Path;

use intentsvcs::canon;
use serde_json::Value;

fn home() -> std::path::PathBuf {
  testkit::repo_root()
}

fn hooks_dir(fx: &crate::common::Fixture) -> std::path::PathBuf {
  let hooks = fx.root().join(".git/hooks");
  std::fs::create_dir_all(&hooks).expect("mkdir hooks");
  hooks
}

fn apply(fx: &crate::common::Fixture, hooks: &Path, opts: canon::Options) -> canon::Applied {
  let project = fx.project();
  canon::apply(
    fx.root(),
    &home(),
    project.config(),
    &crate::common::ctx(),
    Some(hooks),
    opts,
    None,
  )
  .expect("canon apply")
}

fn read(path: &Path) -> String {
  std::fs::read_to_string(path).expect("read .mcp.json back")
}

/// Somebody's own `.mcp.json`: a different server and a key of the project's
/// own, as recognisable bytes, so the test reads them back rather than merely
/// asserting a disposition.
const THEIRS: &str = r#"{
  "mcpServers": {
    "not-intent": {
      "command": "something-else",
      "args": ["serve"]
    }
  },
  "note": "a key of the project's own"
}
"#;

/// A project's own `.mcp.json` that names an `intent` server with a command
/// and an environment of its own.
const THEIRS_WITH_INTENT: &str = r#"{
  "mcpServers": {
    "intent": {
      "command": "/opt/intent/bin/intent",
      "args": ["mcp"],
      "env": { "INTENT_LOG": "debug" }
    }
  }
}
"#;

#[test]
fn absent_it_is_seeded_and_names_intent_mcp() {
  let fx = crate::common::Fixture::new();
  let hooks = hooks_dir(&fx);
  let path = fx.root().join(".mcp.json");
  assert!(!path.exists(), "the fixture already had one");

  let applied = apply(&fx, &hooks, canon::Options::default());

  assert!(
    applied.wrote(&path).is_some(),
    "`.mcp.json` was not reported as written: {:?}",
    applied.written
  );
  let body = read(&path);
  assert!(
    body.contains("\"intent\"") && body.contains("\"mcp\""),
    "the seeded declaration does not name `intent mcp`: {body}"
  );
  // The register's `exposed_on_mcp` rows decide what is exposed. A tool list
  // here would be a second place that decides it.
  assert!(
    !body.contains("tools"),
    "the declaration carries a tool list, which is a second home for what the register decides: {body}"
  );
}

// ST4ef9a52 AT-1044351f.1: a file with other servers gains the template's `intent` entry and
// keeps every other server and key; the dry run writes nothing, and the next run keeps the file.
#[test]
fn a_file_with_other_servers_gains_the_intent_server_and_keeps_the_rest() {
  let fx = crate::common::Fixture::new();
  let hooks = hooks_dir(&fx);
  let path = fx.root().join(".mcp.json");
  std::fs::write(&path, THEIRS).expect("plant somebody's own");

  // The dry run names the write and its terms, and writes nothing.
  let dry = apply(
    &fx,
    &hooks,
    canon::Options {
      report: true,
      ..canon::Options::default()
    },
  );
  assert_eq!(
    dry.wrote(&path),
    Some(canon::Keeps::OtherServers),
    "the dry run did not name the write that adds the server: {:?}",
    dry.written
  );
  assert_eq!(read(&path), THEIRS, "the dry run wrote the file");

  let applied = apply(&fx, &hooks, canon::Options::default());
  assert_eq!(
    applied.wrote(&path),
    Some(canon::Keeps::OtherServers),
    "the apply did not add the server: {:?}",
    applied.written
  );
  // The template's own entry, read from the template: the one home of what
  // canon declares.
  let template: Value = serde_json::from_str(
    &std::fs::read_to_string(home().join("lib/templates/_mcp.json")).expect("read the template"),
  )
  .expect("the template parses");
  let mut expected: Value = serde_json::from_str(THEIRS).expect("THEIRS parses");
  expected["mcpServers"]["intent"] = template["mcpServers"]["intent"].clone();
  assert_eq!(
    serde_json::from_str::<Value>(&read(&path)).expect("the written file parses"),
    expected,
    "the file is not THEIRS with the template's `intent` entry added"
  );

  // The next run finds the server, and leaves the file as the last run wrote it.
  let written = read(&path);
  let again = apply(&fx, &hooks, canon::Options::default());
  assert!(
    again.preserved.iter().any(|p| p == &path),
    "the second run did not find the server it added: {again:?}"
  );
  assert_eq!(read(&path), written, "the second run changed the file");
}

// ST4ef9a52 AT-1044351f.2: a file that names an `intent` server stays byte for byte, under
// --force too.
#[test]
fn a_file_that_names_intent_stays_byte_for_byte_even_under_force() {
  let fx = crate::common::Fixture::new();
  let hooks = hooks_dir(&fx);
  let path = fx.root().join(".mcp.json");
  std::fs::write(&path, THEIRS_WITH_INTENT).expect("plant somebody's own");

  let applied = apply(
    &fx,
    &hooks,
    canon::Options {
      // **`--force` MUST NOT REACH IT.** Its help names three files and this is
      // not one of them; widening a documented flag past its own text is how a
      // destructive option grows in the dark.
      force: true,
      ..canon::Options::default()
    },
  );

  assert_eq!(
    read(&path),
    THEIRS_WITH_INTENT,
    "canon rewrote a `.mcp.json` that names its own `intent` server"
  );
  assert!(
    applied.preserved.iter().any(|p| p == &path),
    "the preserved file was not reported as preserved: {:?}",
    applied.preserved
  );
}

/// The fault canon holds `body` for, after it proves that the file stays byte
/// for byte, under `--force` too, and that the hold is counted.
fn held_fault(body: &str) -> canon::McpFault {
  let fx = crate::common::Fixture::new();
  let hooks = hooks_dir(&fx);
  let path = fx.root().join(".mcp.json");
  std::fs::write(&path, body).expect("plant the file");

  let applied = apply(
    &fx,
    &hooks,
    canon::Options {
      force: true,
      ..canon::Options::default()
    },
  );

  assert_eq!(read(&path), body, "canon wrote a file it could not read");
  assert!(
    applied.wrote(&path).is_none() && !applied.preserved.iter().any(|p| p == &path),
    "a file canon could not read was reported as written or as the project's own: {applied:?}"
  );
  let (held, fault) = applied.mcp_held.clone().expect("the file was not held");
  assert_eq!(held, path, "the hold names another path");
  assert!(
    applied.held_count() >= 1,
    "the summary's held count leaves the hold out"
  );
  fault
}

// ST4ef9a52 AT-1044351f.3: a file in which no reader finds a server is held with its fault, and
// stays byte for byte, under --force too.
#[test]
fn a_file_in_which_no_reader_finds_a_server_is_held_with_its_fault() {
  assert!(
    matches!(
      held_fault("{ \"mcpServers\": {\n"),
      canon::McpFault::NotJson(_)
    ),
    "a file that does not parse was held for another fault"
  );
  assert_eq!(
    held_fault("{ \"mcpServers\": [] }\n"),
    canon::McpFault::ServersNotAnObject
  );
  assert_eq!(held_fault("[]\n"), canon::McpFault::NotAnObject);
}

/// **A SEED BYTE-IDENTICAL TO ITS TEMPLATE IS `unchanged`, NOT "yours"**
/// (issue 0565). `preserved` was reported for every existing seed without
/// reading it, so the file canon itself had just written was called the
/// project's own on the next run. The control is the arm above with the
/// project's own `intent` server: a file that differs is still preserved.
#[test]
fn a_seed_identical_to_its_template_is_unchanged_not_preserved() {
  let fx = crate::common::Fixture::new();
  let hooks = hooks_dir(&fx);
  let path = fx.root().join(".mcp.json");
  apply(&fx, &hooks, canon::Options::default());
  assert!(path.exists(), "the first run seeded nothing");

  let again = apply(&fx, &hooks, canon::Options::default());
  assert!(
    again.unchanged.iter().any(|p| p == &path),
    "a seed identical to its template was not reported unchanged: {again:?}"
  );
  assert!(
    !again.preserved.iter().any(|p| p == &path),
    "a seed identical to its template was reported as the project's own: {:?}",
    again.preserved
  );
}

/// What `--skip-settings` does to `.mcp.json`, after it proves that the run
/// reports the file skipped, and as nothing else.
fn skipped(fx: &crate::common::Fixture) -> std::path::PathBuf {
  let hooks = hooks_dir(fx);
  let path = fx.root().join(".mcp.json");
  let applied = apply(
    fx,
    &hooks,
    canon::Options {
      skip_settings: true,
      ..canon::Options::default()
    },
  );
  assert!(
    applied.skipped.iter().any(|p| p == &path),
    "`--skip-settings` did not report `.mcp.json` as skipped: {:?}",
    applied.skipped
  );
  // Skipped is not preserved and not held: nothing was read, so nothing can be
  // said about whose the file is.
  assert!(
    !applied.preserved.iter().any(|p| p == &path)
      && !applied.held.iter().any(|p| p == &path)
      && applied.mcp_held.is_none(),
    "a skipped path was also reported as preserved or held"
  );
  path
}

// ST4ef9a52 AT-1044351f.4: under --skip-settings the file is reported skipped, and stays as it
// was: absent, or with other servers only.
#[test]
fn skip_settings_declines_it_and_reports_it_skipped() {
  let absent = crate::common::Fixture::new();
  assert!(
    !skipped(&absent).exists(),
    "`--skip-settings` seeded the file it declined"
  );

  let theirs = crate::common::Fixture::new();
  std::fs::write(theirs.root().join(".mcp.json"), THEIRS).expect("plant somebody's own");
  assert_eq!(
    read(&skipped(&theirs)),
    THEIRS,
    "`--skip-settings` added the server to a file it declined"
  );
}
