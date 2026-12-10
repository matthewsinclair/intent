//! **THE ONE SEARCH ANSWER, AND NOTHING IN IT IS ASSEMBLED TWICE** (AC-19.1,
//! AC-19.2).
//!
//! Every search surface -- the terminal, `--json`, the MCP tool, and the
//! explorer's pane when WP-21 builds it -- renders THIS value, produced by one
//! facade call. The alternative, which is what a CLI usually grows, is each
//! surface assembling its own shape from the same rows: they agree on the day
//! they are written and drift the first time one of them gains a field.
//!
//! The types here are pure. They hold no store, read no disk and ask nothing
//! what time it is; the impure half is `Facade::search_all`, which fills them.
//!
//! **A TIER IS A GROUP AND A CORPUS IS AN ENTRY** -- the design's structural
//! claim, and the reason this file exists before the corpus it will carry.
//! WP-20's structural tier and WP-23's semantic tier each add a GROUP, so the
//! CLI's contract and the MCP tool's schema do not move when they land. cc's
//! source corpus adds an ENTRY to [`IndexFreshness::corpora`] and rows to the
//! lexical group, and moves nothing at all. If adding a corpus ever looks like
//! it needs a group, one of the two halves is wrong and it is an argument
//! rather than a patch.

use crate::id::IdKind;
use crate::index::corpus::{Corpus, SkipReason};
use crate::index::resolved::{self, Row, Run};
use crate::index::status::PATHS_NAMED;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The staleness policy the canon corpus is indexed under (D24).
///
/// **It is a constant HERE only until cc's `file_index` carries the column**
/// (WP-18), at which point this value is read from the row like every other
/// corpus's and this constant goes. It is stated rather than omitted because a
/// freshness block that names the corpus and not how its freshness is decided
/// tells a reader the question was never asked.
pub const CANON_POLICY: &str = "hash";

/// The key a corpus appears under in [`IndexFreshness::corpora`].
///
/// **THE TAXONOMY IS cc's [`crate::index::corpus::Corpus`] AND THIS IS ITS ONLY
/// RENDERING** (vc, 2026-09-12: the `corpus` column's values are the
/// namespace). A `&str` constant per corpus in this file would be a second
/// spelling of a taxonomy that already has a home, and the two would agree
/// until a corpus was added. This match is exhaustive, so a new variant breaks
/// the build HERE, which is the failure that gets fixed rather than the one
/// that ships.
pub fn corpus_key(corpus: &Corpus) -> &'static str {
  match corpus {
    Corpus::Canon => "canon",
    Corpus::Prose => "prose",
    Corpus::Code { .. } => "code",
  }
}

/// One search answer.
///
/// **BOTH DENOMINATORS TRAVEL** (`matched`, `returned`), the `events` page
/// pattern: a capped result that reported only what it returned would be a
/// silent subset, and a caller cannot tell one from a complete answer.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchAnswer {
  /// The operator's words, not the FTS5 expression they became.
  pub query: String,
  pub index: IndexFreshness,
  /// One group per tier PRESENT. A tier with no hits is an EMPTY group and
  /// never an absent one: absence would say the tier does not exist.
  pub groups: Vec<TierGroup>,
  /// A tier the caller asked for by name that this project cannot answer, with
  /// the reason (issue 0356).
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub unanswered: Vec<Unanswered>,
  /// What an answer asked by target asked (ST0076 WP-07); absent on every
  /// other answer.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub target: Option<TargetAsked>,
  /// What the index matched across the groups carried, before any cap.
  pub matched: usize,
  /// The rows the answer carries: the length of every group's hits.
  pub returned: usize,
}

impl SearchAnswer {
  /// The JSON of this answer as an outline of `path`, which says once what
  /// every hit of one file shares (issue Ie844c4a).
  ///
  /// **AN OUTLINE'S HITS ARE ONE FILE'S, SO THEIR PATH AND LANGUAGE ARE SAID
  /// ONCE.** Each hit repeated them, with a structural score of 0 that ranks
  /// nothing, and the outline of a 949-line file came to 59 KB, too large for
  /// a reader to take in. Here `outline` carries the path and the language, and
  /// each hit leaves out those two and its score. An outline of definitions
  /// alone also says their kind and level once: every hit is a definition, read
  /// at level 1. An outline that lists references
  /// ([`SearchQuery::outline_lists_references`]) keeps each hit's kind and level,
  /// which differ from hit to hit.
  ///
  /// **A HIT KEEPS EACH VALUE THAT IS NOT THE OUTLINE'S**, so nothing is lost:
  /// a reader takes a hit's field from the hit, or else from `outline`. A
  /// language goes into `outline` only when every hit has the same one, so an
  /// outline with no hits names none.
  ///
  /// **ONLY THE JSON FACES TAKE IT**: the terminal's `--json` and the MCP tool.
  /// The [`Hit`] type, the terminal's rows and the daemon's wire stay whole, and
  /// the daemon answers no outline.
  pub fn outline_json(
    &self,
    path: &str,
    ask: &SearchQuery,
  ) -> serde_json::Result<serde_json::Value> {
    use serde_json::{Value, json};
    let langs: BTreeSet<&str> = self
      .groups
      .iter()
      .flat_map(|group| group.hits.iter())
      .filter_map(|hit| hit.lang.as_deref())
      .collect();
    let mut shared = serde_json::Map::new();
    shared.insert("path".to_string(), json!(path));
    if langs.len() == 1
      && let Some(lang) = langs.first()
    {
      shared.insert("lang".to_string(), json!(lang));
    }
    if !ask.outline_lists_references() {
      shared.insert("kind".to_string(), json!(HitKind::Def.as_str()));
      shared.insert("level".to_string(), json!(1));
    }
    let mut envelope = serde_json::to_value(self)?;
    let hits = envelope
      .get_mut("groups")
      .and_then(Value::as_array_mut)
      .into_iter()
      .flatten()
      .filter_map(|group| group.get_mut("hits").and_then(Value::as_array_mut))
      .flatten()
      .filter_map(Value::as_object_mut);
    for hit in hits {
      for (key, value) in &shared {
        if hit.get(key) == Some(value) {
          hit.remove(key);
        }
      }
      if hit.get("score") == Some(&json!(0.0)) {
        hit.remove("score");
      }
    }
    if let Some(object) = envelope.as_object_mut() {
      object.insert("outline".to_string(), Value::Object(shared));
    }
    Ok(envelope)
  }

  /// What a reader of this answer's symbol hits must know before trusting
  /// them, or `None` when there is nothing to say.
  ///
  /// **IT NAMES THE LEVEL THAT ANSWERED** (ST0076 WP-04, AC-04.1): which of
  /// the three levels the hits were read at, what that level means, and for
  /// each language in the answer what its references do not cover yet. A
  /// reference list that did not say so would be read as every caller.
  ///
  /// An answer whose target no resolved row names says it cannot tell a target
  /// nothing references from a misspelt one. **WHERE LEVEL 3 COULD NOT ANSWER
  /// IS [`Self::resolution_notes`]'s**, and only for an answer that asks
  /// references (issue I58ea971).
  pub fn symbol_note(&self) -> Option<String> {
    let symbols: Vec<(&Hit, &SymbolFacts)> = self
      .groups
      .iter()
      .flat_map(|group| group.hits.iter())
      .filter_map(|hit| hit.symbol.as_ref().map(|facts| (hit, facts)))
      .collect();
    let mut levels: Vec<u8> = symbols.iter().map(|(_, facts)| facts.level).collect();
    levels.sort_unstable();
    levels.dedup();
    let mut langs: Vec<&str> = symbols
      .iter()
      .filter_map(|(hit, _)| hit.lang.as_deref())
      .collect();
    langs.sort_unstable();
    langs.dedup();
    let mut parts: Vec<String> = levels
      .iter()
      .map(|level| format!("level {level}: {}", level_words(*level)))
      .collect();
    parts.extend(
      langs
        .iter()
        .filter_map(|lang| crate::index::symbols::what_a_reference_misses(lang))
        .map(str::to_string),
    );
    if let Some(asked) = &self.target
      && !asked.named
    {
      parts.push(format!(
        "no resolved reference names `{}`: {UNKNOWN_TARGET}",
        asked.target
      ));
    }
    if parts.is_empty() {
      None
    } else {
      Some(parts.join("; "))
    }
  }

  /// One line for each language in the ask's reach whose level 3 is not
  /// current, in [`resolution_words`] (ST0076 WP-07, AC-07.1; issue I58ea971).
  /// `ask` is the query the face asked, and `by_context` says that it asked by
  /// context.
  ///
  /// **ONLY FOR AN ANSWER THAT ASKS REFERENCES** (ic, 2026-12-10): one asked by
  /// context, by kind `ref` or by target. A definition and a text hit are read
  /// from syntax, so level 3 does not change them. An answer asked by target
  /// gets its lines with no hits too, because a target is level 3's question.
  /// Every face applies this one rule, and `index.resolution` stays on every
  /// JSON answer.
  ///
  /// **THE REACH IS THE ASK'S LANGUAGES WHERE IT NAMES ANY**, else every
  /// language that the answer's `index.resolution` names.
  pub fn resolution_notes(&self, ask: &SearchQuery, by_context: bool) -> Vec<String> {
    let asks_references = by_context || ask.kinds.contains(&HitKind::Ref) || self.target.is_some();
    if !asks_references {
      return Vec::new();
    }
    self
      .index
      .resolution
      .iter()
      .filter(|(lang, _)| ask.langs.is_empty() || ask.langs.contains(lang))
      .map(|(lang, state)| resolution_words(lang, state))
      .collect()
  }
}

/// What an answer asked by target asked (ST0076 WP-07, AC-07.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetAsked {
  /// The target as the caller spelled it.
  pub target: String,
  /// Whether any resolved row names it. An answer about a target none names is
  /// empty, and its note says [`UNKNOWN_TARGET`].
  pub named: bool,
}

/// What an empty answer about a target no resolved row names says, and the
/// register quotes verbatim (vc's refinement of AC-07.2).
pub const UNKNOWN_TARGET: &str = "a target nothing references and a misspelt one read the same";

/// What a symbol row's `level` means, in the words every surface uses.
pub fn level_words(level: u8) -> &'static str {
  match level {
    1 => {
      "read from the file's syntax and matched by name, never resolved to the definition it names"
    }
    2 => {
      "read from the file's syntax with the qualifier it was written with, a Rust path as written or an Elixir module with the file's own aliases and `__MODULE__` expanded, still never resolved to the definition it names"
    }
    3 => "resolved to the definition it names by the language's own toolchain",
    _ => "a level this build does not describe",
  }
}

/// The rules a reader of a search answer follows, one constant each, in the
/// words that every text which publishes a rule carries (ST4ef9a52, WPs
/// 378a75d1 and f0ff58b9, design.md sections 6.6 and 6.7). One home, as
/// [`level_words`] is for the levels, so a text that drops a rule or words it
/// differently fails the test that pins it here.
///
/// **THE WORDS ARE THE CONTRACT, AND THEY NAME NO FACE.** A text that says
/// where its face lists the files says it in a sentence of its own, so the
/// MCP texts and the CLI's root file carry the same words.
pub mod rule {
  /// What `lang` and `path` do to `complete`.
  pub const REACH: &str =
    "lang and path narrow what the answer must cover, and complete is judged for that reach alone";
  /// The grep rule: the listed files are the remedy.
  pub const GREP: &str = "grep the files that it lists, and trust the index for every other file";
  /// A list capped at [`crate::index::status::PATHS_NAMED`] points on. The
  /// status report caps its lists too, so the words name `--all` (issue
  /// Ia8b69ff).
  pub const CAPPED: &str =
    "where an entry's paths_total is more than its list, intent index status --all lists them all";
  /// An index that has never read the whole tree (`built: false`).
  pub const UNBUILT: &str = "the index has not read this tree: grep, and tell the person that intent index rebuild reads it";
  /// How the index finds a file's language (cc's rule, WP f2b25cd5): the
  /// extension decides first, and the index reads only the first line.
  pub const LANGUAGE: &str = "the index finds a file's language by its extension, and for a file whose extension names none, by a #! line or a # shellcheck shell= line on its first line";
}

/// Every rule, for the text that carries them all: the `search` row's
/// `when_to_use`, which is the tool's description (WP 378a75d1). The MCP
/// server's instructions point to that description and do not repeat it
/// (3.7.1).
pub fn published_rules() -> &'static [&'static str] {
  &[
    rule::REACH,
    rule::GREP,
    rule::CAPPED,
    rule::UNBUILT,
    rule::LANGUAGE,
  ]
}

/// The rules of `rules` that `text` does not carry, in the order given.
///
/// **ONE COMPARISON FOR EVERY TEXT.** A text carries a rule when the rule's
/// words are in it, with case, backticks and a flag's `--` set aside: a
/// passage in capitals, a name marked as code and the CLI's `--lang` each
/// carry it.
pub fn rules_missing_from<'r>(text: &str, rules: &[&'r str]) -> Vec<&'r str> {
  let plain = |text: &str| text.replace('`', "").replace("--", "").to_lowercase();
  let text = plain(text);
  rules
    .iter()
    .copied()
    .filter(|&rule| !text.contains(&plain(rule)))
    .collect()
}

/// One language's level 3 as a search answer reports it when it is not
/// current (ST0076 WP-07, AC-07.1).
///
/// **NO COUNTS.** What a run matched and dropped is `intent index status`'s to
/// report; an answer carries what a reader must know before trusting a hit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolutionState {
  /// `missing`, `failed`, `stale` or `unresolved`.
  pub state: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub tool: Option<String>,
  /// Where a failed run failed, when the tool named it.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub path: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub line: Option<u32>,
  /// What the tool said, for a run that stored nothing.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub detail: Option<String>,
  /// The first `STALE_NAMED` files whose resolved rows no longer describe
  /// the bytes the index holds, in path order. A reference in one keeps its
  /// syntax level.
  ///
  /// **BOUNDED, WITH THE TOTAL BESIDE IT** (issue 0549). Every answer carried
  /// the whole list, and it does not change between answers until `intent
  /// index resolve` runs, so an agent paid for every stale file on every
  /// lookup. `intent index status --all` lists them all.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub stale: Vec<String>,
  /// How many files are stale in all, of which `stale` names the first few.
  #[serde(default, skip_serializing_if = "is_zero")]
  pub stale_total: usize,
  /// Why the language's level 3 is in this state: [`resolution_cause`]
  /// (issue I58ea971).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub cause: Option<String>,
  /// The step a person takes to make it current: [`resolution_remedy`]
  /// (issue I58ea971).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub remedy: Option<String>,
}

fn is_zero(n: &usize) -> bool {
  *n == 0
}

impl ResolutionState {
  /// `lang`'s run as an answer reports it, or `None` when
  /// [`Run::language_state`] names the language current.
  ///
  /// **THE STATE IS THE ONE EVERY FACE NAMES** (ST0090 WP-01): the derivation
  /// lives on `Run`, so this answer and `intent index status` cannot name one
  /// run two ways. A run that failed keeps its state and lists the stale files
  /// beside it.
  pub fn of(lang: &str, run: &Run) -> Option<Self> {
    let state = run.language_state();
    if state == resolved::CURRENT {
      return None;
    }
    let tool = Some(run.tool.clone()).filter(|tool| !tool.is_empty());
    Some(Self {
      state: state.to_string(),
      cause: resolution_cause(state, Some(run)),
      remedy: resolution_remedy(lang, state, tool.as_deref()),
      tool,
      path: run.path.clone(),
      line: run.line,
      detail: run.detail.clone(),
      stale: run.stale.iter().take(STALE_NAMED).cloned().collect(),
      stale_total: run.stale.len(),
    })
  }

  /// How many files are stale. A peer that sent the whole list and no total
  /// is read as the list's length.
  pub fn stale_count(&self) -> usize {
    self.stale_total.max(self.stale.len())
  }
}

/// A resolver this build carries, as a search answer reads one (ST0076 WP-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Carried {
  pub lang: &'static str,
  pub tool: &'static str,
  pub manifest: resolved::Manifest,
}

/// The carried resolvers an answer asks the index about before naming their
/// language: each whose last run did not store, and each the project declares
/// that no run has recorded. Whether the index holds each one's manifest is
/// asked of these alone.
pub fn manifest_questions<'a>(
  runs: &BTreeMap<String, Run>,
  declared: &[String],
  carried: &'a [Carried],
) -> Vec<&'a Carried> {
  carried
    .iter()
    .filter(|reader| match runs.get(reader.lang) {
      Some(run) => run.state != resolved::CURRENT,
      None => declared.iter().any(|d| d == reader.lang),
    })
    .collect()
}

/// Every language whose level 3 is not current (ST0076 WP-07, AC-07.1): each
/// run on record that did not store or has stale files, and each declared
/// language no run has recorded, as `unresolved`.
///
/// `carried` is every resolver this build carries, and `applies` those of
/// [`manifest_questions`] whose manifest the index holds.
///
/// **A LANGUAGE THE PROJECT HOLDS NOTHING FOR IS NOT NAMED** (vc, 2026-09-17),
/// whether no run is on record or the last one failed. An estate that declares
/// Elixir and holds no `mix.exs` would otherwise say so in every answer, for as
/// long as it had no `mix.exs`, and nothing a person could run would change it:
/// the permanent false alarm the store keeps out, arriving through the envelope
/// instead. The record itself is left as it is, so `intent index status` still
/// shows the failed run. A run of a language this build does not carry has no
/// manifest to ask about, and is named as recorded.
pub fn resolution_states(
  runs: &BTreeMap<String, Run>,
  carried: &[Carried],
  applies: &[&Carried],
) -> BTreeMap<String, ResolutionState> {
  let carries = |lang: &str| carried.iter().any(|reader| reader.lang == lang);
  let holds = |lang: &str| applies.iter().any(|reader| reader.lang == lang);
  let mut out: BTreeMap<String, ResolutionState> = runs
    .iter()
    .filter(|(lang, run)| run.state == resolved::CURRENT || !carries(lang) || holds(lang))
    .filter_map(|(lang, run)| ResolutionState::of(lang, run).map(|state| (lang.clone(), state)))
    .collect();
  for reader in applies
    .iter()
    .filter(|reader| !runs.contains_key(reader.lang))
  {
    out.insert(
      reader.lang.to_string(),
      ResolutionState {
        state: resolved::UNRESOLVED.to_string(),
        tool: Some(reader.tool.to_string()),
        path: None,
        line: None,
        detail: None,
        stale: Vec::new(),
        stale_total: 0,
        cause: resolution_cause(resolved::UNRESOLVED, None),
        remedy: resolution_remedy(reader.lang, resolved::UNRESOLVED, Some(reader.tool)),
      },
    );
  }
  out
}

