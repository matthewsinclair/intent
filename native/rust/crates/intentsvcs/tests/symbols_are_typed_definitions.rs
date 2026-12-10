//! AT-01.1 / AC-01.1, AC-01.2 and AT-01.3 / AC-01.3 (ST0076 WP-01): a
//! definition carries what it IS, where it sits and its arity, a definition's
//! own name is never a reference to it, and a store an older extractor wrote is
//! re-extracted rather than mixed.

use crate::common::Fixture;
use intentsvcs::index::symbols::{EXTRACTOR_VERSION, Symbol, SymbolKind, symbols_of};

/// One definition, as a tuple a failure message reads at a glance.
type Typed<'a> = (
  &'a str,
  &'a str,
  Option<&'a str>,
  Option<&'a str>,
  Option<&'a str>,
  Option<u32>,
  Option<u32>,
);

fn typed(rows: &[Symbol]) -> Vec<Typed<'_>> {
  rows
    .iter()
    .filter(|s| s.kind == SymbolKind::Def)
    .map(|s| {
      (
        s.name.as_str(),
        s.subkind.as_str(),
        s.container.as_deref(),
        s.container_kind.as_deref(),
        s.trait_name.as_deref(),
        s.arity,
        s.arity_min,
      )
    })
    .collect()
}

#[test]
fn rust_definitions_carry_their_kind_container_and_arity() {
  let src = b"mod store {
  pub struct Address {
    host: String,
  }
  pub enum AddressError {
    Refused { code: u16 },
  }
  impl Address {
    pub fn is_local(&self) -> bool { true }
    pub fn new(host: String, #[allow(unused)] port: u16) -> Self { todo!() }
  }
  impl<T> Resolve for Address {
    fn resolve(&self, with: T) {}
  }
  pub trait Resolve {
    fn resolve(&self, with: u8);
  }
  pub const LIMIT: u8 = 1;
  static SEEN: u8 = 0;
  pub type Port = u16;
  macro_rules! here { () => {} }
  mod inner {
    fn helper(a: u8, b: u8) {}
  }
}
fn top() {}
";
  let rows =
    symbols_of("rust", "src/store.rs", src).expect("the rust grammar is in the default build");
  let got = typed(&rows);
  let expected: Vec<Typed<'_>> = vec![
    ("store", "module", None, None, None, None, None),
    (
      "Address",
      "struct",
      Some("store"),
      Some("module"),
      None,
      None,
      None,
    ),
    (
      "host",
      "field",
      Some("Address"),
      Some("struct"),
      None,
      None,
      None,
    ),
    (
      "AddressError",
      "enum",
      Some("store"),
      Some("module"),
      None,
      None,
      None,
    ),
    (
      "Refused",
      "variant",
      Some("AddressError"),
      Some("enum"),
      None,
      None,
      None,
    ),
    (
      "code",
      "field",
      Some("Refused"),
      Some("variant"),
      None,
      None,
      None,
    ),
    (
      "is_local",
      "method",
      Some("Address"),
      Some("impl"),
      None,
      Some(0),
      Some(0),
    ),
    (
      "new",
      "assoc_fn",
      Some("Address"),
      Some("impl"),
      None,
      Some(2),
      Some(2),
    ),
    (
      "resolve",
      "method",
      Some("Address"),
      Some("impl"),
      Some("Resolve"),
      Some(1),
      Some(1),
    ),
    (
      "Resolve",
      "trait",
      Some("store"),
      Some("module"),
      None,
      None,
      None,
    ),
    (
      "resolve",
      "method",
      Some("Resolve"),
      Some("trait"),
      None,
      Some(1),
      Some(1),
    ),
    (
      "LIMIT",
      "const",
      Some("store"),
      Some("module"),
      None,
      None,
      None,
    ),
    (
      "SEEN",
      "static",
      Some("store"),
      Some("module"),
      None,
      None,
      None,
    ),
    (
      "Port",
      "type",
      Some("store"),
      Some("module"),
      None,
      None,
      None,
    ),
    (
      "here",
      "macro",
      Some("store"),
      Some("module"),
      None,
      None,
      None,
    ),
    (
      "inner",
      "module",
      Some("store"),
      Some("module"),
      None,
      None,
      None,
    ),
    (
      "helper",
      "function",
      Some("store::inner"),
      Some("module"),
      None,
      Some(2),
      Some(2),
    ),
    ("top", "function", None, None, None, Some(0), Some(0)),
  ];
  assert_eq!(got, expected, "{rows:#?}");
  assert!(rows.iter().all(|s| s.level == 1 && s.qualifier.is_none()));
}

