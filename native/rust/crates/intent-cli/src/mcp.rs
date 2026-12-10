//! The MCP tool tier: every tool, generated from the dispatch table -- and
//! [`serve`], the hand-written match that answers them.
//!
//! **THE DATA HALF EMITS DESCRIPTIONS; [`serve`] MAKES THE CALLS** -- vc's
//! (a)-now ruling (2026-08-30): hand-written arms, gated two-sided against
//! this population, with (b) -- routing through the daemon's one
//! `dispatch(op)` door -- recorded as the 3.x destination rather than
//! refused. The split matters for the tag window: neither half needs a new
//! dependency, so nobody's `Cargo.lock` moves until the server arm lands.
//!
//! # 3.0.0 LIMIT: the MCP face serves IN-PROCESS ONLY (vc, ruled 2026-08-30)
//!
//! AC-08.2's dual-path identity governs the CLI face and does NOT extend to
//! this one: [`serve`] holds a `Facade` opened in-process and never consults
//! a daemon. **The limit is discharged when this tier routes through
//! `dispatch(op)`, the 3.x destination** -- until then, an MCP caller on a
//! machine with a live daemon reads and writes the same store through the
//! store's own serialisation, which is what makes in-process honest rather
//! than stale.
//!
//! # Open-per-call
//!
//! The facade is opened by the CALLER, per call, through `render.rs`'s one
//! door -- `cli_routing::the_in_process_engine_has_exactly_one_door` counts
//! construction sites, and this module must never add one. Every exposed row
//! opens SHARED: the plan's draft said `open_exclusive()` for `st sync`, and
//! the tree says otherwise -- the CLI's own `st sync` arm opens shared, and
//! the exclusive family (top-level `sync`) exposes no tool, so the
//! claim was corrected to the measurement rather than the measurement to the
//! claim. [`serve`] takes the opened facade and returns; nothing here caches,
//! pools, or re-opens.
//!
//! # The population is the TABLE's, by declaration
//!
//! A row becomes a tool iff it declares `exposed_on_mcp: true` AND names its
//! serving `facade` method -- the AC-09.6 contract, *exposed implies
//! servable*, with the read's report classifying every row that is not here
//! yet (facade gaps, namespaces, narrows, unwired). No skip list, no
//! hand-kept roster: the day a row gains its door it becomes a tool by
//! regeneration, which is `AC-09.4`'s rule applied to the surface it was
//! written about.
//!
//! # Parameter schemas come from the table, NOT from `schemars` over types
//!
//! Deliberate, and D37's qualification is the reason: *a doc comment on a
//! derived type is an unreviewed publication channel -- the author is writing
//! a comment and the consumer is reading a contract.* The table's `args` and
//! `flags` are authored, reviewed canon; deriving the schemas from them keeps
//! every published word one somebody chose to publish. The D37 sweep below
//! asserts the consequence: no Intent-internal tracker id reaches any tool's
//! name, description or schema.
//!
//! # Descriptions lead with what calling this DOES to the estate
//!
//! `AC-09.1`'s extension, in D45's projection order and through
//! [`crate::guide`]'s own renderers rather than a second spelling of them:
//! `read_or_mutate` first, then the row's help, and for a mutation the
//! recoverability sentence -- because the MCP agent is the surface with LESS
//! context, and it needs the safety fact more, not less.

use crate::dispatch::{Arg, Entry, Flag, Table};
use crate::render::SearchDoor;
use intentsvcs::contract::Verdict;
use intentsvcs::facade::{
  EventFilter, Exported, Facade, FacadeContext, FacadeError, ListEdit, outcome_json,
};
use intentsvcs::model::{AcKind, AtStatus, IssueStatus};
use intentsvcs::remedy::Remedy;
use serde_json::{Map, Value, json};

/// One generated tool: what an MCP client is told, plus the routing facts the
/// serving match needs (`path` for errors, `facade` for the call).
#[derive(Debug, Clone, PartialEq)]
pub struct Tool {
  pub name: String,
  pub path: String,
  pub facade: String,
  pub read_or_mutate: String,
  pub description: String,
  pub input_schema: Value,
  /// The row's `mcp_always_load`: the tool list marks this tool to load at
  /// session start.
  pub always_load: bool,
}

/// Why a row that asked to be a tool could not become one.
///
/// **REFUSED, NEVER SMOOTHED** -- a declared enum whose values the generator
/// cannot find is a row to fix, and stringifying it would publish a schema
/// that accepts what the command refuses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Undeclarable {
  pub path: String,
  pub why: String,
}

/// Every tool the committed table declares, or the first row that refuses.
pub fn tools(table: &Table) -> Result<Vec<Tool>, Undeclarable> {
  let mut out = Vec::new();
  for entry in crate::dispatch::shipped_entries(table) {
    // **THE ORDER IS THE FIX, AND IT USED TO BE THE OTHER WAY ROUND** (hv,
    // 2026-08-31, AC-09.6). A row the table does not expose is legitimately
    // skipped, so that question is asked FIRST and its `continue` means what it
    // says. Only then is a missing facade a defect rather than a shape: an
    // EXPOSED row with nothing to serve it was reached by the facade arm and
    // silently dropped, so the table could promise a tool the surface never
    // published and NOTHING said so -- neither the tier, which was simply
    // shorter, nor any instrument, because a roster derived from this function
    // agrees with a short list as readily as with a complete one.
    //
    // **REFUSING IS THE POINT, NOT A SIDE EFFECT.** hv declined shipping as-is
    // and declined a loud refusal with the offending rows deferred; this arm is
    // the second half of that ruling and lands with the table already narrowed,
    // never ahead of it.
    if !entry.exposed_on_mcp {
      continue;
    }
    // **A VALUED VERB SLOT IS ONE TOOL PER VERB (INV-11).** Each verb is
    // named as its path would be, served through its own facade, takes its
    // own args and flags alone, and carries its own class. A verb that the
    // slot withholds, with its reason, is not published; a verb in neither
    // `value_facades` nor `value_withheld` is the AC-09.6 refusal above.
    if let Some(slot) = entry.valued_slot() {
      for verb in slot.values.iter().filter(|v| !slot.withholds(v.as_str())) {
        let Some(facade) = slot.value_facades.get(verb) else {
          return Err(Undeclarable {
            path: format!("{} {verb}", entry.path),
            why: "the table exposes its row on MCP, value_facades names no facade to serve this verb, and value_withheld gives no reason to withhold it (INV-11)".to_string(),
          });
        };
        let path = format!("{} {verb}", entry.path);
        out.push(Tool {
          name: tool_name(&path),
          path,
          facade: facade.clone(),
          read_or_mutate: entry.read_or_mutate_of(Some(verb.as_str())).to_string(),
          description: description(entry, Some(verb)),
          input_schema: schema(entry, Some(verb))?,
          always_load: entry.mcp_always_load,
        });
      }
      continue;
    }
    let Some(facade) = entry.facade.as_deref() else {
      return Err(Undeclarable {
        path: entry.path.clone(),
        why: "the table exposes it on MCP and declares no `facade` to serve it".to_string(),
      });
    };
    out.push(Tool {
      name: tool_name(&entry.path),
      path: entry.path.clone(),
      facade: facade.to_string(),
      read_or_mutate: entry.read_or_mutate_of(None).to_string(),
      description: description(entry, None),
      input_schema: schema(entry, None)?,
      always_load: entry.mcp_always_load,
    });
  }
  Ok(out)
}

/// `st new` -> `intent_st_new`. The prefix is the namespace `intent_graphql`
/// (AC-09.2) already established; the body is the path with its one legal
/// separator swapped.
pub(crate) fn tool_name(path: &str) -> String {
  format!("intent_{}", path.replace([' ', '-'], "_"))
}

/// The D45 projection, through the guide's own renderer -- one home for the
/// safety sentence, asserted by the guide's tests and reused here verbatim.
fn description(entry: &Entry, verb: Option<&str>) -> String {
  // A verb's tool says what the verb does, from the slot's `value_help`.
  let help = verb
    .and_then(|v| entry.valued_slot().and_then(|s| s.value_help.get(v)))
    .unwrap_or(&entry.help);
  // Each part ends with a full stop, so the safety line does not run into
  // the instruction after it.
  let head = format!(
    "{}. {}.",
    help.trim_end_matches('.'),
    crate::guide::safety(entry, verb).trim_end_matches('.')
  );
  // **THE WHEN-AND-WHEN-NOT IS READ FROM THE ROW, NEVER WRITTEN HERE**
  // (AC-24.2). A model picks a tool from its description, and the half that
  // changes its behaviour is when NOT to reach for it -- so that text belongs
  // beside the row it describes, where a verb that changes meets it, rather
  // than in a match arm in this file that nobody re-reads when the verb moves.
  // A verb's tool takes its verb's own text, because the row's text is about
  // the row and can be wrong for one verb (eg `estate todo update` writes).
  let when = match verb {
    Some(v) => entry.valued_slot().and_then(|s| s.value_when_to_use.get(v)),
    None => entry.when_to_use.as_ref(),
  };
  match when {
    Some(when) => format!("{head} {when}"),
    None => head,
  }
}

/// Does this arg reach the published schema? A `subcommand` slot does not:
/// it is how the TABLE spells a third level (`todo list` fills `todo`'s verb
/// slot), and each filling is its own tool (INV-11) -- publishing the slot would offer
/// a parameter whose every value is already a different tool's name.
fn published_arg(arg: &Arg) -> bool {
  arg.kind != "subcommand"
}

/// Does this verb's tool take this arg? Every arg, for a row with no valued
/// slot or no `value_args`; otherwise the ones the verb's list names (INV-11).
fn verb_takes_arg(entry: &Entry, verb: Option<&str>, arg: &Arg) -> bool {
  match (verb, entry.valued_slot()) {
    (Some(v), Some(slot)) => slot
      .args_of(v)
      .is_none_or(|names| names.contains(&arg.name)),
    _ => true,
  }
}

/// Does this verb's tool take this flag? Every flag, for a row with no valued
/// slot; otherwise the ones the verb's `value_flags` names (INV-11).
fn verb_takes_flag(entry: &Entry, verb: Option<&str>, flag: &Flag) -> bool {
  match (verb, entry.valued_slot()) {
    (Some(v), Some(slot)) => slot.flags_of(v).iter().any(|s| flag.answers_to(s)),
    _ => true,
  }
}

/// Does this flag reach the published schema? [`Flag::ships`] is the one home
/// for the keep rule, and `exposed_on_mcp` is the flag-level narrow.
///
/// **THIS REPLACED A FILTER THAT HAD MATCHED ZERO FLAGS SINCE THE TIER
/// LANDED.** The first cut skipped `disposition == "drop"` -- and the
/// vocabulary is keep/retire/intrinsic, with no `drop` in it, so the skip
/// never fired and every retired and intrinsic flag was published
/// (`intent_doctor` advertised `fix` AND `help`). A predicate that cannot
/// match its subject returns the number that means success; the vocabulary is
/// now refused at `dispatch::table()` load, so this comparison provably ranges
/// over values the corpus can hold, and the positive control below drives it.
fn published_flag(flag: &Flag) -> bool {
  flag.ships() && flag.exposed_on_mcp
}

/// The parameter names a tool publishes -- the SAME predicates `schema()`
/// filters by, so [`serve`]'s unknown-parameter refusal and the published
/// schema cannot drift.
fn published_params(entry: &Entry, verb: Option<&str>) -> Vec<String> {
  entry
    .args
    .iter()
    .filter(|a| published_arg(a) && verb_takes_arg(entry, verb, a))
    .map(|a| a.name.clone())
    .chain(
      entry
        .flags
        .iter()
        .filter(|f| published_flag(f) && verb_takes_flag(entry, verb, f))
        .filter_map(flag_name),
    )
    .collect()
}

/// One JSON-Schema object from the row's declared args and flags.
fn schema(entry: &Entry, verb: Option<&str>) -> Result<Value, Undeclarable> {
  let refuse = |why: String| Undeclarable {
    path: entry.path.clone(),
    why,
  };
  let mut properties = Map::new();
  let mut required: Vec<String> = Vec::new();

  for arg in entry
    .args
    .iter()
    .filter(|a| published_arg(a) && verb_takes_arg(entry, verb, a))
  {
    let mut prop = Map::new();
    match arg.kind.as_str() {
      "enum" => {
        if arg.values.is_empty() {
          return Err(refuse(format!(
            "arg `{}` is an enum with no `values` list",
            arg.name
          )));
        }
        prop.insert("type".into(), json!("string"));
        prop.insert("enum".into(), json!(arg.values));
      }
      // The domain id types all travel as strings; the description carries
      // the domain so an agent types `ST0056`, not a guess.
      "st-id" => {
        prop.insert("type".into(), json!("string"));
        prop.insert("description".into(), json!(intentsvcs::id::THREAD_ID_FORM));
      }
      "st-id/NN" => {
        prop.insert("type".into(), json!("string"));
        prop.insert("description".into(), json!(intentsvcs::id::WP_ADDRESS_FORM));
      }
      "st-id[/NN]" => {
        prop.insert("type".into(), json!("string"));
        prop.insert(
          "description".into(),
          json!(format!(
            "a steel thread, or a work package under it: {}; {}",
            intentsvcs::id::THREAD_ID_FORM,
            intentsvcs::id::WP_ADDRESS_FORM
          )),
        );
      }
      // **ITS OWN TYPE RATHER THAN `st-id[/NN]`, BECAUSE THE DOOR ADMITS A
      // THIRD SHAPE AND EIGHT OTHER VERBS DO NOT** (hv, decision 29). Widening
      // the shared type would have told `st start` and `wp done` that they take
      // an issue, which they do not; leaving `wb claim` on it would have told an
      // agent the door refuses a form it accepts. An undeclared type is refused
      // at line 272, so a surface row naming this cannot half-land.
      // **THE FORMS ARE `model::CLAIM_ADDRESS_FORMS`, NOT A COPY OF THEM**
      // (issue 0530). This description restated the sentence in its own words,
      // a third door 0519's one home did not reach.
      "claim-address" => {
        prop.insert("type".into(), json!("string"));
        prop.insert(
          "description".into(),
          json!(format!(
            "what a board can claim: {}",
            intentsvcs::id::CLAIM_ADDRESS_FORMS
          )),
        );
      }
      "ac-id" => {
        prop.insert("type".into(), json!("string"));
        prop.insert(
          "description".into(),
          json!(format!(
            "an acceptance criterion id, eg {}",
            intentsvcs::id::LabelKind::Criterion.examples()
          )),
        );
      }
      "at-id" => {
        prop.insert("type".into(), json!("string"));
        prop.insert(
          "description".into(),
          json!(format!(
            "an acceptance test id, eg {}",
            intentsvcs::id::LabelKind::Test.examples()
          )),
        );
      }
      "issue-id" => {
        prop.insert("type".into(), json!("string"));
        prop.insert("description".into(), json!(intentsvcs::id::ISSUE_ID_FORM));
      }
      "node" => {
        prop.insert("type".into(), json!("string"));
        prop.insert(
          "description".into(),
          json!("a whiteboard node's two-letter moniker, eg cc -- `wb status` lists the roster"),
        );
      }
      "string" | "positional" => {
        prop.insert("type".into(), json!("string"));
      }
      other => {
        return Err(refuse(format!(
          "arg `{}` has undeclared type `{other}`",
          arg.name
        )));
      }
    }
    if let Some(default) = &arg.default {
      prop.insert("default".into(), json!(default));
    }
    properties.insert(arg.name.clone(), Value::Object(prop));
    // **THE REGISTER'S ONE READING OF AN ARITY** (`dispatch::arity_bounds`),
    // so a repeated argument publishes as its kind, as a repeated flag does:
    // the arm reads one value or a list of them through `strings`.
    if crate::dispatch::arity_bounds(&arg.arity).is_none() {
      return Err(refuse(format!(
        "arg `{}` has undeclared arity `{}`",
        arg.name, arg.arity
      )));
    }
    if arg.required() {
      required.push(arg.name.clone());
    }
  }

  for flag in entry
    .flags
    .iter()
    .filter(|f| published_flag(f) && verb_takes_flag(entry, verb, f))
  {
    let name = flag_name(flag)
      .ok_or_else(|| refuse(format!("a flag on `{}` has no long spelling", entry.path)))?;
    let mut prop = Map::new();
    match flag.kind.as_str() {
      "bool" => {
        prop.insert("type".into(), json!("boolean"));
      }
      "string" => {
        prop.insert("type".into(), json!("string"));
      }
      "integer" => {
        prop.insert("type".into(), json!("integer"));
      }
      "enum" => {
        let values = enum_values(flag).ok_or_else(|| {
          refuse(format!(
            "flag `--{name}` on `{}` is an enum with no values",
            entry.path
          ))
        })?;
        prop.insert("type".into(), json!("string"));
        prop.insert("enum".into(), json!(values));
      }
      other => {
        return Err(refuse(format!(
          "flag `--{name}` has undeclared type `{other}`"
        )));
      }
    }
    if !flag.help.is_empty() {
      prop.insert("description".into(), json!(flag.help));
    }
    if let Some(default) = &flag.default {
      prop.insert("default".into(), json!(default));
    }
    properties.insert(name, Value::Object(prop));
  }

  Ok(json!({
    "type": "object",
    "properties": properties,
    "required": required,
  }))
}