/// One language's run as `intent index status` reports it in JSON: the run's
/// own fields, its stale paths named as the report names its lists (issue
/// Ia8b69ff), and `cause` and `remedy` beside them where the language is not
/// current (issue I58ea971).
#[derive(Debug, Serialize)]
pub struct RunReport<'a> {
  #[serde(flatten)]
  pub run: crate::index::resolved::NamedRun<'a>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub cause: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub remedy: Option<String>,
}

/// Every language's run as a [`RunReport`], keyed as `runs` is, with its stale
/// paths named as `listing` says.
///
/// **ONE HOME FOR THE STATUS JSON'S RESOLUTION**: the status report
/// ([`crate::index::status::report`]) that both JSON faces serialise takes it
/// from here, so the two faces cannot word one run two ways, and a search
/// answer's [`ResolutionState`] takes its two strings from the same functions.
pub fn resolution_report<'a>(
  runs: &'a BTreeMap<String, Run>,
  listing: &crate::index::status::Listing,
) -> BTreeMap<&'a str, RunReport<'a>> {
  runs
    .iter()
    .map(|(lang, run)| {
      let state = run.language_state();
      let tool = Some(run.tool.as_str()).filter(|tool| !tool.is_empty());
      let report = RunReport {
        run: crate::index::resolved::NamedRun {
          run,
          stale: listing.named(&run.stale),
        },
        cause: resolution_cause(state, Some(run)),
        remedy: resolution_remedy(lang, state, tool),
      };
      (lang.as_str(), report)
    })
    .collect()
}

/// What each state of a language's level 3 means, in the words every surface
/// uses and the register quotes verbatim (ST0076 WP-07, AC-07.1).
pub fn resolution_phrase(state: &str) -> &'static str {
  match state {
    resolved::MISSING => {
      "its toolchain is not where Intent can run it, so only what an earlier run stored answers at level 3"
    }
    resolved::FAILED => {
      "its last resolution run failed, so only what an earlier run stored answers at level 3"
    }
    // **BOTH CAUSES, BECAUSE THE STATE DOES NOT SAY WHICH** (issue I784eb2a):
    // a file is stale when its bytes moved, or when the extractor did and the
    // stored run was joined under the older version (`Run::language_state`).
    // An upgrade that moves the extractor makes every resolved file stale, and
    // "the files it lists changed" was then false for every one of them.
    resolved::STALE => {
      "the files it lists changed, or the index's extractor did, since they were resolved, so their references answer at their syntax level until the next run"
    }
    resolved::UNRESOLVED => {
      "no resolution run has stored its references here, so they answer at their syntax level"
    }
    _ => "its level 3 is in a state this build does not describe",
  }
}

/// Why one language's level 3 is in `state`, in the words every face gives
/// beside the state (issue I58ea971), or `None` where there is nothing to say,
/// as for a current language.
///
/// **IT ADDS ONLY WHAT THE STATE DOES NOT CARRY** (cc, 2026-12-10). For
/// `stale` it says which of [`resolution_phrase`]'s two causes holds, and it
/// asks the extractor first, because a moved extractor makes every resolved
/// file stale: then it gives both extractor numbers. For `missing` and
/// `failed` it gives the tool, where the run stopped and what the tool said.
/// For `unresolved`, which no run describes, it is the phrase's own words.
pub fn resolution_cause(state: &str, run: Option<&Run>) -> Option<String> {
  match state {
    resolved::STALE => {
      let run = run?;
      let writes = crate::index::symbols::EXTRACTOR_VERSION;
      Some(match run.symbols_version {
        Some(joined) if joined == writes => {
          "the files it lists changed since they were resolved".to_string()
        }
        joined => format!(
          "the stored run was joined under extractor {}, and this build writes extractor {writes}, so every file it resolved is stale",
          joined.map_or_else(|| "none".to_string(), |v| v.to_string())
        ),
      })
    }
    resolved::MISSING | resolved::FAILED => {
      let run = run?;
      let at = run.path.as_ref().map(|path| match run.line {
        Some(line) => format!("at {path}:{line}"),
        None => format!("at {path}"),
      });
      let head = [Some(run.tool.clone()).filter(|tool| !tool.is_empty()), at]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
      let said = match (&run.detail, head.is_empty()) {
        (Some(detail), true) => detail.clone(),
        (Some(detail), false) => format!("{head}: {detail}"),
        (None, _) => head,
      };
      (!said.is_empty()).then_some(said)
    }
    resolved::UNRESOLVED => Some(resolution_phrase(resolved::UNRESOLVED).to_string()),
    _ => None,
  }
}

/// The step a person takes to make `lang`'s level 3 current, in the words every
/// face gives beside the state (issue I58ea971), or `None` for a current
/// language. `tool` is the run's, or the carried resolver's.
///
/// **THE VERB IS NAMED AS A PERSON'S, NEVER AS A NEXT STEP** (vc,
/// 2026-09-17): it runs the project's build, which is why it is withheld from
/// the MCP tool tier, so an agent reading this is told what resolves the
/// language and not invited to resolve it. **A STALE LEVEL 3 NAMES IT TOO**
/// (issue I784eb2a): the same run makes a stale file current again.
pub fn resolution_remedy(lang: &str, state: &str, tool: Option<&str>) -> Option<String> {
  let tool = tool.unwrap_or("its toolchain");
  let resolve = format!("`intent index resolve --lang {lang}`");
  match state {
    resolved::CURRENT => None,
    resolved::MISSING => Some(format!(
      "a person installs {tool} where Intent can run it, then runs {resolve}"
    )),
    resolved::FAILED => Some(format!(
      "a person fixes what {tool} reported, then runs {resolve}"
    )),
    _ => Some(format!(
      "a person runs {resolve}, which runs the project's build through {tool}"
    )),
  }
}

/// How many stale files a note names before it counts the rest. A bound on
/// the note, not a measurement: `index.resolution` lists every one.
const STALE_NAMED: usize = 5;

/// One language's level 3, when it is not current, as the sentence every
/// surface prints: the state, what it means, its cause, its remedy and the
/// stale files.
///
/// **THE ONE HOME FOR THESE WORDS** (AC-07.1). Every face's note reaches it
/// through [`SearchAnswer::resolution_notes`], and the register quotes
/// [`resolution_phrase`] for each state.
pub fn resolution_words(lang: &str, state: &ResolutionState) -> String {
  let mut facts: Vec<String> = Vec::new();
  // **THE CAUSE AND THE REMEDY ARE THE JSON FIELDS' WORDS** (cc, 2026-12-10):
  // the cause as the answer carries it, read off the run where the answer was
  // made, and the remedy from [`resolution_remedy`]. An unresolved language's
  // cause is the phrase this sentence already gives, so it is not said twice.
  if let Some(cause) = state
    .cause
    .as_ref()
    .filter(|_| state.state != resolved::UNRESOLVED)
  {
    facts.push(cause.clone());
  }
  facts.extend(resolution_remedy(lang, &state.state, state.tool.as_deref()));
  if !state.stale.is_empty() {
    let named: Vec<&str> = state
      .stale
      .iter()
      .take(STALE_NAMED)
      .map(String::as_str)
      .collect();
    let more = state.stale_count() - named.len();
    facts.push(match more {
      0 => format!("stale: {}", named.join(", ")),
      more => format!(
        "stale: {} and {more} more -- `intent index status --all` lists them all",
        named.join(", ")
      ),
    });
  }
  let mut words = format!(
    "level 3 in `{lang}` ({}): {}",
    state.state,
    resolution_phrase(&state.state)
  );
  for fact in facts {
    words.push_str(" -- ");
    words.push_str(&fact);
  }
  words
}

/// A tier asked for by name that did not answer, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unanswered {
  pub tier: Tier,
  pub reason: String,
}

/// **FRESHNESS IS PART OF EVERY ANSWER** (S5, AC-19.3), not a separate
/// question a caller has to know to ask. A search that cannot say whether its
/// index was complete has answered a different question from the one asked,
/// and the estate's dominant defect class is exactly that: an empty result
/// that reads as an absence.
#[derive(Debug, Clone)]
pub struct IndexFreshness {
  /// When the index was last reconciled, as the reconcile's own write stamped
  /// it.
  ///
  /// **NOTHING HERE READS A CLOCK** (D42, `one_clock.rs`): this is a column,
  /// written by the statement that performed the reconcile, and it is `None`
  /// until WP-18's reconcile exists to write it. A time read at render would
  /// be a plausible value that no event produced.
  pub reconciled_at: Option<String>,
  /// Whether the index has read the whole tree: a whole-tree reconcile is on
  /// record (ST4ef9a52, WP 6baaa180 and WP 8d3b94c2).
  ///
  /// **A FACT ABOUT THE WHOLE INDEX, AND A TEXT ANSWER READS IT TOO.** An
  /// index that a watcher filled one change at a time holds only what changed,
  /// so no answer over it is complete, whatever its tier. On the wire it
  /// defaults to `true`, so an answer from an older daemon reads as it did
  /// then.
  pub built: bool,
  /// Whether THIS answer's search reconciled the index against the tree before
  /// it queried (issue 0484).
  ///
  /// **`false` IS THE DEFAULT, AND ONLY THE DOOR THAT RECONCILED SETS `true`.**
  /// A plain search skips its reconcile where a daemon is watching the project
  /// (0443 Q1), `--no-reconcile` skips it by request, and the daemon never
  /// reconciles per query -- in all three the answer is the index as it stands,
  /// and a file written since `reconciled_at` may be missing from it while
  /// `complete` still reads `true`, because `complete` is about what the index
  /// read, not about the tree. This is the field that tells a caller which of
  /// the two it got. Defaulting to `false` means no door can claim a reconcile
  /// it did not run.
  pub reconciled: bool,
  /// The files the index holds, keyed by the names that `index status`
  /// counts under (`canon`, `prose`, `code` and `other`), with the same
  /// counts (issue I7f81d52). A skipped file is under `skipped` and not here.
  /// The keys are not enumerated here: a corpus the index gains appears in
  /// the answer the day it is added.
  pub corpora: BTreeMap<String, CorpusState>,
  /// What was in scope and deliberately not indexed, one entry for each
  /// reason ([`skipped_for`]). **A named exclusion, never a silent absence**
  /// (AC-13.2's rule, applied to the answer rather than to the corpus). A skip
  /// by policy is counted here too, and only a skip that
  /// [`Skipped::leaves_a_gap`] makes the answer incomplete (issue 0430).
  pub skipped: Vec<Skipped>,
  /// Paths whose indexed bytes no longer match the disk.
  pub stale: Vec<String>,
  /// Each language a structural answer could not see, and why (issue 0548).
  /// Empty for a question the lexical tier answered, which read every file's
  /// text whether or not a grammar could parse it.
  pub unindexed: Vec<Unindexed>,
  /// Each language whose level 3 is not current, keyed as `index_file.lang`
  /// spells it (ST0076 WP-07, AC-07.1), and empty when every language that
  /// resolves is current.
  ///
  /// **INDEX-WIDE, AND NOT PART OF `complete`.** `complete` says whether the
  /// index read the text an answer covers; level 3 is a claim about what a
  /// reference names, and each symbol hit states its own `level`. Every answer
  /// carries this, because a caller reading a reference at level 1 needs to
  /// know whether level 3 was there to be had.
  pub resolution: BTreeMap<String, ResolutionState>,
}

/// **`complete` IS COMPUTED AT SERIALISATION AND IS NOT A FIELD.** It is
/// [`IndexFreshness::complete`] over `built`, `skipped`, `stale` and `unindexed`, and holding
/// it as a field beside the facts that determine it would be a second home for one fact whose
/// failure mode is the flag saying complete while the lists say otherwise.
/// This is the whole reason `IndexFreshness` writes its own `Serialize` rather
/// than deriving one.
impl Serialize for IndexFreshness {
  fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
    use serde::ser::SerializeStruct;
    let fields = 8 + usize::from(self.reconciled_at.is_some());
    let mut out = serializer.serialize_struct("IndexFreshness", fields)?;
    out.serialize_field("complete", &self.complete())?;
    out.serialize_field("built", &self.built)?;
    out.serialize_field("reconciled", &self.reconciled)?;
    if let Some(at) = &self.reconciled_at {
      out.serialize_field("reconciled_at", at)?;
    }
    out.serialize_field("corpora", &self.corpora)?;
    out.serialize_field("skipped", &self.skipped)?;
    out.serialize_field("stale", &self.stale)?;
    out.serialize_field("unindexed", &self.unindexed)?;
    out.serialize_field("resolution", &self.resolution)?;
    out.end()
  }
}

/// **AND `complete` IS RECOMPUTED ON THE WAY IN, NEVER READ.** The envelope now
/// crosses a wire (`Op::Search`, WP-22), so it must come back as well as go
/// out -- and the field that is computed on the way out is exactly the field a
/// deserialiser must not trust. Reading it would let a peer's `complete: true`
/// sit beside a non-empty `stale`, which is the one contradiction this type is
/// shaped to make impossible. Serde ignores an unknown field by default, so
/// `complete` arrives, is not named here, and is derived again from the two
/// lists that determine it.
impl<'de> Deserialize<'de> for IndexFreshness {
  fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
    #[derive(Deserialize)]
    struct Carried {
      #[serde(default)]
      reconciled_at: Option<String>,
      // ST4ef9a52: a daemon built before the marker sends no `built`, and its
      // answer reads as it did then.
      #[serde(default = "built_on_an_older_wire")]
      built: bool,
      #[serde(default)]
      reconciled: bool,
      corpora: BTreeMap<String, CorpusState>,
      skipped: Vec<Skipped>,
      stale: Vec<String>,
      // A daemon built before issue 0548 sends no list, and its answer reads
      // as it did then.
      #[serde(default)]
      unindexed: Vec<Unindexed>,
      #[serde(default)]
      resolution: BTreeMap<String, ResolutionState>,
    }
    let carried = Carried::deserialize(deserializer)?;
    Ok(Self {
      reconciled_at: carried.reconciled_at,
      built: carried.built,
      reconciled: carried.reconciled,
      corpora: carried.corpora,
      skipped: carried.skipped,
      stale: carried.stale,
      unindexed: carried.unindexed,
      resolution: carried.resolution,
    })
  }
}

/// `built` for an answer whose sender wrote none: a daemon built before the
/// marker existed, whose answer reads as it did then.
fn built_on_an_older_wire() -> bool {
  true
}

impl IndexFreshness {
  /// The freshness of an index holding the given corpora, with nothing skipped,
  /// nothing stale, and no language's level 3 to report. `built` says whether
  /// a whole-tree reconcile is on record (ST4ef9a52), and every caller states
  /// it, because no default is safe in both directions.
  pub fn new(corpora: BTreeMap<String, CorpusState>, built: bool) -> Self {
    Self {
      reconciled_at: None,
      built,
      reconciled: false,
      corpora,
      skipped: Vec::new(),
      stale: Vec::new(),
      unindexed: Vec::new(),
      resolution: BTreeMap::new(),
    }
  }

  /// Whether this index answered the whole question it was asked: it has read
  /// the whole tree, nothing is stale, no skip left a gap, and no file the
  /// question needed symbols from was one the index did not parse (issue
  /// 0548, ST4ef9a52). A question by a name needs symbols from a file that the
  /// index cannot read whole only when the file's text can hold the name (hv
  /// decisions 162 and 166, [`unindexed_for`]). A question whose path filter
  /// matches no file that the index holds, and an outline of a file that it
  /// does not hold, are not answered whole either ([`not_held`] and
  /// [`not_held_outline`], issue I169c1b8).
  ///
  /// **A SKIP BY POLICY IS NOT INCOMPLETENESS** (issue 0430). Every whole-tree
  /// query on this repository answered `complete: false` for its binaries and
  /// one symlink, which no text query could match, and the tool's description
  /// sends a reader of `complete: false` to grep -- so the flag sent every
  /// query to grep while meaning nothing.
  pub fn complete(&self) -> bool {
    self.built && self.stale.is_empty() && self.gaps().next().is_none() && self.unindexed.is_empty()
  }

  /// What a reader is owed when the index has never read the whole tree, or
  /// `None` when it has (ST4ef9a52, WP 8d3b94c2, in ic's words). Every face
  /// prints this one sentence.
  pub fn unbuilt_note(&self) -> Option<&'static str> {
    (!self.built).then_some(
      "the index has not read this tree yet, so this answer is not complete. Run intent index rebuild to read it.",
    )
  }

  /// The skips that make this answer partial.
  pub fn gaps(&self) -> impl Iterator<Item = &Skipped> {
    self.skipped.iter().filter(|skip| skip.leaves_a_gap())
  }

  /// Say that this answer's search reconciled the index before it queried.
  /// Called only by a door that ran the reconcile (issue 0484).
  pub fn mark_reconciled(&mut self) {
    self.reconciled = true;
  }

  /// What a reader is owed when this answer did not reconcile first, or `None`
  /// when it did (issue 0484). The terminal prints it on stderr. The explorer's
  /// pane keeps its one info row for the symbol level and the partial-index
  /// notes, which its own tests hold, and carries `reconciled` in the envelope.
  pub fn unreconciled_note(&self) -> Option<String> {
    if self.reconciled {
      return None;
    }
    let since = self
      .reconciled_at
      .as_deref()
      .unwrap_or("the last reconcile");
    Some(format!(
      "answered from the index as it stands, without reconciling it against the tree first -- a file changed since {since} may be missing"
    ))
  }

  /// Record a path whose indexed bytes no longer match the disk.
  pub fn mark_stale(&mut self, path: impl Into<String>) {
    let path = path.into();
    if !self.stale.contains(&path) {
      self.stale.push(path);
    }
  }

  /// Record files of one language that a structural answer could not see,
  /// with the reason (issue 0548, ST4ef9a52).
  pub fn mark_unindexed(&mut self, unindexed: Unindexed) {
    if !self.unindexed.contains(&unindexed) {
      self.unindexed.push(unindexed);
    }
  }
}