#[test]
fn elixir_definitions_keep_def_defp_and_defmacro_apart() {
  let src = b"defmodule Intent.Store do
  defmodule Rows do
    defstruct [:path]
    def open(path, mode \\\\ :read) when is_binary(path), do: {path, mode}
    def open(nil), do: nil
    defp count, do: 0
  end
  defmacro trace(expr) do
    expr
  end
  defguard is_row(term) when is_map(term)
  defdelegate fetch(key), to: Rows
end
";
  let rows = symbols_of("elixir", "lib/intent/store.ex", src)
    .expect("the elixir grammar is in the default build");
  let got = typed(&rows);
  let expected: Vec<Typed<'_>> = vec![
    ("Intent.Store", "module", None, None, None, None, None),
    (
      "Rows",
      "module",
      Some("Intent.Store"),
      Some("module"),
      None,
      None,
      None,
    ),
    (
      "Intent.Store.Rows",
      "struct",
      Some("Intent.Store.Rows"),
      Some("module"),
      None,
      None,
      None,
    ),
    (
      "open",
      "def",
      Some("Intent.Store.Rows"),
      Some("module"),
      None,
      Some(2),
      Some(1),
    ),
    (
      "open",
      "def",
      Some("Intent.Store.Rows"),
      Some("module"),
      None,
      Some(1),
      Some(1),
    ),
    (
      "count",
      "defp",
      Some("Intent.Store.Rows"),
      Some("module"),
      None,
      Some(0),
      Some(0),
    ),
    (
      "trace",
      "defmacro",
      Some("Intent.Store"),
      Some("module"),
      None,
      Some(1),
      Some(1),
    ),
    (
      "is_row",
      "defguard",
      Some("Intent.Store"),
      Some("module"),
      None,
      Some(1),
      Some(1),
    ),
    (
      "fetch",
      "defdelegate",
      Some("Intent.Store"),
      Some("module"),
      None,
      Some(1),
      Some(1),
    ),
  ];
  assert_eq!(got, expected, "{rows:#?}");
  let refs: Vec<&str> = rows
    .iter()
    .filter(|s| s.kind == SymbolKind::Ref)
    .map(|s| s.name.as_str())
    .collect();
  for syntax in [
    "defmodule",
    "def",
    "defp",
    "defstruct",
    "defmacro",
    "defguard",
    "defdelegate",
  ] {
    assert!(
      !refs.contains(&syntax),
      "`{syntax}` is syntax, not a reference: {refs:?}"
    );
  }
}

/// The 1-based line of the first line of `src` that holds `needle`.
fn line_of(src: &str, needle: &str) -> u32 {
  let index = src
    .lines()
    .position(|line| line.contains(needle))
    .expect("the fixture holds the text");
  u32::try_from(index).expect("a fixture line fits a u32") + 1
}

/// A Swift file with each kind of type, the members of each, a protocol's
/// requirements, an extension, and a constant in a function body.
const SWIFT: &str = "import Foundation

@MainActor @Observable
final class ProjectService {
  static let shared = ProjectService()
  private var poller: Task<Void, Never>?

  init() {}

  func refresh() async {
    let json = \"{}\"
    print(json)
  }

  subscript(index: Int) -> Int { index }

