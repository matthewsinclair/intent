//! **AT-19.1 / AC-19.1: hits come back in ONE envelope, grouped by tier,
//! ranked within a tier, with both denominators.**
//!
//! The envelope is built before the corpus it will carry (WP-18 is cc's, in
//! flight), and that order is deliberate: the design's structural claim is that
//! **a tier is a GROUP and a corpus is an ENTRY**, so the CLI contract and the
//! MCP schema must not move when WP-20's structural tier or cc's source corpus
//! lands. Nothing tests that claim except building the second one, so this file
//! pins the shape the first one settles.
//!
//! **WHY THE ASSERTIONS ARE RELATIONS RATHER THAN COUNTS.** `matched == 2` pins
//! a fixture; `returned <= matched`, `matched` unmoved by a cap, and scores
//! ordered within each table of a group are the properties the surface
//! promises. They survive a fixture gaining a section and they catch the
//! defects the AC names.
//!
//! ST0069 AT-14.8 cites this file: a board's item and an inbox's message come
//! back in the same envelope as the rest of the corpus.
//!
//! ST4ef9a52 AT-bf168759.2 cites this file: the lexical group takes the prose
//! and canon table and the code table in turn, each in its own rank order, so a
//! limit of 2 carries a code hit when one matches.

use crate::common::{Fixture, sample_thread};
use intentsvcs::model::Attachment;
use intentsvcs::model::WbItemKind;
use intentsvcs::search::{Hit, HitKind, LexicalList, SearchQuery, Tier};

/// A thread whose attachments carry one word twice, so a cap has something to
/// cap: on a one-hit estate `matched` and `returned` are the same number and
/// the denominator case cannot be exhibited at all.
fn estate() -> Fixture {
  let fx = Fixture::new();
  let mut thread = sample_thread("ST0001");
  thread.attachments = vec![
    Attachment::new("one.md", "# One\n\nA quokka lives in this section.\n"),
    Attachment::new("two.md", "# Two\n\nA quokka, and a second quokka.\n"),
  ];
  fx.write_thread(&thread);
  fx
}

/// ST0069 AC-14.8: a board's item and an inbox's message are found by the
/// same search as the rest of the corpus, as `file` hits at their view paths,
/// and they stay found and go away with the rows they came from.
#[test]
fn a_board_and_an_inbox_are_found_where_their_views_sit() {
  let fx = Fixture::new();
  let mut f = fx.facade_on_disk();
  for (node, name, role) in [
    ("cc", "Control Claude", "control"),
    ("vc", "Validation Claude", "validation"),
  ] {
    f.wb_register(node, name, role).expect("register the node");
  }
  f.wb_add("cc", WbItemKind::Hold, "held for the wallaby")
    .expect("a hold");
  f.wb_ask("vc", "cc", "the numbat order", None, false)
    .expect("a message");
  // A thread mutation writes its own record's sections (issue Ic29ed93), so
  // the boards' stay as their own writes left them.
  f.st_new("A thread written after the board")
    .expect("mint a thread");
  // And a fresh open of the same store, the open every command pays.
  drop(f);
  let mut f = fx.facade_on_disk();

  let lexical = |f: &intentsvcs::facade::Facade, word: &str| {
    f.search_all(word, &SearchQuery::default())
      .expect("the search answered")
      .groups
      .into_iter()
      .find(|g| g.tier == Tier::Lexical)
      .expect("the lexical tier")
      .hits
  };
  let hold = lexical(&f, "wallaby");
  assert_eq!(hold.len(), 1, "{hold:?}");
  assert_eq!(hold[0].kind, HitKind::File);
  assert_eq!(hold[0].path, "intent/whiteboard/cc/wip.md");
  let message = lexical(&f, "numbat");
  assert_eq!(message.len(), 1, "{message:?}");
  assert_eq!(message[0].kind, HitKind::File);
  assert_eq!(message[0].path, "intent/whiteboard/cc/inbox.vc.md");

  f.wb_archive("cc", WbItemKind::Hold, 1)
    .expect("archive the hold");
  assert!(
    lexical(&f, "wallaby").is_empty(),
    "an archived item leaves the view, so it leaves the index"
  );
}

