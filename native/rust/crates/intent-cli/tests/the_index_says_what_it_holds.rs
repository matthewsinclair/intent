//! **AT-19.6 / AC-19.6: `intent index status` and `intent index rebuild` exist,
//! report what the index holds, and are registered and exposed like every
//! verb.**
//!
//! **THE SKIPPED PATHS ARE THE PROPERTY UNDER TEST, NOT THE COUNTS.** AC-18.2
//! says nothing is skipped silently, and `3 skipped` is silence with a number on
//! it: the operator looking for one file still cannot tell whether it is among
//! them. So the arm below plants a file that WILL be skipped and asserts its
//! path is on the surface.

use std::path::Path;

fn run(args: &[&str], cwd: &Path) -> (String, String, i32) {
  let out = crate::common::intent()
    .args(args)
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

fn estate() -> tempfile::TempDir {
  let dir = tempfile::tempdir().expect("tempdir");
  let (_, err, code) = run(&["init", "index-status-fixture"], dir.path());
  assert_eq!(code, 0, "fixture init failed: {err}");
  dir
}

/// ST4ef9a52 AT-1e95293d.2: an index that has never read the tree shows
/// `built: no` and names `intent index rebuild`.
///
/// AC-19.6's first half: **both verbs answer, and an index that holds nothing
/// says so rather than printing an empty screen.**
#[test]
fn a_status_before_a_rebuild_says_the_index_holds_nothing() {
  let dir = estate();
  let root = dir.path();

  let (out, err, code) = run(&["index", "status"], root);
  assert_eq!(code, 0, "status failed: {err}");
  assert!(
    out.lines().any(|line| line == "built: no"),
    "an index that has never read the tree says so: {out:?}"
  );
  assert!(
    err.contains("intent index rebuild"),
    "an unbuilt index names the verb that builds it, on stderr: {err:?}"
  );
  assert!(
    !out.contains("prose") && !out.contains("code"),
    "no file on disk is held yet, so no disk corpus has a row; canon's row \
     counts the store's own prose (issue I7f81d52): {out:?}"
  );

  let (rebuilt, err, code) = run(&["index", "rebuild"], root);
  assert_eq!(code, 0, "rebuild failed: {err}");
  assert!(
    rebuilt.contains("prose"),
    "a fresh Intent project carries prose, so the rebuild holds some: {rebuilt:?}"
  );

  // **THE TWO VERBS AGREE, WHICH IS THE WHOLE REASON `status` DOES NOT WALK.**
  // A status that surveyed the tree could differ from the rebuild that wrote
  // the rows, and an operator comparing them is how a stale index is noticed.
  let (after, err, code) = run(&["index", "status"], root);
  assert_eq!(code, 0, "status after rebuild failed: {err}");
  assert_eq!(
    after, rebuilt,
    "status reads the rows the rebuild wrote, so the two renderings agree"
  );
}

/// AC-19.6 with AC-18.2: **a skipped path is named, never counted away.**
#[test]
fn a_skipped_file_is_named_on_the_surface() {
  let dir = estate();
  let root = dir.path();
  std::fs::write(root.join("logo.png"), [0u8, 1, 2, 0, 255]).expect("plant a binary file");

  let (out, err, code) = run(&["index", "rebuild"], root);
  assert_eq!(code, 0, "rebuild failed: {err}");
  assert!(
    out.contains("logo.png"),
    "the skipped PATH is the answer, not its count: {out:?}"
  );

  // Every reason is named even with nothing under it, so an operator can tell
  // "no symlinks were skipped" from "this build does not look for symlinks".
  for reason in intentsvcs::index::status::REASONS {
    assert!(
      out.contains(reason.as_str()),
      "`{}` is not named in the report: {out:?}",
      reason.as_str()
    );
  }
}

/// Issue 0430: **a skip by policy is counted and leaves the answer whole; a
/// skip that hid text makes it partial.** A binary file holds nothing a text
/// query could match, so an answer that reported it as incomplete sent every
/// whole-tree query to grep. An unreadable file is the control: its text is
/// unread, and the answer must still say so. Issue Ia8b69ff: the answer has an
/// entry for each reason, and only a gap names its files.
#[test]
fn a_binary_skip_is_listed_and_an_unreadable_one_makes_the_answer_partial() {
  use std::os::unix::fs::PermissionsExt;
  let dir = estate();
  let root = dir.path();
  std::fs::write(root.join("logo.png"), [0u8, 1, 2, 0, 255]).expect("plant a binary file");
  let (_, err, code) = run(&["index", "rebuild"], root);
  assert_eq!(code, 0, "rebuild failed: {err}");

  let freshness = |root: &Path| -> (serde_json::Value, String) {
    let (out, err, code) = run(&["search", "quokka", "--json"], root);
    assert_eq!(code, 0, "search failed: {err}");
    let answer: serde_json::Value = serde_json::from_str(&out).expect("the envelope is JSON");
    let (_, terminal_err, code) = run(&["search", "quokka"], root);
    assert_eq!(code, 0, "terminal search failed: {terminal_err}");
    (answer["index"].clone(), terminal_err)
  };
  let entry = |index: &serde_json::Value, reason: &str| -> serde_json::Value {
    index["skipped"]
      .as_array()
      .expect("skipped is a list")
      .iter()
      .find(|skip| skip["reason"] == reason)
      .cloned()
      .unwrap_or_else(|| panic!("no `{reason}` entry: {index}"))
  };

  let (index, terminal_err) = freshness(root);
  let binary = entry(&index, "binary");
  assert!(
    binary["paths"] == serde_json::json!([]) && binary["paths_total"].as_u64() > Some(0),
    "the binary is counted, and names no path: {index}"
  );
  assert_eq!(
    index["complete"], true,
    "a binary skip leaves the answer whole: {index}"
  );
  assert!(
    !terminal_err.contains("logo.png"),
    "the terminal does not call a whole answer partial: {terminal_err:?}"
  );

  let secret = root.join("secret.txt");
  std::fs::write(&secret, "a quokka nobody can read\n").expect("plant a text file");
  std::fs::set_permissions(&secret, std::fs::Permissions::from_mode(0o000)).expect("chmod 000");
  let (_, err, code) = run(&["index", "rebuild"], root);
  assert_eq!(code, 0, "rebuild failed: {err}");

  let (index, terminal_err) = freshness(root);
  assert_eq!(
    entry(&index, "unreadable")["paths"],
    serde_json::json!(["secret.txt"]),
    "the control needs the file skipped as unreadable, and named: {index}"
  );
  assert_eq!(
    index["complete"], false,
    "unread text makes the answer partial: {index}"
  );
  assert!(
    terminal_err.contains("secret.txt") && !terminal_err.contains("logo.png"),
    "the terminal names the gap and not the policy skip: {terminal_err:?}"
  );
}

/// AC-19.6's second half: **registered and exposed like every verb** -- and the
/// register's own decision about the WRITE half is observable, not just written
/// down: `index status` is a tool, `index rebuild` is withheld.
#[test]
fn the_read_half_is_a_tool_and_the_write_half_is_withheld() {
  let dir = estate();
  let (out, frames) = crate::common::mcp_session(
    dir.path(),
    None,
    &[
      r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"drive","version":"0"}}}"#,
      r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#,
      r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"intent_index_status","arguments":{}}}"#,
    ],
  );
  assert!(
    out.status.success(),
    "the MCP session failed: {}",
    String::from_utf8_lossy(&out.stderr)
  );
  let names: Vec<String> = frames
    .iter()
    .find(|f| f["id"] == 2)
    .expect("a response to tools/list")["result"]["tools"]
    .as_array()
    .expect("a tool list")
    .iter()
    .filter_map(|t| t["name"].as_str().map(str::to_string))
    .collect();
  assert!(
    names.contains(&"intent_index_status".to_string()),
    "the read is exposed: {names:?}"
  );
  assert!(
    !names.contains(&"intent_index_rebuild".to_string()),
    "the write is withheld, and the register carries the reason: {names:?}"
  );
  assert!(
    !names.contains(&"intent_index_resolve".to_string()),
    "level 3 runs the project's own code, so it is withheld too (ST0076 vc decision 25 (1)): {names:?}"
  );

  let answered = frames
    .iter()
    .find(|f| f["id"] == 3)
    .expect("a response to the call");
  let text = answered["result"]["content"][0]["text"]
    .as_str()
    .expect("the tool answers text-wrapped JSON");
  let summary: serde_json::Value = serde_json::from_str(text).expect("the summary is JSON");
  assert!(
    summary["skipped"].is_object() && summary["empty"].is_boolean(),
    "the tool answers the same summary the terminal renders, skipped paths included: {summary}"
  );
}

