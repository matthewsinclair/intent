//! Iac7d74e (hv decision 133): on /estate/todo, a "hide" button on each
//! project's panel hides that project, and a "Hidden" section, shaped like
//! DONE, shows each hidden project as a chip button that brings it back. The
//! hidden set is the browser's alone: one key in local storage, by root.
//!
//! The page is the shell intentd serves at every path, `include_str!`'d from
//! `src/shell.html`, so this arm reads those bytes. It pins the page's script,
//! not a browser's rendering of it: no browser runs here.

const SHELL: &str = include_str!("../src/shell.html");

/// The text of the function that starts at `head`, to its closing brace.
fn function(head: &str) -> &'static str {
  let from = &SHELL[SHELL
    .find(head)
    .unwrap_or_else(|| panic!("the page has no `{head}`"))..];
  &from[..from.find("\n    }\n").expect("the function ends")]
}

#[test]
fn the_todo_page_hides_a_project_by_root_in_this_browser_and_brings_it_back() {
  assert!(
    SHELL.contains("var KEY_HIDDEN = \"intentd.estate.todo.hidden\";"),
    "the hidden set has no key of its own beside the page's other keys"
  );
  let split = function("function todoSplit(projects) {");
  assert!(
    split.contains("hiddenRoots()") && split.contains("p.root"),
    "a project is hidden by its root, read again on each render: {split}"
  );

  let bucket = function("function renderBucket(");
  assert!(
    bucket.contains("el(\"button\", \"hide\", \"hide\")")
      && bucket.contains("setHidden(p.root, true)"),
    "a project's panel has no hide button that hides it by root: {bucket}"
  );
  assert!(
    bucket.contains("ev.stopPropagation();"),
    "the hide button sits in the summary, so its press must not fold the card"
  );

  let hidden = function("function renderTodoHidden(hidden) {");
  assert!(
    hidden.contains("el(\"button\", \"chip\", p.name)")
      && hidden.contains("setHidden(p.root, false)"),
    "a hidden project is not a chip button that brings it back: {hidden}"
  );
  assert!(
    hidden.contains("\"todo-hidden-box\").hidden = !chips.length"),
    "the Hidden section shows when nothing is hidden"
  );
  assert!(
    SHELL.contains("<span class=\"cap\">Hidden</span><span class=\"chips\" id=\"todo-hidden\">"),
    "the Hidden section is not shaped like DONE"
  );

  // Every part of the page that names projects reads the split, so a live
  // update or the filter cannot show a hidden one; the unread rows do not.
  let todo = function("function renderTodo(body) {");
  for call in [
    "pruneHidden(",
    "renderTodoDone(split.shown)",
    "renderTodoHidden(split.hidden)",
    "renderTodoUnread(body.todo)",
  ] {
    assert!(
      todo.contains(call),
      "renderTodo does not call `{call}`: {todo}"
    );
  }
  for part in ["function renderTodoLists(", "function renderTodoBand("] {
    assert!(
      function(part).contains("todoSplit("),
      "`{part}` draws the hidden projects too"
    );
  }
  assert!(
    SHELL.contains("ev.key === KEY_HIDDEN"),
    "a project hidden in another tab is not drawn so here"
  );

  // The page stays read-only: the hidden set never leaves the browser.
  let keep = function("function keepHidden(roots) {");
  assert!(
    !keep.contains("fetch(") && !keep.contains("XMLHttpRequest"),
    "hiding a project sends a request: {keep}"
  );
}
