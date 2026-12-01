//! AT-05.2 / AC-05.2: the wired families work through the real binary, with
//! v2's voice and v2's exit codes.
//!
//! **This file exists because 150 green tests missed three real defects.**
//! Every CLI test I had driven an ERROR path -- a missing argument, an unknown
//! flag -- so the binary had never once been asked to do something and
//! succeed. Running it by hand found, in one go:
//!
//!   1. `intent/.cache/` is gitignored (D21) and therefore absent in every
//!      fresh project, so SQLite could not create the DB and the FIRST command
//!      in any new project failed;
//!   2. the renderer asked for positional names the dispatch table does not
//!      declare (`stid` where the table says `id`), which clap answers by
//!      PANICKING -- exit 101, neither a v2 code nor an Intent error;
//!   3. `get_one` panics on an undeclared id, so a table/renderer disagreement
//!      crashed instead of reporting.
//!
//! None of the three is visible from an error path, and all three are fatal to
//! the first thing a user does. The rule that catches this class is not more
//! unit tests: it is exercising the real binary against a real project.

use std::path::Path;
use std::process::Output;

use intent_cli::dispatch;
use intent_cli::spine::{EXIT_ERROR, EXIT_OK, EXIT_UNAVAILABLE};

fn project() -> tempfile::TempDir {
  let dir = tempfile::tempdir().expect("tempdir");
  let config = dir.path().join("intent").join(".config");
  std::fs::create_dir_all(&config).expect("mkdir");
  std::fs::write(
    config.join("config.json"),
    "{\n  \"intent_version\": \"3.0.0\",\n  \"project_name\": \"E2E\",\n  \"author\": \"cc\",\n  \"intent_dir\": \"intent\",\n  \"languages\": [\"rust\"]\n}\n",
  )
  .expect("write config");
  crate::common::born_upgraded(dir.path());
  dir
}

/// Seed a thread whose contract is satisfied, as committed canon.
///
/// **A fresh store ingests the working tree on first open**, so this is the
/// real ingest path rather than a back door into the database -- the same one
/// a clone of a real repository takes. It has to be: `intent sync` refuses to
/// guess a direction (AC-03.9's selector is not built), so a thread written
/// beside an EXISTING store would never reach it.
///
/// `AC-01.1` is not an arbitrary id. The id carries the work package, so a
/// criterion numbered `01` is what makes `wp done ST0001/01` evaluable at all;
/// under any other number the WP scope would match nothing and block for
/// arithmetic reasons rather than contractual ones.
fn seed_closeable_thread(root: &Path) {
  crate::common::write_thread_canon(
    root,
    "ST0001",
    serde_json::json!({
      "slug": "a-thread",
      "status": "wip",
      "wps": [ { "seq": 1, "title": "A package", "scope": "S", "status": "wip" } ],
      "criteria": [
        { "id": "AC-01.1", "text": "It works", "kind": "non-test",
          "state": { "is": "satisfied", "evidence": "verified by hand" } }
      ]
    }),
  );
}

/// **`HOME` IS FIXTURED BECAUSE THIS FILE NOW CHOOSES VERBS FROM THE TABLE.**
/// `an_unwired_verb_is_distinguishable_from_a_missing_one` walks
/// `dispatch::table()` to find a live example, so its reach is the table's
/// contents AT RUN TIME -- a verb implemented later is a verb this file will
/// drive, and some of them write under the operator's own `$HOME`.
///
/// Caught by `table_driven_tests_fixture_their_home` on the very commit that
/// made this file table-driven, which is the guard doing precisely the job it
/// was written for: `dispatch_ssot` had already published this machine's
/// install pointer to a scratch worktree that was then deleted.
fn run(root: &Path, args: &[&str]) -> Output {
  crate::common::intent()
    .args(args)
    .current_dir(root)
    .env("HOME", testkit::fixture_home())
    .stdin(testkit::lifeline_for(args))
    .output()
    .expect("run the v3 binary")
}

fn stdout(out: &Output) -> String {
  String::from_utf8_lossy(&out.stdout).to_string()
}

fn ok(root: &Path, args: &[&str]) -> String {
  let out = run(root, args);
  assert_eq!(
    out.status.code(),
    Some(0),
    "`intent {}` failed\nstdout: {}\nstderr: {}",
    args.join(" "),
    stdout(&out),
    String::from_utf8_lossy(&out.stderr)
  );
  stdout(&out)
}

/// The very first command in a brand-new project. Defect (1) made this fail.
///
/// **This is AC-07.1's 0022 broken-install class**, arriving two work packages
/// before the AC that forbids it (vc, 2026-08-14). AC-07.1 requires that a
/// fresh `intent init` works from the binary alone and that the broken-install
/// class is unconstructible; this test is what will make that provable, so the
/// connection is recorded here rather than rediscovered in WP-07.
#[test]
fn the_first_command_in_a_fresh_project_succeeds() {
  let dir = project();
  let cache = intentsvcs::project::Project::open(dir.path())
    .expect("the fresh project opens")
    .cache_dir();
  assert!(
    !cache.exists(),
    "precondition: the gitignored cache directory does not exist yet"
  );
  let out = ok(dir.path(), &["st", "new", "Add a Rust-based CLI"]);
  let st = crate::common::created(&out);
  assert_eq!(
    crate::common::result_lines(&out),
    format!("created: {st}"),
    "{out}"
  );
}

/// **Issue 0223: a bare command word is not taken as a title, and the refusal
/// writes nothing. After `--` it IS the title.**
///
/// `st new start` and `issues add severity` each created a permanent artefact
/// at rc=0. Every verb with a `title` positional is driven here: a subcommand
/// name, a flag name, and the trailing-`--` form, which has no `--` ahead of
/// its title. "Nothing written" is the whole project tree, byte for byte,
/// because a store row, an event and a canon file all live in it. The door
/// arm runs the command each refusal names as its remedy.
#[test]
fn a_bare_command_word_is_refused_as_a_title_and_passes_after_the_door() {
  fn tree(dir: &Path, into: &mut std::collections::BTreeMap<std::path::PathBuf, Vec<u8>>) {
    for entry in std::fs::read_dir(dir).expect("read the project tree") {
      let path = entry.expect("a tree entry").path();
      if path.is_dir() {
        tree(&path, into);
      } else {
        into.insert(
          path.clone(),
          std::fs::read(&path).expect("read a tree file"),
        );
      }
    }
  }
  let snapshot = |root: &Path| {
    let mut files = std::collections::BTreeMap::new();
    tree(root, &mut files);
    files
  };

  let dir = project();
  let root = dir.path();
  let out = ok(root, &["st", "new", "A thread for its work package"]);
  let st = crate::common::created(&out);
  assert_eq!(crate::common::result_lines(&out), format!("created: {st}"));

  let wp_door = format!("intent wp new {st} -- help");
  let refused: [(&[&str], &str); 4] = [
    (&["st", "new", "start"], "intent st new -- start"),
    (
      &["issues", "add", "severity"],
      "intent issues add -- severity",
    ),
    (&["wp", "new", st.as_str(), "help"], wp_door.as_str()),
    (&["wp", "new", st.as_str(), "help", "--"], wp_door.as_str()),
  ];
  for (args, remedy) in refused {
    let before = snapshot(root);
    let out = run(root, args);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(
      out.status.code(),
      Some(EXIT_ERROR),
      "`intent {}` must refuse\nstdout: {}\nstderr: {stderr}",
      args.join(" "),
      stdout(&out)
    );
    assert!(
      stderr.contains(&format!("`{remedy}`")),
      "`intent {}` must name its door `{remedy}`, and said:\n{stderr}",
      args.join(" ")
    );
    assert!(
      snapshot(root) == before,
      "`intent {}` wrote to the project on its refusal",
      args.join(" ")
    );
  }

  let out = ok(root, &["st", "new", "--", "start"]);
  let second = crate::common::created(&out);
  assert_eq!(
    crate::common::result_lines(&out),
    format!("created: {second}")
  );
  let out = ok(root, &["issues", "add", "--", "severity"]);
  let issue = crate::common::created(&out);
  assert_eq!(
    crate::common::result_lines(&out),
    format!(
      "created: {issue}\n{}:severity",
      crate::common::shown(&issue)
    )
  );
  let out = ok(root, &["wp", "new", st.as_str(), "--", "help"]);
  let wp = crate::common::created(&out);
  assert_eq!(crate::common::result_lines(&out), format!("created: {wp}"));
}

/// **Issues 0154 and 0185: `intent set` writes one field through
/// `Facade::set`, and the model holds it.**
///
/// A work package's body and a thread's title had no scriptable door: the
/// facade could write them, and only the TUI and the daemon called it. Each
/// write is read back from the STORE through a fresh facade, never from a
/// rendered view, which would say what the last render saw. An unsettable
/// field is refused by `set`'s own refusal, and the whole project tree,
/// store included, is byte-identical across it.
#[test]
fn set_writes_a_wp_body_and_a_thread_title_and_refuses_an_unsettable_field() {
  fn tree(dir: &Path, into: &mut std::collections::BTreeMap<std::path::PathBuf, Vec<u8>>) {
    for entry in std::fs::read_dir(dir).expect("read the project tree") {
      let path = entry.expect("a tree entry").path();
      if path.is_dir() {
        tree(&path, into);
      } else {
        into.insert(
          path.clone(),
          std::fs::read(&path).expect("read a tree file"),
        );
      }
    }
  }
  let snapshot = |root: &Path| {
    let mut files = std::collections::BTreeMap::new();
    tree(root, &mut files);
    files
  };

  let dir = project();
  let root = dir.path();
  let st = crate::common::created(&ok(root, &["st", "new", "A thread"]));
  let wp = crate::common::created(&ok(root, &["wp", "new", st.as_str(), "A package"]));
  let seq = crate::common::package_of(&wp);
  let wp_address = intentsvcs::address::Entity::Wp {
    thread: st.clone(),
    wp: intentsvcs::id::Spelled::Whole(seq),
  }
  .local_url();
  let st_address = intentsvcs::address::Entity::Thread { id: st.clone() }.local_url();

  let body = "The package's real body.\n\nIt spans lines, which is why it comes from a file.\n";
  let file = root.join("wp-body.md");
  std::fs::write(&file, body).expect("write the body file");
  ok(
    root,
    &[
      "set",
      wp_address.as_str(),
      "body",
      "--from",
      file.to_str().expect("a utf-8 path"),
    ],
  );
  ok(root, &["set", st.as_str(), "title", "Retitled by set"]);

  let before = snapshot(root);
  let out = run(root, &["set", st_address.as_str(), "status", "done"]);
  let stderr = String::from_utf8_lossy(&out.stderr);
  assert_eq!(
    out.status.code(),
    Some(EXIT_ERROR),
    "an unsettable field is refused\nstdout: {}\nstderr: {stderr}",
    stdout(&out)
  );
  assert!(
    stderr.contains("intent st start|done"),
    "the refusal is set's own, naming the verbs that do move a status: {stderr}"
  );
  assert!(
    snapshot(root) == before,
    "the refused set wrote to the project"
  );

  let project = intentsvcs::project::Project::open(root).expect("the project opens");
  let ctx = intentsvcs::facade::FacadeContext::for_tests(
    "test".to_string(),
    String::new(),
    env!("CARGO_PKG_VERSION").to_string(),
  );
  let facade = intentsvcs::facade::Facade::open(project, ctx).expect("the facade opens");
  assert_eq!(
    facade.wp_show(&st, seq).expect("the work package").body,
    body,
    "the store holds the body set wrote"
  );
  assert_eq!(
    facade.st_show(&st).expect("the thread").title,
    "Retitled by set",
    "the store holds the title set wrote"
  );
}

