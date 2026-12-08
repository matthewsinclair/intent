//! Issue `0496`: a root file canon writes -- `CLAUDE.md` the worked instance --
//! could be behind the templates the running Intent reads, and `doctor` said
//! nothing. Driven 2026-09-21 on the 46131238e pair: a line appended to
//! `CLAUDE.md` after `claude upgrade --apply` left `doctor` at `0 finding(s)`
//! while the dry `claude upgrade` listed the file as one it would write.
//!
//! **THE INSTALL ROOT, AND WHERE A FIXTURE DIFFERS FROM A PROJECT.** `doctor`
//! resolves the templates from the running binary's own path. Under `cargo
//! test` that binary is this suite, and with the in-tree target the build
//! rules require, the first ancestor carrying `lib/templates` is this
//! repository -- the root [`testkit::repo_root`] hands every canon test. The
//! `doctor` helper pins that before every call, so a target moved out of the
//! tree fails here by name rather than comparing against templates nobody
//! chose, and a quiet answer always means the comparison ran.
//!
//! The fixture is not a git repository, so neither side sees a hook: the arm
//! compares the root files and the settings, and the hooks' half is
//! `canon::apply`'s own, already held by its tests.
//!
//! One fixture, three states: quiet after `--apply`; reported once a file
//! moves off its template, with the verdict and the exit code unchanged; quiet
//! again after `--apply`.
//!
//! Issue `0706`: each file's line says what the upgrade replaces in it and
//! what it keeps, and a `.claude/settings.json` whose only difference is the
//! project's own entries is not behind, because the merge keeps them.
//!
//! ST4ef9a52 WP c8587bcd: `.mcp.json` is not reported behind its template. A
//! project that `claude upgrade --apply` wired, and that declares no `intent`
//! server in that file, gets one `mcp-server-undeclared` finding instead,
//! which tells it how to add the server. A project that declined the wiring,
//! or declares an `intent` server of its own, gets none.

use crate::common::{Fixture, ctx};
use intentsvcs::canon;
use intentsvcs::doctor::{Report, Scope, diagnose};
use intentsvcs::finding::{Finding, FindingClass};

fn apply(fx: &Fixture) {
  apply_with(fx, canon::Options::default());
}

fn apply_with(fx: &Fixture, opts: canon::Options) {
  canon::apply(
    fx.root(),
    &testkit::repo_root(),
    fx.project().config(),
    &ctx(),
    None,
    opts,
    None,
  )
  .expect("canon apply");
}

/// doctor on `fx`, after proving it compares against this repository's
/// templates, so a quiet answer is "nothing behind" and never "never looked".
fn doctor(fx: &Fixture) -> Report {
  let canonical = |p: std::path::PathBuf| std::fs::canonicalize(&p).unwrap_or(p);
  assert_eq!(
    canonical(intentsvcs::install::home().expect("an install root above the test binary")),
    canonical(testkit::repo_root()),
    "doctor's install root under cargo test is not the repository the fixture is applied from -- is CARGO_TARGET_DIR outside the tree?"
  );
  diagnose(&fx.project(), &ctx(), None, Scope::All)
}

fn behind(report: &Report) -> Vec<&Finding> {
  report
    .findings
    .iter()
    .filter(|f| f.class == FindingClass::RootFileBehind)
    .collect()
}

fn append(fx: &Fixture, rel: &str, text: &str) {
  let path = fx.root().join(rel);
  let mut body = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {rel}: {e}"));
  body.push_str(text);
  std::fs::write(&path, body).unwrap_or_else(|e| panic!("write {rel}: {e}"));
}

const SETTINGS: &str = ".claude/settings.json";

/// Rewrite the fixture's settings file through `edit`, as compact JSON on one
/// line: a layout of its own, which is not what the template or the merge
/// writes. Returns the bytes written.
fn edit_settings(fx: &Fixture, edit: impl FnOnce(&mut serde_json::Value)) -> String {
  let path = fx.root().join(SETTINGS);
  let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {SETTINGS}: {e}"));
  let mut doc: serde_json::Value = serde_json::from_str(&text).expect("the settings parse");
  edit(&mut doc);
  let body = format!("{doc}\n");
  std::fs::write(&path, &body).unwrap_or_else(|e| panic!("write {SETTINGS}: {e}"));
  body
}

