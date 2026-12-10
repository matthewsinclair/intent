//! **AT-19.2 / AC-19.2: `--json` and the MCP search tool are two renderings of
//! ONE envelope, from one facade call.**
//!
//! The two faces are where a result shape goes to drift: they are written on
//! different days, read by different callers, and only one of them is ever read
//! by eye. `--sql` established the discipline in WP-17 (AT-17.2) and this is
//! the same assertion for the text door, which is the one an agent reaches for
//! first.
//!
//! **IT COMPARES THE WHOLE VALUE, NOT A FIELD.** Picking fields would pass for
//! any pair of shapes that happen to agree on the fields the test remembered to
//! name, and the thing being defended is that no second assembly exists at all.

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

/// A thread carrying two attachments that both name one word, so the answer has
/// more than one hit and a cap has something to cap.
fn estate() -> tempfile::TempDir {
  let dir = tempfile::tempdir().expect("tempdir");
  let root = dir.path();
  let (_, err, code) = run(&["init", "search-envelope-fixture"], root);
  assert_eq!(code, 0, "fixture init failed: {err}");
  let (out, err, code) = run(&["st", "new", "The indexed thread"], root);
  assert_eq!(code, 0, "fixture st new failed: {err}");
  let st = crate::common::created(&out);
  for (name, body) in [
    ("one.md", "# One\n\nA quokka lives in this section.\n"),
    ("two.md", "# Two\n\nA quokka, and a second quokka.\n"),
  ] {
    let source = root.join(name);
    std::fs::write(&source, body).expect("write the attachment source");
    let (_, err, code) = run(
      &[
        "st",
        "attach",
        st.as_str(),
        name,
        "--from",
        source.to_str().expect("utf8 path"),
      ],
      root,
    );
    assert_eq!(code, 0, "fixture attach failed: {err}");
  }
  dir
}

#[test]
fn the_mcp_tool_and_json_answer_the_same_envelope() {
  let dir = estate();
  let root = dir.path();

  let (out, err, code) = run(&["search", "quokka", "--json"], root);
  assert_eq!(code, 0, "the CLI search failed: {err}");
  let from_cli: serde_json::Value = serde_json::from_str(&out).expect("the envelope is JSON");
  assert!(
    !from_cli["groups"][0]["hits"]
      .as_array()
      .expect("the lexical group is an array")
      .is_empty(),
    "the fixture must produce hits, or this test compares two empty answers: {from_cli}"
  );

  let (out, frames) = crate::common::mcp_session(
    root,
    None,
    &[
      r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"drive","version":"0"}}}"#,
      r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"intent_search","arguments":{"query":"quokka"}}}"#,
    ],
  );
  assert!(
    out.status.success(),
    "the MCP session failed: {}",
    String::from_utf8_lossy(&out.stderr)
  );
  let answer = frames
    .iter()
    .find(|frame| frame["id"] == 2)
    .expect("a response to the call");
  let text = answer["result"]["content"][0]["text"]
    .as_str()
    .expect("the tool answers text-wrapped JSON");
  // **THE TOOL'S SKIN IS COMPACT JSON** (Ie844c4a). An agent pays for every
  // indent and line break, and the pretty skin made a large outline too big to
  // show in one tool result. The value is still `--json`'s, as below.
  assert!(
    !text.contains('\n'),
    "the tool's text is pretty-printed, so an agent pays for its layout: {text}"
  );
  let mut from_mcp: serde_json::Value =
    serde_json::from_str(text).expect("the tool's envelope is JSON");

  // Each face reconciles before it answers (issue 0372), and each reconcile
  // stamps the index (issue 0369), so the two envelopes carry two stamps. The
  // stamp is when the index was reconciled, not part of the answer's shape.
  let mut from_cli = from_cli;
  for envelope in [&mut from_cli, &mut from_mcp] {
    assert!(
      envelope["index"]["reconciled_at"].is_string(),
      "each face's envelope carries its reconcile stamp: {envelope}"
    );
    envelope["index"]
      .as_object_mut()
      .expect("the freshness block is an object")
      .remove("reconciled_at");
  }

  assert_eq!(
    from_cli, from_mcp,
    "the two faces answer differently for one query"
  );
}