/// **`st new` then `st start` lands at WIP, without `st triage` in between.**
///
/// The ratified machine made `Triage -> NotStarted -> Wip` the only route, and
/// the first human to type it said so: _"this is STOOPID... I'd expect it to
/// just end up at WIP"_ (hv, 2026-08-18). v2 was two commands and the ratified
/// path cost three, on the only route anyone actually walks.
///
/// hv amended the machine rather than defaulting `st new` to `--start`
/// (`data-model.md:430`, :436): starting work on a triaged item IS accepting
/// it, so `Triage -> Wip` is a legitimate compound rather than a bypass.
/// Defaulting `st new` instead would have left `Triage` with almost no
/// population, which is the state's whole justification.
///
/// **Driven through the binary, because this class only ever showed up when a
/// person typed the sequence** -- the suite expressed the semantics of every
/// arm and could not express that the route was two commands too long.
#[test]
fn start_is_legal_straight_from_triage() {
  let dir = project();
  let root = dir.path();

  let st = crate::common::created(&ok(root, &["st", "new", "Add a Rust-based CLI"]));
  assert_eq!(
    crate::common::result_lines(&ok(root, &["st", "start", st.as_str()])),
    format!("ok: {st} started")
  );

  let shown = ok(root, &["st", "show", st.as_str()]);
  assert!(
    shown.contains("status: WIP"),
    "two commands, and the thread is where the operator expected it: {shown}"
  );
}

/// The full lifecycle, through the binary, writing real canon and real views.
#[test]
fn a_thread_moves_through_its_lifecycle_and_writes_canon_and_views() {
  let dir = project();
  let root = dir.path();

  let st = crate::common::created(&ok(root, &["st", "new", "Add a Rust-based CLI"]));
  assert!(
    crate::common::thread_canon_file(root, &st).is_file(),
    "canon"
  );
  // An upgraded project realises a thread on its record (ST0096 WP-01), and
  // `st new` does not, so the views are put on disk by `st hydrate`.
  ok(root, &["st", "hydrate", st.as_str()]);
  assert!(crate::common::info_view(root, &st).is_file(), "cover view");
  assert!(
    crate::common::acceptance_view(root, &st).is_file(),
    "contract view"
  );
  assert!(crate::common::steel_threads_view(root).is_file(), "index");
  assert!(crate::common::todo_view(root).is_file(), "todo view");

  // `--status all` because bare `st list` shows WIP ONLY, as v2 does, and a
  // fresh thread is not WIP. The bare form used to list everything, which is
  // what made this assertion pass before the filter was ported.
  //
  // **`Triage` rather than `Not Started` since the machines were ratified**:
  // `st new` enters at triage and `st triage` accepts it into the backlog.
  let listed = ok(root, &["st", "list", "--status", "all"]);
  assert!(listed.contains(&crate::common::shown(&st)), "{listed}");
  assert!(listed.contains("Triage"), "{listed}");
  // **THIS ARM USED TO REQUIRE `header + separator only` AND THAT IS THE
  // DEFECT hv FILED AS 0121.** The bare form narrows to WIP, the fresh thread
  // is at `Triage`, and a two-line table with no rows is what the tool's own
  // author read as missing data. The disclosure is now the whole output, and it
  // is still not an error and still not silence.
  let bare = ok(root, &["st", "list"]);
  assert!(
    bare.contains("no thread matches status") && bare.contains("--status all"),
    "the bare form names the filter that emptied it and how to widen: {bare:?}"
  );

  // **`st start` from `Triage` used to be asserted here as a REFUSAL and is
  // now legal** (hv, 2026-08-18, `data-model.md:430`). The compound edge has
  // its own test below; this one keeps driving the long way round, arm by arm,
  // because every intermediate verb still has to work.

  // **Now drive the machine, arm by arm, asserting each verb's own success
  // line.** The previous version of this block stopped at the refusal above
  // and left a comment saying the rest was a surface gap owed by ic. It was
  // not: the dispatch rows had landed, the facade had every verb, and what was
  // missing was the wiring in this crate's renderer -- mine. The test could
  // not tell, because it asserted only that `st start` was REFUSED, and an
  // unwired verb refuses too. A test written to make an ask concrete made the
  // ask invisible.
  //
  // So every assertion below is on a SUCCESS line, which `unwired` cannot
  // produce: it exits 1 and says "not implemented yet". Exit 0 plus the verb's
  // own wording is the only shape that distinguishes a wired arm from a
  // present-but-unbuilt one.
  assert_eq!(
    crate::common::result_lines(&ok(root, &["st", "triage", st.as_str()])),
    format!("ok: {st} accepted out of triage"),
    "and the message names where the thread LANDED -- `triage` reads in both directions"
  );
  assert_eq!(
    crate::common::result_lines(&ok(root, &["st", "start", st.as_str()])),
    format!("ok: {st} started")
  );
  assert_eq!(
    crate::common::result_lines(&ok(
      root,
      &[
        "st",
        "hold",
        st.as_str(),
        "--reason",
        "waiting on the fleet"
      ]
    )),
    format!("ok: {st} on hold")
  );
  assert_eq!(
    crate::common::result_lines(&ok(root, &["st", "resume", st.as_str()])),
    format!("ok: {st} resumed")
  );

  let wp = crate::common::created(&ok(root, &["wp", "new", st.as_str(), "Ingest and views"]));
  ok(root, &["wp", "start", wp.as_str()]);
  assert_eq!(
    crate::common::result_lines(&ok(root, &["wp", "unstart", wp.as_str()])),
    format!("ok: {} back to not started", crate::common::shown(&wp))
  );
  ok(root, &["wp", "start", wp.as_str()]);
  let wps = ok(root, &["wp", "list", st.as_str()]);
  let column = format!("{} ", crate::common::package_of(&wp).shown());
  assert!(
    wps.lines().any(|l| l.starts_with(column.as_str())),
    "the WP column is v2's bare sequence number: {wps}"
  );

  // `cancel` and `reinstate` are the machine's other exit and re-entry, and
  // neither consults the gate -- so the round trip runs here rather than in
  // the closed-state test below.
  assert_eq!(
    crate::common::result_lines(&ok(
      root,
      &["st", "cancel", st.as_str(), "--reason", "overtaken"]
    )),
    format!("ok: {st} cancelled")
  );
  assert_eq!(
    crate::common::result_lines(&ok(
      root,
      &["st", "reinstate", st.as_str(), "--reason", "wanted again"]
    )),
    format!("ok: {st} reinstated to the backlog"),
    "a reinstated thread lands in the BACKLOG, not back at wip, and the message says so"
  );
}

/// `st new -s` COMPOSES two declared transitions and records both.
///
/// **The final status is not the test**, and that is the whole point of vc's
/// ruling. Constructing the thread directly in `Wip` produces exactly the same
/// status, so an assertion on status alone passes on the defect -- while the
/// audit trail shows a thread that was never triaged and the machine acquires
/// an effective `Triage -> Wip` edge nobody declared.
///
/// So this reads the EVENT LOG, which is where the difference is visible. The
/// log is written out by the routine sync direction, which is also the first
/// consumer proving `--to-disk` carries history rather than just entities.
#[test]
fn st_new_start_composes_the_two_transitions_rather_than_constructing_the_end_state() {
  let dir = project();
  let root = dir.path();
  let st = crate::common::created(&ok(root, &["st", "new", "A thread", "-s"]));

  assert!(
    ok(root, &["st", "show", st.as_str()]).contains("status: WIP"),
    "the flag still does what v2's flag did, from the operator's side"
  );

  ok(root, &["sync", "--to-disk"]);
  // **THE LOG IS NO LONGER PROJECTED INTO THE TREE (D53), so the operator's
  // route to it is the exporter.** Read through the SHIPPED VERB rather than
  // through the store directly: this file's whole job is to drive what a person
  // can actually type, and a test that reached past the CLI would go green on a
  // history no command could show anybody.
  let bundle: serde_json::Value =
    serde_json::from_str(&ok(root, &["export"])).expect("the export bundle is JSON");
  let ops: Vec<String> = bundle["events"]
    .as_array()
    .expect("the bundle carries the history")
    .iter()
    .map(|e| {
      e["op"]
        .as_str()
        .expect("every envelope names its op")
        .to_string()
    })
    .collect();

  assert_eq!(
    ops,
    vec!["st.new", "st.triage", "st.start"],
    "both transitions are recorded, in order -- a skipped state is not a cosmetic gap, it is a mutation that never happened in the log that exists to say what happened"
  );
}

/// The two `reopen` verbs, driven to success -- the machine has no terminal
/// states, and this is the test that proves it from the operator's side.
///
/// They need a CLOSED unit, so they need a gate that passes, so they need a
/// contract. **A thread created by `st new` in this session cannot supply
/// one**: no CLI verb creates an acceptance criterion, and `ac satisfy` only
/// moves one that already exists. Criteria enter the store by ingest, so the
/// fixture seeds them the way a real repository does -- as committed canon a
/// fresh open reads.
#[test]
fn a_closed_thread_and_work_package_can_both_be_reopened() {
  let dir = project();
  let root = dir.path();
  seed_closeable_thread(root);

  assert!(
    ok(root, &["ac", "gate", "ST0001"]).contains("PASS"),
    "precondition: the seeded contract is satisfied, so `done` is reachable"
  );

  ok(root, &["wp", "done", "ST0001/01"]);
  assert_eq!(
    crate::common::result_lines(&ok(
      root,
      &[
        "wp",
        "reopen",
        "ST0001/01",
        "--reason",
        "an AC arrived after it closed"
      ]
    )),
    "ok: ST0001/01 reopened"
  );
  // **`WIP`, not `wip` -- this assertion was PINNING A DIVERGENCE.** `wp show`
  // printed `enum_str` where `st show`, `issues show` and the generated `info.md`
  // all print `display()`, and v2 implements `wp show` by catting that very file.
  // The assertion's subject is that the reopen moved the package, which it still
  // is; the spelling it happened to capture was the defect, and a test that
  // records a defect as expected output is what makes the defect permanent.
  assert!(
    ok(root, &["wp", "show", "ST0001/01"]).contains("status: WIP"),
    "and the reopen actually moved it, rather than only printing that it had"
  );

  // The reopen left the package open, and a thread refuses to close over one.
  ok(root, &["wp", "done", "ST0001/01"]);
  ok(root, &["st", "done", "ST0001"]);
  assert_eq!(
    crate::common::result_lines(&ok(
      root,
      &["st", "reopen", "ST0001", "--reason", "the contract grew"]
    )),
    "ok: ST0001 reopened"
  );
  let shown = ok(root, &["st", "show", "ST0001"]);
  assert!(shown.contains("status: WIP"), "{shown}");
  assert!(
    !shown.contains("completed:"),
    "and reopening CLEARS the completion date, which would otherwise outlive the state it recorded: {shown}"
  );
}

/// The gate reaches the CLI with v2's contract: its verdict on stdout, exit 1.
#[test]
fn the_gate_speaks_v2s_contract_through_the_cli() {
  let dir = project();
  let root = dir.path();
  let st = crate::common::created(&ok(root, &["st", "new", "a thread"]));

  let out = run(root, &["ac", "gate", st.as_str()]);
  assert_eq!(
    out.status.code(),
    Some(1),
    "an empty contract BLOCKS, and `st done` reads that code"
  );
  assert!(
    stdout(&out).starts_with(&format!("gate: {st} BLOCKED")),
    "the verdict goes to STDOUT, because machines parse it: {}",
    stdout(&out)
  );
}