/// The property name a flag publishes under: its long spelling, bare.
fn flag_name(flag: &Flag) -> Option<String> {
  flag
    .spellings
    .iter()
    .find(|s| s.starts_with("--"))
    .map(|s| s.trim_start_matches('-').replace('-', "_"))
}

/// A flag enum's values come from `value` ("a|b", the `--format` precedent)
/// and from nowhere else. `accepts` is deliberately not deserialized --
/// dispatch.rs records why: four rows of PROSE in four shapes with no common
/// parse -- so the two rows that carried real value sets only there had their
/// `value` placeholders rewritten into lists by this module's author, which
/// is the direction the record prescribes: fix the row, never smooth the
/// reader. A `<placeholder>` that survives is a row to fix and refuses here.
fn enum_values(flag: &Flag) -> Option<Vec<String>> {
  match &flag.value {
    Some(v) if !v.starts_with('<') => Some(v.split('|').map(|s| s.trim().to_string()).collect()),
    _ => None,
  }
}

// ---------------------------------------------------------------------------
// The serving match
// ---------------------------------------------------------------------------

/// Why a tool call was not answered.
///
/// Three variants and no more, because the caller's next move differs three
/// ways: `UnknownTool` means the NAME is wrong (or narrowed off this surface);
/// `Args` means the name was right and the arguments were not; `Refused` means
/// the call was well-formed and the facade said no -- carrying the full
/// [`FacadeError`], whose own rendering (message, cause chain, remedy) is the
/// one rendering (AC-04.4).
#[derive(Debug, thiserror::Error)]
pub enum ServeError {
  #[error("no MCP tool serves `{path}`")]
  UnknownTool { path: String },
  #[error("`{path}`: {why}")]
  Args { path: String, why: String },
  /// Boxed because [`FacadeError`] is large, and every `Result` on this surface
  /// would otherwise carry its size on the success path too.
  #[error(transparent)]
  Refused(Box<FacadeError>),
  /// The escape hatch could not reach, or was refused by, the daemon that
  /// executes it. Rendered by `hatch` with its own remedies -- the one tool on
  /// this surface whose refusal can name `intent daemon start`.
  #[error(transparent)]
  Bridge(#[from] crate::hatch::HatchError),
}

impl From<FacadeError> for ServeError {
  fn from(e: FacadeError) -> Self {
    Self::Refused(Box::new(e))
  }
}

impl ServeError {
  /// The operator-facing text: the facade's own rendering for a refusal, the
  /// message itself for the two argument-shaped variants.
  pub fn render(&self) -> String {
    match self {
      Self::Refused(e) => e.render(),
      Self::Bridge(e) => e.render(),
      other => other.to_string(),
    }
  }
}

/// Every path [`serve`] answers -- ONE roster, asserted equal to the
/// generated tool population in BOTH directions by
/// `tests::the_roster_and_the_tool_population_agree_both_ways`, and driven
/// end-to-end by `tests::every_roster_path_reaches_an_arm`. A row gaining its
/// door joins `tools()` by regeneration and this list by hand -- the gate is
/// what makes forgetting either half a red test rather than a silent gap.
pub const SERVED: [&str; 84] = [
  "st new",
  "st start",
  "st done",
  "st cancel",
  "st triage",
  "st hold",
  "st resume",
  "st reopen",
  "st reinstate",
  "st hydrate",
  "st dehydrate",
  "st list",
  "st show",
  "st edit",
  "st relate",
  "st unrelate",
  "st sync",
  "wp new",
  "wp start",
  "wp done",
  "wp reopen",
  "wp cancel",
  "wp reinstate",
  "wp unstart",
  "wp rescope",
  "wp list",
  "wp show",
  "ac list",
  "ac show",
  "ac status",
  "ac satisfy",
  "ac unsatisfy",
  "ac gate",
  "ac descope",
  "ac rescope",
  "ac withdraw",
  "ac reinstate",
  "ac new",
  "ac edit",
  "at list",
  "at lint",
  "at green",
  "at red",
  "at na",
  "at new",
  "at edit",
  "issues list",
  "issues add",
  "issues show",
  "issues close",
  "issues open",
  "outstanding",
  "todo",
  "todo list",
  "todo update",
  "doctor",
  "agents generate",
  "agents validate",
  "search",
  "index status",
  "wb status",
  "wb show",
  "wb brief",
  "wb clear",
  "wb archive",
  "wb pickup",
  "estate status",
  "estate wip",
  "estate todo list",
  "estate todo update",
  "wb touch",
  "wb release",
  "wb claim",
  "wb unclaim",
  "export",
  "organize",
  "events",
  "id",
  "graphql",
  "schema",
  "wb profile list",
  "wb profile show",
  "wb profile validate",
  "wb profile terms",
];

/// Answer one tool call against an already-open facade.
///
/// `path` is the TABLE path (`st new`), not the tool name (`intent_st_new`) --
/// the caller that published the tools holds both on [`Tool`]. `args` is the
/// call's argument object; `Null` reads as empty. The population is the
/// table's: a path outside it, or narrowed off this surface, is
/// [`ServeError::UnknownTool`] whether or not an arm exists below.
///
/// **A WRITE THAT IS NOT A BOARD VERB NAMES WHAT IT WROTE** (issue 0624), as
/// `written` beside its answer: the files an agent commits, read off the
/// verb's class ([`Entry::read_or_mutate_of`]) in this one place rather than
/// added arm by arm, where
/// an arm that forgot would answer without them. The board arms name theirs
/// through `take_written`, split by the acting node, so they are left alone.
pub fn serve(
  f: &mut Facade,
  ctx: &FacadeContext,
  path: &str,
  args: &Value,
) -> Result<Value, ServeError> {
  let table = crate::dispatch::table();
  let Some((entry, verb)) = served_row(&table, path) else {
    return Err(ServeError::UnknownTool {
      path: path.to_string(),
    });
  };
  let mut answered = tool_answer(f, ctx, path, args, &table, entry, verb)?;
  if entry.read_or_mutate_of(verb) == "mutate"
    && !path.starts_with("wb ")
    && let Value::Object(fields) = &mut answered
  {
    fields.insert(
      "written".to_string(),
      intentsvcs::facade::written_json(&f.take_landed()),
    );
  }
  Ok(answered)
}

/// The row a tool path is served from, and the verb when the path fills a
/// valued slot (INV-11): `wb profile show` is the `wb profile` row with `show`
/// in its slot. `None` for a path no exposed row serves.
fn served_row<'t>(table: &'t Table, path: &'t str) -> Option<(&'t Entry, Option<&'t str>)> {
  if let Some(e) = crate::dispatch::entry(table, path)
    && e.exposed_on_mcp
    && e.facade.is_some()
    && e.valued_slot().is_none()
  {
    return Some((e, None));
  }
  let (row, verb) = path.rsplit_once(' ')?;
  let e = crate::dispatch::entry(table, row)?;
  let slot = e.valued_slot()?;
  (e.exposed_on_mcp
    && slot.values.iter().any(|v| v == verb)
    && slot.value_facades.contains_key(verb))
  .then_some((e, Some(verb)))
}