/// One corpus's state: how its freshness is decided, and how much of it there
/// is.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CorpusState {
  /// The staleness policy, in the index's own words (`hash`,
  /// `stat-then-hash`). Rendered, never parsed.
  pub policy: String,
  /// Files indexed under this corpus. **A count with a reader**: it is what
  /// makes an empty result interpretable, which is the one use a bare number
  /// has.
  pub files: usize,
}

/// The files in scope that were not indexed for one reason ([`skipped_for`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skipped {
  pub reason: String,
  /// The first [`PATHS_NAMED`] files with this reason, in path order, where
  /// the skip leaves a gap, and none where it does not.
  ///
  /// **DEFAULTED ON THE WIRE**, as `paths_total` is: an older daemon sent one
  /// entry for each file, and such an entry reads as a reason with no file
  /// named, so a gap among them is still a gap.
  #[serde(default)]
  pub paths: Vec<String>,
  /// How many files the question reaches with this reason.
  #[serde(default)]
  pub paths_total: usize,
}

impl Skipped {
  /// Whether this skip makes a text answer partial. **A reason this build
  /// cannot read counts as a gap**: the envelope crosses a wire, and a spelling
  /// nobody here decided is never reported as whole.
  pub fn leaves_a_gap(&self) -> bool {
    SkipReason::parse(&self.reason).is_none_or(SkipReason::leaves_a_gap)
  }

  /// How many files in all have this reason: `paths_total`, or the length of
  /// `paths` where that is more.
  pub fn paths_count(&self) -> usize {
    self.paths_total.max(self.paths.len())
  }

  /// What a reader is owed for a skip that leaves a gap: the files to grep,
  /// with the rest counted, in the form of [`Unindexed::words`]. The terminal
  /// prints it.
  pub fn words(&self) -> String {
    let total = self.paths_count();
    let files = if total == 1 { "file" } else { "files" };
    let reason = &self.reason;
    if self.paths.is_empty() {
      // An entry that names no file, eg from a daemon older than `paths`.
      let count = if total == 0 {
        String::new()
      } else {
        format!("{total} ")
      };
      return format!(
        "the index did not read {count}{files} that this question can reach ({reason}). intent index status --all lists them."
      );
    }
    let those = if self.paths.len() == 1 {
      "that file"
    } else {
      "those files"
    };
    let mut words = format!(
      "the index did not read {total} {files} that this question can reach ({reason}): {}. Grep {those}.",
      self.paths.join(", ")
    );
    if let Some(rest) = the_rest(total, self.paths.len()) {
      words.push(' ');
      words.push_str(&rest);
    }
    words
  }
}

/// The skipped files that a text answer reaches, one entry for each reason
/// (issues 0370 and Ia8b69ff).
///
/// **THE REACH IS THE FILES THE QUESTION'S FILTERS LET THROUGH**, as for
/// [`unindexed_for`]: the `path` glob and the `lang` filter.
///
/// **AN ENTRY NAMES FILES ONLY WHERE ITS SKIP LEAVES A GAP.** A binary file
/// or a symlink hides no text that a query could match, so its entry counts
/// its files and names none: a site with thousands of images put each one in
/// every answer, and made the answer too large to read. An entry that leaves
/// a gap names its first [`PATHS_NAMED`] files, the files a reader greps.
pub fn skipped_for<'a>(
  held: impl IntoIterator<Item = &'a crate::index::Row>,
  ask: &SearchQuery,
) -> Vec<Skipped> {
  let mut files: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
  for row in held {
    let Some(reason) = row.skipped_reason.as_deref() else {
      continue;
    };
    let in_reach = lang_asked(ask, row.lang.as_deref())
      && ask
        .path
        .as_deref()
        .is_none_or(|glob| glob_matches(glob, &row.path));
    if in_reach {
      files.entry(reason).or_default().push(&row.path);
    }
  }
  files
    .into_iter()
    .map(|(reason, mut paths)| {
      paths.sort_unstable();
      let mut skipped = Skipped {
        reason: reason.to_string(),
        paths: Vec::new(),
        paths_total: paths.len(),
      };
      if skipped.leaves_a_gap() {
        skipped.paths = paths
          .into_iter()
          .take(PATHS_NAMED)
          .map(str::to_string)
          .collect();
      }
      skipped
    })
    .collect()
}

/// The sentence that counts the files a capped list does not name, or `None`
/// where the list names them all (issue Ia8b69ff).
fn the_rest(total: usize, named: usize) -> Option<String> {
  let more = total.saturating_sub(named);
  (more > 0).then(|| format!("And {more} more: intent index status --all lists them all."))
}

/// Files of one language that a structural answer could not see, and why
/// (issue 0548; ST4ef9a52, WP 8d3b94c2 and WP f1c524c5).
///
/// **A FILE NO GRAMMAR PARSES IS A GAP IN A STRUCTURAL ANSWER, NOT AN EMPTY
/// FILE.** A def, outline or context question finds nothing in it, and until
/// this the answer said `complete` over that nothing -- so a reader told to fall
/// back to grep only when the index is not complete never did, and read "no
/// definition" as the answer, which is also how a Highlander check concludes
/// that a name is free.
///
/// `lang` is `None` for two reasons, and `reason` says which. For
/// [`Unindexed::NO_LANGUAGE`], an outline names a file with no source
/// language: no extension, `#!` line or `# shellcheck shell=` line names one
/// ([`crate::index::corpus::lang_of_file`]). For [`Unindexed::NOT_HELD`], the
/// index holds no file at the question's path: its path filter
/// ([`not_held`]) or the file that it outlines ([`not_held_outline`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unindexed {
  pub lang: Option<String>,
  /// A [`crate::index::symbols::reason`] spelling, [`Unindexed::NO_LANGUAGE`]
  /// or [`Unindexed::NOT_HELD`].
  pub reason: String,
  /// The files that the question counts ([`unindexed_for`]) with this
  /// language and this reason, in path order, up to [`PATHS_NAMED`] of them.
  ///
  /// **DEFAULTED ON THE WIRE**, so an answer from an older daemon, which
  /// named no files, reads as it did then.
  #[serde(default)]
  pub paths: Vec<String>,
  /// How many files the question counts with this language and this reason,
  /// of which `paths` names the first. `intent index status --all` lists them
  /// all, with each file of this language and reason that the question does
  /// not count.
  #[serde(default)]
  pub paths_total: usize,
  /// The lines of the parse errors of each file that `paths` names, for the
  /// reason [`crate::index::symbols::reason::PARSE_ERRORS`] (issue Ie56432d).
  /// The index holds each symbol outside them. A file that an older extractor
  /// read has no key, and the whole file counts. Left out when empty.
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  pub error_lines: BTreeMap<String, Vec<crate::index::LineRange>>,
}

impl Unindexed {
  /// A file with no source language, for an outline of it.
  pub const NO_LANGUAGE: &'static str = "no-language";

  /// A path where the index holds no file (issue I169c1b8). For a path
  /// filter, the entry names no file, because the index holds none there. For
  /// an outline, it names the file.
  pub const NOT_HELD: &'static str = "not-held";

  /// How many files in all have this language and this reason: `paths_total`,
  /// or the length of `paths` where that is more.
  pub fn paths_count(&self) -> usize {
    self.paths_total.max(self.paths.len())
  }

  /// What a reader is owed, naming every file this entry names and counting
  /// the rest, in the words of design.md section 6.4 (ST4ef9a52, WP dce065c6).
  /// The terminal prints it.
  ///
  /// **THE PATHS ARE THE REMEDY.** The words name the files to grep, so a
  /// reader greps those and trusts the index for every other file. A count
  /// that the words do not name points to `intent index status --all`, which
  /// lists every file. An entry for [`Unindexed::NOT_HELD`] that names no
  /// file sends the reader to the path filter.
  pub fn words(&self) -> String {
    // The reason decides first: both of the entries with no language have one.
    if self.reason == Self::NOT_HELD {
      return match self.paths.as_slice() {
        [] => "no file that the index holds matches this question's path filter. The index holds no git-ignored file, so grep under that path.".to_string(),
        paths => format!(
          "the index does not hold {}. The index holds no git-ignored file, so read the file.",
          paths.join(", ")
        ),
      };
    }
    let Some(lang) = &self.lang else {
      return "the index gives this file no language: neither its extension nor its first line names a language that the index knows. Read the file.".to_string();
    };
    let reason = &self.reason;
    // `parse-errors` is the one reason where the index holds part of a file.
    let reads = if reason == crate::index::symbols::reason::PARSE_ERRORS {
      "can miss symbols in"
    } else {
      "names no symbols in"
    };
    let total = self.paths_count();
    let files = if total == 1 { "file" } else { "files" };
    let shown: Vec<&str> = self.paths.iter().map(String::as_str).collect();
    if shown.is_empty() {
      // An entry that names no file, eg from a daemon older than `paths`.
      let count = if total == 0 {
        String::new()
      } else {
        format!("{total} ")
      };
      return format!(
        "the index {reads} {count}{lang} {files} that this question can reach ({reason}). intent index status --all lists them."
      );
    }
    // Issue Ie56432d: a file whose error lines are known is read on those
    // lines, and only a file without them is grepped whole.
    let named: Vec<String> = shown
      .iter()
      .map(|path| crate::index::with_lines(path, self.error_lines.get(*path).map(Vec::as_slice)))
      .collect();
    let remedy = if shown
      .iter()
      .all(|path| self.error_lines.contains_key(*path))
    {
      "Read those lines: the index holds each symbol outside them."
    } else if shown.len() == 1 {
      "Grep that file."
    } else {
      "Grep those files."
    };
    let mut words = format!(
      "the index {reads} {total} {lang} {files} that this question can reach ({reason}): {}. {remedy}",
      named.join(", ")
    );
    if let Some(rest) = the_rest(total, shown.len()) {
      words.push(' ');
      words.push_str(&rest);
    }
    words
  }
}

/// Whether a `--lang` filter lets a file of `lang` through. A file with no
/// language is left out by any filter.
fn lang_asked(ask: &SearchQuery, lang: Option<&str>) -> bool {
  ask.langs.is_empty() || lang.is_some_and(|lang| ask.langs.iter().any(|asked| asked == lang))
}

/// The files a structural answer could not see, one entry for each language
/// and reason (issue 0548; ST4ef9a52, cc's ruling in the design's section 4).
///
/// **THE REACH IS THE FILES THE QUESTION'S FILTERS LET THROUGH.** A file
/// counts when the index holds it with a source language, the `path` glob and
/// the `lang` filter let it through, and the index names no symbols in it, or
/// not all of them (`reason_for`). A file with no source language never
/// counts: no grammar could name its symbols.
///
/// **A QUESTION BY A NAME COUNTS A FILE ONLY WHEN THE FILE CAN HOLD THE NAME**
/// (hv decisions 162 and 166). A question by a name is a def, ref or context
/// question, or a text question that only the structural tier answers. For
/// it, a file in the reach counts only when `holds_name` says that its text
/// can hold the name ([`may_hold`]). The rule is the same for every reason:
/// no grammar, no tags query, a language the project does not declare, no
/// parse, and parse errors. A question with no name gives `|_| true`, and
/// every file in the reach counts.
///
/// **A FILE WITH PARSE ERRORS COUNTS FOR A NAME ONLY ON ITS ERROR LINES**
/// (issue Ie56432d). The index holds each symbol outside them, so `holds_name`
/// is given the lines to read, or `None` for the whole file: a file whose
/// read placed no error at a line, and a file with any other reason.
///
/// **NO DECLARED HALF.** One stood for scripts with no extension, which the
/// index gave no language, and so it could name no file and did not read the
/// `path` filter (issue I5296638, cases 2 and 5). Detection now gives such a
/// script the language its first line names (WP f2b25cd5), so the script is
/// in the reach in its own right.
pub fn unindexed_for<'a>(
  declared: &[String],
  held: impl IntoIterator<Item = &'a crate::index::Row>,
  ask: &SearchQuery,
  holds_name: impl Fn(&str, Option<&[crate::index::LineRange]>) -> bool,
) -> Vec<Unindexed> {
  let mut files: BTreeMap<(&str, &str), Vec<&crate::index::Row>> = BTreeMap::new();
  for row in held {
    let Some(lang) = row.lang.as_deref() else {
      continue;
    };
    let in_reach = lang_asked(ask, Some(lang))
      && ask
        .path
        .as_deref()
        .is_none_or(|glob| glob_matches(glob, &row.path));
    if !in_reach {
      continue;
    }
    if let Some(reason) =
      crate::index::symbols::reason_for(lang, row.unindexed_reason.as_deref(), declared)
      && holds_name(&row.path, row.error_lines_for(reason))
    {
      files.entry((lang, reason)).or_default().push(row);
    }
  }
  files
    .into_iter()
    .map(|((lang, reason), mut rows)| {
      rows.sort_unstable_by(|a, b| a.path.cmp(&b.path));
      let named = &rows[..rows.len().min(PATHS_NAMED)];
      Unindexed {
        lang: Some(lang.to_string()),
        reason: reason.to_string(),
        paths_total: rows.len(),
        paths: named.iter().map(|row| row.path.clone()).collect(),
        error_lines: named
          .iter()
          .filter_map(|row| Some((row.path.clone(), row.error_lines_for(reason)?.to_vec())))
          .collect(),
      }
    })
    .collect()
}

/// The entry for a question whose path filter matches no file that the index
/// holds, in any corpus and of any language, or `None` (issue I169c1b8).
///
/// **THE INDEX HOLDS NO GIT-IGNORED FILE**, eg a dependency folder or an
/// ignored nested repository. A question under such a path found nothing,
/// because the index read nothing there, and the answer said `complete`, so a
/// reader concluded that the name did not exist. The entry names no file,
/// because the index holds none to name, and its words send the reader to grep
/// under the path filter. The `lang` filter does not apply: a path that holds
/// files of other languages holds files, and the answer for it is whole.
///
/// A question with no path filter gets no entry. The index cannot name a file
/// that it does not hold, so the search description says what it leaves out.
pub fn not_held<'a>(
  held: impl IntoIterator<Item = &'a crate::index::Row>,
  ask: &SearchQuery,
) -> Option<Unindexed> {
  let glob = ask.path.as_deref()?;
  let holds_one = held.into_iter().any(|row| glob_matches(glob, &row.path));
  (!holds_one).then(|| not_held_entry(Vec::new()))
}

/// The entry for an outline of a file that the index does not hold, or
/// `None` when the `lang` filter leaves the file out (issue I169c1b8). `lang`
/// is the language that the file's extension names. The outline of such a
/// file was empty and said `complete`, so a reader concluded that the file
/// defined nothing. The entry names the file, and its words send the reader to
/// read it.
pub fn not_held_outline(path: &str, lang: Option<&str>, ask: &SearchQuery) -> Option<Unindexed> {
  lang_asked(ask, lang).then(|| not_held_entry(vec![path.to_string()]))
}

/// The one shape of a [`Unindexed::NOT_HELD`] entry: no language, because the
/// index holds none for a file that it does not hold, and the files it names.
fn not_held_entry(paths: Vec<String>) -> Unindexed {
  Unindexed {
    lang: None,
    reason: Unindexed::NOT_HELD.to_string(),
    paths_total: paths.len(),
    paths,
    error_lines: BTreeMap::new(),
  }
}

/// Whether a file's text can hold a symbol that a question by `name` matches
/// (hv decisions 162 and 166): the text holds the name's [`last_segment`], in
/// the same case. `text` is the file's bytes, or `None` when the read failed.
/// `lines`, where given, are the only lines of the text that count (issue
/// Ie56432d).
///
/// **IT RESTS ON ONE FACT: THE INDEX TAKES EACH NAME FROM THE FILE'S TEXT.**
/// Each symbol that the question can match holds that segment in its own
/// name, and the index takes each name from the file's text, so a file whose
/// text does not hold the segment cannot hide a match. For a file that the
/// index did not parse, the fact holds for each name that a parse would
/// take. An extractor that builds a name, eg from a string literal, breaks
/// this rule for its language.
///
/// **IT KEEPS A FILE IT CANNOT JUDGE.** A failed read, or bytes that are not
/// UTF-8, keep the file, because nothing shows that the name is absent. An
/// empty segment, from a name that ends in a separator, is in every text. A
/// segment inside a longer word keeps the file too: the test may keep too
/// much, and it never drops a file that a match could be in.
pub fn may_hold(
  text: Option<&[u8]>,
  name: &str,
  lines: Option<&[crate::index::LineRange]>,
) -> bool {
  let segment = last_segment(name);
  match (text.map(std::str::from_utf8), lines) {
    (Some(Ok(text)), None) => text.contains(segment),
    (Some(Ok(text)), Some(lines)) => text
      .split('\n')
      .zip(1u32..)
      .any(|(line, at)| crate::index::in_ranges(lines, at) && line.contains(segment)),
    (None | Some(Err(_)), _) => true,
  }
}

