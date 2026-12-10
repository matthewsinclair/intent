//! **SYMBOLS COME FROM A QUERY PER GRAMMAR, AND NOTHING PER-LANGUAGE IS
//! WRITTEN IN RUST HERE.**
//!
//! Every maintained tree-sitter grammar ships a tagging query naming its
//! definitions and references -- the convention `ctags`-style tools already
//! consume -- and Lua is read through its own. **Rust and Elixir are
//! read through Intent's own** (`queries/rust.scm`, `queries/elixir.scm`), on
//! hv's ruling of 2026-09-16 that the index is typed (ST0076, reversing AC-20.2
//! for those two): a definition's kind, its container and its arity are in no
//! grammar's tags query. **Shell is read through Intent's own too**
//! (`queries/shell.scm`), on hv's ruling of 2026-12-08 (ST4ef9a52, decision
//! (a)): `tree-sitter-bash` ships no tags query at all. **So is Swift**
//! (`queries/swift.scm`), on hv decision 218 of 2026-12-10 (issues I85e1516
//! and I438d73c): its grammar's query gave each member its type's span, named
//! a constant in a body a property, and called every type a class. What stays
//! true is the split: **everything a language
//! knows is in its query file, in one capture vocabulary this module reads the
//! same way for every grammar**, so there is still no per-language branch here
//! for the next person to forget.
//!
//! **PURE OVER BYTES.** No store, no disk, no clock: the caller hands over the
//! bytes it already has and gets rows back. So the whole module is driven from
//! fixture strings, and the walk that decides WHICH files to hand over lives
//! where the corpus does.
//!
//! **A `Ref` IS A NAME-MATCHED OCCURRENCE AND THE TYPE SAYS SO** (AC-20.5).
//! Without type resolution nothing here can say *caller*, and a surface that
//! said it would be the confident wrong answer this estate refuses. The word
//! travels with the type rather than being remembered at each rendering.

/// One symbol: a definition or a name-matched reference, and where it sits.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Symbol {
  /// Project-relative, as the caller named it.
  pub path: String,
  /// The language whose grammar produced this row.
  pub lang: &'static str,
  pub name: String,
  pub kind: SymbolKind,
  pub span: Span,
  /// Where the name starts (issue I4cd6f0a): two references on one line share
  /// a span and differ here. A row whose name comes from its container starts
  /// where the row's own node does. `None` only on a row written before the
  /// store carried it.
  pub name_at: Option<Position>,
  /// What the row IS, in the language's own vocabulary (ST0076's design):
  /// `method`, `struct`, `defp`, `call`. Empty only on a row written before
  /// the schema carried it.
  pub subkind: String,
  /// The enclosing impl, trait, type or module, named from the file's own
  /// syntax; `None` at the top of a file.
  pub container: Option<String>,
  /// What the container is: `impl`, `trait`, `module`, `struct` and so on.
  pub container_kind: Option<String>,
  /// The trait an enclosing `impl Trait for Type` implements.
  pub trait_name: Option<String>,
  /// The parameter count, where the language has one.
  pub arity: Option<u32>,
  /// The count without the parameters that carry a default; equal to `arity`
  /// where the language has no defaults.
  pub arity_min: Option<u32>,
  /// The path a qualified reference was written with (level 2).
  pub qualifier: Option<String>,
  /// Where the answer came from: 1 a definition or an unqualified syntax
  /// reference, 2 a qualified syntax reference, 3 resolved.
  pub level: u8,
}

/// **TWO VALUES, AND IT IS AN ENUM RATHER THAN A STRING BECAUSE THE SECOND ONE
/// IS A CLAIM THAT IS EASY TO OVERSTATE.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SymbolKind {
  /// A definition: the grammar's `@definition.*` captures.
  Def,
  /// **A NAME-MATCHED OCCURRENCE.** The grammar's `@reference.*` captures say
  /// this identifier appears here; nothing in this module resolves it to the
  /// definition it names, so it is never a *call* and never a *caller*.
  Ref,
}

impl SymbolKind {
  pub fn as_str(self) -> &'static str {
    match self {
      SymbolKind::Def => "def",
      SymbolKind::Ref => "ref",
    }
  }
}

/// A 1-indexed, inclusive line range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Span {
  pub start_line: u32,
  pub end_line: u32,
}

/// **A PLACE IN A FILE: A LINE AND A COLUMN, EACH FROM 1, AND THE COLUMN COUNTS
/// CHARACTERS** (issue I4cd6f0a). A character is a Unicode scalar value, so
/// `é` is one column and a tab is one column.
///
/// It is the `at` of a hit in the search envelope, so it is read back as well
/// as written.
#[derive(
  Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct Position {
  pub line: u32,
  pub column: u32,
}

impl Position {
  /// Where `node` starts in `file`, the bytes it was parsed from.
  ///
  /// **tree-sitter COUNTS A COLUMN IN BYTES**, and each multi-byte character
  /// before the node would add to it. So the column counts the characters
  /// from the start of the line to the node.
  fn of(node: tree_sitter::Node<'_>, file: &[u8]) -> Self {
    let point = node.start_position();
    let start = node.start_byte();
    let before = file
      .get(start.saturating_sub(point.column)..start)
      .unwrap_or_default();
    Self {
      line: point.row as u32 + 1,
      column: String::from_utf8_lossy(before).chars().count() as u32 + 1,
    }
  }
}

/// Why a parse produced nothing.
///
/// **AN ABSENT ANSWER IS NEVER AN EMPTY ONE** (`IN-AG-NO-SILENT-001`, and the
/// estate's dominant defect class). A file with no symbols and a language this
/// binary cannot parse both yield no rows, and a caller that cannot tell them
/// apart reports "nothing here" for a grammar that was never compiled in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoSymbols {
  /// This build carries no grammar for that language. The feature naming it is
  /// in the message, because the fix is a build flag and nothing else.
  NoGrammar { lang: String, feature: String },
  /// The grammar is here and the bytes would not parse as that language.
  Unparsable { lang: String },
  /// **THE GRAMMAR IS COMPILED IN AND SHIPS NO TAGS QUERY**, so there is
  /// nothing for this module to run and no symbols to return.
  ///
  /// It is its own variant because the three answers send a reader to three
  /// different places: a build flag, a broken file, and **a grammar with no
  /// tags query and no query of Intent's own**, which no amount of re-running
  /// changes. No grammar in this build is that case: Intent writes the query
  /// for each grammar that ships none, as it does for shell (ST4ef9a52,
  /// decision (a)).
  NoTagsQuery { lang: String },
}

impl std::fmt::Display for NoSymbols {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      NoSymbols::NoGrammar { lang, feature } => write!(
        f,
        "this build carries no `{lang}` grammar -- it is behind the `{feature}` feature"
      ),
      NoSymbols::Unparsable { lang } => {
        write!(f, "these bytes do not parse as `{lang}`")
      }
      NoSymbols::NoTagsQuery { lang } => write!(
        f,
        "the `{lang}` grammar ships no tags query, so it names no symbols"
      ),
    }
  }
}

impl NoSymbols {
  /// The stored and reported spelling of this reason, from [`reason`].
  pub fn reason(&self) -> &'static str {
    match self {
      NoSymbols::NoGrammar { .. } => reason::NO_GRAMMAR,
      NoSymbols::Unparsable { .. } => reason::UNPARSABLE,
      NoSymbols::NoTagsQuery { .. } => reason::NO_TAGS_QUERY,
    }
  }
}

/// Why the index names no symbols, or not all of them, in a file of a source
/// language (issue 0548, ST4ef9a52 WP 8d3b94c2).
///
/// **ONE HOME FOR EACH SPELLING.** `index_file.unindexed_reason` stores them,
/// [`Readiness::as_str`] reports the two that are facts about the build, and
/// each answer's `unindexed` entries carry them.
pub mod reason {
  /// This build carries no grammar for the language.
  pub const NO_GRAMMAR: &str = "no-grammar";
  /// The grammar ships no tags query, so it names nothing.
  pub const NO_TAGS_QUERY: &str = "no-tags-query";
  /// The project does not declare the language, so the reconcile did not
  /// parse the file.
  pub const NOT_DECLARED: &str = "not-declared";
  /// The grammar gave no tree for the bytes.
  pub const UNPARSABLE: &str = "unparsable";
  /// The tree has an error node, so the index holds only part of the file's
  /// symbols.
  pub const PARSE_ERRORS: &str = "parse-errors";
}

/// Every language this module knows a NAME for, and the feature that carries
/// its grammar.
///
/// **THE ROSTER IS DECLARED ONCE AND IS NOT CONDITIONAL.** A `#[cfg]`-gated
/// list would make an uncompiled language indistinguishable from an unknown
/// one, and those are different answers: one is a build flag, the other is a
/// language nothing supports. The `cfg` lives at the parse, where the grammar
/// actually is.
pub const LANGUAGES: &[(&str, &str)] = &[
  ("rust", "lang-rust"),
  ("elixir", "lang-elixir"),
  ("swift", "lang-swift"),
  ("lua", "lang-lua"),
  // `shell` is the name a project's `languages` array carries; bash is the
  // grammar, and the shell rules are written against bash's syntax.
  ("shell", "lang-bash"),
];

/// The feature carrying a language's grammar, or `None` for a language no
/// grammar is declared for at all.
pub fn feature_of(lang: &str) -> Option<&'static str> {
  LANGUAGES
    .iter()
    .find(|(name, _)| *name == lang)
    .map(|(_, feature)| *feature)
}

/// What this build can do for a language, asked WITHOUT parsing anything.
///
/// **THE THREE ANSWERS SEND A READER TO THREE DIFFERENT PLACES**, which is
/// [`NoSymbols`]'s reason restated as a property of the build rather than of a
/// file: a build flag, an upstream grammar that has not written a tags query,
/// and a language nothing here supports. `intent index status` reports it per
/// declared language, so a project whose `shell` files name no symbols reads
/// why instead of reading nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Readiness {
  /// A grammar is compiled in and it ships a tags query.
  Ready,
  /// The roster names a grammar for this language and this build does not
  /// carry it. The feature is the whole of the fix.
  NoGrammar { feature: &'static str },
  /// The grammar is compiled in and has no query, so it names nothing. No
  /// grammar in this build is that case (see [`NoSymbols::NoTagsQuery`]).
  NoTagsQuery,
  /// No grammar is declared for this language at all.
  Unknown,
}

impl Readiness {
  /// The stored and reported spelling.
  pub fn as_str(&self) -> &'static str {
    match self {
      Readiness::Ready => "ready",
      Readiness::NoGrammar { .. } => reason::NO_GRAMMAR,
      Readiness::NoTagsQuery => reason::NO_TAGS_QUERY,
      // Issue 0359: no grammar is declared for it, which is `no-grammar`;
      // `unknown` read as a lookup that failed.
      Readiness::Unknown => reason::NO_GRAMMAR,
    }
  }
}

/// Why the index names no symbols in any file of `lang`, whatever its bytes:
/// what this build lacks for the language, or that the project does not
/// declare it. `None` when the index parses the language's files.
///
/// **ONE RULE FOR THE RECONCILE AND FOR EACH ANSWER** (ST4ef9a52, WP
/// 8d3b94c2). The reconcile parses a file only where this is `None`, and an
/// answer asks it again, because the build and the declaration can change
/// after the file was read.
pub fn blind_to(lang: &str, declared: bool) -> Option<&'static str> {
  match readiness(lang) {
    Readiness::Ready if declared => None,
    Readiness::Ready => Some(reason::NOT_DECLARED),
    other => Some(other.as_str()),
  }
}