/// One tool call's answer, from the row [`serve`] found for it.
fn tool_answer(
  f: &mut Facade,
  ctx: &FacadeContext,
  path: &str,
  args: &Value,
  table: &Table,
  entry: &Entry,
  verb: Option<&str>,
) -> Result<Value, ServeError> {
  let empty = Map::new();
  let map: &Map<String, Value> = match args {
    Value::Null => &empty,
    Value::Object(m) => m,
    other => {
      return Err(args_err(
        path,
        format!("arguments must be an object, not {other}"),
      ));
    }
  };
  // **UNKNOWN PARAMETERS ARE REFUSED, NOT IGNORED.** An arm that reads known
  // keys and skips the rest would ACCEPT a narrowed flag in silence -- the
  // dishonest half of the hide-classify discipline. One check here closes the
  // class for every tool at once, against the same predicates `schema()`
  // publishes by.
  let known = published_params(entry, verb);
  for key in map.keys() {
    if !known.iter().any(|k| k == key) {
      return Err(args_err(
        path,
        format!(
          "no parameter named `{key}` on this tool -- it takes: {}",
          if known.is_empty() {
            "no parameters".to_string()
          } else {
            known.join(", ")
          }
        ),
      ));
    }
  }

  match path {
    // ----- steel threads -----
    "st new" => {
      let title = need_s(path, map, "title")?;
      // **`start` REFUSES rather than composing** (vc's compose ruling): the
      // CLI's `-s` spans Triage -> NotStarted -> Wip as two declared
      // transitions, and an MCP agent composes calls natively -- offering the
      // shortcut here would put a second home on a two-step act.
      if opt_b(path, map, "start")? {
        return Err(args_err(
          path,
          "`start` is not served here -- create the thread, then call `intent_st_start` with the new id",
        ));
      }
      let id = f.st_new(title)?;
      Ok(json!({ "created": id }))
    }
    "st start" => {
      let id = spec(path, f, need_s(path, map, "id")?)?;
      Ok(outcome_json(&f.st_start(&id)?, &id))
    }
    "st triage" => {
      let id = spec(path, f, need_s(path, map, "id")?)?;
      Ok(outcome_json(&f.st_triage(&id)?, &id))
    }
    "st resume" => {
      let id = spec(path, f, need_s(path, map, "id")?)?;
      Ok(outcome_json(&f.st_resume(&id)?, &id))
    }
    "st relate" => {
      let id = spec(path, f, need_s(path, map, "id")?)?;
      let target = spec(path, f, need_s(path, map, "target")?)?;
      let note = opt_s(path, map, "note")?;
      Ok(outcome_json(&f.st_relate(&id, &target, note)?, &id))
    }
    "st unrelate" => {
      let id = spec(path, f, need_s(path, map, "id")?)?;
      let target = spec(path, f, need_s(path, map, "target")?)?;
      Ok(outcome_json(&f.st_unrelate(&id, &target)?, &id))
    }
    "st hold" => {
      let id = spec(path, f, need_s(path, map, "id")?)?;
      let reason = opt_s(path, map, "reason")?.unwrap_or_default();
      Ok(outcome_json(&f.st_hold(&id, reason)?, &id))
    }
    "st reopen" => {
      let id = spec(path, f, need_s(path, map, "id")?)?;
      let reason = opt_s(path, map, "reason")?.unwrap_or_default();
      Ok(outcome_json(&f.st_reopen(&id, reason)?, &id))
    }
    "st reinstate" => {
      let id = spec(path, f, need_s(path, map, "id")?)?;
      let reason = opt_s(path, map, "reason")?.unwrap_or_default();
      Ok(outcome_json(&f.st_reinstate(&id, reason)?, &id))
    }
    "st done" => {
      let id = spec(path, f, need_s(path, map, "id")?)?;
      let list = if opt_b(path, map, "keep")? {
        ListEdit::Suppressed
      } else {
        ListEdit::AsDeclared
      };
      let on = opt_s(path, map, "date")?;
      Ok(outcome_json(&f.st_done_listing(&id, list, on)?, &id))
    }
    "st cancel" => {
      let id = spec(path, f, need_s(path, map, "id")?)?;
      let reason = opt_s(path, map, "reason")?.unwrap_or_default();
      let list = if opt_b(path, map, "keep")? {
        ListEdit::Suppressed
      } else {
        ListEdit::AsDeclared
      };
      let on = opt_s(path, map, "date")?;
      Ok(outcome_json(
        &f.st_cancel_listing(&id, reason, list, on)?,
        &id,
      ))
    }
    "st hydrate" => {
      let id = spec(path, f, need_s(path, map, "id")?)?;
      let address = promote(path, &id)?;
      let done = f.hydration(&address)?;
      let rel = |paths: &[std::path::PathBuf]| -> Vec<String> {
        paths.iter().map(|p| f.project().relative(p)).collect()
      };
      // `exists` is every path that NOW exists; `wrote` is the subset this call
      // wrote (0083), so a restore and a no-op answer differently.
      Ok(
        json!({ "address": address.to_url(), "exists": rel(&done.paths), "wrote": rel(&done.wrote) }),
      )
    }
    "st dehydrate" => {
      let id = spec(path, f, need_s(path, map, "id")?)?;
      let address = promote(path, &id)?;
      let done = f.dehydrate(&address)?;
      let rel = |paths: &[std::path::PathBuf]| -> Vec<String> {
        paths.iter().map(|p| f.project().relative(p)).collect()
      };
      Ok(json!({
        "address": address.to_url(),
        "unlisted": done.unlisted,
        "removed": rel(&done.removed),
        "pruned": rel(&done.pruned),
      }))
    }
    "st list" => {
      // Absent means the CLI's bare default -- WIP only, which is NOT
      // `status: "all"` (issue 0019's distinction, kept on this face). The one
      // definition both faces and `outstanding` read (ST0079).
      let wanted = match opt_s(path, map, "status")? {
        Some(raw) => crate::render::status_filter(raw).map_err(|why| args_err(path, why))?,
        None => Some(intentsvcs::outstanding::THREAD_STATUSES.to_vec()),
      };
      let rows: Vec<&intentsvcs::model::Thread> = f
        .st_list()
        .into_iter()
        .filter(|t| wanted.as_ref().is_none_or(|w| w.contains(&t.status)))
        .collect();
      Ok(json!({ "threads": val(path, &rows)? }))
    }
    "st show" => {
      // `file` is a published arg this tool deliberately does not serve: it
      // selects a file view for the edit surfaces, and this tool returns the
      // WHOLE thread. Accepting it in silence would be the accept-and-ignore
      // shape; refusing names the working alternative.
      if map.contains_key("file") {
        return Err(args_err(
          path,
          "`file` is not served here -- the tool returns the whole thread; `intent_st_edit` resolves a file view to its path",
        ));
      }
      let id = spec(path, f, need_s(path, map, "id")?)?;
      // The whole thread as a face gives it, as GraphQL does (close sweep A
      // 1.11): its criteria and tests in the order acceptance.md shows.
      val(path, &f.st_show(&id)?.listed())
    }
    "st edit" => {
      let id = spec(path, f, need_s(path, map, "id")?)?;
      // The declared vocabulary, from the table -- the same home the CLI arm
      // reads, so the two doors cannot drift about what a file view is.
      let permitted = crate::dispatch::arg_values(table, "edit", "file");
      // The default this tool's row declares: its schema publishes it, and clap
      // applies it to `intent st edit`. MCP has no clap, so this door applies
      // it. With no file and no declared default, the call is refused by name,
      // with the set the check below enforces.
      let file = match opt_s(path, map, "file")? {
        Some(file) => file.to_string(),
        None => crate::dispatch::arg_default(table, path, "file").ok_or_else(|| {
          args_err(
            path,
            format!(
              "no `file` is named, and this tool's row declares no default for it: name one of {}",
              permitted.join(", ")
            ),
          )
        })?,
      };
      if !permitted.is_empty() && !permitted.iter().any(|v| v == &file) {
        return Err(args_err(
          path,
          format!(
            "`{file}` is not a file this verb can open -- name one of {}",
            permitted.join(", ")
          ),
        ));
      }
      let address = promote(path, &id)?;
      // AC-05.3: the ONE door from (entity, file) to a path. Calling it keeps
      // the `facade.edit` construction-site count at one.
      let resolved = crate::render::artefact_path(f, &address, &file)?;
      // `{path}` ALWAYS -- there is no terminal here to open an editor on.
      Ok(json!({ "path": resolved.display().to_string() }))
    }
    "st sync" => {
      // The CLI's bare form renders a preview TABLE -- terminal furniture with
      // read tools already covering the question. Serving only the write keeps
      // this tool's one meaning; the refusal names the readers.
      if !opt_b(path, map, "write")? {
        return Err(args_err(
          path,
          "without `write: true` this verb only renders a terminal preview table -- for reads use `intent_st_list` / `intent_st_show`; with `write: true` it persists the index and views",
        ));
      }
      let count = f.sync_to_disk(&intentsvcs::sync::Scope::All)?;
      let index = f.project().relative(&f.project().steel_threads_view());
      Ok(json!({ "updated": index, "threads": count }))
    }

    // ----- work packages -----
    "wp new" => {
      let st = spec(path, f, need_s(path, map, "stid")?)?;
      let title = need_s(path, map, "title")?;
      // S by default, same as the CLI: sizing happens after the package is
      // written (hv, issue 0052), and `wp rescope` is the exit.
      let seq = f.wp_new(&st, title, intentsvcs::model::DEFAULT_WP_SCOPE)?;
      Ok(json!({ "created": intentsvcs::id::wp_address(&st, seq) }))
    }
    "wp start" => {
      let (st, seq) = wp_scope(path, f, map)?;
      Ok(outcome_json(
        &f.wp_start(&st, seq)?,
        &intentsvcs::id::wp_address(&st, seq),
      ))
    }
    "wp done" => {
      let (st, seq) = wp_scope(path, f, map)?;
      Ok(outcome_json(
        &f.wp_done(&st, seq)?,
        &intentsvcs::id::wp_address(&st, seq),
      ))
    }
    "wp unstart" => {
      let (st, seq) = wp_scope(path, f, map)?;
      Ok(outcome_json(
        &f.wp_unstart(&st, seq)?,
        &intentsvcs::id::wp_address(&st, seq),
      ))
    }
    "wp reopen" => {
      let (st, seq) = wp_scope(path, f, map)?;
      let reason = opt_s(path, map, "reason")?.unwrap_or_default().to_string();
      Ok(outcome_json(
        &f.wp_reopen(&st, seq, &reason)?,
        &intentsvcs::id::wp_address(&st, seq),
      ))
    }
    "wp cancel" => {
      let (st, seq) = wp_scope(path, f, map)?;
      let reason = opt_s(path, map, "reason")?.unwrap_or_default().to_string();
      Ok(outcome_json(
        &f.wp_cancel(&st, seq, &reason)?,
        &intentsvcs::id::wp_address(&st, seq),
      ))
    }
    "wp reinstate" => {
      let (st, seq) = wp_scope(path, f, map)?;
      let reason = opt_s(path, map, "reason")?.unwrap_or_default().to_string();
      Ok(outcome_json(
        &f.wp_reinstate(&st, seq, &reason)?,
        &intentsvcs::id::wp_address(&st, seq),
      ))
    }
    "wp rescope" => {
      let (st, seq) = wp_scope(path, f, map)?;
      let raw = need_s(path, map, "size")?;
      let size = crate::render::t_shirt(raw).map_err(|e| failure_args(path, &e))?;
      Ok(outcome_json(
        &f.wp_rescope(&st, seq, size)?,
        &intentsvcs::id::wp_address(&st, seq),
      ))
    }
    "wp list" => {
      let st = spec(path, f, need_s(path, map, "stid")?)?;
      val(path, f.wp_list(&st)?)
    }
    "wp show" => {
      let (st, seq) = wp_scope(path, f, map)?;
      val(path, f.wp_show(&st, seq)?)
    }

    // ----- acceptance criteria -----
    "ac list" => {
      // The target whole, as the CLI hands it on, so a `/NN` target is refused
      // here as it is there: this face used to drop the package half and
      // answer for the whole thread (issue 0713).
      let target = spec(path, f, need_s(path, map, "stid")?)?;
      let rows: Vec<Value> = f
        .ac_list(&target)?
        .iter()
        .map(|r| {
          json!({
            "id": r.id, "text": r.text, "state": r.state, "covered_by": r.covered_by,
          })
        })
        .collect();
      Ok(json!({ "criteria": rows }))
    }
    "ac show" => {
      let st = spec(path, f, need_s(path, map, "stid")?)?;
      let id = need_s(path, map, "acid")?;
      let (criterion, row) = f.ac_show(&st, id)?;
      Ok(json!({
        "id": criterion.id, "kind": criterion.kind, "text": criterion.text,
        "state": row.state, "record": criterion.state, "covered_by": row.covered_by,
      }))
    }
    "ac gate" => {
      let target = spec(path, f, need_s(path, map, "stid")?)?;
      let (st, scope) = target_in(path, f, &target)?.gate();
      let verdict = f.gate(&st, scope)?;
      Ok(verdict_json(&verdict, &verdict.line(&target)))
    }
    "ac status" => {
      let target = spec(path, f, need_s(path, map, "stid")?)?;
      let (st, scope) = target_in(path, f, &target)?.gate();
      let verdict = f.gate(&st, scope)?;
      // `status_line`, like the CLI: the count-first shape, exit-code-free.
      Ok(verdict_json(&verdict, &verdict.status_line()))
    }
    "ac new" => {
      let st = spec(path, f, need_s(path, map, "stid")?)?;
      let id = need_s(path, map, "acid")?;
      let text = need_s(path, map, "text")?;
      let kind = match opt_s(path, map, "kind")? {
        Some("test") => AcKind::Test,
        None | Some("non-test") => AcKind::NonTest,
        Some(other) => {
          return Err(args_err(
            path,
            format!("`{other}` is not a criterion kind -- expected `test` or `non-test`"),
          ));
        }
      };
      // The subject is the label the row was stored under, as the CLI's door
      // reports it (issue I0bbeadf).
      let created = f.ac_new(&st, id, text, kind)?;
      Ok(outcome_json(&created.outcome, &created.label))
    }
    "ac edit" => {
      let st = spec(path, f, need_s(path, map, "stid")?)?;
      let id = need_s(path, map, "acid")?;
      let text = opt_s(path, map, "text")?.map(str::to_string);
      let note = opt_s(path, map, "note")?.map(str::to_string);
      Ok(outcome_json(&f.ac_edit(&st, id, text, note)?, id))
    }
    "ac satisfy" => {
      let st = spec(path, f, need_s(path, map, "stid")?)?;
      let id = need_s(path, map, "acid")?;
      let evidence = opt_s(path, map, "evidence")?.unwrap_or_default();
      Ok(outcome_json(&f.ac_satisfy(&st, id, evidence)?, id))
    }
    "ac unsatisfy" => {
      let st = spec(path, f, need_s(path, map, "stid")?)?;
      let id = need_s(path, map, "acid")?;
      Ok(outcome_json(&f.ac_unsatisfy(&st, id)?, id))
    }
    "ac descope" => {
      let st = spec(path, f, need_s(path, map, "stid")?)?;
      let id = need_s(path, map, "acid")?;
      // Read as the CLI reads it (issue 0713).
      let to = crate::render::descope_target(opt_s(path, map, "to")?.unwrap_or_default())
        .map_err(|e| failure_args(path, &e))?;
      let by = opt_s(path, map, "by")?;
      let reason = opt_s(path, map, "reason")?;
      Ok(outcome_json(&f.ac_descope(&st, id, &to, by, reason)?, id))
    }
    "ac withdraw" => {
      let st = spec(path, f, need_s(path, map, "stid")?)?;
      let id = need_s(path, map, "acid")?;
      let reason = opt_s(path, map, "reason")?.unwrap_or_default();
      let by = opt_s(path, map, "by")?;
      Ok(outcome_json(&f.ac_withdraw(&st, id, reason, by)?, id))
    }
    "ac rescope" => {
      let st = spec(path, f, need_s(path, map, "stid")?)?;
      let id = need_s(path, map, "acid")?;
      Ok(outcome_json(&f.ac_rescope(&st, id)?, id))
    }
    "ac reinstate" => {
      let st = spec(path, f, need_s(path, map, "stid")?)?;
      let id = need_s(path, map, "acid")?;
      Ok(outcome_json(&f.ac_reinstate(&st, id)?, id))
    }

    // ----- acceptance tests -----
    "at list" => {
      let target = spec(path, f, need_s(path, map, "stid")?)?;
      Ok(json!({ "tests": val(path, &f.at_list(&target)?)? }))
    }
    "at lint" => {
      let target = spec(path, f, need_s(path, map, "stid")?)?;
      let report = f.at_lint(&target)?;
      // `rows` is the WALKED total and keeps its spelling; the machine surface
      // gains what the human one gained (0273), rather than being left as the
      // one reader still told that walked means examined.
      //
      // `closed_contract_drift` is null on a thread that is not Completed, and on
      // a Completed one the rows whose citation no longer carries their id, one
      // object each and empty when none has drifted (issue 0698): the advisory
      // lines `at lint` prints, never among `findings`, which alone gate.
      let drift = report.closed_contract_drift.as_ref().map(|drifted| {
        drifted
          .iter()
          .map(|(at, finding)| json!({ "at": at, "finding": finding }))
          .collect::<Vec<_>>()
      });
      Ok(json!({
        "findings": report.findings,
        "rows": report.rows,
        "examined": report.examined,
        "unexamined": {
          "not_a_test": report.unexamined.not_a_test,
          "not_a_test_with_verdict": report.unexamined.not_a_test_with_verdict,
          "no_verdict": report.unexamined.no_verdict,
          "no_readable_citation": report.unexamined.no_readable_citation,
        },
        "closed_contract_drift": drift,
        "followed": followed_json(&report.followed),
      }))
    }
    "at green" | "at red" | "at na" => {
      let st = spec(path, f, need_s(path, map, "stid")?)?;
      let id = need_s(path, map, "atid")?;
      let status = match path {
        "at green" => AtStatus::Green,
        "at red" => AtStatus::Red,
        _ => AtStatus::Na,
      };
      let note = opt_s(path, map, "note")?;
      Ok(outcome_json(&f.at_set(&st, id, status, note)?, id))
    }
    "at new" => {
      let st = spec(path, f, need_s(path, map, "stid")?)?;
      let id = need_s(path, map, "atid")?;
      let covers = strings(path, map, "covers")?.unwrap_or_default();
      let kind = match opt_s(path, map, "kind")? {
        None | Some("test") => intentsvcs::model::AtKind::Test,
        Some("non-test") => intentsvcs::model::AtKind::NonTest,
        Some(other) => {
          return Err(args_err(
            path,
            format!("`{other}` is not an acceptance-test kind -- expected `test` or `non-test`"),
          ));
        }
      };
      let file = opt_s(path, map, "file")?.map(str::to_string);
      let prose = opt_s(path, map, "prose")?.map(str::to_string);
      let note = opt_s(path, map, "note")?.map(str::to_string);
      let created = f.at_new(&st, id, kind, file, prose, covers, note)?;
      Ok(outcome_json(&created.outcome, &created.label))
    }
    "at edit" => {
      let st = spec(path, f, need_s(path, map, "stid")?)?;
      let id = need_s(path, map, "atid")?;
      let file = opt_s(path, map, "file")?.map(str::to_string);
      let prose = opt_s(path, map, "prose")?.map(str::to_string);
      // `None` when absent -- the facade reads absence as "not saying", and an
      // empty vec would silently clear the row's coverage (the arm's contract,
      // kept on this face).
      let covers = strings(path, map, "covers")?;
      let note = opt_s(path, map, "note")?.map(str::to_string);
      // **THE SAME CLOSED VOCABULARY THE CLI PARSES, REFUSED HERE RATHER THAN
      // COERCED.** A face that silently ignored an unreadable `kind` would
      // report success on a call that changed nothing.
      let kind = match opt_s(path, map, "kind")? {
        None => None,
        Some("test") => Some(intentsvcs::model::AtKind::Test),
        Some("non-test") => Some(intentsvcs::model::AtKind::NonTest),
        Some(other) => {
          return Err(args_err(
            path,
            format!("`kind` is `{other}` -- the vocabulary is `test` or `non-test`"),
          ));
        }
      };
      Ok(outcome_json(
        &f.at_edit(&st, id, file, prose, covers, note, kind)?,
        id,
      ))
    }

    // ----- issues -----
    "issues list" => {
      let kind = opt_s(path, map, "kind")?;
      let wanted = match kind.map(str::to_ascii_lowercase).as_deref() {
        // The one definition both faces and `outstanding` read (ST0079).
        None => Some(intentsvcs::outstanding::ISSUE_STATUS),
        Some("open") => Some(IssueStatus::Open),
        Some("closed") => Some(IssueStatus::Closed),
        Some("all") => None,
        Some(other) => {
          return Err(args_err(
            path,
            format!("`{other}` is not an issue bucket -- use one of open, closed, all"),
          ));
        }
      };
      let rows: Vec<&intentsvcs::model::Issue> = f
        .issue_list()
        .into_iter()
        .filter(|i| wanted.is_none_or(|w| i.status == w))
        .collect();
      Ok(json!({ "issues": val(path, &rows)? }))
    }
    "issues show" => {
      let number = issue_number(path, f, need_s(path, map, "id")?)?;
      val(path, f.issue_show(number)?)
    }
    // ST0079: the CLI's rows and counts, structured; `show` is the CLI's
    // vocabulary through the CLI's own parser.
    "outstanding" => {
      let show = match opt_s(path, map, "show")? {
        Some(raw) => crate::render::show_filter(raw).map_err(|why| args_err(path, why))?,
        None => intentsvcs::id::IdKind::ALL.to_vec(),
      };
      val(path, &f.outstanding(&show))
    }
    "issues add" => {
      let title = need_s(path, map, "title")?;
      let severity = opt_s(path, map, "severity")?;
      if let Some(bad) = severity
        && intentsvcs::model::IssueSeverity::parse(bad).is_none()
      {
        return Err(args_err(
          path,
          format!(
            "`{bad}` is not an issue severity -- name one of {}",
            intentsvcs::model::IssueSeverity::SPELLINGS.join(", ")
          ),
        ));
      }
      let body = opt_s(path, map, "body")?.unwrap_or_default();
      // Reporter is deliberately `None`: the CLI guesses one from the host's
      // environment, and a guess made on the server about a remote agent would
      // be a fabricated attribution. Absent renders as "nobody said".
      let number = f.issue_add(title, severity, None, body)?;
      Ok(json!({ "created": number.stored() }))
    }
    "issues close" => {
      let number = issue_number(path, f, need_s(path, map, "id")?)?;
      let reason = opt_s(path, map, "reason")?;
      Ok(outcome_json(
        &f.issue_close_with(number, reason)?,
        &number.stored(),
      ))
    }
    "issues open" => {
      let number = issue_number(path, f, need_s(path, map, "id")?)?;
      Ok(outcome_json(&f.issue_open(number)?, &number.stored()))
    }

    // ----- todo -----
    "todo" | "todo list" => val(path, &f.todo_buckets()?),
    "todo update" => {
      f.todo_update()?;
      Ok(json!({ "ok": true, "regenerated": intentsvcs::project::TODO_VIEW }))
    }

    // ----- doctor / agents -----
    // **THE ESCAPE HATCH: SHIPPED TO intentd, NEVER EXECUTED HERE.** The open
    // facade is touched for its root and nothing else -- a tool that ran the
    // document in this process would be the async runtime arriving through the
    // back door, which is the one thing the zero-dependency ruling forbids
    // (`hatch.rs` carries the whole argument). The arguments are refused
    // BEFORE any daemon is looked for, which is what keeps the roster drive
    // deterministic on a machine with or without one running.
    "graphql" => {
      let query = need_s(path, map, "query")?;
      let variables = crate::hatch::variables(opt_s(path, map, "variables")?)
        .map_err(|e| args_err(path, e.to_string()))?;
      Ok(crate::hatch::graphql(f.project().root(), query, variables)?)
    }
    // The shape of the entities an agent is about to manipulate -- vc's need
    // test says yes to this row by name. Store-free: the faces are generated
    // from the types, and `Facade::schema` is the door onto `faces::schema`,
    // the same home the global terminal verb answers from.
    "schema" => {
      let face = opt_s(path, map, "face")?;
      let faces = f.schema(face)?;
      if opt_b(path, map, "versions")? {
        val(
          path,
          &faces
            .iter()
            .map(|x| {
              json!({"face": x.name, "intent_ver": x.intent_ver, "key": x.key, "contract_ver": x.contract_ver})
            })
            .collect::<Vec<_>>(),
        )
      } else {
        val(
          path,
          &faces
            .iter()
            .map(|x| json!({"name": x.name, "content": x.content}))
            .collect::<Vec<_>>(),
        )
      }
    }
    // ----- Team Profiles (ST0092 WP-02) -----
    // Store-free, as `schema` is: the profiles belong to the install, and
    // each facade method delegates to `intentsvcs::teams`, the one home.
    "wb profile list" => {
      let profiles = f.wb_profile_list()?;
      Ok(json!(
        profiles
          .iter()
          .map(|p| json!({"name": p.name, "kind": p.front.kind, "mediator": p.front.mediator, "seats": p.front.seats}))
          .collect::<Vec<_>>()
      ))
    }
    "wb profile show" => {
      let name = need_s(path, map, "name")?;
      let (p, seats) = f.wb_profile_show(name)?;
      Ok(
        json!({"name": p.name, "kind": p.front.kind, "mediator": p.front.mediator, "seats": seats, "brief": p.brief}),
      )
    }
    "wb profile validate" => {
      let (findings, examined) = f.wb_profile_validate()?;
      Ok(json!({"valid": findings.is_empty(), "examined": examined, "findings": findings}))
    }
    "wb profile terms" => Ok(json!({"terms": f.wb_profile_terms()?})),
    "doctor" => {
      // **`Scope::All` HERE, AND THE ARGUMENT IS A DEAD END RATHER THAN A
      // PREFERENCE.** `--scope` narrows because a human terminal was buried
      // under history -- 96 of 331 fleet findings sat on closed threads. A
      // machine face is not buried, and it has no argv to widen with: the
      // table declares `--scope` `exposed_on_mcp: false`, so a narrowed MCP
      // report would name `out_of_scope: 50` at a caller with no way to reach
      // those fifty. A report pointing at something its own reader cannot open
      // is worse than a long one.
      //
      // **AND THE CALLER CANNOT DO THE NARROWING ITSELF**, which is what rules
      // out "return live and let the agent widen". Deciding a finding's thread
      // from `intent/.canon/st/STxxxx.json` is issue 0256 exactly, and pushing
      // that inference onto every consumer would spread the defect this flag
      // was built to avoid. If MCP ever needs the narrowing it gets a real
      // argument; it does not get a silent default.
      let report = Facade::doctor(
        f.project(),
        ctx,
        Some(f.store()),
        intentsvcs::doctor::Scope::All,
      );
      Ok(crate::render::doctor_json(&report))
    }
    "agents generate" => Ok(json!({ "content": f.agents_generate()? })),
    "agents validate" => {
      use intentsvcs::rootfiles::AgentsFileState as S;
      let report = f.agents_validate();
      let sections: Vec<Value> = report
        .sections
        .iter()
        .map(|(name, present)| json!({ "name": name, "present": present }))
        .collect();
      Ok(json!({
        "state": match report.state {
          S::Missing => "missing",
          S::Symlink => "symlink",
          S::NotRegular => "not-regular",
          S::Regular => "regular",
        },
        "sections": sections,
        "errors": report.errors(),
        "warnings": report.warnings(),
        "valid": report.errors() == 0,
      }))
    }

    // ----- the new-surface four -----
    "search" => {
      // **THE SAME TWO DOORS THE CLI HAS, AND THE SAME BOTH-OR-NEITHER RULE**
      // (AC-17.1 to AC-17.3). The envelope is rendered by `render::sql_json`,
      // the one home, so the tool and `--json` cannot answer differently for
      // one statement.
      if let Some(statement) = opt_s(path, map, "sql")? {
        if opt_s(path, map, "query")?.is_some() {
          return Err(args_err(
            path,
            "a text query and `sql` are two different questions, and this tool takes one"
              .to_string(),
          ));
        }
        let limit = match opt_s(path, map, "limit")? {
          None => None,
          Some(raw) => Some(raw.parse::<usize>().map_err(|_| {
            args_err(
              path,
              format!("`limit` must be a number of rows, not `{raw}`"),
            )
          })?),
        };
        let page = f.search_sql(statement, limit)?;
        return Ok(crate::render::sql_json(&page, statement));
      }
      // **THE STRUCTURAL DOORS ARE THE SAME FOUR-DOOR RULE THE CLI APPLIES**
      // (AC-24.3): one question per call, and the tool refuses two rather than
      // preferring one. An agent that asked for an outline AND a text search
      // gets told, instead of quietly receiving whichever the arm reached first.
      let outline = opt_s(path, map, "outline")?;
      let context = opt_s(path, map, "context")?;
      let asked = [
        ("query", opt_s(path, map, "query")?.is_some()),
        ("outline", outline.is_some()),
        ("context", context.is_some()),
      ];
      let named: Vec<&str> = asked
        .iter()
        .filter(|(_, given)| *given)
        .map(|(name, _)| *name)
        .collect();
      if named.len() > 1 {
        return Err(args_err(
          path,
          format!(
            "`{}` are different questions and this tool takes one",
            named.join("` and `")
          ),
        ));
      }
      // Issue 0428: the schema publishes these as strings, so each goes
      // through `strings()`, which takes one string or a list and refuses any
      // other type, rather than reading an array and dropping the rest. The
      // words themselves are checked in `intentsvcs`, once for every face
      // (ST0076 WP-04), so this tool refuses what the terminal refuses.
      let mut ask = intentsvcs::search::FilterWords {
        kinds: strings(path, map, "kind")?.unwrap_or_default(),
        tiers: strings(path, map, "tier")?.unwrap_or_default(),
        subkinds: strings(path, map, "subkind")?.unwrap_or_default(),
        langs: strings(path, map, "lang")?.unwrap_or_default(),
        target: opt_s(path, map, "target")?.map(str::to_string),
      }
      .check()
      .map_err(|refusal| {
        args_err(
          path,
          format!(
            "{} -- one of {}",
            refusal.problem,
            refusal.choices.join(", ")
          ),
        )
      })?;
      ask.path = opt_s(path, map, "path")?.map(str::to_string);
      ask.container = opt_s(path, map, "in")?.map(str::to_string);
      ask.limit = match opt_s(path, map, "limit")? {
        None => None,
        Some(raw) => Some(raw.parse::<usize>().map_err(|_| {
          args_err(
            path,
            format!("`limit` must be a number of rows, not `{raw}`"),
          )
        })?),
      };
      // **EVERY DOOR RECONCILES FIRST, THROUGH THE TERMINAL'S ONE STEP** (issue
      // 0669): `render::answered_after_reconcile`, so these four doors and the
      // terminal's four cannot disagree, and none reconciles beside a daemon
      // watching this tree. A repair the reconcile ran travels beside the answer
      // it preceded.
      if let Some(path_arg) = outline {
        let door = SearchDoor::Outline(path_arg);
        let (answer, repaired) = crate::render::answered_after_reconcile(f, door, &ask, true)
          .map_err(ServeError::Refused)?;
        return Ok(with_repair(
          search_json(path, &answer, &ask, door)?,
          repaired,
        ));
      }
      if let Some(name) = context {
        let door = SearchDoor::Context(name);
        let (answer, repaired) = crate::render::answered_after_reconcile(f, door, &ask, true)
          .map_err(ServeError::Refused)?;
        return Ok(with_repair(
          search_json(path, &answer, &ask, door)?,
          repaired,
        ));
      }
      // **A SEARCH ASKED ONLY ITS FILTERS** (ST0076 WP-04): the terminal's rule,
      // `SearchQuery::lists_symbols`, and the same facade call.
      let Some(query) = opt_s(path, map, "query")? else {
        if ask.lists_symbols() {
          let (answer, repaired) =
            crate::render::answered_after_reconcile(f, SearchDoor::Listing, &ask, true)
              .map_err(ServeError::Refused)?;
          return Ok(with_repair(
            search_json(path, &answer, &ask, SearchDoor::Listing)?,
            repaired,
          ));
        }
        return Err(args_err(
          path,
          "nothing to search for -- give `query`, `sql`, `outline` or `context`, or list symbols by their filters alone with `subkind`, `in` or `target`"
            .to_string(),
        ));
      };
      // **THE SAME FACADE CALL THE CLI MAKES, SERIALISED** (AC-19.2): one
      // envelope, two skins. Nothing is assembled here, so the tool cannot
      // answer a different shape from `--json` for the same question.
      // Issue 0372: reconcile first, so a daemonless answer is not a confident
      // subset of a tree that has moved -- and since 0669 through the CLI's own
      // step, which leaves a tree a daemon is watching to its watcher.
      let (answer, repaired) =
        crate::render::answered_after_reconcile(f, SearchDoor::Text(query), &ask, true)
          .map_err(ServeError::Refused)?;
      // The AC-06.4 distinction travels, and it is now READ OFF THE ENVELOPE
      // rather than asked as a second question: an answer over an index that
      // has not read the whole tree is not whole, and the envelope's `built`
      // already says so (ST4ef9a52, WP 8d3b94c2). The note carries the remedy.
      let note = answer.index.unbuilt_note();
      let mut envelope = search_json(path, &answer, &ask, SearchDoor::Text(query))?;
      if let (Some(object), Some(note)) = (envelope.as_object_mut(), note) {
        object.insert("note".to_string(), json!(note));
      }
      Ok(with_repair(envelope, repaired))
    }
    // **THE READ HALF OF THE INDEX FAMILY IS EXPOSED AND THE WRITE HALF IS NOT**
    // (the register's rows say so; `index rebuild` carries its withhold reason).
    // The tool answers the same summary the terminal renders, with the SKIPPED
    // PATHS in it -- an agent deciding whether to trust a search needs to know
    // which files are not in the index, and a count cannot answer that.
    "wb status" => {
      // **ONE ROW PER SEAT, JOINED IN THE LIBRARY** (ST0092 WP-06): the live
      // counts, the last pickup and the never-started mark are the facade's,
      // the fields the CLI's `--json` carries. Archived items and handled
      // messages are not counted, and the counts say so in their names.
      let status = f.wb_status(opt_b(path, map, "all")?)?;
      let rows: Vec<Value> = status
        .rows
        .iter()
        .map(|row| {
          json!({
            "node": row.board.node,
            // **THE COUNTS TRAVEL AND THE CONTENTS DO NOT.** An agent asking
            // who is on the board should not be handed every item and message
            // on it; `wb show` is the door for one board.
            "live_items": row.live_items,
            "live_messages": row.live_messages,
            "last_pickup": row.last_pickup,
            "never_started": row.never_started,
            // The hats the facade read live from the host's desk; null means
            // the desk could not be read, and the CLI's stderr names why.
            "hats": row.hats,
          })
        })
        .collect();
      // **THE ANSWER IS THE BARE ARRAY OF ROWS**, the shape the CLI's `--json`
      // answers.
      Ok(json!(rows))
    }
    "wb show" => {
      let node = str_arg(args, "node", path)?;
      let all = opt_b(path, map, "all")?;
      Ok(json!(f.board_read(node, all)?))
    }
    // The brief `wb pickup` carries, from the one facade function (ST0092
    // WP-06); a read, so it moves no heartbeat and records no session.
    "wb brief" => {
      let moniker = str_arg(args, "moniker", path)?;
      let launch = opt_b(path, map, "launch")?;
      Ok(json!(f.seat_brief(moniker, launch)?))
    }
    "wb clear" => {
      let node = str_arg(args, "node", path)?;
      let sender = str_arg(args, "sender", path)?;
      let handled = f.wb_clear(node, sender)?;
      Ok(
        json!({ "recipient": node, "sender": sender, "handled": handled, "written": f.take_written(node), "notes": intentsvcs::facade::notes_json(&f.take_notes()) }),
      )
    }
    // **`wb ask`, `wb announce` AND `wb decide` ARE NOT SERVED HERE, AND THE
    // FIELD DECIDES IT RATHER THAN THIS MATCH.** All three are `one-way` in the
    // register -- nothing on this surface un-sends a message or un-decides a
    // decision, and `wb clear` PRESERVES rather than deletes -- so the withhold
    // follows `recoverability` the way `st attach`'s does. The reason it matters
    // more here than the label suggests: `--node` is the acting-node parameter,
    // so exposure would let an agent write a permanent entry onto any board AS
    // any node, on the tier where nobody types the flag by hand. Revisit on the
    // row if the acting node ever comes from somewhere the caller does not
    // choose (ic's finding, vc's ruling, 2026-09-12).
    "wb pickup" => {
      let node = str_arg(args, "node", path)?;
      // The MCP server runs as the session's child and carries its id, so an
      // unnamed session defaults here exactly as it does on the CLI (0433).
      let session = crate::render::pickup_session(args.get("session").and_then(Value::as_str));
      let focus = args.get("focus").and_then(Value::as_str);
      let all = opt_b(path, map, "all")?;
      let mut picked = json!(f.wb_pickup(node, session.as_deref(), focus, all)?);
      picked["notes"] = intentsvcs::facade::notes_json(&f.take_notes());
      Ok(picked)
    }
    // **THE ESTATE IS THE HOST, AND THE FACADE ONLY DELEGATES** (ST0086): the
    // answer is the same from any project this server runs in. `estate status`
    // answers the reader's value whole -- the same serialisation the CLI's
    // `--format json` prints -- so an agent and the page read one contract.
    "estate status" => Ok(json!(f.estate_status()?)),
    "estate wip" => {
      let line = opt_s(path, map, "line")?;
      let clear = opt_b(path, map, "clear")?;
      let line = match (line, clear) {
        (Some(_), true) => {
          return Err(args_err(
            path,
            "give `line` to set the WIP line, or `clear` alone to remove it, not both".to_string(),
          ));
        }
        (None, false) => {
          return Err(args_err(
            path,
            "nothing to write: give `line`, or `clear: true` to remove this session's WIP line"
              .to_string(),
          ));
        }
        (line, _) => line,
      };
      // The server runs as the session's child and carries its id (measured
      // 2026-10-24 on every running `intent mcp`), so the tool takes no session
      // parameter an agent could misname.
      let Some(session) = crate::render::pickup_session(None) else {
        return Err(args_err(
          path,
          "this server runs in no Claude Code session, so there is no session to write a WIP line for".to_string(),
        ));
      };
      Ok(json!(f.estate_wip(&session, line)?))
    }
    // `estate todo`'s two tools (STae4f787/2a5d). `list` answers the view
    // whole, the same serialisation the CLI's `--json` prints. `update` writes
    // the view as the session this server runs in, which must hold the Desk,
    // and takes no session parameter, as `estate wip` takes none.
    "estate todo list" => Ok(json!(f.estate_todo()?)),
    "estate todo update" => {
      let Some(session) = crate::render::pickup_session(None) else {
        return Err(args_err(
          path,
          "this server runs in no Claude Code session, so no session here can hold the Desk to write the view".to_string(),
        ));
      };
      Ok(json!(f.estate_todo_update(&session)?))
    }
    "wb touch" => {
      let node = str_arg(args, "node", path)?;
      f.wb_touch(node)?;
      Ok(
        json!({ "node": node, "written": f.take_written(node), "notes": intentsvcs::facade::notes_json(&f.take_notes()) }),
      )
    }
    "wb release" => {
      let node = str_arg(args, "node", path)?;
      f.wb_release(node)?;
      Ok(
        json!({ "node": node, "status": "paused", "written": f.take_written(node), "notes": intentsvcs::facade::notes_json(&f.take_notes()) }),
      )
    }
    "wb archive" => {
      let node = str_arg(args, "node", path)?;
      // Issue 0627: `message` is a message this node sent, by `id` (its
      // address) and `to`, or every one its recipient has handled under
      // `handled`; the CLI arm takes the same three forms.
      if str_arg(args, "kind", path)? == "message" {
        let to = opt_s(path, map, "to")?;
        return match (opt_s(path, map, "id")?, opt_b(path, map, "handled")?, to) {
          (None, true, to) => {
            let sweep = f.wb_archive_handled(node, to)?;
            let stamped = |to: &str, at: &str| json!({ "to": to, "anchor": intentsvcs::views::board_stamp(at) });
            Ok(json!({
              "node": node,
              "archived": sweep.archived.iter().map(|m| stamped(m.recipient.as_str(), m.recorded_at.as_str())).collect::<Vec<_>>(),
              "live": sweep.live.iter().map(|(to, at)| stamped(to.as_str(), at.as_str())).collect::<Vec<_>>(),
              "written": f.take_written(node),
              "notes": intentsvcs::facade::notes_json(&f.take_notes()),
            }))
          }
          (Some(id), false, Some(to)) => {
            let moved = f.wb_archive_message(node, to, id)?;
            Ok(
              json!({ "node": node, "moved": moved, "written": f.take_written(node), "notes": intentsvcs::facade::notes_json(&f.take_notes()) }),
            )
          }
          _ => Err(args_err(
            path,
            "`message` takes `id`, the message's address, with `to`, or `handled` with no `id`",
          )),
        };
      }
      // Refused rather than ignored, as the CLI arm refuses them.
      if opt_s(path, map, "to")?.is_some() || opt_b(path, map, "handled")? {
        return Err(args_err(
          path,
          "`to` and `handled` name messages this node sent, and an item `kind` is an item on its own board",
        ));
      }
      let kind = crate::render::wb_item_kind(str_arg(args, "kind", path)?)
        .map_err(|e| failure_args(path, &e))?;
      let seq: u32 = str_arg(args, "id", path)?
        .parse()
        .map_err(|_| args_err(path, "`id` is the item's number on the board"))?;
      let moved = f.wb_archive(node, kind, seq)?;
      Ok(
        json!({ "node": node, "moved": moved, "written": f.take_written(node), "notes": intentsvcs::facade::notes_json(&f.take_notes()) }),
      )
    }
    "wb claim" => {
      let node = str_arg(args, "node", path)?;
      let id = str_arg(args, "id", path)?;
      let moved = f.wb_claim(node, id)?;
      Ok(
        json!({ "node": node, "id": id, "moved": moved, "written": f.take_written(node), "notes": intentsvcs::facade::notes_json(&f.take_notes()) }),
      )
    }
    "wb unclaim" => {
      let node = str_arg(args, "node", path)?;
      let id = str_arg(args, "id", path)?;
      let moved = f.wb_unclaim(node, id)?;
      Ok(
        json!({ "node": node, "id": id, "moved": moved, "written": f.take_written(node), "notes": intentsvcs::facade::notes_json(&f.take_notes()) }),
      )
    }
    "index status" => {
      let status = f.index_status()?;
      let mut skipped = serde_json::Map::new();
      for reason in intentsvcs::index::status::REASONS {
        let paths = status
          .skipped
          .get(reason.as_str())
          .cloned()
          .unwrap_or_default();
        skipped.insert(reason.as_str().to_string(), json!(paths));
      }
      Ok(json!({
        "held": status.held,
        // The per-language readiness travels to the tool too: an agent deciding
        // whether a structural answer can be empty-for-a-reason needs it more
        // than a human does, because it cannot ask a follow-up question.
        "grammars": status.grammars,
        "skipped": skipped,
        // Level 3 per language (ST0076 WP-05): an agent weighing a resolved
        // caller list needs the stale paths as much as the counts, and the
        // cause and remedy of a language that is not current (issue I58ea971).
        "resolution": intentsvcs::search::resolution_report(&status.resolution),
        // ST0090 WP-01: when the index was last reconciled, as the CLI's
        // report names it.
        "reconciled_at": status.reconciled_at,
        // ST4ef9a52, WP 1e95293d: whether the index has read the whole tree,
        // and every held file it did not parse, by language and reason, as
        // the CLI's report gives them. A search answer names a few and points
        // here.
        "built": status.built(),
        "built_at": status.built_at,
        "unindexed": status.unindexed,
        "empty": status.is_empty(),
      }))
    }
    "export" => {
      let format = opt_s(path, map, "format")?;
      match f.export(format)? {
        Exported::Document(text) => Ok(json!({ "document": text })),
        Exported::Realised(r) => {
          let counts = |c: &intentsvcs::realise::Counts| {
            json!({
              "threads": c.threads, "wps": c.wps, "issues": c.issues,
              "attachments": c.attachments, "views": c.views,
            })
          };
          Ok(json!({
            "realised": {
              "root": r.root.display().to_string(),
              "written": r.written.len(),
              "counts": counts(&r.counts),
              "totals": counts(&r.totals),
              "complete": r.complete(),
            }
          }))
        }
      }
    }
    "organize" => {
      // `--default` / `--force` are narrowed off this surface (the declaration
      // op ends in a terminal confirmation); the unknown-parameter check above
      // is what refuses them by name.
      // **`apply: true` REQUIRES THE DIGEST OF A PLAN THIS CALLER WAS SHOWN**
      // (hv, 2026-09-12: silent deletion). The terminal face previews, renders
      // the plan, asks a human and pins the act to what it printed. **THIS
      // SURFACE HAD NONE OF THAT**: one call removed files, and the first and
      // only account of which files was the response that came back after. A
      // machine caller has no moment of looking, so the moment is made into a
      // protocol -- call once to see the plan, then echo its `plan` back.
      //
      // **AND THE ECHO IS CHECKED, NOT MERELY REQUIRED.** A digest that no
      // longer matches means the estate moved between the two calls, and the
      // removals about to run are not the ones that were returned.
      let applying = opt_b(path, map, "apply")?;
      let shown = opt_s(path, map, "plan")?;
      if applying && shown.is_none() {
        return Err(args_err(
          path,
          "`apply: true` needs the `plan` of a preview you were shown: call this tool with `apply: false`, read the `plan` in the answer, and pass it back. Removing files that were never named to the caller is the one thing this tool will not do".to_string(),
        ));
      }
      let mode = if applying {
        intentsvcs::organize::Mode::Apply
      } else {
        intentsvcs::organize::Mode::Preview
      };
      let applied = mode == intentsvcs::organize::Mode::Apply;
      let report = f.organize_as_shown(mode, shown)?;
      let notes = intentsvcs::facade::notes_json(&f.take_notes());
      // **THROUGH THE PROJECT'S OWN ANSWER, like every other `rel` in this
      // file** (issue 0513). Until 2026-09-22 this one closure's body was
      // `p.display().to_string()`, so the door emitted absolute filesystem
      // paths under field names promising project-relative ones -- one wrong
      // spelling between the two correct ones in the `st hydrate` and
      // `st dehydrate` doors above, under the same name. THE NAME IS WHY IT
      // SURVIVED: a closure called `rel` reads as correct at every call site,
      // because the call sites are `rel(&report.hydrated)` and disclose
      // nothing, so the next field added to this payload would have inherited
      // the defect silently.
      let rel = |paths: &[std::path::PathBuf]| -> Vec<String> {
        paths.iter().map(|p| f.project().relative(p)).collect()
      };
      Ok(json!({
        "applied": applied,
        // **THE PREVIEW'S ANSWER CARRIES WHAT AN APPLY MUST ECHO.** Without it
        // the requirement above would be a wall with no door: a caller told to
        // pass a digest it was never given.
        "plan": report.digest,
        "hydrated": rel(&report.hydrated),
        "rewritten": rel(&report.rewritten),
        "unchanged": rel(&report.unchanged),
        "dehydrated": rel(&report.dehydrated),
        "unclaimed": rel(&report.unclaimed),
        "diverged": rel(&report.diverged),
        "pruned": rel(&report.pruned),
        // Refusals travel WITH the act (never silent) -- each rendered through
        // its own remedy, the one rendering.
        "refused": report.refused.iter().map(|e| e.render()).collect::<Vec<_>>(),
        "notes": notes,
      }))
    }
    "events" => {
      let limit = match map.get("limit") {
        None => None,
        Some(Value::String(n)) => Some(n.parse::<usize>().map_err(|_| {
          args_err(
            path,
            format!("`{n}` is not a count -- limit takes a whole number"),
          )
        })?),
        Some(Value::Number(n)) => match n.as_u64() {
          Some(v) => Some(v as usize),
          None => {
            return Err(args_err(
              path,
              format!("`{n}` is not a count -- limit takes a whole number"),
            ));
          }
        },
        Some(other) => {
          return Err(args_err(
            path,
            format!("`{other}` is not a count -- limit takes a whole number"),
          ));
        }
      };
      let filter = EventFilter {
        op: opt_s(path, map, "op")?.map(str::to_string),
        subject: opt_s(path, map, "subject")?.map(str::to_string),
        limit,
      };
      let page = f.events(&filter)?;
      Ok(crate::render::events_json(&page))
    }
    "id" => {
      // The CLI's own document (`render::id_json`), so the tool and
      // `--format json` cannot answer differently for one token.
      let tokens = strings(path, map, "token")?.unwrap_or_default();
      if tokens.is_empty() {
        return Err(args_err(
          path,
          "`token` is required: one or more ids, package addresses or addresses",
        ));
      }
      let mut answers = Vec::with_capacity(tokens.len());
      for token in &tokens {
        answers.push(f.id_of(token)?);
      }
      Ok(crate::render::id_json(&answers))
    }

    // The population check above admitted this path, so a fall-through here is
    // a roster/arm drift -- reported as the same UnknownTool the gate test
    // asserts against, never swallowed.
    _ => Err(ServeError::UnknownTool {
      path: path.to_string(),
    }),
  }
}