/// Why an outline of `path` names no symbols, or not all of them, or `None`
/// when the index names them all (issue 0548, vc's outline rule): the file has
/// no source language, or `reason_for` gives a reason. **AN EMPTY OUTLINE OF
/// AN UNPARSED FILE IS NOT AN ANSWER.** A `--lang` filter that leaves the file
/// out asks nothing of it.
///
/// `lang`, `recorded` and `lines` are what the index holds for the file: the
/// language that detection gave it (WP f2b25cd5), the reason its last read
/// wrote, and the lines of its parse errors (issue Ie56432d).
pub fn unindexed_outline(
  path: &str,
  lang: Option<&str>,
  recorded: Option<&str>,
  lines: Option<&[crate::index::LineRange]>,
  declared: &[String],
  ask: &SearchQuery,
) -> Option<Unindexed> {
  if !lang_asked(ask, lang) {
    return None;
  }
  let reason = match lang {
    None => Unindexed::NO_LANGUAGE,
    Some(lang) => crate::index::symbols::reason_for(lang, recorded, declared)?,
  };
  let lines = lines.filter(|lines| !lines.is_empty());
  let error_lines = match (reason == crate::index::symbols::reason::PARSE_ERRORS, lines) {
    (true, Some(lines)) => BTreeMap::from([(path.to_string(), lines.to_vec())]),
    _ => BTreeMap::new(),
  };
  Some(Unindexed {
    lang: lang.map(str::to_string),
    reason: reason.to_string(),
    paths: vec![path.to_string()],
    paths_total: 1,
    error_lines,
  })
}

/// The hits of one tier, ranked within it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TierGroup {
  pub tier: Tier,
  pub hits: Vec<Hit>,
}

/// **GROUPED BY TIER, RANKED WITHIN A TIER, NEVER BLENDED** (S4). A blended
/// score across tiers is one nobody designed and nobody can debug: lexical
/// relevance and structural exactness are not the same quantity, and adding
/// them produces an order that no rule explains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
  Lexical,
  Structural,
  Semantic,
}

impl Tier {
  /// Whether this tier was asked for. An empty filter asks for all of them.
  pub fn asked(self, filter: &[Tier]) -> bool {
    filter.is_empty() || filter.contains(&self)
  }

  /// Parse the spelling a caller gives `--tier`.
  pub fn parse(word: &str) -> Option<Self> {
    Some(match word {
      "lexical" => Tier::Lexical,
      "structural" => Tier::Structural,
      "semantic" => Tier::Semantic,
      _ => return None,
    })
  }

  /// Every spelling `--tier` accepts, for the refusal that names them.
  ///
  /// **`semantic` IS IN THE VOCABULARY AND NOT IN THE BUILD** (WP-23). A filter
  /// naming it is accepted and answers nothing, which is honest: the tier is
  /// declared and unbuilt, and refusing the word would say it does not exist.
  pub const ALL: &'static [&'static str] = &["lexical", "structural", "semantic"];

  pub fn as_str(self) -> &'static str {
    match self {
      Tier::Lexical => "lexical",
      Tier::Structural => "structural",
      Tier::Semantic => "semantic",
    }
  }
}

/// What a hit IS. The canon kinds are entities; `file` is a file on disk;
/// `def` and `ref` arrive with WP-20's symbols.
///
/// **`ref` IS A NAME-MATCHED OCCURRENCE AND IS NAMED AS SUCH ON EVERY
/// SURFACE.** Without type resolution nothing here can say *caller*, and a
/// surface that said it would be the confident wrong answer this estate
/// refuses.
///
/// **A THREAD, A WORK PACKAGE AND AN ISSUE ARE [`IdKind`]'s** (ST0095 WP-14):
/// this enum keeps its own variants for the kinds that are not ids, and its id
/// variants are spelled by [`IdKind::wire`] and read through it, here and
/// nowhere else in this file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitKind {
  Def,
  Ref,
  File,
  Thread,
  Wp,
  Issue,
  Attachment,
  Project,
}

impl HitKind {
  /// Every kind, in the order a refusal names them.
  pub const ALL: [HitKind; 8] = [
    HitKind::Def,
    HitKind::Ref,
    HitKind::File,
    HitKind::Thread,
    HitKind::Wp,
    HitKind::Issue,
    HitKind::Attachment,
    HitKind::Project,
  ];

  /// The kind's one spelling on every search surface: `--kind`, a hit's JSON
  /// and the daemon's wire.
  pub fn as_str(self) -> &'static str {
    match self {
      HitKind::Def => "def",
      HitKind::Ref => "ref",
      HitKind::File => "file",
      HitKind::Thread => IdKind::Thread.wire(),
      HitKind::Wp => IdKind::WorkPackage.wire(),
      HitKind::Issue => IdKind::Issue.wire(),
      HitKind::Attachment => "attachment",
      HitKind::Project => "project",
    }
  }

  /// The hit kind of an id family.
  pub fn of_id(kind: IdKind) -> Self {
    match kind {
      IdKind::Thread => HitKind::Thread,
      IdKind::WorkPackage => HitKind::Wp,
      IdKind::Issue => HitKind::Issue,
    }
  }

  /// The kind an owner_type in the prose index stands for.
  ///
  /// **A THREAD'S, A PACKAGE'S AND AN ISSUE'S OWNER IS READ THROUGH
  /// [`IdKind::of_row`]**, the inverse of the spelling ingest writes. This read
  /// `wp` and `work_package` while ingest wrote `work-package`, so every work
  /// package's prose came back a `file` and `--kind wp` found none (issue 0708).
  ///
  /// **AN UNRECOGNISED OWNER IS A `file`, NOT A PANIC AND NOT A DROP.** The
  /// prose index carries whatever the model owns, and a kind this enum has not
  /// met is still a real hit whose path is still the answer.
  pub fn of_owner(owner_type: &str) -> Self {
    match (IdKind::of_row(owner_type), owner_type) {
      (Some(kind), _) => HitKind::of_id(kind),
      (None, "attachment") => HitKind::Attachment,
      (None, "project") => HitKind::Project,
      (None, _) => HitKind::File,
    }
  }

  /// Parse the spelling a caller gives `--kind`: the inverse of
  /// [`HitKind::as_str`].
  pub fn parse(word: &str) -> Option<Self> {
    HitKind::ALL.into_iter().find(|kind| kind.as_str() == word)
  }
}

/// A hit's kind travels as [`HitKind::as_str`] and is read back through
/// [`HitKind::parse`], so its spelling has one home on every face.
impl Serialize for HitKind {
  fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(self.as_str())
  }
}

impl<'de> Deserialize<'de> for HitKind {
  fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
    let word = String::deserialize(deserializer)?;
    HitKind::parse(&word)
      .ok_or_else(|| serde::de::Error::custom(format!("`{word}` is not a kind of hit")))
  }
}

/// One hit.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hit {
  pub kind: HitKind,
  /// What to call it: an entity's heading, a symbol's name, a file's path.
  pub name: String,
  /// The entity this belongs to, where one does (`ST0069`, an issue's id).
  ///
  /// **IT IS WHAT A READER NAVIGATES BY**, and the terminal has printed it
  /// beside every hit since search shipped. A file or a symbol has no owner
  /// and says so by absence rather than by an empty string.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub owner: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub lang: Option<String>,
  /// Project-relative.
  pub path: String,
  /// **A SPAN IS A CLAIM ABOUT THE DISK** (issue 0195). It is present only
  /// where the indexed bytes were found in the file as it now stands, so a
  /// reader jumping to it lands on the match. Where they were not, the hit
  /// keeps its path and loses its line -- the file is still the answer, and a
  /// line that was once right would be believed.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub span: Option<Span>,
  /// **WHERE ON ITS LINE THE HIT IS** (issue I4cd6f0a): a line and a column,
  /// each from 1, the column in characters. A symbol hit's is where its name
  /// starts, so two references on one line are two places. It is a claim about
  /// the disk, as the span is, and it is present only where the span is.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub at: Option<crate::index::symbols::Position>,
  /// The tier's own ranking quantity, comparable only WITHIN its group.
  ///
  /// **A LEXICAL HIT'S SCORE IS ITS RANK IN ITS OWN LIST, FROM 1** (issue
  /// I326937b). The prose list and the code list each rank by BM25, and the
  /// two BM25 scales differ, so the group takes the lists in turn. A rank is
  /// on one scale, so the group's hits come in score order, best first, and a
  /// tie comes prose first. Every structural hit's score is 0, and a semantic
  /// hit's is its cosine, highest first.
  pub score: f64,
  /// The lexical list that a hit came from (issue I326937b). Left out of a
  /// structural or a semantic hit.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub list: Option<LexicalList>,
  pub snippet: String,
  /// True exactly when the indexed bytes are no longer on the disk where they
  /// were indexed -- the reason a span is absent, stated rather than left for
  /// the reader to infer from the absence.
  ///
  /// **`default` PAIRS WITH THE SKIP, AND ITS ABSENCE MADE THE WHOLE ENVELOPE
  /// WRITE-ONLY** (found by driving `--daemon search`, 2026-09-12). A field
  /// omitted on the way out has to have a value on the way in; serde supplies
  /// one for `Option` without being asked and for nothing else, so a `bool`
  /// that skips `false` cannot be read back at all. Every hit in a normal
  /// answer is fresh, so every normal answer was unreadable -- and nothing
  /// noticed for as long as the envelope only ever went outwards.
  #[serde(default, skip_serializing_if = "std::ops::Not::not")]
  pub stale: bool,
  /// **FALSE ON A HIT WHOSE FILE IS A RECORD'S FILE THAT IS NOT ON DISK**
  /// (issue I9d8d32c): an attachment of a thread that is not realised. The
  /// store holds the record, so the hit is found, and its path is where the
  /// file goes when the thread is realised. Such a hit has no span and is not
  /// stale, and its `note` says what reads it. Left out when true.
  #[serde(default = "realised_by_default", skip_serializing_if = "is_realised")]
  pub realised: bool,
  /// What a reader must know about this hit that its other fields do not
  /// say: for a hit that is not realised, what reads it and what writes its
  /// file back. Left out when there is nothing to say.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub note: Option<String>,
  /// What a symbol hit knows beyond its name; absent on every other hit.
  #[serde(flatten, default, skip_serializing_if = "Option::is_none")]
  pub symbol: Option<SymbolFacts>,
}

impl Hit {
  /// Where a reader goes for this hit: `path:line:column` where the hit has
  /// its place on a line, so two hits on one line are two places (issue
  /// I4cd6f0a), `path:line` where it has only a span, and the path alone
  /// where it has neither. The terminal and the explorer both print it.
  pub fn place(&self) -> String {
    match (&self.span, &self.at) {
      (Some(_), Some(at)) => format!("{}:{}:{}", self.path, at.line, at.column),
      (Some(span), None) => format!("{}:{}", self.path, span.start_line),
      (None, _) => self.path.clone(),
    }
  }
}

/// The two lists that the lexical tier takes in turn, each named for the
/// corpora that it holds (issue I326937b).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LexicalList {
  /// The prose table: the canon and prose corpora.
  Prose,
  /// The source table: the code and other corpora.
  Code,
}

/// Give each hit of one lexical list its rank in that list, from 1, in the
/// order that the list holds them, best first (issue I326937b).
pub fn rank_in_list(hits: &mut [Hit], list: LexicalList) {
  for (rank, hit) in (1u32..).zip(hits.iter_mut()) {
    hit.score = f64::from(rank);
    hit.list = Some(list);
  }
}

/// A hit read with no `realised` field is realised: the field is written only
/// when it is false.
fn realised_by_default() -> bool {
  true
}

/// Whether a hit's `realised` is left out of the wire: it is, when true.
fn is_realised(realised: &bool) -> bool {
  *realised
}

/// The note on a hit for an attachment that is not on disk (issue I9d8d32c):
/// the read first, where `intent st show` prints the file by name, and then
/// the write that puts the file back. `attachment` is the path in the
/// thread's directory.
pub fn unrealised_note(thread: &str, attachment: &str) -> String {
  let shown = attachment
    .strip_suffix(".md")
    .filter(|stem| crate::project::SHOWN_ATTACHMENTS.contains(stem));
  match shown {
    Some(stem) => format!(
      "not on disk: `intent st show {thread} {stem}` prints it, and `intent st hydrate {thread}` writes it back"
    ),
    None => format!("not on disk: `intent st hydrate {thread}` writes it back"),
  }
}

/// A symbol hit's facts, **SPELLED AS THE `symbols` COLUMNS THEY ARE READ FROM**
/// (vc, 2026-09-17, ST0076 WP-04): one fact has one name across the SQL door,
/// this envelope and the MCP tool, so a caller who learned `trait_name` in one
/// place reads it in the others.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolFacts {
  /// What the symbol is, in its language's own words: `struct`, `method`,
  /// `defp`, `call`.
  pub subkind: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub container: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub container_kind: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub trait_name: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub arity: Option<u32>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub arity_min: Option<u32>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub qualifier: Option<String>,
  /// How much the row knows: 1 a definition or an unqualified reference read
  /// by syntax, 2 a reference with the qualifier it was written with, 3 a
  /// reference resolved by the language's own toolchain.
  pub level: u8,
  /// The one definition a current resolved row joins this reference to, flat
  /// on the hit as `target`, `target_path` and `target_line`, at level 3
  /// (ST0076 WP-07, AC-07.1).
  #[serde(flatten, default, skip_serializing_if = "Option::is_none")]
  pub resolved: Option<ResolvedTarget>,
  /// The definitions current resolved rows join this reference to when there
  /// are several, in order. The hit keeps its syntax level, because the store
  /// keeps no tie-break and neither does an answer.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub candidates: Vec<ResolvedTarget>,
}

impl SymbolFacts {
  /// Whether a current resolved row joins this reference to `target`, as the
  /// one it resolves to or as one of its candidates.
  pub fn names_target(&self, target: &str) -> bool {
    self
      .resolved
      .as_ref()
      .is_some_and(|one| one.target == target)
      || self
        .candidates
        .iter()
        .any(|candidate| candidate.target == target)
  }

  /// Where this reference points, in the words the terminal's row and the
  /// explorer's row both print, or `None` when level 3 says nothing about it.
  pub fn points_to(&self) -> Option<String> {
    if let Some(one) = &self.resolved {
      return Some(match (&one.target_path, one.target_line) {
        (Some(path), Some(line)) => format!("-> {}  {path}:{line}", one.target),
        (Some(path), None) => format!("-> {}  {path}", one.target),
        _ => format!("-> {}", one.target),
      });
    }
    if self.candidates.is_empty() {
      return None;
    }
    Some(format!(
      "one of {}: {}",
      self.candidates.len(),
      self
        .candidates
        .iter()
        .map(|candidate| candidate.target.as_str())
        .collect::<Vec<_>>()
        .join(", ")
    ))
  }
}

/// A definition that `in` picked for a context answer: its file and its
/// lines (issue If4cf5a1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picked {
  pub path: String,
  pub start_line: u32,
  pub end_line: u32,
}

/// Whether a context answer with `in` keeps the reference `hit`, given the
/// definitions that `in` picked (issue If4cf5a1).
///
/// A reference that level 3 resolved is kept when it resolves into a picked
/// definition. A reference read at level 1 or 2 is a name match, and it stays
/// one: it is kept, and nothing says that it calls a picked definition.
/// Before this, `in` kept only the references inside the container, so a
/// context answer with `in` showed no caller outside it.
pub fn resolves_into(hit: &Hit, picked: &[Picked]) -> bool {
  let Some(resolved) = hit
    .symbol
    .as_ref()
    .and_then(|facts| facts.resolved.as_ref())
  else {
    return true;
  };
  picked.iter().any(|definition| {
    resolved.target_path.as_deref() == Some(definition.path.as_str())
      && resolved
        .target_line
        .is_some_and(|line| (definition.start_line..=definition.end_line).contains(&line))
  })
}

/// A definition a resolved reference names, spelled as the `resolved` columns
/// it is read from (ST0076 WP-07).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ResolvedTarget {
  /// The definition's printable name, as the language's reader prints it.
  pub target: String,
  /// Where it is defined, when the run could place it.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub target_path: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub target_line: Option<u32>,
}

/// Give a reference hit what level 3 knows about it (ST0076 WP-07, AC-07.1).
///
/// `line` is the `symbols` row's start line, which is the resolved key's. It is
/// passed rather than read from the hit because a hit whose file moved on disk
/// carries no span. `rows` are resolved rows of the hit's file, and `stale` the
/// files whose rows no longer describe the bytes the index holds.
///
/// **ONE ROW IS LEVEL 3, SEVERAL ARE CANDIDATES AT THE SYNTAX LEVEL.** A hit in
/// a stale file, or one whose file moved on disk since it was indexed, is left
/// as it was: its rows describe bytes that are not the ones it came from.
pub fn resolve_hit(hit: &mut Hit, line: u32, rows: &[Row], stale: &BTreeSet<String>) {
  if hit.kind != HitKind::Ref || hit.stale || stale.contains(&hit.path) {
    return;
  }
  let mut joined: Vec<ResolvedTarget> = rows
    .iter()
    .filter(|row| row.path == hit.path && row.line == line && row.name == hit.name)
    .map(|row| ResolvedTarget {
      target: row.target.clone(),
      target_path: row.target_path.clone(),
      target_line: row.target_line,
    })
    .collect();
  joined.sort();
  joined.dedup();
  let Some(facts) = hit.symbol.as_mut() else {
    return;
  };
  if joined.len() == 1 {
    facts.level = 3;
    facts.resolved = joined.pop();
  } else {
    facts.candidates = joined;
  }
}

/// Whether a resolved row joins the reference at `path`, `line` and `name` to
/// `target`, whatever its file's staleness. A search by target reads it to
/// name a moved file it takes no hit from.
pub fn joins_target(rows: &[Row], path: &str, line: u32, name: &str, target: &str) -> bool {
  rows
    .iter()
    .any(|row| row.path == path && row.line == line && row.name == name && row.target == target)
}

