//! `AC-17.12`: the TUI's view stack and the browser's URL are the same
//! sequence, from the same declarations.
//!
//! **THESE TESTS MOVED DOWN A CRATE WITH THE CONTRACT THEY COVER**
//! (2026-08-30, vc's ruling). `View`, its path round trip, and the derivation
//! of entity kinds and descents were first written in
//! `intent-cli/src/tui/nav.rs` -- one crate too high, for the same reason the
//! form derivation was: `intentd` depends on `intentsvcs` and NOT on the CLI,
//! so the web face could not have reached them. **If it derived its own
//! segments the two faces would stop being the same sequence, and `AC-17.12`
//! would be unsatisfiable by construction.**
//!
//! The view STACK stayed in the face, because it is state rather than contract
//! -- the web's equivalent is browser history, which it already has.
//!
//! Moving code without moving its tests is how a shared home ends up less
//! covered than the private one it replaced, so this file exists at the moment
//! of the move rather than after it.

use intentsvcs::address::Entity;
use intentsvcs::form::Loaded;
use intentsvcs::nav::{Landing, Unlanded, View, descents, face_json, kinds, land};

fn loaded() -> Loaded {
  Loaded::load().expect("the shipped form declaration must load")
}

/// Every view the real declaration can produce, so the round trip below is held
/// over the corpus rather than over three hand-picked examples.
///
/// **THE KIND AXIS IS A CORPUS AND THE ID AXIS IS ONE LITERAL, AND SAYING SO IS
/// THE POINT.** Kinds and descents come from the real declaration, so a new
/// form is covered with nothing to remember. The ids do NOT: every view below
/// carries `ST0056`, a single separator-free string. **A green here is
/// therefore evidence that ids WITHOUT a separator round-trip, and never that
/// ids do** -- which is exactly the claim this file made until 2026-09-09,
/// while `View::Item { kind: "wp", id: "ST0056/17" }` rendered `/wp/ST0056/17`
/// and parsed back as a `Children`. `a_separator_in_an_id_is_the_shape
/// _View_Child_exists_for` holds the half this walk structurally cannot.
fn every_view(l: &Loaded) -> Vec<View> {
  let mut out = vec![
    View::Entities,
    View::Settings,
    View::Help { of: None },
    View::Help {
      of: Some("st".into()),
    },
    View::Projects,
    View::Project {
      root: "/Users/someone/Devel/prj/Laksa".into(),
    },
    View::Outstanding,
    View::Estate,
    View::EstateTodo,
  ];
  for kind in kinds(l) {
    out.push(View::Collection { kind: kind.clone() });
    out.push(View::Item {
      kind: kind.clone(),
      id: "ST0056".into(),
    });
    for d in descents(l, &kind) {
      out.push(View::Children {
        kind: kind.clone(),
        id: "ST0056".into(),
        field: d.field.clone(),
      });
      out.push(View::Child {
        kind: kind.clone(),
        id: "ST0056".into(),
        field: d.field,
        item: "17".into(),
      });
    }
  }
  out
}

#[test]
fn the_declaration_is_not_empty_and_neither_is_the_root() {
  let l = loaded();
  assert!(
    !kinds(&l).is_empty(),
    "no entity kinds, so every walk below is over nothing"
  );
  assert!(
    every_view(&l).len() > kinds(&l).len(),
    "no view beyond the root and its collections, so the round trip asserts almost nothing"
  );
}

/// **THE RESERVATION IS HELD AGAINST THE REAL DECLARATION, NOT ASSUMED.**
/// `/settings` is answered ahead of the entity namespace, so a form declared
/// with that name would become unaddressable -- silently, since `View::parse`
/// would keep returning a perfectly good `View::Settings`. This is the alarm.
#[test]
fn no_declared_entity_kind_is_reserved() {
  let l = loaded();
  let declared = kinds(&l);
  assert!(
    !intentsvcs::nav::RESERVED.is_empty(),
    "nothing is reserved, so this test asserts nothing"
  );
  for reserved in intentsvcs::nav::RESERVED {
    assert!(
      !declared.contains(&reserved.to_string()),
      "a form is declared as `{reserved}`, which `/{reserved}` reserves, so its collection is \
       now unreachable by path in both faces; rename one of them"
    );
    // The reservation is only a reservation if it actually wins.
    assert_ne!(
      View::parse(&format!("/{reserved}")),
      Some(View::Collection {
        kind: (*reserved).to_string()
      }),
      "`/{reserved}` parsed as an entity collection, so it is not reserved at all"
    );
  }
}

