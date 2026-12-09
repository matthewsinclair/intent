//! The headless rule critic -- the mechanical subset of the rule library,
//! enforced without an LLM.
//!
//! **THIS COMMAND IS THE PRE-COMMIT GATE.** `lib/templates/hooks/pre-commit.sh`
//! shells out to it per declared language, and fifteen other projects reach the
//! same runner through one symlink. Every design choice below is downstream of
//! that: a critic that answers wrongly does not produce a wrong report, it
//! produces an unguarded commit in sixteen repositories.
//!
//! # Exit codes are built to the CODE and the GATE, not to the surface table
//!
//! **THE DISPATCH TABLE IS WRONG ABOUT THIS COMMAND AND BUILDING TO IT WOULD
//! SHIP A SILENT, PERMANENT GATE BYPASS.** Three places in
//! `surface/dispatch-table.json` -- INV-04's rule, INV-02's
//! `implementation_note`, and this family's `family_notes` -- assert that exit 2
//! means findings-present, each citing `bin/intent_critic:89,95` as evidence.
//! Both cited lines are error paths (`error_out()` and the no-argument help).
//! Findings-present is `:348`, and it is **1**. Exit **3** (a rule was armed and
//! could not be enforced) is used at `:334` and `:347` and INV-04 does not
//! mention it at all.
//!
//! The consequence is exact rather than theoretical. `pre-commit.sh` blocks on
//! 1 and on 3, and its `*)` arm -- where 2 lands -- prints `invocation error;
//! fail-open` and never sets `AGGREGATE`. A critic built faithfully to the table
//! would therefore exit 2 on every finding, the gate would fail open, and the
//! commit would land unchecked -- **while being correct against the surface
//! SSOT, so conformance would pass.** Unimplemented is loud and temporary; that
//! would have been quiet and permanent.
//!
//! So this module implements what v2 does and what the gate reads:
//!
//! | code | meaning                                                    | gate    |
//! | ---- | ---------------------------------------------------------- | ------- |
//! | 0    | no finding among what was ASKED, which may be nothing      | passes  |
//! | 1    | findings present                                           | BLOCKS  |
//! | 2    | usage / invocation error -- the gate itself is broken      | fails open |
//! | 3    | refused -- an ARMED rule's TOOL IS ABSENT on this machine  | BLOCKS  |
//!
//! **0 CARRIES NO COVERAGE; THE OUTPUT DOES.** A run that asked no rule of any
//! file it was given exits 0, prints `no <lang> rule was asked of any of the
//! <n> file(s) given` in place of an `ok:` line, and reports `files_asked: 0`
//! in JSON, so a judge reads what was judged from those and never from the
//! exit. Issue 0648 gave that run a code of its own, 4, and every caller that
//! read nonzero as failure broke on it (devbin's `check critic` among them), so
//! 4 is gone again and the line is the signal.
//!
//! The gate's own comment states the principle the table inverts: *a gate should
//! fail open on its own breakage and closed on yours.* 2 means our breakage.
//! Reported to the surface owner; this module does not edit their file, and it
//! does not wait for it either.
//!
//! # Two axes, because one of them is a property of the rule and one is a
//! property of the invocation
//!
//! Carried over from v2's census (vc's ruling, 2026-08-19) because collapsing
//! them is the founding defect of this whole command: a runner that skipped a
//! rule without saying so returned 0 as though the question had been put.
//!
//! - **Arming** -- could ANYTHING answer this rule? `Armed` / `Declared` (an
//!   explicit "no greppable proxy is authoritative") / `Unrunnable` (a block
//!   whose every line the contract must refuse) / `Undeclared` (nobody decided).
//! - **Disposition** -- did THIS invocation ask? `Ran` / `ToolAbsent` /
//!   `OutOfContext` / `NotApplicable`.
//!
//! A fifth arming value was v2's first design and was wrong: it would put a
//! property of the invocation into a key whose other members are properties of
//! the rule, and `Armed` would then mean two things depending on which member
//! you read.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::rules::{Library, RulesError};

/// The languages that have a HEADLESS code critic -- the roster `--languages`
/// prints and the roster an unknown language is refused against.
///
/// **ONE HOME, BECAUSE TWO DRIFT SILENTLY IN THE DIRECTION SOMEONE WILL
/// ACTUALLY TAKE THEM.** This was a pair of literals twenty-six lines apart in
/// `render.rs`, with a comment between them asserting the gate *carries no
/// language knowledge of its own and cannot drift from this registry* --
/// singular, while there were two (cc, 2026-08-20). Add a sixth language to the
/// refusal list alone and `critic <newlang>` runs, `--languages` omits it,
/// `bin/.devbin/lib/cmd/check` reads that list, and **the language is silently
/// dropped from the check loop -- the failure reads as a pass.** The opposite
/// order fails loudly at the refusal, so the dangerous direction is the one
/// that looks like the smaller edit.
///
/// **IT IS NOT [`crate::rules::LANGUAGES`] AND MUST NOT BE COLLAPSED INTO IT.**
/// That is the RULE-PACK roster and carries nine -- `agnostic`, `prose`,
/// `author` and `content` besides these five. Those have rules and no headless
/// runner: `author` and `content` are a deliberate clean no-op here because
/// prose critique is on-demand via the subagent. **Two rosters that overlap are
/// not one roster**, and merging them would make `--languages` advertise four
/// languages this command cannot mechanically check.
pub const HEADLESS_LANGUAGES: [&str; 5] = ["elixir", "rust", "swift", "lua", "shell"];

/// How serious a rule's findings are. Ordered, because `--severity-min` filters
/// on it and a filter needs a total order rather than a set of names.
///
/// **`Critical` is the LOWEST discriminant deliberately**, so `>=` reads as
/// "at least this serious" against a minimum. Inverting it would make the
/// filter's comparison read backwards at every call site.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
  Critical,
  Warning,
  Recommendation,
  Style,
}

impl Severity {
  /// Parse a rule's `severity:` field or the `--severity-min` value.
  ///
  /// **An unknown severity is `None` rather than a default.** A rule whose
  /// severity does not parse is a broken rule, and silently treating it as
  /// `Warning` would let a malformed critical rule report at a level nobody
  /// chose (IN-AG-NO-SILENT-001).
  pub fn parse(s: &str) -> Option<Self> {
    match s.trim() {
      "critical" => Some(Self::Critical),
      "warning" => Some(Self::Warning),
      "recommendation" => Some(Self::Recommendation),
      "style" => Some(Self::Style),
      _ => None,
    }
  }

  pub fn as_str(&self) -> &'static str {
    match self {
      Self::Critical => "critical",
      Self::Warning => "warning",
      Self::Recommendation => "recommendation",
      Self::Style => "style",
    }
  }

  /// Does this severity clear the run's minimum?
  ///
  /// `Critical` is lowest, so "at least as serious as the minimum" is `<=`.
  pub fn clears(&self, min: Severity) -> bool {
    *self <= min
  }
}

/// Whether anything COULD answer this rule. A property of the rule's text alone,
/// never of the project, the machine or this run. A rule the project disables
/// has no row at all (see [`run`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arming {
  /// A greppable block with at least one runnable line, or a named tool.
  Armed,
  /// An explicit "No greppable proxy is authoritative for this rule".
  Declared,
  /// A block every line of which the strict-proxy contract must refuse.
  Unrunnable,
  /// None of the above -- nobody has decided whether this is checkable.
  Undeclared,
}

impl Arming {
  pub fn as_str(&self) -> &'static str {
    match self {
      Self::Armed => "armed",
      Self::Declared => "declared",
      Self::Unrunnable => "unrunnable",
      Self::Undeclared => "undeclared",
    }
  }
}

/// Whether THIS invocation actually put the question. A property of the run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Disposition {
  /// The question was put to these files.
  Ran,
  /// Armed on a tool this machine does not have.
  ToolAbsent(String),
  /// Armed on a tool that does not belong in this run: a whole-workspace
  /// analyser, which is not a per-file gate, or a tool that this runner does not
  /// drive (issue Ib2cecb7).
  OutOfContext(String),
  /// **THE TOOL IS HERE AND IT DECLINED THE FILE** (`intent/wip.md` item 8, hv
  /// ruled the fix 2026-09-12).
  ///
  /// shellcheck refuses zsh outright (`SC1071`) and stops on a file it cannot
  /// parse (`SC1072`, `SC1073`). It exits 1 and emits one `error` line, and
  /// that line carries a code the rule does not claim -- so the finding filter
  /// dropped it, the rule reported no findings, **and the census said `ran`**.
  /// A `.zsh` file therefore passed every shellcheck-armed rule at exit 0,
  /// examined by nothing, and the census -- whose entire job is to say what was
  /// NOT asked -- said it had been.
  ///
  /// **THIS IS NOT `ToolAbsent` AND MUST NOT BECOME IT.** Absence is a property
  /// of the machine and the same for every file, which is why it refuses: the
  /// remedy is *install the tool*. This is a property of ONE FILE, the remedy
  /// is the `critic-shell` subagent or a different linter, and making it exit 3
  /// would BLOCK every commit carrying a `.zsh` file in every project declaring
  /// shell -- a gate outage in answer to a reporting defect. It follows the
  /// unrunnable-proxy ruling instead: reported in the census, never a refusal.
  ///
  /// **AND IT IS THE RULE'S DISPOSITION ONLY WHEN THE TOOL DECLINED EVERY FILE
  /// THE RULE APPLIES TO** (issue 0581). A decline is a property of one file,
  /// and when it rewrote the whole rule, one `.zsh` file in a run uncounted
  /// every shellcheck rule that had read the `.sh` files beside it: the census
  /// said "0 of 6 rule(s) ASKED" over the findings those rules reported. A rule
  /// that read some files and was declined on others `Ran`, and the files it
  /// was declined on are named on its row, in [`CensusRow::declined`], either
  /// way.
  ///
  /// **A FILE THAT THE TOOL FAILS ON IS DECLINED THE SAME WAY** (issue
  /// I96a91ad). shellcheck's exits 2, 3 and 4, and a kill by signal, mean that
  /// it did not read the file, and none of them means findings.
  ToolDeclined,
  /// Nothing to run; the arming axis already said why.
  NotApplicable,
}

impl Disposition {
  pub fn as_str(&self) -> &'static str {
    match self {
      Self::Ran => "ran",
      Self::ToolAbsent(_) => "not-run:tool-absent",
      Self::OutOfContext(_) => "not-run:out-of-context",
      Self::ToolDeclined => "not-run:tool-declined",
      Self::NotApplicable => "n-a",
    }
  }
}

/// One rule's standing in this run, on both axes.
#[derive(Debug, Clone)]
pub struct CensusRow {
  pub rule_id: String,
  pub arming: Arming,
  pub disposition: Disposition,
  /// What would answer it -- `grep`, a tool name, or nothing.
  pub by: String,
  /// The files the rule's tool declined to read or failed on (issue I96a91ad),
  /// sorted as given. Named because a reader told a rule did not run on "some
  /// of" a staged set cannot act on it. Non-empty beside `Ran` when the tool
  /// read the rest (issue 0581).
  pub declined: Vec<String>,
}

/// One match. Carries the rule that produced it, because a finding without its
/// rule sends the reader hunting for which of sixty-four rules objected.
#[derive(Debug, Clone)]
pub struct Finding {
  pub rule_id: String,
  pub severity: Severity,
  pub path: PathBuf,
  /// 1-indexed, matching how every editor and `grep -n` count.
  pub line_no: usize,
  pub line: String,
}