/// The resolved targets a target no row names most likely meant (vc's
/// refinement of AC-07.2), in order: each that ENDS with the typed text at a
/// segment boundary, the start of the target or a `.`, `:` or `/` before it.
///
/// **THREE SPELLINGS OF EACH TARGET ARE COMPARED**: as it prints, without a
/// trailing arity (Elixir's `Map.get/2`), and without a trailing `()` (a
/// callable Rust target, `crate::store::Store::open()`), so `get`,
/// `Store::open` and `Repo.get/2` each reach what they name.
pub fn near_targets<'a>(typed: &str, targets: impl IntoIterator<Item = &'a str>) -> Vec<String> {
  if typed.is_empty() {
    return Vec::new();
  }
  let mut near: Vec<String> = targets
    .into_iter()
    .filter(|target| {
      let without_arity = target
        .rsplit_once('/')
        .filter(|(_, arity)| !arity.is_empty() && arity.bytes().all(|b| b.is_ascii_digit()))
        .map(|(head, _)| head);
      [Some(*target), without_arity, target.strip_suffix("()")]
        .into_iter()
        .flatten()
        .any(|spelling| {
          spelling
            .strip_suffix(typed)
            .is_some_and(|head| head.is_empty() || head.ends_with(['.', ':', '/']))
        })
    })
    .map(str::to_string)
    .collect();
  near.sort();
  near.dedup();
  near
}

/// A line range in a file, 1-indexed and inclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
  pub start_line: u32,
  pub end_line: u32,
}

impl Span {
  pub fn line(line: u32) -> Self {
    Self {
      start_line: line,
      end_line: line,
    }
  }
}

/// What a caller asked for, apart from the words.
///
/// **THE FILTERS THIS CARRIES ARE THE ONES A CORPUS EXISTS TO HONOUR.**
/// `--tier`, `--lang` and `--no-reconcile` are in the design's usage block and
/// are deliberately NOT here: the tiers they select do not exist until WP-20,
/// the languages until WP-18's source corpus, and the reconcile until WP-18's
/// walk. A flag accepted and then ignored is the silent-subset defect wearing
/// a flag's clothes, so each lands with the thing it filters.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SearchQuery {
  /// Empty means every kind.
  pub kinds: Vec<HitKind>,
  /// Which tiers to ask. Empty means every tier this build answers.
  ///
  /// **A TIER FILTER SELECTS WHICH TIERS ARE ASKED, IT DOES NOT EMPTY THEM.**
  /// An unasked tier is ABSENT from the answer rather than present with no
  /// hits, because an empty group says *this tier ran and found nothing* -- a
  /// claim nobody made. It is the same rule `--outline` follows by carrying one
  /// group and no lexical one.
  pub tiers: Vec<Tier>,
  /// Empty means every language. A hit with no language -- prose, canon -- is
  /// excluded by ANY language filter, because it is not of that language.
  pub langs: Vec<String>,
  /// A glob over the project-relative path.
  pub path: Option<String>,
  /// The row cap. `None` is the caller's "all of it".
  pub limit: Option<usize>,
  /// Empty means every subkind. A hit that is not a symbol has none, so any
  /// subkind filter leaves it out.
  #[serde(default)]
  pub subkinds: Vec<String>,
  /// The container a symbol sits in, matched by [`name_matches`]. A hit
  /// with no container is left out by any container filter.
  #[serde(default)]
  pub container: Option<String>,
  /// The definition a reference must resolve to, matched exactly against a
  /// resolved row's `target` (ST0076 WP-07, AC-07.2). A definition, a hit
  /// that is not a symbol, and a reference no current row joins to it are
  /// left out.
  #[serde(default)]
  pub target: Option<String>,
}

impl SearchQuery {
  /// Whether these filters are a question on their own: a search with a
  /// subkind, a container or a target and nothing else to ask lists the
  /// symbols that pass them (ST0076 WP-04, AC-04.1; WP-07, AC-07.2).
  ///
  /// **THE RULE FOR EVERY FACE, HERE ONCE.** The terminal and the MCP tool both
  /// ask it, so neither can list on a filter the other refuses as nothing to
  /// search for. Kind, language and path are left out on purpose: each narrows
  /// every tier, so alone they would list the whole index.
  pub fn lists_symbols(&self) -> bool {
    !self.subkinds.is_empty() || self.container.is_some() || self.target.is_some()
  }

  /// Whether an outline lists the names a file uses beside what it defines:
  /// `ref` among the kinds, or a target (issue 0358; ST0076 WP-07). An outline
  /// that does not lists the file's definitions alone.
  ///
  /// **ONE PREDICATE FOR THE FACADE AND THE JSON FACES** (issue Ie844c4a): the
  /// facade keeps an outline's rows by it, and [`SearchAnswer::outline_json`]
  /// says by it that every hit is a definition.
  pub fn outline_lists_references(&self) -> bool {
    self.kinds.contains(&HitKind::Ref) || self.target.is_some()
  }

  /// Whether only the structural tier can answer what these filters keep: the
  /// lexical tier was not asked, the filters list symbols, or every kind asked
  /// is a symbol's (issue 0548). **A TEXT QUESTION WHOSE LEXICAL TIER RAN HAS
  /// READ EVERY FILE'S TEXT**, a script no grammar parses included, so a
  /// language the structural tier cannot see leaves it whole. Marking it
  /// otherwise would send every text query in a project that declares shell to
  /// grep, which is 0430's meaningless flag again.
  pub fn needs_symbols(&self) -> bool {
    Tier::Structural.asked(&self.tiers)
      && (!Tier::Lexical.asked(&self.tiers)
        || self.lists_symbols()
        || (!self.kinds.is_empty()
          && self
            .kinds
            .iter()
            .all(|kind| matches!(kind, HitKind::Def | HitKind::Ref))))
  }

  pub fn keeps(&self, hit: &Hit) -> bool {
    if !self.kinds.is_empty() && !self.kinds.contains(&hit.kind) {
      return false;
    }
    if !self.subkinds.is_empty()
      && !hit
        .symbol
        .as_ref()
        .is_some_and(|facts| self.subkinds.contains(&facts.subkind))
    {
      return false;
    }
    if let Some(asked) = &self.container
      && !hit
        .symbol
        .as_ref()
        .and_then(|facts| facts.container.as_deref())
        .is_some_and(|container| name_matches(asked, container))
    {
      return false;
    }
    if let Some(target) = &self.target
      && !hit
        .symbol
        .as_ref()
        .is_some_and(|facts| facts.names_target(target))
    {
      return false;
    }
    if !self.langs.is_empty()
      && !hit
        .lang
        .as_deref()
        .is_some_and(|lang| self.langs.iter().any(|asked| asked == lang))
    {
      return false;
    }
    match &self.path {
      Some(glob) => glob_matches(glob, &hit.path),
      None => true,
    }
  }
}

/// Whether a question by `asked` names this symbol (issues Id8c1962 and
/// I46783aa): its own name matches by [`name_matches`], or its path and its
/// name, joined with its language's separator, do. A definition's path is its
/// container, and a reference's path is its qualifier. So
/// `ModuleHighlander.BadExample.Accounts` finds the module `Accounts` nested
/// in `ModuleHighlander.BadExample`, `AddressError::new` finds the method `new`
/// in `impl errors::AddressError`, and `Store::open` finds the calls written
/// `Store::open(..)` and `crate::store::Store::open(..)`.
///
/// **A REFERENCE IS NAMED THROUGH ITS QUALIFIER, NEVER THROUGH ITS
/// CONTAINER.** Its container is where it is written, not what it names: a
/// call to a free function inside `impl SearchQuery` sits in `SearchQuery`,
/// and `SearchQuery::` joined to the function's name names nothing. Its
/// qualifier is the path the index holds for it: a Rust path as written, or an
/// Elixir module with the file's aliases and `__MODULE__` expanded. So
/// `LogText.render` finds a call written `LogText.render(..)` under
/// `alias Laksa.LogText`.
///
/// **A QUALIFIER ALONE NAMES NOTHING.** At a call through a module or a type,
/// the index also writes a reference named for the module or the type. A
/// question by `LogText` finds that reference and not the call beside it, so
/// no line comes twice.
///
/// **WHAT A QUALIFIED QUESTION DOES NOT FIND.** A call whose qualifier is only
/// `Self`, `self`, `super` or `crate`, eg `Self::open()`, a method call on a
/// value, and a call through an Elixir import have no qualifier that names the
/// module or the type. Some calls have no reference named for their module:
/// an Erlang call (`:ets.new(..)`), a `__MODULE__.f(..)` call and a HEEx
/// component tag. A question by the module's name alone does not find them,
/// and a question by the qualified name does.
pub fn symbol_named(asked: &str, symbol: &crate::index::symbols::Symbol) -> bool {
  use crate::index::symbols::SymbolKind;
  let through = match symbol.kind {
    SymbolKind::Def => symbol.container.as_deref(),
    SymbolKind::Ref => symbol.qualifier.as_deref(),
  };
  name_matches(asked, &symbol.name)
    || through.is_some_and(|path| {
      name_matches(
        asked,
        &[path, separator(symbol.lang), &symbol.name].concat(),
      )
    })
}

/// Whether a name is the one a caller asked for: the whole of it, or its last
/// segments after `::` or `.`, in the same case. [`symbol_named`] judges each
/// name it reads by it, and so does the `in` filter, on the container a symbol
/// sits in. So `LogText` finds the module `Laksa.LogText`, and `AddressError`
/// finds a method whose container is `errors::AddressError`. `Error` finds
/// neither, because it is only a part of a segment. The empty text names
/// nothing.
pub fn name_matches(asked: &str, name: &str) -> bool {
  !asked.is_empty()
    && name
      .strip_suffix(asked)
      .is_some_and(|head| last_segment(head).is_empty())
}

/// The last segment of a name: the text after its last `::` or `.`, or the
/// whole name when it holds neither. `Laksa.LogText` gives `LogText`, and a
/// name that ends with a separator gives the empty text.
///
/// [`name_matches`] judges by it, and [`crate::store::Store::symbols_named`]
/// narrows its read by it. Each holds only while every symbol the rule names
/// holds the asked text's last segment in its own name, in the same case.
pub fn last_segment(name: &str) -> &str {
  let tail = name.rsplit_once(COLONS).map_or(name, |(_, tail)| tail);
  tail.rsplit_once(DOT).map_or(tail, |(_, tail)| tail)
}

/// The separator a language writes between a container and a name in it:
/// `::` in Rust, and `.` in every other language the index reads.
fn separator(lang: &str) -> &'static str {
  if lang == "rust" { COLONS } else { DOT }
}

/// A Rust path's separator. It and [`DOT`] are the one place the separators
/// are written.
const COLONS: &str = "::";
/// The separator between the segments of an Elixir module.
const DOT: &str = ".";

/// An answer's `matched` and `returned`, with `limit` applied to each group.
///
/// **BOTH DENOMINATORS, AND `matched` IS COUNTED AFTER THE FILTERS.** The
/// filters are part of the question -- `--kind issue` asks how many ISSUES
/// matched -- while the limit is a cap on the answer. Counting before them
/// would report a denominator for a question nobody asked.
///
/// Issue 0357: both are taken from the groups the answer carries, so
/// `returned` is the length of the body. The cap applies per group because
/// tiers are ranked within themselves and never blended.
///
/// **ONE HOME FOR EVERY DOOR** (ST0076 WP-04): the structural doors counted
/// their own hits and never applied the cap, so `--outline <path> --limit 1`
/// returned the whole file.
pub fn cap(groups: &mut [TierGroup], limit: Option<usize>) -> (usize, usize) {
  let mut matched = 0;
  let mut returned = 0;
  for group in groups {
    matched += group.hits.len();
    if let Some(limit) = limit {
      group.hits.truncate(limit);
    }
    returned += group.hits.len();
  }
  (matched, returned)
}

/// Two lists, each in its own rank order, taken one item from each in turn,
/// the first list first. When one list runs out, the rest of the other
/// follows in its own order.
///
/// **THE LEXICAL TIER'S TWO TABLES ARE NOT ON ONE SCALE** (ST4ef9a52 WP
/// bf168759, issue I5296638 case 6). The prose and canon table and the code
/// table each give a BM25 rank, and a rank from one does not compare with a
/// rank from the other. So the tier does not sort across them. It takes their
/// hits in turn, and a cap of 2 or more carries a code hit when one matches.
/// Before this, every prose hit came first: `notarytool` matched 23 prose hits
/// and 5 code hits in Intent, and `--limit 20` returned no code hit.
pub fn in_turn<T>(first: Vec<T>, second: Vec<T>) -> Vec<T> {
  let mut taken = Vec::with_capacity(first.len() + second.len());
  let mut first = first.into_iter();
  let mut second = second.into_iter();
  loop {
    match (first.next(), second.next()) {
      (None, None) => break,
      (one, other) => {
        taken.extend(one);
        taken.extend(other);
      }
    }
  }
  taken
}

/// The filter words a caller gave, before they are checked.
///
/// **THE WORDS ARE CHECKED HERE, ONCE, FOR EVERY FACE** (ST0076 WP-04). The
/// terminal and the MCP tool each parsed `kind` and `tier` with their own copy
/// of the refusal, and a subkind refusal needs the roster of the languages in
/// scope, which is this crate's to know.
#[derive(Debug, Clone, Default)]
pub struct FilterWords {
  pub kinds: Vec<String>,
  pub tiers: Vec<String>,
  pub subkinds: Vec<String>,
  pub langs: Vec<String>,
  pub target: Option<String>,
}

/// A filter word that names nothing this search has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterRefusal {
  /// What was wrong, naming the word.
  pub problem: String,
  /// The words that would have been accepted.
  pub choices: Vec<String>,
}

impl FilterWords {
  /// The kinds, tiers and subkinds as a query, or the first word that names
  /// nothing. Path, limit and container are the faces' to set.
  ///
  /// **AN UNKNOWN SUBKIND IS REFUSED AGAINST THE LANGUAGES IN SCOPE**: the
  /// `lang` filter's languages when it has any, otherwise every language this
  /// build parses. A subkind filter that silently kept no rows would answer a
  /// typo with a confident empty result.
  pub fn check(self) -> Result<SearchQuery, FilterRefusal> {
    let mut ask = SearchQuery {
      langs: self.langs,
      ..SearchQuery::default()
    };
    for word in self.kinds {
      match HitKind::parse(&word) {
        Some(kind) => ask.kinds.push(kind),
        None => {
          return Err(FilterRefusal {
            problem: format!("`{word}` is not a kind of thing this index holds"),
            choices: HitKind::ALL
              .iter()
              .map(|k| k.as_str().to_string())
              .collect(),
          });
        }
      }
    }
    for word in self.tiers {
      match Tier::parse(&word) {
        Some(tier) => ask.tiers.push(tier),
        None => {
          return Err(FilterRefusal {
            problem: format!("`{word}` is not a tier this search has"),
            choices: Tier::ALL.iter().map(|t| t.to_string()).collect(),
          });
        }
      }
    }
    if !self.subkinds.is_empty() {
      let roster = subkind_roster(&ask.langs);
      for word in &self.subkinds {
        if !roster.contains(word) {
          return Err(FilterRefusal {
            problem: format!(
              "`{word}` is not a subkind the index writes for {}",
              if ask.langs.is_empty() {
                "any language this build parses".to_string()
              } else {
                ask.langs.join(", ")
              }
            ),
            choices: roster,
          });
        }
      }
      ask.subkinds = self.subkinds;
    }
    // **A TARGET ASKS FOR REFERENCES** (ST0076 WP-07): nothing but a reference
    // resolves to a definition, so a kind filter that leaves references out
    // could only answer empty, and is refused by name.
    if self.target.is_some() && !ask.kinds.is_empty() && !ask.kinds.contains(&HitKind::Ref) {
      return Err(FilterRefusal {
        problem: format!(
          "a target asks for the references resolved to it, and the kind filter ({}) leaves every reference out",
          ask
            .kinds
            .iter()
            .map(|kind| kind.as_str())
            .collect::<Vec<_>>()
            .join(", ")
        ),
        choices: vec![HitKind::Ref.as_str().to_string()],
      });
    }
    ask.target = self.target;
    Ok(ask)
  }
}

/// Every subkind the given languages' queries write, or every parsed
/// language's when none is given, in roster order with none repeated.
pub fn subkind_roster(langs: &[String]) -> Vec<String> {
  let mut out: Vec<String> = Vec::new();
  let every: Vec<&str> = crate::index::symbols::LANGUAGES
    .iter()
    .map(|(lang, _)| *lang)
    .collect();
  let asked: Vec<&str> = if langs.is_empty() {
    every
  } else {
    langs.iter().map(String::as_str).collect()
  };
  for lang in asked {
    for word in crate::index::symbols::subkinds(lang) {
      if !out.contains(&word) {
        out.push(word);
      }
    }
  }
  out
}

/// A path glob: `*` matches within a segment, `**` across segments, `?` one
/// character. Pure, and the only pattern language the search surfaces speak.
pub fn glob_matches(pattern: &str, path: &str) -> bool {
  matches_from(pattern.as_bytes(), path.as_bytes(), pattern.contains("**"))
}

fn matches_from(pattern: &[u8], path: &[u8], double: bool) -> bool {
  if pattern.is_empty() {
    return path.is_empty();
  }
  match pattern[0] {
    b'*' => {
      // `**` crosses `/`; a single `*` stops at one.
      let (rest, crosses) = if double && pattern.starts_with(b"**") {
        let mut rest = &pattern[2..];
        if rest.first() == Some(&b'/') {
          // `a/**/b` must also match `a/b`.
          if matches_from(&rest[1..], path, double) {
            return true;
          }
          rest = &rest[1..];
        }
        (rest, true)
      } else {
        (&pattern[1..], false)
      };
      for split in 0..=path.len() {
        if !crosses && path[..split].contains(&b'/') {
          break;
        }
        if matches_from(rest, &path[split..], double) {
          return true;
        }
      }
      false
    }
    b'?' if !path.is_empty() => matches_from(&pattern[1..], &path[1..], double),
    c if !path.is_empty() && path[0] == c => matches_from(&pattern[1..], &path[1..], double),
    _ => false,
  }
}