#[test]
fn one_tier_is_still_a_group_and_carries_its_own_order() {
  let fx = estate();
  let f = fx.facade();
  let answer = f
    .search_all("quokka", &SearchQuery::default())
    .expect("the search answered");

  // **TWO TIERS ARE BUILT NOW, SO THERE ARE TWO GROUPS** -- the structural tier
  // landed with WP-20's integration, and the claim this arm makes is that a
  // TIER is a group, not that there is one of them. The group is present
  // whether or not it has hits, because an absent group reads as a tier that is
  // not built.
  assert_eq!(
    answer.groups.len(),
    2,
    "the lexical and structural tiers are built, so there are two groups"
  );
  assert_eq!(answer.groups[0].tier, Tier::Lexical);
  assert_eq!(answer.groups[1].tier, Tier::Structural);
  assert!(
    !answer.groups[0].hits.is_empty(),
    "the fixture's word is indexed, so the group is not empty: {answer:?}"
  );
  assert_eq!(answer.query, "quokka", "the answer carries the words asked");

  // **RANKED WITHIN THE TIER.** A lexical hit's score is its rank in its own
  // list, from 1, and lower is better, so the scores the envelope publishes
  // must be non-decreasing down the group -- otherwise the surface is showing
  // an order it did not compute.
  //
  // This fixture holds prose and canon only, so the group comes from one list.
  // Where code also matches, the group takes the two lists in turn (ST4ef9a52
  // WP bf168759), and the ranks keep the whole group in score order (issue
  // I326937b, the arm below).
  let scores: Vec<f64> = answer.groups[0].hits.iter().map(|hit| hit.score).collect();
  assert!(
    scores.windows(2).all(|pair| pair[0] <= pair[1]),
    "hits are not in the order their scores claim: {scores:?}"
  );
}

/// The source file of [`prose_and_code`].
const CODE_FILE: &str = "src/sign.rs";

/// Three prose files and one source file that each hold `notarytool`, in an
/// index built from the tree.
fn prose_and_code() -> (Fixture, intentsvcs::facade::Facade) {
  let fx = Fixture::new();
  for name in ["signing", "release", "notes"] {
    fx.write_file(
      &format!("docs/{name}.md"),
      "# Signing\n\nThe build runs notarytool before each release.\n",
    );
  }
  fx.write_file(CODE_FILE, "// Signing runs notarytool.\nfn submit() {}\n");
  let mut f = fx.facade();
  f.index_rebuild().expect("the index was built");
  (fx, f)
}

/// Issue I16012ca: a lexical hit on code names the line that holds the most
/// of the query's words, and the column, in characters, where that line's
/// first match starts. A common word on an earlier line does not win.
#[test]
fn a_lexical_hit_names_the_line_and_column_of_its_match() {
  let fx = Fixture::new();
  let source = "//! The terminal.\n\nfn main() {}\n\n/// Ça: follow the store as it changes.\nfn follow_the_store() {}\n";
  fx.write_file("src/run.rs", source);
  let mut f = fx.facade();
  f.index_rebuild().expect("the index was built");
  let answer = f
    .search_all("follow the store", &SearchQuery::default())
    .expect("the search answered");
  let hit = answer.groups[0]
    .hits
    .iter()
    .find(|hit| hit.path == "src/run.rs")
    .unwrap_or_else(|| panic!("the source file matched: {answer:?}"));

  let (index, text) = source
    .lines()
    .enumerate()
    .find(|(_, text)| text.contains("follow the store"))
    .expect("the fixture's line");
  let line = u32::try_from(index).expect("a small line number") + 1;
  let before = &text[..text.find("follow").expect("the first match")];
  let column = u32::try_from(before.chars().count()).expect("a short line") + 1;
  assert_eq!(
    hit.at.map(|at| (at.line, at.column)),
    Some((line, column)),
    "{hit:?}"
  );
  assert_eq!(hit.span.as_ref().map(|span| span.start_line), Some(line));
  assert_eq!(hit.place(), format!("src/run.rs:{line}:{column}"));
}