#[test]
fn a_root_file_off_its_template_is_reported_uncounted_until_an_apply_lands_it() {
  let fx = Fixture::new();
  apply(&fx);
  let quiet = doctor(&fx);
  assert!(
    behind(&quiet).is_empty(),
    "negative control: every root file was just written from its template: {:?}",
    behind(&quiet)
  );

  append(&fx, "CLAUDE.md", "\na line the template does not carry\n");
  // One of Intent's own hook entries as an older template wrote it.
  edit_settings(&fx, |doc| {
    doc["hooks"]["SessionStart"][0]["hooks"][0]["timeout"] = serde_json::Value::from(5_u64);
  });
  let stale = doctor(&fx);
  let found = behind(&stale);
  let mut files: Vec<&str> = found.iter().map(|f| f.file.as_str()).collect();
  files.sort_unstable();
  assert_eq!(
    files,
    [SETTINGS, "CLAUDE.md"],
    "each file off its template is named, project-relative, and nothing else: {found:?}"
  );
  let detail = |file: &str| {
    found
      .iter()
      .find(|f| f.file == file)
      .map(|f| f.detail.as_str())
      .unwrap_or_default()
  };
  assert!(
    detail("CLAUDE.md").contains("`intent claude upgrade --apply --skip-settings`"),
    "CLAUDE.md names the door the project's own CLAUDE.md prescribes: {}",
    detail("CLAUDE.md")
  );
  let settings = detail(SETTINGS);
  assert!(
    settings.contains("`intent claude upgrade --apply`") && !settings.contains("--skip-settings"),
    "settings.json names the door that rewrites it, which --skip-settings is not: {settings}"
  );
  assert!(
    settings.ends_with(canon::Keeps::OwnEntries.clause()) && !settings.contains("overwritten"),
    "settings.json's line says the upgrade keeps the project's own entries, never that a hand edit is lost (issue 0706): {settings}"
  );
  assert!(
    detail("CLAUDE.md").ends_with(canon::Keeps::ProjectBlock.clause()),
    "CLAUDE.md's line says its project block is carried across: {}",
    detail("CLAUDE.md")
  );
  // 3.5.5 item 4: two `intent`s read two template sets, so the line and its
  // remedy name the binary that compared, by path and version.
  let binary = format!(
    "{} (Intent {})",
    std::env::current_exe()
      .expect("this test's own path")
      .display(),
    intentsvcs::VERSION
  );
  for f in &found {
    assert!(
      f.detail.contains(&binary) && f.remedy().contains(&binary),
      "{}'s line and remedy name the binary that compared, {binary}: {} / {}",
      f.file,
      f.detail,
      f.remedy()
    );
  }
  assert_eq!(
    (stale.actionable(), stale.exit_code()),
    (quiet.actionable(), quiet.exit_code()),
    "the advisory moves neither the verdict nor the exit code"
  );
  assert!(
    FindingClass::RootFileBehind.is_shown_by_default(),
    "shown without --verbose: a doctor reading 0 while CLAUDE.md is behind is the defect"
  );

  apply(&fx);
  let landed = doctor(&fx);
  assert!(
    behind(&landed).is_empty(),
    "negative control: quiet once an apply lands the templates: {:?}",
    behind(&landed)
  );
}

/// Issue `0706`, as measured on brew 3.4.0: three deny rules of the project's
/// own, after Intent's two and in a layout of the project's, put the advisory
/// on every run, though the upgrade keeps them. The merge would only reorder
/// the file, so doctor is quiet and `--apply` leaves the file byte for byte.
#[test]
fn a_settings_file_differing_only_by_the_projects_own_rules_is_not_behind() {
  let fx = Fixture::new();
  apply(&fx);
  let own = ["Bash(rm -rf:*)", "Read(./.env)", "WebFetch"];
  let ours = edit_settings(&fx, |doc| {
    let deny = doc["permissions"]["deny"]
      .as_array_mut()
      .expect("the template carries deny rules");
    deny.extend(own.map(serde_json::Value::from));
  });

  let report = doctor(&fx);
  assert!(
    behind(&report).is_empty(),
    "the project's own rules are not Intent's to report: {:?}",
    behind(&report)
  );
  apply(&fx);
  assert_eq!(
    std::fs::read_to_string(fx.root().join(SETTINGS)).expect("read the settings"),
    ours,
    "`--apply` rewrote a file whose entries it had nothing to change in"
  );
}

const MCP: &str = ".mcp.json";

/// A `.mcp.json` that names other servers only.
const OTHER_SERVERS: &str =
  r#"{ "mcpServers": { "not-intent": { "command": "something-else" } } }"#;