/// Where an indexed body was found in the file that now stands on disk.
///
/// **`NoClaim` AND `Moved` ARE DIFFERENT ANSWERS AND ARE KEPT APART.** A hit
/// with no line is not a stale hit, and three separate things produce one: a
/// file that canon has not realised, a section whose body was never a byte
/// range of any file, and a file whose bytes have genuinely moved on. Only the
/// third is staleness.
///
/// **THE SECOND CASE IS THE ONE THAT ALMOST SHIPPED AS A BUG.** A canon
/// section's body comes from a FIELD in `thread.json`, where it sits JSON
/// escaped, so searching the file for those bytes fails for a perfectly fresh
/// project -- and calling that `Moved` would have reported every canon hit as
/// stale, turned `complete` false everywhere, and printed a warning per hit.
/// The discriminator is whether the file's own bytes were what was indexed,
/// which is a property of WHERE the section came from and not of what the
/// comparison returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Located {
  /// Where in the file the match sits: its line, and the column of its first
  /// character on that line, each from 1, the column in characters.
  At(crate::index::symbols::Position),
  /// The indexed bytes are not in that file any more.
  Moved,
  /// There is nothing on disk to make a claim about.
  NoClaim,
}

/// The first position of `needle` in `haystack`, byte for byte.
pub fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
  if needle.is_empty() || needle.len() > haystack.len() {
    return None;
  }
  haystack
    .windows(needle.len())
    .position(|window| window == needle)
}

/// The line and the column of byte `offset` in `bytes`, each from 1, the
/// column in characters, as a symbol's place counts them (issue I16012ca).
pub fn position_at(bytes: &[u8], offset: usize) -> crate::index::symbols::Position {
  let before = &bytes[..offset.min(bytes.len())];
  let line_start = before
    .iter()
    .rposition(|byte| *byte == b'\n')
    .map_or(0, |newline| newline + 1);
  crate::index::symbols::Position {
    line: before.iter().filter(|byte| **byte == b'\n').count() as u32 + 1,
    column: String::from_utf8_lossy(&before[line_start..])
      .chars()
      .count() as u32
      + 1,
  }
}

/// The mark that FTS5's `highlight()` puts before each token a query
/// matched. A private-use character, so a body that holds one gives no place.
pub const MATCH_OPEN: char = '\u{E000}';

/// The mark that FTS5's `highlight()` puts after each token a query matched.
pub const MATCH_CLOSE: char = '\u{E001}';

/// Where the best line's first match starts in `body`, as a byte offset,
/// read from `marked`, the body as FTS5's `highlight()` marked it with
/// [`MATCH_OPEN`] and [`MATCH_CLOSE`] (issue I16012ca).
///
/// **A LINE HOLDS A TERM BY FTS5's OWN TOKENS.** The marks are FTS5's
/// tokeniser and its folding at work, so a token that a prefix term matched
/// is marked too, and no raw substring decides anything. The best line holds
/// the most distinct matched tokens, and a tie takes the first line. Before
/// this, the place was the first match in the body, so a query whose words
/// include a common one named the first line that held that one word.
///
/// `None` when nothing in the body is marked (the match is in another
/// column), or when the body itself holds a mark.
pub fn best_match(body: &str, marked: &str) -> Option<usize> {
  if body.contains([MATCH_OPEN, MATCH_CLOSE]) {
    return None;
  }
  // The best line so far: its distinct matched tokens, and the byte offset in
  // `body` of its first match. A mark never holds a newline, so the marked
  // text splits into the body's own lines.
  let mut best: Option<(usize, usize)> = None;
  let mut line_start = 0;
  for line in marked.split('\n') {
    let mut tokens = BTreeSet::new();
    let mut first = None;
    let mut token: Option<String> = None;
    let mut offset = line_start;
    for c in line.chars() {
      match c {
        MATCH_OPEN => {
          first.get_or_insert(offset);
          token = Some(String::new());
        }
        MATCH_CLOSE => tokens.extend(token.take().map(|text| text.to_lowercase())),
        other => {
          if let Some(text) = token.as_mut() {
            text.push(other);
          }
          offset += other.len_utf8();
        }
      }
    }
    if let Some(at) = first
      && best.is_none_or(|(count, _)| tokens.len() > count)
    {
      best = Some((tokens.len(), at));
    }
    // The next line starts after this one's newline.
    line_start = offset + 1;
  }
  best.map(|(_, at)| at)
}

/// The one line of `body` the match sits on, trimmed and capped.
///
/// **A SNIPPET IS AN EXCERPT AND NEVER A SUMMARY**: it is the operator's own
/// bytes, cut at a character boundary, so nothing in the answer is text the
/// corpus does not contain.
pub fn snippet(body: &str, at: Option<usize>) -> String {
  let at = at.unwrap_or(0).min(body.len());
  let start = body[..at].rfind('\n').map_or(0, |nl| nl + 1);
  let end = body[at..].find('\n').map_or(body.len(), |nl| at + nl);
  let line = body[start..end].trim();
  let line = if line.is_empty() {
    body
      .lines()
      .find(|l| !l.trim().is_empty())
      .unwrap_or("")
      .trim()
  } else {
    line
  };
  match line.char_indices().nth(SNIPPET_CHARS) {
    Some((cut, _)) => format!("{}...", &line[..cut]),
    None => line.to_string(),
  }
}