  deinit {}
}

struct Envelope: Decodable {
  let data: [String]
  enum Kind { case full }
}

enum Mode {
  case on, off
  var label: String { \"x\" }
}

actor Counter {
  var count = 0
}

protocol Polling {
  associatedtype Item
  var isPolling: Bool { get }
  func startPolling()
  init(name: String)
}

extension ProjectService: Polling {
  func startPolling() {}
}

typealias Handler = () -> Void

let defaultName = \"intent\"

func main() {
  let local = 1
  print(local)
}
";

/// Issues I85e1516 and I438d73c: a Swift type's subkind is the keyword that
/// declares it, each member is in its type at its own lines, and a constant in
/// a function body is not a definition.
#[test]
fn swift_definitions_carry_their_kind_container_and_own_lines() {
  let rows = symbols_of("swift", "Sources/ProjectService.swift", SWIFT.as_bytes())
    .expect("the swift grammar is in the default build");
  let mut got = typed(&rows);
  got.sort_unstable();
  let member = |name, subkind, container, kind| -> Typed<'static> {
    (name, subkind, Some(container), Some(kind), None, None, None)
  };
  let top = |name, subkind| -> Typed<'static> { (name, subkind, None, None, None, None, None) };
  let mut expected = vec![
    top("ProjectService", "class"),
    member("shared", "property", "ProjectService", "class"),
    member("poller", "property", "ProjectService", "class"),
    member("init", "init", "ProjectService", "class"),
    member("refresh", "method", "ProjectService", "class"),
    member("subscript", "subscript", "ProjectService", "class"),
    member("deinit", "deinit", "ProjectService", "class"),
    top("Envelope", "struct"),
    member("data", "property", "Envelope", "struct"),
    member("Kind", "enum", "Envelope", "struct"),
    // A type container is its own name, as a Rust trait in a module is.
    member("full", "case", "Kind", "enum"),
    top("Mode", "enum"),
    member("on", "case", "Mode", "enum"),
    member("off", "case", "Mode", "enum"),
    member("label", "property", "Mode", "enum"),
    top("Counter", "actor"),
    member("count", "property", "Counter", "actor"),
    top("Polling", "protocol"),
    member("Item", "associatedtype", "Polling", "protocol"),
    member("isPolling", "property", "Polling", "protocol"),
    member("startPolling", "method", "Polling", "protocol"),
    member("init", "init", "Polling", "protocol"),
    member("startPolling", "method", "ProjectService", "extension"),
    top("Handler", "typealias"),
    top("defaultName", "variable"),
    top("main", "function"),
  ];
  expected.sort_unstable();
  assert_eq!(got, expected, "{rows:#?}");
  let def = |name: &str| {
    rows
      .iter()
      .find(|s| s.kind == SymbolKind::Def && s.name == name)
      .unwrap_or_else(|| panic!("`{name}` is a definition"))
  };
  let refresh = def("refresh");
  assert_eq!(
    (refresh.span.start_line, refresh.span.end_line),
    (
      line_of(SWIFT, "func refresh"),
      line_of(SWIFT, "print(json)") + 1
    ),
    "a method spans its own lines, not its type's"
  );
  let service = def("ProjectService");
  assert_eq!(
    service.name_at.map(|at| at.line),
    Some(line_of(SWIFT, "final class ProjectService")),
    "the name is on the declaration's line, after its attributes"
  );
  assert!(
    rows.iter().all(|s| s.kind == SymbolKind::Def),
    "Swift gives definitions only"
  );
}