// ---------------------------------------------------------------------------
// serve()'s small vocabulary
// ---------------------------------------------------------------------------

fn args_err(path: &str, why: impl Into<String>) -> ServeError {
  ServeError::Args {
    path: path.to_string(),
    why: why.into(),
  }
}

/// A required string argument, refused BY NAME when it is absent or not a
/// string.
///
/// **ONE HELPER RATHER THAN THE SAME `ok_or_else` AT EACH CALL**: the arms that
/// take several of these would otherwise each spell the refusal, and the one
/// spelled differently is the one an agent cannot pattern-match on.
fn str_arg<'a>(args: &'a Value, name: &str, path: &str) -> Result<&'a str, ServeError> {
  args
    .get(name)
    .and_then(Value::as_str)
    .ok_or_else(|| args_err(path, format!("`{name}` is required and must be a string")))
}

/// A renderer-side refusal (`Failure`) rephrased as this surface's `Args`.
fn failure_args(path: &str, e: &crate::spine::Failure) -> ServeError {
  args_err(path, e.message().unwrap_or("refused").to_string())
}

/// Required string parameter.
fn need_s<'a>(path: &str, map: &'a Map<String, Value>, key: &str) -> Result<&'a str, ServeError> {
  match map.get(key) {
    Some(Value::String(s)) => Ok(s),
    Some(other) => Err(args_err(
      path,
      format!("`{key}` must be a string, not {other}"),
    )),
    None => Err(args_err(path, format!("`{key}` is required"))),
  }
}