/// Why the index names no symbols, or not all of them, in one file of
/// `lang`, or `None` when it names them all (ST4ef9a52, the design's section
/// 4).
///
/// **THE BUILD AND THE DECLARATION ARE READ NOW, AND THE PARSE IS READ FROM
/// THE RECORD.** This build's grammar and the project's `languages` can change
/// after the read, so they are judged at the answer. Whether a tree had an
/// error node is known only to the read, so `recorded` is what the read wrote
/// ([`crate::index::Row::unindexed_reason`]).
///
/// **ONE RULE FOR EVERY ANSWER AND FOR `intent index status`** (WP 1e95293d),
/// so a search and the status report never disagree about a file.
pub fn reason_for<'a>(
  lang: &str,
  recorded: Option<&'a str>,
  declared: &[String],
) -> Option<&'a str> {
  blind_to(lang, declared.iter().any(|d| d == lang)).or(recorded)
}

/// What this build can do for a language.
pub fn readiness(lang: &str) -> Readiness {
  match grammar(lang).map(|g| g.query.is_some()) {
    Some(true) => Readiness::Ready,
    Some(false) => Readiness::NoTagsQuery,
    None => match feature_of(lang) {
      Some(feature) => Readiness::NoGrammar { feature },
      None => Readiness::Unknown,
    },
  }
}

/// The version of the extraction below, recorded per file on `index_file`
/// (ST0076). **A FILE WHOSE SYMBOLS AN OLDER EXTRACTOR WROTE IS RE-EXTRACTED**
/// by the next reconcile rather than left to mix silently with rows of another
/// shape. Raise it in the same change as anything that alters what a query or
/// this module emits. A new grammar version is such a change: version 11 is
/// tree-sitter-swift 0.7.4 (issue I96b6a0e). Version 12 records the lines of
/// each parse error, and ends the span of a definition that holds a fault and
/// a later definition before the earlier of the two (issues Ie56432d and
/// Ib010b04). Version 13 reads a zsh script with the zsh grammar (issue
/// I8b20ee7).
pub const EXTRACTOR_VERSION: i64 = 13;

/// The symbols in `bytes`, as the query for `lang` names them.
///
/// `path` is carried onto every row untouched: this module never interprets a
/// path, and the caller's spelling is the one every surface shows.
pub fn symbols_of(lang: &str, path: &str, bytes: &[u8]) -> Result<Vec<Symbol>, NoSymbols> {
  extract_symbols(lang, path, bytes).map(|extracted| extracted.symbols)
}

/// What one parse of a file named, and whether its tree has an error node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extracted {
  pub symbols: Vec<Symbol>,
  /// **A TREE WITH AN ERROR NODE STILL NAMES SYMBOLS, BUT NOT ALL OF THEM**
  /// (ST4ef9a52, WP 8d3b94c2). The rows outside the error are real, so they
  /// are kept, and the reconcile records [`reason::PARSE_ERRORS`] so that an
  /// answer does not call the file whole.
  pub parse_errors: bool,
  /// **THE LINES OF THE PARSE ERRORS** (issue Ie56432d), when `parse_errors`
  /// is true. The index holds each symbol outside them. `None` when the parse
  /// was whole, and when a fault has no line, eg a query that does not
  /// compile, so that the file counts whole.
  pub error_lines: Option<Vec<crate::index::LineRange>>,
}

/// [`symbols_of`], with whether the tree has an error node.
pub fn extract_symbols(lang: &str, path: &str, bytes: &[u8]) -> Result<Extracted, NoSymbols> {
  let Some(grammar) = grammar(lang) else {
    return Err(match feature_of(lang) {
      Some(feature) => NoSymbols::NoGrammar {
        lang: lang.to_string(),
        feature: feature.to_string(),
      },
      // A language with no grammar declared anywhere is reported the same way
      // rather than specially: the caller's remedy is still "this build cannot
      // parse that", and inventing a feature name for it would name a flag
      // that does not exist.
      None => NoSymbols::NoGrammar {
        lang: lang.to_string(),
        feature: "none -- no grammar is declared for that language".to_string(),
      },
    });
  };
  let dialect = match grammar.lang {
    "shell" => crate::index::corpus::shell_dialect(std::path::Path::new(path), bytes),
    _ => None,
  };
  // **A BATS FILE PARSES AS BASH ONCE EACH `@test` HEADER IS MASKED** (hv's
  // ruling of 2026-12-08, ST4ef9a52 decision (b), choice b1).
  let masked;
  let parsed = if dialect == Some(crate::index::corpus::ShellDialect::Bats) {
    masked = bats_as_bash(bytes);
    masked.as_slice()
  } else {
    bytes
  };
  // **A `.heex` FILE IS ELIXIR, AND IT PARSES WITH THE HEEx GRAMMAR** (hv's
  // choice c2, ST4ef9a52 design 5.6), as a bats file parses as bash. **A ZSH
  // SCRIPT IS SHELL, AND IT PARSES WITH THE ZSH GRAMMAR** (hv decision 222,
  // issue I8b20ee7): the bash grammar does not read zsh's parameter flags,
  // its modifiers or a one-line function with no `;` before its brace.
  let grammar = match grammar.lang {
    "elixir"
      if crate::index::corpus::elixir_dialect(std::path::Path::new(path))
        == crate::index::corpus::ElixirDialect::Heex =>
    {
      heex_grammar()?
    }
    "shell" if dialect == Some(crate::index::corpus::ShellDialect::Zsh) => zsh_grammar()?,
    _ => grammar,
  };
  extract(&grammar, grammar.query, path, parsed, bytes)
}

/// The HEEx grammar, which reads a `.heex` file and each `~H` sigil as a
/// dialect of elixir.
///
/// **`lang-elixir` TURNS `lang-heex` ON** (Cargo.toml), so a build that reads
/// Elixir always has it. A build without it says so for the file rather than
/// read a template as Elixir source.
fn heex_grammar() -> Result<Grammar, NoSymbols> {
  grammar("heex").ok_or_else(|| NoSymbols::NoGrammar {
    lang: "elixir".to_string(),
    feature: "lang-heex".to_string(),
  })
}

/// The zsh grammar, which reads a zsh script as a dialect of shell (hv decision
/// 222, issue I8b20ee7).
///
/// **`lang-bash` TURNS `lang-zsh` ON** (Cargo.toml), so a build that reads
/// shell always has it. A build without it says so for the file rather than
/// read zsh with the bash grammar.
fn zsh_grammar() -> Result<Grammar, NoSymbols> {
  grammar("zsh").ok_or_else(|| NoSymbols::NoGrammar {
    lang: "shell".to_string(),
    feature: "lang-zsh".to_string(),
  })
}

/// A bats file with each `@test "..."` header masked to spaces, up to the `{`
/// that opens the test's body. The body is then a brace group of plain bash,
/// and the test names no symbol: the text tier still finds its description.
///
/// **EACH BYTE KEEPS ITS OFFSET**, so every span and line that the parse gives
/// is true of the file on disk.
fn bats_as_bash(bytes: &[u8]) -> Vec<u8> {
  let mut masked = bytes.to_vec();
  let mut start = 0;
  for line in bytes.split_inclusive(|byte| *byte == b'\n') {
    let indent = line
      .iter()
      .take_while(|byte| matches!(byte, b' ' | b'\t'))
      .count();
    let header = line[indent..].starts_with(b"@test")
      && line
        .get(indent + "@test".len())
        .is_some_and(|byte| matches!(byte, b' ' | b'\t'));
    if header && let Some(brace) = line.iter().rposition(|byte| *byte == b'{') {
      masked[start + indent..start + brace].fill(b' ');
    }
    start += line.len();
  }
  masked
}

/// The rows `source` names in `bytes`, parsed with `grammar`. One home for the
/// parse and the read, so a test's own query takes exactly the path a shipped
/// query takes.
///
/// **THE CODE THAT A FILE EMBEDS IN ANOTHER DIALECT OF ITS LANGUAGE IS READ
/// TOO** (ST4ef9a52 design 5.6, hv's extension of choice c2): the HEEx in an
/// Elixir `~H` sigil, and the Elixir in a HEEx expression. Each region parses
/// with its own grammar and reads with that grammar's own query. Every parse
/// reads the file's own bytes at the file's own offsets, so the rows of all of
/// them are one file's rows: each span is a span of this file, and a name in a
/// template expands by the aliases in scope where the template is.
///
/// `file` is the file's own bytes, and `bytes` is what parses. They differ
/// only where a bats header is masked, at the same offsets, so a column is
/// counted in `file`: a masked character of two bytes is two spaces.
fn extract(
  grammar: &Grammar,
  source: Option<&'static str>,
  path: &str,
  bytes: &[u8],
  file: &[u8],
) -> Result<Extracted, NoSymbols> {
  let lang = grammar.lang;

  let mut parser = tree_sitter::Parser::new();
  if parser.set_language(&grammar.language).is_err() {
    return Err(NoSymbols::Unparsable {
      lang: lang.to_string(),
    });
  }
  let Some(tree) = parser.parse(bytes, None) else {
    return Err(NoSymbols::Unparsable {
      lang: lang.to_string(),
    });
  };

  // **THE QUERY'S ABSENCE IS REPORTED RATHER THAN ANSWERED EMPTY.** A grammar
  // with no query is a fact about the grammar, not about the file, and a caller
  // told "no symbols" would record that the file has none.
  let Some(source) = source else {
    return Err(NoSymbols::NoTagsQuery {
      lang: lang.to_string(),
    });
  };
  let Some(query) = compiled(grammar, source) else {
    return Err(NoSymbols::NoTagsQuery {
      lang: lang.to_string(),
    });
  };

  let mut embedded = Embedded::default();
  embedded.parse(&mut parser, grammar, &tree, bytes, bytes.len());
  let mut read = read_matches(&query, &tree, bytes);
  for (inner, region) in &embedded.trees {
    match inner.query.and_then(|source| compiled(inner, source)) {
      Some(query) => read.absorb(read_matches(&query, region, bytes)),
      None => embedded.faults.unplaced = true,
    }
  }
  let mut faults = embedded.faults;
  faults.read(grammar, &tree, bytes);
  Ok(Extracted {
    symbols: rows_of(path, lang, grammar.module_separator, bytes, file, read),
    parse_errors: faults.any(),
    error_lines: faults.lines(),
  })
}

/// The parses of the code that a file embeds in another dialect of its
/// language, and whether any part of it was not read whole.
#[derive(Default)]
struct Embedded {
  /// Each region's grammar and tree, in the order they were parsed.
  trees: Vec<(Grammar, tree_sitter::Tree)>,
  /// **A REGION THAT IS NOT READ WHOLE MAKES THE FILE NOT WHOLE**: a tree with
  /// an error node, a region no grammar of the file's language can parse, or a
  /// query that does not compile. The rows outside it are kept, as for a file
  /// whose own tree has an error node. A region that does not parse puts each
  /// of its lines in the faults, and a query that does not compile has no line.
  faults: Faults,
}

impl Embedded {
  /// Parse each region that `tree`, a parse of `extent` bytes, embeds, and each
  /// region that those embed.
  ///
  /// **A REGION IS SMALLER THAN THE PARSE IT IS IN, AND THAT ENDS THE
  /// DESCENT.** A HEEx expression can hold a `~H` sigil, which can hold an
  /// expression, but each is inside the one before it. A region that is not
  /// smaller is a fault in a query, and it is not parsed.
  fn parse(
    &mut self,
    parser: &mut tree_sitter::Parser,
    host: &Grammar,
    tree: &tree_sitter::Tree,
    bytes: &[u8],
    extent: usize,
  ) {
    let Some(source) = host.injections else {
      return;
    };
    let found = compiled(host, source).map(|query| regions(&query, tree, bytes));
    let Some(found) = found else {
      self.faults.unplaced = true;
      return;
    };
    for region in found {
      // **ONLY A DIALECT OF THE HOST'S LANGUAGE IS READ**, because every row of
      // the file carries the file's language.
      let Some(inner) = grammar(&region.language).filter(|inner| inner.lang == host.lang) else {
        self.faults.place(&region);
        continue;
      };
      let size = region.size();
      if size >= extent {
        self.faults.place(&region);
        continue;
      }
      let Some(sub) = region.parse(parser, &inner, bytes) else {
        self.faults.place(&region);
        continue;
      };
      self.faults.read(&inner, &sub, bytes);
      self.parse(parser, &inner, &sub, bytes, size);
      self.trees.push((inner, sub));
    }
  }
}