/// Issue I326937b: each lexical hit's score is its rank in its own list, from
/// 1, so the group's hits come in score order, best first, and a tie comes
/// prose first. Each lexical hit names its list.
#[test]
fn the_lexical_hits_come_in_score_order_and_a_tie_comes_prose_first() {
  let (_fx, f) = prose_and_code();
  let answer = f
    .search_all("notarytool", &SearchQuery::default())
    .expect("the search answered");
  assert_eq!(answer.groups[0].tier, Tier::Lexical);
  let hits = &answer.groups[0].hits;

  let scores: Vec<f64> = hits.iter().map(|hit| hit.score).collect();
  assert!(
    scores.windows(2).all(|pair| pair[0] <= pair[1]),
    "the hits are not best first: {scores:?}"
  );
  for list in [LexicalList::Prose, LexicalList::Code] {
    let ranks: Vec<f64> = hits
      .iter()
      .filter(|hit| hit.list == Some(list))
      .map(|hit| hit.score)
      .collect();
    let expected: Vec<f64> = (1u32..).take(ranks.len()).map(f64::from).collect();
    assert!(
      !ranks.is_empty(),
      "the word is in the {list:?} list: {hits:?}"
    );
    assert_eq!(ranks, expected, "the {list:?} list ranks its hits from 1");
  }
  assert!(
    hits.iter().all(|hit| hit.list.is_some()),
    "every lexical hit names its list: {hits:?}"
  );
  assert_eq!(
    (hits[0].list, hits[1].list),
    (Some(LexicalList::Prose), Some(LexicalList::Code)),
    "the two best hits tie, and the prose hit comes first: {hits:?}"
  );
  assert!(
    hits[1].score <= hits[0].score,
    "the code hit ties the prose hit: {hits:?}"
  );
}

// ST4ef9a52 AT-bf168759.2: where more prose sections than the limit hold a word, and one source
// file holds it too, a limit of 2 returns the best prose hit and then the code hit.
#[test]
fn a_limit_of_two_carries_a_code_hit_beside_the_prose() {
  let (_fx, f) = prose_and_code();
  let code = CODE_FILE;
  let limit = 2;

  // The control: more prose hits than the limit, so prose first would leave
  // the code hit out. Without it, this arm proves nothing.
  let all = f
    .search_all("notarytool", &SearchQuery::default())
    .expect("the unrestricted search answered");
  let prose = all.groups[0]
    .hits
    .iter()
    .filter(|hit| hit.path != code)
    .count();
  assert!(
    prose > limit,
    "the fixture must hold more prose hits than the limit: {all:?}"
  );
  assert!(
    all.groups[0].hits.iter().any(|hit| hit.path == code),
    "the source file is in the code table, so the word matches it: {all:?}"
  );

  let capped = f
    .search_all(
      "notarytool",
      &SearchQuery {
        limit: Some(limit),
        ..SearchQuery::default()
      },
    )
    .expect("the capped search answered");
  let hits = &capped.groups[0].hits;
  assert_eq!(capped.groups[0].tier, Tier::Lexical);
  assert_eq!(hits.len(), limit, "the cap was honoured: {hits:?}");
  assert_ne!(
    hits[0].path, code,
    "the prose and canon table comes first: {hits:?}"
  );
  assert_eq!(
    hits[1].path, code,
    "the code hit is taken in turn, beside the best prose hit: {hits:?}"
  );
}