/// `st done` is gated, and its refusal carries the gate's own verdict.
///
/// **The thread is driven to `wip` first, and until the gate moved behind the
/// transition check this test never reached the gate at all.** A freshly created
/// thread is in `triage`, where `st.done` is not a declared transition; the old
/// ordering ran the gate before checking the machine, so a thread that could not
/// legally be closed was answered with a verdict about its acceptance criteria.
/// The refusal is now the accurate one -- `st.done` is declared only from `wip` --
/// which meant this test, whose whole subject is the gate, was passing on a path
/// that never consulted it.
#[test]
fn closing_through_the_cli_is_gated_and_says_why() {
  let dir = project();
  let root = dir.path();
  let st = crate::common::created(&ok(root, &["st", "new", "a thread"]));
  ok(root, &["st", "triage", st.as_str()]);
  ok(root, &["st", "start", st.as_str()]);

  let out = run(root, &["st", "done", st.as_str()]);
  assert_eq!(out.status.code(), Some(1));
  let stderr = String::from_utf8_lossy(&out.stderr);
  assert!(stderr.starts_with("error: "), "the voice: {stderr}");
  assert!(stderr.contains(&format!("gate: {st} BLOCKED")), "{stderr}");
  assert!(stderr.contains("remedy: "), "{stderr}");
  assert!(
    stdout(&out).is_empty(),
    "a failure writes nothing to stdout (INV-06 corrected)"
  );
}

/// INV-03: outside a project, the tool says so rather than half-working.
#[test]
fn outside_a_project_the_tool_refuses_with_a_remedy() {
  let dir = tempfile::tempdir().expect("tempdir");
  let out = run(dir.path(), &["st", "list"]);
  assert_eq!(out.status.code(), Some(1));
  let stderr = String::from_utf8_lossy(&out.stderr);
  assert!(stderr.contains("no Intent project"), "{stderr}");
  assert!(
    stderr.contains("intent init"),
    "the remedy names the fix: {stderr}"
  );
}

/// A renderer asking for a positional the table does not declare must REPORT,
/// not panic. Defect (3): `get_one` panics on an undeclared id, so the binary
/// exited 101 with a clap internal message.
#[test]
fn every_wired_verb_takes_its_arguments_without_panicking() {
  let dir = project();
  let root = dir.path();
  let st = crate::common::created(&ok(root, &["st", "new", "a thread"]));
  let wp = crate::common::created(&ok(root, &["wp", "new", st.as_str(), "a package"]));

  // Drive every wired verb that takes a positional. A panic exits 101; a
  // legitimate refusal exits 1. Neither may be 101.
  for args in [
    vec!["st", "show", st.as_str()],
    vec!["st", "start", st.as_str()],
    vec!["st", "cancel", st.as_str()],
    vec!["wp", "list", st.as_str()],
    vec!["wp", "start", wp.as_str()],
    vec!["at", "list", st.as_str()],
    vec!["ac", "gate", st.as_str()],
  ] {
    let out = run(root, &args);
    let code = out.status.code().expect("exited");
    // **The set comes from `spine`, not from literals, and that is the fix
    // rather than a tidy-up.** This read `code == 0 || code == 1` while its
    // message talked about 101 -- so a legitimate `EXIT_UNAVAILABLE` would
    // have failed it, reported as a panic, and sent the reader looking for a
    // crash that never happened. The assertion and the message disagreed about
    // what was being checked, and the message was the one telling the truth.
    let declared = [EXIT_OK, EXIT_ERROR, EXIT_UNAVAILABLE];
    assert!(
      declared.contains(&code),
      "`intent {}` exited {code}, which is not one of this tool's declared codes {declared:?} -- 101 is a panic, and anything else is an exit nobody chose\nstderr: {}",
      args.join(" "),
      String::from_utf8_lossy(&out.stderr)
    );
  }
}

/// An unwired verb says SO -- it does not claim no command was given.
///
/// Found while classifying the conformance baseline: `intent st repair` used to
/// answer "a steel thread command is required" when a command had plainly been
/// given. That is the same-text-for-different-causes collapse AC-04.4 forbids,
/// one layer out, and it actively misled the classification: 35 conformance
/// rows looked like "no command" when they were "not built yet".
#[test]
fn an_unwired_verb_is_distinguishable_from_a_missing_one() {
  let dir = project();
  let root = dir.path();

  // **THE EXAMPLE IS FOUND, NOT NAMED, BECAUSE THE NAMED ONE STOPPED BEING AN
  // EXAMPLE.** This read `st repair` until 2026-08-28, when hv retired that row
  // -- and the test then failed reporting *an unwired verb names itself:
  // `intent st repair` was retired*, which is the retirement working correctly
  // and looks exactly like a regression. **A test that hardcodes a member of a
  // population the project is actively draining goes stale by being right.**
  // Third instance in one day: a `Super_Seded` control, a `view_skew` title
  // assertion, and this.
  //
  // The population is drained deliberately -- every unwired verb is one someone
  // intends to build -- so the honest form is to ask which are left and assert
  // the question is still answerable.
  //
  // **TOP-LEVEL COMMANDS, NOT VERBS, SINCE 2026-09-11.** hv's decision 3
  // retired `st bootstrap`, the last unwired verb under a WIRED family; the
  // verbs still unwired sit under an unwired root (`ext list`), whose refusal
  // names the family rather than the verb. A declared-but-unbuilt command
  // still exists at the top level (`config`, `learn`), so this question keeps
  // a real subject. The family-form case -- a leaf with no arm under a wired
  // family -- is carried in-process by `render.rs`'s
  // `an_unwired_verb_in_a_wired_family_is_sent_to_that_family`.
  let candidates: Vec<String> = dispatch::table()
    .families
    .iter()
    .flat_map(|f| f.entries.iter())
    .filter(|e| e.verb().is_none() && e.is_shipped())
    .map(|e| e.path.clone())
    .collect();

  let (verb, unwired) = candidates
    .iter()
    .find_map(|path| {
      let argv: Vec<&str> = path.split(' ').collect();
      let out = run(root, &argv);
      String::from_utf8_lossy(&out.stderr)
        .contains("is a known command that is not implemented yet")
        .then(|| (path.clone(), out))
    })
    .expect(
      "no shipped top-level command is unwired any more -- this arm has nothing left to check. \
       That is a good day and a dead test: delete it, or repoint it at whatever \
       now stands for a declared-but-unbuilt command.",
    );

  let missing = run(root, &["st"]);

  let unwired_err = String::from_utf8_lossy(&unwired.stderr).to_string();
  let missing_err = String::from_utf8_lossy(&missing.stderr).to_string();

  assert!(
    unwired_err.contains("not implemented yet"),
    "an unwired verb names itself: {unwired_err}"
  );
  assert!(
    unwired_err.contains(&verb),
    "and names WHICH verb (`{verb}`): {unwired_err}"
  );
  assert_ne!(
    unwired_err.trim(),
    missing_err.trim(),
    "'you typed nothing' and 'we have not built that' are different problems and only one of them is the operator's"
  );

  // D37, on the message most likely to reach for an internal citation: this
  // one used to read "(ST0056 WP-06)", naming the work package that owed the
  // verb. Asserted here rather than left to review because the pressure to put
  // it back is real -- the id is genuinely the most informative thing WE know,
  // and it is information about us, not about the operator's problem.
  let leaks = crate::common::tracker_ids(&unwired_err);
  assert!(
    leaks.is_empty(),
    "shipped output carries Intent's own project-management state ({}): {unwired_err}",
    leaks.join(", ")
  );
}

/// The generated views are real markdown a human can read, and carry the
/// no-clock banner rather than a render timestamp (D23).
#[test]
fn the_generated_index_is_written_and_carries_no_render_time() {
  let dir = project();
  let root = dir.path();
  let st = crate::common::created(&ok(root, &["st", "new", "Add a Rust-based CLI"]));

  let index = std::fs::read_to_string(crate::common::steel_threads_view(root)).expect("read index");
  assert!(
    index.contains(&format!("| {} |", crate::common::shown(&st))),
    "{index}"
  );
  assert!(index.contains("Generated by Intent v"), "{index}");
  assert!(
    !index.contains("<!-- BEGIN"),
    "no region markers survive the port: {index}"
  );
}

/// `intent sync` and `intent st sync` are DIFFERENT commands, and both work.
///
/// I had them wired as one: `st sync` delegated to the store reconciliation,
/// and the dispatch table carries my note saying "both spellings run it". That
/// note was wrong. `tests/unit/output_width.bats` proved it -- v2's `st sync`
/// prints the thread table and `--write` persists the index, neither of which
/// is "reconcile the store from canon".
///
/// The lesson worth keeping is not the fix. It is that I wrote a test called
/// `both_spellings_of_sync_are_wired_and_agree`, asserted they produced the
/// same bytes, watched it pass, and took that as confirmation -- when all it
/// confirmed was that my own wrong model was internally consistent. A test
/// written from the same misreading as the code cannot catch the misreading.
/// The incumbent's behaviour caught it.
#[test]
fn sync_and_st_sync_are_different_commands_and_both_are_wired() {
  let dir = project();
  let root = dir.path();
  ok(root, &["st", "new", "A thread"]);

  // **The bare verb prints the PLAN and writes nothing** (hv's ruling of
  // 2026-09-18). It REFUSED until then (AC-03.9): it used to run disk -> db,
  // which under D01 as reversed is a RESTORE, and a verb whose two directions
  // differ in destructiveness must not have a silent destructive default. The
  // plan keeps that rule by writing nothing and by having no restore step; it
  // answers the question the refusal asked by reading the state.
  let plan = run(root, &["sync"]);
  assert_eq!(
    plan.status.code(),
    Some(0),
    "the bare verb answers with a plan: {:?}",
    String::from_utf8_lossy(&plan.stderr)
  );
  let said = stdout(&plan);
  assert!(
    said.starts_with("plan: "),
    "the answer is a plan, on stdout where a pipe reads it: {said:?}"
  );
  assert!(
    !said.contains("--to-store"),
    "no plan sends an operator to the destructive direction: {said:?}"
  );

  let index = ok(root, &["st", "sync"]);
  assert!(
    index.starts_with(&heading(root)),
    "st sync still reports the index as a table: {index:?}"
  );
  assert!(
    !index.starts_with("plan: "),
    "st sync is a different command and is NOT the planning one -- collapsing them is what this test exists to prevent: {index:?}"
  );
}