/// Code in one dialect inside a file: the grammar that an injection names, and
/// the byte ranges that hold the code.
struct Region {
  language: String,
  ranges: Vec<tree_sitter::Range>,
  /// The ranges are parts of one document, eg the parts of an `if` that spans
  /// several HEEx directives. Otherwise there is one range.
  combined: bool,
}

impl Region {
  /// How many bytes of the file the region holds.
  fn size(&self) -> usize {
    self
      .ranges
      .iter()
      .map(|range| range.end_byte - range.start_byte)
      .sum()
  }

  /// The region's tree, with the file's own offsets, or `None` when the
  /// grammar does not take the region.
  ///
  /// **A COMBINED REGION PARSES A COPY OF THE FILE WITH EACH BYTE OUTSIDE ITS
  /// RANGES MADE A SPACE**, and each newline kept. Included ranges would join
  /// the parts with nothing between them, so a `do` at the end of one part and
  /// an `else` at the start of the next would read as one word.
  ///
  /// **A PART THAT OPENS A CLAUSE GETS A BODY** (ST4ef9a52, WP 9aa3a24d): the
  /// first space after a part that ends in `->`, eg `<% {:ok, item} -> %>`,
  /// becomes `0`, a literal that gives no row. The body of the clause is
  /// template, so the copy holds no Elixir there. A clause in the Elixir grammar
  /// takes the body that follows it, so it would take the next clause's pattern,
  /// and that is an error that EEx does not see.
  fn parse(
    &self,
    parser: &mut tree_sitter::Parser,
    grammar: &Grammar,
    bytes: &[u8],
  ) -> Option<tree_sitter::Tree> {
    parser.set_language(&grammar.language).ok()?;
    if !self.combined {
      parser.set_included_ranges(&self.ranges).ok()?;
      return parser.parse(bytes, None);
    }
    let mut masked: Vec<u8> = bytes
      .iter()
      .map(|byte| if *byte == b'\n' { b'\n' } else { b' ' })
      .collect();
    for range in &self.ranges {
      let at = range.start_byte..range.end_byte;
      if let (Some(part), Some(code)) = (masked.get_mut(at.clone()), bytes.get(at)) {
        part.copy_from_slice(code);
      }
    }
    for (at, range) in self.ranges.iter().enumerate() {
      let opens_clause = bytes
        .get(range.start_byte..range.end_byte)
        .is_some_and(|code| code.trim_ascii_end().ends_with(b"->"));
      if !opens_clause {
        continue;
      }
      let next = self
        .ranges
        .get(at + 1)
        .map_or(masked.len(), |next| next.start_byte);
      if let Some(space) = masked
        .get_mut(range.end_byte..next)
        .and_then(|gap| gap.iter_mut().find(|byte| **byte == b' '))
      {
        *space = b'0';
      }
    }
    parser.set_included_ranges(&[]).ok()?;
    parser.parse(&masked, None)
  }
}

/// The regions that an injection query finds in `tree`: one for each range,
/// and one for all the ranges of a language that the query's patterns combine.
///
/// **THE COMBINED PARTS ARE GROUPED BY LANGUAGE, NOT BY PATTERN**, so that two
/// patterns can name the parts of one document: a HEEx block opens and closes
/// in parts the grammar names, and an `else` between them is a whole directive
/// to the grammar.
fn regions(query: &tree_sitter::Query, tree: &tree_sitter::Tree, bytes: &[u8]) -> Vec<Region> {
  use tree_sitter::StreamingIterator;
  let content = query.capture_index_for_name("injection.content");
  let mut cursor = tree_sitter::QueryCursor::new();
  let mut matches = cursor.matches(query, tree.root_node(), bytes);
  let mut found = Vec::new();
  let mut combined: std::collections::BTreeMap<String, Region> = std::collections::BTreeMap::new();
  while let Some(m) = matches.next() {
    let settings = query.property_settings(m.pattern_index);
    // A pattern that names no language names one no grammar has, so its
    // region is a fault rather than skipped.
    let language = settings
      .iter()
      .find(|setting| &*setting.key == "injection.language")
      .and_then(|setting| setting.value.as_deref())
      .unwrap_or_default();
    let joined = settings
      .iter()
      .any(|setting| &*setting.key == "injection.combined");
    for capture in m.captures().iter().filter(|c| Some(c.index) == content) {
      let range = capture.node.range();
      if joined {
        combined
          .entry(language.to_string())
          .or_insert_with(|| Region {
            language: language.to_string(),
            ranges: Vec::new(),
            combined: true,
          })
          .ranges
          .push(range);
      } else {
        found.push(Region {
          language: language.to_string(),
          ranges: vec![range],
          combined: false,
        });
      }
    }
  }
  found.extend(combined.into_values().map(|mut region| {
    region.ranges.sort_by_key(|range| range.start_byte);
    region
  }));
  found
}

/// Where the parses of a file did not read it whole (issue Ie56432d): the rows
/// of the faults, each counted from 0, and whether a fault has no row.
///
/// **THE ROWS OF A FAULT ARE THE ROWS OF THE TOKENS THAT THE PARSE COULD NOT
/// PLACE, NOT THE ROWS THAT AN ERROR NODE SPANS.** Error recovery can make the
/// whole file one error node (`bin/.devbin/lib/helpers`), and that node holds
/// each function of the file that did parse. So an error node gives the rows
/// of its own tokens, extras such as comments left out, and the faults of
/// each part of it that holds an error. A part with no error parsed, and its
/// rows are in no fault. An error node with no token of its own gives the row
/// that it starts on, and a missing node gives the row that it is on.
#[derive(Debug, Default)]
struct Faults {
  rows: std::collections::BTreeSet<usize>,
  /// A fault with no row, which is a query that does not compile. It makes
  /// the whole file count.
  unplaced: bool,
}

impl Faults {
  /// Whether a parse of the file was not whole.
  fn any(&self) -> bool {
    self.unplaced || !self.rows.is_empty()
  }

  /// The lines of the faults, each counted from 1, or `None` when the parses
  /// were whole or a fault has no line.
  fn lines(&self) -> Option<Vec<crate::index::LineRange>> {
    (!self.unplaced && !self.rows.is_empty())
      .then(|| crate::index::ranges_of(self.rows.iter().map(|row| *row as u32 + 1)))
  }

  /// Put each row of `region`, which did not parse, in the faults.
  fn place(&mut self, region: &Region) {
    for range in &region.ranges {
      self
        .rows
        .extend(rows_between(range.start_point, range.end_point));
    }
  }

  /// Take in the faults of `tree`, a parse with `grammar`.
  ///
  /// **AN ERROR NODE IN THE BODY OF A HEEx `<script>` OR `<style>` TAG DOES
  /// NOT COUNT** (ST4ef9a52, WP 9aa3a24d, hv decision 159). Phoenix reads each
  /// body as raw text, but the HEEx grammar parses it as template, so
  /// JavaScript such as `(n) => n < 3` gives an error node where the file has
  /// no fault. An error node anywhere else counts, the tag's own start and end
  /// included. So does an error in the Elixir of a directive in one of those
  /// bodies, because that Elixir parses in a region of its own.
  fn read(&mut self, grammar: &Grammar, tree: &tree_sitter::Tree, bytes: &[u8]) {
    let root = tree.root_node();
    let heex = grammar.name == "heex";
    let mut rows = std::collections::BTreeSet::new();
    let mut cursor = root.walk();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
      if !node.has_error() {
        continue;
      }
      if node.is_missing() {
        rows.insert(node.start_position().row);
        continue;
      }
      if node.is_error() {
        let mut own = node.child_count() == 0;
        if own {
          rows.extend(rows_between(node.start_position(), node.end_position()));
        }
        for child in node.children(&mut cursor) {
          if child.child_count() == 0 && !child.is_missing() {
            if !child.is_extra() {
              rows.extend(rows_between(child.start_position(), child.end_position()));
              own = true;
            }
          } else if child.has_error() {
            pending.push(child);
          }
        }
        if !own {
          rows.insert(node.start_position().row);
        }
        continue;
      }
      let raw = heex && raw_text(node, bytes);
      pending.extend(
        node
          .children(&mut cursor)
          .filter(|child| !raw || matches!(child.kind(), "start_tag" | "end_tag")),
      );
    }
    spread(root, &mut rows);
    self.rows.extend(rows);
  }
}

/// Add to `rows`, which holds the rows of the faults of the parse whose root
/// is `root`, the rows of each node of that parse that holds no error, starts
/// on a row in `rows` and ends on a later row, in the order of the file.
///
/// **A QUOTE THAT THE GRAMMAR MISREAD GIVES A STRING THAT RUNS TO THE NEXT
/// QUOTE, AND THAT STRING PARSES.** `$' \t\n'` in a case pattern
/// (`bin/.devbin/lib/helpers:551`) gives a fault, then a string that ends at
/// the apostrophe in a later comment, and the function between is in the
/// string. The string starts on the fault's row, so its rows are a fault too.
/// A fault of another parse of the file, eg an embedded region's, does not
/// spread over this one.
fn spread(root: tree_sitter::Node<'_>, rows: &mut std::collections::BTreeSet<usize>) {
  let mut cursor = root.walk();
  let mut pending = vec![root];
  while let Some(node) = pending.pop() {
    if node.has_error() {
      let mut children: Vec<_> = node.children(&mut cursor).collect();
      children.reverse();
      pending.extend(children);
      continue;
    }
    let span = rows_between(node.start_position(), node.end_position());
    if span.end() > span.start() && rows.contains(span.start()) {
      rows.extend(span);
    }
  }
}

/// The rows of the text from `start` to `end`, each counted from 0. A text that
/// ends at the start of a row does not take that row.
fn rows_between(
  start: tree_sitter::Point,
  end: tree_sitter::Point,
) -> std::ops::RangeInclusive<usize> {
  let last = match end.row > start.row && end.column == 0 {
    true => end.row - 1,
    false => end.row,
  };
  start.row..=last
}

/// The row, counted from 0, of the first fault inside `node` that is outside
/// each definition in it, in the order of the file (issue Ib010b04). A
/// definition inside `node` has its own span, so a fault in it is its own.
fn first_fault(
  node: tree_sitter::Node<'_>,
  definitions: &std::collections::HashSet<usize>,
) -> Option<usize> {
  if !node.has_error() {
    return None;
  }
  let mut cursor = node.walk();
  let mut pending = vec![node];
  while let Some(at) = pending.pop() {
    if at.is_error() || at.is_missing() {
      return Some(at.start_position().row);
    }
    let mut children: Vec<_> = at
      .children(&mut cursor)
      .filter(|child| child.has_error() && !definitions.contains(&child.id()))
      .collect();
    children.reverse();
    pending.extend(children);
  }
  None
}

/// The row, counted from 0, of the first definition inside `node`, in the
/// order of the file (issue Ib010b04).
fn first_nested(
  node: tree_sitter::Node<'_>,
  definitions: &std::collections::HashSet<usize>,
) -> Option<usize> {
  let mut cursor = node.walk();
  let mut pending: Vec<_> = node.children(&mut cursor).collect();
  pending.reverse();
  while let Some(at) = pending.pop() {
    if definitions.contains(&at.id()) {
      return Some(at.start_position().row);
    }
    let mut children: Vec<_> = at.children(&mut cursor).collect();
    children.reverse();
    pending.extend(children);
  }
  None
}

/// Whether `node` is a HEEx `<script>` or `<style>` tag, whose body Phoenix
/// reads as raw text.
fn raw_text(node: tree_sitter::Node<'_>, bytes: &[u8]) -> bool {
  node.kind() == "tag"
    && node
      .named_child(0)
      .filter(|start| start.kind() == "start_tag")
      .and_then(|start| start.named_child(0))
      .and_then(|name| name.utf8_text(bytes).ok())
      .is_some_and(|name| matches!(name, "script" | "style"))
}