/// The whole answer: what was found, and -- equally load-bearing -- what was
/// never asked.
///
/// **THE CENSUS IS NOT DECORATION AND MUST NOT BE DROPPED FROM OUTPUT.** A clean
/// result covers what was ASKED and says nothing about the rest; a runner that
/// prints findings without the census reports a green over questions it never
/// put, which is this command's founding defect.
#[derive(Debug, Clone)]
pub struct Report {
  pub lang: String,
  pub findings: Vec<Finding>,
  pub census: Vec<CensusRow>,
  /// Rules whose PROXY the ST0039 contract refused -- reported in the census
  /// and, deliberately, NOT an exit-3 condition.
  ///
  /// **THIS FIELD ONCE DROVE EXIT 3 AND THAT WAS WRONG IN BOTH DIRECTIONS
  /// (vc, 2026-08-20).** The header table above said 3 meant *a rule was armed
  /// and could not be enforced*, `exit_code` keyed it on this set, and the two
  /// are different populations five lines apart in one file -- INV-04's shape
  /// one file over, with the header asserting one meaning and the code
  /// implementing another. v2 sets `CRITIC_REFUSED` in exactly one place,
  /// `bin/intent_critic:319`, inside the `c_absent` block: **an unrunnable
  /// proxy is REPORTED and never refuses; an absent TOOL refuses.**
  ///
  /// **THE DIRECTION IS WHAT MADE IT SERIOUS**: a project that armed a
  /// shellcheck rule on a machine without shellcheck was silently PASSED, which
  /// is the sentence AC-07.4 exists to forbid. CI images and new laptops are
  /// routinely that machine.
  pub refused: Vec<String>,
  /// Rules of this language the library holds and the project's
  /// `.intent_critic.yml` disabled, sorted. They leave no census row (see
  /// [`run`]), so without this a project that disabled every rule for a
  /// language produced an empty census and was told its install had no rule
  /// library.
  pub disabled: Vec<String>,
  /// STAGED files the run did not read because they belong to a rule library,
  /// sorted: under the library it loaded, or a `RULE.md` and the files beside one. A file named with `--files` is always read: that is an ask. A library's example files are fixtures for its
  /// rules, and a gate that linted them refused the library's own commits; they
  /// are named here so the skip is never silent.
  pub skipped_library: Vec<String>,
  /// Files the run was given and asked NOTHING of, sorted (issue 0536): no rule
  /// the run put applies to them, or they are not text a rule can read -- a
  /// binary, or a symlink or submodule staged as one.
  ///
  /// **A CLEAN VERDICT COVERS ONLY THE FILES SOMETHING WAS ASKED OF.** The run
  /// counted every file it was given, so an extensionless script no glob reached
  /// was reported `ok ... across 1 file(s)` under a headline of rules ASKED,
  /// examined by nothing. These are named beside the verdict instead of inside
  /// its count.
  pub unasked: Vec<String>,
  /// How many files at least one rule this run put was asked of: the count a
  /// clean verdict covers.
  pub files_asked: usize,
}

impl Report {
  pub fn armed(&self) -> usize {
    self
      .census
      .iter()
      .filter(|r| r.arming == Arming::Armed)
      .count()
  }

  pub fn ran(&self) -> usize {
    self
      .census
      .iter()
      .filter(|r| r.disposition == Disposition::Ran)
      .count()
  }

  pub fn total(&self) -> usize {
    self.census.len()
  }

  /// Rules armed on a tool this machine does not have. **This is what exit 3
  /// means**, and it is the only condition v2 refuses on.
  pub fn unenforced(&self) -> Vec<&str> {
    // Sorted, for the reason every other id list here is: walk order is
    // undiffable and means nothing to a reader.
    let mut out: Vec<&str> = self
      .census
      .iter()
      .filter(|r| matches!(r.disposition, Disposition::ToolAbsent(_)))
      .map(|r| r.rule_id.as_str())
      .collect();
    out.sort_unstable();
    out
  }

  /// The exit code the gate will read. **See the module note: 1 is findings, 3
  /// is an armed rule whose tool is absent, and 2 is this runner being broken.
  /// A run that asked nothing of any file is 0, and says so in its output.**
  ///
  /// **THE ARMED COUNT IS READ BEFORE THE VERDICT, AND THAT ORDER IS THE WHOLE
  /// FIX.** An empty census makes `unenforced()` and `findings` VACUOUSLY empty,
  /// so every later arm is false and the function falls through to 0 -- a clean
  /// verdict sealed over an empty denominator. That is not a hypothetical: the
  /// shipped `v3.0.0` keg carries no rule library, so all five headless
  /// languages answer `total 0, armed 0` and exit 0, and
  /// `lib/templates/hooks/pre-commit.sh` branches on that rc perfectly correctly
  /// and passes. **A run that armed nothing has not passed, it has ABSTAINED**,
  /// and the two must not share an exit code (devbin, `455d3f0`, which fixed its
  /// own gate and scoped the hook path to 3.0.1 -- this is that).
  ///
  /// **THE PREDICATE IS `total() == 0`, NEVER `armed() == 0`.** Arming is a
  /// property of the RULE, not of the run, and a pack whose every rule is declared
  /// unanswerable arms ZERO from a perfectly healthy library. Refusing on
  /// `armed() == 0` would block every commit in every project declaring it: a false refusal with a real
  /// population.
  ///
  /// **AN EMPTY CENSUS HAS TWO CAUSES, AND ONLY ONE IS OURS (AC-00.6).** This
  /// said *exactly one cause, which is that the library did not load*, and a
  /// disabled rule leaves no census row -- so a project that disabled every rule
  /// for a language got rc 2 and a remedy telling it to reinstall Intent. The
  /// opt-out is the project's own committed decision, not our breakage, so it
  /// takes the verdict the findings give and the census names what it disabled.
  ///
  /// **AND 2 IS THE RIGHT CODE BECAUSE THIS IS OUR BREAKAGE, NOT THE
  /// OPERATOR'S.** The module's governing principle is *a gate should fail open
  /// on its own breakage and closed on yours*. 2 lands in the hook's `*)` arm,
  /// which records the language UNENFORCED and prints the digest with its
  /// denominator -- `5 of 5 declared language(s) went UNENFORCED`, which that
  /// arm's own comment calls "a gate that is not running at all". Loud, and
  /// open. Blocking sixteen repositories because the keg shipped without its
  /// rules would be issue 0043 rebuilt, which that comment forbids by name.
  ///
  /// **REFUSAL OUTRANKS FINDINGS.** Both block, so the order only decides which
  /// remedy the operator is handed -- and "a rule you armed could not be
  /// enforced" is actionable in a way "fix these findings" is not when the run
  /// was also incomplete. Reporting findings while silently dropping a refusal
  /// would tell someone their code is the problem when our coverage is.
  ///
  /// **AN UNRUNNABLE PROXY IS NOT A REFUSAL**, however much the word invites it:
  /// nobody can act on it, it is our defect rather than the project's, and v2
  /// reports it in the census at exit 0. See [`Report::refused`].
  pub fn exit_code(&self) -> i32 {
    if self.total() == 0 && self.disabled.is_empty() {
      2
    } else if !self.unenforced().is_empty() {
      3
    } else if !self.findings.is_empty() {
      1
    } else {
      0
    }
  }
}

#[derive(Debug, Error)]
pub enum CriticError {
  #[error("{0}")]
  Rules(#[from] RulesError),
  #[error("cannot read `{path}`: {source}")]
  Read {
    path: PathBuf,
    source: std::io::Error,
  },
  /// A pattern the contract admitted and the engine could not compile. **This
  /// is our defect, not the operator's, and it is surfaced rather than skipped**
  /// -- a pattern silently dropped is a rule silently unenforced.
  #[error("rule `{rule_id}` publishes a proxy this build cannot compile: {detail}")]
  Uncompilable { rule_id: String, detail: String },
  /// The staged set could not be read out of the index (issue 0537).
  #[error("{0}")]
  Index(String),
  /// A staged file could not be copied for a tool that reads a file rather than
  /// bytes. **Our breakage, not the operator's**: the rule cannot be put to the
  /// staged bytes, and a run that went on without it would seal a clean verdict
  /// over a question it never asked.
  #[error("cannot copy the staged bytes of `{path}` for its tool: {source}")]
  Copy {
    path: PathBuf,
    source: std::io::Error,
  },
}

/// True iff the line is a single, simple `grep` invocation the headless runner
/// can execute faithfully. The accepted shape is:
///
/// ```text
/// grep [-r|-n|-E|-rn|-rE|-nE|-rnE|--include=GLOB ...] '<pattern>' [<path>...]
/// ```
///
/// **THIS IS AN INJECTION BOUNDARY AND IT IS NOT RELAXED.** v2's
/// `critic_proxy_is_simple` carries that warning in as many words and this port
/// keeps the shape character-for-character rather than "improving" it. The rules
/// below are the contract (ST0039), not heuristics:
///
/// - Exactly one `grep`. No pipes, no chaining.
/// - Flag clusters drawn from `{r, n, E}` only, or `--include=GLOB`. `-L`, `-v`,
///   `-l`, `-c`, `-o`, `-w`, `-x` and the `-A`/`-B` context forms are REFUSED.
/// - **`-A` and `-B` being refused is load-bearing rather than incidental**: a
///   rule whose violation is the ABSENCE of a neighbouring justification cannot
///   be proxied at all, because the neighbouring line is unreachable by
///   construction. Several rules say exactly this and declare no proxy.
/// - The pattern is single-quoted. Metacharacters inside it are regex, not
///   shell.
/// - Path arguments carry no shell metacharacter, so a pipeline cannot arrive
///   disguised as an argument.
///
/// Empty lines and `#` comments return `false` -- not a candidate, which the
/// caller skips silently and which is distinct from refused.
pub fn proxy_is_simple(line: &str) -> bool {
  let trimmed = line.trim();
  if trimmed.is_empty() || trimmed.starts_with('#') {
    return false;
  }
  let Some(rest) = trimmed.strip_prefix("grep") else {
    return false;
  };
  // `grepfoo` is not `grep`: the command must end at a space.
  if !rest.starts_with(char::is_whitespace) {
    return false;
  }

  let mut cursor = rest.trim_start();

  // Flags first, and only the admitted ones.
  loop {
    if cursor.starts_with("--include=") {
      let end = cursor.find(char::is_whitespace).unwrap_or(cursor.len());
      // `--include=` with nothing after it is not a glob.
      if end <= "--include=".len() {
        return false;
      }
      cursor = cursor[end..].trim_start();
      continue;
    }
    if let Some(flags) = cursor.strip_prefix('-') {
      let end = flags.find(char::is_whitespace).unwrap_or(flags.len());
      let cluster = &flags[..end];
      if cluster.is_empty() || !cluster.chars().all(|c| matches!(c, 'r' | 'n' | 'E')) {
        return false;
      }
      cursor = flags[end..].trim_start();
      continue;
    }
    break;
  }

  // Then exactly one single-quoted pattern.
  let Some(after_open) = cursor.strip_prefix('\'') else {
    return false;
  };
  let Some(close) = after_open.find('\'') else {
    return false;
  };
  let mut tail = after_open[close + 1..].trim_start();

  // Then path arguments carrying no shell metacharacter.
  while !tail.is_empty() {
    let end = tail.find(char::is_whitespace).unwrap_or(tail.len());
    let arg = &tail[..end];
    if arg
      .chars()
      .any(|c| matches!(c, '\'' | '|' | ';' | '&' | '<' | '>' | '$' | '`'))
    {
      return false;
    }
    tail = tail[end..].trim_start();
  }

  true
}

/// Pull the pattern out of a line already known to be simple.
fn pattern_of(line: &str) -> Option<String> {
  let open = line.find('\'')?;
  let rest = &line[open + 1..];
  let close = rest.find('\'')?;
  Some(rest[..close].to_string())
}

/// The `Greppable proxy` fenced block inside a rule's `## Detection` section.
///
/// Ported from v2's awk verbatim in its ordering, because the ordering is the
/// specification: the section gate comes first, the proxy marker second, the
/// fence third. A block that appears before the marker is not a proxy block,
/// and a `## ` heading ends the search whether or not a fence was ever opened.
pub fn extract_greppable_block(body: &str) -> String {
  let mut in_detection = false;
  let mut after_marker = false;
  let mut in_block = false;
  let mut out = String::new();

  for line in body.lines() {
    if line.trim_end() == "## Detection" {
      in_detection = true;
      continue;
    }
    if in_detection && line.starts_with("## ") {
      break;
    }
    if in_detection
      && !after_marker
      && (line.contains("Greppable proxy") || line.contains("greppable proxy"))
    {
      after_marker = true;
      continue;
    }
    if in_detection && after_marker && !in_block && line.trim_end() == "```bash" {
      in_block = true;
      continue;
    }
    if in_detection && in_block && line.trim_end() == "```" {
      break;
    }
    if in_detection && in_block {
      out.push_str(line);
      out.push('\n');
    }
  }
  out
}

/// Every acceptable pattern in a proxy block, plus whether any line was refused.
///
/// **REFUSAL IS PER-RULE, NOT PER-LINE, AND IT IS RETURNED RATHER THAN
/// PRINTED.** v2 emits one deduped stderr note per rule; carrying the fact back
/// to the caller instead lets the exit code depend on it, which is the half v2
/// does through a separate `CRITIC_REFUSED` flag.
pub fn patterns_from_block(block: &str) -> (Vec<String>, bool) {
  let mut patterns = Vec::new();
  let mut refused = false;
  for line in block.lines() {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
      continue;
    }
    if proxy_is_simple(line) {
      if let Some(p) = pattern_of(line) {
        patterns.push(p);
      }
    } else {
      refused = true;
    }
  }
  (patterns, refused)
}