/// AC-03.9's selector: both directions RUN, naming both refuses, and the
/// destructive one states what it will overwrite BEFORE it overwrites it.
///
/// **The rows were declared for a day before anything read them.** `run`
/// matched `Some(("sync", _))` and discarded the `ArgMatches`, so clap accepted
/// `--to-disk` and the renderer never saw it -- while the bare verb's remedy
/// told the operator the selector was not built and `sync --help` listed it.
/// A surface that advertises a flag and an implementation that denies it exists
/// disagree in the one place a user checks, so this test drives the flags
/// rather than asserting they parse.
#[test]
fn sync_runs_the_direction_it_is_given_and_names_the_loss_before_taking_it() {
  let dir = project();
  let root = dir.path();
  let st = crate::common::created(&ok(root, &["st", "new", "A thread"]));

  let written = ok(root, &["sync", "--to-disk"]);
  assert!(
    written.starts_with("ok: extract written"),
    "the routine direction runs and says what it did"
  );

  // **AC-10.8's naming half, ASSERTED ON THE SHIPPED LINE AND NOT ON THE
  // FUNCTION THAT COMPOSES IT.** `egest_estate.rs` drives
  // `intentsvcs::sync::extract_written` directly, which proves the sentence is
  // right and proves nothing about whether the renderer still calls it -- a
  // guard on the wrong side of the wire. Deleting the qualifier from
  // `render.rs` leaves that whole file green and reds only this.
  for member in intentsvcs::sync::NOT_CARRIED {
    assert!(
      written.contains(member.shown),
      "the shipped `sync --to-disk` line does not name `{}`, so it claims a completeness the \
       extract does not have: {written:?}",
      member.shown
    );
  }

  // Opposite directions over the same two endpoints: running both would make
  // one pointless and the other authoritative by accident of ordering.
  let both = run(root, &["sync", "--to-disk", "--to-store"]);
  assert_eq!(both.status.code(), Some(1));
  assert!(
    String::from_utf8_lossy(&both.stderr).contains("opposite directions"),
    "naming both chooses neither, and says so"
  );

  // The discriminating case: make the EXTRACT disagree with the store, then
  // restore from it. The restore must name the overwrite before taking it --
  // a summary afterwards is a receipt for a loss the operator needed one
  // moment earlier.
  let canon = crate::common::thread_canon_file(root, &st);
  let text = std::fs::read_to_string(&canon).expect("canon");
  std::fs::write(
    &canon,
    text.replace("\"A thread\"", "\"A stale title from the extract\""),
  )
  .expect("write canon");

  let restored = run(root, &["sync", "--to-store"]);
  assert_eq!(restored.status.code(), Some(0));
  let warned = String::from_utf8_lossy(&restored.stderr).to_string();
  assert!(
    warned.contains("OVERWRITES") && warned.contains(&crate::common::shown(&st)),
    "the destructive direction names WHAT it overwrites, on stderr: {warned:?}"
  );
  assert!(
    ok(root, &["st", "show", st.as_str()]).contains("A stale title from the extract"),
    "and it really did overwrite -- the warning describes an act, not an intention"
  );
}

// `intent st list` renders v2's table, and renders it even when empty.
//
// The empty case is the point. v2 prints a 161-byte header for an estate with
// no threads; v3 printed ZERO BYTES, which is the same shape as the AC-10.7
// defect one level down -- a command that answers a question by saying
// nothing at all, so a script cannot tell "ran and found none" from "did not
// run". The answer here was honest and the silence still was not.

/// The heading `st list` now puts in its first column: this project's directory
/// name, clipped the way `render::clamp_heading` clips it.
///
/// **THESE ARMS USED `"ID "` AS A PROXY FOR "A HEADER PRINTED AT ALL", and that
/// proxy stopped being available on 2026-09-08** when hv asked for the first
/// column to name the project so a pasted table says which estate produced it.
/// The property each arm holds is unchanged -- an empty estate still prints a
/// header, `st sync` still reports a table, piped markdown is still canonical
/// GFM -- so the assertions are re-keyed rather than loosened. Asserting the
/// ACTUAL heading is stronger than asserting some heading: a build that printed
/// the wrong project would pass the weaker form.
fn heading(root: &std::path::Path) -> String {
  let name: String = root
    .file_name()
    .map(|n| n.to_string_lossy().into_owned())
    .unwrap_or_default();
  name.chars().take(16).collect()
}

#[test]
fn st_list_prints_the_table_header_even_with_no_threads() {
  let dir = project();
  let out = ok(dir.path(), &["st", "list"]);
  assert!(
    out.starts_with(&heading(dir.path())),
    "v2's column order, with the id column now naming the project: {out:?}"
  );
  // `Title`, not `Slug`: hv ruled the descriptive column is the title
  // (2026-08-27), the slug being a rendering of it rather than a second datum.
  // The property this arm holds is that the HEADER PRINTS AT ALL on an empty
  // estate, so the column's name is incidental to it.
  assert!(out.contains("| Title"), "{out:?}");
  assert!(out.contains("| Completed"), "{out:?}");
  assert!(
    out.lines().nth(1).is_some_and(|l| l.contains("---|---")),
    "and v2's pipeless separator: {out:?}"
  );
}

/// The table tracks the terminal width in BOTH directions: it pads up to the
/// width and clips down to it.
///
/// **THIS TEST'S PROPERTY WAS RE-CUT ON 2026-08-25 AND THE OLD ONE IS NOT
/// MERELY RELAXED, IT IS REVERSED.** It read *content-fit is the FLOOR -- a
/// narrow terminal stops padding, it never truncates*, which was a faithful pin
/// of v2 (`render_table`: *content-fit is the floor, so nothing is ever
/// truncated*). **What neither implementation's comment said is the
/// consequence: one oversized cell sets the width of EVERY row.** Measured, an
/// `issues list` rendered 312 columns into an 80-column terminal because a
/// single title ran to 287 characters. hv ruled truncate-with-ellipsis, so the
/// deviation is declared and this pins the new contract.
///
/// **THE NEW ASSERTIONS ARE STRICTLY STRONGER THAN THE ONES THEY REPLACE.** The
/// old test asserted `wide > narrow` -- a relationship that holds for a table
/// that merely stops padding. This asserts EXACT equality with the requested
/// width at both ends, which the old behaviour could not satisfy.
///
/// Measured byte-identical against the v2 binary at COLUMNS 250/130/100/60
/// before the ruling; that measurement is what the deviation is declared
/// AGAINST, and it is kept here rather than deleted because a deviation whose
/// baseline is gone cannot be checked.
#[test]
fn the_table_tracks_the_terminal_width_in_both_directions() {
  let dir = project();
  let root = dir.path();
  ok(
    root,
    &[
      "st",
      "new",
      "a deliberately long steel thread title for measuring",
    ],
  );

  let width_at = |cols: &str| -> usize {
    let out = crate::common::intent()
      .args(["st", "list", "--status", "all"])
      .current_dir(root)
      .env("COLUMNS", cols)
      .output()
      .expect("run");
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(
      !text.is_empty(),
      "the command produced output at COLUMNS={cols}: {text:?}"
    );
    text.lines().map(|l| l.chars().count()).max().unwrap_or(0)
  };

  // **EXACT, NOT A RANGE, AT BOTH ENDS.** Padding up to 250 and clipping down
  // to 60 are the same property measured in two directions, and only the second
  // one distinguishes this contract from the one it replaced.
  assert_eq!(width_at("250"), 250, "pads up to a wide terminal");
  assert_eq!(width_at("60"), 60, "and clips down to a narrow one");

  // The clip is visible rather than silent: a reader must be able to tell a
  // shortened value from a short one.
  let narrow_text = {
    let out = crate::common::intent()
      .args(["st", "list", "--status", "all"])
      .current_dir(root)
      .env("COLUMNS", "60")
      .output()
      .expect("run");
    String::from_utf8_lossy(&out.stdout).to_string()
  };
  assert!(
    narrow_text.contains('\u{2026}'),
    "a clipped cell says so: {narrow_text:?}"
  );
  assert!(
    narrow_text.contains("Title") && narrow_text.contains("Completed"),
    "and every header survives, or the columns stop being identifiable: {narrow_text:?}"
  );

  // **THE REVERSED ARM, KEPT RATHER THAN DELETED.** This read *at 60 columns the
  // table is WIDER than 60, because the slug alone does not fit and nothing is
  // ever cut* -- the exact behaviour hv ruled against. It is re-cut instead of
  // removed because it is the one assertion that FAILS under the old renderer,
  // so it is what makes this test a check rather than a description.
  assert!(
    !narrow_text.lines().any(|l| l.chars().count() > 60),
    "no line escapes the width, including the one with the long slug: {narrow_text:?}"
  );
}

/// `--width` beats the terminal, and `--markdown` ignores both.
#[test]
fn width_is_overridable_and_markdown_is_width_independent() {
  let dir = project();
  let root = dir.path();
  ok(
    root,
    &[
      "st",
      "new",
      "yet another long steel thread title to exercise the override",
    ],
  );

  let run_at = |cols: &str, args: &[&str]| -> String {
    let out = crate::common::intent()
      .args(args)
      .current_dir(root)
      .env("COLUMNS", cols)
      .stdin(testkit::lifeline_for(args))
      .output()
      .expect("run");
    String::from_utf8_lossy(&out.stdout).to_string()
  };

  let overridden = run_at("250", &["st", "list", "--status", "all", "--width", "120"]);
  let longest = overridden
    .lines()
    .map(|l| l.chars().count())
    .max()
    .unwrap_or(0);
  assert!(
    (110..=130).contains(&longest),
    "--width 120 beats COLUMNS=250: got {longest}"
  );

  // A persisted file must not depend on the window that generated it.
  let a = run_at("200", &["st", "list", "--status", "all", "--markdown"]);
  let b = run_at("60", &["st", "list", "--status", "all", "--markdown"]);
  assert_eq!(a, b, "markdown is content-fit at every terminal width");
  assert!(
    a.starts_with(&format!("| {} ", heading(root))),
    "canonical piped GFM: {a:?}"
  );
}

/// `st sync` is v2's INDEX sync, not the store reconciliation, and its dry run
/// is byte-identical to `st list --status all`.
///
/// They were wired as the same command. `tests/unit/output_width.bats` is what
/// caught it, and this keeps it caught without the BATS estate in the loop.
#[test]
fn st_sync_dry_run_is_the_index_table_not_a_reconciliation_report() {
  let dir = project();
  let root = dir.path();
  ok(root, &["st", "new", "alpha"]);
  ok(root, &["st", "new", "bravo"]);
  // No `st start` here: this test is about the sync table sharing the list
  // renderer, and driving a status was only ever incidental. A test that
  // reaches for an unrelated verb to make state acquires a dependency it did
  // not need -- which is the whole reason for leaving it out, and it stays the
  // reason now that `st triage` is wired and the state IS reachable.

  let listed = ok(root, &["st", "list", "--status", "all"]);
  let synced = ok(root, &["st", "sync"]);
  assert_eq!(
    listed, synced,
    "same scope, same width, same renderer -- so the same bytes"
  );
  assert!(
    !synced.contains("ok: synced"),
    "the dry run reports the index, not the store: {synced:?}"
  );
  assert!(
    ok(root, &["st", "sync", "--write"]).starts_with("updated: "),
    "and --write says what it wrote"
  );
}