/// Optional string parameter -- absent is `None`, a non-string is refused.
fn opt_s<'a>(
  path: &str,
  map: &'a Map<String, Value>,
  key: &str,
) -> Result<Option<&'a str>, ServeError> {
  match map.get(key) {
    None | Some(Value::Null) => Ok(None),
    Some(Value::String(s)) => Ok(Some(s)),
    Some(other) => Err(args_err(
      path,
      format!("`{key}` must be a string, not {other}"),
    )),
  }
}

/// Optional boolean parameter -- absent is `false`, a non-bool is refused.
fn opt_b(path: &str, map: &Map<String, Value>, key: &str) -> Result<bool, ServeError> {
  match map.get(key) {
    None | Some(Value::Null) => Ok(false),
    Some(Value::Bool(b)) => Ok(*b),
    Some(other) => Err(args_err(
      path,
      format!("`{key}` must be true or false, not {other}"),
    )),
  }
}

/// Optional list-of-strings parameter. The schema publishes repeated flags as
/// `string`, so a single string is accepted as a one-element list.
fn strings(
  path: &str,
  map: &Map<String, Value>,
  key: &str,
) -> Result<Option<Vec<String>>, ServeError> {
  match map.get(key) {
    None | Some(Value::Null) => Ok(None),
    Some(Value::String(s)) => Ok(Some(vec![s.clone()])),
    Some(Value::Array(items)) => {
      let mut out = Vec::with_capacity(items.len());
      for item in items {
        match item {
          Value::String(s) => out.push(s.clone()),
          other => {
            return Err(args_err(
              path,
              format!("`{key}` must be a list of strings; `{other}` is not a string"),
            ));
          }
        }
      }
      Ok(Some(out))
    }
    Some(other) => Err(args_err(
      path,
      format!("`{key}` must be a string or a list of strings, not {other}"),
    )),
  }
}

/// A thread or `<thread>/<package>` spelling through the CLI's one thread door,
/// a prefix completed by this facade, whose refusal reaches the client as the
/// facade's own error (ST0095 WP-07).
fn spec(path: &str, f: &intentsvcs::facade::Facade, raw: &str) -> Result<String, ServeError> {
  crate::render::thread_spec_with(
    raw,
    |head| f.resolve_thread(head).map_err(ServeError::from),
    |e| failure_args(path, &e),
  )
}

/// A `<ST>/<NN>` spelling resolved to its work-package scope, refusing a bare
/// thread the way `wp_target` does -- same rule, this face's rendering.
fn wp_scope(
  path: &str,
  f: &intentsvcs::facade::Facade,
  map: &Map<String, Value>,
) -> Result<(String, intentsvcs::id::WpId), ServeError> {
  let target = spec(path, f, need_s(path, map, "specifier")?)?;
  match target_in(path, f, &target)? {
    intentsvcs::id::Target::Package(thread, seq) => Ok((thread.stored(), seq)),
    intentsvcs::id::Target::Thread(_) => Err(failure_args(
      path,
      &crate::render::refused(&intentsvcs::id::not_a_package(&target)),
    )),
  }
}

/// A thread-or-package target at an MCP door: the library's one classifier
/// ([`intentsvcs::id::target`], ST1c2db93 P21), with a prefix completed by
/// this facade (ST0095 WP-07).
fn target_in(
  path: &str,
  f: &intentsvcs::facade::Facade,
  target: &str,
) -> Result<intentsvcs::id::Target, ServeError> {
  intentsvcs::id::target(
    target,
    || f.resolve_wp(target).map_err(ServeError::from),
    |r| failure_args(path, &crate::render::refused(&r)),
  )
}

/// An issue id through the CLI's one issue door, a prefix completed by this
/// facade, whose refusal reaches the client as the facade's own error (ST0095
/// WP-07).
fn issue_number(
  path: &str,
  f: &intentsvcs::facade::Facade,
  raw: &str,
) -> Result<intentsvcs::id::IssueId, ServeError> {
  crate::render::issue_id_with(
    raw,
    || f.resolve_issue(raw).map_err(ServeError::from),
    &|e| failure_args(path, &e),
  )
}