/// ST4ef9a52 AT-1e95293d.1: **`intent index status` lists each held file that
/// the index did not parse, under its language and reason with a count, and
/// `intent_index_status` answers the same.** The planted script is held with a
/// source language, and the index names no symbols in it.
#[test]
fn status_lists_each_file_the_index_did_not_parse_and_the_tool_answers_the_same() {
  let dir = estate();
  let root = dir.path();
  std::fs::write(root.join("deploy.sh"), "#!/bin/sh\necho deploy\n").expect("plant a script");
  let (_, err, code) = run(&["index", "rebuild"], root);
  assert_eq!(code, 0, "rebuild failed: {err}");

  // The reason comes from the rule the index applies, for this build and this
  // project's declaration, so the test names no reason by hand.
  let (declared, err, code) = run(&["lang", "declared"], root);
  assert_eq!(code, 0, "lang declared failed: {err}");
  let shell_declared = declared.lines().any(|lang| lang == "shell");
  let reason = intentsvcs::index::symbols::blind_to("shell", shell_declared)
    .expect("this build or this fixture leaves shell unparsed, which is the case under test");

  // `--all`, so the list under the line is every file it counts (issue
  // Ia8b69ff).
  let (out, err, code) = run(&["index", "status", "--all"], root);
  assert_eq!(code, 0, "status failed: {err}");
  let head = format!("unindexed: shell {reason}  ");
  let mut lines = out.lines();
  let count: usize = lines
    .by_ref()
    .find_map(|line| line.strip_prefix(head.as_str()))
    .unwrap_or_else(|| panic!("no `{head}` line: {out}"))
    .parse()
    .expect("the line ends in its count");
  let listed: Vec<&str> = lines
    .take_while(|line| line.starts_with("  "))
    .map(str::trim)
    .collect();
  assert_eq!(
    listed.len(),
    count,
    "the count is the number of paths under it: {out}"
  );
  assert!(
    listed.contains(&"deploy.sh"),
    "the script is listed under its language and reason: {out}"
  );

  let (json, err, code) = run(&["index", "status", "--json"], root);
  assert_eq!(code, 0, "status --json failed: {err}");
  let json: serde_json::Value = serde_json::from_str(&json).expect("the report is JSON");
  assert_eq!(
    json["unindexed"]["shell"][reason]["paths_total"],
    serde_json::json!(count),
    "the JSON counts the same files: {json}"
  );

  let (_, frames) = crate::common::mcp_session(
    root,
    None,
    &[
      r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"drive","version":"0"}}}"#,
      r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"intent_index_status","arguments":{}}}"#,
    ],
  );
  let text = frames
    .iter()
    .find(|frame| frame["id"] == 2)
    .and_then(|frame| frame["result"]["content"][0]["text"].as_str())
    .expect("the tool answers text-wrapped JSON");
  let tool: serde_json::Value = serde_json::from_str(text).expect("the tool's answer is JSON");
  assert_eq!(
    tool["unindexed"], json["unindexed"],
    "the tool lists the same files as the terminal"
  );
  assert_eq!(
    tool["built"], json["built"],
    "the tool says whether the index read the tree, as the terminal does"
  );
}