/// `wp list` renders through the SAME table as `st list`, and its empty case
/// is v2's sentence rather than a bare header.
///
/// The dispatch row asks for the shared renderer in as many words -- "so `wp
/// list` and `st list` column layout cannot drift apart" -- so this asserts
/// the sharing, not the appearance: same separator, same fill behaviour.
/// v3 had been printing `WP-01  Wip  title`, which is wrong on the prefix, the
/// status vocabulary and the shape at once.
#[test]
fn wp_list_shares_the_table_and_v2s_empty_case() {
  let dir = project();
  let root = dir.path();
  let st = crate::common::created(&ok(root, &["st", "new", "a thread"]));

  // The empty case is a SENTENCE at exit 0 -- deliberately unlike `st list`,
  // which prints its header. Both are v2's, and they differ.
  let empty = ok(root, &["wp", "list", st.as_str()]);
  assert_eq!(empty.trim(), format!("no work packages for {st}"));

  let wp = crate::common::created(&ok(root, &["wp", "new", st.as_str(), "Ingest and views"]));
  let pkg = crate::common::package_of(&wp).shown();
  let listed = ok(root, &["wp", "list", st.as_str()]);
  let header = listed.lines().next().unwrap_or_default();
  assert!(
    header.starts_with("WP") && header.contains("| Title") && header.contains("| Scope"),
    "v2's columns, whatever the padding: {header:?}"
  );
  assert!(
    listed.lines().nth(1).is_some_and(|l| l.contains("---|---")),
    "the shared pipeless separator: {listed:?}"
  );
  let column = format!("{pkg} ");
  assert!(
    listed.lines().any(|l| l.starts_with(column.as_str())),
    "v2 numbers the column `{pkg}`, not `WP-{pkg}`: {listed:?}"
  );
  assert!(
    listed.contains("Not Started"),
    "v2's status vocabulary, not the enum's Debug spelling: {listed:?}"
  );
}

/// **A TABLE SHOWS A HASHED ID BY ITS SHORT FORM, WHOLE, BESIDE AN ORDINAL**
/// (ST0095 AC-10.3). The id column fits its widest id rather than a fixed
/// ordinal width, so a short form wider than `ST0001` is never clipped, and the
/// ordinal beside it keeps its own spelling. Each row's first cell is compared
/// whole, so a clipped id fails here rather than passing as a prefix.
// ST0095 AT-10.12: the arm below.
#[test]
fn st_list_and_issues_list_show_a_hashed_id_whole_beside_an_ordinal() {
  let dir = project();
  let root = dir.path();
  let ordinal = 1;
  let ordinal_thread = intentsvcs::id::ThreadId::from_ordinal(ordinal).expect("an ordinal");
  crate::common::seed_ordinal_thread(root, &ordinal_thread.stored(), "an ordinal thread", &[]);
  let ordinal_issue = intentsvcs::id::IssueId::from_ordinal(ordinal).expect("an ordinal");
  crate::common::seed_ordinal_issue(root, ordinal, "an ordinal issue");
  let st = crate::common::created(&ok(root, &["st", "new", "a hashed thread"]));
  let issue = crate::common::created(&ok(root, &["issues", "add", "a hashed issue"]));

  let first_cell = |listed: &str, title: &str| -> String {
    listed
      .lines()
      .find(|l| l.contains(title))
      .and_then(|l| l.split('|').next())
      .map(|cell| cell.trim().to_string())
      .unwrap_or_else(|| panic!("a row for `{title}`:\n{listed}"))
  };

  assert!(
    crate::common::shown(&st).len() > ordinal_thread.shown().len(),
    "the short form must be wider than the ordinal, or nothing here could be clipped"
  );

  let threads = ok(root, &["st", "list", "--status", "all"]);
  assert_eq!(
    first_cell(&threads, "a hashed thread"),
    crate::common::shown(&st),
    "the hashed thread's short form, whole:\n{threads}"
  );
  assert_eq!(
    first_cell(&threads, "an ordinal thread"),
    ordinal_thread.shown(),
    "the ordinal beside it keeps its spelling:\n{threads}"
  );

  let issues = ok(root, &["issues", "list", "--kind", "all"]);
  assert_eq!(
    first_cell(&issues, "a hashed issue"),
    crate::common::shown(&issue),
    "the hashed issue's short form, whole:\n{issues}"
  );
  assert_eq!(
    first_cell(&issues, "an ordinal issue"),
    ordinal_issue.shown(),
    "the ordinal issue keeps its spelling:\n{issues}"
  );
}

/// `wp new` writes v2's default scope.
///
/// v2 takes no scope flag, so every work package it creates carries the
/// template's `scope: Small`. v3 hardcoded `M`, which is the same command
/// writing different canon -- a parity break with no visible output to give it
/// away.
#[test]
fn wp_new_defaults_to_v2s_template_scope() {
  let dir = project();
  let root = dir.path();
  let st = crate::common::created(&ok(root, &["st", "new", "a thread"]));
  let wp = crate::common::created(&ok(root, &["wp", "new", st.as_str(), "a package"]));

  // The package's own canon file (ST0096 WP-05).
  let pkg = crate::common::package_of(&wp).stored();
  let canon = std::fs::read_to_string(crate::common::canon_file(
    root,
    &intentsvcs::project::canon_wp_rel(&st, &pkg),
  ))
  .expect("canon");
  assert!(
    canon.contains("\"scope\": \"S\""),
    "the canon carries S, as v2's template seeds: {canon}"
  );
}

/// AC-06.7's last clause: a work package carrying sections the template never
/// named survives canon -> view -> canon byte-identical.
///
/// The `WP/<NN>/info.md` view was the missing third of this AC (vc): the canon
/// half and the search half were already verified, and there was no view for
/// the round trip to pass through. D28 gave work packages `objective` and
/// `body` as TWO fields rather than a set of named sections precisely because
/// real work packages exceed the template freely -- ST0056's own WP-13 runs to
/// hundreds of lines -- so `body` is emitted verbatim and a renderer that
/// re-derived fixed headings would drop whatever it did not foresee.
#[test]
fn a_work_package_body_survives_canon_to_view_to_canon() {
  let dir = project();
  let root = dir.path();
  let st = crate::common::created(&ok(root, &["st", "new", "a thread"]));
  // Realised on its record (ST0096 WP-01), so the work package's view is
  // rendered.
  ok(root, &["st", "hydrate", st.as_str()]);
  let wp = crate::common::created(&ok(root, &["wp", "new", st.as_str(), "Ingest and views"]));
  let pkg = crate::common::package_of(&wp).stored();

  // The package's own canon file, where its body lives (ST0096 WP-05).
  let canon_path = crate::common::canon_file(root, &intentsvcs::project::canon_wp_rel(&st, &pkg));
  let view_path = crate::common::wp_info_view(root, &st, crate::common::package_of(&wp));
  let authored = "## Why the incumbents go\n\nA section the template never named, carried verbatim.\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n\n## The seams\n\nA `pipe | inside` prose, and _emphasis_ the formatter rewrites.";
  let text = std::fs::read_to_string(&canon_path).expect("canon");
  let edited = text.replace(
    "\"body\": \"\"",
    &format!(
      "\"body\": {}",
      serde_json::to_string(authored).expect("json")
    ),
  );
  assert_ne!(text, edited, "the fixture must actually set a body");
  std::fs::write(&canon_path, &edited).expect("write canon");

  // **D01 REVERSED: a hand-edited canon file is not truth any more.** The
  // projection reads the STORE, so the edit above has to be brought INTO the
  // store before it can be rendered -- the disk -> db direction.
  //
  // **This line used to delete the store**, because the CLI could not spell
  // that direction and a cold open re-ingests from the files. It was a D36
  // violation left in deliberately, on the argument that hiding it behind a
  // clone fixture would remove the only pressure to ship the selector -- a
  // later D36 sweep would then come back clean while the gap persisted. This
  // is the named cleanup vc attached to AC-03.9, taken now that the flag it
  // was waiting for exists.
  ok(root, &["sync", "--to-store"]);

  // The projection, via the safe direction -- the bare verb now refuses.
  ok(root, &["st", "sync", "--write"]);

  // The view carries the authored sections VERBATIM.
  let view = std::fs::read_to_string(&view_path).expect("view");
  for fragment in [
    "## Why the incumbents go",
    "A section the template never named",
    "| --- | --- |",
    "## The seams",
    "`pipe | inside`",
  ] {
    assert!(
      view.contains(fragment),
      "missing {fragment:?} from:\n{view}"
    );
  }

  // And the canon is untouched by having been rendered -- the round trip does
  // not rewrite a file it merely read.
  let after = std::fs::read_to_string(&canon_path).expect("canon after");
  assert_eq!(
    edited, after,
    "canon -> view -> canon must be byte-identical"
  );

  // Idempotent: rendering twice writes the same bytes (AC-03.2).
  // The projection, via the safe direction -- the bare verb now refuses.
  ok(root, &["st", "sync", "--write"]);
  let again = std::fs::read_to_string(&view_path).expect("view");
  assert_eq!(view, again, "the view renders the same bytes twice");
}

/// **The reason four verbs DEMAND, finally shown to the human they demanded it
/// from.** `st hold`, `st cancel`, `st reopen` and `wp reopen` refuse without a
/// reason; the value then reached `thread.json` and the GraphQL SDL and no face
/// a person reads. Reported by ic, who drove `st hold` and then `wp reopen`.
///
/// **THE CANON ASSERTION IS THE CONTROL AND IT IS LOAD-BEARING** (ic). Their
/// first drive of the work-package half hit a fixture that never fired -- the
/// gate refused the `wp done`, so `wp reopen` answered `ok: already WIP`
/// without writing anything, and every read face came back empty. Emptiness
/// from a face that does not render and emptiness from a verb that never
/// recorded are indistinguishable when you only ask the face. So: prove the
/// value reached canon, THEN ask the face.
#[test]
fn a_status_reason_reaches_a_human_face_on_both_entities() {
  let dir = project();
  let root = dir.path();
  seed_closeable_thread(root);

  // ---- thread half ----
  ok(
    root,
    &["st", "hold", "ST0001", "--reason", "CANARY-THREAD-XYZZY"],
  );

  let canon =
    std::fs::read_to_string(crate::common::thread_canon_file(root, "ST0001")).expect("canon");
  assert!(
    canon.contains("CANARY-THREAD-XYZZY"),
    "CONTROL: the verb must have recorded the reason before the face is worth asking:\n{canon}"
  );

  let shown = ok(root, &["st", "show", "ST0001"]);
  assert!(
    shown.contains("CANARY-THREAD-XYZZY"),
    "st show must render the reason it refused to proceed without:\n{shown}"
  );
}

/// The work-package half, guarded by `wp reopen` and left open by any fix
/// scoped to `st show`.
#[test]
fn a_work_package_status_reason_reaches_the_human_face_too() {
  let dir = project();
  let root = dir.path();
  seed_closeable_thread(root);

  ok(root, &["wp", "done", "ST0001/01"]);
  ok(
    root,
    &["wp", "reopen", "ST0001/01", "--reason", "CANARY-WP-PLUGH"],
  );

  // The package's own canon file (ST0096 WP-05).
  let pkg = crate::common::package_of("ST0001/01").stored();
  let canon = std::fs::read_to_string(crate::common::canon_file(
    root,
    &intentsvcs::project::canon_wp_rel("ST0001", &pkg),
  ))
  .expect("canon");
  assert!(
    canon.contains("CANARY-WP-PLUGH"),
    "CONTROL: `wp reopen` must have fired -- an `already WIP` no-op writes nothing and makes the face's silence meaningless:\n{canon}"
  );

  let shown = ok(root, &["wp", "show", "ST0001/01"]);
  assert!(
    shown.contains("CANARY-WP-PLUGH"),
    "wp show must render it:\n{shown}"
  );
}