/// Read a scalar out of a rule file's YAML-ish frontmatter.
///
/// Deliberately line-oriented and deliberately not a YAML parser: the fields
/// this needs (`critic_tool`, `critic_tool_context`) are single-line scalars,
/// and pulling a parser in to read two of them would make the critic's
/// behaviour depend on a grammar nothing else here uses.
fn frontmatter_scalar(body: &str, key: &str) -> Option<String> {
  let mut lines = body.lines();
  if lines.next()?.trim_end() != "---" {
    return None;
  }
  for line in lines {
    if line.trim_end() == "---" {
      return None;
    }
    if let Some(v) = line.strip_prefix(&format!("{key}:")) {
      let v = v.trim();
      if v.is_empty() {
        return None;
      }
      return Some(v.trim_matches('"').to_string());
    }
  }
  None
}

/// Tabs to four spaces, then cut to 200 characters -- v2's `sed`/`cut` pair.
///
/// **THE CUT IS BY CHARACTER, NOT BY BYTE.** `cut -c` on a UTF-8 line and a
/// byte slice in Rust disagree the moment a rule matches a line containing any
/// non-ASCII character, and a byte slice would panic on a split codepoint
/// rather than merely differ. The finding is a report, not data; truncating it
/// mid-character is a cosmetic bug, panicking on it is a gate outage.
fn truncate_content(line: &str) -> String {
  let expanded = line.replace('\t', "    ");
  expanded.chars().take(200).collect()
}

/// The `disabled:` list from a project's `.intent_critic.yml`.
///
/// **NOT A YAML PARSER, AND THE KEY IS `disabled`.** v2 reads exactly two
/// shapes at `critic_runner.sh:340,353` -- an inline `disabled: [A, B]` and a
/// block list under `disabled:` -- and nothing else in this file is consulted
/// by the runner. (`critic_runner.sh:485`'s comment calls the field
/// `disabled_rules`; the code reads `disabled`. The comment is stale and the
/// template agrees with the code.)
///
/// **AN UNKNOWN RULE ID IS TOLERATED SILENTLY, WHICH IS v2'S BEHAVIOUR AND IS
/// RIGHT HERE**: a project pinning a rule id that a later Intent renames should
/// not have its commits refused by its own opt-out.
pub fn parse_disabled(text: &str) -> BTreeSet<String> {
  let mut out = BTreeSet::new();
  let mut in_block = false;
  for line in text.lines() {
    let trimmed = line.trim_end();
    if let Some(rest) = trimmed.strip_prefix("disabled:") {
      let rest = rest.trim();
      // **A COMMENT ON THE KEY LINE IS NOT A VALUE, AND READING IT AS ONE
      // DISABLED NOTHING IN SILENCE** (`intent/wip.md` item 17, hv ruled the
      // fix 2026-09-12). `disabled:  # which rules and why` followed by `- ID`
      // lines is the form every doc showed, and it fell through both arms
      // below -- not an inline list, not empty -- so the block was never
      // entered and the project's opt-out yielded `[]` with the rule still
      // armed. **An empty list is tolerated by design (see above), so there was
      // nothing to see**: the config read, the commit was refused by rules the
      // project had opted out of, and no line said why.
      //
      // The inline form is cut at its `]` rather than at a `#`, so a `#` inside
      // a bracketed list cannot truncate it; every other shape is cut at the
      // first `#`, which cannot appear in a rule id.
      let rest = if rest.starts_with('[') {
        match rest.find(']') {
          Some(end) => rest[..=end].trim(),
          None => rest,
        }
      } else {
        rest.split('#').next().unwrap_or("").trim()
      };
      if let Some(inner) = rest.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
        for item in inner.split(',') {
          let id = item.trim().trim_matches(['"', '\'']).trim();
          if !id.is_empty() {
            out.insert(id.to_string());
          }
        }
        return out;
      }
      if rest.is_empty() {
        in_block = true;
      }
      continue;
    }
    if in_block {
      let t = trimmed.trim_start();
      // **A COMMENT OR A BLANK LINE INSIDE THE BLOCK DOES NOT END IT.** The
      // schema's own header asks a project to explain each opt-out, so a
      // project writing that explanation ABOVE its items must not be handed an
      // empty list -- silently, because an empty list is tolerated by design.
      // Reported by gtools-vc 2026-09-09 against a config whose five-line
      // written justification had made it inert since the day it was written.
      // **The only shape that worked was the one the shipped sample uses**, and
      // that is the shape the tests exercised.
      if t.is_empty() || t.starts_with('#') {
        continue;
      }
      if let Some(item) = t.strip_prefix("- ") {
        // A trailing `# reason: ...` is the documented convention.
        let id = item.split('#').next().unwrap_or("").trim();
        let id = id.trim_matches(['"', '\'']).trim();
        if !id.is_empty() {
          out.insert(id.to_string());
        }
        continue;
      }
      if !t.is_empty() {
        in_block = false;
      }
    }
  }
  out
}

/// Read an inline `[A, B, C]` list out of a rule's frontmatter.
///
/// Only the inline form, because that is the only form `critic_tool_codes` is
/// written in and the only form v2's `rule_fm_list` is fed here.
fn frontmatter_list(body: &str, key: &str) -> Vec<String> {
  // The inline form: `critic_tool_codes: [SC2086, SC2046]`.
  if let Some(raw) = frontmatter_scalar(body, key) {
    let inner = raw.trim().trim_start_matches('[').trim_end_matches(']');
    return inner
      .split(',')
      .map(|t| t.trim().trim_matches(['"', '\'']).to_string())
      .filter(|t| !t.is_empty())
      .collect();
  }
  // **THE BLOCK FORM IS NOT AN ALTERNATIVE SPELLING, IT IS THE ONE
  // `applies_to` ACTUALLY USES.** Supporting only the inline form read every
  // `applies_to` as absent, and an absent `applies_to` means UNIVERSAL -- so
  // the omission did not fail closed, it made every scoped rule fire on every
  // file. Measured: `IN-EX-TEST-002` (`test/**/*_test.exs`) reporting against
  // a file under `lib/`.
  let mut out = Vec::new();
  let mut lines = body.lines();
  if lines.next().map(|l| l.trim_end()) != Some("---") {
    return out;
  }
  let mut inside = false;
  for line in lines {
    let t = line.trim_end();
    if t == "---" {
      break;
    }
    if t.trim_start() == format!("{key}:") {
      inside = true;
      continue;
    }
    if inside {
      let l = t.trim_start();
      if let Some(item) = l.strip_prefix("- ") {
        let v = item.trim().trim_matches(['"', '\'']).to_string();
        if !v.is_empty() {
          out.push(v);
        }
        continue;
      }
      // Any non-item line at frontmatter level ends the block.
      if !l.is_empty() {
        break;
      }
    }
  }
  out
}

/// A rule's `applies_to` glob as an anchored regex.
///
/// **ANCHORED AS `(^|/)<re>$` SO UMBRELLA LAYOUTS MATCH (ST0038).** A rule
/// declared `lib/**/*.ex` must fire on `apps/control/lib/foo.ex` as well as on
/// `lib/foo.ex`, so the pattern is suffix-anchored rather than rooted.
///
/// Substitution ORDER is the specification and it is why the placeholders
/// exist: `**/` must be consumed before `**`, and `**` before `*`, or a single
/// `*` rewrite eats half of every double.
fn glob_to_regex(glob: &str) -> String {
  let mut g = glob.replace('.', "\\.");
  g = g.replace("**/", "\u{1}");
  g = g.replace("**", "\u{2}");
  g = g.replace('*', "[^/]*");
  g = g.replace('\u{1}', "(.*/)?");
  g = g.replace('\u{2}', ".*");
  format!("(^|/){g}$")
}

/// Does this rule's `applies_to` admit this file?
///
/// **NO `applies_to` MEANS UNIVERSAL, WHICH IS WHY GETTING THE PARSE WRONG IS
/// DANGEROUS IN THE FIRING DIRECTION.** An absent declaration is a rule that
/// applies everywhere; a declaration nobody could read looks identical to one.
/// **`pub` FOR A SECOND CONSUMER: [`crate::modules`] matches a project's
/// source population with the same predicate.** One answer in this estate to
/// "does this path match this glob" -- two would agree on every case anyone
/// tested and diverge on the umbrella layout ST0038 exists for.
pub fn applies_to_file(globs: &[String], file: &Path) -> bool {
  if globs.is_empty() {
    return true;
  }
  let path = file.to_string_lossy();
  globs.iter().any(|g| {
    regex::Regex::new(&glob_to_regex(g))
      .map(|re| re.is_match(&path))
      .unwrap_or(false)
  })
}

/// Dialects whose declaration makes a file one of a language's wherever it
/// sits, and the extensions each one stands for (issue 0536, vc's ruling (A)).
///
/// **BEING A SHELL FILE IS A FACT ABOUT THE FILE, NOT A CHOICE EACH RULE MAKES.**
/// The shell rules declare `bin/*`, `**/*.sh`, `**/*.zsh` and `**/*.bash`, so an
/// extensionless script anywhere but directly inside a directory named `bin` was
/// asked no rule: in this repository, the tracked `.githooks/` and every script
/// nested under `bin/.devbin/`. A file whose shebang names one of these is tested
/// against the SAME globs as though it carried the extension, so each rule's
/// dialect holds exactly as it declares it for named files: `IN-SH-CODE-004`
/// (`**/*.zsh`) reaches zsh scripts and no others, and `IN-SH-CODE-003` (`.sh`,
/// `.bash`) reaches bash and sh scripts and never a zsh one. Bash stands for
/// `.sh` as well as `.bash` because that is the name bash scripts conventionally
/// carry, and the rules already read it that way. No rule file names a shebang.
///
/// **A FILE DECLARES ITS DIALECT BY ITS SHEBANG OR BY A `# shellcheck shell=`
/// DIRECTIVE, AND THIS ONE TABLE SERVES BOTH** (issue 0544). A bash library that
/// is sourced rather than run carries no shebang, so the shebang route left the
/// tracked `bin/.devbin/cmd/shared/*.lib` asked nothing; the directive is how
/// such a file tells shellcheck its dialect, and [`declared_dialect`] takes the
/// same declaration.
const DIALECTS: &[(&str, &str, &[&str])] = &[
  ("shell", "sh", &["sh"]),
  ("shell", "bash", &["bash", "sh"]),
  ("shell", "zsh", &["zsh"]),
];

/// The interpreter a file's first line names, by its last path component:
/// `#!/bin/bash` and `#!/usr/bin/env bash` are both `bash`. `env`'s own options
/// and `NAME=value` assignments are passed over, so `#!/usr/bin/env -S bash -e`
/// is `bash`. `None` when the first line is not a shebang.
fn shebang_interpreter(text: &str) -> Option<&str> {
  let first = text.lines().next()?;
  let mut words = first.strip_prefix("#!")?.split_whitespace();
  let program = words.next()?.rsplit('/').next()?;
  if program != "env" {
    return Some(program);
  }
  words
    .find(|w| !w.starts_with('-') && !w.contains('='))
    .and_then(|w| w.rsplit('/').next())
}

/// The dialect a `# shellcheck shell=<dialect>` directive names, read where
/// shellcheck reads one: in the comment block at the top of the file, before
/// the first command (issue 0544). `None` when that block names no shell.
fn directive_dialect(text: &str) -> Option<&str> {
  text
    .lines()
    .map(str::trim_start)
    .take_while(|l| l.is_empty() || l.starts_with('#'))
    .find_map(|l| {
      let rest = l
        .trim_start_matches('#')
        .trim_start()
        .strip_prefix("shellcheck")?;
      rest
        .split_whitespace()
        .find_map(|w| w.strip_prefix("shell="))
    })
}