/// The one `mcp-server-undeclared` finding in `report`, after it proves that
/// there is one only, that it names `.mcp.json`, and that no `root-file-behind`
/// finding names that file too.
fn undeclared(report: &Report) -> &Finding {
  let found: Vec<&Finding> = report
    .findings
    .iter()
    .filter(|f| f.class == FindingClass::McpServerUndeclared)
    .collect();
  let finding = match found.as_slice() {
    [finding] => *finding,
    other => panic!("one fact, one finding: {other:?}"),
  };
  assert_eq!(finding.file, MCP, "the finding names another file");
  assert!(
    behind(report).iter().all(|f| f.file != MCP),
    "`.mcp.json` is also reported behind its template, which is one fact under two classes: {:?}",
    behind(report)
  );
  finding
}

fn none_undeclared(report: &Report) -> bool {
  report
    .findings
    .iter()
    .all(|f| f.class != FindingClass::McpServerUndeclared)
}

// ST4ef9a52 AT-c8587bcd.1: a wired project whose .mcp.json is absent, names other servers only
// or does not parse gets one mcp-server-undeclared finding, shown and not counted, with a remedy.
#[test]
fn a_wired_project_that_declares_no_intent_server_is_told_how_to_add_it() {
  let fx = Fixture::new();
  apply(&fx);
  let quiet = doctor(&fx);
  assert!(
    none_undeclared(&quiet),
    "negative control: the apply wired the project and declared the server: {:?}",
    quiet.findings
  );
  let path = fx.root().join(MCP);

  std::fs::remove_file(&path).expect("remove .mcp.json");
  let absent = doctor(&fx);
  let finding = undeclared(&absent);
  assert!(
    finding.class.is_shown_by_default(),
    "a finding that only --verbose shows cannot tell the project how to add the server"
  );
  assert_eq!(
    finding.remedy(),
    FindingClass::McpServerUndeclared.remedy(),
    "an absent file's remedy is the class's own, which names the upgrade"
  );
  assert_eq!(
    (absent.actionable(), absent.exit_code()),
    (quiet.actionable(), quiet.exit_code()),
    "the finding moves neither the verdict nor the exit code"
  );
  apply(&fx);
  assert!(
    none_undeclared(&doctor(&fx)),
    "the upgrade that the remedy names did not seed the server"
  );

  std::fs::write(&path, OTHER_SERVERS).expect("plant other servers");
  assert_eq!(
    undeclared(&doctor(&fx)).remedy(),
    FindingClass::McpServerUndeclared.remedy(),
    "a file with other servers only is told to run the upgrade"
  );
  apply(&fx);
  assert!(
    none_undeclared(&doctor(&fx)),
    "the upgrade that the remedy names did not add the server"
  );

  std::fs::write(&path, "{ \"mcpServers\": {\n").expect("plant a file that does not parse");
  assert_eq!(
    undeclared(&doctor(&fx)).remedy(),
    canon::MCP_FAULT_REMEDY,
    "a file that does not parse is told to fix the JSON first, in the words of the upgrade's held line"
  );
}

// ST4ef9a52 AT-c8587bcd.2: a project that declined with --skip-settings, or that declares its
// own `intent` server, gets no finding.
#[test]
fn a_project_that_declined_or_declares_the_server_is_not_told() {
  // Declined: settings of the project's own, which carry no hook door, an
  // upgrade with --skip-settings, and a file with other servers only.
  let declined = Fixture::new();
  let settings = declined.root().join(SETTINGS);
  std::fs::create_dir_all(settings.parent().expect("settings has a parent"))
    .expect("mkdir .claude");
  std::fs::write(
    &settings,
    r#"{ "permissions": { "allow": ["Bash(ls:*)"] } }"#,
  )
  .expect("plant the project's own settings");
  apply_with(
    &declined,
    canon::Options {
      skip_settings: true,
      ..canon::Options::default()
    },
  );
  std::fs::write(declined.root().join(MCP), OTHER_SERVERS).expect("plant other servers");
  let report = doctor(&declined);
  assert!(
    none_undeclared(&report),
    "a project that declined the wiring was told to add the server: {:?}",
    report.findings
  );
  assert!(
    behind(&report).iter().all(|f| f.file != MCP),
    "a project that declined the wiring was told that `.mcp.json` is behind: {:?}",
    behind(&report)
  );

  // Declares its own: an `intent` server with a command of the project's own.
  let own = Fixture::new();
  apply(&own);
  std::fs::write(
    own.root().join(MCP),
    r#"{ "mcpServers": { "intent": { "command": "/opt/intent/bin/intent", "args": ["mcp"] } } }"#,
  )
  .expect("plant the project's own intent server");
  let report = doctor(&own);
  assert!(
    none_undeclared(&report),
    "a project that declares its own `intent` server was told to add one: {:?}",
    report.findings
  );
}