/// **The scope reaches the facade FROM THE COMMAND LINE**, which the unit
/// tests cannot show.
///
/// `sync_scope.rs` proves the facade narrows when handed a scope. It cannot
/// prove that typing one produces a scope: the dispatch table declares `id` at
/// `0..n`, and clap accepts a declaration whether or not anything reads it --
/// the class this file's `sync` comment already names. **A declared narrowing
/// nothing consumes is worse than an undeclared one, because the operator
/// believes their peers' files are safe.**
///
/// The unscoped run is the control. "1 thread" alone is also what a scope that
/// silently matched nothing would print if the count came from the wrong place.
#[test]
fn sync_narrows_to_the_threads_named_on_the_command_line() {
  let dir = project();
  let root = dir.path();
  let first = crate::common::created(&ok(root, &["st", "new", "First"]));
  ok(root, &["st", "new", "Second"]);

  let scoped = ok(root, &["sync", "--to-disk", first.as_str()]);
  let all = ok(root, &["sync", "--to-disk"]);

  assert!(
    all.contains("2 thread"),
    "precondition: the unscoped run covers both threads, so the scoped count below is a NARROWING \
     rather than the only number this can print. got: {all:?}"
  );
  assert!(
    scoped.contains("1 thread"),
    "naming one thread did not narrow the run: {scoped:?}"
  );
}

/// A scope naming no such thread refuses, and names the id it could not find.
///
/// The refusal is the arm that proves the ids reach the facade rather than
/// being parsed and dropped: a discarded argument produces a whole-estate
/// success, which is indistinguishable from a completed sync at the terminal
/// and leaves the operator believing a thread they mistyped has been saved.
#[test]
fn a_sync_scope_naming_no_such_thread_refuses_and_says_which() {
  let dir = project();
  let root = dir.path();
  ok(root, &["st", "new", "First"]);

  let out = run(root, &["sync", "--to-disk", "ST9999"]);
  assert_ne!(
    out.status.code(),
    Some(0),
    "a scope naming a thread that does not exist SUCCEEDED, so the ids are being dropped rather \
     than honoured"
  );
  let said = format!("{}{}", stdout(&out), String::from_utf8_lossy(&out.stderr));
  assert!(
    said.contains("ST9999"),
    "the refusal does not name the id that could not be found, so the operator cannot tell which \
     of their arguments was wrong: {said:?}"
  );
}

/// **THE VERB THAT CLOSED AC-08.5's LAST FIELD-AXIS GAP.**
///
/// `Attachment.text` was writable through `Facade::put` with no route on the
/// mutation surface, so the criterion's first clause failed on a field whose own
/// refusal correctly said *there is no CLI verb for this today*. This is that
/// verb, driven at the CLI because what it writes is an attachment's CONTENT
/// rather than a field of a document.
///
/// **THE SPELLING IS PROVISIONAL AND ROUTED TO hv** (vc authorised the
/// capability and declined the name, 2026-08-25). The criterion asks whether the
/// field is settable through the mutation surface and has no opinion on what the
/// verb is called, **so a rename does not move the row** -- and vc refused to
/// pick the name under the pen because a name chosen inside a fix becomes the
/// ruling by default, which this criterion produced twice in a day.
///
/// **TEXT ONLY, AND THE REFUSAL SAYS SO RATHER THAN MANGLING.** `put`'s
/// attachment arm is `Attachment::new(path, body)`, which takes a string, so a
/// non-UTF-8 file has no route through here. Claiming to carry bytes this path
/// cannot carry would be the false-remedy class that cost this criterion four
/// instances in one day.
#[test]
fn st_attach_writes_an_attachments_content_and_refuses_what_it_cannot_carry() {
  let dir = project();
  let root = dir.path();
  // Seeded rather than minted: the short spellings below (`1`, `s1`) name an
  // id known in advance, which only a seeded thread has.
  seed_closeable_thread(root);

  let src = root.join("design.md");
  std::fs::write(&src, "# design\n\nthe original\n").expect("write source");
  let from = src.to_str().expect("utf-8 path");

  // **THE ID IS NORMALISED ON THE WAY IN**, so the verb inherits the five v2
  // spellings rather than declaring its own.
  let said = ok(root, &["st", "attach", "1", "design.md", "--from", from]);
  assert!(
    said.contains("ST0001"),
    "the reply names the canonical id: {said}"
  );

  // Each attachment is a record file of its own (ST0096 WP-05).
  let attachment = |path: &str| {
    std::fs::read_to_string(crate::common::canon_file(
      root,
      &intentsvcs::project::canon_attachment_rel("ST0001", path),
    ))
    .expect("the attachment's canon")
  };
  let canon = attachment("design.md");
  assert!(
    canon.contains("the original"),
    "the content reached canon: {canon}"
  );

  // **OVERWRITING IS THE DECLARED BEHAVIOUR AND IT IS WHY THE ROW IS
  // `one-way`.** Nothing keeps the previous bytes, which is also why the verb is
  // withheld from MCP: an agent must not irreversibly replace an attachment.
  std::fs::write(&src, "# design\n\nrewritten\n").expect("rewrite source");
  ok(root, &["st", "attach", "s1", "design.md", "--from", from]);
  let canon = attachment("design.md");
  assert!(canon.contains("rewritten"), "the second write landed");
  assert!(
    !canon.contains("the original"),
    "and replaced rather than appended: {canon}"
  );

  // Refusals, each naming what is wrong rather than what is missing generally.
  let binary = root.join("opaque.dat");
  std::fs::write(&binary, [0x62, 0x80, 0xff]).expect("write bytes");
  let out = run(
    root,
    &[
      "st",
      "attach",
      "1",
      "opaque.dat",
      "--from",
      binary.to_str().expect("path"),
    ],
  );
  // **THE OPAQUE FILE IS NOW CARRIED, AND THAT IS THE POINT OF THE CHANGE.**
  // `ATTACHMENT_EXTENSIONS` was `["md","txt","sh"]` and decided WHETHER a file
  // was carried by asking its NAME, one step above the place that decides in
  // WHICH FORM by DECODING. So `Attachment::opaque`, the `blob` column and the
  // `CHECK ((text IS NULL) <> (blob IS NULL))` that makes the two forms
  // exclusive were complete and **unreachable**: a `.dat` was classified out
  // before anything opened it. The list is gone; the decode decides the form.
  //
  // **This assertion has now flipped TWICE, both times on a fix, and the
  // history is the reason it is written down.** It first read *a non-UTF-8 file
  // is refused*, which was honest while `put` took only a string. Then it read
  // *an uncarried extension is refused*, which was honest while a list decided
  // carriage. Each was true of a build and neither was true of the intent.
  assert_eq!(
    out.status.code(),
    Some(0),
    "a small binary is carried as opaque bytes: {}",
    String::from_utf8_lossy(&out.stderr)
  );
  let canon = attachment("opaque.dat");
  assert!(
    canon.contains("opaque.dat"),
    "and it reaches canon by name: {canon}"
  );

  // **WHAT IS STILL REFUSED IS SIZE, AND THE REFUSAL NAMES THE CAP.** The
  // carrier will not take a file over `ATTACHMENT_CAP_BYTES`, so a row written
  // here for a larger body is one `sync --to-store` would never have produced
  // and the next carry could not sustain -- **an artefact the owning pipeline
  // cannot reproduce is already drifting the moment it lands.** That property
  // is what the extension check was really protecting, and it outlived the list.
  let huge = root.join("huge.png");
  std::fs::write(
    &huge,
    vec![b'x'; intentsvcs::project::ATTACHMENT_CAP_BYTES as usize + 1],
  )
  .expect("write a file over the cap");
  let out = run(
    root,
    &[
      "st",
      "attach",
      "1",
      "huge.png",
      "--from",
      huge.to_str().expect("path"),
    ],
  );
  assert_eq!(out.status.code(), Some(1), "an over-cap file is refused");
  let said = String::from_utf8_lossy(&out.stderr).to_string();
  assert!(
    said.contains(&intentsvcs::project::ATTACHMENT_CAP_BYTES.to_string()),
    "and the refusal names the cap rather than only that something is wrong: {said}"
  );
  assert!(
    !said.contains("sync --to-store"),
    "**AND NAMES NO ROUTE THAT DOES NOT REACH THE OUTCOME.** An earlier remedy here claimed an \
     opaque attachment reaches canon through `sync --to-store` after the file is on disk. It \
     does not, and the reason is worth keeping: `ingest.rs:533` collects every file-index entry \
     labelled `Unparsed` and RETURNS a refusal built from their findings, so a non-UTF-8 file \
     fails its whole thread's ingest even though `collect_attachments` carried it successfully \
     one step earlier: {said}"
  );

  let out = run(root, &["st", "attach", "99", "x.md", "--from", from]);
  assert_eq!(out.status.code(), Some(1), "an absent thread is refused");
  assert!(
    String::from_utf8_lossy(&out.stderr).contains("ST0099"),
    "and the refusal names the NORMALISED id rather than the spelling typed"
  );
}

/// **A ROW IS CREATED IN A STATUS ITS KIND CAN HOLD** (issues 0324 and 0337).
/// `at new --kind non-test` once landed `to-write`, a pair `doctor` then reported
/// as model-inconsistent. It now starts at the kind's entry, `n/a`, and since
/// issue 0339 `at new` takes no status at all.
#[test]
fn at_new_with_no_status_starts_a_non_test_row_at_n_a() {
  let dir = project();
  let root = dir.path();
  seed_closeable_thread(root);

  ok(
    root,
    &[
      "at",
      "new",
      "ST0001",
      "AT-01.9",
      "--covers",
      "AC-01.1",
      "--kind",
      "non-test",
      "--prose",
      "eyeballed",
    ],
  );
  let listed = ok(root, &["at", "list", "ST0001"]);
  assert!(
    listed
      .lines()
      .any(|l| l.starts_with("AT-01.9") && l.contains("n/a")),
    "a non-test row created with no status starts at n/a:\n{listed}"
  );
}

/// **Issue 0460 through the real binary: `st relate` and `st unrelate` are the
/// doors to a thread's `related` links, and `set` names them.** The facade arms
/// are in intentsvcs's `related_links_have_their_own_verbs.rs`; this drives the
/// spellings, the id normalisation and the words an operator reads.
#[test]
fn st_relate_and_unrelate_write_the_links_and_set_names_them() {
  let dir = project();
  let root = dir.path();
  // Seeded rather than minted: the short spellings below (`1`, `s2`, `2`)
  // name ids known in advance, which only seeded threads have.
  for (id, slug, title) in [
    ("ST0001", "the-thread-that-links", "the thread that links"),
    ("ST0002", "the-thread-it-links-to", "the thread it links to"),
  ] {
    crate::common::write_thread_canon(
      root,
      id,
      serde_json::json!({
        "slug": slug, "title": title, "status": "wip", "wps": [], "criteria": []
      }),
    );
  }

  let said = ok(root, &["st", "relate", "1", "s2", "--note", "builds on it"]);
  assert!(said.contains("ok: ST0001 related to ST0002"), "{said}");
  let canon =
    std::fs::read_to_string(crate::common::thread_canon_file(root, "ST0001")).expect("canon");
  assert!(
    canon.contains("builds on it"),
    "the link reached canon: {canon}"
  );
  let again = ok(
    root,
    &["st", "relate", "ST0001", "ST0002", "--note", "builds on it"],
  );
  assert!(
    again.contains("ok: ST0001 already related to ST0002"),
    "{again}"
  );

  let url = intentsvcs::address::Entity::Thread {
    id: "ST0001".to_string(),
  }
  .local_url();
  let set = run(root, &["set", &url, "related", "[]"]);
  assert_eq!(set.status.code(), Some(EXIT_ERROR));
  let said = String::from_utf8_lossy(&set.stderr);
  assert!(
    said.contains("intent st relate") && said.contains("intent st unrelate"),
    "set's refusal names the doors that exist: {said}"
  );

  let nowhere = run(root, &["st", "relate", "1", "9"]);
  assert_eq!(nowhere.status.code(), Some(EXIT_ERROR));
  assert!(String::from_utf8_lossy(&nowhere.stderr).contains("intent st list"));

  let said = ok(root, &["st", "unrelate", "1", "2"]);
  assert!(
    said.contains("ok: ST0001 no longer related to ST0002"),
    "{said}"
  );
  let gone = run(root, &["st", "unrelate", "1", "2"]);
  assert_eq!(gone.status.code(), Some(EXIT_ERROR));
  assert!(
    String::from_utf8_lossy(&gone.stderr).contains("carries no related link to ST0002"),
    "{}",
    String::from_utf8_lossy(&gone.stderr)
  );
}