/// The dialect a file declares: its `# shellcheck shell=` directive where it
/// has one, because shellcheck gives that precedence over the shebang, and
/// otherwise the interpreter its shebang names.
fn declared_dialect(text: &str) -> Option<&str> {
  directive_dialect(text).or_else(|| shebang_interpreter(text))
}

/// Does this rule reach this file? By its `applies_to` globs, or, for a file
/// that declares one of the language's dialects by its shebang or its
/// `# shellcheck shell=` directive, by the same globs tested with that
/// dialect's extensions appended ([`DIALECTS`]). The declaration is read from
/// the bytes the run judges, so under `--staged` it is the staged file's.
fn admits(globs: &[String], path: &Path, text: &str, lang: &str) -> bool {
  if applies_to_file(globs, path) {
    return true;
  }
  let Some(interpreter) = declared_dialect(text) else {
    return false;
  };
  DIALECTS
    .iter()
    .filter(|(l, i, _)| *l == lang && *i == interpreter)
    .flat_map(|(_, _, extensions)| extensions.iter())
    .any(|extension| {
      let mut as_named = path.as_os_str().to_os_string();
      as_named.push(format!(".{extension}"));
      applies_to_file(globs, Path::new(&as_named))
    })
}

/// Drive `shellcheck` for one rule over one file.
///
/// **THE RULE'S DECLARED CODES SELECT WHICH FINDINGS ARE ITS BUSINESS.** Without
/// that filter every shellcheck-armed rule would claim every shellcheck finding,
/// so two rules would each report the whole file.
///
/// **NO `--enable`, NO `--severity`, NO `--shell`.** A flag that changes what
/// the tool SEES is the runner's judgement, never a rule file's -- v2 records
/// `IN-RS-CODE-001` as the case that proves it, where the remedy is the ABSENCE
/// of a flag.
///
/// **DEDUPED ON THE LINE, matching the grep path.** shellcheck reports per
/// COLUMN, so one line carrying two defects this rule owns arrives twice and
/// renders as the same line printed twice -- two identical lines read as two
/// defects and any count taken off them overstates.
///
/// **IT READS `read` AND REPORTS `named`, AND THE TWO DIFFER ONLY UNDER
/// `--staged`** (issue 0537): there `read` is a same-named copy of the STAGED
/// bytes ([`Copies`]), and every finding names the staged path, never the copy.
fn shellcheck_findings(
  read: &Path,
  named: &Path,
  text: &str,
  rule_id: &str,
  severity: Severity,
  codes: &[String],
) -> (Vec<Finding>, bool) {
  if codes.is_empty() {
    return (Vec::new(), false);
  }
  let Ok(out) = std::process::Command::new("shellcheck")
    .arg("--format=gcc")
    .arg(read)
    .output()
  else {
    // **A TOOL THAT WILL NOT LAUNCH IS NOT A FILE THE TOOL DECLINED.**
    // `tool_available` has already answered that question for the whole run and
    // reports it as `ToolAbsent`; claiming a decline here would name the file
    // for a fault that has nothing to do with it.
    return (Vec::new(), false);
  };
  // **AN EXIT OTHER THAN 0 OR 1, OR A KILL BY SIGNAL, IS THE TOOL FAILING ON
  // THIS FILE** (issue I96a91ad). shellcheck exits 2 for a file that it could
  // not process, 3 for bad syntax in its invocation and 4 for a bad option
  // value, and a signal gives no exit code. None of these means findings, and
  // stdout is then empty or partial, so a read of stdout alone reads the file
  // as clean. The file is declined, as a refused file is: the census names it
  // and does not count it as asked.
  if !matches!(out.status.code(), Some(0 | 1)) {
    return (Vec::new(), true);
  }
  let stdout = String::from_utf8_lossy(&out.stdout);
  if shellcheck_declined(&stdout) {
    return (Vec::new(), true);
  }
  let mut seen: BTreeSet<usize> = BTreeSet::new();
  let mut findings = Vec::new();
  for line in stdout.lines() {
    if !codes.iter().any(|c| line.contains(&format!("[{c}]"))) {
      continue;
    }
    // `--format=gcc` is `file:line:col: severity: message [SCxxxx]`.
    let Some(line_no) = line
      .split(':')
      .nth(1)
      .and_then(|n| n.trim().parse::<usize>().ok())
    else {
      continue;
    };
    if !seen.insert(line_no) {
      continue;
    }
    let content = text.lines().nth(line_no - 1).unwrap_or_default();
    findings.push(Finding {
      rule_id: rule_id.to_string(),
      severity,
      path: named.to_path_buf(),
      line_no,
      line: truncate_content(content),
    });
  }
  (findings, false)
}

/// Did shellcheck DECLINE to analyse this file, rather than analyse it and find
/// nothing?
///
/// **THE DISCRIMINATOR IS AN `error`-SEVERITY `SC10xx`, WHICH IS THE FAMILY
/// THAT ABORTS THE ANALYSIS.** `SC1071` is the zsh refusal -- *ShellCheck only
/// supports sh/bash/dash/ksh* -- and `SC1072`/`SC1073` are *couldn't parse
/// this*; in every case the tool stopped and the rest of the file was never
/// read. The other `SC10xx` codes a run meets, `SC1090` and `SC1091` (a sourced
/// file it will not follow), arrive as `note` or `warning` and are NOT a
/// decline: the analysis completed, one branch of it unresolved.
///
/// **AT EXIT 1 IT IS KEYED ON THE OUTPUT, BECAUSE THE EXIT CODE CANNOT TELL
/// THE TWO APART.** shellcheck exits 1 both for *here are your findings* and
/// for *I refused this file*; the severity and the code can tell them apart,
/// and they are in the tool's own words. The exits that never mean findings
/// (2, 3, 4 and a kill by signal) are read by `shellcheck_findings` before
/// this runs (issue I96a91ad).
fn shellcheck_declined(stdout: &str) -> bool {
  stdout.lines().any(|line| {
    line.contains(": error: ")
      && line
        .rsplit_once('[')
        .and_then(|(_, tail)| tail.strip_suffix(']'))
        .is_some_and(|code| code.starts_with("SC10"))
  })
}

/// Is a named critic tool on this machine?
///
/// **IT ASKS THE OPERATING SYSTEM RATHER THAN READING `$PATH`, AND THAT IS
/// AC-11.3 RATHER THAN A STYLE CHOICE.** The first version walked
/// `env::var("PATH")` by hand, which made `no_intent_home` fail with
/// `critic.rs: reads $PATH` -- the shipped surface reads exactly one
/// environment variable and that test says a further read needs an hv ruling
/// and a row in `ALLOWED`, not a quiet addition. **I refused an ext-rule-pack
/// resolver on that same wall and deleted the module rather than allowlist
/// through it, then walked into it here myself** (found by ic, 2026-08-20).
///
/// **NO RULING IS NEEDED, BECAUSE THE READ WAS NEVER REQUIRED.** A child
/// process inherits `PATH` whether or not the parent looks at it, so spawning
/// resolves the tool without the surface reading anything.
///
/// **AND SPAWNING FIXES A SECOND DEFECT IN THE SAME LINE, WHICH IS THE ONE THAT
/// MATTERED (ic).** The hand-rolled walk tested `candidate.is_file()`, which
/// does not check the executable bit -- so a NON-EXECUTABLE regular file named
/// `shellcheck` anywhere on `PATH` reported the tool AVAILABLE. That feeds the
/// arming census, producing a rule counted ASKED that could never have been
/// asked: **a false clean, and the same shape as the tool-armed rules this
/// module already got wrong once.** The OS enforces the bit; a manual walk has
/// to remember to, and this one did not.
///
/// `.status().is_ok()` tests that the process STARTED, not what it answered --
/// a tool that rejects `--version` is still present, and a non-zero exit is an
/// answer rather than an absence.
///
/// Cost is one spawn per per-file tool. Context is tested BEFORE availability,
/// so a workspace analyser never reaches this: on the current library that is
/// two `shellcheck` probes on a `critic shell` run and none on any other.
fn tool_available(tool: &str) -> bool {
  // The first word only: `cargo clippy` is available iff `cargo` is.
  let exe = tool.split_whitespace().next().unwrap_or(tool);
  std::process::Command::new(exe)
    .arg("--version")
    .stdout(std::process::Stdio::null())
    .stderr(std::process::Stdio::null())
    .status()
    .is_ok()
}

/// Classify one rule on both axes, and collect its patterns if it has any.
///
/// The last value says whether any line of the rule's proxy was refused
/// (issue 0328): a mixed block runs its simple lines AND reports the rest, where
/// it used to drop the refusal whenever one line survived.
fn classify(body: &str) -> (Arming, Disposition, String, Vec<String>, bool) {
  if let Some(tool) = frontmatter_scalar(body, "critic_tool") {
    let ctx = frontmatter_scalar(body, "critic_tool_context").unwrap_or_else(|| "per-file".into());
    // **CONTEXT IS TESTED BEFORE AVAILABILITY AND THE ORDER IS THE RULING.**
    // Reporting `tool-absent` for a workspace analyser during a per-file run
    // states a fact about the host in answer to a question about the
    // invocation, and the reader would go and install something that still
    // would not run. Absence matters in the run that WOULD have used it.
    let disposition = if ctx != "per-file" {
      Disposition::OutOfContext(tool.clone())
    } else if !tool_available(&tool) {
      Disposition::ToolAbsent(tool.clone())
    } else {
      Disposition::Ran
    };
    return (Arming::Armed, disposition, tool, Vec::new(), false);
  }

  let block = extract_greppable_block(body);
  if !block.trim().is_empty() {
    let (patterns, refused) = patterns_from_block(&block);
    if !patterns.is_empty() {
      return (
        Arming::Armed,
        Disposition::Ran,
        "grep".into(),
        patterns,
        refused,
      );
    }
    return (
      Arming::Unrunnable,
      Disposition::NotApplicable,
      "-".into(),
      Vec::new(),
      true,
    );
  }

  if body
    .to_lowercase()
    .contains("no greppable proxy is authoritative")
  {
    (
      Arming::Declared,
      Disposition::NotApplicable,
      "-".into(),
      Vec::new(),
      false,
    )
  } else {
    (
      Arming::Undeclared,
      Disposition::NotApplicable,
      "-".into(),
      Vec::new(),
      false,
    )
  }
}

/// One file a run judges, and where the bytes it judges come from.
#[derive(Debug, Clone)]
pub struct Subject {
  /// The path as the caller named it, or as the index lists it.
  pub path: PathBuf,
  pub held: Held,
}

/// Where a [`Subject`]'s bytes come from.
#[derive(Debug, Clone)]
pub enum Held {
  /// The file at the path, read from disk: `--files`.
  Disk,
  /// The blob the index holds for the path: `--staged` (issue 0537).
  Staged(Vec<u8>),
  /// Staged, and not a file a rule can read: a symlink or a submodule. Named
  /// among the files asked nothing rather than dropped.
  NotAFile,
}