/// Issue Ia8b69ff: **each list names its first paths and counts them all**,
/// and `--all` and `--path` reach the terminal and the tool alike. A project
/// with thousands of images gave a report that no agent could read in one
/// call.
#[test]
fn each_list_names_its_first_paths_and_all_and_path_reach_both_faces() {
  use intentsvcs::index::status::PATHS_NAMED;
  let dir = estate();
  let root = dir.path();
  std::fs::create_dir_all(root.join("site")).expect("make site/");
  let planted: Vec<String> = (0..=PATHS_NAMED)
    .map(|n| format!("site/img{n:03}.png"))
    .collect();
  for path in &planted {
    std::fs::write(root.join(path), [0u8, 1, 2, 0, 255]).expect("plant a binary file");
  }
  let (_, err, code) = run(&["index", "rebuild"], root);
  assert_eq!(code, 0, "rebuild failed: {err}");

  // The terminal names the first paths under the glob, and counts the rest.
  let (out, err, code) = run(&["index", "status", "--path", "site/**"], root);
  assert_eq!(code, 0, "status failed: {err}");
  let more = planted.len() - PATHS_NAMED;
  assert!(
    out.contains(&format!("skipped: binary  {}\n", planted.len()))
      && out.contains(&format!("  {}\n", planted[PATHS_NAMED - 1]))
      && !out.contains(&planted[PATHS_NAMED])
      && out.contains(&format!(
        "  and {more} more: intent index status --all lists them all"
      )),
    "the first paths, then a line that counts the rest: {out}"
  );
  let (all, err, code) = run(&["index", "status", "--path", "site/**", "--all"], root);
  assert_eq!(code, 0, "status --all failed: {err}");
  assert!(
    all.contains(&planted[PATHS_NAMED]) && !all.contains("lists them all"),
    "`--all` names every path: {all}"
  );

  // The JSON gives the same lists, and the tool takes `path` and `all` as the
  // terminal takes its flags.
  let (json, err, code) = run(&["index", "status", "--json", "--path", "site/**"], root);
  assert_eq!(code, 0, "status --json failed: {err}");
  let json: serde_json::Value = serde_json::from_str(&json).expect("the report is JSON");
  assert_eq!(
    json["skipped"]["binary"],
    serde_json::json!({"paths": planted[..PATHS_NAMED].to_vec(), "paths_total": planted.len()}),
    "{json}"
  );
  let (every, err, code) = run(
    &["index", "status", "--json", "--path", "site/**", "--all"],
    root,
  );
  assert_eq!(code, 0, "status --json --all failed: {err}");
  let every: serde_json::Value = serde_json::from_str(&every).expect("the report is JSON");
  let (_, frames) = crate::common::mcp_session(
    root,
    None,
    &[
      r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"drive","version":"0"}}}"#,
      r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"intent_index_status","arguments":{"path":"site/**","all":true}}}"#,
    ],
  );
  let text = frames
    .iter()
    .find(|frame| frame["id"] == 2)
    .and_then(|frame| frame["result"]["content"][0]["text"].as_str())
    .expect("the tool answers text-wrapped JSON");
  let tool: serde_json::Value = serde_json::from_str(text).expect("the tool's answer is JSON");
  assert_eq!(
    tool["skipped"], every["skipped"],
    "the tool names what the terminal names"
  );
  assert_eq!(
    every["skipped"]["binary"]["paths"],
    serde_json::json!(planted),
    "{every}"
  );
}