/// What a reference row in `lang` does not yet cover, in the words every
/// published surface uses, or `None` where nothing is known to be missing.
///
/// **THE ONE HOME FOR THE CLAIM, AND THE REGISTER'S TEXT IS HELD TO IT**
/// (ST0076 WP-04, AC-04.2). The search row's `when_to_use`, which is the
/// search tool's description, carries these sentences verbatim and a test in the CLI
/// crate fails when they differ, so the change that widens a language's
/// references (WP-02 for Rust, WP-03 for Elixir) edits this and the register
/// together, or does not build green.
pub fn what_a_reference_misses(lang: &str) -> Option<&'static str> {
  match lang {
    "rust" => Some(
      "in Rust, inside a macro invocation a name the tokens do not show as a call or a path is an occurrence of the name rather than a use, and its qualifier is only the one segment before it; a name in a nested use list such as use a::{b::C} has no use row; and a name passed as a value outside a macro, such as map(f), is not a reference",
    ),
    "elixir" => Some(
      "in Elixir, nothing import or use brings in is applied, so a call to an imported function, Kernel's included, is a level-1 reference with no module; and a call through a module held in a variable, such as mod.fun(..), has no qualifier",
    ),
    "swift" => Some("Swift files give definitions only"),
    _ => None,
  }
}

/// Every subkind `lang`'s query can write, in the query's order, each once.
///
/// **DERIVED FROM THE COMPILED QUERY AND NEVER LISTED** (vc, 2026-09-17, for
/// `--subkind`'s refusal). A roster written beside the queries would agree with
/// them until a capture was added, so a pattern's `@definition.*` and
/// `@reference.*` captures are read off the compiled query, which is the same
/// object [`symbols_of`] extracts with. **ONE THING IS READ FROM THE SOURCE
/// TEXT**: a pattern that carries `@subkind` writes that node's text instead, and
/// the compiled query does not expose the `#any-of?` list that bounds it, so the
/// list is read from that pattern's own bytes.
///
/// Empty for a language this build carries no query for, which is the same
/// answer [`readiness`] gives in other words.
pub fn subkinds(lang: &str) -> Vec<String> {
  use tree_sitter::CaptureQuantifier;
  let Some(grammar) = grammar(lang) else {
    return Vec::new();
  };
  let Some(source) = grammar.query else {
    return Vec::new();
  };
  let Some(query) = compiled(&grammar, source) else {
    return Vec::new();
  };
  let names = query.capture_names();
  let mut out: Vec<String> = Vec::new();
  for pattern in 0..query.pattern_count() {
    let quantifiers = query.capture_quantifiers(pattern);
    let present = |i: usize| quantifiers[i] != CaptureQuantifier::Zero;
    let spelled = if names
      .iter()
      .enumerate()
      .any(|(i, name)| *name == "subkind" && present(i))
    {
      any_of_subkind(
        &source[query.start_byte_for_pattern(pattern)..query.end_byte_for_pattern(pattern)],
      )
    } else {
      Vec::new()
    };
    for (i, name) in names.iter().enumerate() {
      if !present(i) {
        continue;
      }
      let Some(sub) = name
        .strip_prefix("definition.")
        .or_else(|| name.strip_prefix("reference."))
      else {
        continue;
      };
      let words = if spelled.is_empty() {
        vec![sub.to_string()]
      } else {
        spelled.clone()
      };
      for word in words {
        if !out.contains(&word) {
          out.push(word);
        }
      }
    }
  }
  out
}

/// The quoted words of a pattern's `(#any-of? @subkind ...)`, in order.
fn any_of_subkind(pattern: &str) -> Vec<String> {
  let Some(start) = pattern.find("#any-of? @subkind") else {
    return Vec::new();
  };
  let rest = &pattern[start + "#any-of? @subkind".len()..];
  let list = &rest[..rest.find(')').unwrap_or(rest.len())];
  list
    .split('"')
    .skip(1)
    .step_by(2)
    .map(str::to_string)
    .collect()
}

/// A row a match proposed, before the file's containers and parameters are
/// known.
struct Candidate<'t> {
  pattern: usize,
  kind: SymbolKind,
  subkind: String,
  span: tree_sitter::Node<'t>,
  name: Option<tree_sitter::Node<'t>>,
  name_from_container: bool,
  params: Option<tree_sitter::Node<'t>>,
  qualifier: Option<tree_sitter::Node<'t>>,
  /// A written arity (`&Map.get/2`), read in place of a counted one.
  arity: Option<tree_sitter::Node<'t>>,
  /// `arity.piped`: one argument arrives by a pipe and is not written.
  piped: bool,
  /// `name.expand "alias"`: the name, not the qualifier, is what an alias
  /// expands.
  expand_name: bool,
  /// `@name.base`: the node the name is written after (`MyApp` in
  /// `alias MyApp.{Repo, Mailer}`), expanded and joined before the name.
  name_base: Option<tree_sitter::Node<'t>>,
}

/// One alias form (`@alias`) and what it names.
struct AliasForm<'t> {
  node: tree_sitter::Node<'t>,
  /// The ancestor kind that bounds it (`alias.scope`); the file when absent.
  scope: Option<String>,
  base: Option<tree_sitter::Node<'t>>,
  paths: Vec<tree_sitter::Node<'t>>,
  short: Option<tree_sitter::Node<'t>>,
}

/// One short name an alias puts in scope, over a byte range of the file.
struct AliasEntry {
  short: String,
  full: String,
  start: usize,
  end: usize,
}

/// A node other rows inside it belong to.
struct Container<'t> {
  node: tree_sitter::Node<'t>,
  name: String,
  kind: String,
  trait_name: Option<String>,
}

#[derive(Default)]
struct Read<'t> {
  candidates: Vec<Candidate<'t>>,
  containers: Vec<Container<'t>>,
  /// Parameter node id to whether it is optional.
  params: std::collections::HashMap<usize, (tree_sitter::Node<'t>, bool)>,
  ignored: std::collections::HashSet<std::ops::Range<usize>>,
  aliases: Vec<AliasForm<'t>>,
  /// `@qualifier.self` and `@self` nodes: each stands for its enclosing
  /// container's name. `@self` registers the node and qualifies nothing.
  selves: Vec<tree_sitter::Node<'t>>,
}

impl<'t> Read<'t> {
  /// Take in the read of another parse of the same file (WP 9aa3a24d).
  ///
  /// **[`rows_of`] PLACES EACH PART BY ITS BYTES IN THE FILE**: a container by
  /// the range it encloses, an alias by the range it holds over, and a name by
  /// its own range. The trees of one file share its offsets, so a call in a
  /// template takes the container around the template and the aliases in scope
  /// there, as a call beside the template does.
  fn absorb(&mut self, other: Read<'t>) {
    self.candidates.extend(other.candidates);
    self.containers.extend(other.containers);
    self.params.extend(other.params);
    self.ignored.extend(other.ignored);
    self.aliases.extend(other.aliases);
    self.selves.extend(other.selves);
  }
}