/// **THE PROPERTY `AC-17.12` NAMES.** Held as a round trip over every
/// constructible view, so neither face can invent a level the other cannot
/// express.
#[test]
fn every_view_round_trips_through_its_path() {
  let l = loaded();
  let views = every_view(&l);
  assert!(!views.is_empty());
  for v in &views {
    let p = v.path();
    assert_eq!(
      View::parse(&p).as_ref(),
      Some(v),
      "{v:?} rendered to {p:?} and did not parse back to itself"
    );
  }
}

/// A path that names nothing is refused AS A SPELLING rather than resolved to
/// something near it.
/// **THE DEFECT `AC-17.6` NAMES, PINNED AS A PROPERTY RATHER THAN AS AN
/// EXAMPLE.** A `/` inside an id is not an addressing style this module can
/// carry: `path` writes it out raw, so the segment count changes and `parse`
/// reads a DIFFERENT view back. It neither round-trips nor refuses, which is
/// the one outcome `IN-AG-NO-SILENT-001` forbids outright -- and it is why the
/// two-component address is a VARIANT (`View::Child`) rather than a longer id.
///
/// Held over every kind, so a form that acquires a compound-id notion tomorrow
/// fails here rather than shipping a silent mis-parse.
#[test]
fn a_separator_in_an_id_is_the_shape_view_child_exists_for() {
  let l = loaded();
  for kind in kinds(&l) {
    let packed = View::Item {
      kind: kind.clone(),
      id: "ST0056/17".into(),
    };
    let back = View::parse(&packed.path());
    assert_ne!(
      back.as_ref(),
      Some(&packed),
      "`{}` round-tripped, so this test no longer pins the defect it was written for",
      packed.path()
    );

    // The shape that DOES carry two components, over the same segments.
    let proper = View::Child {
      kind: kind.clone(),
      id: "ST0056".into(),
      field: "wps".into(),
      item: "17".into(),
    };
    assert_eq!(
      View::parse(&proper.path()).as_ref(),
      Some(&proper),
      "`{}` must round trip -- it is the address a two-component item is spelled with",
      proper.path()
    );
  }
}

#[test]
fn a_path_that_names_nothing_is_refused_rather_than_guessed() {
  for bad in ["", "thread", "/thread//ST0056", "//"] {
    assert_eq!(
      View::parse(bad),
      None,
      "{bad:?} parsed to a view and should not have"
    );
  }

  // **THE TOO-DEEP CASE IS DERIVED FROM THE LADDER, NEVER TYPED AS A LITERAL.**
  // This list carried `/a/b/c/d` until 2026-09-09, when `View::Child` made four
  // segments legal. **The literal became a live path and the assertion went on
  // passing** -- it had stopped testing depth and started testing that a real
  // view was unreachable, which is the opposite claim in the same words.
  // Taking the deepest view the module can render and appending ONE segment
  // ties the boundary to the ladder, so the next rung moves it with nothing to
  // remember.
  let deepest = View::Child {
    kind: "a".into(),
    id: "b".into(),
    field: "c".into(),
    item: "d".into(),
  };
  assert!(
    View::parse(&deepest.path()).is_some(),
    "the deepest view must parse, or the boundary asserted below is vacuous"
  );
  let one_past = format!("{}/e", deepest.path());
  assert_eq!(
    View::parse(&one_past),
    None,
    "{one_past:?} is one segment past the ladder and must be refused as a spelling"
  );
}

