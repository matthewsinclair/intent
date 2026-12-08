//! AC-20.3 and AC-20.1's first half: `--kind def <name>` is answered from the
//! store, and a declared language's file names its symbols.
//!
//! **THE TWO ARMS ARE DELIBERATELY DRIVEN AT DIFFERENT DEPTHS**, because the
//! two claims are different. Whether the store answers the Highlander question
//! is true of every build; whether a file NAMES symbols depends on a grammar
//! being compiled in, and every `lang-*` feature is off until hv rules the
//! binary-size line. So the first arm plants rows and asks the question, and
//! the second is gated on the feature and runs in a build that carries the
//! grammar.

use crate::common;

use common::Fixture;
use intentsvcs::index::symbols::{Span, Symbol, SymbolKind};
use intentsvcs::search::{Hit, HitKind, SearchQuery, Tier};
use intentsvcs::store::Store;

/// AT-20.3.
#[test]
fn a_definition_is_answered_by_name_from_the_store() {
  let fx = Fixture::new();
  std::fs::write(fx.root().join("lib.rs"), "fn assemble_widget() {}\n").expect("write");

  {
    let mut store = Store::open(&fx.project().db_path()).expect("store");
    store
      .replace_symbols_for(
        &["lib.rs".to_string()],
        &[
          Symbol {
            path: "lib.rs".to_string(),
            lang: "rust",
            name: "assemble_widget".to_string(),
            kind: SymbolKind::Def,
            span: Span {
              start_line: 1,
              end_line: 1,
            },
            subkind: "function".to_string(),
            container: None,
            container_kind: None,
            trait_name: None,
            arity: Some(0),
            arity_min: Some(0),
            qualifier: None,
            level: 1,
          },
          Symbol {
            path: "lib.rs".to_string(),
            lang: "rust",
            name: "assemble_widget".to_string(),
            kind: SymbolKind::Ref,
            span: Span {
              start_line: 1,
              end_line: 1,
            },
            subkind: "call".to_string(),
            container: None,
            container_kind: None,
            trait_name: None,
            arity: Some(0),
            arity_min: Some(0),
            qualifier: None,
            level: 1,
          },
        ],
      )
      .expect("plant the rows a parse would have written");
  }

  let facade = fx.facade_on_disk();
  let answer = facade
    .search_all(
      "assemble_widget",
      &SearchQuery {
        kinds: vec![HitKind::Def],
        ..SearchQuery::default()
      },
    )
    .expect("the search answered");

  let structural = answer
    .groups
    .iter()
    .find(|g| g.tier == Tier::Structural)
    .expect("the structural tier is a group of its own");
  assert_eq!(
    structural.hits.len(),
    1,
    "`--kind def` answers with the definition and not the name-matched \
     reference beside it: {structural:?}"
  );
  let hit = &structural.hits[0];
  assert_eq!(hit.kind, HitKind::Def);
  assert_eq!(hit.name, "assemble_widget");
  assert_eq!(hit.path, "lib.rs");
  assert_eq!(hit.lang.as_deref(), Some("rust"));
  assert_eq!(
    hit.span.map(|s| s.start_line),
    Some(1),
    "the span survives because the file still holds the bytes that were parsed"
  );
  assert!(
    hit.snippet.contains("assemble_widget"),
    "and the line it names is shown: {hit:?}"
  );
}

/// AT-20.1, the first half: the hits exist for a language the project declares.
/// The second half -- a language absent from the array parses nothing -- is
/// ic's arm, and the row's note names it, because one criterion answered in two
/// files is one record or it is neither.
///
/// **GATED, BECAUSE EVERY GRAMMAR IS OFF UNTIL hv RULES THE SIZE LINE.** Run
/// with `--features lang-rust`; in a build without it there is no grammar and
/// the claim is not one this binary can make.
#[cfg(feature = "lang-rust")]
#[test]
fn a_declared_languages_file_names_its_symbols_through_the_index() {
  let fx = Fixture::new();
  let ok = std::process::Command::new("git")
    .args(["init", "-q"])
    .current_dir(fx.root())
    .status()
    .expect("run git")
    .success();
  assert!(ok, "git init failed");
  std::fs::write(fx.root().join(".gitignore"), "").expect("gitignore");
  std::fs::create_dir_all(fx.root().join("src")).expect("mkdir");
  std::fs::write(
    fx.root().join("src/lib.rs"),
    "pub fn assemble_widget() -> usize {\n  1\n}\n",
  )
  .expect("write");

  let mut facade = fx.facade_on_disk();
  facade.index_rebuild().expect("rebuild");

  let answer = facade
    .search_all(
      "assemble_widget",
      &SearchQuery {
        kinds: vec![HitKind::Def],
        ..SearchQuery::default()
      },
    )
    .expect("the search answered");
  let structural = answer
    .groups
    .iter()
    .find(|g| g.tier == Tier::Structural)
    .expect("the structural tier is a group of its own");
  assert_eq!(
    structural
      .hits
      .iter()
      .map(|h| h.path.as_str())
      .collect::<Vec<_>>(),
    vec!["src/lib.rs"],
    "the project declares rust and this build carries the grammar, so the file \
     names its definition: {answer:?}"
  );
}

