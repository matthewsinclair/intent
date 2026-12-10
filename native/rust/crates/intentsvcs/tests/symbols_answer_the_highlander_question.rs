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
            name_at: None,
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
            name_at: None,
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
  a_tree_with(
    &fx,
    "src/lib.rs",
    "pub fn assemble_widget() -> usize {\n  1\n}\n",
  );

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

/// A git tree that holds one file, so that a rebuild reads it.
#[cfg(feature = "lang-rust")]
fn a_tree_with(fx: &Fixture, path: &str, text: &str) {
  let ok = std::process::Command::new("git")
    .args(["init", "-q"])
    .current_dir(fx.root())
    .status()
    .expect("run git")
    .success();
  assert!(ok, "git init failed");
  std::fs::write(fx.root().join(".gitignore"), "").expect("gitignore");
  let file = fx.root().join(path);
  std::fs::create_dir_all(file.parent().expect("a file in a directory")).expect("mkdir");
  std::fs::write(file, text).expect("write");
}

/// Issue I4cd6f0a: two references to one name on one line are two hits at two
/// places. A hit's `at` is where its name starts, and its column counts
/// characters, so the `é` before the two calls is one column. The snippet is
/// the line the name is on.
#[cfg(feature = "lang-rust")]
#[test]
fn two_references_on_one_line_are_two_hits_at_two_places() {
  use intentsvcs::index::symbols::Position;
  let text = "pub fn cases() -> usize {\n  1\n}\n\npub fn twice() -> usize {\n  /* é */ cases() + cases()\n}\n";
  let fx = Fixture::new();
  a_tree_with(&fx, "src/lib.rs", text);
  let mut facade = fx.facade_on_disk();
  facade.index_rebuild().expect("rebuild");

  let answer = facade
    .context("cases", &SearchQuery::default())
    .expect("the context question answered");
  // Where each call starts, read off the text: its line from 1, and its column
  // from 1 in characters.
  let (row, written) = text
    .lines()
    .enumerate()
    .find(|(_, line)| line.contains("+ cases()"))
    .expect("the line with the two calls");
  let line = row as u32 + 1;
  let expected: Vec<Option<Position>> = written
    .match_indices("cases")
    .map(|(byte, _)| {
      Some(Position {
        line,
        column: written[..byte].chars().count() as u32 + 1,
      })
    })
    .collect();
  let references: Vec<&Hit> = answer
    .groups
    .iter()
    .flat_map(|g| g.hits.iter())
    .filter(|hit| hit.kind == HitKind::Ref && hit.span.is_some_and(|s| s.start_line == line))
    .collect();
  assert_eq!(
    references.iter().map(|hit| hit.at).collect::<Vec<_>>(),
    expected,
    "each call on the line is a hit at its own place: {answer:?}"
  );
  assert!(
    references.iter().all(|hit| hit.snippet == written.trim()),
    "each snippet is the line the name is on: {answer:?}"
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
    name_at: None,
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

/// Issue If4cf5a1: with `context`, `in` picks the definitions, so the one in
/// another container goes. A reference read at level 1 is a name match, and
/// it stays, though it sits outside the container.
#[test]
fn a_context_question_with_in_picks_the_definitions_and_keeps_the_calls() {
  let fx = Fixture::new();
  let def = |path: &str, container: &str| {
    parsed(
      path,
      "rust",
      "config",
      SymbolKind::Def,
      "method",
      2,
      Some(container),
    )
  };
  plant(
    &fx,
    &[
      ("policy.rs", "impl Policy {\n  fn config() {}\n}\n"),
      ("other.rs", "impl Other {\n  fn config() {}\n}\n"),
      (
        "host.rs",
        "impl Host {\n  fn run() { policy.config(); }\n}\n",
      ),
    ],
    &[
      def("policy.rs", "Policy"),
      def("other.rs", "Other"),
      parsed(
        "host.rs",
        "rust",
        "config",
        SymbolKind::Ref,
        "call",
        2,
        Some("Host"),
      ),
    ],
  );
  let answer = fx
    .facade_on_disk()
    .context(
      "config",
      &SearchQuery {
        container: Some("Policy".to_string()),
        ..SearchQuery::default()
      },
    )
    .expect("the context question answered");
  let mut hits: Vec<_> = answer
    .groups
    .iter()
    .flat_map(|g| g.hits.iter())
    .map(|h| (h.kind, h.path.as_str()))
    .collect();
  hits.sort_unstable_by_key(|(_, path)| *path);
  assert_eq!(
    hits,
    vec![(HitKind::Ref, "host.rs"), (HitKind::Def, "policy.rs")],
    "the picked definition and the call outside its container: {answer:?}"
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

/// Issue I46783aa, on the rows the real extractors write: a context question
/// by a qualified name finds the calls written with that qualifier and name,
/// and a question by a module's name alone finds each call's line once.
///
/// **THE ROWS ARE PARSED, NOT PLANTED**, because each arm is about what a
/// parser writes at a call: the call, with the path it was written through,
/// and beside it a reference named for the module or the type.
#[cfg(all(feature = "lang-rust", feature = "lang-elixir"))]
mod written_through {
  use super::*;

  /// A type, a method on it, and calls to the method through the imported
  /// type and through the crate's path, beside a call to another type's
  /// method of the same name.
  const STORE_RS: &str = "\
pub mod store {
  pub struct Store;

  impl Store {
    pub fn open() -> Self {
      Store
    }
  }
}

use store::Store;

pub struct Other;

impl Other {
  pub fn open() {}
}

pub fn first() {
  Store::open();
}

pub fn second() {
  crate::store::Store::open();
}

pub fn third() {
  Other::open();
}
";

  /// A module with one function.
  const LOG_TEXT_EX: &str = "\
defmodule Laksa.LogText do
  def render(text), do: text
end
";

  /// Calls to `render` through an alias and through the whole module name,
  /// beside a call to the `render` of another module.
  const PAGE_EX: &str = "\
defmodule Laksa.Page do
  alias Laksa.LogText

  def show(text) do
    LogText.render(text)
  end

  def whole(text), do: Laksa.LogText.render(text)

  def other(text), do: Laksa.Other.render(text)
end
";

  /// One hit of a context question: its kind, path, first line and name.
  type Row = (HitKind, String, u32, String);

  /// A project that declares rust and elixir, with `files` read by the real
  /// extractors.
  fn indexed(files: &[(&str, &str)]) -> Fixture {
    let fx = Fixture::new();
    let ok = std::process::Command::new("git")
      .args(["init", "-q"])
      .current_dir(fx.root())
      .status()
      .expect("run git")
      .success();
    assert!(ok, "git init failed");
    fx.write_file(".gitignore", "");
    fx.write_file(
      "intent/.config/config.json",
      "{\n  \"intent_version\": \"3.0.0\",\n  \"project_name\": \"Fixture\",\n  \"author\": \"dc\",\n  \"intent_dir\": \"intent\",\n  \"languages\": [\"rust\", \"elixir\"]\n}\n",
    );
    for (path, text) in files {
      fx.write_file(path, text);
    }
    fx.facade_on_disk().index_rebuild().expect("rebuild");
    fx
  }

  /// The number of the line of `text` that reads `written` once trimmed, so
  /// an arm names a line by what is written on it.
  fn line_of(text: &str, written: &str) -> u32 {
    let at = text
      .lines()
      .position(|line| line.trim() == written)
      .expect("the fixture holds the line");
    u32::try_from(at + 1).expect("a fixture's line number fits a u32")
  }

  /// The row for the line of `text` that reads `written`.
  fn row(kind: HitKind, path: &str, text: &str, written: &str, name: &str) -> Row {
    (
      kind,
      path.to_string(),
      line_of(text, written),
      name.to_string(),
    )
  }

  /// Each hit of a context question by `name`, in the answer's order.
  fn context_rows(fx: &Fixture, name: &str) -> Vec<Row> {
    fx.facade_on_disk()
      .context(name, &SearchQuery::default())
      .expect("the context question answered")
      .groups
      .into_iter()
      .flat_map(|group| group.hits)
      .map(|hit| {
        let line = hit.span.expect("a symbol's hit has a span").start_line;
        (hit.kind, hit.path, line, hit.name)
      })
      .collect()
  }

  /// cc's Rust arm: `Store::open` finds the method, the call through the
  /// imported type and the call through the crate's path, and not the method
  /// of another type.
  #[test]
  fn a_context_question_by_a_rust_path_finds_the_calls_written_through_it() {
    let fx = indexed(&[("src/lib.rs", STORE_RS)]);
    assert_eq!(
      context_rows(&fx, "Store::open"),
      vec![
        row(
          HitKind::Def,
          "src/lib.rs",
          STORE_RS,
          "pub fn open() -> Self {",
          "open"
        ),
        row(
          HitKind::Ref,
          "src/lib.rs",
          STORE_RS,
          "Store::open();",
          "open"
        ),
        row(
          HitKind::Ref,
          "src/lib.rs",
          STORE_RS,
          "crate::store::Store::open();",
          "open"
        ),
      ]
    );
  }

  /// cc's Elixir arm: `LogText.render` finds the function, the call written
  /// through the alias and the call written with the whole name, and not the
  /// `render` of another module.
  #[test]
  fn a_context_question_by_an_elixir_qualified_name_finds_the_call_through_its_alias() {
    let fx = indexed(&[("lib/log_text.ex", LOG_TEXT_EX), ("lib/page.ex", PAGE_EX)]);
    assert_eq!(
      context_rows(&fx, "LogText.render"),
      vec![
        row(
          HitKind::Def,
          "lib/log_text.ex",
          LOG_TEXT_EX,
          "def render(text), do: text",
          "render"
        ),
        row(
          HitKind::Ref,
          "lib/page.ex",
          PAGE_EX,
          "LogText.render(text)",
          "render"
        ),
        row(
          HitKind::Ref,
          "lib/page.ex",
          PAGE_EX,
          "def whole(text), do: Laksa.LogText.render(text)",
          "render"
        ),
      ]
    );
  }

  /// cc's guard: a question by the module's name alone finds the reference
  /// the index writes for the module at each call, and not the call beside
  /// it, so no line comes twice.
  #[test]
  fn a_context_question_by_a_module_name_finds_each_call_line_once() {
    let fx = indexed(&[("lib/log_text.ex", LOG_TEXT_EX), ("lib/page.ex", PAGE_EX)]);
    assert_eq!(
      context_rows(&fx, "LogText"),
      vec![
        row(
          HitKind::Def,
          "lib/log_text.ex",
          LOG_TEXT_EX,
          "defmodule Laksa.LogText do",
          "Laksa.LogText"
        ),
        row(
          HitKind::Ref,
          "lib/page.ex",
          PAGE_EX,
          "alias Laksa.LogText",
          "Laksa.LogText"
        ),
        row(
          HitKind::Ref,
          "lib/page.ex",
          PAGE_EX,
          "LogText.render(text)",
          "Laksa.LogText"
        ),
        row(
          HitKind::Ref,
          "lib/page.ex",
          PAGE_EX,
          "def whole(text), do: Laksa.LogText.render(text)",
          "Laksa.LogText"
        ),
      ]
    );
  }
}