/// The ids `seed_outstanding` minted that its callers name, each as its mint
/// printed it.
struct Minted {
  /// The WIP thread.
  open: String,
  /// The thread left in triage.
  idle: String,
  /// The WIP package, under the thread left in triage.
  busy: String,
  /// The open issue.
  issue: String,
}

/// ST0079's estate, made through the real verbs: one outstanding row of each
/// kind beside one that is not -- a WIP thread and one on hold, a WIP package
/// under the thread ON HOLD and an unstarted one under the WIP thread, an open
/// issue and a closed one. The held thread is started first and held after
/// its package starts, because a package starts only under a thread in WIP
/// (issue I2adb5e5).
fn seed_outstanding(root: &Path) -> Minted {
  let open = crate::common::created(&ok(root, &["st", "new", "open thread"]));
  ok(root, &["st", "start", open.as_str()]);
  let idle = crate::common::created(&ok(root, &["st", "new", "idle thread"]));
  ok(root, &["st", "start", idle.as_str()]);
  let busy = crate::common::created(&ok(root, &["wp", "new", idle.as_str(), "busy package"]));
  ok(root, &["wp", "start", busy.as_str()]);
  ok(
    root,
    &[
      "st",
      "hold",
      idle.as_str(),
      "--reason",
      "parked with its package in progress",
    ],
  );
  ok(root, &["wp", "new", open.as_str(), "waiting package"]);
  let issue = crate::common::created(&ok(root, &["issues", "add", "an open issue"]));
  let closed = crate::common::created(&ok(root, &["issues", "add", "a closed issue"]));
  ok(root, &["issues", "close", closed.as_str()]);
  Minted {
    open,
    idle,
    busy,
    issue,
  }
}

/// A terminal table's rows as their cells, in order: every line below the
/// rule, up to the first blank line.
fn table_rows(table: &str) -> Vec<Vec<String>> {
  table
    .lines()
    .skip_while(|line| !line.starts_with("--"))
    .skip(1)
    .take_while(|line| !line.trim().is_empty())
    .map(|line| {
      line
        .split('|')
        .map(|cell| cell.trim().to_string())
        .collect()
    })
    .collect()
}

/// A terminal table's rows as their first two cells, in order.
fn first_two_cells(table: &str) -> Vec<(String, String)> {
  table_rows(table)
    .into_iter()
    .map(|cells| {
      let mut cells = cells.into_iter();
      (
        cells.next().unwrap_or_default(),
        cells.next().unwrap_or_default(),
      )
    })
    .collect()
}

/// An `intent outs` table's rows as (kind, id, status), in order.
fn kind_id_status(table: &str) -> Vec<(String, String, String)> {
  table_rows(table)
    .into_iter()
    .map(|cells| {
      let mut cells = cells.into_iter();
      (
        cells.next().unwrap_or_default(),
        cells.next().unwrap_or_default(),
        cells.next().unwrap_or_default(),
      )
    })
    .collect()
}

/// ST0079 AT-02.1 (AC-02.1, which replaced AC-00.1 and its AT-00.1 on
/// 2026-09-22): `outstanding` and its alias `outs` print one table, the kind
/// leftmost and then the columns every kind carries, each thread followed
/// directly by its WIP work packages and the issues after the last thread,
/// through the list verbs' output layer. The seed's WIP package sits under a
/// thread still in triage, which comes in as its parent.
#[test]
fn outstanding_prints_one_table_with_the_kind_leftmost() {
  let dir = project();
  let root = dir.path();
  let minted = seed_outstanding(root);

  let table = ok(root, &["outstanding"]);
  assert_eq!(ok(root, &["outs"]), table, "the alias is the verb");
  let header: Vec<&str> = table
    .lines()
    .next()
    .unwrap_or_default()
    .split('|')
    .map(str::trim)
    .collect();
  assert_eq!(header, ["Type", "ID", "Status", "Title"]);
  let kinds: Vec<String> = first_two_cells(&table)
    .into_iter()
    .map(|(kind, _)| kind)
    .collect();
  // **THE THREADS COME IN `st list`'s ORDER, EACH WITH ITS PACKAGE UNDER IT**,
  // and that order is the waist's, not the order they were minted in (ST0095
  // WP-06), so the expectation is read from it.
  let order: Vec<String> = first_two_cells(&ok(root, &["st", "list", "--status", "all"]))
    .into_iter()
    .map(|(id, _)| id)
    .collect();
  let at = |id: &str| {
    let shown = crate::common::shown(id);
    order
      .iter()
      .position(|listed| *listed == shown)
      .unwrap_or_else(|| panic!("`st list --status all` lists {shown}: {order:?}"))
  };
  let expected = if at(&minted.idle) < at(&minted.open) {
    ["ST", "WP", "ST", "Issue"]
  } else {
    ["ST", "ST", "WP", "Issue"]
  };
  assert_eq!(kinds, expected);

  let md = ok(root, &["outs", "--format", "md"]);
  assert!(md.starts_with("| Type"), "`--format md` renders GFM: {md}");
}

/// ST0079 AT-02.2 (AC-02.2, which replaced AC-00.2 and its AT-00.2 on
/// 2026-09-22): its outstanding threads are bare `st list`'s rows and its
/// issues bare `issues`'s, in their order; a work package is listed when it is
/// WIP, whatever its thread's status, and a thread `st list` does not list
/// comes in as that package's parent row, with its own status.
#[test]
fn outstanding_lists_what_bare_st_list_and_issues_list() {
  let dir = project();
  let root = dir.path();
  let minted = seed_outstanding(root);
  let second_open = crate::common::created(&ok(root, &["st", "new", "second open thread"]));
  ok(root, &["st", "start", second_open.as_str()]);
  ok(root, &["issues", "add", "a second open issue"]);

  let rows = kind_id_status(&ok(root, &["outs"]));
  let ids_where = |keep: fn(&(String, String, String)) -> bool| -> Vec<String> {
    rows
      .iter()
      .filter(|row| keep(row))
      .map(|(_, id, _)| id.clone())
      .collect()
  };
  let st_list: Vec<String> = first_two_cells(&ok(root, &["st", "list"]))
    .into_iter()
    .map(|(id, _)| id)
    .collect();
  let issues: Vec<String> = first_two_cells(&ok(root, &["issues"]))
    .into_iter()
    .map(|(id, _)| id)
    .collect();
  assert_eq!(
    ids_where(|(kind, _, status)| kind == "ST" && status == "WIP"),
    st_list
  );
  // Both tables print an id's shown form (ST0095 AC-10.3).
  assert_eq!(ids_where(|(kind, _, _)| kind == "Issue"), issues);
  assert_eq!(
    ids_where(|(kind, _, _)| kind == "WP"),
    [crate::common::shown(&minted.busy)],
    "the WIP package under the thread on hold, never the unstarted one under the WIP thread"
  );
  assert_eq!(
    ids_where(|(kind, _, status)| kind == "ST" && status == "On Hold"),
    [crate::common::shown(&minted.idle)],
    "the thread `st list` hides comes in as its WIP package's parent, with its own status"
  );
}

/// ST0079 AT-00.3 (AC-00.3): `--show` takes a comma-separated list and shows
/// those kinds and no other, and an unknown kind is refused with the values
/// it accepts. Which kinds, never their order: the order is AT-02.1's.
#[test]
fn show_narrows_to_the_kinds_named_and_refuses_an_unknown_one() {
  use std::collections::BTreeSet;
  let dir = project();
  let root = dir.path();
  seed_outstanding(root);

  let kinds = |show: &str| -> BTreeSet<String> {
    first_two_cells(&ok(root, &["outs", "--show", show]))
      .into_iter()
      .map(|(kind, _)| kind)
      .collect()
  };
  let set = |kinds: &[&str]| -> BTreeSet<String> { kinds.iter().map(|k| k.to_string()).collect() };
  assert_eq!(kinds("issue,st"), set(&["ST", "Issue"]));
  assert_eq!(kinds("wp"), set(&["WP"]));
  assert_eq!(kinds("all"), set(&["ST", "WP", "Issue"]));

  let refused = run(root, &["outs", "--show", "threads"]);
  assert_eq!(refused.status.code(), Some(EXIT_ERROR));
  let said = String::from_utf8_lossy(&refused.stderr);
  assert!(
    said.contains("st, wp, is, issue, issues"),
    "the refusal names the accepted values: {said}"
  );
}

/// ST0079 AT-02.3 (AC-02.3, which replaced AC-00.4 and its AT-00.4 on
/// 2026-09-22): one line counts each kind shown against how many exist, a
/// thread shown only as a work package's parent counted apart from the
/// outstanding threads, and with nothing outstanding it is printed alone.
#[test]
fn the_counts_line_says_none_of_n_rather_than_printing_an_empty_table() {
  let dir = project();
  let root = dir.path();
  seed_outstanding(root);
  assert_eq!(
    ok(root, &["outs"]).lines().last(),
    Some(
      "outstanding: 1 of 2 threads (WIP) and 1 as a parent, 1 of 2 work packages (WIP), 1 of 2 issues (OPEN)"
    )
  );

  let quiet = project();
  ok(quiet.path(), &["st", "new", "idle thread"]);
  assert_eq!(
    ok(quiet.path(), &["outs"]),
    "outstanding: 0 of 1 threads (WIP), 0 of 0 work packages (WIP), 0 of 0 issues (OPEN)\n"
  );
}