/// One row as a parse writes it, with the facts the arms below ask about.
fn parsed(
  path: &str,
  lang: &'static str,
  name: &str,
  kind: SymbolKind,
  subkind: &str,
  line: u32,
  container: Option<&str>,
) -> Symbol {
  Symbol {
    path: path.to_string(),
    lang,
    name: name.to_string(),
    kind,
    span: Span {
      start_line: line,
      end_line: line,
    },
    subkind: subkind.to_string(),
    container: container.map(str::to_string),
    container_kind: None,
    trait_name: None,
    arity: None,
    arity_min: None,
    qualifier: None,
    level: 1,
  }
}

/// Writes each file and plants the rows a parse of them would have written,
/// so each hit's span survives.
fn plant(fx: &Fixture, files: &[(&str, &str)], rows: &[Symbol]) {
  for (path, text) in files {
    std::fs::write(fx.root().join(path), text).expect("write");
  }
  let paths: Vec<String> = files.iter().map(|(path, _)| path.to_string()).collect();
  Store::open(&fx.project().db_path())
    .expect("store")
    .replace_symbols_for(&paths, rows)
    .expect("plant the rows a parse would have written");
}

/// The structural tier's hits for `--kind def <query>`.
fn definitions_named(fx: &Fixture, query: &str) -> Vec<Hit> {
  fx.facade_on_disk()
    .search_all(
      query,
      &SearchQuery {
        kinds: vec![HitKind::Def],
        ..SearchQuery::default()
      },
    )
    .expect("the search answered")
    .groups
    .into_iter()
    .find(|g| g.tier == Tier::Structural)
    .expect("the structural tier is a group of its own")
    .hits
}

/// Issue Id8c1962: Elixir writes a module's whole dotted name as its symbol's
/// name, and a def question by its last segment finds it.
#[test]
fn a_definition_is_answered_by_its_last_segment() {
  let fx = Fixture::new();
  plant(
    &fx,
    &[(
      "bad.exs",
      "defmodule ImplTrueOnCallbacks.BadExample do\nend\n",
    )],
    &[parsed(
      "bad.exs",
      "elixir",
      "ImplTrueOnCallbacks.BadExample",
      SymbolKind::Def,
      "module",
      1,
      None,
    )],
  );
  let hits = definitions_named(&fx, "BadExample");
  assert_eq!(
    hits.iter().map(|h| h.name.as_str()).collect::<Vec<_>>(),
    vec!["ImplTrueOnCallbacks.BadExample"],
    "`BadExample` is the module's last segment: {hits:?}"
  );
}

/// Issue Id8c1962: a module nested in another is a row named by its own
/// segment in the outer module's container, and a def question by its whole
/// dotted name finds it.
#[test]
fn a_nested_definition_is_answered_by_its_whole_name() {
  let fx = Fixture::new();
  plant(
    &fx,
    &[(
      "bad.exs",
      "defmodule ModuleHighlander.BadExample do\n  defmodule Accounts do\n  end\nend\n",
    )],
    &[
      parsed(
        "bad.exs",
        "elixir",
        "ModuleHighlander.BadExample",
        SymbolKind::Def,
        "module",
        1,
        None,
      ),
      parsed(
        "bad.exs",
        "elixir",
        "Accounts",
        SymbolKind::Def,
        "module",
        2,
        Some("ModuleHighlander.BadExample"),
      ),
    ],
  );
  let hits = definitions_named(&fx, "ModuleHighlander.BadExample.Accounts");
  assert_eq!(
    hits
      .iter()
      .map(|h| (h.name.as_str(), h.span.map(|s| s.start_line)))
      .collect::<Vec<_>>(),
    vec![("Accounts", Some(2))],
    "the container and the name joined are the module's whole name: {hits:?}"
  );
}