/// **NO SEGMENT IS INVENTED, PLURALISED OR PRETTIFIED.** A spelling rule is a
/// second home for naming, it breaks on the first kind that does not take an
/// `-s`, and it has to be inverted to route.
#[test]
fn every_path_segment_is_a_name_the_declaration_already_carries() {
  let l = loaded();
  let declared: Vec<String> = kinds(&l);
  for kind in &declared {
    let fields: Vec<String> = descents(&l, kind).into_iter().map(|d| d.field).collect();
    let v = View::Collection { kind: kind.clone() };
    assert_eq!(
      v.path(),
      format!("/{kind}"),
      "a collection path is not the declared kind"
    );
    for f in fields {
      let child = View::Children {
        kind: kind.clone(),
        id: "X".into(),
        field: f.clone(),
      };
      assert!(
        child.path().ends_with(&format!("/{f}")),
        "a child path does not end in the field the form declares"
      );
    }
  }
}

/// **THE DISCRIMINATOR, DRIVEN ON THE PAIR THAT MOTIVATES IT.** `wps` and
/// `fiat` are both `button` rows on the thread form; one is a collection and one
/// is a verb. A check that only asserted `wps` is present would pass for a rule
/// that admitted everything.
#[test]
fn the_discriminator_separates_a_real_descent_from_a_real_action() {
  let l = loaded();
  let form = l.form("thread").expect("the thread form must be declared");
  let buttons: Vec<&str> = form
    .fields
    .iter()
    .filter(|f| f.widget == "button")
    .map(|f| f.name.as_str())
    .collect();
  assert!(
    buttons.contains(&"wps"),
    "the fixture assumes `wps` is a button row"
  );
  assert!(
    buttons.contains(&"fiat"),
    "the fixture assumes `fiat` is a button row -- without it this test cannot show the \
     discriminator refusing anything"
  );

  let declared = descents(&l, "thread");
  let found: Vec<&str> = declared.iter().map(|d| d.field.as_str()).collect();
  assert!(
    found.contains(&"wps"),
    "`wps` is an array of a $ref and must be a descent"
  );
  assert!(
    !found.contains(&"fiat"),
    "`fiat` is an action, not a collection; descending into it would descend into a verb"
  );
}

/// **THE FRAGMENT IS RESOLVED, AND THIS IS THE ONLY THING THAT SAYS SO.** `wp`
/// resolves to `thread.schema.json#/$defs/WorkPackage`. Ignoring the fragment
/// yields the THREAD schema, and `descents(l, "wp")` still comes back empty --
/// the right answer from the wrong lookup -- because the wp form's only button
/// row misses at both levels. Asserted on the properties themselves so the
/// resolution is checked rather than its consequence.
#[test]
fn a_face_that_is_a_definition_resolves_through_its_fragment() {
  let wp = face_json("wp").expect("wp must resolve to a face");
  let props = wp
    .get("properties")
    .expect("the WorkPackage definition must carry properties");
  assert!(
    props.get("id").is_some(),
    "the resolved face is missing WorkPackage's own `id`"
  );
  assert!(
    props.get("wps").is_none(),
    "the resolved face carries `wps`, which belongs to THREAD -- the fragment was ignored and \
     every wp descent would be read off the wrong schema"
  );
  let thread = face_json("thread").expect("thread must resolve to a face");
  assert!(
    thread
      .get("properties")
      .and_then(|p| p.get("wps"))
      .is_some(),
    "the thread face is missing `wps`, so the contrast above proves nothing"
  );
}

/// A descent must name the kind it opens onto, or the level below it cannot be
/// built.
#[test]
fn every_descent_names_the_kind_it_opens_onto() {
  let l = loaded();
  let mut total = 0usize;
  for kind in kinds(&l) {
    for d in descents(&l, &kind) {
      assert!(
        !d.child.is_empty(),
        "{kind}.{} declares no child kind",
        d.field
      );
      assert!(!d.label.is_empty(), "{kind}.{} declares no label", d.field);
      total += 1;
    }
  }
  assert!(
    total > 0,
    "no descent was found anywhere, so this test asserted nothing"
  );
}