#[test]
fn both_denominators_travel_and_a_cap_moves_only_one_of_them() {
  let fx = estate();
  let f = fx.facade();
  let all = f
    .search_all("quokka", &SearchQuery::default())
    .expect("the unrestricted search answered");
  assert_eq!(
    all.returned, all.matched,
    "nothing was capped, so the two denominators agree"
  );
  assert_eq!(all.returned, all.groups[0].hits.len());

  let capped = f
    .search_all(
      "quokka",
      &SearchQuery {
        limit: Some(1),
        ..SearchQuery::default()
      },
    )
    .expect("the capped search answered");
  assert_eq!(
    capped.matched, all.matched,
    "a cap is a bound on the answer, not on the question: `matched` must not move"
  );
  assert_eq!(capped.returned, 1, "the cap was honoured");
  assert!(
    capped.returned < capped.matched,
    "the fixture must be able to exhibit a capped answer, or this test proves nothing"
  );
}

/// Issue I430ed56: a file attached to a thread is a hit of kind attachment,
/// with the thread as its owner, so `kind attachment` finds it and `kind
/// thread` does not. The attachments table decides it, not the file's name.
#[test]
fn an_attachment_is_kind_attachment_and_its_thread_is_its_owner() {
  let fx = estate();
  let f = fx.facade();
  let asked = |kind: HitKind| {
    f.search_all(
      "quokka",
      &SearchQuery {
        kinds: vec![kind],
        ..SearchQuery::default()
      },
    )
    .expect("the search answered")
    .groups
    .into_iter()
    .flat_map(|group| group.hits)
    .collect::<Vec<_>>()
  };

  let attached = asked(HitKind::Attachment);
  let mut names: Vec<&str> = attached.iter().map(|hit| hit.name.as_str()).collect();
  names.sort_unstable();
  assert_eq!(names, ["one.md", "two.md"], "{attached:?}");
  assert!(
    attached
      .iter()
      .all(|hit| hit.kind == HitKind::Attachment && hit.owner.as_deref() == Some("ST0001")),
    "{attached:?}"
  );
  assert!(
    asked(HitKind::Thread).is_empty(),
    "a thread's own prose does not hold the word, so kind thread finds nothing"
  );
}

/// Issue I9d8d32c: the store holds an attachment whose file is not on disk,
/// so a search finds it at the path where its file goes. The hit says that it
/// is not realised and names what reads it, and it has no line and is not
/// stale. Once the file is on disk, the hit says none of that.
#[test]
fn an_attachment_that_is_not_on_disk_says_what_reads_it() {
  let fx = Fixture::new();
  let mut thread = sample_thread("ST0001");
  let design = "# Design\n\nA wombat lives here.\n";
  thread.attachments = vec![
    Attachment::new("design.md", design),
    Attachment::new("data-model.md", "# Data\n\nA wombat lives here too.\n"),
  ];
  fx.write_thread(&thread);
  let hits = || -> Vec<Hit> {
    fx.facade()
      .search_all(
        "wombat",
        &SearchQuery {
          kinds: vec![HitKind::Attachment],
          ..SearchQuery::default()
        },
      )
      .expect("the search answered")
      .groups
      .into_iter()
      .flat_map(|group| group.hits)
      .collect()
  };
  let named = |hits: &[Hit], name: &str| -> Hit {
    hits
      .iter()
      .find(|hit| hit.name == name)
      .cloned()
      .unwrap_or_else(|| panic!("no hit on {name}: {hits:?}"))
  };

  let before = hits();
  let shown = named(&before, "design.md");
  assert!(
    !shown.realised && shown.span.is_none() && !shown.stale,
    "{shown:?}"
  );
  assert_eq!(
    shown.note.as_deref(),
    Some(
      "not on disk: `intent st show ST0001 design` prints it, and `intent st hydrate ST0001` writes it back"
    )
  );
  assert_eq!(
    serde_json::to_value(&shown).expect("serialise")["realised"],
    serde_json::json!(false)
  );
  assert_eq!(
    named(&before, "data-model.md").note.as_deref(),
    Some("not on disk: `intent st hydrate ST0001` writes it back"),
    "`intent st show` prints no other attachment by name"
  );

  let file = fx.project().thread_dir("ST0001").join("design.md");
  std::fs::create_dir_all(file.parent().expect("the thread's directory")).expect("mkdir");
  std::fs::write(&file, design).expect("write the attachment's file");
  let after = named(&hits(), "design.md");
  assert!(
    after.realised && after.note.is_none() && after.span.is_some(),
    "{after:?}"
  );
  assert!(
    serde_json::to_value(&after)
      .expect("serialise")
      .get("realised")
      .is_none(),
    "a realised hit leaves the field out"
  );
}

