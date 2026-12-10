//! **AT-19.3 and AT-19.5 / AC-19.3 and AC-19.5: an index that could not answer
//! the whole question says so, and a line is a claim about the disk.**
//!
//! These rows are one property seen from two distances. AC-19.3 is the
//! estate's dominant defect class (AC-10.7) applied to an index: **an empty or
//! partial answer is byte-identical to a genuine miss**, so the surface must
//! carry the distinction or the reader invents it. AC-19.5 is the same rule per
//! hit: a line pointing at bytes that have moved is a confident wrong answer an
//! editor acts on.
//!
//! **THE THIRD CASE IS THE CONTROL, AND IT IS THE ONE THAT ALMOST SHIPPED
//! WRONG.** A hit with no line has three causes -- a file canon has not
//! realised, a section whose body was never a byte range of any file (every
//! canon section: the body is a JSON-escaped FIELD), and a file whose bytes
//! have genuinely moved. Only the third is staleness. Folding them reports a
//! healthy project as stale on every canon hit, which is why the unrealised
//! case is asserted here beside the moved one: without it, a green on staleness
//! would also be green on marking everything stale.

use crate::common::{Fixture, git_init_at, sample_thread};
use intentsvcs::model::Attachment;
use intentsvcs::search::{SearchQuery, Unindexed};

const BODY: &str = "# Notes\n\nA quokka lives in this section.\n";

fn fixture_with_an_attachment() -> Fixture {
  let fx = Fixture::new();
  let mut thread = sample_thread("ST0001");
  thread.attachments = vec![Attachment::new("notes.md", BODY)];
  fx.write_thread(&thread);
  fx
}

/// AT-19.3: **an index holding nothing is reported as holding nothing**, in the
/// envelope, where every surface can read it -- rather than each surface asking
/// a second question it has to know to ask.
///
/// ST4ef9a52 AT-8d3b94c2.3: the envelope says it with `built`, for a text
/// question too: the index has not read the tree.
#[test]
fn an_empty_index_is_named_in_the_envelope_and_is_not_a_miss() {
  let fx = Fixture::new();
  let f = fx.facade();
  let answer = f
    .search_all("quokka", &SearchQuery::default())
    .expect("the search answered");

  assert_eq!(answer.matched, 0, "nothing is indexed, so nothing matched");
  assert!(
    !answer.index.built && !answer.index.complete(),
    "the envelope must say the index has not read the tree: {:?}",
    answer.index
  );
  let canon = answer
    .index
    .corpora
    .get(intentsvcs::search::corpus_key(
      &intentsvcs::index::corpus::Corpus::Canon,
    ))
    .expect("the canon corpus is named even when it holds nothing");
  assert_eq!(canon.files, 0);
  assert!(
    !canon.policy.is_empty(),
    "a corpus that does not say how its freshness is decided has not answered the question"
  );
}

/// AT-19.5: **a line where the bytes are, and no line where they are not.**
#[test]
fn a_line_is_reported_only_where_the_indexed_bytes_are_still_on_the_disk() {
  let fx = fixture_with_an_attachment();
  let f = fx.facade();
  let path = "intent/st/ST0001/notes.md";

  // (a) THE FILE IS NOT REALISED. `st attach` writes the store and canon and
  // never the disk file, so this is the ordinary state of a fresh estate.
  let answer = f
    .search_all("quokka", &SearchQuery::default())
    .expect("the search answered");
  let hit = answer.groups[0]
    .hits
    .iter()
    .find(|hit| hit.path == path)
    .unwrap_or_else(|| panic!("the attachment was not indexed: {answer:?}"));
  assert!(hit.span.is_none(), "there is no file to claim a line in");
  assert!(
    !hit.stale,
    "an unrealised file is not a stale file -- marking it stale turns `complete` false for a healthy project"
  );
  assert!(
    answer.index.stale.is_empty() && answer.index.gaps().next().is_none(),
    "nothing is stale and nothing was skipped: {:?}",
    answer.index.stale
  );

  // (b) THE FILE IS ON DISK CARRYING THE INDEXED BYTES. The line is found
  // rather than computed from an offset recorded at index time, so it is right
  // by construction.
  std::fs::create_dir_all(fx.path(path).parent().expect("the file has a directory"))
    .expect("mkdir the thread dir");
  std::fs::write(fx.path(path), BODY).expect("realise the attachment");
  let answer = f
    .search_all("quokka", &SearchQuery::default())
    .expect("the search answered");
  let hit = answer.groups[0]
    .hits
    .iter()
    .find(|hit| hit.path == path)
    .expect("the attachment is still indexed");
  let span = hit
    .span
    .expect("the bytes are on the disk, so there is a line");
  let line = String::from_utf8(
    std::fs::read(fx.path(path))
      .expect("read back")
      .split(|byte| *byte == b'\n')
      .nth(span.start_line as usize - 1)
      .expect("the line the span names exists")
      .to_vec(),
  )
  .expect("utf8");
  assert!(
    line.contains("quokka") || line.starts_with('#'),
    "the span must name a line of the file the match is in, not an offset in the index: {line:?}"
  );
  assert!(!hit.stale);

  // (c) THE BYTES MOVE UNDER THE INDEX. The hit keeps its path -- the file is
  // still the answer -- loses its line, and says why.
  std::fs::write(fx.path(path), "# Notes\n\nA quokka moved on.\n").expect("edit under the index");
  let answer = f
    .search_all("quokka", &SearchQuery::default())
    .expect("the search answered");
  let hit = answer.groups[0]
    .hits
    .iter()
    .find(|hit| hit.path == path)
    .expect("a stale hit is still a hit");
  assert!(
    hit.span.is_none(),
    "a line into moved bytes would be believed"
  );
  assert!(hit.stale, "the reason for the missing line is stated");
  assert!(
    !answer.index.complete(),
    "an answer carrying a stale hit is not a complete answer"
  );
  assert!(
    answer.index.stale.iter().any(|stale| stale == path),
    "the freshness block names the path: {:?}",
    answer.index.stale
  );
}