/// **THE POINT OF THE MOVE, ASSERTED RATHER THAN ASSUMED.** If this passes from
/// a crate that knows nothing about any renderer, the TUI, the daemon and the
/// menubar app can all reach it -- which is what makes `AC-17.12`'s agreement
/// structural. A copy back up into a face would pass its own tests and quietly
/// reintroduce the second home.
#[test]
fn the_contract_needs_no_renderer_and_no_terminal() {
  let v = View::Children {
    kind: "thread".into(),
    id: "ST0056".into(),
    field: "wps".into(),
  };
  assert_eq!(v.path(), "/thread/ST0056/wps");
  assert_eq!(View::parse("/thread/ST0056/wps"), Some(v));
}

// ===========================================================================
// hv's RESOLUTION LADDER, 2026-08-31. These arms exist because the change that
// removed the width arm broke NOTHING in either suite -- which was not good
// news. `promote("0164")` went from silently meaning ISSUE to being ambiguous,
// and the TUI's editor, the explorer and the `edit` verb all changed behaviour
// with every test still green, because every existing test drives `ST0056`:
// tagged, and therefore unaffected either way. **A green suite over a corpus
// that cannot exhibit the change is the vacuity class, and it was measured
// here rather than argued.**
// ===========================================================================

/// The one presence rule these arms vary. `land` derives its resolver probe
/// from this same closure, so a test that says *both exist* means it for both
/// questions and cannot make them disagree.
fn only(kinds: &'static [&'static str]) -> impl Fn(&View) -> bool {
  move |v: &View| match v {
    View::Item { kind, .. } => kinds.contains(&kind.as_str()),
    _ => true,
  }
}

/// **A BARE NUMBER NAMING TWO LIVE THINGS IS REFUSED, AND THE CANDIDATES COME
/// BACK AS ADDRESSES.** Before the ladder this opened the ISSUE, chosen by
/// digit count, with nothing said.
#[test]
fn a_bare_number_that_names_two_things_lands_nowhere_and_names_both() {
  let Landing::Root(Unlanded::Ambiguous { input, candidates }) = land(
    "0059",
    only(&["thread", "issue"]),
    &intentsvcs::id::NoRecords,
  ) else {
    panic!("two live candidates is an ambiguity, not a landing");
  };
  assert_eq!(input, "0059");
  assert_eq!(
    candidates.iter().map(|a| a.to_url()).collect::<Vec<_>>(),
    vec![
      "intent:///threads/ST0059".to_string(),
      "intent:///issues/0059".to_string()
    ],
    "the ladder's order fixes the report's order, and each candidate is rendered by the grammar"
  );
}

/// **ONE LIVE CANDIDATE RESOLVES, WHICH IS THE HALF THAT MAKES THE REFUSAL
/// ABOVE TOLERABLE.** A door that refused every bare number would be a
/// regression sold as a fix; this is what makes the ladder a resolution rather
/// than a narrowing.
#[test]
fn a_bare_number_that_names_one_live_thing_lands_on_it() {
  assert_eq!(
    land("0059", only(&["issue"]), &intentsvcs::id::NoRecords),
    Landing::At(View::Item {
      kind: "issue".to_string(),
      id: "0059".to_string()
    }),
    "only the issue is there, so the number is not ambiguous IN THIS PROJECT"
  );
  assert_eq!(
    land("0059", only(&["thread"]), &intentsvcs::id::NoRecords),
    Landing::At(View::Item {
      kind: "thread".to_string(),
      id: "ST0059".to_string()
    }),
    "and the same spelling lands on the thread when that is the one that exists"
  );
}

/// **NAMING NOTHING IS ITS OWN ANSWER AND SAYS WHERE IT LOOKED.** Reporting
/// `no such thread` here would answer about one of the two things the caller
/// might have meant -- the precedence defect one layer up.
#[test]
fn a_bare_number_that_names_nothing_reports_both_places_it_looked() {
  let Landing::Root(Unlanded::Unresolvable { searched, .. }) =
    land("0059", only(&[]), &intentsvcs::id::NoRecords)
  else {
    panic!("no live candidate is unresolvable, and is not the same fact as absent");
  };
  assert_eq!(
    searched.iter().map(|a| a.to_url()).collect::<Vec<_>>(),
    vec![
      "intent:///threads/ST0059".to_string(),
      "intent:///issues/0059".to_string()
    ]
  );
}