/// Every match of the query, sorted into the capture vocabulary the query
/// files state (`queries/rust.scm`).
///
/// **ONE MATCH IS ONE PROPOSAL, AND THE NAME COMES FROM THE MATCH'S `@name`.**
/// `@definition.*` captures the WHOLE definition node, so reading the name off
/// it yields `pub fn quokka(n: usize) -> usize {` -- driven, not reasoned about.
fn read_matches<'t>(
  query: &tree_sitter::Query,
  tree: &'t tree_sitter::Tree,
  bytes: &[u8],
) -> Read<'t> {
  use tree_sitter::StreamingIterator;
  let names = query.capture_names();
  let mut cursor = tree_sitter::QueryCursor::new();
  let mut matches = cursor.matches(query, tree.root_node(), bytes);
  let mut read = Read::default();
  let text = |n: tree_sitter::Node<'_>| n.utf8_text(bytes).unwrap_or_default().to_string();
  while let Some(m) = matches.next() {
    let mut row: Option<(SymbolKind, &str, tree_sitter::Node<'t>)> = None;
    let mut container: Option<(&str, tree_sitter::Node<'t>)> = None;
    let (mut name, mut subkind, mut trait_node, mut params, mut qualifier) =
      (None, None, None, None, None);
    let (mut arity, mut alias, mut alias_base, mut alias_as) = (None, None, None, None);
    let mut name_base = None;
    let mut alias_paths = Vec::new();
    for capture in m.captures() {
      let capture_name = names[capture.index as usize];
      // **THE VOCABULARY IS CLOSED AND ANYTHING ELSE IS SKIPPED RATHER THAN
      // GUESSED.** Grammars' own queries also carry `@doc`, `@local.scope` and
      // friends; a mapping that fell through to a row would report every doc
      // comment as an occurrence.
      if let Some(sub) = capture_name.strip_prefix("definition.") {
        row = Some((SymbolKind::Def, sub, capture.node));
      } else if let Some(sub) = capture_name.strip_prefix("reference.") {
        row = Some((SymbolKind::Ref, sub, capture.node));
      } else if let Some(kind) = capture_name.strip_prefix("container.") {
        container = Some((kind, capture.node));
      } else {
        match capture_name {
          "name" => name = Some(capture.node),
          "name.base" => name_base = Some(capture.node),
          "self" => read.selves.push(capture.node),
          "subkind" => subkind = Some(capture.node),
          "trait" => trait_node = Some(capture.node),
          "params" => params = Some(capture.node),
          "qualifier" => qualifier = Some(capture.node),
          "qualifier.self" => {
            read.selves.push(capture.node);
            qualifier = qualifier.or(Some(capture.node));
          }
          "arity" => arity = Some(capture.node),
          "alias" => alias = Some(capture.node),
          "alias.path" => alias_paths.push(capture.node),
          "alias.base" => alias_base = Some(capture.node),
          // **THE SHORT NAME AN `as:` GIVES IS INTRODUCED, NOT REFERENCED**, as a
          // definition's own name is not a reference to it. The query cannot
          // say so: a second `@ignore` in the alias form fails its `#eq?`.
          "alias.as" => {
            alias_as = Some(capture.node);
            read.ignored.insert(capture.node.byte_range());
          }
          "ignore" => {
            read.ignored.insert(capture.node.byte_range());
          }
          "param" => {
            read
              .params
              .entry(capture.node.id())
              .or_insert((capture.node, false));
          }
          "param.optional" => {
            read.params.insert(capture.node.id(), (capture.node, true));
          }
          _ => {}
        }
      }
    }
    let property = |key: &str| {
      query
        .property_settings(m.pattern_index)
        .iter()
        .find(|p| &*p.key == key)
        .and_then(|p| p.value.as_deref().map(str::to_string))
    };
    let name_from_container = property("name.from").as_deref() == Some("container");
    if let Some(node) = alias {
      read.aliases.push(AliasForm {
        node,
        scope: property("alias.scope"),
        base: alias_base,
        paths: alias_paths,
        short: alias_as,
      });
    }
    if let (Some((kind, node)), Some(name)) = (container, name) {
      read.containers.push(Container {
        node,
        name: text(name),
        kind: kind.to_string(),
        trait_name: trait_node.map(text),
      });
    }
    if let Some((kind, sub, span)) = row {
      read.candidates.push(Candidate {
        pattern: m.pattern_index,
        kind,
        subkind: subkind.map_or_else(|| sub.to_string(), text),
        span,
        name,
        name_from_container,
        params,
        qualifier,
        arity,
        piped: property("arity.piped").as_deref() == Some("true"),
        expand_name: property("name.expand").as_deref() == Some("alias"),
        name_base,
      });
    }
  }
  read
}

/// The rows a file's matches make, one per syntax node. A name is read from
/// `bytes`, what parsed, and a position from `file` ([`extract`]).
fn rows_of(
  path: &str,
  lang: &'static str,
  separator: &str,
  bytes: &[u8],
  file: &[u8],
  read: Read<'_>,
) -> Vec<Symbol> {
  let Read {
    mut candidates,
    containers,
    params,
    ignored,
    aliases,
    selves,
  } = read;
  let text = |n: tree_sitter::Node<'_>| n.utf8_text(bytes).unwrap_or_default().to_string();
  let names = Names {
    containers: &containers,
    selves: &selves,
    aliases: alias_entries(&aliases, &containers, &selves, separator, bytes),
    separator,
    bytes,
  };
  // **ONE ROW PER NAME NODE AND KIND, AND THE EARLIER PATTERN WINS** (ST0076's
  // measured duplicate definitions, and issue 0358's `DISTINCT`). rust's own
  // tags query named a method both `@definition.method` and
  // `@definition.function`, Swift's does the same for a class's members, and a
  // query cursor reports every match -- so the duplicate is resolved here, at
  // extraction, by the order the query file states, and never by a `DISTINCT`
  // at read.
  candidates.sort_by_key(|c| c.pattern);
  // **A NAME THAT DEFINES IS NEVER ALSO A REFERENCE TO ITSELF.** An Elixir
  // `def` head with parentheses has the shape of a call and a module's name is
  // an alias, so the reference patterns match both; the definition is the
  // truth about that node. A query cannot say it with `@ignore`, which drops
  // every row on the node, the definition included.
  let defining: std::collections::HashSet<_> = candidates
    .iter()
    .filter(|c| c.kind == SymbolKind::Def)
    .filter_map(|c| c.name.map(|n| n.byte_range()))
    .collect();
  let definitions: std::collections::HashSet<usize> = candidates
    .iter()
    .filter(|c| c.kind == SymbolKind::Def)
    .map(|c| c.span.id())
    .collect();
  let mut seen = std::collections::HashSet::new();
  let mut out = Vec::new();
  for c in candidates {
    let enclosing = innermost(&containers, c.span);
    let name = match (c.name, c.name_from_container) {
      (_, true) => match enclosing {
        Some(at) => qualified(&containers, at, separator),
        None => continue,
      },
      // **NO `@name` MEANS NO ROW.** A symbol whose name is the whole
      // declaration is not a symbol anybody can search for.
      (None, false) => continue,
      (Some(node), false) => {
        if ignored.contains(&node.byte_range())
          || (c.kind == SymbolKind::Ref && defining.contains(&node.byte_range()))
        {
          continue;
        }
        // **A NAME WRITTEN AFTER A BASE IS THE BASE, EXPANDED, THEN THE NAME AS
        // WRITTEN** (`alias MyApp.{Repo, Mailer}` names `MyApp.Repo`). An alias
        // is not in scope inside its own form, so expanding the name alone would
        // answer `Repo`, or an earlier alias of that short name.
        match (c.name_base, c.expand_name) {
          (Some(base), _) => format!("{}{separator}{}", names.expand(base), text(node)),
          (None, true) => names.expand(node),
          (None, false) => text(node),
        }
      }
    };
    let key = (
      c.name
        .map_or_else(|| c.span.byte_range(), |n| n.byte_range()),
      c.kind,
    );
    if name.is_empty() || !seen.insert(key) {
      continue;
    }
    // **THE ARITY COUNTS THE PARAMETERS THAT ARE CHILDREN OF THE `@params`
    // NODE**, so a pattern without one leaves the language's missing concept
    // absent rather than zero, and a `@params` node with no parameter children
    // is a real arity of 0.
    //
    // **A WRITTEN ARITY IS READ AS WRITTEN** (`&Map.get/2`), and text that is
    // not a number is no arity rather than 0. **A PIPED CALL TAKES ONE ARGUMENT
    // IT DOES NOT WRITE**, so `m |> Map.get(:k)` is `get/2`.
    let counted = c.params.map(|list| {
      params
        .values()
        .filter(|(p, _)| p.parent().is_some_and(|parent| parent.id() == list.id()))
        .fold((0u32, 0u32), |(all, required), (_, optional)| {
          (all + 1, required + u32::from(!optional))
        })
    });
    let written = c
      .arity
      .and_then(|n| text(n).trim().parse::<u32>().ok())
      .map(|n| (n, n));
    let piped = u32::from(c.piped);
    let arity = match c.arity {
      Some(_) => written,
      None => counted,
    }
    .map(|(all, required)| (all + piped, required + piped));
    // **A ROW HAS ITS NAME OR ITS QUALIFIER EXPANDED, NEVER BOTH**: a module
    // reference is the module, and a call is qualified by one.
    let qualifier = c.qualifier.map(|q| match c.expand_name {
      true => text(q),
      false => names.expand(q),
    });
    let (container, container_kind, trait_name) = match enclosing {
      Some(at) => (
        Some(qualified(&containers, at, separator)),
        Some(containers[at].kind.clone()),
        containers[at].trait_name.clone(),
      ),
      None => (None, None, None),
    };
    // **A DEFINITION THAT HOLDS A FAULT AND A DEFINITION AFTER IT ENDS BEFORE
    // THE EARLIER OF THE TWO** (issue Ib010b04). A body that does not close
    // takes each function after it, and error recovery ends the node at the
    // end of the file: `cfg_ident` in `bin/.devbin/lib/config` ran over each
    // function after it. A fault with no definition after it is local, and the
    // node ends where the function ends, so the span is the node's: a cut at
    // the fault would end a whole function early. A container holds its
    // members by design.
    let start_row = c.span.start_position().row;
    let mut end_row = c.span.end_position().row;
    let holds_members = containers.iter().any(|k| k.node.id() == c.span.id());
    if c.kind == SymbolKind::Def
      && !holds_members
      && let Some(fault) = first_fault(c.span, &definitions)
      && let Some(nested) = first_nested(c.span, &definitions)
    {
      end_row = fault
        .min(nested)
        .saturating_sub(1)
        .clamp(start_row, end_row);
    }
    out.push(Symbol {
      path: path.to_string(),
      lang,
      name,
      kind: c.kind,
      span: Span {
        start_line: start_row as u32 + 1,
        end_line: end_row as u32 + 1,
      },
      name_at: Some(Position::of(c.name.unwrap_or(c.span), file)),
      subkind: c.subkind,
      container,
      container_kind,
      trait_name,
      arity: arity.map(|(all, _)| all),
      arity_min: arity.map(|(_, required)| required),
      // **A QUALIFIER IS THE PATH AS WRITTEN, AND IT IS WHAT MAKES A ROW LEVEL 2.**
      // Nothing here resolves it: `AddressError::new` says what the source
      // wrote, not which `new` it reaches. The one rewrite is the file's own:
      // an alias the file declared, or the container a `@qualifier.self` names.
      qualifier: qualifier.clone(),
      level: if qualifier.is_some() { 2 } else { 1 },
    });
  }
  // Path order within a file: the order a reader would meet them. Two rows
  // that tie on all of it are two places on one line, in column order.
  out.sort_by(|a, b| {
    (
      a.span.start_line,
      a.span.end_line,
      &a.name,
      a.kind.as_str(),
      a.name_at,
    )
      .cmp(&(
        b.span.start_line,
        b.span.end_line,
        &b.name,
        b.kind.as_str(),
        b.name_at,
      ))
  });
  out
}

/// What a file's own syntax says a written name stands for: its aliases and
/// its self-references.
struct Names<'a, 't> {
  containers: &'a [Container<'t>],
  selves: &'a [tree_sitter::Node<'t>],
  aliases: Vec<AliasEntry>,
  separator: &'a str,
  bytes: &'a [u8],
}

impl Names<'_, '_> {
  fn expand(&self, node: tree_sitter::Node<'_>) -> String {
    let written = node.utf8_text(self.bytes).unwrap_or_default();
    expand_at(
      written,
      node,
      self.containers,
      self.selves,
      &self.aliases,
      self.separator,
    )
  }
}

