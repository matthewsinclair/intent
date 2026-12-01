//! Issue I5967805: on the estate page, a waiting request's cell in the
//! pipeline shows the last grant the controller tried and the tool refused:
//! why, and how long ago. The reader's row carries the refusals oldest first.
//!
//! The page is the shell intentd serves at every path, `include_str!`'d from
//! `src/shell.html`, so this arm reads those bytes. It pins the page's script,
//! not a browser's rendering of it: no browser runs here.

const SHELL: &str = include_str!("../src/shell.html");

#[test]
fn a_waiting_cell_shows_its_last_refusal() {
  let start = SHELL
    .find("p.next.forEach(function (q) {")
    .expect("the pipeline draws the requests yet to run");
  let cells = &SHELL[start..];
  let end = cells
    .find("cells.push(c);")
    .expect("each cell yet to run is pushed");
  let cell = &cells[..end];
  assert!(
    cell.contains("q.state === \"asked\" && q.refusals.length"),
    "only a request still asked shows a refusal: {cell}"
  );
  assert!(
    cell.contains("q.refusals[q.refusals.length - 1]"),
    "the line is the last refusal, because the reader's row is oldest first: {cell}"
  );
  assert!(
    cell.contains("el(\"div\", \"refused\""),
    "the line has a class of its own: {cell}"
  );
  assert!(
    SHELL.contains("#estate .cell .refused { color: var(--gone); }"),
    "a refusal is drawn in the page's colour for a stop"
  );
}