/// ST0079 AT-02.1, AT-02.2 and AT-02.3 on the fixture vc judged (2026-09-22):
/// a HELD thread between two WIP ones, a WIP package under each, and an open
/// issue. Each package sits directly under its own thread; the held thread
/// comes in as its package's parent with its own status, where
/// `st list --status all` places it rather than after the WIP threads, which
/// is why it is held and in the middle; and the counts line counts it apart.
#[test]
fn a_work_package_is_listed_directly_under_its_own_thread() {
  let dir = project();
  let root = dir.path();
  let [first, held, second] = ["first open thread", "held thread", "second open thread"]
    .map(|title| crate::common::created(&ok(root, &["st", "new", title])));
  let [first_wp, held_wp, second_wp] = [&first, &held, &second].map(|st| {
    ok(root, &["st", "start", st.as_str()]);
    let wp = crate::common::created(&ok(root, &["wp", "new", st.as_str(), "busy package"]));
    ok(root, &["wp", "start", wp.as_str()]);
    wp
  });
  ok(
    root,
    &[
      "st",
      "hold",
      held.as_str(),
      "--reason",
      "waiting on a ruling",
    ],
  );
  let issue = crate::common::created(&ok(root, &["issues", "add", "an open issue"]));

  let table = ok(root, &["outs"]);
  let row =
    |kind: &str, id: &str, status: &str| (kind.to_string(), id.to_string(), status.to_string());
  // **EACH PACKAGE DIRECTLY UNDER ITS OWN THREAD, THE THREADS IN `st list`'s
  // ORDER**, which is the waist's and not the order they were minted in
  // (ST0095 WP-06), so the expected rows are built in it. Both tables show
  // each id by its short form (ST0095 AC-10.3), so the rows are built in it.
  let st_list_all: Vec<String> = first_two_cells(&ok(root, &["st", "list", "--status", "all"]))
    .into_iter()
    .map(|(id, _)| id)
    .collect();
  let mut expected = Vec::new();
  for id in &st_list_all {
    let (status, wp) = [
      (&first, "WIP", &first_wp),
      (&held, "On Hold", &held_wp),
      (&second, "WIP", &second_wp),
    ]
    .into_iter()
    .find(|(st, _, _)| crate::common::shown(st) == *id)
    .map(|(_, status, wp)| (status, wp))
    .expect("st list names only the three threads");
    expected.push(row("ST", id, status));
    expected.push(row("WP", &crate::common::shown(wp), "WIP"));
  }
  expected.push(row("Issue", &crate::common::shown(&issue), "OPEN"));
  assert_eq!(kind_id_status(&table), expected);
  let threads_listed: Vec<String> = first_two_cells(&table)
    .into_iter()
    .filter(|(kind, _)| kind == "ST")
    .map(|(_, id)| id)
    .collect();
  let st_list_all: Vec<String> = first_two_cells(&ok(root, &["st", "list", "--status", "all"]))
    .into_iter()
    .map(|(id, _)| id)
    .collect();
  assert_eq!(
    threads_listed, st_list_all,
    "the held parent sits where `st list` puts it"
  );
  assert_eq!(
    table.lines().last(),
    Some(
      "outstanding: 2 of 3 threads (WIP) and 1 as a parent, 3 of 3 work packages (WIP), 1 of 1 issues (OPEN)"
    )
  );
}

/// ST0079 AT-00.5 (AC-00.5): `intent_outstanding` serves the same rows to an
/// agent, and describes itself as a read.
#[test]
fn outstanding_is_an_mcp_read_serving_the_same_rows() {
  let dir = project();
  let root = dir.path();
  let minted = seed_outstanding(root);

  let (out, frames) = crate::common::mcp_session(
    root,
    None,
    &[
      r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"drive","version":"0"}}}"#,
      r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"intent_outstanding","arguments":{"show":"all"}}}"#,
      r#"{"jsonrpc":"2.0","id":3,"method":"tools/list"}"#,
    ],
  );
  assert!(
    out.status.success(),
    "the MCP session failed: {}",
    String::from_utf8_lossy(&out.stderr)
  );
  let answer = frames
    .iter()
    .find(|f| f["id"] == 2)
    .expect("a response to the call");
  let body: serde_json::Value = serde_json::from_str(
    answer["result"]["content"][0]["text"]
      .as_str()
      .expect("the tool answers text-wrapped JSON"),
  )
  .expect("the rows are JSON");
  let stored: Vec<String> = body["rows"]
    .as_array()
    .expect("a rows array")
    .iter()
    .map(|row| row["id"].as_str().expect("a row's id").to_string())
    .collect();
  // **THE ROWS CARRY EACH ID WHOLE** (ST0095 AC-10.3): an agent is handed the
  // stored id, and only the table prints the shown form.
  let mut carried = stored.clone();
  carried.sort();
  let mut minted_ids = [minted.open, minted.idle, minted.busy, minted.issue];
  minted_ids.sort();
  assert_eq!(
    carried, minted_ids,
    "the MCP rows carry each minted id whole"
  );
  let ids: Vec<String> = stored.iter().map(|id| crate::common::shown(id)).collect();
  let printed: Vec<String> = first_two_cells(&ok(root, &["outs"]))
    .into_iter()
    .map(|(_, id)| id)
    .collect();
  assert_eq!(ids, printed, "the rows the verb prints, in its order");

  let listed = frames
    .iter()
    .find(|f| f["id"] == 3)
    .expect("a response to tools/list");
  let tool = listed["result"]["tools"]
    .as_array()
    .expect("a tools array")
    .iter()
    .find(|t| t["name"] == "intent_outstanding")
    .expect("the tool is listed");
  assert!(
    tool["description"]
      .as_str()
      .unwrap_or_default()
      .contains("`read` -- cannot change durable state"),
    "{tool}"
  );
}

/// The explorer as its loop builds it, with the REAL palette. A bare `App`
/// carries none -- the loop fills it -- so `/outs` against an empty palette
/// would prove only that Enter does nothing.
fn explorer() -> intent_cli::tui::app::App {
  let mut app = intent_cli::tui::app::App::explore();
  app.commands =
    intent_cli::tui::commands::vocabulary(&intent_cli::spine::build(&dispatch::table()));
  app
}

/// Type `line` into the composer and press Enter, as the operator does.
fn enter(app: &mut intent_cli::tui::app::App, line: &str) -> intent_cli::tui::app::Step {
  use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
  for c in line.chars() {
    app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE), &[]);
  }
  app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE), &[])
}

/// The project's facade, opened in this process as the explorer opens it.
fn facade_of(root: &Path) -> intentsvcs::facade::Facade {
  let project = intentsvcs::project::Project::open(root).expect("the project opens");
  let ctx = intentsvcs::facade::FacadeContext::for_tests(
    "test".to_string(),
    String::new(),
    env!("CARGO_PKG_VERSION").to_string(),
  );
  intentsvcs::facade::Facade::open(project, ctx).expect("the facade opens")
}

/// ST0079 AT-01.1 (AC-01.1): in the explorer `/outstanding` and `/outs` each
/// open the outstanding view, and its rows are the rows `intent outs` prints,
/// read from `Facade::outstanding` in the order it returns them, each with its
/// kind leftmost and then ID, Status and Title.
#[test]
fn slash_outs_and_slash_outstanding_open_the_verbs_table_in_the_explorer() {
  use intent_cli::tui::app::Step;
  use intent_cli::tui::nav::View;
  for spelling in ["/outstanding", "/outs"] {
    let mut app = explorer();
    let step = enter(&mut app, spelling);
    assert!(
      matches!(step, Step::Continue),
      "`{spelling}` is a push, not a lend: {step:?}"
    );
    assert_eq!(
      app.stack.current(),
      &View::Outstanding,
      "`{spelling}` did not open the outstanding view"
    );
  }

  let dir = project();
  let root = dir.path();
  seed_outstanding(root);
  let printed = first_two_cells(&ok(root, &["outs"]));
  assert!(
    !printed.is_empty(),
    "the seed left nothing outstanding, so the loop below would assert nothing"
  );
  let facade = facade_of(root);
  let found = facade.outstanding(&intentsvcs::id::IdKind::ALL);
  let view = intent_cli::render::outstanding_view(&facade);
  let table: Vec<_> = view.iter().take_while(|row| !row.is_rule()).collect();
  assert_eq!(
    table.len(),
    printed.len(),
    "one view row per row the verb prints: {view:?}"
  );
  for ((row, (kind, id)), read) in table.iter().zip(&printed).zip(&found.rows) {
    let left: Vec<&str> = row.title.split_whitespace().collect();
    assert_eq!(
      left,
      [kind.as_str(), id.as_str()],
      "the kind leftmost, then the ID, in the verb's order"
    );
    let right = row
      .value
      .split_once("  ")
      .map(|(status, title)| (status.trim(), title.trim()));
    assert_eq!(
      right,
      Some((read.status, read.title.as_str())),
      "then Status and Title, as the facade read them"
    );
  }
}

/// ST0079 AT-01.2 (AC-01.2): the view ends with the counts line `intent outs`
/// prints, and with nothing outstanding that line is the whole view.
#[test]
fn the_outstanding_view_ends_with_the_verbs_counts_and_is_them_alone_when_nothing_is() {
  let counts_of = |root: &Path| -> String {
    ok(root, &["outs"])
      .lines()
      .last()
      .and_then(|line| line.strip_prefix("outstanding: "))
      .expect("the verb ends with its counts line")
      .to_string()
  };

  let dir = project();
  let root = dir.path();
  seed_outstanding(root);
  let view = intent_cli::render::outstanding_view(&facade_of(root));
  let last = view.last().expect("the view is never empty");
  assert_eq!(
    (last.title.as_str(), last.value.clone()),
    ("outstanding", counts_of(root)),
    "the view ends with the verb's counts"
  );

  let quiet = project();
  ok(quiet.path(), &["st", "new", "idle thread"]);
  let alone = intent_cli::render::outstanding_view(&facade_of(quiet.path()));
  assert_eq!(
    alone.len(),
    1,
    "nothing outstanding is the counts line alone, never a table or a rule: {alone:?}"
  );
  assert_eq!(alone[0].value, counts_of(quiet.path()));
}

/// ST0079 AT-01.3 (AC-01.3): Enter on a row of the outstanding view opens the
/// thread, work package or issue it names, at the view its own list opens, and
/// Backspace returns to the table.
#[test]
fn enter_on_an_outstanding_row_opens_what_it_names_and_backspace_returns() {
  use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
  use intent_cli::tui::nav::View;
  let key = |code| KeyEvent::new(code, KeyModifiers::NONE);

  let dir = project();
  let root = dir.path();
  let minted = seed_outstanding(root);
  let rows = intent_cli::render::outstanding_view(&facade_of(root));
  let item = |kind: &str, id: &str| View::Item {
    kind: kind.into(),
    id: id.into(),
  };
  // The thread's own `wps` list names a package by its stored id, the one its
  // address carries, and the child view finds the package by that name
  // (ST0095 WP-04; until then the list named it by its bare number).
  let package = View::Child {
    kind: "thread".into(),
    id: minted.idle.clone(),
    field: "wps".into(),
    item: crate::common::package_of(&minted.busy).stored(),
  };
  for (name, opens) in [
    (minted.open.as_str(), item("thread", minted.open.as_str())),
    (minted.busy.as_str(), package),
    (minted.issue.as_str(), item("issue", minted.issue.as_str())),
  ] {
    let at = rows
      .iter()
      .position(|row| row.name == crate::common::shown(name))
      .unwrap_or_else(|| panic!("the view has no `{name}` row: {rows:?}"));
    let mut app = explorer();
    enter(&mut app, "/outs");
    intent_cli::tui::run::arrive(&mut app, &rows, None, None);
    for _ in 0..at {
      app.on_key(key(KeyCode::Down), &rows);
    }
    app.on_key(key(KeyCode::Enter), &rows);
    assert_eq!(
      app.stack.current(),
      &opens,
      "Enter on `{name}` did not open it"
    );
    app.on_key(key(KeyCode::Backspace), &[]);
    assert_eq!(
      app.stack.current(),
      &View::Outstanding,
      "Backspace from `{name}` did not return to the table"
    );
  }
}

/// ST0079 AT-01.4 (AC-01.4): an argument after the command is refused on the
/// info row, and nothing runs.
#[test]
fn an_argument_after_slash_outs_is_refused_on_the_info_row_and_nothing_runs() {
  use intent_cli::tui::app::Step;
  let mut app = explorer();
  let before = app.stack.current().clone();
  let step = enter(&mut app, "/outs wp");
  assert!(matches!(step, Step::Continue), "nothing runs: {step:?}");
  assert_eq!(
    app.stack.current(),
    &before,
    "the refused command moved the view"
  );
  assert!(
    app.notice.contains("takes no argument"),
    "the refusal is on the info row: {:?}",
    app.notice
  );
}