/// `written`, as the file declares it at `node`.
///
/// **A SELF-REFERENCE NAMES ITS CONTAINER** when it starts the name
/// (`__MODULE__.Sub` in `MyApp.Web` is `MyApp.Web.Sub`). **OTHERWISE THE FIRST
/// SEGMENT IS LOOKED UP AMONG THE ALIASES IN SCOPE AT `node`**, and the one
/// declared LATEST wins, so a second alias of the same short name shadows the
/// first for everything after it. Only the first segment is ever rewritten:
/// `Repo.Query` after `alias MyApp.Repo` is `MyApp.Repo.Query`.
fn expand_at(
  written: &str,
  node: tree_sitter::Node<'_>,
  containers: &[Container<'_>],
  selves: &[tree_sitter::Node<'_>],
  aliases: &[AliasEntry],
  separator: &str,
) -> String {
  let at = node.byte_range();
  if let Some(own) = selves
    .iter()
    .find(|s| s.start_byte() == at.start && s.end_byte() <= at.end)
  {
    let rest = written.get(own.end_byte() - at.start..).unwrap_or_default();
    return match innermost(containers, *own) {
      Some(c) => format!("{}{rest}", qualified(containers, c, separator)),
      None => written.to_string(),
    };
  }
  let first = written.split(separator).next().unwrap_or(written);
  aliases
    .iter()
    .filter(|a| a.short == first && a.start <= at.start && at.start < a.end)
    .max_by_key(|a| a.start)
    .map_or_else(
      || written.to_string(),
      |a| format!("{}{}", a.full, &written[first.len()..]),
    )
}

/// The file's aliases, in the order it declares them, each expanded by the
/// aliases before it (`alias MyApp.Accounts` then `alias Accounts.User` makes
/// `User` mean `MyApp.Accounts.User`).
///
/// **AN ALIAS HOLDS FROM THE END OF ITS FORM TO THE END OF THE NEAREST ANCESTOR
/// OF ITS `alias.scope` KIND**, or to the end of the file where no ancestor is
/// of that kind. For Elixir that kind is `do_block`, and the known gap is the
/// keyword form: `def f, do: (alias A.B; B.g())` has no `do_block` of its own,
/// so the alias reaches to the end of the enclosing module's block.
fn alias_entries(
  forms: &[AliasForm<'_>],
  containers: &[Container<'_>],
  selves: &[tree_sitter::Node<'_>],
  separator: &str,
  bytes: &[u8],
) -> Vec<AliasEntry> {
  let text = |n: tree_sitter::Node<'_>| n.utf8_text(bytes).unwrap_or_default();
  let mut order: Vec<&AliasForm<'_>> = forms.iter().collect();
  order.sort_by_key(|f| f.node.start_byte());
  let mut entries: Vec<AliasEntry> = Vec::new();
  for form in order {
    let end = form
      .scope
      .as_deref()
      .and_then(|kind| {
        std::iter::successors(form.node.parent(), |n| n.parent()).find(|n| n.kind() == kind)
      })
      .map_or(bytes.len(), |n| n.end_byte());
    let start = form.node.end_byte();
    let expand = |n: tree_sitter::Node<'_>, entries: &[AliasEntry]| {
      expand_at(text(n), n, containers, selves, entries, separator)
    };
    let base = form.base.map(|b| expand(b, &entries));
    let added: Vec<AliasEntry> = form
      .paths
      .iter()
      .map(|path| {
        let written = text(*path);
        let full = match &base {
          Some(base) => format!("{base}{separator}{written}"),
          None => expand(*path, &entries),
        };
        let short = match (form.short, form.paths.len()) {
          (Some(short), 1) => text(short).to_string(),
          _ => written
            .rsplit(separator)
            .next()
            .unwrap_or(written)
            .to_string(),
        };
        AliasEntry {
          short,
          full,
          start,
          end,
        }
      })
      .collect();
    entries.extend(added);
  }
  entries
}

/// The innermost container strictly enclosing `node`, as an index.
fn innermost(containers: &[Container<'_>], node: tree_sitter::Node<'_>) -> Option<usize> {
  let within = |outer: &std::ops::Range<usize>, inner: &std::ops::Range<usize>| {
    outer.start <= inner.start && inner.end <= outer.end && outer != inner
  };
  containers
    .iter()
    .enumerate()
    .filter(|(_, c)| within(&c.node.byte_range(), &node.byte_range()))
    .min_by_key(|(_, c)| c.node.byte_range().len())
    .map(|(at, _)| at)
}

/// A container's name as a reader writes it: a module inside a module carries
/// the outer module's name before its own, joined by the language's separator
/// (`a::b`, `Intent.Store`). **FROM THE FILE'S OWN SYNTAX ONLY**: a file's
/// crate path is not written in the file, so it is never invented.
fn qualified(containers: &[Container<'_>], at: usize, separator: &str) -> String {
  let here = &containers[at];
  match innermost(containers, here.node) {
    Some(outer) if here.kind == "module" && containers[outer].kind == "module" => {
      format!(
        "{}{separator}{}",
        qualified(containers, outer, separator),
        here.name
      )
    }
    _ => here.name.clone(),
  }
}

/// A compiled grammar and the query that names its symbols.
struct Grammar {
  /// The grammar's own name: the language's, or a dialect's (`heex`).
  name: &'static str,
  /// The language of the rows that it reads: a dialect's rows are its
  /// language's.
  lang: &'static str,
  language: tree_sitter::Language,
  query: Option<&'static str>,
  /// What joins a module to the module inside it.
  module_separator: &'static str,
  /// Intent's query for the code that the grammar's files embed in another
  /// dialect of their language (WP 9aa3a24d), eg the HEEx in a `~H` sigil.
  injections: Option<&'static str>,
}

/// The compiled grammar for a language, when this build carries one.
///
/// **THIS IS THE ONLY `cfg` IN THE MODULE**, and it is here rather than around
/// the roster so that "no grammar compiled in" stays distinguishable from "no
/// such language".
///
/// **RUST AND ELIXIR ARE NAMED BY INTENT'S OWN QUERIES** (hv's ruling of
/// 2026-09-16, reversing AC-20.2 for those two in ST0076): typed definitions,
/// their containers and arity are not in any grammar's tags query. Each query
/// replaces the grammar's tags query entirely, because running both would give
/// one call two rows. Swift is named by Intent's own query too, on hv decision
/// 218 (issues I85e1516 and I438d73c). Lua stays on its grammar's own.
fn grammar(lang: &str) -> Option<Grammar> {
  match lang {
    #[cfg(feature = "lang-rust")]
    "rust" => Some(Grammar {
      name: "rust",
      lang: "rust",
      language: tree_sitter_rust::LANGUAGE.into(),
      query: Some(include_str!("queries/rust.scm")),
      module_separator: "::",
      injections: None,
    }),
    #[cfg(feature = "lang-elixir")]
    "elixir" => Some(Grammar {
      name: "elixir",
      lang: "elixir",
      language: tree_sitter_elixir::LANGUAGE.into(),
      query: Some(include_str!("queries/elixir.scm")),
      module_separator: ".",
      injections: Some(include_str!("queries/elixir.injections.scm")),
    }),
    // **HEEx IS A DIALECT OF ELIXIR, NAMED BY INTENT'S OWN QUERY** (hv's
    // choice c2, ST4ef9a52 design 5.6): `tree-sitter-heex` 0.8.1 ships no tags
    // query. Its rows are elixir rows, and the Elixir in its expressions reads
    // with the elixir grammar.
    #[cfg(feature = "lang-heex")]
    "heex" => Some(Grammar {
      name: "heex",
      lang: "elixir",
      language: tree_sitter_heex::LANGUAGE.into(),
      query: Some(include_str!("queries/heex.scm")),
      module_separator: ".",
      injections: Some(include_str!("queries/heex.injections.scm")),
    }),
    #[cfg(feature = "lang-swift")]
    "swift" => Some(Grammar {
      name: "swift",
      lang: "swift",
      language: tree_sitter_swift::LANGUAGE.into(),
      query: Some(include_str!("queries/swift.scm")),
      module_separator: ".",
      injections: None,
    }),
    #[cfg(feature = "lang-lua")]
    "lua" => Some(Grammar {
      name: "lua",
      lang: "lua",
      language: tree_sitter_lua::LANGUAGE.into(),
      query: Some(tree_sitter_lua::TAGS_QUERY),
      module_separator: ".",
      injections: None,
    }),
    #[cfg(feature = "lang-bash")]
    // **SHELL IS NAMED BY INTENT'S OWN QUERY** (hv's ruling of 2026-12-08,
    // ST4ef9a52 decision (a), choice a1): `tree-sitter-bash` 0.25.1 ships
    // `HIGHLIGHT_QUERY` alone, so it names nothing without one.
    "shell" => Some(Grammar {
      name: "shell",
      lang: "shell",
      language: tree_sitter_bash::LANGUAGE.into(),
      query: Some(include_str!("queries/shell.scm")),
      module_separator: ".",
      injections: None,
    }),
    // **ZSH IS A DIALECT OF SHELL, NAMED BY INTENT'S OWN QUERY** (hv decision
    // 222, issue I8b20ee7): `tree-sitter-zsh` 0.64.3 ships a highlight query
    // alone. Its rows are shell rows.
    #[cfg(feature = "lang-zsh")]
    "zsh" => Some(Grammar {
      name: "zsh",
      lang: "shell",
      language: tree_sitter_zsh::LANGUAGE.into(),
      query: Some(include_str!("queries/zsh.scm")),
      module_separator: ".",
      injections: None,
    }),
    _ => None,
  }
}

/// A grammar's query, compiled once for the process (ST4ef9a52, WP 9aa3a24d),
/// or `None` when it does not compile.
///
/// **A QUERY IS COMPILED ONCE, NOT ONCE FOR EACH FILE.** The compile is most of
/// what a file costs to read: on 2026-12-08, `tree_sitter::Query::new` held 97%
/// of the samples of a debug rebuild of Elixir files. A file with a `~H` sigil
/// reads with the elixir query, the HEEx query and the elixir query again, so a
/// compile for each file doubled the cost of each such file.
///
/// **THE KEY IS THE GRAMMAR AND THE QUERY'S TEXT**, because a query compiles
/// against one grammar, and an arm can read a grammar with a query of its own.
/// A query that does not compile is held as `None`, so it is compiled once and
/// each caller reports it as before.
fn compiled(grammar: &Grammar, source: &'static str) -> Option<std::sync::Arc<tree_sitter::Query>> {
  type Held = std::collections::BTreeMap<
    (&'static str, &'static str),
    Option<std::sync::Arc<tree_sitter::Query>>,
  >;
  static HELD: std::sync::Mutex<Held> = std::sync::Mutex::new(Held::new());
  let mut held = match HELD.lock() {
    Ok(held) => held,
    // A poisoned lock means another thread panicked while it held the lock.
    // Each entry is whole, because an entry goes in only after its compile
    // returns, so the queries are still good.
    Err(poisoned) => poisoned.into_inner(),
  };
  held
    .entry((grammar.name, source))
    .or_insert_with(|| {
      tree_sitter::Query::new(&grammar.language, source)
        .ok()
        .map(std::sync::Arc::new)
    })
    .clone()
}

#[cfg(all(test, feature = "lang-elixir"))]
mod tests {
  use super::*;

  /// **THE ARMS DRIVE THE EXTRACTOR'S SHAPES, NOT A SHIPPED QUERY**, so the
  /// query is the arms' own: it states each capture and property once, and
  /// `extract` reads it exactly as it reads `queries/elixir.scm`.
  const QUERY: &str = r#"
(call
  target: (identifier) @ignore
  (arguments . (alias) @name)
  (#eq? @ignore "defmodule")) @definition.module @container.module

(call
  target: (identifier) @ignore
  (arguments
    .
    [
      (alias) @alias.path
      (dot left: (identifier) @qualifier.self right: (alias)) @alias.path
      (dot left: (alias) @alias.base right: (tuple (alias) @alias.path))
    ]
    (keywords (pair value: (alias) @alias.as))?)
  (#eq? @ignore "alias")
  (#set! alias.scope "do_block")) @alias

(binary_operator
  operator: "|>"
  right: (call
    target: (dot left: (alias) @qualifier right: (identifier) @name @reference.call)
    (arguments) @params)
  (#set! arity.piped "true"))

(unary_operator
  operator: "&"
  operand: (binary_operator
    left: (call target: (dot left: (alias) @qualifier right: (identifier) @name @reference.call))
    operator: "/"
    right: (_) @arity))

(call
  target: (dot
    left: (identifier) @qualifier.self
    right: (identifier) @name @reference.call)
  (#eq? @qualifier.self "__MODULE__"))

(call
  target: (dot left: (alias) @qualifier right: (identifier) @name @reference.call)
  (arguments) @params)

(arguments (_) @param)

((alias) @name @reference.module
  (#set! name.expand "alias"))
"#;

  fn elixir(src: &str) -> Vec<Symbol> {
    let grammar = grammar("elixir").expect("the elixir grammar is in the default build");
    extract(
      &grammar,
      Some(QUERY),
      "lib/web.ex",
      src.as_bytes(),
      src.as_bytes(),
    )
    .expect("the arms' query compiles")
    .symbols
  }

  /// (name, subkind, qualifier, arity, line) for one reference.
  type Written = (String, String, Option<String>, Option<u32>, u32);

  fn refs(rows: &[Symbol]) -> Vec<Written> {
    rows
      .iter()
      .filter(|s| s.kind == SymbolKind::Ref)
      .map(|s| {
        (
          s.name.clone(),
          s.subkind.clone(),
          s.qualifier.clone(),
          s.arity,
          s.span.start_line,
        )
      })
      .collect()
  }

  fn has(got: &[Written], want: (&str, &str, Option<&str>, Option<u32>, u32)) {
    let want = (
      want.0.to_string(),
      want.1.to_string(),
      want.2.map(str::to_string),
      want.3,
      want.4,
    );
    assert!(got.contains(&want), "{want:?} missing from {got:#?}");
  }

  const WEB: &str = "defmodule MyApp.Web do
  alias MyApp.Accounts
  alias Accounts.User
  alias MyApp.{Repo, Mailer}
  alias Other.Repo
  alias MyApp.Repo, as: R
  alias __MODULE__.Sub
  def f(m, x) do
    User.get(1)
    Repo.all()
    R.one()
    Sub.go()
    __MODULE__.g()
    m |> Map.get(:k)
    &Map.put/3
    Mailer.send(x)
    Repo.Query.run()
  end
end
Repo.all()
";

  #[test]
  fn an_alias_expands_the_qualifier_it_names_for_the_rest_of_its_block() {
    let got = refs(&elixir(WEB));
    has(&got, ("send", "call", Some("MyApp.Mailer"), Some(1), 16));
    has(&got, ("one", "call", Some("MyApp.Repo"), Some(0), 11));
    has(&got, ("run", "call", Some("Other.Repo.Query"), Some(0), 17));
    has(&got, ("all", "call", Some("Repo"), Some(0), 20));
  }

  #[test]
  fn a_later_alias_of_the_same_short_name_shadows_the_earlier() {
    let got = refs(&elixir(WEB));
    has(&got, ("all", "call", Some("Other.Repo"), Some(0), 10));
  }

  #[test]
  fn an_alias_path_is_expanded_by_the_aliases_and_the_self_reference_before_it() {
    let got = refs(&elixir(WEB));
    has(
      &got,
      ("get", "call", Some("MyApp.Accounts.User"), Some(1), 9),
    );
    has(&got, ("go", "call", Some("MyApp.Web.Sub"), Some(0), 12));
    has(&got, ("g", "call", Some("MyApp.Web"), None, 13));
  }

  #[test]
  fn a_row_has_its_name_or_its_qualifier_expanded_never_both() {
    let rows = elixir(WEB);
    let got = refs(&rows);
    has(&got, ("MyApp.Accounts.User", "module", None, None, 9));
    let user = rows
      .iter()
      .find(|s| s.name == "get")
      .expect("the call is a row");
    assert_eq!(
      (user.qualifier.as_deref(), user.level),
      (Some("MyApp.Accounts.User"), 2)
    );
  }

  #[test]
  fn a_piped_call_and_a_capture_carry_the_arity_they_are_called_with() {
    let got = refs(&elixir(WEB));
    has(&got, ("get", "call", Some("Map"), Some(2), 14));
    has(&got, ("put", "call", Some("Map"), Some(3), 15));
    let rows = elixir("defmodule A do\n  def f, do: &Map.put/x\nend\n");
    let put = rows
      .iter()
      .find(|s| s.name == "put")
      .expect("the capture is a row");
    assert_eq!(
      put.arity, None,
      "a written arity that is not a number is no arity"
    );
  }

  /// A bash script: three forms of function, top-level variables in four
  /// forms, and a `local` that is not a top-level variable.
  const BASH: &str = "#!/usr/bin/env bash\nreadonly ROOT=/opt\nexport MODE\ndeclare -A SEEN=()\ncount=0\n\nsetup() {\n  local inner=1\n  helper\n}\n\nfunction helper {\n  echo hi\n}\n\nfunction both() {\n  setup\n}\n";

  /// The definitions in `rows`, as (name, subkind, line).
  fn defs(rows: &[Symbol]) -> Vec<(&str, &str, u32)> {
    let mut got: Vec<(&str, &str, u32)> = rows
      .iter()
      .filter(|row| row.kind == SymbolKind::Def)
      .map(|row| (row.name.as_str(), row.subkind.as_str(), row.span.start_line))
      .collect();
    got.sort();
    got
  }

  /// The lines where `rows` call `name`.
  fn calls(rows: &[Symbol], name: &str) -> Vec<u32> {
    let mut lines: Vec<u32> = rows
      .iter()
      .filter(|row| row.kind == SymbolKind::Ref && row.subkind == "call" && row.name == name)
      .map(|row| row.span.start_line)
      .collect();
    lines.sort_unstable();
    lines
  }

  /// ST4ef9a52 AT-3397c337.2: a def question finds each function of a bash,
  /// an sh and a bats file, and each variable that the file declares or
  /// assigns at its top level.
  #[cfg(feature = "lang-bash")]
  #[test]
  fn a_shell_file_names_its_functions_and_its_top_level_variables() {
    let bash = symbols_of("shell", "bin/tool", BASH.as_bytes()).expect("bash is read");
    assert_eq!(
      defs(&bash),
      vec![
        ("MODE", "variable", 3),
        ("ROOT", "variable", 2),
        ("SEEN", "variable", 4),
        ("both", "function", 16),
        ("count", "variable", 5),
        ("helper", "function", 12),
        ("setup", "function", 7),
      ],
      "a `local` inside a function is not a top-level variable"
    );
    let sh = "#!/bin/sh\nPREFIX=/usr\nusage() {\n  echo usage\n}\n";
    let sh = symbols_of("shell", "bin/run", sh.as_bytes()).expect("sh is read");
    assert_eq!(
      defs(&sh),
      vec![("PREFIX", "variable", 2), ("usage", "function", 3)]
    );
    let bats = extract_symbols("shell", "test/tool.bats", BATS.as_bytes()).expect("bats is read");
    assert_eq!(defs(&bats.symbols), vec![("setup", "function", 5)]);
  }

  /// ST4ef9a52 AT-3397c337.3: a context question for a shell function finds
  /// each command line that calls it.
  #[cfg(feature = "lang-bash")]
  #[test]
  fn a_shell_function_is_named_at_each_command_that_calls_it() {
    let rows = symbols_of("shell", "bin/tool", BASH.as_bytes()).expect("bash is read");
    assert_eq!(calls(&rows, "helper"), vec![9]);
    assert_eq!(calls(&rows, "setup"), vec![17]);
    assert_eq!(calls(&rows, "echo"), vec![13], "a builtin is a command too");
  }

  /// A bats file: a test whose name holds braces, and one in single quotes.
  const BATS: &str = "#!/usr/bin/env bats\n\nload helper\n\nsetup() {\n  export HOME=/tmp\n}\n\n@test \"a name { with braces } in it\" {\n  run tool --flag\n  [ \"$status\" -eq 0 ]\n}\n\n@test 'a single-quoted name' {\n  helper_fn\n}\n";

  /// ST4ef9a52 AT-3397c337.4: the body of each bats test parses as bash, each
  /// line stays true after the mask, and a test names no symbol.
  #[cfg(feature = "lang-bash")]
  #[test]
  fn a_bats_test_body_parses_as_bash_and_keeps_its_lines() {
    let bats = extract_symbols("shell", "test/tool.bats", BATS.as_bytes()).expect("bats is read");
    assert!(
      !bats.parse_errors,
      "with each header masked, the file is plain bash"
    );
    // A span is a range of lines. `run` and `helper_fn` come after a masked
    // header, so their lines show that the mask moves no line.
    assert_eq!(calls(&bats.symbols, "load"), vec![3]);
    assert_eq!(calls(&bats.symbols, "run"), vec![10]);
    assert_eq!(calls(&bats.symbols, "helper_fn"), vec![15]);
    // With the mask, a test names no symbol: its header is not a call, and its
    // closing brace closes the block that its opening brace starts.
    assert!(
      calls(&bats.symbols, "@test").is_empty(),
      "a masked header is not a call"
    );
    assert!(
      calls(&bats.symbols, "}").is_empty(),
      "a test's closing brace is not a call"
    );
    // The control: the same text as a bash script. The first line names the
    // dialect before the extension does, so it must name bash here. bash's
    // grammar reads an unmasked header with no error node, because `@test` is a
    // command and `{` and `}` are words. So the mask is what keeps them out.
    let as_bash = BATS.replacen("#!/usr/bin/env bats", "#!/usr/bin/env bash", 1);
    let unmasked =
      extract_symbols("shell", "test/tool.sh", as_bash.as_bytes()).expect("read as bash");
    assert_eq!(
      calls(&unmasked.symbols, "@test"),
      vec![9, 14],
      "the control: without the mask, each header is a call"
    );
    assert_eq!(
      calls(&unmasked.symbols, "}"),
      vec![12, 16],
      "the control: without the mask, each closing brace is a call"
    );
  }

  /// A zsh script with a form that bash's grammar cannot read between its two
  /// functions.
  const ZSH: &str = "#!/usr/bin/env zsh\ngreet() {\n  print -r -- hi\n}\n\ntypeset -A seen\nfor key in ${(k)seen}; do\n  print -r -- $key\ndone\n\nfarewell() {\n  print -r -- bye\n}\n";

  /// Issue I8b20ee7 (hv decision 222): a zsh script parses with the zsh
  /// grammar, so it reads whole and names each function and its variable.
  /// ST4ef9a52 AT-3397c337.6 read this script with the bash grammar. The same
  /// text with a `#!` line that names bash still reads with the bash grammar,
  /// which does not read the zsh form.
  #[cfg(feature = "lang-zsh")]
  #[test]
  fn a_zsh_script_reads_whole_with_the_zsh_grammar() {
    let zsh = extract_symbols("shell", "bin/greet", ZSH.as_bytes()).expect("a zsh script is read");
    assert!(
      !zsh.parse_errors,
      "the zsh grammar reads the parameter flag `${{(k)seen}}`: {:?}",
      zsh.error_lines
    );
    assert_eq!(
      defs(&zsh.symbols),
      vec![
        ("farewell", "function", 11),
        ("greet", "function", 2),
        ("seen", "variable", 6)
      ],
      "`-A` is an option of typeset, and not a name"
    );
    let as_bash = ZSH.replacen("#!/usr/bin/env zsh", "#!/usr/bin/env bash", 1);
    let bash =
      extract_symbols("shell", "bin/greet", as_bash.as_bytes()).expect("a bash script is read");
    assert!(
      bash.parse_errors,
      "the control: a bash script keeps the bash grammar, which does not read the zsh form"
    );
  }

  /// The zsh forms that the bash grammar does not read (issue I8b20ee7): a
  /// one-line function with no `;` before its brace, as at a client's
  /// `bin/build-deck:72`, the `function` keyword, a parameter flag, a
  /// modifier, a nested expansion and a subscript flag.
  const ZSH_FORMS: &str = r#"#!/usr/bin/env zsh
font64() { base64 < $1 }
href() { print -r -- "<a href=\"$1\">$2</a>" }
function words {
  print -r -- ${(j: :)@}
}
function dir_of() {
  print -r -- ${1:h} ${${1:t}[-2]}
}
has() {
  (( ${names[(Ie)$1]} ))
}
"#;

  /// Issue I8b20ee7: each zsh form in [`ZSH_FORMS`] parses whole with the zsh
  /// grammar, and each function is named at its head.
  #[cfg(feature = "lang-zsh")]
  #[test]
  fn each_zsh_form_that_bash_does_not_read_parses_with_the_zsh_grammar() {
    let zsh = extract_symbols("shell", "bin/build-deck", ZSH_FORMS.as_bytes())
      .expect("a zsh script is read");
    assert!(
      !zsh.parse_errors,
      "the zsh grammar reads each form: {:?}",
      zsh.error_lines
    );
    let functions: Vec<(&str, u32)> = defs(&zsh.symbols)
      .into_iter()
      .filter(|(_, subkind, _)| *subkind == "function")
      .map(|(name, _, line)| (name, line))
      .collect();
    assert_eq!(
      functions,
      vec![
        ("dir_of", 7),
        ("font64", 2),
        ("has", 10),
        ("href", 3),
        ("words", 4)
      ]
    );
  }

  /// A HEEx template: function components as `<.name>` and as `<Module.name>`,
  /// slots, a block that spans three directives, Elixir in an attribute, in a
  /// slot and in a tag, and a `<script>` whose braces are JavaScript.
  const HEEX: &str = r#"<.header class="top">
  Listing
  <:actions>
    <.button phx-click="new">New</.button>
  </:actions>
</.header>
<MyAppWeb.CoreComponents.table id="rows" rows={visible(@rows)}>
  <:col :let={row} label="Name">{MyAppWeb.Names.full(row)}</:col>
</MyAppWeb.CoreComponents.table>
<%= if allowed?(@user) do %>
  <.modal id="m" />
<% else %>
  <p>{gettext("Closed")}</p>
<% end %>
<.footer />
<script>
  let n = 0;
  if (ready) { n++ }
</script>
"#;

  /// A component module: a `~H` template with function components as `<.name>`
  /// and as `<Module.name>`, and a call by an alias in an attribute.
  const SIGIL: &str = r#"defmodule MyAppWeb.Cards do
  use Phoenix.Component
  alias MyApp.Formats

  def card(assigns) do
    ~H"""
    <.panel title={Formats.title(@card)}>
      <MyAppWeb.Layouts.flash kind={:info} />
      <.item :for={item <- @items} item={item} />
    </.panel>
    """
  end
end
"#;

  /// ST4ef9a52 AT-9aa3a24d.2: a context question for a function component
  /// finds each call in a `.heex` file, as `<.name>` and as `<Module.name>`,
  /// and the remote call carries its module as the qualifier.
  #[test]
  fn a_heex_template_names_each_function_component_it_calls() {
    let heex = extract_symbols("elixir", "lib/web/page.html.heex", HEEX.as_bytes())
      .expect("a template is read");
    let got = refs(&heex.symbols);
    has(&got, ("header", "call", None, None, 1));
    has(&got, ("button", "call", None, None, 4));
    has(
      &got,
      ("table", "call", Some("MyAppWeb.CoreComponents"), None, 7),
    );
    has(&got, ("modal", "call", None, None, 11));
    has(&got, ("footer", "call", None, None, 15));
    let table = heex
      .symbols
      .iter()
      .find(|row| row.name == "table")
      .expect("the remote call is a row");
    assert_eq!(table.level, 2, "a call with its module is level 2");
    // A closing tag names the call again, so it is not a row of its own.
    assert_eq!(calls(&heex.symbols, "header"), vec![1]);
    assert_eq!(calls(&heex.symbols, "button"), vec![4]);
    assert_eq!(calls(&heex.symbols, "table"), vec![7]);
    assert!(
      !heex.parse_errors,
      "the template and the Elixir in it parse whole, and the braces in <script> are not Elixir"
    );
    // The control: in a <div>, the same braces are an expression, and `n++` is
    // not Elixir.
    let in_a_div = HEEX
      .replace("<script>", "<div>")
      .replace("</script>", "</div>");
    let control = extract_symbols("elixir", "lib/web/page.html.heex", in_a_div.as_bytes())
      .expect("a template is read");
    assert!(
      control.parse_errors,
      "the control: outside <script>, `{{ n++ }}` is read as Elixir"
    );
  }

  /// ST4ef9a52 AT-9aa3a24d.4: a context question for a function component
  /// finds each call inside a `~H` sigil of an `.ex` file, at the line of the
  /// call in that file.
  #[test]
  fn a_sigil_template_names_each_function_component_at_its_line_in_the_file() {
    let ex = extract_symbols("elixir", "lib/my_app_web/cards.ex", SIGIL.as_bytes())
      .expect("the module is read");
    let got = refs(&ex.symbols);
    has(&got, ("panel", "call", None, None, 7));
    has(&got, ("flash", "call", Some("MyAppWeb.Layouts"), None, 8));
    has(&got, ("item", "call", None, None, 9));
    assert_eq!(
      calls(&ex.symbols, "panel"),
      vec![7],
      "the closing tag is not a row"
    );
    let flash = ex
      .symbols
      .iter()
      .find(|row| row.name == "flash")
      .expect("the remote call is a row");
    assert_eq!(
      flash.container.as_deref(),
      Some("MyAppWeb.Cards"),
      "a call in the template is in the module around it"
    );
    assert!(!ex.parse_errors, "the module and its template parse whole");
  }

  /// ST4ef9a52 AT-9aa3a24d.5: a context question for an Elixir function finds
  /// each call inside a HEEx expression, in a `.heex` file and in a `~H` sigil.
  #[test]
  fn an_elixir_call_in_a_template_expression_is_named() {
    let heex = extract_symbols("elixir", "lib/web/page.html.heex", HEEX.as_bytes())
      .expect("a template is read");
    let got = refs(&heex.symbols);
    has(&got, ("visible", "call", None, None, 7));
    has(&got, ("full", "call", Some("MyAppWeb.Names"), Some(1), 8));
    has(&got, ("allowed?", "call", None, None, 10));
    has(&got, ("gettext", "call", None, None, 13));
    assert!(
      !heex.parse_errors,
      "each expression, and the block across its three directives, parses whole"
    );
    let ex = extract_symbols("elixir", "lib/my_app_web/cards.ex", SIGIL.as_bytes())
      .expect("the module is read");
    // The alias before the template expands the module that the call names.
    has(
      &refs(&ex.symbols),
      ("title", "call", Some("MyApp.Formats"), Some(1), 7),
    );
  }

  /// A module that reads fields and calls through a variable, an alias and
  /// `__MODULE__`, each with and without parentheses.
  const FIELDS: &str = "defmodule MyApp.Web do
  def f(socket, mod) do
    socket.assigns.user
    mod.run(1)
    mod.each do
      :ok
    end
    Repo.all
    __MODULE__.g
  end
end
";

  /// Issue Ied1b1f0: `map.key` with no parentheses reads a field, so it names
  /// no function, in an `.ex` file and in a template. A dot with parentheses or
  /// a `do` block is a call, and so is a dot on an alias or on `__MODULE__`.
  #[test]
  fn a_field_read_names_no_function() {
    let ex = extract_symbols("elixir", "lib/my_app/web.ex", FIELDS.as_bytes())
      .expect("the module is read");
    assert!(!ex.parse_errors, "the module parses whole");
    for field in ["assigns", "user"] {
      assert_eq!(
        calls(&ex.symbols, field),
        Vec::<u32>::new(),
        "`{field}` is a field read"
      );
    }
    let got = refs(&ex.symbols);
    has(&got, ("run", "call", None, None, 4));
    has(&got, ("each", "call", None, None, 5));
    has(&got, ("all", "call", Some("Repo"), None, 8));
    has(&got, ("g", "call", Some("MyApp.Web"), None, 9));
    let heex = extract_symbols(
      "elixir",
      "lib/my_app_web/live/admin_live.html.heex",
      b"<p>{@stats.queue.pending}</p>\n",
    )
    .expect("a template is read");
    assert!(!heex.parse_errors, "the template parses whole");
    assert_eq!(
      refs(&heex.symbols),
      Vec::<Written>::new(),
      "a field read in a template names no function"
    );
  }

  /// A HEEx template with a `case` block across directives: each clause opens
  /// in a directive of its own, and the body of each clause is template.
  const CASE: &str = r#"<%= case fetch(@id) do %>
  <% {:ok, item} -> %>
    <.item item={item} />
  <% {:error, reason} -> %>
    <p>{explain(reason)}</p>
<% end %>
"#;

  /// ST4ef9a52 AT-9aa3a24d.6: a `case` block whose clauses open in directives
  /// of their own parses whole, as EEx reads it, and the calls in it are named.
  #[test]
  fn a_case_block_across_directives_parses_whole() {
    let heex = extract_symbols("elixir", "lib/web/show.html.heex", CASE.as_bytes())
      .expect("a template is read");
    assert!(
      !heex.parse_errors,
      "the body of each clause is template, and the block parses whole"
    );
    let got = refs(&heex.symbols);
    has(&got, ("fetch", "call", None, None, 1));
    has(&got, ("item", "call", None, None, 3));
    has(&got, ("explain", "call", None, None, 5));
  }

  /// A HEEx template whose `<script>` and `<style>` hold text that the HEEx
  /// grammar cannot read as template: an arrow function, a `<` comparison and a
  /// child selector.
  const RAW: &str = r#"<.panel>
  <p>{greet(@user)}</p>
</.panel>
<script>
  const ready = (n) => n < 3;
</script>
<style>
  .panel > p { margin: 0; }
</style>
"#;

  /// ST4ef9a52 AT-9aa3a24d.7: the body of a `<script>` or a `<style>` is raw
  /// text, as Phoenix reads it, so an error node inside one does not make the
  /// template not whole, and the same text outside one does.
  #[test]
  fn a_script_or_style_body_is_raw_text() {
    let heex = extract_symbols("elixir", "lib/web/panel.html.heex", RAW.as_bytes())
      .expect("a template is read");
    assert!(
      !heex.parse_errors,
      "the JavaScript and the CSS are raw text, so the template parses whole"
    );
    let got = refs(&heex.symbols);
    has(&got, ("panel", "call", None, None, 1));
    has(&got, ("greet", "call", None, None, 2));
    // The control: in a <div>, the same JavaScript is template, and neither
    // `=>` nor `n < 3` is.
    let in_a_div = RAW
      .replace("<script>", "<div>")
      .replace("</script>", "</div>");
    let control = extract_symbols("elixir", "lib/web/panel.html.heex", in_a_div.as_bytes())
      .expect("a template is read");
    assert!(
      control.parse_errors,
      "the control: outside <script>, the JavaScript is read as template"
    );
  }

  /// The property of Intent.app's `Theme.swift` that tree-sitter-swift 0.7.3
  /// read with two parse errors: an optional cast with a default, three times
  /// over, one `let` after another.
  const CASTS: &str = r#"extension Bundle {
  var intentVersionString: String {
    let version = infoDictionary?["CFBundleShortVersionString"] as? String ?? "dev"
    let build = infoDictionary?["CFBundleVersion"] as? String ?? "0"
    let commit = infoDictionary?["IntentCommit"] as? String ?? "dev"
    return "\(version) (build \(build), \(commit))"
  }
}
"#;

  /// Issue I96b6a0e: tree-sitter-swift 0.7.4 reads each optional cast with a
  /// default, so the file parses whole and names its property.
  #[cfg(feature = "lang-swift")]
  #[test]
  fn an_optional_cast_with_a_default_parses_whole() {
    let swift =
      extract_symbols("swift", "Theme.swift", CASTS.as_bytes()).expect("a swift file is read");
    assert!(
      !swift.parse_errors,
      "0.7.3 gave an error node on the second and the third cast"
    );
    assert_eq!(
      defs(&swift.symbols),
      vec![("intentVersionString", "property", 2)]
    );
  }

  /// `\[` and `\]` in a `#` or `%` pattern, as in `bin/.devbin/cmd/shared/
  /// artefact.lib` at lines 89 to 117.
  const BRACKETS: &str = r#"#!/usr/bin/env bash
before() {
  echo one
}

marker_of() {
  local marker="$1" key="$2"
  marker="${marker#\[intent-$key:}"
  printf '%s' "${marker%\]}"
}

after() {
  echo two
}
"#;

  /// Issue Ie56432d: the error lines are the lines of the tokens that the
  /// parse could not place. Each function head that a fault loses is on one
  /// of them, and the lines of a function that parsed are on none.
  #[cfg(feature = "lang-bash")]
  #[test]
  fn each_head_that_a_fault_loses_is_on_an_error_line() {
    let shell =
      extract_symbols("shell", "lib/marker", BRACKETS.as_bytes()).expect("a bash file is read");
    assert!(
      shell.parse_errors,
      "the grammar does not read `\\[` in a pattern"
    );
    let lines = shell
      .error_lines
      .expect("the read places each fault at a line");
    let found = defs(&shell.symbols);
    assert!(
      found.iter().all(|(name, _, _)| *name != "marker_of"),
      "the fault loses the head of marker_of, as at artefact.lib:89: {found:?}"
    );
    each_head_is_named_or_on_an_error_line(BRACKETS, &found, &lines);
    assert!(
      (2..=4).all(|at| !crate::index::in_ranges(&lines, at)),
      "before parsed, so its lines are on no error line: {lines:?}"
    );
  }

  /// `$' \t\n'` in a case pattern, as in `bin/.devbin/lib/helpers` at line
  /// 551, then a quote in a later comment.
  const QUOTE: &str = r#"#!/usr/bin/env bash
has_words() {
  case "$1" in
    *[!$' \t\n']*) return 0 ;;
  esac
  return 1
}

nonempty_lines() {
  local line n=0
  while IFS= read -r line; do
    if [ -n "$line" ]; then n=$((n + 1)); fi
  done <<<"$1"
  printf '%s\n' "$n"
  return 0
}

# Each option's words.
run_words() {
  :
}
"#;

  /// Issue Ie56432d: a quote that the grammar misreads opens a string that
  /// runs to the next quote, and that string parses. Its lines are error
  /// lines, so the head of each function in it is on one of them.
  #[cfg(feature = "lang-bash")]
  #[test]
  fn a_string_that_a_misread_quote_opens_is_on_the_error_lines() {
    let shell =
      extract_symbols("shell", "lib/words", QUOTE.as_bytes()).expect("a bash file is read");
    let lines = shell
      .error_lines
      .expect("the read places each fault at a line");
    let found = defs(&shell.symbols);
    assert!(
      found.iter().all(|(name, _, _)| *name != "nonempty_lines"),
      "the string hides the head of nonempty_lines, as at helpers:562: {found:?}"
    );
    each_head_is_named_or_on_an_error_line(QUOTE, &found, &lines);
  }

  /// Each `name() {` head in `text` is in `found`, or it is on one of `lines`.
  fn each_head_is_named_or_on_an_error_line(
    text: &str,
    found: &[(&str, &str, u32)],
    lines: &[crate::index::LineRange],
  ) {
    for (line, at) in text.lines().zip(1u32..) {
      let Some(name) = line.strip_suffix("() {") else {
        continue;
      };
      assert!(
        found.iter().any(|(def, _, _)| *def == name) || crate::index::in_ranges(lines, at),
        "{name} at line {at} is named, or it is on an error line: {lines:?}"
      );
    }
  }
}
