//! STae4f787 ic-3: the estate's two pages share one live update, one filter
//! and one path line, and the page holds no estate address of its own. The
//! last segment of the path line and its link come from the answer's
//! `path_line` (design-front-end.md, THE WIRE and ONE PAGE SHELL).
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

// STae4f787 AT-2b4e2742.3: the arm below.
#[test]
fn the_estate_pages_share_one_live_update_and_hold_no_address() {
  let pages = &SHELL[SHELL
    .find("var ESTATE_PAGES = [")
    .expect("the estate's pages are one list")..];
  let pages = &pages[..pages.find("];").expect("the list ends")];
  for tag in ["\"estate_status\"", "\"estate_todo\""] {
    assert!(
      pages.contains(tag),
      "the live update draws no page for the answer {tag}: {pages}"
    );
  }
  let timer = SHELL
    .find("window.setInterval(")
    .expect("the estate reads again on a timer");
  assert!(
    !SHELL[timer + 1..].contains("window.setInterval("),
    "the two pages read again through one timer, not one each"
  );
  assert!(
    !SHELL.contains("\"/estate"),
    "the page writes an estate address by hand, where the answer's path_line gives it"
  );
  assert!(
    function("function renderPathLine(line) {").contains("link.href = line.next.path;"),
    "the last segment links where the answer's path_line says"
  );
  for list in ["function renderSessions(", "function renderBucket("] {
    assert!(
      function(list).contains("filterHit(q, "),
      "`{list}` does not filter through the one filter helper"
    );
  }
}