/// Issue I169c1b8: **A PATH THAT HOLDS NO FILE THE INDEX HOLDS IS A GAP THAT
/// THE ANSWER NAMES.** The index holds no git-ignored file, eg a dependency
/// folder. A question under one found nothing and said `complete`, so a reader
/// concluded that the name did not exist. The text and the context doors now
/// name the gap. The entry names no file, because the index holds none there,
/// and its words send the reader to grep under the path. The control: a path
/// that holds a file answers whole, also when the file is of a language the
/// question did not ask for. The outline door names the file that it was asked
/// about.
#[test]
fn a_question_under_a_path_that_holds_no_indexed_file_says_so() {
  let fx = Fixture::new();
  git_init_at(fx.root());
  fx.write_file(".gitignore", "intent/.cache/\ndeps/\n");
  fx.write_file("lib/live.ex", "defmodule Live do\nend\n");
  fx.write_file(
    "deps/live/lib/async.ex",
    "defmodule Live.Async do\n  def start_async, do: :ok\nend\n",
  );
  let mut f = fx.facade_on_disk();
  f.index_rebuild().expect("rebuild");
  let under = |glob: &str| SearchQuery {
    path: Some(glob.to_string()),
    langs: vec!["rust".to_string()],
    ..SearchQuery::default()
  };

  let ignored = under("deps/**");
  for answer in [
    f.search_all("start_async", &ignored)
      .expect("the text door answered"),
    f.context("start_async", &ignored)
      .expect("the context door answered"),
  ] {
    let not_held: Vec<_> = answer
      .index
      .unindexed
      .iter()
      .filter(|entry| entry.reason == Unindexed::NOT_HELD)
      .collect();
    let [entry] = not_held.as_slice() else {
      panic!(
        "one entry names the path that holds no indexed file: {:?}",
        answer.index.unindexed
      );
    };
    assert!(
      entry.lang.is_none() && entry.paths.is_empty() && entry.paths_total == 0,
      "the index holds no file under the path, so the entry names none: {entry:?}"
    );
    assert!(
      entry.words().contains("grep under that path"),
      "{}",
      entry.words()
    );
    assert!(
      !answer.index.complete(),
      "an answer under a path that holds no indexed file is not complete"
    );
  }

  let held = f
    .context("start_async", &under("lib/**"))
    .expect("the context door answered");
  assert!(
    held.index.complete(),
    "a path that holds a file of another language holds a file, so the answer is whole: {:?}",
    held.index
  );

  // AN OUTLINE OF A FILE THE INDEX DOES NOT HOLD was empty and said
  // `complete`, so the file read as one that defines nothing.
  let every = SearchQuery::default();
  let outline = f
    .outline("deps/live/lib/async.ex", &every)
    .expect("the outline door answered");
  assert!(
    !outline.index.complete()
      && outline.index.unindexed.iter().any(
        |entry| entry.reason == Unindexed::NOT_HELD && entry.paths == ["deps/live/lib/async.ex"]
      ),
    "the outline names the file that the index does not hold: {:?}",
    outline.index
  );
  let read = f
    .outline("lib/live.ex", &every)
    .expect("the outline door answered");
  assert!(
    read
      .index
      .unindexed
      .iter()
      .all(|entry| entry.reason != Unindexed::NOT_HELD),
    "the control: the index holds this file: {:?}",
    read.index
  );
}