#[test]
fn a_filter_is_part_of_the_question_so_the_denominator_counts_what_survives_it() {
  let fx = estate();
  let f = fx.facade();
  // `issue` is a real kind this index can hold and the fixture has none of, so
  // the filter empties the group without emptying the corpus.
  let filtered = f
    .search_all(
      "quokka",
      &SearchQuery {
        kinds: vec![intentsvcs::search::HitKind::Issue],
        ..SearchQuery::default()
      },
    )
    .expect("the filtered search answered");
  assert_eq!(
    filtered.matched, 0,
    "`matched` reports what matched the question that was asked, filter included"
  );
  assert_eq!(
    filtered.groups.len(),
    2,
    "every built tier is still a group, even the ones the filter emptied"
  );
  assert!(filtered.groups.iter().all(|g| g.hits.is_empty()));
  assert!(
    filtered
      .index
      .corpora
      .values()
      .any(|corpus| corpus.files > 0),
    "an empty ANSWER over a populated index must not read as an empty index"
  );
}

/// **A TIER FILTER AND A LANGUAGE FILTER EACH NARROW THE QUESTION, AND THE
/// DENOMINATORS COUNT WHAT SURVIVES.**
///
/// **AN UNASKED TIER IS ABSENT RATHER THAN EMPTY**, which is the half worth
/// asserting: a group with no hits says *this tier ran and found nothing*, and
/// nobody said that by narrowing to another tier. It is the same rule
/// `--outline` follows by carrying one group and no lexical one.
#[test]
fn a_tier_filter_and_a_language_filter_each_narrow_the_answer() {
  let fx = estate();
  let f = fx.facade();

  let all = f
    .search_all("quokka", &SearchQuery::default())
    .expect("the unfiltered search answered");
  assert!(
    all.groups.len() > 1,
    "the fixture must have more than one tier, or the filter below narrows nothing: {:?}",
    all.groups.iter().map(|g| g.tier).collect::<Vec<_>>()
  );

  let lexical = f
    .search_all(
      "quokka",
      &SearchQuery {
        tiers: vec![Tier::Lexical],
        ..SearchQuery::default()
      },
    )
    .expect("the tier-filtered search answered");
  assert_eq!(
    lexical.groups.len(),
    1,
    "an unasked tier is absent, not present and empty: {:?}",
    lexical.groups.iter().map(|g| g.tier).collect::<Vec<_>>()
  );
  assert_eq!(lexical.groups[0].tier, Tier::Lexical);
  assert!(
    lexical.matched <= all.matched,
    "narrowing the question cannot widen the denominator: {} against {}",
    lexical.matched,
    all.matched
  );
  assert_eq!(
    lexical.matched,
    lexical.groups[0].hits.len(),
    "`matched` counts what survived the filter, not what the index holds"
  );

  // **A LANGUAGE FILTER EXCLUDES A HIT WITH NO LANGUAGE**, because prose is not
  // of any language and a filter that kept it would answer a softer question
  // than the one asked.
  let ruby = f
    .search_all(
      "quokka",
      &SearchQuery {
        langs: vec!["ruby".to_string()],
        ..SearchQuery::default()
      },
    )
    .expect("the language-filtered search answered");
  assert_eq!(
    ruby.matched, 0,
    "no hit is in a language nothing in the fixture is written in: {ruby:?}"
  );
  assert!(
    ruby.index.corpora.values().any(|corpus| corpus.files > 0),
    "an empty ANSWER over a populated index must not read as an empty index"
  );
}