/// The staged set, as the gate sees it: each path the index holds as added or
/// modified, with the bytes the INDEX holds for it (issue 0537).
///
/// **THE BYTES ARE THE INDEX'S, NOT THE WORK TREE'S.** The paths always came from
/// the index -- `git diff --cached` honours `GIT_INDEX_FILE` -- and every file was
/// then read from disk, so the gate judged bytes other than the ones being
/// committed whenever the two differed: after `git add -p`, or after any edit
/// made once a file was staged. Driven on Gtools by gtools-vc (2026-09-23): a
/// violation staged under a clean work tree passed at 0, a clean stage under a
/// dirty work tree was refused at 1, and a staged file missing from the work
/// tree stopped the run at 2. This estate's `commit --only` stages the work
/// tree's bytes, which made the two agree and hid it.
///
/// **ONE SNAPSHOT OF THE INDEX.** `diff --raw` names each path WITH its staged
/// blob, and the blobs are read by id through one `cat-file --batch`, so no path
/// is paired with bytes from a later index.
///
/// `--diff-filter=ACM` deliberately: a DELETED file cannot be critiqued.
/// `--no-renames`, so a file renamed and edited is listed ADDED at its new path;
/// with rename detection it was `R`, the filter dropped it, and it was committed
/// unexamined.
pub fn staged_subjects() -> Result<Vec<Subject>, CriticError> {
  use std::os::unix::ffi::OsStrExt;
  let out = std::process::Command::new("git")
    .args([
      "diff",
      "--cached",
      "--raw",
      "-z",
      "--no-abbrev",
      "--no-renames",
      "--diff-filter=ACM",
    ])
    .output()
    .map_err(|e| CriticError::Index(format!("cannot run git: {e}")))?;
  if !out.status.success() {
    return Err(CriticError::Index(
      "`git diff --cached` failed\n  remedy: run this inside a git repository".into(),
    ));
  }
  // `:<old mode> <new mode> <old id> <new id> <status>` NUL `<path>` NUL, per path.
  let mut subjects = Vec::new();
  let mut wanted: Vec<(usize, String)> = Vec::new();
  let mut fields = out.stdout.split(|b| *b == 0).filter(|f| !f.is_empty());
  while let Some(meta) = fields.next() {
    let meta = String::from_utf8_lossy(meta);
    let parts: Vec<&str> = meta.trim_start_matches(':').split(' ').collect();
    let (Some(mode), Some(id), Some(path)) = (parts.get(1), parts.get(3), fields.next()) else {
      return Err(CriticError::Index(format!(
        "`git diff --cached --raw` printed a record this runner cannot read: `{meta}`"
      )));
    };
    let path = PathBuf::from(std::ffi::OsStr::from_bytes(path));
    // 100644 and 100755 are files; 120000 is a symlink and 160000 a submodule,
    // whose staged object is a link target or a commit rather than text.
    if mode.starts_with("100") {
      wanted.push((subjects.len(), (*id).to_string()));
      subjects.push(Subject {
        path,
        held: Held::Staged(Vec::new()),
      });
    } else {
      subjects.push(Subject {
        path,
        held: Held::NotAFile,
      });
    }
  }
  let blobs = read_blobs(wanted.iter().map(|(_, id)| id.as_str()))?;
  // A short answer would leave a file judged as EMPTY, which reads as clean.
  if blobs.len() != wanted.len() {
    return Err(CriticError::Index(format!(
      "git cat-file --batch answered {} of the {} staged blobs asked for",
      blobs.len(),
      wanted.len()
    )));
  }
  for ((at, _), bytes) in wanted.into_iter().zip(blobs) {
    if let Some(subject) = subjects.get_mut(at) {
      subject.held = Held::Staged(bytes);
    }
  }
  Ok(subjects)
}

/// The blobs these ids name, in order, through one `git cat-file --batch`.
fn read_blobs<'a>(ids: impl Iterator<Item = &'a str>) -> Result<Vec<Vec<u8>>, CriticError> {
  use std::io::Write;
  let request: String = ids.map(|id| format!("{id}\n")).collect();
  if request.is_empty() {
    return Ok(Vec::new());
  }
  let cannot = |e: std::io::Error| CriticError::Index(format!("cannot read the staged blobs: {e}"));
  let mut child = std::process::Command::new("git")
    .args(["cat-file", "--batch"])
    .stdin(std::process::Stdio::piped())
    .stdout(std::process::Stdio::piped())
    .stderr(std::process::Stdio::piped())
    .spawn()
    .map_err(cannot)?;
  let mut stdin = child
    .stdin
    .take()
    .ok_or_else(|| CriticError::Index("git cat-file was started without a stdin".into()))?;
  // Written from a thread: the reply streams while the request is still being
  // written, and a large staged set would fill both pipes if either side waited.
  let writer = std::thread::spawn(move || stdin.write_all(request.as_bytes()));
  let out = child.wait_with_output().map_err(cannot)?;
  writer
    .join()
    .map_err(|_| CriticError::Index("the request to git cat-file was abandoned".into()))?
    .map_err(cannot)?;
  if !out.status.success() {
    return Err(CriticError::Index(format!(
      "git cat-file --batch failed: {}",
      String::from_utf8_lossy(&out.stderr).trim()
    )));
  }
  parse_batch(&out.stdout)
}

/// `<id> blob <size>` LF `<size bytes>` LF, per object requested.
fn parse_batch(mut rest: &[u8]) -> Result<Vec<Vec<u8>>, CriticError> {
  let mut blobs = Vec::new();
  while !rest.is_empty() {
    let bad = |what: &str| CriticError::Index(format!("git cat-file --batch answered {what}"));
    let eol = rest
      .iter()
      .position(|b| *b == b'\n')
      .ok_or_else(|| bad("a header with no end"))?;
    let header = String::from_utf8_lossy(rest.get(..eol).unwrap_or_default()).to_string();
    let mut words = header.split(' ');
    let (Some(_), Some("blob"), Some(size)) = (words.next(), words.next(), words.next()) else {
      return Err(bad(&format!(
        "`{header}` where a staged blob was asked for"
      )));
    };
    let size: usize = size
      .parse()
      .map_err(|_| bad(&format!("a size it cannot read in `{header}`")))?;
    let start = eol + 1;
    let blob = rest
      .get(start..start + size)
      .ok_or_else(|| bad("fewer bytes than its header claims"))?;
    blobs.push(blob.to_vec());
    rest = rest.get(start + size + 1..).unwrap_or_default();
  }
  Ok(blobs)
}

/// One subject's bytes as the run holds them, read once.
struct Text {
  path: PathBuf,
  text: String,
  staged: bool,
}

/// Same-named copies of STAGED files, for a tool that reads a file rather than
/// bytes (issue 0537, vc's ruling).
///
/// **THE TOOL JUDGES THE HELD BYTES UNDER THE FILE'S OWN NAME, BECAUSE THE NAME
/// CAN DECIDE THE ANSWER.** shellcheck takes a shebang-less `t.bash`'s dialect
/// from its extension: as a file it is analysed as bash, and on stdin as an
/// unknown shell, which adds `SC2148`. Stdin agreed only because no armed rule
/// claims a code the name decides, and it would diverge silently the day one
/// did; a copy carrying the same basename agrees by construction. Each copy sits
/// in its own slot of one private directory, so two staged files with one
/// basename never share a name, and the directory goes when the run does.
#[derive(Default)]
struct Copies {
  dir: Option<tempfile::TempDir>,
  made: std::collections::BTreeMap<PathBuf, PathBuf>,
}

impl Copies {
  fn of(&mut self, t: &Text) -> Result<PathBuf, CriticError> {
    if let Some(copy) = self.made.get(&t.path) {
      return Ok(copy.clone());
    }
    let fail = |source: std::io::Error| CriticError::Copy {
      path: t.path.clone(),
      source,
    };
    let held = match self.dir.take() {
      Some(held) => held,
      None => tempfile::Builder::new()
        .prefix("intent-critic-")
        .tempdir()
        .map_err(fail)?,
    };
    let dir = held.path().to_path_buf();
    self.dir = Some(held);
    let slot = dir.join(self.made.len().to_string());
    std::fs::create_dir(&slot).map_err(fail)?;
    let copy = slot.join(
      t.path
        .file_name()
        .unwrap_or_else(|| std::ffi::OsStr::new("staged")),
    );
    std::fs::write(&copy, &t.text).map_err(fail)?;
    self.made.insert(t.path.clone(), copy.clone());
    Ok(copy)
  }
}

/// Run the mechanical critic for one language over an explicit file list.
///
/// **THE FILE LIST IS EXPLICIT AND THERE IS NO DEFAULT SCAN.** v2 scans nothing
/// unless `--files` or `--staged` is given, and that is right: a critic that
/// walks the tree when asked nothing turns a gate into a whole-repo audit at
/// every commit, and the operator who wanted one file gets a wall.
/// **`disabled` IS APPLIED BEFORE CLASSIFICATION, NOT AFTER MATCHING**, so a
/// disabled rule contributes no census row at all. Filtering findings instead
/// would leave the rule counted as ASKED, and the census would then report a
/// question this run deliberately did not put -- the exact defect the two-axis
/// census exists to prevent, arriving through the opt-out.
/// Is this file part of a rule library: a `RULE.md`, or a file in the directory
/// of one?
///
/// **A RULE LIBRARY IS KNOWN BY WHAT IT HOLDS, NOT BY WHERE IT IS.** The
/// critic contract (`intent/docs/critics.md`, "a file of the Intent rule
/// library itself") names the library by what it is. The gate runs the `intent`
/// on `PATH`, and the library that binary loads is its own install. So a
/// checkout that edits the library, a worktree or a clone, is under no root the
/// run loaded, and a path test alone linted its rule examples and refused its
/// commits.
fn beside_a_rule(path: &Path) -> bool {
  path.file_name().is_some_and(|n| n == "RULE.md")
    || path
      .parent()
      .is_some_and(|dir| dir.join("RULE.md").is_file())
}