/// An address promoted from a bare id -- the caller's spelling, so a refusal
/// is an `Args` error carrying the promoter's own rendering.
fn promote(path: &str, raw: &str) -> Result<intentsvcs::address::Address, ServeError> {
  intentsvcs::address::promote(raw).map_err(|e| args_err(path, e.render()))
}

/// A search answer as the tool returns it: the envelope, and on an answer asked
/// by target the note the terminal prints (ST0076 WP-07). What level 3 could
/// not say is part of that answer, and the tool has no stderr to put it on.
/// A search envelope with the repair its reconcile ran, if any, beside the
/// answer it preceded: the one place every door of the tool says one (issue
/// 0669).
fn with_repair(mut envelope: Value, repaired: Option<intentsvcs::index::IndexRepair>) -> Value {
  if let (Some(object), Some(repair)) = (envelope.as_object_mut(), repaired) {
    object.insert("repaired".to_string(), json!(repair.sentence()));
  }
  envelope
}

/// `ask` is the query the branch asked, and `door` is the door that asked it:
/// the note names where level 3 could not answer only for an answer that asks
/// references, as every face does (issue I58ea971), and an outline names its
/// file once, as the terminal's `--json` does (issue Ie844c4a).
fn search_json(
  path: &str,
  answer: &intentsvcs::search::SearchAnswer,
  ask: &intentsvcs::search::SearchQuery,
  door: SearchDoor<'_>,
) -> Result<Value, ServeError> {
  let mut envelope = match door {
    SearchDoor::Outline(file) => answer
      .outline_json(file, ask)
      .map_err(|e| unserialisable(path, &e))?,
    _ => val(path, answer)?,
  };
  let by_context = matches!(door, SearchDoor::Context(_));
  let mut parts: Vec<String> = answer
    .target
    .as_ref()
    .and_then(|_| answer.symbol_note())
    .into_iter()
    .collect();
  parts.extend(answer.resolution_notes(ask, by_context));
  if !parts.is_empty()
    && let Some(object) = envelope.as_object_mut()
  {
    object.insert("note".to_string(), json!(parts.join("; ")));
  }
  Ok(envelope)
}

/// `serde_json::to_value` with the failure named. It cannot fail on these
/// derive-serialised types in practice; if it ever does, the message says
/// build defect rather than blaming the caller's arguments.
fn val<T: serde::Serialize + ?Sized>(path: &str, value: &T) -> Result<Value, ServeError> {
  serde_json::to_value(value).map_err(|e| unserialisable(path, &e))
}

/// The failure [`val`] names, for every result that could not be serialised.
fn unserialisable(path: &str, e: &serde_json::Error) -> ServeError {
  args_err(
    path,
    format!("build defect -- the result could not be serialised: {e}"),
  )
}

/// The gate's verdict, projected: the word, the fiat count, the waiting ids,
/// and the face's own line (`line` for `ac gate`, `status_line` for
/// `ac status` -- the caller picks, this shape carries it).
fn verdict_json(verdict: &Verdict, line: &str) -> Value {
  let word = match verdict {
    Verdict::Pass { .. } => "pass",
    Verdict::Exempt { .. } => "exempt",
    Verdict::Blocked { .. } => "blocked",
  };
  json!({
    "verdict": word,
    "fiat": match verdict {
      Verdict::Pass { fiat, .. } => *fiat,
      _ => 0,
    },
    "unsatisfied": match verdict {
      Verdict::Blocked { unsatisfied, .. } => unsatisfied.clone(),
      _ => Vec::new(),
    },
    "followed": followed_json(verdict.followed()),
    "line": line,
  })
}

/// The rows the gate followed to another line (3.5.4 attendee finding A3(b)),
/// one object each: the `followed:` lines the CLI prints, as fields.
fn followed_json(rows: &[intentsvcs::contract::Followed]) -> Vec<Value> {
  rows
    .iter()
    .map(|row| {
      json!({
        "at": row.at,
        "file": row.file,
        "cited": row.cited,
        "line": row.line,
        "command": row.command(),
      })
    })
    .collect()
}

// ---------------------------------------------------------------------------
// MCP resources (AC-09.5)
//
// A resource is a model entity read through its EXISTING facade door and
// rendered by `crate::show` -- so its contents ARE the CLI read, byte for byte,
// rather than a second rendering that agrees today.
//
// **THE URI IS AN `intent://` ADDRESS, PARSED AND RENDERED BY `address.rs` --
// NEVER SPELLED HERE.** That scheme (D57-8) is the estate's ONE home for
// addressing an entity, and `address_resolution_single_home::no_second_resolver_exists`
// guards it: an earlier cut of this module hand-wrote `intent:///thread/<id>`,
// which was a second resolver AND the wrong grammar -- the scheme is plural
// (`intent:///threads/ST0056`, `intent:///threads/<st>/wp/<n>`,
// `intent:///issues/<n>`), and the singular `/thread/…` is `nav.rs`'s TUI/web
// path, a DIFFERENT single-home grammar. So `resource_list` builds each URI by
// rendering an `address::Entity` and `resource_read` recovers the entity with
// `address::parse`; the three entity forms that have a `*_show` door become
// resources and every other address is refused as not-a-resource. wip.md and
// the whiteboard boards are deliberately NOT resources -- they have no facade
// door and no CLI read to match, so serving them would assert agreement with
// nothing (the reworded AC-09.5, and the design at
// `intent/st/ST0056/parity/ac-09_5-resources-design.md`).
// ---------------------------------------------------------------------------

/// One resource the server serves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
  pub uri: String,
  pub name: String,
}

/// Why a `resources/read` could not be answered. `Refused` is the facade's own
/// refusal; the two `BadUri` shapes are the URI never naming a resource.
#[derive(Debug, thiserror::Error)]
pub enum ResourceError {
  #[error("`{uri}`: {why}")]
  BadUri { uri: String, why: String },
  /// The facade refused the read: a record not here, or an id it does not
  /// name, in its own words. Boxed for the reason [`ServeError::Refused`] is.
  #[error(transparent)]
  Refused(Box<FacadeError>),
}

impl From<FacadeError> for ResourceError {
  fn from(e: FacadeError) -> Self {
    Self::Refused(Box::new(e))
  }
}

impl ResourceError {
  /// The operator-facing text, mirroring [`ServeError::render`].
  pub fn render(&self) -> String {
    match self {
      Self::Refused(e) => e.render(),
      other => other.to_string(),
    }
  }
}

/// Every concrete resource, enumerated from the facade: one per thread, work
/// package and issue. The URI is the entity's own `intent://` address; the name
/// is the first line the CLI read prints, so a listing reads the way `st list`
/// does.
pub fn resource_list(f: &Facade) -> Vec<Resource> {
  use intentsvcs::address::Entity;
  let mut out = Vec::new();
  for t in f.st_list() {
    out.push(Resource {
      uri: Entity::Thread { id: t.id.stored() }.local_url(),
      name: crate::show::thread_heading(t),
    });
    for wp in &t.wps {
      out.push(Resource {
        uri: Entity::Wp {
          thread: t.id.stored(),
          wp: intentsvcs::id::Spelled::Whole(wp.seq),
        }
        .local_url(),
        name: crate::show::work_package_heading(&t.id, wp),
      });
    }
  }
  for i in f.issue_list() {
    out.push(Resource {
      uri: Entity::Issue {
        id: i.number.stored(),
      }
      .local_url(),
      name: crate::show::issue_heading(i),
    });
  }
  out
}