/// Issue Id8c1962: a Rust method is a row named by its own name in the impl's
/// container, and a def question by its `::` path finds it.
#[test]
fn a_rust_method_is_answered_by_its_path() {
  let fx = Fixture::new();
  plant(
    &fx,
    &[(
      "errors.rs",
      "impl errors::AddressError {\n  fn new() {}\n}\n",
    )],
    &[parsed(
      "errors.rs",
      "rust",
      "new",
      SymbolKind::Def,
      "method",
      2,
      Some("errors::AddressError"),
    )],
  );
  let hits = definitions_named(&fx, "AddressError::new");
  assert_eq!(
    hits
      .iter()
      .map(|h| (h.name.as_str(), h.span.map(|s| s.start_line)))
      .collect::<Vec<_>>(),
    vec![("new", Some(2))],
    "the container and the name joined with `::` end with the path asked: {hits:?}"
  );
}

/// Issue Id8c1962: a context question by a module's last segment finds its
/// definition and the references written with its whole name.
#[test]
fn a_context_question_by_a_last_segment_finds_the_definition_and_its_references() {
  let fx = Fixture::new();
  plant(
    &fx,
    &[
      ("log_text.ex", "defmodule Laksa.LogText do\nend\n"),
      (
        "render.ex",
        "defmodule Laksa.Render do\n  alias Laksa.LogText\nend\n",
      ),
    ],
    &[
      parsed(
        "log_text.ex",
        "elixir",
        "Laksa.LogText",
        SymbolKind::Def,
        "module",
        1,
        None,
      ),
      parsed(
        "render.ex",
        "elixir",
        "Laksa.Render",
        SymbolKind::Def,
        "module",
        1,
        None,
      ),
      parsed(
        "render.ex",
        "elixir",
        "Laksa.LogText",
        SymbolKind::Ref,
        "alias",
        2,
        Some("Laksa.Render"),
      ),
    ],
  );
  let answer = fx
    .facade_on_disk()
    .context("LogText", &SearchQuery::default())
    .expect("the context question answered");
  assert_eq!(
    answer
      .groups
      .iter()
      .flat_map(|g| g.hits.iter())
      .map(|h| (h.kind, h.path.as_str(), h.name.as_str()))
      .collect::<Vec<_>>(),
    vec![
      (HitKind::Def, "log_text.ex", "Laksa.LogText"),
      (HitKind::Ref, "render.ex", "Laksa.LogText"),
    ],
    "the definition and its alias, and not the module the alias sits in: {answer:?}"
  );
}

/// Issue Id8c1962's limit: a part of a segment is not a name, so `Text` finds
/// no `Laksa.LogText`. The read narrows to every name that holds the asked
/// text, and the rule must still judge each row.
#[test]
fn a_part_of_a_segment_answers_nothing() {
  let fx = Fixture::new();
  plant(
    &fx,
    &[("log_text.ex", "defmodule Laksa.LogText do\nend\n")],
    &[parsed(
      "log_text.ex",
      "elixir",
      "Laksa.LogText",
      SymbolKind::Def,
      "module",
      1,
      None,
    )],
  );
  let hits = definitions_named(&fx, "Text");
  assert!(
    hits.is_empty(),
    "`Text` is only a part of the segment `LogText`: {hits:?}"
  );
}

/// Issue Id8c1962, in cc's order: a symbol whose own name is the asked text
/// comes before the longer names that end with it, whatever their paths.
#[test]
fn an_exact_name_is_answered_before_the_names_that_end_with_it() {
  let fx = Fixture::new();
  plant(
    &fx,
    &[
      ("a.ex", "defmodule Laksa.Store do\nend\n"),
      ("store.rs", "pub struct Store;\n"),
    ],
    &[
      parsed(
        "a.ex",
        "elixir",
        "Laksa.Store",
        SymbolKind::Def,
        "module",
        1,
        None,
      ),
      parsed(
        "store.rs",
        "rust",
        "Store",
        SymbolKind::Def,
        "struct",
        1,
        None,
      ),
    ],
  );
  let hits = definitions_named(&fx, "Store");
  assert_eq!(
    hits.iter().map(|h| h.name.as_str()).collect::<Vec<_>>(),
    vec!["Store", "Laksa.Store"],
    "the exact name first, though its path sorts after the other's: {hits:?}"
  );
}