/// How much of a matched line a snippet carries. A bound, not a measurement:
/// it says what this surface does, and no reader is told a number about the
/// corpus.
const SNIPPET_CHARS: usize = 160;

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn complete_is_derived_from_the_lists_beside_it() {
    let mut freshness = IndexFreshness::new(
      BTreeMap::from([(
        corpus_key(&Corpus::Canon).to_string(),
        CorpusState {
          policy: CANON_POLICY.to_string(),
          files: 3,
        },
      )]),
      true,
    );
    assert!(freshness.complete());
    freshness.mark_stale("intent/wip.md");
    assert!(!freshness.complete(), "a stale path means incomplete");
    assert_eq!(freshness.stale, vec!["intent/wip.md".to_string()]);
  }

  /// ST4ef9a52 (WP 6baaa180, WP 8d3b94c2): an index with no whole-tree
  /// reconcile on record answers nothing whole, whatever the lists say, and
  /// says why in one sentence. An answer from a daemon built before the
  /// marker reads as it did then.
  #[test]
  fn an_index_that_never_read_the_whole_tree_is_not_complete() {
    let unbuilt = IndexFreshness::new(BTreeMap::new(), false);
    assert!(!unbuilt.complete(), "nothing stale, skipped or unindexed");
    assert!(
      unbuilt
        .unbuilt_note()
        .is_some_and(|note| note.contains("intent index rebuild")),
      "the note names the remedy: {:?}",
      unbuilt.unbuilt_note()
    );
    let wire = serde_json::to_string(&unbuilt).expect("serialise");
    let back: IndexFreshness = serde_json::from_str(&wire).expect("deserialise");
    assert!(!back.built && !back.complete(), "the fact crosses the wire");

    let built = IndexFreshness::new(BTreeMap::new(), true);
    assert_eq!(built.unbuilt_note(), None);
    let older = r#"{"complete":true,"reconciled":false,"corpora":{},"skipped":[],"stale":[],"resolution":{}}"#;
    let read: IndexFreshness = serde_json::from_str(older).expect("an envelope with no `built`");
    assert!(read.built && read.complete());
  }

  /// Issue 0548: a file a structural answer could not see makes it
  /// incomplete, and the list and its paths cross the wire.
  ///
  /// ST4ef9a52 AT-f1c524c5.2: an entry from a daemon that sends no paths reads
  /// with an empty list and a total of zero.
  #[test]
  fn a_file_the_answer_could_not_see_makes_it_incomplete() {
    let mut freshness = IndexFreshness::new(BTreeMap::new(), true);
    freshness.mark_unindexed(Unindexed {
      lang: Some("shell".to_string()),
      reason: crate::index::symbols::reason::NO_GRAMMAR.to_string(),
      paths: vec!["bin/deploy".to_string()],
      paths_total: 1,
      error_lines: BTreeMap::new(),
    });
    assert!(!freshness.complete());
    let wire = serde_json::to_string(&freshness).expect("serialise");
    let back: IndexFreshness = serde_json::from_str(&wire).expect("deserialise");
    assert_eq!(back.unindexed, freshness.unindexed);
    assert!(!back.complete());
    let older = r#"{"lang":"shell","reason":"no-grammar"}"#;
    let read: Unindexed = serde_json::from_str(older).expect("an entry from before the paths");
    assert!(read.paths.is_empty() && read.paths_total == 0);
  }

  /// A row the index holds, as [`unindexed_for`] reads one.
  fn held(path: &str, lang: Option<&str>, recorded: Option<&str>) -> crate::index::Row {
    crate::index::Row {
      path: path.to_string(),
      corpus: "code".to_string(),
      lang: lang.map(str::to_string),
      size: 0,
      mtime: String::new(),
      indexed_sha256: None,
      skipped_reason: None,
      symbols_version: None,
      unindexed_reason: recorded.map(str::to_string),
      error_lines: None,
    }
  }

  /// cc's ruling, the design's section 4: the reach is the files the filters
  /// let through, a file counts by its own reason, a file with no source
  /// language never counts, and there is no declared half.
  #[cfg(feature = "lang-rust")]
  #[test]
  fn the_files_a_structural_answer_cannot_see_follow_the_ruling() {
    use crate::index::symbols::reason::{NOT_DECLARED, PARSE_ERRORS};
    let declared = ["rust", "shell"].map(String::from).to_vec();
    let rows = [
      held("README", None, None),
      held("bin/deploy", Some("shell"), None),
      held("src/broken.rs", Some("rust"), Some(PARSE_ERRORS)),
      held("src/lib.rs", Some("rust"), None),
    ];
    let every = SearchQuery::default();
    let found = |declared: &[String], ask: &SearchQuery| -> Vec<(String, Vec<String>)> {
      unindexed_for(declared, &rows, ask, |_, _| true)
        .into_iter()
        .map(|u| {
          (
            format!("{}:{}", u.lang.unwrap_or_default(), u.reason),
            u.paths,
          )
        })
        .collect()
    };
    let broken = (
      format!("rust:{PARSE_ERRORS}"),
      vec!["src/broken.rs".to_string()],
    );
    let entries = found(&declared, &every);
    assert!(entries.contains(&broken), "{entries:?}");
    assert_eq!(
      entries.iter().any(|(key, _)| key.starts_with("shell:")),
      crate::index::symbols::blind_to("shell", true).is_some(),
      "the script is in the reach by the language its first line gave it: {entries:?}"
    );
    assert!(
      entries.iter().all(|(key, _)| !key.starts_with(':')),
      "a file with no source language never counts: {entries:?}"
    );
    assert!(
      unindexed_for(&declared, &[], &every, |_, _| true).is_empty(),
      "no declared half: a declared language with no file held counts for nothing"
    );

    let under_src = SearchQuery {
      path: Some("src/**".to_string()),
      ..SearchQuery::default()
    };
    assert_eq!(found(&declared, &under_src), vec![broken.clone()]);
    let rust_only = SearchQuery {
      langs: vec!["rust".to_string()],
      ..SearchQuery::default()
    };
    assert_eq!(found(&declared, &rust_only), vec![broken.clone()]);

    let undeclared = ["shell"].map(String::from).to_vec();
    assert_eq!(
      found(&undeclared, &rust_only),
      vec![(
        format!("rust:{NOT_DECLARED}"),
        vec!["src/broken.rs".to_string(), "src/lib.rs".to_string()]
      )],
      "the declaration is read at the answer, and it decides before the record"
    );
  }

  /// ST4ef9a52 AT-f1c524c5.1: an entry names its first [`PATHS_NAMED`]
  /// files, in path order, and counts them all.
  #[cfg(feature = "lang-rust")]
  #[test]
  fn an_entry_names_its_first_files_and_counts_them_all() {
    use crate::index::symbols::reason::PARSE_ERRORS;
    let declared = ["rust".to_string()];
    let paths: Vec<String> = (0..=PATHS_NAMED)
      .rev()
      .map(|n| format!("src/f{n:03}.rs"))
      .collect();
    let rows: Vec<crate::index::Row> = paths
      .iter()
      .map(|path| held(path, Some("rust"), Some(PARSE_ERRORS)))
      .collect();
    let entries = unindexed_for(&declared, &rows, &SearchQuery::default(), |_, _| true);
    let [entry] = entries.as_slice() else {
      panic!("one language and one reason make one entry: {entries:?}");
    };
    let mut sorted = paths.clone();
    sorted.sort();
    assert_eq!(entry.paths, sorted[..PATHS_NAMED].to_vec());
    assert_eq!(entry.paths_total, paths.len());
  }

  /// hv decisions 162 and 166: a question by a name counts a file that the
  /// index cannot read whole only when the file can hold the name, whatever
  /// its reason, and `paths_total` counts the files it keeps. The rows give
  /// each reason that this build can give. No grammar in this build lacks a
  /// tags query, so `no-tags-query` has no row, and the rule does not read
  /// the reason.
  #[cfg(all(feature = "lang-rust", feature = "lang-bash"))]
  #[test]
  fn a_file_the_index_cannot_read_whole_counts_for_a_name_only_when_it_can_hold_the_name() {
    use crate::index::symbols::reason::{NO_GRAMMAR, NOT_DECLARED, PARSE_ERRORS, UNPARSABLE};
    use std::collections::BTreeSet;
    let declared = ["rust".to_string()];
    // For each reason, a file that can hold the name and one that cannot.
    let rows = [
      held("src/broken_holds.rs", Some("rust"), Some(PARSE_ERRORS)),
      held("src/broken_lacks.rs", Some("rust"), Some(PARSE_ERRORS)),
      held("src/unread_holds.rs", Some("rust"), Some(UNPARSABLE)),
      held("src/unread_lacks.rs", Some("rust"), Some(UNPARSABLE)),
      held("lib/tool_holds", Some("shell"), None),
      held("lib/tool_lacks", Some("shell"), None),
      held("old/job_holds.cob", Some("cobol"), None),
      held("old/job_lacks.cob", Some("cobol"), None),
    ];
    let can_hold = |path: &str, _: Option<&[crate::index::LineRange]>| path.contains("_holds");
    let every = SearchQuery::default();

    let entries = unindexed_for(&declared, &rows, &every, can_hold);

    let reasons: BTreeSet<&str> = entries.iter().map(|u| u.reason.as_str()).collect();
    assert_eq!(
      reasons,
      BTreeSet::from([NO_GRAMMAR, NOT_DECLARED, PARSE_ERRORS, UNPARSABLE]),
      "the rows give each reason that this build can give: {entries:?}"
    );
    let kept: BTreeSet<&str> = entries
      .iter()
      .flat_map(|u| u.paths.iter().map(String::as_str))
      .collect();
    let holding: BTreeSet<&str> = rows
      .iter()
      .map(|row| row.path.as_str())
      .filter(|&path| can_hold(path, None))
      .collect();
    assert_eq!(
      kept, holding,
      "each file that can hold the name counts, and no other, whatever its reason"
    );
    assert_eq!(
      entries.iter().map(|u| u.paths_total).sum::<usize>(),
      holding.len(),
      "a dropped file is not counted"
    );
    assert!(
      unindexed_for(&declared, &rows, &every, |_, _| false).is_empty(),
      "when no file can hold the name, no entry is left"
    );
  }

  /// hv decision 162: a text can hold a name when it holds the name's last
  /// segment, in the same case. A file that the test cannot judge is kept.
  #[test]
  fn a_text_can_hold_a_name_by_its_last_segment_and_an_unjudged_file_is_kept() {
    let text = b"defmodule ModuleHighlander.BadExample do\nend\n".as_slice();
    let cases = [
      (Some(text), "ModuleHighlander.BadExample", true),
      (Some(text), "Other.BadExample", true),
      (Some(text), "Example", true),
      (Some(text), "badexample", false),
      (Some(text), "Accounts", false),
      (Some(text), "ModuleHighlander.", true),
      (Some(b"\xff\xfe Accounts".as_slice()), "Missing", true),
      (None, "Missing", true),
    ];
    for (text, name, held) in cases {
      assert_eq!(may_hold(text, name, None), held, "{name} in {text:?}");
    }
  }

  /// Issue Ie56432d: a file with parse errors counts for a name only when the
  /// name is on its error lines, and its entry names those lines for each
  /// file that it names. A file with another reason, or one that an older
  /// extractor read, counts whole and has no lines.
  #[cfg(feature = "lang-rust")]
  #[test]
  fn a_file_with_parse_errors_counts_for_a_name_only_on_its_error_lines() {
    use crate::index::symbols::reason::{PARSE_ERRORS, UNPARSABLE};
    let text = b"fn quokka() {}\nfn wombat( {}\n".as_slice();
    assert!(may_hold(Some(text), "wombat", Some(&[[2, 2]])));
    assert!(
      !may_hold(Some(text), "quokka", Some(&[[2, 2]])),
      "line 1 is read whole"
    );
    assert!(
      may_hold(Some(text), "quokka", None),
      "no lines: the whole text counts"
    );

    let declared = ["rust".to_string()];
    let lined = |path: &str, lines: Vec<crate::index::LineRange>| crate::index::Row {
      error_lines: Some(lines),
      ..held(path, Some("rust"), Some(PARSE_ERRORS))
    };
    let rows = [
      lined("src/a.rs", vec![[2, 2]]),
      held("src/older.rs", Some("rust"), Some(PARSE_ERRORS)),
      crate::index::Row {
        error_lines: Some(vec![[1, 1]]),
        ..held("src/unread.rs", Some("rust"), Some(UNPARSABLE))
      },
    ];
    let given = std::cell::RefCell::new(BTreeMap::new());
    let entries = unindexed_for(&declared, &rows, &SearchQuery::default(), |path, lines| {
      given
        .borrow_mut()
        .insert(path.to_string(), lines.map(<[_]>::to_vec));
      true
    });
    assert_eq!(
      given.into_inner(),
      BTreeMap::from([
        ("src/a.rs".to_string(), Some(vec![[2, 2]])),
        ("src/older.rs".to_string(), None),
        ("src/unread.rs".to_string(), None),
      ]),
      "only a parse-errors file with lines is read on them"
    );
    let errors = entries
      .iter()
      .find(|u| u.reason == PARSE_ERRORS)
      .expect("a parse-errors entry");
    assert_eq!(
      errors.error_lines,
      BTreeMap::from([("src/a.rs".to_string(), vec![[2, 2]])]),
      "a file that an older extractor read has no key"
    );
    let unread = entries
      .iter()
      .find(|u| u.reason == UNPARSABLE)
      .expect("an unparsable entry");
    assert!(unread.error_lines.is_empty(), "no other reason has lines");
    let wire = serde_json::to_value(errors).expect("serialise");
    assert_eq!(wire["error_lines"]["src/a.rs"], serde_json::json!([[2, 2]]));
    assert!(
      serde_json::to_value(unread)
        .expect("serialise")
        .get("error_lines")
        .is_none()
    );
  }

  /// ST4ef9a52 AT-dce065c6.1: the words name the files, in the words of
  /// design.md section 6.4 for each case, and an index that has not read the
  /// tree says so in that section's sentence.
  #[test]
  fn the_words_name_the_files_in_the_words_of_the_design() {
    use crate::index::symbols::reason::{NO_GRAMMAR, PARSE_ERRORS, UNPARSABLE};
    let entry = |reason: &str, paths: &[&str], paths_total: usize| Unindexed {
      lang: Some("shell".to_string()),
      reason: reason.to_string(),
      paths: paths.iter().map(|path| path.to_string()).collect(),
      paths_total,
      error_lines: BTreeMap::new(),
    };
    let lined = |lines: &[(&str, Vec<crate::index::LineRange>)]| Unindexed {
      error_lines: lines
        .iter()
        .map(|(path, ranges)| (path.to_string(), ranges.clone()))
        .collect(),
      ..entry(PARSE_ERRORS, &["a", "b"], 2)
    };
    let no_language = Unindexed {
      lang: None,
      reason: Unindexed::NO_LANGUAGE.to_string(),
      paths: vec!["README".to_string()],
      paths_total: 1,
      error_lines: BTreeMap::new(),
    };
    let cases = [
      (
        entry(NO_GRAMMAR, &["a", "b", "c"], 3),
        "the index names no symbols in 3 shell files that this question can reach (no-grammar): a, b, c. Grep those files.",
      ),
      (
        entry(NO_GRAMMAR, &["a", "b", "c"], 15),
        "the index names no symbols in 15 shell files that this question can reach (no-grammar): a, b, c. Grep those files. And 12 more: intent index status --all lists them all.",
      ),
      (
        entry(UNPARSABLE, &["a", "b"], 2),
        "the index names no symbols in 2 shell files that this question can reach (unparsable): a, b. Grep those files.",
      ),
      (
        entry(PARSE_ERRORS, &["a", "b"], 2),
        "the index can miss symbols in 2 shell files that this question can reach (parse-errors): a, b. Grep those files.",
      ),
      (
        lined(&[("a", vec![[551, 551], [2978, 2980]]), ("b", vec![[7, 7]])]),
        "the index can miss symbols in 2 shell files that this question can reach (parse-errors): a (lines 551, 2978-2980), b (line 7). Read those lines: the index holds each symbol outside them.",
      ),
      (
        lined(&[("a", vec![[3, 4]])]),
        "the index can miss symbols in 2 shell files that this question can reach (parse-errors): a (lines 3-4), b. Grep those files.",
      ),
      (
        no_language,
        "the index gives this file no language: neither its extension nor its first line names a language that the index knows. Read the file.",
      ),
    ];
    for (entry, words) in cases {
      assert_eq!(entry.words(), words, "the words for {entry:?}");
    }
    assert_eq!(
      IndexFreshness::new(BTreeMap::new(), false).unbuilt_note(),
      Some(
        "the index has not read this tree yet, so this answer is not complete. Run intent index rebuild to read it."
      ),
    );
  }

  /// An outline is judged by its own file: no source language, or the reason
  /// [`unindexed_for`] would give it, and a `--lang` that leaves it out asks
  /// nothing of it.
  #[cfg(feature = "lang-rust")]
  #[test]
  fn an_outline_is_judged_by_its_own_file() {
    use crate::index::symbols::reason::PARSE_ERRORS;
    let declared = ["rust".to_string()];
    let every = SearchQuery::default();
    let rust_only = SearchQuery {
      langs: vec!["rust".to_string()],
      ..SearchQuery::default()
    };
    let none = unindexed_outline("README", None, None, None, &declared, &every)
      .expect("a file with no source language is not outlined");
    assert_eq!(
      (none.lang, none.reason.as_str(), none.paths),
      (None, Unindexed::NO_LANGUAGE, vec!["README".to_string()])
    );
    assert_eq!(
      unindexed_outline("README", None, None, None, &declared, &rust_only),
      None,
      "a file with no language is left out by any `--lang`"
    );
    assert_eq!(
      unindexed_outline(
        "src/broken.rs",
        Some("rust"),
        Some(PARSE_ERRORS),
        Some(&[[4, 6]]),
        &declared,
        &every
      )
      .map(|u| (u.reason, u.error_lines)),
      Some((
        PARSE_ERRORS.to_string(),
        BTreeMap::from([("src/broken.rs".to_string(), vec![[4, 6]])])
      )),
      "an outline names the lines of its file's parse errors (issue Ie56432d)"
    );
    assert_eq!(
      unindexed_outline("src/lib.rs", Some("rust"), None, None, &declared, &every),
      None
    );
  }

  /// Issue 0430: a skip by policy is counted and leaves the answer whole; a
  /// skip that hid text, or a reason this build does not know, does not.
  /// Issue Ia8b69ff: one entry for each reason, and only a gap names files,
  /// its first [`PATHS_NAMED`] in path order, beside the count of them all.
  #[test]
  fn only_a_skip_that_hid_text_makes_the_answer_incomplete() {
    let skipped = |path: &str, reason: &str| crate::index::Row {
      skipped_reason: Some(reason.to_string()),
      ..held(path, None, None)
    };
    let planted = |rows: &[crate::index::Row], reason: &str| -> Vec<String> {
      let mut paths: Vec<String> = rows
        .iter()
        .filter(|row| row.skipped_reason.as_deref() == Some(reason))
        .map(|row| row.path.clone())
        .collect();
      paths.sort();
      paths
    };
    let policy = [
      skipped("assets/logo.png", SkipReason::Binary.as_str()),
      skipped("assets/icon.png", SkipReason::Binary.as_str()),
      skipped("bin/int", SkipReason::Symlink.as_str()),
    ];
    let mut freshness = IndexFreshness::new(BTreeMap::new(), true);
    freshness.skipped = skipped_for(&policy, &SearchQuery::default());
    assert!(
      freshness.complete(),
      "a binary and a symlink hold no text a query could match: {:?}",
      freshness.skipped
    );
    for reason in [SkipReason::Binary.as_str(), SkipReason::Symlink.as_str()] {
      let entry = freshness.skipped.iter().find(|skip| skip.reason == reason);
      assert_eq!(
        entry.map(|skip| (skip.paths.len(), skip.paths_total)),
        Some((0, planted(&policy, reason).len())),
        "`{reason}` is counted and names no file: {:?}",
        freshness.skipped
      );
    }
    let bin = SearchQuery {
      path: Some("bin/**".to_string()),
      ..SearchQuery::default()
    };
    assert_eq!(
      skipped_for(&policy, &bin)
        .iter()
        .map(|skip| skip.reason.as_str())
        .collect::<Vec<_>>(),
      vec![SkipReason::Symlink.as_str()],
      "the path glob narrows the reach"
    );

    for reason in [
      SkipReason::TooLarge.as_str(),
      SkipReason::Unreadable.as_str(),
      "a-later-reason",
    ] {
      let mut rows: Vec<crate::index::Row> = (0..=PATHS_NAMED)
        .rev()
        .map(|n| skipped(&format!("vendor/f{n:03}.json"), reason))
        .collect();
      rows.extend(policy.iter().cloned());
      let mut partial = freshness.clone();
      partial.skipped = skipped_for(&rows, &SearchQuery::default());
      assert!(!partial.complete(), "`{reason}` leaves a gap");
      let gaps: Vec<&Skipped> = partial.gaps().collect();
      let [gap] = gaps.as_slice() else {
        panic!("one reason leaves a gap: {gaps:?}");
      };
      let every = planted(&rows, reason);
      assert_eq!(gap.paths, every[..PATHS_NAMED].to_vec(), "the first files");
      assert_eq!(gap.paths_total, every.len(), "and the count of them all");
      let more = every.len() - PATHS_NAMED;
      assert!(
        gap.words().ends_with(&format!(
          "And {more} more: intent index status --all lists them all."
        )),
        "{}",
        gap.words()
      );
    }
  }

  /// ST0076 WP-04: a symbol's facts travel flat, under the column names, and
  /// survive the daemon's wire both ways; a hit that is not a symbol carries
  /// none of them.
  #[test]
  fn a_symbol_hit_carries_its_columns_flat_and_reads_back() {
    let symbol = Hit {
      kind: HitKind::Def,
      name: "new".to_string(),
      owner: None,
      lang: Some("rust".to_string()),
      path: "src/lib.rs".to_string(),
      span: Some(Span::line(3)),
      at: Some(crate::index::symbols::Position { line: 3, column: 8 }),
      score: 0.0,
      snippet: "pub fn new() -> Self".to_string(),
      stale: false,
      realised: true,
      note: None,
      list: None,
      symbol: Some(SymbolFacts {
        subkind: "assoc_fn".to_string(),
        container: Some("AddressError".to_string()),
        container_kind: Some("impl".to_string()),
        trait_name: None,
        arity: Some(0),
        arity_min: Some(0),
        qualifier: None,
        level: 1,
        resolved: None,
        candidates: Vec::new(),
      }),
    };
    let json = serde_json::to_value(&symbol).expect("serialise");
    assert_eq!(json["subkind"], "assoc_fn");
    assert_eq!(json["container"], "AddressError");
    assert_eq!(json["level"], 1);
    assert!(json.get("symbol").is_none() && json.get("trait_name").is_none());
    // Issue I4cd6f0a: the place is one object, a line and a column.
    assert_eq!(json["at"], serde_json::json!({"line": 3, "column": 8}));
    let back: Hit = serde_json::from_value(json).expect("deserialise");
    assert_eq!(back.symbol, symbol.symbol);
    assert_eq!(back.at, symbol.at, "the place survives the wire");

    let file = Hit {
      kind: HitKind::File,
      at: None,
      symbol: None,
      ..symbol
    };
    let json = serde_json::to_value(&file).expect("serialise");
    assert!(json.get("subkind").is_none() && json.get("level").is_none());
    assert!(json.get("at").is_none(), "a hit with no place says none");
    let back: Hit = serde_json::from_value(json).expect("deserialise");
    assert_eq!(
      back.symbol, None,
      "a file hit reads back with no symbol facts"
    );
    assert_eq!(back.at, None, "an absent place reads back as none");
  }

  /// Issue Ie844c4a: **AN OUTLINE SAYS ONCE WHAT ITS HITS SHARE**, and a hit
  /// keeps each value that is not the outline's.
  #[test]
  fn an_outline_says_once_what_its_hits_share_and_a_hit_keeps_what_differs() {
    use serde_json::json;
    let definition = |path: &str, lang: &str, name: &str| {
      let mut hit = reference(path, name);
      hit.kind = HitKind::Def;
      hit.lang = Some(lang.to_string());
      if let Some(facts) = hit.symbol.as_mut() {
        facts.subkind = "function".to_string();
      }
      hit
    };
    let outline = |hits: Vec<Hit>, ask: &SearchQuery| {
      SearchAnswer {
        query: "src/lib.rs".to_string(),
        index: IndexFreshness::new(BTreeMap::new(), true),
        groups: vec![TierGroup {
          tier: Tier::Structural,
          hits,
        }],
        unanswered: Vec::new(),
        target: None,
        matched: 2,
        returned: 2,
      }
      .outline_json("src/lib.rs", ask)
      .expect("serialise")
    };
    let hits = |answer: &serde_json::Value| -> Vec<serde_json::Value> {
      answer["groups"][0]["hits"]
        .as_array()
        .expect("hits")
        .clone()
    };

    let defs = outline(
      vec![
        definition("src/lib.rs", "rust", "parse"),
        definition("src/lib.rs", "rust", "render"),
      ],
      &SearchQuery::default(),
    );
    assert_eq!(
      defs["outline"],
      json!({"path": "src/lib.rs", "lang": "rust", "kind": "def", "level": 1})
    );
    for hit in hits(&defs) {
      for key in ["path", "lang", "score", "kind", "level"] {
        assert!(hit.get(key).is_none(), "the hit repeats `{key}`: {hit}");
      }
      assert_eq!(
        (&hit["subkind"], &hit["span"]["start_line"]),
        (&json!("function"), &json!(2)),
        "the hit keeps what is its own: {hit}"
      );
    }
    assert_eq!(defs["matched"], 2, "the rest of the envelope is whole");

    let asked = SearchQuery {
      kinds: vec![HitKind::Ref],
      ..SearchQuery::default()
    };
    let refs = outline(
      vec![
        definition("src/lib.rs", "rust", "parse"),
        reference("src/lib.rs", "helper"),
      ],
      &asked,
    );
    assert_eq!(
      refs["outline"],
      json!({"path": "src/lib.rs", "lang": "rust"}),
      "an outline with references says no one kind or level"
    );
    let kinds: Vec<(serde_json::Value, serde_json::Value)> = hits(&refs)
      .iter()
      .map(|hit| (hit["kind"].clone(), hit["level"].clone()))
      .collect();
    assert_eq!(
      kinds,
      vec![(json!("def"), json!(1)), (json!("ref"), json!(1))],
      "each hit of an outline with references keeps its kind and level"
    );

    let mixed = outline(
      vec![
        definition("src/lib.rs", "rust", "parse"),
        definition("src/other.ex", "elixir", "render"),
      ],
      &SearchQuery::default(),
    );
    assert_eq!(
      mixed["outline"],
      json!({"path": "src/lib.rs", "kind": "def", "level": 1}),
      "two languages name none"
    );
    let mixed = hits(&mixed);
    assert_eq!(
      (&mixed[0]["path"], &mixed[0]["lang"]),
      (&serde_json::Value::Null, &json!("rust"))
    );
    assert_eq!(
      (&mixed[1]["path"], &mixed[1]["lang"]),
      (&json!("src/other.ex"), &json!("elixir")),
      "a hit keeps each value that is not the outline's"
    );

    assert_eq!(
      outline(Vec::new(), &SearchQuery::default())["outline"],
      json!({"path": "src/lib.rs", "kind": "def", "level": 1}),
      "an outline with no hits names no language"
    );
  }

  fn reference(path: &str, name: &str) -> Hit {
    Hit {
      kind: HitKind::Ref,
      name: name.to_string(),
      owner: None,
      lang: Some("rust".to_string()),
      path: path.to_string(),
      span: Some(Span::line(2)),
      at: None,
      score: 0.0,
      snippet: String::new(),
      stale: false,
      realised: true,
      note: None,
      list: None,
      symbol: Some(SymbolFacts {
        subkind: "call".to_string(),
        container: None,
        container_kind: None,
        trait_name: None,
        arity: None,
        arity_min: None,
        qualifier: None,
        level: 1,
        resolved: None,
        candidates: Vec::new(),
      }),
    }
  }

  /// Issue If4cf5a1: a reference that level 3 resolved is kept when it
  /// resolves into a picked definition, and one read at level 1 or 2 is kept
  /// as a name match.
  #[test]
  fn a_reference_is_kept_by_where_level_three_resolved_it() {
    let picked = [Picked {
      path: "src/policy.rs".to_string(),
      start_line: 10,
      end_line: 20,
    }];
    let resolved = |path: &str, line: u32| {
      let mut hit = reference("src/host.rs", "config");
      if let Some(facts) = hit.symbol.as_mut() {
        facts.level = 3;
        facts.resolved = Some(ResolvedTarget {
          target: "crate::Policy::config()".to_string(),
          target_path: Some(path.to_string()),
          target_line: Some(line),
        });
      }
      hit
    };
    assert!(resolves_into(&reference("src/host.rs", "config"), &picked));
    assert!(resolves_into(&resolved("src/policy.rs", 12), &picked));
    assert!(!resolves_into(&resolved("src/other.rs", 12), &picked));
    assert!(!resolves_into(&resolved("src/policy.rs", 21), &picked));
  }

  fn row(path: &str, line: u32, name: &str, target: &str) -> Row {
    Row {
      path: path.to_string(),
      line,
      name: name.to_string(),
      target: target.to_string(),
      target_path: Some("src/lib.rs".to_string()),
      target_line: Some(9),
    }
  }

  /// ST0076 WP-07: a key naming one target is level 3 with the target flat on
  /// the hit and read back from the wire; a key naming two keeps its level and
  /// lists both; a stale file's rows are not read.
  #[test]
  fn a_reference_takes_one_target_flat_and_several_as_candidates() {
    let rows = [
      row("src/lib.rs", 2, "helper", "crate::helper()"),
      row("src/lib.rs", 2, "other", "crate::b::other()"),
      row("src/lib.rs", 2, "other", "crate::a::other()"),
    ];
    let mut one = reference("src/lib.rs", "helper");
    resolve_hit(&mut one, 2, &rows, &BTreeSet::new());
    let json = serde_json::to_value(&one).expect("serialise");
    assert_eq!(
      (
        &json["level"],
        &json["target"],
        &json["target_path"],
        &json["target_line"]
      ),
      (
        &serde_json::json!(3),
        &serde_json::json!("crate::helper()"),
        &serde_json::json!("src/lib.rs"),
        &serde_json::json!(9)
      ),
      "{json}"
    );
    assert!(json.get("resolved").is_none() && json.get("candidates").is_none());
    let back: Hit = serde_json::from_value(json).expect("deserialise");
    assert_eq!(back.symbol, one.symbol, "a level-3 hit survives the wire");

    let mut two = reference("src/lib.rs", "other");
    resolve_hit(&mut two, 2, &rows, &BTreeSet::new());
    let facts = two.symbol.as_ref().expect("facts");
    assert_eq!(facts.level, 1, "several targets keep the syntax level");
    assert_eq!(
      facts.points_to().as_deref(),
      Some("one of 2: crate::a::other(), crate::b::other()")
    );
    assert!(facts.names_target("crate::b::other()"));
    let json = serde_json::to_value(&two).expect("serialise");
    assert!(json.get("target").is_none(), "{json}");
    let back: Hit = serde_json::from_value(json).expect("deserialise");
    assert_eq!(back.symbol, two.symbol, "candidates survive the wire");

    let mut stale = reference("src/lib.rs", "helper");
    resolve_hit(
      &mut stale,
      2,
      &rows,
      &BTreeSet::from(["src/lib.rs".to_string()]),
    );
    assert_eq!(stale.symbol, reference("src/lib.rs", "helper").symbol);
  }

  /// vc's refinement of AC-07.2, with dc's Elixir spellings and vc's ruled Rust
  /// ones: a near target ends with the typed text at a segment boundary, with
  /// or without its arity or its `()`.
  #[test]
  fn a_near_target_ends_with_what_was_typed_at_a_boundary() {
    let targets = [
      "Map.get/2",
      "Shop.Repo.get/2",
      ":ets.lookup/2",
      "Kernel.to_string/1",
      "intentsvcs::store::Store::open()",
      "intentsvcs::store::Store",
      "intentsvcs::address::<AddressError as Remedy>::remedy()",
      "crate::forget()",
    ];
    let near = |typed: &str| near_targets(typed, targets.iter().copied());
    assert_eq!(near("get"), vec!["Map.get/2", "Shop.Repo.get/2"]);
    assert_eq!(near("Repo.get/2"), vec!["Shop.Repo.get/2"]);
    assert_eq!(near("lookup"), vec![":ets.lookup/2"]);
    assert_eq!(near("ets.lookup/2"), vec![":ets.lookup/2"]);
    assert_eq!(
      near("Store::open"),
      vec!["intentsvcs::store::Store::open()"]
    );
    assert_eq!(near("Store"), vec!["intentsvcs::store::Store"]);
    assert_eq!(
      near("remedy"),
      vec!["intentsvcs::address::<AddressError as Remedy>::remedy()"]
    );
    assert!(
      near("tore").is_empty(),
      "inside a segment is not a boundary"
    );
    assert!(near("").is_empty());
  }

  /// ST0076 WP-07: a run's record projects to the state an answer names, and
  /// a declared language this build resolves with no record is unresolved.
  #[test]
  fn a_language_whose_level_three_is_not_current_is_named_with_its_state() {
    let run = |state: &str, stale: &[&str]| Run {
      state: state.to_string(),
      tool: "rust-analyzer".to_string(),
      path: None,
      line: None,
      detail: None,
      resolved_at: Some("2026-09-17T00:00:00Z".to_string()),
      run: 1,
      files: 0,
      joined: 0,
      symbols_version: Some(crate::index::symbols::EXTRACTOR_VERSION),
      tally: resolved::Tally::default(),
      stale: stale.iter().map(|s| s.to_string()).collect(),
    };
    assert_eq!(
      ResolutionState::of("rust", &run(resolved::CURRENT, &[])),
      None
    );
    let stale = ResolutionState::of("rust", &run(resolved::CURRENT, &["src/a.rs"])).expect("stale");
    assert_eq!(
      (stale.state.as_str(), stale.stale.clone()),
      ("stale", vec!["src/a.rs".to_string()])
    );
    assert_eq!(
      resolution_words("rust", &stale),
      format!(
        "level 3 in `rust` (stale): {} -- the files it lists changed since they were resolved -- a person runs `intent index resolve --lang rust`, which runs the project's build through rust-analyzer -- stale: src/a.rs",
        resolution_phrase(resolved::STALE)
      ),
      "a stale level 3 names its cause and the person's verb for its language (issues I784eb2a, I58ea971)"
    );
    // **THE EXTRACTOR IS ASKED FIRST, AND ITS CAUSE GIVES BOTH NUMBERS** (issue
    // I58ea971): a run joined under an older extractor is stale in every file.
    let writes = crate::index::symbols::EXTRACTOR_VERSION;
    let older = Run {
      symbols_version: Some(writes - 1),
      ..run(resolved::CURRENT, &["src/a.rs"])
    };
    assert_eq!(
      ResolutionState::of("rust", &older).and_then(|state| state.cause),
      Some(format!(
        "the stored run was joined under extractor {}, and this build writes extractor {writes}, so every file it resolved is stale",
        writes - 1
      ))
    );

    // **THE ENVELOPE BOUNDS THE LIST THE WAY THE WORDS DO** (issue 0549). Every
    // answer carried every stale file, so an agent paid for the whole list on
    // each lookup while the human form named five and counted the rest. It now
    // carries the first five and the total, and names the verb that lists them.
    let many: Vec<String> = (0..8).map(|i| format!("src/f{i}.rs")).collect();
    let many_refs: Vec<&str> = many.iter().map(String::as_str).collect();
    let bounded = ResolutionState::of("rust", &run(resolved::CURRENT, &many_refs)).expect("stale");
    assert_eq!(
      bounded.stale,
      many[..STALE_NAMED].to_vec(),
      "the first five, in path order"
    );
    assert_eq!(bounded.stale_total, 8, "and the whole count");
    let json = serde_json::to_value(&bounded).expect("serialises");
    assert_eq!(json["stale"].as_array().map(Vec::len), Some(STALE_NAMED));
    assert_eq!(json["stale_total"], 8);
    assert!(
      resolution_words("rust", &bounded).ends_with(
        "stale: src/f0.rs, src/f1.rs, src/f2.rs, src/f3.rs, src/f4.rs and 3 more -- `intent index status --all` lists them all"
      ),
      "{}",
      resolution_words("rust", &bounded)
    );
    // A peer that sends the whole list and no total still reads as its length.
    let older: ResolutionState =
      serde_json::from_str(r#"{"state":"stale","stale":["a","b"]}"#).expect("reads");
    assert_eq!(older.stale_count(), 2);

    let runs = BTreeMap::from([
      ("rust".to_string(), run(resolved::CURRENT, &[])),
      ("lua".to_string(), run(resolved::FAILED, &[])),
      ("swift".to_string(), run(resolved::FAILED, &[])),
    ]);
    let carried = |lang: &'static str, tool: &'static str| Carried {
      lang,
      tool,
      manifest: resolved::Manifest {
        name: "manifest",
        root_only: true,
      },
    };
    let carried = [
      carried("rust", "rust-analyzer"),
      carried("elixir", "mix"),
      carried("swift", "sourcekit"),
    ];
    let asked = manifest_questions(&runs, &["rust".to_string(), "elixir".to_string()], &carried);
    assert_eq!(
      asked.iter().map(|reader| reader.lang).collect::<Vec<_>>(),
      vec!["elixir", "swift"],
      "a declared language no run recorded, and a carried one whose run failed, declared or not; \
       never a current run, and never a language this build does not carry"
    );
    let named = |applies: &[&Carried]| {
      resolution_states(&runs, &carried, applies)
        .into_iter()
        .map(|(lang, state)| (lang, state.state))
        .collect::<Vec<_>>()
    };
    let pair = |lang: &str, state: &str| (lang.to_string(), state.to_string());
    assert_eq!(
      named(&asked),
      vec![
        pair("elixir", "unresolved"),
        pair("lua", "failed"),
        pair("swift", "failed")
      ],
      "with each manifest held: current is not named, and the rest are"
    );
    assert_eq!(
      named(&[]),
      vec![pair("lua", "failed")],
      "with no manifest held, neither the unrecorded language nor the carried failed run is named; \
       a run of a language this build does not carry is named as recorded"
    );
    let states = resolution_states(&runs, &carried, &asked);
    assert_eq!(
      resolution_words("elixir", &states["elixir"]),
      format!(
        "level 3 in `elixir` (unresolved): {} -- a person runs `intent index resolve --lang elixir`, which runs the project's build through mix",
        resolution_phrase(resolved::UNRESOLVED)
      ),
      "an unresolved language's cause is its phrase, so the sentence does not say it twice"
    );
    assert_eq!(
      states["elixir"].cause.as_deref(),
      Some(resolution_phrase(resolved::UNRESOLVED)),
      "and the JSON field carries it"
    );
  }

  #[test]
  fn a_name_matches_whole_or_by_its_last_segments() {
    assert!(name_matches("AddressError", "AddressError"));
    assert!(name_matches("AddressError", "errors::AddressError"));
    assert!(name_matches("Store", "Intent.Store"));
    assert!(name_matches("LogText", "Laksa.LogText"));
    assert!(name_matches(
      "BadExample.EventError",
      "NoSilentFailures.BadExample.EventError"
    ));
    assert!(!name_matches("Error", "errors::AddressError"));
    assert!(!name_matches("errors", "errors::AddressError"));
    assert!(!name_matches("logtext", "Laksa.LogText"));
    assert!(!name_matches("", "."));
  }

  #[test]
  fn a_last_segment_is_the_text_after_the_last_separator() {
    assert_eq!(last_segment("Laksa.LogText"), "LogText");
    assert_eq!(last_segment("errors::AddressError"), "AddressError");
    assert_eq!(last_segment("a.b::c"), "c");
    assert_eq!(last_segment("a::b.c"), "c");
    assert_eq!(last_segment("LogText"), "LogText");
    assert_eq!(last_segment("Laksa."), "");
  }

  /// A symbol with only the facts [`symbol_named`] reads.
  fn written(
    lang: &'static str,
    name: &str,
    kind: crate::index::symbols::SymbolKind,
    container: &str,
  ) -> crate::index::symbols::Symbol {
    crate::index::symbols::Symbol {
      path: "lib/written".to_string(),
      lang,
      name: name.to_string(),
      kind,
      span: crate::index::symbols::Span {
        start_line: 1,
        end_line: 1,
      },
      name_at: None,
      subkind: String::new(),
      container: Some(container.to_string()),
      container_kind: None,
      trait_name: None,
      arity: None,
      arity_min: None,
      qualifier: None,
      level: 1,
    }
  }

  #[test]
  fn a_definition_is_named_by_its_container_and_name_joined() {
    use crate::index::symbols::SymbolKind;
    let nested = written(
      "elixir",
      "Accounts",
      SymbolKind::Def,
      "ModuleHighlander.BadExample",
    );
    assert!(symbol_named(
      "ModuleHighlander.BadExample.Accounts",
      &nested
    ));
    assert!(symbol_named("BadExample.Accounts", &nested));
    let method = written("rust", "new", SymbolKind::Def, "errors::AddressError");
    assert!(symbol_named("AddressError::new", &method));
    assert!(!symbol_named("AddressError.new", &method));
  }

  /// A reference written through `qualifier`, inside `container`.
  fn qualified(
    lang: &'static str,
    name: &str,
    qualifier: &str,
    container: &str,
  ) -> crate::index::symbols::Symbol {
    crate::index::symbols::Symbol {
      qualifier: Some(qualifier.to_string()),
      ..written(
        lang,
        name,
        crate::index::symbols::SymbolKind::Ref,
        container,
      )
    }
  }

  #[test]
  fn a_reference_is_not_named_through_its_container() {
    use crate::index::symbols::SymbolKind;
    let call = written("rust", "name_matches", SymbolKind::Ref, "SearchQuery");
    assert!(symbol_named("name_matches", &call));
    assert!(!symbol_named("SearchQuery::name_matches", &call));
  }

  #[test]
  fn a_reference_is_named_by_its_qualifier_and_name_joined() {
    let call = qualified("rust", "open", "crate::store::Store", "second");
    assert!(symbol_named("Store::open", &call));
    assert!(symbol_named("store::Store::open", &call));
    assert!(symbol_named("open", &call), "its own name still names it");
    assert!(!symbol_named("Store.open", &call), "rust joins with ::");
    assert!(
      !symbol_named("Store", &call),
      "a qualifier alone names nothing"
    );
    let through_alias = qualified("elixir", "render", "Laksa.LogText", "Laksa.Page");
    assert!(symbol_named("LogText.render", &through_alias));
    assert!(symbol_named("Laksa.LogText.render", &through_alias));
    assert!(!symbol_named("LogText::render", &through_alias));
    assert!(!symbol_named("LogText", &through_alias));
    let through_self = qualified("rust", "open", "Self", "Store");
    assert!(
      !symbol_named("Store::open", &through_self),
      "Self is the qualifier as written, and the container is not read"
    );
  }

  #[test]
  fn a_glob_stops_at_a_segment_unless_it_is_doubled() {
    assert!(glob_matches("*.rs", "lib.rs"));
    assert!(
      !glob_matches("*.rs", "src/lib.rs"),
      "one star holds a segment"
    );
    assert!(glob_matches("**/*.rs", "native/rust/src/lib.rs"));
    assert!(glob_matches("intent/**", "intent/st/ST0069/info.md"));
    assert!(
      glob_matches("intent/**/info.md", "intent/info.md"),
      "**/ also matches nothing"
    );
    assert!(!glob_matches("docs/**", "intent/docs/x.md"));
  }

  #[test]
  fn a_snippet_is_the_matched_line_and_nothing_else() {
    let body = "first line\nthe match is here\nthird line\n";
    let at = body.find("match").expect("fixture");
    assert_eq!(snippet(body, Some(at)), "the match is here");
  }

  #[test]
  fn a_snippet_falls_back_to_the_first_line_with_text() {
    assert_eq!(snippet("\n\n  body text\n", None), "body text");
  }

  /// `body` as `highlight()` marks it, with each word in `matched` marked
  /// wherever it occurs as a whole word.
  fn marked(body: &str, matched: &[&str]) -> String {
    body
      .split_inclusive(|c: char| !c.is_alphanumeric())
      .map(|piece| {
        let word = piece.trim_end_matches(|c: char| !c.is_alphanumeric());
        if matched.iter().any(|m| m.eq_ignore_ascii_case(word)) {
          format!("{MATCH_OPEN}{word}{MATCH_CLOSE}{}", &piece[word.len()..])
        } else {
          piece.to_string()
        }
      })
      .collect()
  }

  /// Issue I16012ca: the best line holds the most distinct matched tokens,
  /// and its first match is the place, so a common word on an earlier line
  /// does not win.
  #[test]
  fn the_line_with_the_most_matched_tokens_is_the_place() {
    let body = "//! The terminal.\n\n/// Follow the store.\nfn follow_the_store() {}\n";
    let at = best_match(body, &marked(body, &["follow", "the", "store"]));
    assert_eq!(
      at,
      body.find("Follow"),
      "the first line holds one word only"
    );
    let the = best_match(body, &marked(body, &["the"]));
    assert_eq!(the, body.find("The"), "a tie takes the first line");
  }

  #[test]
  fn a_body_with_no_mark_or_holding_a_mark_gives_no_place() {
    assert_eq!(best_match("no match here", "no match here"), None);
    let holds = format!("a {MATCH_OPEN} in the prose");
    assert_eq!(best_match(&holds, &marked(&holds, &["prose"])), None);
  }

  /// The column counts characters, so a character of two bytes before the
  /// match is one column.
  #[test]
  fn a_position_counts_its_column_in_characters() {
    let text = "first\n// Ça: here\n";
    let at = text.find("here").expect("fixture");
    let place = position_at(text.as_bytes(), at);
    let line = text[..at].matches('\n').count() as u32 + 1;
    assert_eq!(
      (place.line, place.column),
      (line, "// Ça: ".chars().count() as u32 + 1)
    );
  }

  #[test]
  fn an_owner_this_enum_has_not_met_is_a_file_and_not_a_drop() {
    assert_eq!(HitKind::of_owner("thread"), HitKind::Thread);
    assert_eq!(HitKind::of_owner("whiteboard_note"), HitKind::File);
  }

  /// Issue 0708: ingest writes a work package's section as `work-package`, and
  /// this read only `wp` and `work_package`, so a package came back a `file`.
  #[test]
  fn every_owner_ingest_writes_reads_back_as_its_family() {
    for kind in IdKind::ALL {
      assert_eq!(HitKind::of_owner(kind.row()), HitKind::of_id(kind));
    }
    assert_eq!(HitKind::of_owner("work-package"), HitKind::Wp);
  }

  #[test]
  fn every_kind_reads_back_from_its_own_spelling_on_every_face() {
    for kind in HitKind::ALL {
      assert_eq!(HitKind::parse(kind.as_str()), Some(kind));
      let json = serde_json::to_value(kind).expect("a hit kind serialises");
      assert_eq!(json, serde_json::Value::from(kind.as_str()));
      assert_eq!(serde_json::from_value::<HitKind>(json).ok(), Some(kind));
    }
    assert_eq!(HitKind::as_str(HitKind::of_id(IdKind::WorkPackage)), "wp");
  }

  // ST4ef9a52 AT-bf168759.1: two lists, each in its own rank order, are taken one item from
  // each in turn, the first list first, and the rest of the longer list follows.
  #[test]
  fn two_ranked_lists_are_taken_in_turn() {
    assert_eq!(
      in_turn(vec!["p1", "p2", "p3"], vec!["c1"]),
      vec!["p1", "c1", "p2", "p3"],
      "one from each list in turn, the first list first, then the rest of the longer list"
    );
    assert_eq!(
      in_turn(vec!["p1"], vec!["c1", "c2", "c3"]),
      vec!["p1", "c1", "c2", "c3"],
      "when the first list runs out, the rest of the second follows in its own order"
    );
    assert_eq!(
      in_turn(Vec::new(), vec!["c1", "c2"]),
      vec!["c1", "c2"],
      "an empty first list leaves the second as it was"
    );
    assert_eq!(
      in_turn(vec!["p1", "p2"], Vec::new()),
      vec!["p1", "p2"],
      "an empty second list leaves the first as it was"
    );
  }
}