/// Read one resource by URI: recover the entity with `address::parse` -- the one
/// resolver -- take its facade door, render with `crate::show`. The returned
/// text is byte-identical to the equivalent `intent … show`, the same function
/// rendering both faces. An address whose entity has no `*_show` door is not a
/// resource and is refused.
pub fn resource_read(f: &Facade, uri: &str) -> Result<String, ResourceError> {
  use intentsvcs::address::Entity;
  let bad = |why: String| ResourceError::BadUri {
    uri: uri.to_string(),
    why,
  };
  let address = intentsvcs::address::parse(uri).map_err(|e| bad(e.render()))?;
  // **ANOTHER PROJECT'S ADDRESS IS REFUSED BY NAME BEFORE THE ENTITY IS
  // CONSULTED** (issue 0338 (i)). This read answered from THIS project for
  // `intent://other/threads/ST0001`, byte for byte: the silent form of the
  // defect, a wrong answer that looks exactly like a right one.
  intentsvcs::facade::require_local(&address)?;
  // A prefix in the address is completed as every other door completes one
  // (ST0095 WP-07), so each segment the arms below read is a stored id.
  match f.whole_address(&address)?.entity {
    Entity::Thread { id } => Ok(crate::show::thread(f.st_show(&id)?)),
    Entity::Wp { thread, wp } => {
      // `whole_address` completed any prefix, so the segment is whole; the
      // parse read it once (ST1c2db93 P9).
      let seq = match wp {
        intentsvcs::id::Spelled::Whole(seq) => seq,
        intentsvcs::id::Spelled::Prefix(hex) => {
          return Err(bad(intentsvcs::id::prefix_not_whole(&hex).message));
        }
      };
      let thread = intentsvcs::id::ThreadId::parse(&thread)
        .map_err(|_| bad("a work-package address begins with its thread's id".to_string()))?;
      let criteria = f.wp_criteria(&thread, seq)?;
      Ok(crate::show::work_package(
        &thread,
        f.wp_show(&thread, seq)?,
        &criteria,
      ))
    }
    Entity::Issue { id } => {
      let number = intentsvcs::id::IssueId::parse(&id)
        .map_err(|_| bad("an issue address ends in an issue id".to_string()))?;
      Ok(crate::show::issue(f.issue_show(number)?))
    }
    _ => Err(bad(
      "resources are threads, work packages and issues -- this address names another kind"
        .to_string(),
    )),
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::dispatch;

  fn all() -> Vec<Tool> {
    tools(&dispatch::table()).expect("the committed table generates every declared tool")
  }

  /// **THE POPULATION IS DERIVED, NEVER PINNED**: exactly the rows declaring
  /// both `exposed_on_mcp` and `facade` become tools -- so a row gaining its
  /// door joins by regeneration, and a narrow leaves the same way.
  #[test]
  fn every_exposed_row_with_a_door_is_a_tool_and_nothing_else_is() {
    let table = dispatch::table();
    // A row with a valued verb slot is one tool per verb (INV-11), but for a
    // verb that the slot withholds with its reason, read through the one
    // predicate the builder reads.
    let expected: Vec<String> = dispatch::shipped_entries(&table)
      .into_iter()
      .filter(|e| e.exposed_on_mcp)
      .flat_map(|e| match e.valued_slot() {
        Some(slot) => slot
          .values
          .iter()
          .filter(|v| !slot.withholds(v.as_str()))
          .map(|v| format!("{} {v}", e.path))
          .collect::<Vec<_>>(),
        None if e.facade.is_some() => vec![e.path.clone()],
        None => Vec::new(),
      })
      .collect();
    let got: Vec<String> = all().iter().map(|t| t.path.clone()).collect();
    assert_eq!(
      got, expected,
      "the tool population and the table's declaration disagree"
    );
    assert!(
      got.len() > 40,
      "only {} tools generated, which is too few to be the read's 59 -- the population query \
       has stopped reading the fields",
      got.len()
    );
  }

  /// **THE REFUSAL IS DRIVEN, NOT ASSUMED** (`AC-09.6`).
  ///
  /// The live table generates every tool cleanly, and it does so because ic
  /// narrowed all 21 exposed-with-no-facade rows at `f435cc10`. That green is
  /// the RIGHT outcome and it is NOT evidence the refusal works -- a `continue`
  /// where this arm belongs produces exactly the same green, which is the
  /// defect `AC-09.6` exists to end. So the offending row is PLANTED here.
  ///
  /// The population comes from [`dispatch::shipped_entries`] rather than a
  /// second walk of the families: the test must plant its row in the same set
  /// `tools` reads, and a hand-rolled traversal is how a fixture ends up
  /// somewhere the subject never looks. Measured the same day: a walk that
  /// descended into `flags` counted `graphql --variables` as a command row and
  /// reported 61 exposed where the production selector sees 60.
  #[test]
  fn an_exposed_row_with_no_facade_is_refused_by_name() {
    let mut table = dispatch::table();
    let victim = dispatch::shipped_entries(&table)
      .into_iter()
      .find(|e| e.exposed_on_mcp && e.facade.is_some())
      .map(|e| e.path.clone())
      .expect("the table must ship at least one exposed row with a facade");

    strip_facade(&mut table, &victim, true);

    let err = tools(&table).expect_err("an exposed row with no facade must refuse");
    assert_eq!(err.path, victim, "the refusal must name the offending row");
    assert_eq!(
      err.why, "the table exposes it on MCP and declares no `facade` to serve it",
      "the refusal must say what is wrong, not merely that something is"
    );
  }

  /// The other half of the same order, and the reason the arms cannot be
  /// swapped back: a row the table does not expose is LEGITIMATELY skipped, so
  /// stripping its facade must stay silent. Without this, "refuse a missing
  /// facade" would read as license to refuse every row lacking one.
  #[test]
  fn an_unexposed_row_with_no_facade_is_skipped_in_silence() {
    let mut table = dispatch::table();
    let victim = dispatch::shipped_entries(&table)
      .into_iter()
      .find(|e| !e.exposed_on_mcp)
      .map(|e| e.path.clone())
      .expect("the table must ship at least one unexposed row");

    strip_facade(&mut table, &victim, false);

    let generated = tools(&table).expect("an unexposed row is not this arm's business");
    assert!(
      !generated.iter().any(|t| t.path == victim),
      "`{victim}` is not exposed and must not have become a tool"
    );
  }

  /// Plant the offending shape on ONE row, by path.
  ///
  /// `shipped_entries` hands out shared references, so the choice is made
  /// through it and the mutation is applied by path equality over both homes a
  /// shipped entry can live in -- a family's `entries` and `new_surface`.
  fn strip_facade(table: &mut dispatch::Table, path: &str, exposed: bool) {
    let mut found = false;
    for entry in table
      .families
      .iter_mut()
      .flat_map(|f| f.entries.iter_mut())
      .chain(table.new_surface.iter_mut())
    {
      if entry.path == path {
        entry.facade = None;
        entry.exposed_on_mcp = exposed;
        found = true;
      }
    }
    assert!(
      found,
      "planted no fixture: `{path}` is in no family and not in new_surface"
    );
  }

  #[test]
  fn tool_names_are_unique_and_legal() {
    let tools = all();
    let mut names: Vec<&str> = tools.iter().map(|t| t.name.as_str()).collect();
    for n in &names {
      assert!(
        n.starts_with("intent_")
          && n
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
        "tool name `{n}` is outside the MCP-safe charset"
      );
    }
    names.sort_unstable();
    let before = names.len();
    names.dedup();
    assert_eq!(before, names.len(), "two rows generated the same tool name");
  }

  /// **THE SAFETY FACT LEADS OR RIDES EVERY DESCRIPTION** -- `AC-09.1`'s
  /// extension: the identical destructive operation must not warn a CLI agent
  /// and say nothing to an MCP agent. Driven on the sharpest row the table
  /// carries: `at green` is `one-way` because issue 0033 destroys the row's
  /// authored note.
  #[test]
  fn descriptions_carry_the_d45_projection_and_one_way_says_so() {
    let tools = all();
    for t in &tools {
      assert!(
        t.description.contains("`read`") || t.description.contains("`mutate`"),
        "`{}`'s description carries no safety fact: {:?}",
        t.name,
        t.description
      );
      if t.read_or_mutate == "mutate" {
        assert!(
          t.description.contains("reversible")
            || t.description.contains("idempotent")
            || t.description.contains("ONE-WAY"),
          "mutation `{}` says nothing about recoverability: {:?}",
          t.name,
          t.description
        );
      }
    }
    let green = tools
      .iter()
      .find(|t| t.path == "at green")
      .expect("at green is exposed with a door");
    assert!(
      green.description.contains("ONE-WAY"),
      "the one-way mutation must SAY one-way to the surface with less context: {:?}",
      green.description
    );
  }

  /// **EVERY DOOR THAT NAMES THE CLAIM FORMS NAMES THEIR ONE HOME,
  /// `model::CLAIM_ADDRESS_FORMS`** (issue 0530). 0519 gave the sentence one
  /// home for the two refusal doors, and the doors it did not reach went
  /// stale or blank: this schema's `claim-address` description restated it in
  /// its own words, the register gave `wb claim`'s and `wb unclaim`'s `id` no
  /// help at all, so `--help` printed a bare `<ID>`, and the whiteboard skill
  /// still said a claim takes a thread or a work package. The schema now
  /// derives the sentence. The register and the skill hold a copy, which is
  /// legitimate only because this arm holds each one byte-equal to the
  /// constant, and the row explaining the verb must name every form.
  #[test]
  fn every_door_naming_the_claim_forms_names_the_one_home() {
    let forms = intentsvcs::id::CLAIM_ADDRESS_FORMS;
    let table = dispatch::table();
    let mut helped: Vec<&str> = Vec::new();
    for entry in dispatch::shipped_entries(&table) {
      for arg in entry.args.iter().filter(|a| a.kind == "claim-address") {
        let help = arg.help.as_deref().unwrap_or("");
        assert!(
          help.contains(forms),
          "`{}`'s `{}` help must carry the one-home sentence: {help:?}",
          entry.path,
          arg.name
        );
        helped.push(&entry.path);
      }
    }
    assert!(
      helped.contains(&"wb claim") && helped.contains(&"wb unclaim"),
      "both claim verbs take a claim-address, so both were held: {helped:?}"
    );

    let claim = dispatch::entry(&table, "wb claim").expect("wb claim is a row");
    let when = claim.when_to_use.as_deref().unwrap_or("");
    for form in forms.split('`').skip(1).step_by(2) {
      assert!(
        when.contains(&format!("`{form}`")),
        "wb claim's when_to_use must name `{form}`: {when}"
      );
    }

    let tool = all()
      .into_iter()
      .find(|t| t.path == "wb claim")
      .expect("wb claim is offered on MCP");
    let described = tool.input_schema["properties"]["id"]["description"]
      .as_str()
      .unwrap_or("");
    assert!(
      described.contains(forms),
      "the schema's claim-address description derives the one-home sentence: {described:?}"
    );

    let skill = std::fs::read_to_string(concat!(
      env!("CARGO_MANIFEST_DIR"),
      "/../../../../intent/plugins/claude/skills/in-whiteboard/SKILL.md"
    ))
    .expect("the whiteboard skill is in the tree");
    assert!(
      skill.contains(forms),
      "the whiteboard skill must name the claim forms as their one home says them"
    );
  }

  /// Every declared arg and every kept flag reaches the schema; required is
  /// exactly the args [`crate::dispatch::Arg::required`] names, the register's
  /// one reading of an arity, whose meaning `dispatch.rs`'s
  /// `an_arity_is_read_the_same_way_by_every_reader` checks; enums carry their
  /// values whichever of the three corpus spellings declared them.
  #[test]
  fn schemas_carry_every_declared_parameter() {
    let table = dispatch::table();
    let mut enums = 0usize;
    for t in all() {
      // A verb's tool is its row with the verb in its slot (INV-11).
      let (entry, verb) = super::served_row(&table, &t.path)
        .unwrap_or_else(|| panic!("`{}` is a tool no row serves", t.path));
      let props = t.input_schema["properties"]
        .as_object()
        .expect("schema has properties");
      let required: Vec<&str> = t.input_schema["required"]
        .as_array()
        .expect("schema has required")
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
      for a in entry
        .args
        .iter()
        .filter(|a| super::published_arg(a) && super::verb_takes_arg(entry, verb, a))
      {
        assert!(
          props.contains_key(&a.name),
          "`{}`: arg `{}` missing from the schema",
          t.path,
          a.name
        );
        assert_eq!(
          a.required(),
          required.contains(&a.name.as_str()),
          "`{}`: arg `{}` required-ness disagrees with its arity",
          t.path,
          a.name
        );
        if a.kind == "enum" {
          enums += 1;
          assert!(
            props[&a.name]["enum"].is_array(),
            "`{}`: enum arg `{}` published without its values",
            t.path,
            a.name
          );
        }
      }
      for f in entry
        .flags
        .iter()
        .filter(|f| super::published_flag(f) && super::verb_takes_flag(entry, verb, f))
      {
        let name = super::flag_name(f).expect("kept flags have long spellings");
        assert!(
          props.contains_key(&name),
          "`{}`: flag `--{name}` missing from the schema",
          t.path
        );
        if f.kind == "enum" {
          enums += 1;
          assert!(
            props[&name]["enum"].is_array(),
            "`{}`: enum flag `--{name}` published without its values",
            t.path
          );
        }
      }
    }
    assert!(
      enums > 5,
      "only {enums} enums swept; the corpus declares more, so the sweep is not reaching them"
    );
  }

  /// AT-04.4 / AC-04.2 (ST0076 WP-04): **the published text says what the index's
  /// references do not cover, in the words of the one home that knows.** The
  /// search row's `when_to_use` carries every language's sentence from
  /// `what_a_reference_misses` and the meanings of levels 1 and 2 verbatim, so
  /// a change that widens a language's references and leaves the text claiming
  /// the old gap fails here.
  #[test]
  fn the_published_text_carries_each_languages_reference_gap() {
    let table = crate::dispatch::table();
    let search = crate::dispatch::all_entries(&table)
      .find(|entry| entry.path == "search")
      .expect("the search row");
    let when = search
      .when_to_use
      .as_deref()
      .expect("search declares when_to_use");
    let levels = [
      intentsvcs::search::level_words(1),
      intentsvcs::search::level_words(2),
    ];
    {
      let (face, text) = ("when_to_use", when);
      for words in levels {
        assert!(
          text.contains(words),
          "{face} does not say `{words}`: {text}"
        );
      }
      for lang in ["rust", "elixir", "swift", "lua"] {
        if let Some(gap) = intentsvcs::index::symbols::what_a_reference_misses(lang) {
          assert!(
            text.contains(gap),
            "{face} does not carry {lang}'s gap `{gap}`: {text}"
          );
        }
      }
    }
  }

  /// ST4ef9a52 AT-378a75d1.1: **the published text takes the reader's rules
  /// from one home.** The search row's `when_to_use`, which is the search
  /// tool's description, carries every rule of
  /// `intentsvcs::search::published_rules`, so a text that drops a rule or
  /// words it differently fails here. The server's instructions point to that
  /// description and do not repeat it (3.7.1). The one comparison is
  /// `intentsvcs::search::rules_missing_from`.
  #[test]
  fn the_published_text_carries_each_rule_from_its_one_home() {
    let table = crate::dispatch::table();
    let search = crate::dispatch::all_entries(&table)
      .find(|entry| entry.path == "search")
      .expect("the search row");
    let when = search
      .when_to_use
      .as_deref()
      .expect("search declares when_to_use");
    let missing =
      intentsvcs::search::rules_missing_from(when, intentsvcs::search::published_rules());
    assert!(
      missing.is_empty(),
      "when_to_use does not carry the rules {missing:?}: {when}"
    );
  }

  /// 3.7.1: **A VERB'S TOOL SAYS WHEN TO USE THAT VERB, NOT ITS ROW.** The
  /// row's `when_to_use` is about the whole row, and it told the tool for
  /// `estate todo update`, which writes, to use it to read. Each verb that
  /// declares `value_when_to_use` publishes those words at the end of its
  /// tool's description, and none of the row's.
  #[test]
  fn a_verb_tool_says_when_to_use_its_verb_and_not_its_row() {
    let table = crate::dispatch::table();
    let published = all();
    let mut checked = 0usize;
    for entry in crate::dispatch::all_entries(&table) {
      let Some(slot) = entry.valued_slot() else {
        continue;
      };
      for (verb, when) in &slot.value_when_to_use {
        let path = format!("{} {verb}", entry.path);
        let tool = published
          .iter()
          .find(|t| t.path == path)
          .unwrap_or_else(|| panic!("`{path}` declares value_when_to_use and is no tool"));
        assert!(
          tool.description.ends_with(when.as_str()),
          "`{path}` does not end with its verb's words: {}",
          tool.description
        );
        if let Some(row) = &entry.when_to_use {
          assert!(
            !tool.description.contains(row.as_str()),
            "`{path}` still carries its row's when_to_use: {}",
            tool.description
          );
        }
        checked += 1;
      }
    }
    assert!(
      checked > 0,
      "no verb declares value_when_to_use, so this asserts nothing"
    );
  }

  /// How many characters of a tool's description, and of a server's
  /// instructions, Claude Code gives the model (issue I2cb3696). It cuts the
  /// rest and marks the cut with `[truncated]`. The client sets this bound, and
  /// this is its one name.
  const CLAUDE_CODE_CUT: usize = 4096;

  /// Issue I2cb3696: **EACH RULE IS IN THE PART OF EACH TEXT THAT CLAUDE CODE
  /// GIVES THE MODEL.** A rule after [`CLAUDE_CODE_CUT`] never reaches the
  /// model, whatever the whole text carries. The texts are the search tool's
  /// description as the server sends it (its help, its safety sentence and its
  /// `when_to_use`) and the server's instructions.
  #[test]
  fn each_rule_is_in_the_part_of_each_text_that_claude_code_gives_the_model() {
    let table = crate::dispatch::table();
    let search = all()
      .into_iter()
      .find(|tool| tool.path == "search")
      .expect("the search tool");
    // 3.7.1: each text fits whole, so no part of either is cut.
    for (face, text) in [
      ("the search tool's description", search.description.as_str()),
      ("mcp_instructions", table.mcp_instructions.as_str()),
    ] {
      assert!(
        text.chars().count() <= CLAUDE_CODE_CUT,
        "Claude Code gives the model the first {CLAUDE_CODE_CUT} characters of {face}, and it has {}",
        text.chars().count()
      );
    }
    let given: String = search.description.chars().take(CLAUDE_CODE_CUT).collect();
    let missing =
      intentsvcs::search::rules_missing_from(&given, intentsvcs::search::published_rules());
    assert!(
      missing.is_empty(),
      "Claude Code gives the model the first {CLAUDE_CODE_CUT} characters of the search tool's description, and these rules are after them: {missing:?}"
    );
  }

  /// **D37, ON THE NEW SURFACE, AS A SWEEP**: no Intent-internal tracker id
  /// in anything a tool publishes. The discrimination follows the guide's own
  /// shipped precedent (`guide.rs` emits `ST0000` in its example error): a
  /// ZERO id is a format illustration -- information about the OPERATOR's
  /// project -- while any specific id is information about us, which is the
  /// leak D37 names ("(ST0056 WP-06)" was the real instance). The sweep
  /// therefore bans specific-looking ids and admits only the format examples:
  /// the zero family and the waist's worked example.
  #[test]
  fn no_tracker_id_reaches_a_published_tool() {
    let heading = intentsvcs::id::WP_HEADING_PREFIX;
    let specific = |text: &str| {
      // A record id as a face prints it, of either family, read by the waist
      // (issue 0736), one whole word at a time: a word runs to the next
      // character that is not alphanumeric, and a package's heading keeps its
      // `WP-`. A format example (the zero family, the worked hashed example)
      // is not information about us.
      if let Some(id) = text
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .flat_map(|run| match run.strip_prefix(heading) {
          Some(rest) => vec![&run[..run.len() - rest.len() + rest.find('-').unwrap_or(rest.len())]],
          None => run.split('-').collect(),
        })
        .find(|word| intentsvcs::id::marked(word).is_some() && !intentsvcs::id::is_example(word))
      {
        return Some(id.to_string());
      }
      // Where a word starts: the first byte, or a byte after one that is not a
      // letter or a digit, so a `-` starts a word too (`pre-WP-06`).
      let bytes = text.as_bytes();
      let starts: Vec<usize> = (0..bytes.len())
        .filter(|&i| i == 0 || !bytes[i - 1].is_ascii_alphanumeric())
        .collect();
      // A criterion or test label, read by the waist's one reader (ST1c2db93).
      // Its group is digits or a git-style package's whole stored id, and the
      // zero family and the worked example are format examples to it.
      if let Some(label) = starts
        .iter()
        .find_map(|&i| intentsvcs::id::label_at(bytes, i).and_then(|end| text.get(i..end)))
      {
        return Some(label.to_string());
      }
      // A bare head-number, which this scanner also counts: a label's head or a
      // package's heading, then a number, eg `AC-09`, `WP-6` or the `WP-10` of
      // `WP-10a`. That is no label and no id a face prints, but hand-written
      // prose can leak one. The waist reads it (`intentsvcs::id::head_number_at`),
      // and a group of all zeros is a format example there.
      starts.iter().find_map(|&i| {
        intentsvcs::id::head_number_at(bytes, i)
          .and_then(|end| text.get(i..end))
          .map(str::to_string)
      })
    };
    // The detector's own controls: it must SEE a leak and PASS the zero forms.
    assert_eq!(specific("gate ST0056 blocked"), Some("ST0056".into()));
    assert_eq!(specific("per AC-1.2"), Some("AC-1.2".into()));
    assert_eq!(specific("eg ST0000 or AC-0.0 or AT-0.0"), None);
    // And a hashed id of each kind, which the ordinal grammar never saw, and an
    // ordinal joined to the next word by a hyphen (issue 0736).
    let thread = intentsvcs::id::ThreadId::from_origin("a planted thread").shown();
    let issue = intentsvcs::id::IssueId::from_origin("a planted issue").shown();
    let package = intentsvcs::id::WpId::from_origin("a planted package").heading();
    assert_eq!(specific(&format!("gate {thread} blocked")), Some(thread));
    assert_eq!(specific(&format!("see {issue}.")), Some(issue));
    assert_eq!(specific(&format!("owed by {package}")), Some(package));
    assert_eq!(specific("the ST0056-era rule"), Some("ST0056".into()));
    // And a label whose group is a git-style package's stored id, which the
    // digits-only grammar never saw: this origin's group opens with a letter.
    // The worked examples are format examples, a zero group with a real
    // sequence is a label, and so is a bare number behind a head (ST1c2db93).
    let label = intentsvcs::id::regrouped(
      "AC-01.2",
      intentsvcs::id::WpId::from_origin("a planted git-style package"),
    );
    assert_eq!(specific(&format!("per {label}")), Some(label));
    assert_eq!(specific(&intentsvcs::id::LabelKind::Test.examples()), None);
    assert_eq!(specific("per AC-00.1"), Some("AC-00.1".into()));
    assert_eq!(specific("per AC-09"), Some("AC-09".into()));
    // The waist's own form sentences are worked examples, not our records.
    for form in [
      intentsvcs::id::THREAD_ID_FORM,
      intentsvcs::id::ISSUE_ID_FORM,
      intentsvcs::id::WP_ADDRESS_FORM,
    ] {
      assert_eq!(specific(form), None, "`{form}` is a format example");
    }
    for t in all() {
      let published = format!("{} {} {}", t.name, t.description, t.input_schema);
      if let Some(leak) = specific(&published) {
        panic!(
          "tool `{}` publishes an Intent tracker id (`{leak}`): D37 -- a zero id is a format example, a specific one is information about us",
          t.name
        );
      }
    }
    // The server's instructions are published on every handshake (issue 0428).
    if let Some(leak) = specific(&crate::dispatch::table().mcp_instructions) {
      panic!("the server's instructions publish an Intent tracker id (`{leak}`)");
    }
  }

  /// **THE TWO-SIDED GATE.** The SERVED roster and the generated tool
  /// population are asserted equal in BOTH directions -- a row gaining its
  /// door without an arm, or an arm outliving its row, is a named diff here
  /// rather than a silent gap. `assert_eq` on sorted vecs IS both directions.
  #[test]
  fn the_roster_and_the_tool_population_agree_both_ways() {
    let mut tools: Vec<String> = all().iter().map(|t| t.path.clone()).collect();
    let mut served: Vec<String> = SERVED.iter().map(|s| s.to_string()).collect();
    tools.sort_unstable();
    served.sort_unstable();
    assert_eq!(
      served, tools,
      "the serving roster and the generated tool population disagree -- left is SERVED, right is tools()"
    );
  }

  /// A project the drive below can open: the same config shape
  /// `intentsvcs/tests/common` lays down, discovered from its root.
  fn fixture() -> (tempfile::TempDir, Facade) {
    let dir = tempfile::tempdir().expect("tempdir");
    let config = dir.path().join("intent").join(".config");
    std::fs::create_dir_all(&config).expect("mkdir .config");
    std::fs::write(
      config.join("config.json"),
      "{\n  \"intent_version\": \"3.0.0\",\n  \"project_name\": \"Fixture\",\n  \"author\": \"ic\",\n  \"intent_dir\": \"intent\",\n  \"languages\": [\"rust\"]\n}\n",
    )
    .expect("write config");
    let project = intentsvcs::project::Project::open(dir.path()).expect("open the fixture project");
    let ctx = FacadeContext::for_tests(
      "ic".to_string(),
      "00000000-0000-0000-0000-000000000000".to_string(),
      env!("CARGO_PKG_VERSION").to_string(),
    );
    let facade = Facade::open_in_memory(project, ctx).expect("open the in-memory facade");
    (dir, facade)
  }

  fn drive_ctx() -> FacadeContext {
    FacadeContext::for_tests(
      "ic".to_string(),
      "00000000-0000-0000-0000-000000000000".to_string(),
      env!("CARGO_PKG_VERSION").to_string(),
    )
  }

  /// **EVERY ROSTER PATH REACHES AN ARM.** Driven through a real in-memory
  /// facade with empty arguments: most calls refuse on a missing parameter or
  /// an empty estate, and every one of those answers is fine -- the one
  /// answer that fails this test is `UnknownTool`, which would mean the
  /// roster names a path the match does not serve.
  #[test]
  fn every_roster_path_reaches_an_arm() {
    let (_dir, mut facade) = fixture();
    let ctx = drive_ctx();
    for path in SERVED {
      let got = serve(&mut facade, &ctx, path, &json!({}));
      assert!(
        !matches!(got, Err(ServeError::UnknownTool { .. })),
        "`{path}` is on the SERVED roster and the match answered UnknownTool"
      );
    }
  }

  /// The population is the TABLE's: a path outside it is unknown, and so is a
  /// real command narrowed off this surface (`info`) -- the negative control
  /// proving the gate above can fail.
  #[test]
  fn a_path_off_the_roster_is_unknown() {
    let (_dir, mut facade) = fixture();
    let ctx = drive_ctx();
    for path in ["no such tool", "info", "st attach"] {
      assert!(
        matches!(
          serve(&mut facade, &ctx, path, &json!({})),
          Err(ServeError::UnknownTool { .. })
        ),
        "`{path}` must be UnknownTool on this surface"
      );
    }
  }

  /// `intent_schema` answers from the faces the types generate, per face or
  /// all, refuses an unknown face by name, and carries the two version markers
  /// when asked for versions instead of bodies.
  #[test]
  fn the_schema_tool_answers_from_the_faces_and_refuses_an_unknown_one() {
    let (_dir, mut facade) = fixture();
    let ctx = drive_ctx();

    let one =
      serve(&mut facade, &ctx, "schema", &json!({"face": "ddl.sql"})).expect("a known face");
    assert_eq!(one.as_array().map(Vec::len), Some(1), "{one}");
    assert_eq!(one[0]["name"], "ddl.sql");
    assert_eq!(
      one[0]["content"].as_str(),
      intentsvcs::faces::face("ddl.sql").as_deref(),
      "the tool's content is the face's, byte for byte"
    );

    let all = serve(&mut facade, &ctx, "schema", &json!({})).expect("every face");
    assert_eq!(
      all.as_array().map(Vec::len),
      Some(intentsvcs::faces::face_names().len()),
      "{all}"
    );

    let versions = serve(&mut facade, &ctx, "schema", &json!({"versions": true})).expect("markers");
    for row in versions.as_array().expect("a list") {
      assert_eq!(row["intent_ver"], intentsvcs::faces::INTENT_VER, "{row}");
      assert!(
        row["contract_ver"].as_str().is_some_and(|v| !v.is_empty()),
        "{row}"
      );
    }

    let unknown = serve(&mut facade, &ctx, "schema", &json!({"face": "not-a-face"}));
    assert!(
      matches!(
        &unknown,
        Err(ServeError::Refused(e))
          if matches!(**e, intentsvcs::facade::FacadeError::NoSuchFace { .. })
      ),
      "{unknown:?}"
    );
  }

  /// The hatch's arguments are refused BEFORE any daemon is looked for, so
  /// this drive is deterministic on a machine with or without one running --
  /// and neither refusal is `UnknownTool`, which is what the roster gate needs.
  #[test]
  fn the_hatch_refuses_its_arguments_before_reaching_for_a_daemon() {
    let (_dir, mut facade) = fixture();
    let ctx = drive_ctx();
    let missing = serve(&mut facade, &ctx, "graphql", &json!({}));
    assert!(
      matches!(&missing, Err(ServeError::Args { why, .. }) if why.contains("query")),
      "{missing:?}"
    );
    let bad = serve(
      &mut facade,
      &ctx,
      "graphql",
      &json!({"query": "{ threads { id } }", "variables": "[1]"}),
    );
    assert!(
      matches!(&bad, Err(ServeError::Args { why, .. }) if why.contains("--variables")),
      "{bad:?}"
    );
  }

  /// An unknown parameter is refused by name, never accepted-and-ignored --
  /// which is also what keeps a narrowed flag (`st list --width`,
  /// `organize --force`) OFF this surface rather than silently swallowed.
  #[test]
  fn an_unknown_parameter_is_refused_by_name() {
    let (_dir, mut facade) = fixture();
    let ctx = drive_ctx();
    for (path, args) in [
      ("st list", json!({ "width": "80" })),
      ("organize", json!({ "force": true })),
      ("doctor", json!({ "fix": true })),
    ] {
      match serve(&mut facade, &ctx, path, &args) {
        Err(ServeError::Args { why, .. }) => {
          assert!(
            why.contains("no parameter named"),
            "`{path}` refused for another reason: {why}"
          );
        }
        other => panic!("`{path}` with an unknown parameter answered {other:?}"),
      }
    }
  }

  /// **THE POSITIVE CONTROL ON THE DISPOSITION FILTER.** Its predecessor
  /// skipped `disposition == "drop"` against a vocabulary with no `drop` --
  /// it matched zero flags forever and published retired and intrinsic flags
  /// (`intent_doctor` advertised `fix` and `help`). This drives the filter at
  /// both poles: the corpus must CONTAIN non-keep flags on exposed rows, and
  /// none of them may reach a schema.
  #[test]
  fn the_keep_filter_is_live_and_non_keep_flags_stay_unpublished() {
    let table = dispatch::table();
    let mut non_keep_on_exposed = 0usize;
    for entry in dispatch::shipped_entries(&table)
      .into_iter()
      .filter(|e| e.exposed_on_mcp && e.facade.is_some())
    {
      for flag in entry.flags.iter().filter(|f| !f.ships()) {
        non_keep_on_exposed += 1;
        let name = super::flag_name(flag).expect("non-keep flags still spell a long name");
        let tool = all()
          .into_iter()
          .find(|t| t.path == entry.path)
          .expect("exposed row generates a tool");
        assert!(
          tool.input_schema["properties"].get(&name).is_none(),
          "`{}` publishes non-keep flag `--{name}`",
          entry.path
        );
      }
    }
    assert!(
      non_keep_on_exposed > 0,
      "no exposed row carries a non-keep flag, so the filter above was asserted against nothing -- the control is dead"
    );
    // The doctor row is the measured instance: `--fix` is `retire` and must
    // not be a parameter.
    let doctor = all()
      .into_iter()
      .find(|t| t.path == "doctor")
      .expect("doctor is exposed");
    assert!(
      doctor.input_schema["properties"].get("fix").is_none(),
      "doctor publishes `fix`, the exact flag the zero-match filter shipped"
    );
  }

  /// The narrowed flag key trims parameters off published schemas -- the
  /// measured instances from the 2026-08-30 narrow: terminal-channel flags on
  /// read tools.
  #[test]
  fn a_narrowed_flag_is_not_published() {
    for (path, param) in [
      ("st list", "width"),
      ("st list", "format"),
      ("at lint", "fix"),
      ("events", "format"),
      ("organize", "default"),
      ("organize", "force"),
    ] {
      let tool = all()
        .into_iter()
        .find(|t| t.path == path)
        .unwrap_or_else(|| panic!("{path} is exposed"));
      assert!(
        tool.input_schema["properties"].get(param).is_none(),
        "`{path}` publishes narrowed flag `{param}`"
      );
    }
  }

  /// A `subcommand` slot is not a parameter: each filling is its own tool.
  #[test]
  fn a_subcommand_slot_is_not_published() {
    let todo = all()
      .into_iter()
      .find(|t| t.path == "todo")
      .expect("todo is exposed");
    assert!(
      todo.input_schema["properties"].get("command").is_none(),
      "todo publishes its verb slot as a parameter"
    );
  }

  /// INV-11: an exposed row with a valued verb slot publishes one tool per
  /// verb, each taking its own `value_args` and never the slot itself. Driven
  /// on every such row the table ships, so it holds for the next one too.
  #[test]
  fn a_valued_slot_publishes_one_tool_per_verb() {
    let table = dispatch::table();
    let tools = all();
    let rows: Vec<&Entry> = dispatch::shipped_entries(&table)
      .into_iter()
      .filter(|e| e.exposed_on_mcp && e.valued_slot().is_some())
      .collect();
    assert!(
      !rows.is_empty(),
      "no exposed row has a valued slot, so this arm checks nothing"
    );
    for row in rows {
      let slot = row.valued_slot().expect("filtered above");
      for verb in &slot.values {
        let path = format!("{} {verb}", row.path);
        if slot.withholds(verb) {
          assert!(
            tools.iter().all(|t| t.path != path),
            "`{path}` is withheld with a reason and is published all the same"
          );
          continue;
        }
        let tool = tools
          .iter()
          .find(|t| t.path == path)
          .unwrap_or_else(|| panic!("`{path}` is not a tool"));
        assert_eq!(
          tool.read_or_mutate,
          row.read_or_mutate_of(Some(verb.as_str())),
          "`{path}` carries another class than its verb's"
        );
        let props = tool.input_schema["properties"]
          .as_object()
          .expect("an object schema");
        assert!(
          props.get(&slot.name).is_none(),
          "`{path}` publishes the verb slot `{}` as a parameter",
          slot.name
        );
        let mut published: Vec<&str> = props.keys().map(String::as_str).collect();
        published.sort_unstable();
        // What the row declares for this verb (INV-11): its `value_args`, or
        // every positional when the slot declares none, and its `value_flags`
        // that reach the published schema.
        let mut declared: Vec<String> = match slot.args_of(verb) {
          Some(names) => names.to_vec(),
          None => row
            .args
            .iter()
            .filter(|a| a.kind != "subcommand")
            .map(|a| a.name.clone())
            .collect(),
        };
        declared.extend(
          row
            .flags
            .iter()
            .filter(|f| super::published_flag(f) && super::verb_takes_flag(row, Some(verb), f))
            .filter_map(super::flag_name),
        );
        declared.sort_unstable();
        let declared: Vec<&str> = declared.iter().map(String::as_str).collect();
        assert_eq!(
          published, declared,
          "`{path}` publishes other parameters than its row declares for the verb"
        );
      }
    }
  }

  /// INV-11's positive control: an exposed valued row whose verb names no
  /// facade is refused at tool derivation, naming that verb's path.
  #[test]
  fn a_valued_slot_verb_with_no_facade_is_refused_by_name() {
    let mut table = dispatch::table();
    let mut victim = None;
    for entry in table
      .families
      .iter_mut()
      .flat_map(|f| f.entries.iter_mut())
      .chain(table.new_surface.iter_mut())
    {
      if !entry.exposed_on_mcp || victim.is_some() {
        continue;
      }
      let path = entry.path.clone();
      if let Some(slot) = entry
        .args
        .iter_mut()
        .find(|a| a.kind == "subcommand" && !a.values.is_empty())
      {
        // A published verb: a withheld one has no facade to take away.
        let Some(verb) = slot
          .values
          .iter()
          .find(|v| !slot.withholds(v.as_str()))
          .cloned()
        else {
          continue;
        };
        slot.value_facades.remove(&verb);
        victim = Some(format!("{path} {verb}"));
      }
    }
    let victim = victim.expect("planted no fixture: no exposed row has a valued slot");
    let err = tools(&table).expect_err("a verb with no facade must refuse");
    assert_eq!(err.path, victim, "the refusal names the verb's tool path");
  }

  /// A withheld verb is not published, and its declaration is the one way
  /// past AC-09.6: take the declaration away and the builder refuses that
  /// verb by name again (vc's ruling of 2026-12-01).
  // STae4f787 AT-2a5dbcb7.7: the arm below.
  #[test]
  fn a_withheld_verb_is_not_published_and_only_its_declaration_lets_it_pass() {
    let table = dispatch::table();
    let (row, verb) = dispatch::shipped_entries(&table)
      .into_iter()
      .filter(|e| e.exposed_on_mcp)
      .find_map(|e| {
        let slot = e.valued_slot()?;
        let verb = slot.value_withheld.keys().next()?;
        Some((e.path.clone(), verb.clone()))
      })
      .expect("no exposed row withholds a verb, so this arm checks nothing");
    let path = format!("{row} {verb}");
    assert!(
      tools(&table)
        .expect("the committed table derives its tools")
        .iter()
        .all(|t| t.path != path),
      "`{path}` is withheld and published"
    );
    let mut bad = dispatch::table();
    bad
      .families
      .iter_mut()
      .flat_map(|f| f.entries.iter_mut())
      .chain(bad.new_surface.iter_mut())
      .find(|e| e.path == row)
      .and_then(|e| e.args.iter_mut().find(|a| a.kind == "subcommand"))
      .expect("the row and its verb slot")
      .value_withheld
      .remove(&verb);
    let err = tools(&bad).expect_err("a verb neither served nor withheld must refuse");
    assert_eq!(err.path, path, "the refusal names the verb's tool path");
  }

  /// A verb's tool carries its verb's class, in its `read_or_mutate` and in
  /// its safety sentence (vc's ruling of 2026-12-01): `estate todo list` is a
  /// read beside the `update` that writes, as its twin `todo list` is.
  // STae4f787 AT-2a5dbcb7.6: the arm below.
  #[test]
  fn a_verbs_tool_carries_its_verbs_own_class() {
    let tools = all();
    let class = |path: &str| {
      let tool = tools
        .iter()
        .find(|t| t.path == path)
        .unwrap_or_else(|| panic!("`{path}` is not a tool"));
      (tool.read_or_mutate.clone(), tool.description.clone())
    };
    let (list, list_says) = class("estate todo list");
    assert_eq!(list, "read", "estate todo list writes nothing");
    assert!(
      list_says.contains("`read`") && !list_says.contains("`mutate`"),
      "the read tool's safety sentence says another class: {list_says:?}"
    );
    let (update, update_says) = class("estate todo update");
    assert_eq!(update, "mutate", "estate todo update writes the view");
    assert!(
      update_says.contains("`mutate`") && update_says.contains("idempotent"),
      "the write tool's safety sentence lost its class or its recoverability: {update_says:?}"
    );
    assert_eq!(
      list,
      class("todo list").0,
      "the estate's list and its twin on `todo` are one class"
    );
  }
}