pub fn run(
  lib: &Library,
  lang: &str,
  subjects: &[Subject],
  severity_min: Severity,
  disabled: &BTreeSet<String>,
) -> Result<Report, CriticError> {
  let all = lib.rules()?;
  let mut census = Vec::new();
  let mut findings = Vec::new();
  let mut refused: BTreeSet<String> = BTreeSet::new();

  // Read each candidate file ONCE rather than once per rule. Twelve armed rules
  // against a staged set is twelve reads of the same bytes otherwise, and the
  // gate runs on every commit.
  // A STAGED file of a rule library, under the library this run loaded or beside
  // a `RULE.md` in any checkout, is one of its rules' own examples: a fixture,
  // not the project's code. So the gate skips and names it. A file named with
  // `--files` was asked for and is read.
  let library_roots: Vec<PathBuf> = [Some(lib.canon_root()), lib.ext_root()]
    .into_iter()
    .flatten()
    .filter_map(|root| std::fs::canonicalize(root).ok())
    .collect();
  let mut skipped_library: Vec<String> = Vec::new();
  let mut unasked: BTreeSet<String> = BTreeSet::new();
  let mut contents: Vec<Text> = Vec::new();
  for s in subjects {
    let staged = !matches!(s.held, Held::Disk);
    let under_library = staged
      && (beside_a_rule(&s.path)
        || std::fs::canonicalize(&s.path)
          .map(|real| library_roots.iter().any(|root| real.starts_with(root)))
          .unwrap_or(false));
    if under_library {
      skipped_library.push(s.path.display().to_string());
      continue;
    }
    // **A FILE THAT IS NOT UTF-8 IS NOT READ, AND THAT IS NOT AN ERROR.** A
    // staged binary is an ordinary thing to commit and refusing the whole run
    // over one would make the gate unusable; a rule cannot match bytes it cannot
    // read. It is named among the files asked nothing (issue 0536), where it was
    // once counted among the files a clean verdict covered.
    let text = match &s.held {
      Held::Disk => match std::fs::read_to_string(&s.path) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::InvalidData => None,
        Err(source) => {
          return Err(CriticError::Read {
            path: s.path.clone(),
            source,
          });
        }
      },
      Held::Staged(bytes) => std::str::from_utf8(bytes).ok().map(str::to_string),
      Held::NotAFile => None,
    };
    match text {
      Some(text) => contents.push(Text {
        path: s.path.clone(),
        text,
        staged,
      }),
      None => {
        unasked.insert(s.path.display().to_string());
      }
    }
  }
  // The files some rule this run put was asked of: what a clean verdict covers.
  let mut asked: BTreeSet<PathBuf> = BTreeSet::new();
  let mut copies = Copies::default();

  for rule in all
    .iter()
    .filter(|r| r.language == lang && !disabled.contains(&r.id))
  {
    let Some((_, body)) = lib.show(&rule.id)? else {
      continue;
    };
    let (arming, mut disposition, by, patterns, partly_refused) = classify(&body);
    let mut declined: Vec<String> = Vec::new();

    // A mixed block ran its simple lines, and its refused ones are reported as
    // well rather than dropped (issue 0328).
    if arming == Arming::Unrunnable || partly_refused {
      refused.insert(rule.id.clone());
    }

    // **A NON-ACTIVE RULE STILL APPEARS IN THE CENSUS AND NEVER FIRES, WHICH IS
    // v2'S SHAPE AND IS DELIBERATE TO PRESERVE.** `critic_arming_census` does
    // not read `status` while `critic_apply_rule` does, so a retired rule is
    // counted among what COULD be asked and is not asked. Reproduced rather
    // than tidied: the census is a statement about the library, and dropping
    // the row would quietly shrink the denominator every reader is comparing
    // against. All 64 rules are `active` today, so this arm has no live
    // population.
    let active = frontmatter_scalar(&body, "status")
      .map(|v| v == "active")
      .unwrap_or(true);

    // **`applies_to` IS A PER-FILE FILTER, SO IT CANNOT LIVE IN `classify`.**
    // An absent declaration means UNIVERSAL, which is why failing to read one
    // fires the rule everywhere rather than nowhere -- the dangerous direction.
    // A file's shebang can admit it as well (issue 0536): see `admits`.
    let globs = frontmatter_list(&body, "applies_to");
    let applicable: Vec<&Text> = contents
      .iter()
      .filter(|t| admits(&globs, &t.path, &t.text, lang))
      .collect();

    // **A TOOL-ARMED RULE MUST ACTUALLY RUN ITS TOOL, OR THE CENSUS LIES.**
    // The first version of this module classified these `armed`/`ran` and then
    // produced no findings, because the finding loop below is gated on having
    // grep patterns. **The census output was byte-identical to v2's, so a
    // parity check on the REPORT passed while the ACT diverged** -- two rules
    // counted as ASKED that were never put. That is this command's founding
    // defect arriving through the one path that looks like success.
    if active && disposition == Disposition::Ran && patterns.is_empty() && by != "grep" && by != "-"
    {
      // **AN EMPTY SEVERITY DEFAULTS TO `warning`; A NON-EMPTY ONE THAT DOES
      // NOT PARSE IS AN ERROR.** v2 defaults the empty case the same way. The
      // two are not the same state: nothing declared is an omission with an
      // obvious reading, whereas `severity: crticial` is a broken rule that
      // would silently rank below every filter (IN-AG-NO-SILENT-001).
      let severity = if rule.severity.trim().is_empty() {
        Severity::Warning
      } else {
        Severity::parse(&rule.severity).ok_or_else(|| CriticError::Uncompilable {
          rule_id: rule.id.clone(),
          detail: format!("severity `{}` is not one this build knows", rule.severity),
        })?
      };
      let codes = frontmatter_list(&body, "critic_tool_codes");
      match by.as_str() {
        "shellcheck" => {
          if severity.clears(severity_min) {
            let mut read_any = false;
            for t in &applicable {
              // Under `--staged` the tool reads a same-named copy of the staged
              // bytes, never the work tree's file (issue 0537).
              let read = if t.staged {
                copies.of(t)?
              } else {
                t.path.clone()
              };
              let (hits, refused_file) =
                shellcheck_findings(&read, &t.path, &t.text, &rule.id, severity, &codes);
              findings.extend(hits);
              if refused_file {
                declined.push(t.path.display().to_string());
              } else {
                read_any = true;
                asked.insert(t.path.clone());
              }
            }
            // **THE CENSUS ROW IS AMENDED BY WHAT THE RUN ACTUALLY DID.**
            // `classify` decides a disposition from the RULE alone, before any
            // file is known, and a decline is a property of the file -- so a
            // disposition that is never revisited can only report the intent.
            // **AND ONLY A RULE THAT READ NOTHING IS NOT ASKED** (issue 0581):
            // a rule that read one file of two was asked, and says which file
            // it was declined on.
            if !declined.is_empty() && !read_any {
              disposition = Disposition::ToolDeclined;
            }
          }
        }
        // **A TOOL THIS RUNNER DOES NOT DRIVE IS OUT OF CONTEXT** (issue
        // Ib2cecb7): reported, never counted as asked, and never a refusal.
        // **Clippy is one of those tools in a per-file run, and no arm pretends
        // otherwise** (issue 0339): this run cannot compile a workspace. **This
        // arm has no live population**: every clippy rule declares `workspace`
        // context and is dispositioned before this match, and shellcheck has
        // its own arm.
        _ => {
          disposition = Disposition::OutOfContext(by.clone());
        }
      }
    }

    if active && disposition == Disposition::Ran && !patterns.is_empty() {
      // **AN EMPTY SEVERITY DEFAULTS TO `warning`; A NON-EMPTY ONE THAT DOES
      // NOT PARSE IS AN ERROR.** v2 defaults the empty case the same way. The
      // two are not the same state: nothing declared is an omission with an
      // obvious reading, whereas `severity: crticial` is a broken rule that
      // would silently rank below every filter (IN-AG-NO-SILENT-001).
      let severity = if rule.severity.trim().is_empty() {
        Severity::Warning
      } else {
        Severity::parse(&rule.severity).ok_or_else(|| CriticError::Uncompilable {
          rule_id: rule.id.clone(),
          detail: format!("severity `{}` is not one this build knows", rule.severity),
        })?
      };
      if severity.clears(severity_min) {
        // **MULTI-PATTERN UNION, DEDUPED ON (file, line) WITHIN THE RULE.**
        // v2 accumulates every pattern's hits and `sort -u`s them, so two
        // patterns of the SAME rule striking one line report once. Across
        // rules they still both report, because two rules objecting to one
        // line is two facts rather than a duplicate -- which is why the key
        // is scoped to this rule and reset below.
        let mut hits: BTreeSet<(PathBuf, usize)> = BTreeSet::new();
        for pat in &patterns {
          // **THE ENGINE IS THE RUST `regex` CRATE, WHATEVER THE PROXY LINE'S
          // FLAGS SAID** (its comment named "ERE" until issue 0677). v2 ran
          // `grep -nE "$pattern" "$file"` and discarded the proxy's own flags
          // and path arguments, so this reads the pattern alone, with no flag
          // of the line's, and never as BRE. It is not POSIX ERE: the crate
          // reads `\s`, `\w` and `\b` as classes and word boundaries, inside a
          // bracket too, where a POSIX grep reads a backslash. A proxy pattern
          // is therefore judged by this crate's dialect, and a rule whose
          // pattern relies on POSIX bracket reading is read differently here.
          let re = regex::Regex::new(pat).map_err(|e| CriticError::Uncompilable {
            rule_id: rule.id.clone(),
            detail: e.to_string(),
          })?;
          for t in &applicable {
            for (i, line) in t.text.lines().enumerate() {
              if re.is_match(line) {
                hits.insert((t.path.clone(), i + 1));
              }
            }
          }
        }
        asked.extend(applicable.iter().map(|t| t.path.clone()));
        for (path, line_no) in hits {
          let line = applicable
            .iter()
            .find(|t| t.path == path)
            .and_then(|t| t.text.lines().nth(line_no - 1))
            .unwrap_or_default();
          findings.push(Finding {
            rule_id: rule.id.clone(),
            severity,
            path,
            line_no,
            line: truncate_content(line),
          });
        }
      }
    }

    census.push(CensusRow {
      rule_id: rule.id.clone(),
      arming,
      disposition,
      by,
      declined,
    });
  }

  let disabled: BTreeSet<String> = all
    .iter()
    .filter(|r| r.language == lang && disabled.contains(&r.id))
    .map(|r| r.id.clone())
    .collect();

  // A file read as text that no rule this run put was asked of is named with the
  // rest (issue 0536): a rule whose severity the minimum filtered out, or whose
  // tool declined the file, did not ask it anything.
  for t in &contents {
    if !asked.contains(&t.path) {
      unasked.insert(t.path.display().to_string());
    }
  }

  Ok(Report {
    lang: lang.to_string(),
    findings,
    census,
    refused: refused.into_iter().collect(),
    disabled: disabled.into_iter().collect(),
    skipped_library: {
      skipped_library.sort();
      skipped_library
    },
    unasked: unasked.into_iter().collect(),
    files_asked: asked.len(),
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  // ---- the injection boundary -------------------------------------------
  //
  // **THESE ARE THE MOST LOAD-BEARING TESTS IN THE FILE.** `proxy_is_simple`
  // decides which strings from a markdown file this runner will execute as a
  // pattern. Every refusal below is a shape that was refused for a reason, and
  // relaxing any of them is a decision that belongs to ST0039 rather than to
  // whoever is making a rule fire today.

  #[test]
  fn the_documented_shape_is_admitted() {
    assert!(proxy_is_simple("grep -rnE 'Process\\.sleep\\(' test/"));
    assert!(proxy_is_simple("grep -rn 'def user_fixture' test/"));
    assert!(proxy_is_simple("grep 'plain'"));
    assert!(proxy_is_simple("grep --include=*.ex -rn 'x' lib/"));
    // Leading and trailing whitespace is the block's indentation, not content.
    assert!(proxy_is_simple("  grep -rnE 'x' lib/  "));
  }

  #[test]
  fn context_flags_are_refused_because_the_neighbouring_line_is_the_point() {
    // A rule whose violation is the ABSENCE of an adjacent justification cannot
    // be proxied at all. Admitting -A/-B would let such a rule half-fire and
    // report the construct while never evaluating the condition.
    assert!(!proxy_is_simple("grep -A2 'x' lib/"));
    assert!(!proxy_is_simple("grep -B5 'x' lib/"));
    assert!(!proxy_is_simple("grep -rnA 2 'x' lib/"));
  }

  #[test]
  fn inverting_and_listing_flags_are_refused() {
    // -L and -v inverate the match; -l/-c/-o change what a "hit" IS, so a
    // finding's line number would stop meaning what the renderer prints.
    for line in [
      "grep -v 'x' lib/",
      "grep -L 'x' lib/",
      "grep -l 'x' lib/",
      "grep -c 'x' lib/",
      "grep -o 'x' lib/",
      "grep -w 'x' lib/",
      "grep -x 'x' lib/",
    ] {
      assert!(!proxy_is_simple(line), "should refuse: {line}");
    }
  }

  #[test]
  fn a_pipeline_cannot_arrive_disguised_as_an_argument() {
    // This is the injection case proper: everything here parses as "grep, a
    // pattern, some args" to a lazy reader.
    for line in [
      "grep -rn 'x' lib/ | xargs rm",
      "grep -rn 'x' lib/; rm -rf /",
      "grep -rn 'x' lib/ && curl evil",
      "grep -rn 'x' $(echo lib)",
      "grep -rn 'x' `echo lib`",
      "grep -rn 'x' lib/ > /dev/null",
    ] {
      assert!(!proxy_is_simple(line), "should refuse: {line}");
    }
  }

  #[test]
  fn a_line_that_is_not_a_grep_is_not_a_candidate() {
    assert!(!proxy_is_simple(""));
    assert!(!proxy_is_simple("   "));
    assert!(!proxy_is_simple("# a comment"));
    assert!(!proxy_is_simple("rg -n 'x' lib/"));
    // `grepfoo` is not `grep`: the command must end at whitespace.
    assert!(!proxy_is_simple("grepfoo 'x'"));
    // No quoted pattern at all.
    assert!(!proxy_is_simple("grep -rn lib/"));
  }

  // ---- applies_to, the scoping regression --------------------------------

  #[test]
  fn a_test_scoped_rule_does_not_fire_on_lib_code() {
    // **THE REGRESSION THIS FILE EXISTS FOR.** The first version of this module
    // read only inline frontmatter lists, so every block-form `applies_to` read
    // as ABSENT -- and absent means UNIVERSAL. It did not fail closed; it made
    // every scoped rule fire on every file. Caught by diffing against v2, which
    // reported one finding where this reported two.
    let globs = vec!["test/**/*_test.exs".to_string()];
    assert!(!applies_to_file(&globs, Path::new("/tmp/x/lib/fixture.ex")));
    assert!(applies_to_file(
      &globs,
      Path::new("/tmp/x/test/demo_test.exs")
    ));
  }

  #[test]
  fn a_glob_matches_umbrella_layouts_as_well_as_top_level() {
    // ST0038: `lib/**/*.ex` must fire on `apps/control/lib/foo.ex`, which is
    // why the regex is suffix-anchored rather than rooted.
    let globs = vec!["lib/**/*.ex".to_string()];
    assert!(applies_to_file(&globs, Path::new("lib/foo.ex")));
    assert!(applies_to_file(
      &globs,
      Path::new("apps/control/lib/foo.ex")
    ));
    assert!(applies_to_file(&globs, Path::new("lib/deep/nested/foo.ex")));
    assert!(!applies_to_file(&globs, Path::new("test/foo.ex")));
    // A single `*` is one path component, so it must not cross a slash.
    let one = vec!["lib/*.ex".to_string()];
    assert!(one.len() == 1 && applies_to_file(&one, Path::new("lib/foo.ex")));
    assert!(!applies_to_file(&one, Path::new("lib/deep/foo.ex")));
  }

  #[test]
  fn no_applies_to_means_universal() {
    assert!(applies_to_file(&[], Path::new("anything/at/all.txt")));
  }

  /// Issue 0536: a shebang names its interpreter by its last path component,
  /// through `env` and past env's own options and assignments.
  #[test]
  fn a_shebang_names_its_interpreter_through_env_and_past_its_options() {
    assert_eq!(shebang_interpreter("#!/bin/bash\necho\n"), Some("bash"));
    assert_eq!(shebang_interpreter("#!/usr/bin/env bash\n"), Some("bash"));
    assert_eq!(shebang_interpreter("#! /bin/sh -e\n"), Some("sh"));
    assert_eq!(
      shebang_interpreter("#!/usr/bin/env -S zsh -f\n"),
      Some("zsh")
    );
    assert_eq!(
      shebang_interpreter("#!/usr/bin/env LC_ALL=C bash\n"),
      Some("bash")
    );
    assert_eq!(shebang_interpreter("echo first\n#!/bin/bash\n"), None);
    assert_eq!(shebang_interpreter(""), None);
  }

  /// Issue 0544: a file with no shebang declares its dialect by a
  /// `# shellcheck shell=` directive in its top comment block, which is where
  /// shellcheck reads one, and the directive outranks a shebang as it does
  /// there.
  #[test]
  fn a_shellcheck_directive_declares_the_dialect_of_a_file_with_no_shebang() {
    assert_eq!(
      declared_dialect("# shellcheck shell=bash\nx=1\n"),
      Some("bash")
    );
    assert_eq!(
      declared_dialect("# lib -- what it is\n#\n# shellcheck shell=sh disable=SC2034\nx=1\n"),
      Some("sh"),
      "the directive sits anywhere in the top comment block, among other directives"
    );
    assert_eq!(
      declared_dialect("#!/usr/bin/env bash\n# shellcheck shell=sh\n"),
      Some("sh"),
      "the directive outranks the shebang"
    );
    assert_eq!(
      declared_dialect("#!/usr/bin/env bash\necho\n"),
      Some("bash")
    );
    // THE CONTROLS: after the first command, and a top block that names none.
    assert_eq!(
      declared_dialect("x=1\n# shellcheck shell=bash\n"),
      None,
      "a directive after the first command declares nothing"
    );
    assert_eq!(declared_dialect("# a plain comment\nx=1\n"), None);
  }

  /// Issue 0536, vc's ruling (A): a script meets each rule's OWN globs under
  /// its dialect's extension, so the dialect every rule declares still holds.
  /// The glob lists are the shipped shell rules' own.
  #[test]
  fn a_shebang_script_meets_each_rules_globs_under_its_dialects_extension() {
    let globs = |g: &[&str]| g.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let quote = globs(&["**/*.sh", "**/*.bash", "**/*.zsh", "bin/*"]); // IN-SH-CODE-001
    let pipefail = globs(&["**/*.sh", "**/*.bash", "bin/*"]); // IN-SH-CODE-003
    let zsh_only = globs(&["**/*.zsh"]); // IN-SH-CODE-004
    let bash = "#!/usr/bin/env bash\necho $x\n";
    let zsh = "#!/bin/zsh\necho $x\n";
    let nested = Path::new("bin/.devbin/cmd/macos");
    let hook = Path::new(".githooks/pre-commit");

    assert!(
      admits(&quote, nested, bash, "shell"),
      "a nested bash script"
    );
    assert!(admits(&quote, hook, bash, "shell"), "a git hook");
    assert!(
      admits(&pipefail, hook, bash, "shell"),
      "bash stands for .bash and .sh"
    );
    assert!(
      !admits(&zsh_only, hook, bash, "shell"),
      "a zsh rule never reaches a bash script"
    );
    assert!(admits(&zsh_only, hook, zsh, "shell"), "and does reach zsh");
    assert!(
      !admits(&pipefail, hook, zsh, "shell"),
      "a bash rule never reaches a zsh script"
    );

    // THE CONTROLS: no shebang, another interpreter, another language.
    assert!(!admits(&quote, hook, "echo $x\n", "shell"), "no shebang");
    assert!(
      !admits(&quote, hook, "#!/usr/bin/env python3\n", "shell"),
      "python is not shell"
    );
    assert!(
      !admits(&globs(&["src/**/*.rs"]), hook, bash, "rust"),
      "only shell has a shebang table"
    );
    assert!(
      admits(&quote, Path::new("x/plant.sh"), "echo\n", "shell"),
      "a file its name admits is unchanged"
    );
    // Issue 0544: a sourced library declares its dialect by its directive.
    let lib = Path::new("bin/.devbin/cmd/shared/clone.lib");
    let directive = "# shellcheck shell=bash\nx=1\n";
    assert!(
      admits(&quote, lib, directive, "shell"),
      "a .lib with the directive"
    );
    assert!(
      !admits(&zsh_only, lib, directive, "shell"),
      "and its dialect still holds"
    );
  }

  /// Issue 0537: a `cat-file --batch` reply is split by the size each header
  /// states, so a blob carrying newlines or a header-shaped line comes back
  /// whole, and a missing or short object is an error rather than an empty file.
  #[test]
  fn a_batch_reply_is_split_by_the_sizes_its_headers_state() {
    let reply = b"aaaa blob 10\nx\ny blob 1\nbbbb blob 0\n\n";
    assert_eq!(
      parse_batch(reply).expect("a well-formed reply"),
      vec![b"x\ny blob 1".to_vec(), Vec::new()]
    );
    assert!(parse_batch(b"cccc missing\n").is_err(), "a missing object");
    assert!(
      parse_batch(b"dddd blob 9\nshort\n").is_err(),
      "fewer bytes than claimed"
    );
  }

  #[test]
  fn a_dot_in_a_glob_is_a_literal_dot() {
    // Without escaping, `*.ex` would match `fooXex`.
    let globs = vec!["lib/*.ex".to_string()];
    assert!(!applies_to_file(&globs, Path::new("lib/fooXex")));
  }

  // ---- the frontmatter readers -------------------------------------------

  #[test]
  fn both_list_forms_are_read() {
    let inline = "---\ncritic_tool_codes: [SC2086, SC2046]\n---\nbody";
    assert_eq!(
      frontmatter_list(inline, "critic_tool_codes"),
      ["SC2086", "SC2046"]
    );
    let block = "---\napplies_to:\n  - \"test/**/*_test.exs\"\n  - \"lib/**/*.ex\"\nstatus: active\n---\nbody";
    assert_eq!(
      frontmatter_list(block, "applies_to"),
      ["test/**/*_test.exs", "lib/**/*.ex"]
    );
    // A key that is absent is an empty list, not a panic.
    assert!(frontmatter_list(inline, "applies_to").is_empty());
  }

  #[test]
  fn the_disabled_list_is_read_in_both_forms_and_ignores_reasons() {
    let inline = "severity_min: warning\ndisabled: [IN-EX-CODE-001, IN-SH-CODE-002]\n";
    let got = parse_disabled(inline);
    assert!(got.contains("IN-EX-CODE-001") && got.contains("IN-SH-CODE-002"));
    // The documented convention is a trailing `# reason: ...` on each entry.
    let block = "disabled:\n  - IN-EX-CODE-001 # reason: legacy module\n  - IN-SH-CODE-002\n";
    let got = parse_disabled(block);
    assert!(
      got.contains("IN-EX-CODE-001"),
      "a trailing reason must not become part of the id"
    );
    assert!(got.contains("IN-SH-CODE-002"));
    assert_eq!(got.len(), 2);
    // An empty list disables nothing -- and must not disable everything.
    assert!(parse_disabled("disabled: []\n").is_empty());
  }

  /// **A COMMENT ON THE KEY LINE MUST NOT DEFEAT THE PARSE EITHER.**
  ///
  /// `disabled:  # which rules, and why` followed by `- ID` lines is the form
  /// every doc showed, and it disabled nothing: not an inline list and not an
  /// empty value, so block mode was never entered. **The failure is silent by
  /// design** -- an empty list is tolerated, deliberately, so the project saw
  /// its commits refused by rules it had opted out of with nothing saying why.
  #[test]
  fn a_comment_on_the_key_line_does_not_defeat_the_block() {
    let documented = "severity_min: warning\ndisabled:  # the rules this project opts out of, and why\n  - IN-EX-TEST-002 # reason: black-box harness\n  - IN-SH-CODE-002\n";
    let got = parse_disabled(documented);
    assert!(
      got.contains("IN-EX-TEST-002") && got.contains("IN-SH-CODE-002"),
      "a comment on the key line must not empty the list: {got:?}"
    );
    assert_eq!(got.len(), 2);

    // The inline form survives a trailing comment too, and a `#` INSIDE the
    // brackets does not truncate the list -- the cut is at the `]`.
    let inline = "disabled: [IN-EX-CODE-001, IN-SH-CODE-002]  # both are legacy\n";
    let got = parse_disabled(inline);
    assert!(got.contains("IN-EX-CODE-001") && got.contains("IN-SH-CODE-002"));
    assert_eq!(got.len(), 2);

    // A key line that is nothing but a comment still opens a block; a key line
    // with a real value still closes one.
    assert!(parse_disabled("disabled: []  # nothing, deliberately\n").is_empty());
  }

  /// **A COMMENT BETWEEN THE KEY AND ITS ITEMS MUST NOT END THE BLOCK.**
  ///
  /// Reported by gtools-vc 2026-09-09 against a real project config. The schema's
  /// own header asks a project to explain each opt-out; a project that wrote that
  /// explanation as a comment block above the items got an EMPTY disabled set, in
  /// silence, because an unknown-or-empty list is tolerated by design. **The only
  /// shape that worked was the one the shipped sample happens to use**, and that
  /// is the only shape the tests exercised.
  #[test]
  fn comments_and_blank_lines_inside_the_block_do_not_end_it() {
    let commented = "disabled:\n  # This suite is a black-box CLI harness: it shells out to\n  # bin/geodica and talks HTTP, so the OTP test rules do not apply.\n\n  - IN-EX-TEST-002 # reason: black-box harness\n  - IN-EX-TEST-005 # reason: black-box harness\n";
    let got = parse_disabled(commented);
    assert!(
      got.contains("IN-EX-TEST-002") && got.contains("IN-EX-TEST-005"),
      "a comment above the items must not terminate the block: {got:?}"
    );
    assert_eq!(got.len(), 2);

    // The terminator is still a real sibling key, not any non-item line.
    let terminated = "disabled:\n  - IN-EX-TEST-002\nseverity_min: warning\n- IN-NOT-A-MEMBER\n";
    let got = parse_disabled(terminated);
    assert!(got.contains("IN-EX-TEST-002"));
    assert!(
      !got.contains("IN-NOT-A-MEMBER"),
      "a list item after a sibling key belongs to no block this parser reads"
    );
  }

  /// **A DECLINE IS NOT A CLEAN RUN, AND THE EXIT CODE CANNOT TELL THEM
  /// APART.** shellcheck exits 1 for *here are your findings* and for *I
  /// refused this file*, so the discriminator is the severity and the code, in
  /// the tool's own words.
  #[test]
  fn shellcheck_declining_a_file_is_told_apart_from_shellcheck_finding_nothing() {
    // The zsh refusal, verbatim from `shellcheck --format=gcc` 0.11.0.
    assert!(shellcheck_declined(
      "probe.zsh:1:1: error: ShellCheck only supports sh/bash/dash/ksh/'busybox sh' scripts. Sorry! [SC1071]\n"
    ));
    // A file it could not parse: it stopped, so the rest was never read.
    assert!(shellcheck_declined(
      "x.sh:4:1: error: Couldn't parse this function. Fix to allow more checks. [SC1073]\n"
    ));

    // Findings are not declines, however many there are.
    assert!(!shellcheck_declined(
      "x.sh:2:9: warning: Use find instead of ls. [SC2012]\nx.sh:3:1: note: Double quote. [SC2086]\n"
    ));
    // A clean run says nothing at all.
    assert!(!shellcheck_declined(""));
    // **THE NEAR MISSES, WHICH ARE THE ONLY REASON THIS FUNCTION IS NOT A
    // SUBSTRING TEST**: the `SC10xx` codes a normal run meets arrive as note or
    // warning, and the analysis COMPLETED with one branch unresolved.
    assert!(!shellcheck_declined(
      "x.sh:3:1: note: Not following: /etc/thing was not specified as input. [SC1091]\n"
    ));
    assert!(!shellcheck_declined(
      "x.sh:3:1: warning: ShellCheck can't follow non-constant source. [SC1090]\n"
    ));
    // An `error` from the finding range is a finding, not a decline.
    assert!(!shellcheck_declined(
      "x.sh:3:1: error: Argument mixes string and array. [SC2145]\n"
    ));
  }

  /// **A FILE THAT SHELLCHECK FAILS ON IS NOT A CLEAN FILE** (issue
  /// I96a91ad). shellcheck exits 2 for a file that it could not process, and 3
  /// or 4 for a bad invocation. None of these exits means findings, and stdout
  /// is then empty, so a runner that reads only stdout reads the file as clean.
  /// A path that does not exist gives exit 2 through the real tool, so this
  /// test needs no stub.
  ///
  /// **IT ASSERTS ON BOTH KINDS OF MACHINE.** Where shellcheck is installed,
  /// the file is declined. Where it is not, the tool does not start, and that is
  /// `ToolAbsent` for the whole run, never a decline of one file.
  #[test]
  fn a_file_shellcheck_fails_on_is_declined_not_read_as_clean() -> std::io::Result<()> {
    let dir = tempfile::tempdir()?;
    let absent = dir.path().join("absent.sh");
    let (findings, declined) = shellcheck_findings(
      &absent,
      &absent,
      "",
      "IN-SH-FIXTURE-001",
      Severity::Warning,
      &["SC2086".to_string()],
    );
    assert!(
      findings.is_empty(),
      "a file that the tool did not read has no findings: {findings:?}"
    );
    assert_eq!(
      declined,
      tool_available("shellcheck"),
      "shellcheck exits 2 on a file that it could not process, so the runner \
       must decline that file and never read it as clean"
    );
    Ok(())
  }

  // ---- the proxy block ----------------------------------------------------

  #[test]
  fn the_block_is_found_only_after_the_marker_inside_detection() {
    let body = "## Detection\n\nSome prose.\n\n```bash\nnot-the-proxy\n```\n\nGreppable proxy:\n\n```bash\ngrep -rn 'yes' lib/\n```\n";
    let block = extract_greppable_block(body);
    assert!(block.contains("grep -rn 'yes' lib/"));
    assert!(
      !block.contains("not-the-proxy"),
      "a fence BEFORE the marker is not a proxy block"
    );
  }

  #[test]
  fn a_later_section_ends_the_search() {
    let body = "## Detection\n\nGreppable proxy:\n\n## Bad\n\n```bash\ngrep -rn 'no' lib/\n```\n";
    assert!(extract_greppable_block(body).trim().is_empty());
  }

  #[test]
  fn a_block_whose_every_line_is_refused_yields_no_patterns() {
    // This is the `unrunnable` arming state, and it drives exit 3.
    //
    // **NO RULE IN THE SHIPPED LIBRARY IS IN THIS STATE -- MEASURED
    // 2026-08-20, ZERO ACROSS ALL FIVE LANGUAGES.** So this arm cannot be
    // exercised by any estate run, and a green over the estate would say
    // nothing about it. That is the reason it is a constructed fixture and the
    // reason the zero is written down here rather than left implicit.
    let (patterns, refused) = patterns_from_block("grep -A2 'x' lib/\ngrep -v 'y' lib/\n");
    assert!(patterns.is_empty());
    assert!(refused, "a block of refused lines must report the refusal");
  }

  #[test]
  fn a_mixed_block_keeps_the_runnable_lines_and_still_reports_the_refusal() {
    let (patterns, refused) = patterns_from_block("grep -rn 'ok' lib/\ngrep -A2 'no' lib/\n");
    assert_eq!(patterns, ["ok"]);
    assert!(refused);
  }

  #[test]
  fn a_mixed_block_arms_the_rule_and_still_reports_it_refused() {
    // Issue 0328: `classify` dropped the refusal whenever any line survived, so
    // the rule ran as armed and never reached `Report::refused`.
    let body =
      "## Detection\n\nGreppable proxy:\n\n```bash\ngrep -rn 'ok' lib/\ngrep -A2 'no' lib/\n```\n";
    let (arming, _, by, patterns, refused) = classify(body);
    assert_eq!(arming, Arming::Armed);
    assert_eq!(by, "grep");
    assert_eq!(patterns, ["ok"]);
    assert!(refused, "the refused line is reported, not dropped");
  }

  // ---- the exit contract --------------------------------------------------

  #[test]
  fn an_absent_tool_refuses_and_an_unrunnable_proxy_does_not() {
    // **THE DEFECT THIS GUARDS WAS LIVE AND FAILED OPEN (vc, 2026-08-20).**
    // `exit_code` keyed on the unrunnable-PROXY set while the header table said
    // 3 meant an armed rule that could not be enforced -- two populations, five
    // lines apart, one file. v2 sets `CRITIC_REFUSED` in exactly one place
    // (`bin/intent_critic:319`, the `c_absent` block), so a machine missing
    // shellcheck refused there and PASSED here.
    let base = Report {
      lang: "shell".into(),
      findings: Vec::new(),
      census: Vec::new(),
      refused: Vec::new(),
      disabled: Vec::new(),
      skipped_library: Vec::new(),
      unasked: Vec::new(),
      files_asked: 0,
    };

    let absent = Report {
      census: vec![CensusRow {
        rule_id: "IN-SH-CODE-001".into(),
        arming: Arming::Armed,
        disposition: Disposition::ToolAbsent("shellcheck".into()),
        by: "shellcheck".into(),
        declined: Vec::new(),
      }],
      ..base.clone()
    };
    assert_eq!(
      absent.exit_code(),
      3,
      "an armed rule whose tool is absent must BLOCK"
    );
    assert_eq!(absent.unenforced(), ["IN-SH-CODE-001"]);

    // An unrunnable proxy is reported and never refuses -- our defect, not the
    // project's, and nobody can act on it.
    let unrunnable = Report {
      refused: vec!["IN-SH-CODE-009".into()],
      census: vec![CensusRow {
        rule_id: "IN-SH-CODE-009".into(),
        arming: Arming::Unrunnable,
        disposition: Disposition::NotApplicable,
        by: "-".into(),
        declined: Vec::new(),
      }],
      files_asked: 1,
      ..base.clone()
    };
    assert_eq!(
      unrunnable.exit_code(),
      0,
      "an unrunnable proxy must not block"
    );

    // **OUT-OF-CONTEXT MUST NOT REFUSE EITHER, and this arm is load-bearing:**
    // all three clippy rules are `workspace`, so refusing here would block
    // every rust commit in the estate.
    let ooc = Report {
      census: vec![CensusRow {
        rule_id: "IN-RS-CODE-001".into(),
        arming: Arming::Armed,
        disposition: Disposition::OutOfContext("clippy".into()),
        by: "clippy".into(),
        declined: Vec::new(),
      }],
      files_asked: 1,
      ..base
    };
    assert_eq!(
      ooc.exit_code(),
      0,
      "a workspace analyser out of context must not block"
    );
    // Alone, it asked nothing of any file: still 0, which the gate passes, and
    // never the 3 that blocks; `files_asked` carries the nothing.
    let ooc_alone = Report {
      files_asked: 0,
      ..ooc
    };
    assert_eq!(
      ooc_alone.exit_code(),
      0,
      "an analyser out of context asks nothing of a file and must not block"
    );
  }

  #[test]
  fn refusal_outranks_findings_and_neither_is_two() {
    // **THE WHOLE POINT OF THIS FILE.** `pre-commit.sh` blocks on 1 and 3 and
    // FAILS OPEN on 2, so a critic that returned 2 for findings would silently
    // disarm the gate in every repository that runs it. That remains exactly
    // true, and the name of this test with it: neither FINDINGS nor a REFUSAL
    // is 2.
    //
    // **THE CLEAN FIXTURE CARRIES A LOADED CENSUS, AND IT MUST.** This `base`
    // held `census: Vec::new()` and asserted 0, which quietly made "clean" and
    // "the rule library did not load" the same fixture. They are now different
    // answers -- an empty census is 2, because a run that armed nothing has not
    // passed, it has ABSTAINED -- so a clean run has to be spelled as what it
    // actually is: a rule that was armed, ran, and found nothing. The old
    // fixture was not wrong about findings; it was describing a state it did not
    // mean, and the moment 0 and 2 parted company it began asserting the wrong
    // one.
    let base = Report {
      lang: "shell".into(),
      findings: Vec::new(),
      census: vec![CensusRow {
        rule_id: "IN-SH-CODE-001".into(),
        arming: Arming::Armed,
        disposition: Disposition::Ran,
        by: "grep".into(),
        declined: Vec::new(),
      }],
      refused: Vec::new(),
      disabled: Vec::new(),
      skipped_library: Vec::new(),
      unasked: Vec::new(),
      files_asked: 1,
    };
    assert_eq!(base.exit_code(), 0);

    // A rule that ran and reached no file asked nothing: 0, with the nothing in
    // `files_asked` and the unasked file named, never in the code.
    let nothing_asked = Report {
      files_asked: 0,
      unasked: vec!["x.swift".into()],
      ..base.clone()
    };
    assert_eq!(nothing_asked.exit_code(), 0);

    // And the state the old fixture actually described, asserted rather than
    // left implicit: nothing loaded is a REFUSAL, not a pass.
    let nothing_loaded = Report {
      census: Vec::new(),
      ..base.clone()
    };
    assert_eq!(
      nothing_loaded.exit_code(),
      2,
      "an empty census is the library failing to load, and it must not share an \
       exit code with a clean run"
    );

    let finding = Finding {
      rule_id: "IN-SH-CODE-001".into(),
      severity: Severity::Critical,
      path: PathBuf::from("x.sh"),
      line_no: 1,
      line: "echo $x".into(),
    };
    let with_findings = Report {
      findings: vec![finding.clone()],
      ..base.clone()
    };
    assert_eq!(with_findings.exit_code(), 1);

    let with_refusal = Report {
      census: vec![CensusRow {
        rule_id: "IN-SH-CODE-001".into(),
        arming: Arming::Armed,
        disposition: Disposition::ToolAbsent("shellcheck".into()),
        by: "shellcheck".into(),
        declined: Vec::new(),
      }],
      ..base.clone()
    };
    assert_eq!(with_refusal.exit_code(), 3);

    // A clean run that refused is not a clean run, and a run with findings that
    // ALSO refused must report the refusal: the operator's remedy differs.
    let both = Report {
      findings: vec![finding],
      census: vec![CensusRow {
        rule_id: "IN-SH-CODE-001".into(),
        arming: Arming::Armed,
        disposition: Disposition::ToolAbsent("shellcheck".into()),
        by: "shellcheck".into(),
        declined: Vec::new(),
      }],
      ..base
    };
    assert_eq!(both.exit_code(), 3);
  }

  #[test]
  fn every_headless_language_has_a_rule_pack() {
    // The two rosters are deliberately different sizes, but they cannot be
    // unrelated: a language with a headless critic and no rule pack would
    // advertise itself in `--languages`, accept a run, and find nothing --
    // a clean result over a library that does not exist.
    for l in HEADLESS_LANGUAGES {
      assert!(
        crate::rules::LANGUAGES.contains(&l),
        "{l} has a headless critic and no rule pack"
      );
    }
  }

  #[test]
  fn severity_orders_so_a_minimum_reads_as_at_least_this_serious() {
    assert!(Severity::Critical.clears(Severity::Warning));
    assert!(Severity::Warning.clears(Severity::Warning));
    assert!(!Severity::Recommendation.clears(Severity::Warning));
    assert!(!Severity::Style.clears(Severity::Warning));
    assert!(Severity::Style.clears(Severity::Style));
    // An unknown severity is None, never a silent default.
    assert!(Severity::parse("crticial").is_none());
  }

  /// Truncation counts CHARACTERS, never bytes.
  ///
  /// The emphasis was in the function NAME and clippy's `non_snake_case` is
  /// denied in CI, so it read green locally and red on both platforms. A test
  /// name is not a place for shouting; a doc comment is, and it is the one a
  /// reader sees in the failure output anyway.
  #[test]
  fn content_is_truncated_by_character_not_by_byte() {
    // A byte slice would panic on a split codepoint rather than merely differ,
    // which turns a cosmetic bug into a gate outage.
    let line = "é".repeat(300);
    let out = truncate_content(&line);
    assert_eq!(out.chars().count(), 200);
    let tabs = truncate_content("\tx");
    assert_eq!(tabs, "    x");
  }
}