/// The other half of AC-19.2: **`--json` is terminal-channel and is NOT a tool
/// parameter.** It selects a rendering, and the tool has only one rendering to
/// select, so exposing it would publish a parameter that cannot change the
/// answer.
#[test]
fn the_rendering_flag_is_not_published_as_a_tool_parameter() {
  let dir = estate();
  let (out, frames) = crate::common::mcp_session(
    dir.path(),
    None,
    &[
      r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"drive","version":"0"}}}"#,
      r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#,
    ],
  );
  assert!(
    out.status.success(),
    "the MCP session failed: {}",
    String::from_utf8_lossy(&out.stderr)
  );
  let tools = frames
    .iter()
    .find(|frame| frame["id"] == 2)
    .expect("a response to tools/list")["result"]["tools"]
    .as_array()
    .expect("a tool list")
    .clone();
  let search = tools
    .iter()
    .find(|tool| tool["name"] == "intent_search")
    .expect("the search tool is published");
  let properties = search["inputSchema"]["properties"]
    .as_object()
    .expect("the tool declares parameters");
  assert!(
    properties.contains_key("query"),
    "the text door is the tool's first parameter: {properties:?}"
  );
  for filter in ["kind", "path", "limit"] {
    assert!(
      properties.contains_key(filter),
      "`{filter}` is part of the question and belongs on the tool: {properties:?}"
    );
  }
  assert!(
    !properties.contains_key("json"),
    "`--json` selects a terminal rendering and must not reach the tool: {properties:?}"
  );
}

/// Issue 0428: **a filter the schema publishes as a string is honoured when
/// the tool is sent a string.** The fixture's hits are all attachments, so
/// `kind=wp` must answer what the CLI's `--kind wp` answers (no hits), where a
/// dropped filter answers the attachments. A value of any other type is
/// refused by name rather than ignored.
#[test]
fn a_string_filter_is_honoured_and_a_wrong_type_is_refused() {
  let dir = estate();
  let root = dir.path();

  let (out, err, code) = run(&["search", "quokka", "--kind", "wp", "--json"], root);
  assert_eq!(code, 0, "the CLI search failed: {err}");
  let mut from_cli: serde_json::Value = serde_json::from_str(&out).expect("the envelope is JSON");
  from_cli["index"]
    .as_object_mut()
    .expect("the freshness block is an object")
    .remove("reconciled_at");

  let (out, frames) = crate::common::mcp_session(
    root,
    None,
    &[
      r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"drive","version":"0"}}}"#,
      r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"intent_search","arguments":{"query":"quokka"}}}"#,
      r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"intent_search","arguments":{"query":"quokka","kind":"wp"}}}"#,
      r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"intent_search","arguments":{"query":"quokka","kind":7}}}"#,
    ],
  );
  assert!(
    out.status.success(),
    "the MCP session failed: {}",
    String::from_utf8_lossy(&out.stderr)
  );
  let answer = |id: i64| {
    frames
      .iter()
      .find(|frame| frame["id"] == id)
      .unwrap_or_else(|| panic!("a response to call {id}"))["result"]
      .clone()
  };
  let envelope = |id: i64| -> serde_json::Value {
    let result = answer(id);
    let text = result["content"][0]["text"]
      .as_str()
      .expect("the tool answers text-wrapped JSON");
    let mut value: serde_json::Value = serde_json::from_str(text).expect("the envelope is JSON");
    value["index"]
      .as_object_mut()
      .expect("the freshness block is an object")
      .remove("reconciled_at");
    value
  };

  let unfiltered = envelope(2);
  assert!(
    unfiltered["matched"].as_u64().unwrap_or(0) > 0,
    "the control: without the filter the fixture has hits, or a dropped filter would pass: {unfiltered}"
  );
  assert_eq!(
    envelope(3),
    from_cli,
    "a string `kind` answers what the CLI's `--kind` answers"
  );

  let refused = answer(4);
  assert_eq!(
    refused["isError"], true,
    "a wrong type is refused: {refused}"
  );
  let text = refused["content"][0]["text"].as_str().unwrap_or_default();
  assert!(
    text.contains("`kind` must be a string or a list of strings"),
    "the refusal names the parameter and the types it takes: {text}"
  );
}