/// **A FILE AN OLDER EXTRACTOR WROTE IS RE-EXTRACTED BY THE NEXT RECONCILE.**
/// Its symbols are wiped to the pre-rung shape and its version cleared, which
/// is what a store migrated to rung 28 holds.
#[test]
fn a_file_an_older_extractor_wrote_is_extracted_again() {
  let fx = Fixture::new();
  std::fs::create_dir_all(fx.root().join("src")).expect("src");
  std::fs::write(
    fx.root().join("src/lib.rs"),
    "pub struct Address;\nimpl Address {\n  pub fn is_local(&self) -> bool { true }\n}\n",
  )
  .expect("lib");
  let mut f = fx.facade_on_disk();
  f.index_rebuild().expect("the index builds");
  let db = || rusqlite::Connection::open(fx.project().db_path()).expect("store");
  let version = || -> Option<i64> {
    db()
      .query_row(
        "SELECT symbols_version FROM index_file WHERE path = 'src/lib.rs'",
        [],
        |r| r.get(0),
      )
      .expect("the file is indexed")
  };
  assert_eq!(version(), Some(EXTRACTOR_VERSION));

  db()
    .execute_batch(
      "UPDATE index_file SET symbols_version = NULL WHERE path = 'src/lib.rs';
       UPDATE symbols SET subkind = '' WHERE path = 'src/lib.rs';",
    )
    .expect("age the file");
  f.index_refresh(None).expect("the reconcile runs");

  assert_eq!(
    version(),
    Some(EXTRACTOR_VERSION),
    "the file was not re-extracted"
  );
  let untyped: i64 = db()
    .query_row(
      "SELECT count(*) FROM symbols WHERE path = 'src/lib.rs' AND subkind = ''",
      [],
      |r| r.get(0),
    )
    .expect("count");
  assert_eq!(untyped, 0, "rows of the old shape survived beside the new");
}

/// **A DEFINITION'S OWN NAME IS NEVER A REFERENCE TO IT.** A `def` head with
/// parentheses has the shape of a call and a module's name is an alias, so a
/// broad reference pattern matches both; left in, every Elixir function and
/// module reads as referenced where it is defined. `defimpl`'s `for:` target
/// and an alias in a body are still references.
#[test]
fn an_elixir_definition_is_never_a_reference_to_itself() {
  let src = b"defmodule Intent.Store do
  def open(path) when is_binary(path), do: helper(path)
  defp helper(x), do: x
end
defimpl Inspect, for: Intent.Store do
  def inspect(store, _opts), do: Intent.Store.open(store)
end
";
  let rows =
    symbols_of("elixir", "lib/store.ex", src).expect("the elixir grammar is in the default build");
  let at = |kind: SymbolKind| -> Vec<(&str, u32)> {
    rows
      .iter()
      .filter(|s| s.kind == kind)
      .map(|s| (s.name.as_str(), s.span.start_line))
      .collect()
  };
  let (defs, refs) = (at(SymbolKind::Def), at(SymbolKind::Ref));
  let own: Vec<_> = refs
    .iter()
    .filter(|(name, line)| defs.iter().any(|(d, l)| d == name && l == line))
    .collect();
  assert!(
    own.is_empty(),
    "definitions read as references: {own:?}\n{rows:#?}"
  );
  for written in [("helper", 2), ("Intent.Store", 5), ("open", 6)] {
    assert!(
      refs.contains(&written),
      "{written:?} is a reference: {refs:?}"
    );
  }
}

/// **A REFERENCE SPANS WHAT WAS WRITTEN.** An impl names its type and trait on
/// one line, and every surface prints a reference's span.
#[test]
fn an_impl_references_its_type_and_trait_on_the_line_it_names_them() {
  let src = b"impl Resolve
  for Address
{
  fn resolve(&self) {}
}
";
  let rows =
    symbols_of("rust", "src/lib.rs", src).expect("the rust grammar is in the default build");
  let refs: Vec<(&str, u32, u32)> = rows
    .iter()
    .filter(|s| s.kind == SymbolKind::Ref)
    .map(|s| (s.name.as_str(), s.span.start_line, s.span.end_line))
    .collect();
  for written in [("Resolve", 1, 1), ("Address", 2, 2)] {
    assert!(refs.contains(&written), "{written:?} missing from {refs:?}");
  }
}