/// **A TAGGED SPELLING NEVER CONSULTS PRESENCE TO DECIDE WHAT IT NAMES**, so
/// `s59` still lands on the thread in a project where only the issue exists.
/// The kind came from the argument; presence only decides `At` against
/// `Absent`.
#[test]
fn a_tagged_spelling_is_not_re_decided_by_what_happens_to_exist() {
  assert!(
    matches!(
      land("s59", only(&["issue"]), &intentsvcs::id::NoRecords),
      Landing::Root(Unlanded::Absent { kind, .. }) if kind == "thread"
    ),
    "`s59` names a thread; the thread is missing, which is ABSENT rather than a resolution to the issue"
  );
}

/// **EVERY ENTITY `view_for` GIVES AN ITEM VIEW REBUILDS FROM THAT VIEW.** The
/// TUI editor holds a kind and an id and has to get back to an address; this
/// holds the two directions together so neither grows an arm the other lacks.
#[test]
fn an_item_view_round_trips_to_the_entity_it_came_from() {
  for entity in [
    Entity::Thread {
      id: "ST0059".to_string(),
    },
    Entity::Issue {
      id: "0059".to_string(),
    },
  ] {
    let view = intentsvcs::nav::view_for(&entity).expect("both forms have item views");
    assert_eq!(
      intentsvcs::nav::entity_for_item(&view)
        .expect("an item view reads")
        .as_ref(),
      Some(&entity),
      "the inverse must return the entity the view was built from"
    );
  }

  // A view that is not an item has no entity to rebuild, and saying so is not
  // the same as failing.
  assert_eq!(
    intentsvcs::nav::entity_for_item(&View::Collection {
      kind: "thread".to_string()
    }),
    Ok(None)
  );
}

/// Issue 0553: `intent:///threads/ST0001/wp/02` and `.../wp/2` both name work
/// package 02, and the `wps` rows are named by the package's stored id, so the
/// view carries that id whichever spelling the address was written in (ST0095
/// WP-04; until then the rows were named by the bare sequence, `2`).
#[test]
fn a_zero_padded_wp_address_lands_on_the_row_its_descent_names() {
  let row = Some(View::Child {
    kind: "thread".to_string(),
    id: "ST0001".to_string(),
    field: "wps".to_string(),
    item: crate::common::wp(2).stored(),
  });
  let padded = intentsvcs::nav::view_for(&Entity::Wp {
    thread: "ST0001".to_string(),
    wp: intentsvcs::id::address_segment("02").expect("a package segment"),
  });
  let bare = intentsvcs::nav::view_for(&Entity::Wp {
    thread: "ST0001".to_string(),
    wp: intentsvcs::id::address_segment("2").expect("a package segment"),
  });
  assert_eq!(
    padded, row,
    "the zero-padded spelling lands on the package's row"
  );
  assert_eq!(bare, row, "the bare spelling lands on the same row");
}

/// ST0086: `/estate/status`, the page's address, is the estate itself, and a
/// bare `/estate` parses to it too. STae4f787: the estate has two pages, so the
/// status page's own path is the address hv named for it, and one builder
/// gives the page's URL.
// STae4f787 AT-2da9d89a.1: the arm below.
#[test]
fn the_estate_page_address_is_the_estate_view() {
  assert_eq!(View::parse("/estate/status"), Some(View::Estate));
  assert_eq!(View::parse("/estate"), Some(View::Estate));
  assert_eq!(View::Estate.path(), "/estate/status");
  assert_eq!(View::parse("/estate/todo"), Some(View::EstateTodo));
}

/// STae4f787: the last segment of each estate page's path line links to the
/// other page, as hv asked ("status" to "todo" and back), and a view that is
/// not an estate page has no path line.
// STae4f787 AT-2da9d89a.2: the arm below.
#[test]
fn each_estate_page_links_to_the_other() {
  let line = |view: &View| intentsvcs::nav::path_line(view).map(|l| (l.item, l.next.path));
  assert_eq!(
    line(&View::Estate),
    Some(("status".to_string(), "/estate/todo".to_string()))
  );
  assert_eq!(
    line(&View::EstateTodo),
    Some(("todo".to_string(), "/estate/status".to_string()))
  );
  assert_eq!(line(&View::Outstanding), None);
}
