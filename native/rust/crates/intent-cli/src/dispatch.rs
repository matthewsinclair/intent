//! The dispatch table -- the command surface's single source of truth
//! (AC-05.1).
//!
//! `surface/dispatch-table.json` declares every family and entry, each carrying
//! its help text, arguments, flags, disposition and target state.
//! `surface/dispatch-table.md` is GENERATED from it; this module reads the JSON.
//!
//! **`surface/` is the authored mirror of `schema/`** (vc ruling, 2026-08-14).
//! `schema/` holds faces generated FROM the Rust types; `surface/` holds the
//! authored table those faces are generated FROM. Same committed-and-drift-
//! checked discipline, opposite direction -- which is why they are two
//! directories rather than one, and the authored-vs-generated line D02 exists
//! to hold stays visible in the layout.
//!
//! It lives at the workspace root rather than in the ST tree because
//! `intent st done` relocates a completed thread (`mv "$CURRENT_DIR"
//! "$NEW_DIR"`, `bin/intent_st:392`) into `intent/st/COMPLETED/`. Compiling
//! the table in from there would have broken the build the moment ST0056 was
//! marked Completed -- which happens in WP-12, the release itself.
//!
//! Root rather than inside this crate because its consumers span crates: the
//! clap surface here, and WP-09's MCP typed tool list and `intent llm` agent
//! guide (AC-09.1, AC-09.4). A crate-local SSOT would make two later work
//! packages reach sideways into a peer crate for their own source of truth.
//!
//! **It is compiled in with `include_str!`, so there is exactly one copy.**
//! Not a markdown parser over the generated view, and not a second
//! hand-authored list beside it -- either would be the drift AC-05.1 exists to
//! prevent, and Intent has paid for a second surface description before.
//!
//! **Deliberate exception to D05.** Unknown fields are PERMITTED here. The
//! table is a specification document that carries far more than the CLI
//! consumes, such as provenance and per-entry defect references. Strict
//! rejection belongs on canon the tool owns and writes; this is an artefact the
//! tool reads.

use serde::{Deserialize, Serialize};

/// The committed table, compiled into the binary.
///
/// `pub` so the one path literal has one home: `canon_keys_are_read.rs` reads
/// the same bytes this module parses, rather than reaching for the file by a
/// second `include_str!` that agrees until someone moves the table.
pub const TABLE: &str = include_str!("../../../../../surface/dispatch-table.json");

/// One declared value of a closed-domain field.
///
/// `target_states` spells the key `state` and the two disposition lists spell it
/// `value`; the alias takes both rather than making the reader care which list
/// they are holding.
#[derive(Debug, Clone, Deserialize)]
pub struct Vocab {
  #[serde(alias = "state")]
  pub value: String,
}

/// The dispatch table, as the binary reads it.
///
/// **DELIBERATELY NOT `deny_unknown_fields`, against a rule stated as a
/// blanket** (ic, 2026-08-16). `model.rs` opens with "Strictness (D05): every
/// struct is `deny_unknown_fields`", and that is right for the CANON types --
/// an unknown field in a `thread.json` is a defect and must be refused by name.
/// This is not a canon type. It is a REGISTER: a measurement record that also
/// carries `about` blocks, glosses, `mcp_review` notes, `field_overlap` and the
/// pair matrix, none of which the binary needs and all of which exist to be
/// read by people.
///
/// So the asymmetry is the design. Strict deserialisation here would mean a
/// Rust field for every prose block anyone adds to the register, and the first
/// time someone documented a decision in it the binary would stop loading its
/// own surface. **The note is here because the exemption was undiscoverable**:
/// a correctness-minded reader who has met the blanket rule adds
/// `deny_unknown_fields` for consistency and breaks canon that was never meant
/// to be typed. Newly-added keys deserializing away silently is the intended
/// behaviour, not an oversight -- `legal_pairs` landed exactly that way.
///
/// **And it is one of TWO mechanisms, which is why `key_classes` closes only
/// half the class** (cc, 2026-08-16, sent as text rather than edited in because
/// this file was live). The other half is a field that EXISTS, deserializes
/// correctly, and has no consumer: `Config.st_prefix` was the measured
/// instance. **It never lands in a `rest` map, so a key-set check reports
/// agreement**, and `dead_code` does not fire because a `pub` field on a `pub`
/// struct in a lib crate is reachable by definition. **The discriminator that
/// separates them is vc's: not "is this key read" but "does a consumer exist
/// and encode the value another way".**
///
/// That instance is gone -- hv retired `st_prefix`. The MECHANISM is what this
/// note is about, and the next instance will not be called `st_prefix`.
#[derive(Debug, Clone, Deserialize)]
pub struct Table {
  pub schema: String,
  #[serde(default)]
  pub measured_at: String,
  /// The root command's `--help` line (EXP-08).
  ///
  /// **Deliberately NOT `#[serde(default)]`, unlike `measured_at` above.** A
  /// missing `measured_at` degrades a provenance stamp; a missing root help
  /// would render an EMPTY about line on `intent --help` and look like a
  /// styling choice. That is the silent-empty class this contract has spent a
  /// day removing, so a table without this key refuses to load rather than
  /// shipping a blank first impression.
  pub root_help: String,
  /// What the MCP server tells a client on `initialize`, which a client puts
  /// in the model's context even when it lists the tools by name only (issue
  /// 0428). Not `#[serde(default)]`, for `root_help`'s reason: an empty text
  /// would look like a server with nothing to say.
  pub mcp_instructions: String,
  pub families: Vec<Family>,
  /// Top-level commands declared as single rows rather than as a family with
  /// child entries; every row here is dispositioned `new-surface`.
  ///
  /// They reach the surface through the same [`shipped_entries`] as everything
  /// else, because from the operator's side there is no difference: `intent
  /// search` is a command or it is not.
  #[serde(default)]
  pub new_surface: Vec<Entry>,
  #[serde(default)]
  pub invariants: Vec<Invariant>,
  /// **The declared vocabularies, read rather than restated.**
  ///
  /// Each of the three closed-domain string fields below used to be documented
  /// by a doc comment listing its values, and both of those comments were wrong:
  /// the entry disposition said three where the vocabulary has five, and
  /// `target.state` said five where it has six (ic, 2026-08-15). Neither was
  /// noticed, because the act that adds a value is not the act that updates a
  /// comment -- and `banana` on `st start` passed every check in the repo.
  ///
  /// So the values are not written down here at all. They are read from the
  /// table that declares them, and [`table`] refuses any row carrying a value
  /// none of them lists.
  #[serde(default)]
  pub target_states: Vec<Vocab>,
  #[serde(default)]
  pub entry_dispositions: Vec<Vocab>,
  #[serde(default)]
  pub flag_dispositions: Vec<Vocab>,
  /// The closed domain of [`Entry::recoverability`], declared beside the other
  /// three rather than written into a doc comment -- which is the mistake both
  /// of those comments made, and neither could tell.
  #[serde(default)]
  pub recoverability_values: Vec<Vocab>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Family {
  pub name: String,
  pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Entry {
  /// Space-separated, eg `st` or `st new`. The family entry is the bare name.
  pub path: String,
  #[serde(default)]
  pub help: String,
  /// What a MODEL needs to choose this tool, and to choose something else
  /// (AC-24.2): when to use it, and when not to.
  ///
  /// **A SECOND FIELD RATHER THAN A LONGER `help`, AND THE TWO READERS ARE WHY.**
  /// `help` is one line in a terminal, where a paragraph is noise; a tool
  /// description is the whole of what a model has to decide on, and the half
  /// that changes its behaviour is *when NOT to use this* -- which has no place
  /// in `--help` at all. Two renderings of one row for two readers is not two
  /// homes for one fact: the CLI's sentence and the model's paragraph say
  /// different things, and a row that tried to serve both would serve neither.
  ///
  /// **IT LIVES IN THE REGISTER, WHICH IS THE WHOLE POINT** -- the words a model
  /// matches on sit beside the row they describe, so a verb that changes meets
  /// its own description, and nothing in `mcp.rs` authors prose.
  #[serde(default)]
  pub when_to_use: Option<String>,
  #[serde(default)]
  pub args: Vec<Arg>,
  #[serde(default)]
  pub flags: Vec<Flag>,
  #[serde(default)]
  pub target: Target,
  /// One of [`Table::entry_dispositions`], which is where the values live and
  /// what [`table`] validates against. Not restated here: this comment said
  /// three when the vocabulary had five, and nothing could tell.
  #[serde(default)]
  pub disposition: String,
  /// The [`intentsvcs::wire::Op`] a daemon answers this path with, by name, or
  /// absent where no daemon can answer it.
  ///
  /// **THIS FIELD IS WHAT MAKES THE CLI's DAEMON ROSTER A PROJECTION RATHER
  /// THAN A SECOND HOME** -- the discharge condition
  /// `command_rosters_are_derived_or_declared.rs` records for `SERVED_BY_DAEMON`
  /// verbatim: *it discharges when `surface/dispatch-table.json` declares each
  /// path's serving `Op`, or its absence.*
  ///
  /// **ABSENCE IS THE DECLARATION FOR EVERY PATH A DAEMON CANNOT ANSWER**, and
  /// the vocabulary is closed by [`crate::render::serving_op_from_name`]. That
  /// is the refusal, and it is why the name is checked at LOAD rather than
  /// skipped at USE: an op named here that nothing can build is unservable, so
  /// honouring it would be impossible and ignoring it would report a clean
  /// table while the verb quietly lost daemon coverage.
  ///
  /// **A ROW MAY NAME A PAYLOAD-CARRYING OP, SINCE 2026-09-12.** The table
  /// cannot fill a payload, so the rule was *payload-free only*; `search`'s
  /// payload comes from the command line, and [`crate::render::serving_op_for`]
  /// builds it there. The table still declares only the NAME, which is the half
  /// it can state.
  #[serde(default)]
  pub serving_op: Option<String>,
  /// The other spelling of this row's capability, eg `edit --browser`.
  ///
  /// **INV-09: every spelling of one capability agrees about whether it
  /// exists.** `ST0058 AC-00.6` states that narrowly, for a flag and its
  /// subcommand twin, after `intent3 --version` returned rc=0 while `intent3
  /// version` returned the unwired marker. A twin that is present by one
  /// spelling and absent by the other is the defect; two spellings that AGREE
  /// are what the criterion asks for.
  ///
  /// **This field is a `declaration` in `key_classes`, so it is read rather
  /// than admired** -- `twin_spellings_agree.rs` walks it. A relation the
  /// register states and nothing checks is exactly the stale-canon shape the
  /// register's own orphan-invariant refusal exists to prevent.
  #[serde(default)]
  pub twin_of: String,
  /// The work package that owes this command, eg `WP-06`. Carried on
  /// `new_surface` rows; empty on ported ones, whose owner is WP-06 by default.
  ///
  /// This is what lets an unbuilt verb name the work package that owes it
  /// instead of a hardcoded number. The first version of that message said
  /// WP-06 for everything, which would have been a lie for `daemon` and `mcp`
  /// the moment anyone read it.
  #[serde(default)]
  /// Which work package owes the command. **Carried, not read** -- it is the
  /// table author's bookkeeping, and the CLI had one consumer for it (the
  /// unbuilt-verb message) until D37 ruled that our work-package numbers do not
  /// reach a user's terminal. Kept because the field is theirs and dropping it
  /// would make the table unparseable for a reason that is not the table's.
  pub owner_wp: String,
  /// Second spellings that must keep working, eg `outs` for `outstanding`.
  ///
  /// **Issue 0039: this was authored on rows and absent from this struct**, so
  /// serde dropped it in silence and the declared aliases did not exist in the
  /// binary at all.
  ///
  /// Registered by the spine for rows that SHIP, never unconditionally: an
  /// alias on a `retire` row would bring a retired command back through its
  /// old spelling.
  #[serde(default)]
  pub aliases: Vec<String>,
  /// Spellings that are ACCEPTED and never SHOWN.
  ///
  /// **A second list rather than a flag on the first, because they are two
  /// dispositions rather than one list with an attribute.** `aliases` above is
  /// registered VISIBLE on the stated ground that a declared alias is a
  /// documented spelling (`outs`) and a hidden one would be undiscoverable --
  /// "a different way of not shipping it". That reasoning is correct and stays.
  ///
  /// **This list is for the opposite case: a spelling accepted as a COURTESY
  /// that must never become a second name for the verb.** hv, 2026-08-19, on
  /// `organise`: _handle 'organise' and 'organize' but only ever show the 'z'
  /// version to keep things simple._ A courtesy spelling rendered anywhere --
  /// `--help`, the guide, an error message, the table's own view -- stops being
  /// a courtesy and becomes a second documented name, which is the outcome the
  /// ruling exists to prevent.
  ///
  /// **The tell is built in: if one of these ever appears in output, something
  /// is echoing the user's spelling back instead of naming the verb.**
  #[serde(default)]
  pub hidden_aliases: Vec<String>,
  /// Whether WP-09's MCP tool tier exposes this command (AC-09.1).
  ///
  /// **Deliberately NOT `#[serde(default)]`.** Every row carries it and ic's
  /// generator refuses an unclassified key, so a row without it is a broken
  /// table rather than an older one -- and the two plausible defaults are both
  /// wrong to pick silently. `false` would quietly withhold a command from the
  /// agent surface; `true` would quietly offer one. Refusing to load says which
  /// row is missing it, which is the only answer that does not guess.
  pub exposed_on_mcp: bool,
  /// `read` or `mutate` -- whether invoking this command can change the estate.
  ///
  /// Not `default` for the same reason, with a sharper edge: this is the field
  /// an agent tier gates safety on, and an absent value defaulting to `read`
  /// would present an unclassified command as safe to call unattended.
  pub read_or_mutate: String,
  /// Whether an MCP client loads this row's tool at session start, before
  /// any tool search (ST4ef9a52, WP 71b6eda4). The tool list marks the tool
  /// with `_meta: {"anthropic/alwaysLoad": true}`.
  ///
  /// An absent field means false, so `default` is correct here. Each tool
  /// that loads at session start adds to the context of every session.
  /// `gen_dispatch_table.sh` refuses the field on a row that is not exposed
  /// on MCP, that is not `read`, or that has a verb slot.
  #[serde(default)]
  pub mcp_always_load: bool,
  /// `reversible` / `idempotent` / `one-way` -- **can this surface put the
  /// estate back?** Declared on MUTATIONS only; `None` on a `read`, where the
  /// question is vacuous.
  ///
  /// **This field replaced one that was disproved before it shipped, and the
  /// disproof is why it is worth reading twice.** vc ruled that the policy
  /// withholding 13 leaves from MCP earns a declared field, and proposed
  /// `acts_upon` -- one modelled entity / the estate / the environment. The
  /// canary killed it: `lang init` and `lang remove` act upon the IDENTICAL
  /// thing and sit on opposite sides of the partition, as do `agents init`
  /// against `agents generate`, and `claude upgrade` against `claude skills`.
  /// **Any function of one field returns one answer for rows sharing that
  /// field's value**, so no classification of that property could reproduce
  /// the partition -- three families independently, which rules out a bad row.
  ///
  /// Recoverability is the property the policy was always about: nobody
  /// withheld `lang remove` because of what it touches, they withheld it
  /// **because you cannot get back what it deletes.** It survives any ruling
  /// about MCP, and it is the field a `--dry-run`, a confirmation prompt or an
  /// undo stack would each read.
  ///
  /// **CLASSIFIED AGAINST SHIPPED BEHAVIOUR, NEVER AGAINST INTENT** (vc's
  /// ruling). `at green` is `one-way` today because issue 0033 destroys the
  /// row's authored note, so the documented round trip moves the status back
  /// and does not restore the prior state. A field describing what a command is
  /// SUPPOSED to do is the `doctor` failure in advance -- there, `read_or_mutate`
  /// went on describing a `--fix` that had been retired underneath it, and the
  /// reasoning stayed sound about a subject that no longer existed.
  ///
  /// `Option` rather than a required `String` because the honest domain is
  /// mutations. The totality property -- every shipped mutation declares it, no
  /// read does -- is enforced by `gen_dispatch_table.sh`, which can say WHICH
  /// row is missing it. serde can only say that something was.
  #[serde(default)]
  pub recoverability: Option<String>,
  /// The one `Facade` method that serves this row on the MCP surface --
  /// declared by the AC-09.6 read (2026-08-30) for every exposed row with a
  /// clean single door, AHEAD of the WP-09 generator that consumes it, which
  /// is the same order `exposed_on_mcp` itself arrived in. `None` on a row
  /// still being decided: a facade gap, a namespace, an unwired row, or a
  /// narrow -- the read's report at
  /// `intent/st/ST0056/parity/ac-09_6-mcp-facade-read.md` classifies each.
  #[serde(default)]
  pub facade: Option<String>,
  /// The row whose every flag this row carries unchanged, eg `todo list`
  /// (STae4f787).
  ///
  /// **A CHECKED DECLARATION, NOT A RESOLUTION** (vc's ruling, 2026-12-01).
  /// The row keeps its flags in the file, so every reader of the raw table --
  /// the parity scripts and the generated views among them -- sees them
  /// without resolving anything. This names the one source row they copy, and
  /// [`table`] refuses at load a row that lacks one of the source's flags or
  /// carries it changed, a source that is absent, and a source that names a
  /// source of its own. So a copy cannot drift, and the source stays the one
  /// truth. A row may carry flags of its own beside the copies: `estate todo`
  /// holds its `done` verb's flags in the same list (INV-11).
  #[serde(default)]
  pub flags_of: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Arg {
  pub name: String,
  #[serde(rename = "type", default)]
  pub kind: String,
  #[serde(default)]
  pub arity: String,
  /// What the slot is, printed beside it by `--help` (issue 0522). `wb
  /// register --help` showed `[MONIKER]` with nothing beside it, so the one
  /// argument that says which node was the one nobody explained. A slot with
  /// no help renders bare, as every slot did before this field.
  #[serde(default)]
  pub help: Option<String>,
  /// For a `subcommand`-kind arg: the verbs that fill the slot.
  ///
  /// This is how the table expresses the surface's THIRD level -- `intent
  /// claude skills install` is `claude skills` with `install` in its verb slot,
  /// not a `claude skills install` row of its own. A spine that ignored these
  /// dropped 20-odd real commands and, where a free-form positional sat beside
  /// the slot, silently accepted invented ones.
  #[serde(default)]
  pub values: Vec<String>,
  /// One line of help per value, keyed by the value (issue 0332). The spine
  /// reads it as each value leaf's `.about()`, so `claude skills --help`
  /// lists what each verb does rather than a blank column. A value with no
  /// entry renders without one, and `spine`'s test names every such leaf.
  #[serde(default)]
  pub value_help: std::collections::BTreeMap<String, String>,
  /// When to use each verb and when not to, keyed by the verb. A verb's MCP
  /// tool publishes it in place of the row's `when_to_use`, which is about the
  /// whole row and can be wrong for one verb. A verb with no entry publishes
  /// none.
  #[serde(default)]
  pub value_when_to_use: std::collections::BTreeMap<String, String>,
  /// The flags each verb reads, keyed by the verb, each flag named by one of
  /// its spellings (issue 0661). A verb that takes no flag has an empty list.
  ///
  /// **A VERB'S FLAG SET IS DECLARED HERE AND NOWHERE ELSE.** The spine hangs
  /// only these on the verb's leaf, so `--help` lists what the verb reads and
  /// the parser refuses any other flag by name. Every leaf used to carry the
  /// entry's whole flag set while render kept each verb's real set in lists of
  /// its own, so `estate slots release --help` offered seven flags its verb
  /// refused. `check_vocabularies` refuses a key that is not a verb, a spelling
  /// that names no shipped flag of the entry, a verb with no key while the
  /// entry ships flags, and a shipped flag no verb takes.
  #[serde(default)]
  pub value_flags: std::collections::BTreeMap<String, Vec<String>>,
  /// Why a verb does not take a flag a sibling verb takes, keyed by the verb
  /// and then by one of the flag's spellings (agentic-engineering 0049).
  ///
  /// **THE REASON A REFUSAL USED TO GIVE, KEPT WHERE THE REFUSAL NOW IS.**
  /// Render refused `sync --all` and `install --dry-run` with a sentence saying
  /// why; once `value_flags` left those flags off the verbs, the parser refuses
  /// them first, and this is where that sentence lives so the parse refusal
  /// still says it (IN-AG-NO-SILENT-001). `check_vocabularies` refuses a key
  /// that is not a verb, a spelling that is no shipped flag of the entry, and a
  /// reason for a flag the verb takes.
  #[serde(default)]
  pub value_refusals:
    std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>,
  /// The positional args each verb takes, keyed by the verb, each named by the
  /// row's own arg name (ST0092 WP-02, ic's ruling of 2026-11-10). Absent, every
  /// verb takes every positional the row declares, as before. Present, the
  /// spine hangs only these on the verb's leaf and the MCP tool for the verb
  /// publishes only these, so `wb profile show` takes a name and `list` takes
  /// none. `check_vocabularies` holds it to the checks `value_flags` meets.
  #[serde(default)]
  pub value_args: std::collections::BTreeMap<String, Vec<String>>,
  /// The facade method each verb serves through on MCP, keyed by the verb
  /// (ST0092 WP-02, ic's ruling of 2026-11-10). An exposed row with a valued
  /// slot publishes one tool per verb, and a verb with no entry here is the
  /// same refusal as an exposed row with no `facade`, unless
  /// [`value_withheld`](Self::value_withheld) declares the verb.
  #[serde(default)]
  pub value_facades: std::collections::BTreeMap<String, String>,
  /// The class of each verb, keyed by the verb, for a row whose verbs do not
  /// share one (STae4f787/2a5d, vc's ruling of 2026-12-01). Absent, every verb
  /// takes the row's `read_or_mutate`. Present, it names every verb, and the
  /// row's class is the union of its verbs' classes: `mutate` when any verb
  /// mutates, `read` when none does. Each verb's MCP tool, the `written` in its
  /// answer and its safety sentence read it through
  /// [`Entry::read_or_mutate_of`], so `estate todo list` is a read beside the
  /// `update` that writes. `check_vocabularies` refuses every other shape.
  #[serde(default)]
  pub value_read_or_mutate: std::collections::BTreeMap<String, String>,
  /// The verbs that an exposed row does not publish on MCP, each with its
  /// reason, keyed by the verb (STae4f787/2a5d, vc's ruling of 2026-12-01).
  ///
  /// **THE DECLARATION IS THE ONE WAY PAST AC-09.6.** An exposed row's verb
  /// with no facade is refused at the load and at tool derivation, so a tool
  /// the table promises is never dropped without a word. Both read
  /// [`Arg::withholds`], so a verb named here is skipped by both and a verb in
  /// neither map is refused by both. `check_vocabularies` refuses a reason on
  /// a verb that has a facade, so the reason goes with its withhold, and a
  /// reason on a row that MCP does not expose.
  #[serde(default)]
  pub value_withheld: std::collections::BTreeMap<String, String>,
  /// What the slot means when the caller leaves it out.
  ///
  /// **Deserialized and validated for every arg, and given to clap as its
  /// `default_value` for an `enum` arg only** (`spine.rs`, issue 0039's
  /// remaining item). A `subcommand` default names a verb, which is a dispatch
  /// decision and not a value. `init`'s `string` default reads `"the current
  /// directory name"`, which is a DESCRIPTION OF A COMPUTATION rather than a
  /// value (ic, measured). Given to clap, it would make `intent init` name a
  /// project `the current directory name`. MCP has no clap, so an MCP door
  /// reads an `enum` default through [`arg_default`].
  ///
  /// The discriminator is the arg's own `type`, not a list of exempt names:
  /// `enum` and `subcommand` have a CLOSED domain, so a default has to name a
  /// member of it and `check_vocabularies` checks that it does. `string` has
  /// an open domain, so nothing can tell a value from a description of one --
  /// and the only row that is not a literal is the only `string` row.
  #[serde(default)]
  pub default: Option<String>,

  /// The flag whose presence makes this slot optional, if any.
  ///
  /// **Requiredness is CONDITIONAL for one row in the shipped surface and
  /// [`arity`](Self::arity) has no vocabulary for that** (ic, measured
  /// 2026-08-26). `critic` declares `lang` at `1` and carries `--languages`,
  /// an early-exit flag that answers before a language is read -- so clap
  /// refused `intent critic --languages` before the handler that would have
  /// satisfied it ever ran. It is the table's only instance, and it is not a
  /// fifth arity spelling: an arity is a fact about how many values the slot
  /// takes, and this is a fact about when it is owed.
  ///
  /// **Deliberately additive rather than a relaxed arity, and the difference
  /// is a ruling nobody has made.** Declaring `0..1` would have fixed the flag
  /// and ALSO moved bare `intent critic` from clap's 1 to the handler's 2 --
  /// the divergence `exit_codes.rs` records as dc's to rule, settled as a side
  /// effect of a change made for another reason. So [`required`](Self::required)
  /// is untouched and still answers for the guide's usage line, which is right:
  /// `intent critic <lang>` IS the ordinary invocation.
  #[serde(default)]
  pub required_unless: Option<String>,
}

impl Arg {
  /// Whether the caller must supply this slot -- ie whether its minimum is at
  /// least one.
  ///
  /// **These two predicates live on the model rather than in the spine because
  /// the spine stopped being their only reader** (ic, 2026-08-16). WP-09's
  /// agent guide renders the same arity into a usage line, and an arity is a
  /// fact about the table, not about clap -- a second reading of `0..n` in a
  /// second module is the Highlander failure with a delay fuse on it, since
  /// the two would agree until the table grew a fifth spelling.
  ///
  /// The vocabulary is four values and it is measured, not assumed: `1` (69),
  /// `0..1` (23), `0..n` (3) and `1..n` (2) across the shipped set.
  ///
  /// **`1..n` IS required, and `spine.rs` does not yet agree** -- a divergence
  /// this extraction found rather than introduced. `positionals` reads
  /// `arity == "1"` inline, so `intent lang init` with NO language PARSES and
  /// falls through to the unimplemented-command path, where v2 refuses it
  /// (`bin/intent_lang:251`, "missing language argument(s)"). Measured against
  /// the built binary: `at green` with its arguments absent is refused at exit
  /// 1, `lang init` with its argument absent is not refused at all. Latent
  /// only because `lang` is unwired; the day WP-07 wires it, the renderer is
  /// handed an empty list.
  ///
  /// **Stated as the SEMANTICS here rather than as the spine's behaviour**, so
  /// the guide tells an agent `<lang>...` -- which is true of the table and
  /// true of v2. The one-line repair is to point `positionals` at this method;
  /// it was deliberately not made in the same change, because `spine.rs` was
  /// held by a peer and a behaviour change split across two commits is worse
  /// than a divergence that is written down.
  pub fn required(&self) -> bool {
    matches!(arity_bounds(&self.arity), Some((min, _)) if min >= 1)
  }

  /// Whether the slot takes more than one value.
  ///
  /// **`0..n` is the table's open-ended spelling and carries neither `+` nor
  /// `*`**, so the obvious check for those two alone reads it as a single
  /// value -- which is the defect this predicate was extracted carrying, and
  /// the reason `ends_with('n')` is here rather than a tidier two-arm test.
  ///
  /// Proven by `tests::an_arity_is_read_the_same_way_by_every_reader`, which
  /// drives all four declared spellings and asserts the two open-ended ones
  /// come back repeated. Co-located deliberately: a proof that lives only in a
  /// commit message cannot answer "has this ever refused anything" without a
  /// `git log --follow` nobody runs before trusting a green.
  pub fn repeated(&self) -> bool {
    matches!(arity_bounds(&self.arity), Some((_, None)))
  }

  /// The spellings of the flags `verb` reads, from [`value_flags`](Self::value_flags);
  /// empty for a verb that takes none, and for a verb with no key, so a gap in
  /// the table builds a leaf that refuses a flag rather than one that accepts
  /// every flag the entry declares.
  pub fn flags_of(&self, verb: &str) -> &[String] {
    self.value_flags.get(verb).map_or(&[], Vec::as_slice)
  }

  /// Why `verb` does not take `given`, from
  /// [`value_refusals`](Self::value_refusals), when the table says. `given`
  /// matches a recorded spelling when one of `entry`'s flags answers to both,
  /// so `-f` finds a reason recorded under `--force`.
  pub fn refusal_of(&self, entry: &Entry, verb: &str, given: &str) -> Option<&str> {
    self
      .value_refusals
      .get(verb)?
      .iter()
      .find(|(spelling, _)| {
        spelling.as_str() == given
          || entry
            .flags
            .iter()
            .any(|f| f.answers_to(spelling) && f.answers_to(given))
      })
      .map(|(_, why)| why.as_str())
  }

  /// The positionals this verb takes, or `None` when the slot declares no
  /// `value_args` and every verb takes every positional.
  pub fn args_of(&self, verb: &str) -> Option<&[String]> {
    if self.value_args.is_empty() {
      return None;
    }
    Some(self.value_args.get(verb).map_or(&[], Vec::as_slice))
  }

  /// Does MCP withhold `verb`? Only when
  /// [`value_withheld`](Self::value_withheld) declares it. The one predicate
  /// that the load check and the MCP tool builder read, so the two cannot
  /// disagree about which verbs need a facade.
  pub fn withholds(&self, verb: &str) -> bool {
    self.value_withheld.contains_key(verb)
  }
}

/// The register's arity vocabulary, read as `(minimum, maximum)` values --
/// `None` for a maximum that is open, `None` for the whole answer when the
/// spelling is not one the register declares.
///
/// **THE VOCABULARY HAS ONE READER.** It had two, both on `Arg`, matching the
/// same four spellings independently: `required()` tested for a leading `1`
/// and `repeated()` for a trailing `n`, and each was a separate chance to
/// disagree with the table. Now that `Flag` declares `arity` too there would
/// have been three, and the third would have been in another file.
///
/// **The `+` and `*` arms are gone, and they were the ORIGINAL defect rather
/// than defensive breadth.** `repeated()` shipped testing for those two alone,
/// which read the table's own `0..n` as a single value; `ends_with('n')` was
/// added over the top rather than instead. Neither spelling occurs, and
/// `tests::an_arity_is_read_the_same_way_by_every_reader` is what makes
/// removing them safe rather than merely tidy: its closure check refuses any
/// spelling these four arms were never driven over, so a fifth cannot arrive
/// unnoticed and be silently read as non-repeating. That check now censuses
/// flags as well as args -- adding `arity` to `Flag` widened the corpus it
/// guards, and a guard keyed on half its corpus passes for free on the other
/// half.
pub fn arity_bounds(arity: &str) -> Option<(usize, Option<usize>)> {
  match arity {
    "1" => Some((1, Some(1))),
    "0..1" => Some((0, Some(1))),
    "0..n" => Some((0, None)),
    "1..n" => Some((1, None)),
    _ => None,
  }
}

fn flag_exposed_default() -> bool {
  true
}

/// `PartialEq` because a `flags_of` row's flags are compared with its
/// source's at load ([`Entry::flags_of`]).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Flag {
  #[serde(default)]
  pub spellings: Vec<String>,
  #[serde(rename = "type", default)]
  pub kind: String,
  #[serde(default)]
  pub help: String,
  /// One of [`Table::flag_dispositions`]. This one happens to be RIGHT today,
  /// and it is going anyway: its two siblings were both wrong, and a
  /// hand-written copy that is currently accurate is the same mechanism a
  /// beat earlier.
  #[serde(default)]
  pub disposition: String,
  /// The authored placeholder for the value, eg `<text>` -- what the usage line
  /// should show where clap otherwise falls back to the argument's internal id.
  ///
  /// **35 rows declare it and none of them reached the surface** (ic's
  /// measurement, issue 0035): `intent ac satisfy --help` read `--evidence
  /// <evidence>` where the table says `<ref>`.
  #[serde(default)]
  pub value: Option<String>,
  /// How many values the flag takes, in the register's OWN vocabulary:
  /// `1`, `0..1`, `0..n`, `1..n`. Empty means the flag takes no value.
  ///
  /// **EXTENDED FROM `args` RATHER THAN MINTED** (vc, 2026-08-29). 125 args
  /// declare `arity` and 29 of them declare `0..1`, which is exactly
  /// `--editor[=program]`: the concept, the name and the value were all
  /// already in the register and had simply been given to one position and not
  /// the other. **An optional-value flag needs `=`** -- followed by a
  /// positional it is ambiguous to clap, and `edit` has three.
  #[serde(default)]
  pub arity: String,
  /// Whether the flag must be supplied.
  #[serde(default)]
  pub required: bool,
  /// The value used when the flag is absent.
  #[serde(default)]
  pub default: Option<String>,
  /// Whether WP-09's MCP tool tier publishes this flag as a tool parameter.
  ///
  /// **Defaults TRUE, unlike [`Entry::exposed_on_mcp`], and the asymmetry is
  /// load-bearing.** cc objected that the two keys sharing a name and
  /// differing in default invites misreading; the answer is that they do not
  /// share a failure mode. The row-level key REFUSES to load on absence, so no
  /// default of any polarity exists there to be wrong. This key can only TRIM
  /// parameters off a tool the row has already exposed -- it can never add a
  /// tool, never widen a surface -- so the absent-key meaning that matches
  /// what the table's ~106 undeclared flags already do is "published". A
  /// default of `false` would demand an annotation on every one of them to
  /// keep today's surface, and a missed row would silently withhold a working
  /// parameter. vc confirmed after measuring both sites (2026-08-30).
  ///
  /// `false` marks a flag whose channel is the terminal (widths, pagers,
  /// formats), or whose MCP arm refuses it honestly -- never a defect; a
  /// defect gets filed, not hidden (vc's hide-classify discipline).
  #[serde(default = "flag_exposed_default")]
  pub exposed_on_mcp: bool,
  /// Whether each verb under the row takes the flag too, after the verb as
  /// well as before it (clap's `global`). Issue If003637: `intent issues add
  /// --project <p>` and `intent issues --project <p> add` are one call, and the
  /// flag has one row, on the family. Defaults false.
  ///
  /// **IT IS ALWAYS SERIALISED.** `canon_keys_are_read` learns the keys that a
  /// table type reads when it serialises a sample row. With a
  /// `skip_serializing_if`, a sample whose value is false hides the key, and the
  /// test then reports a declared key that no field reads.
  #[serde(default)]
  pub global: bool,
  // `accepts` is deliberately NOT here, and that is a decision rather than an
  // omission. The four rows carrying it are PROSE, in four different shapes --
  // "eg `--lang elixir` or `--lang elixir,rust,shell`", "footgun (default),
  // worked, failed", a `|`-separated list, and a `->` mapping table of
  // case-insensitive synonyms. There is no parse that turns those four into one
  // machine-readable thing, and a `value_parser` built from the two that happen
  // to look like enums would refuse input the other two describe as valid.
  // Two of the four also restate what `value` already carries. It is row
  // documentation for a reader of the table; if any of it needs to reach the
  // surface it belongs in `help`, which is ic's to write.
}

impl Flag {
  /// The SHORT spelling as clap wants it: the character, not the `-x`.
  pub fn short(&self) -> Option<char> {
    self
      .spellings
      .iter()
      .find(|s| s.len() == 2 && s.starts_with('-') && !s.starts_with("--"))
      .and_then(|s| s.chars().nth(1))
  }

  /// The LONG spelling with its dashes stripped, as clap wants it.
  pub fn long(&self) -> Option<String> {
    self
      .spellings
      .iter()
      .find(|s| s.starts_with("--"))
      .map(|s| s.trim_start_matches('-').to_string())
  }

  /// **The id a renderer must use to read this flag out of `ArgMatches`.**
  ///
  /// Long spelling if there is one, otherwise the short character -- and a
  /// short-only flag IS built rather than dropped, which is the rule
  /// `spine.rs` had to learn after three `keep` flags shipped in no surface.
  ///
  /// **This lives here rather than inline in the spine because it is now read
  /// twice.** `flag_reachability.rs` asks the same question -- what id would a
  /// renderer have to spell to read this? -- and a second copy of the rule
  /// there could drift from the one clap is actually built with, which would
  /// make the reachability check quietly examine ids nothing uses.
  ///
  /// `None` means the flag declares no usable spelling at all. The spine
  /// PANICS on that rather than skipping, because continuing is what hid the
  /// three invisible flags; a reader that only wants to enumerate ids can
  /// treat it as "not buildable" instead.
  pub fn arg_id(&self) -> Option<String> {
    match (self.long(), self.short()) {
      (Some(long), _) => Some(long),
      (None, Some(short)) => Some(short.to_string()),
      (None, None) => None,
    }
  }

  /// Whether this flag belongs in the shipped surface.
  ///
  /// **The disposition was honoured at the command level and ignored one level
  /// down**, which is the gap ic raised as EXP-05 and measured: a retired
  /// command is absent from the surface, and a retired FLAG on a shipped
  /// command was built anyway. `--help` advertised what no renderer would
  /// answer, and the table and the binary disagreed with nothing to say so.
  ///
  /// The four values split two ways, and the reason `pending` sits with
  /// `retire` rather than with `keep` is the whole point of the value existing:
  ///
  /// - **`keep`** ships and something must read it.
  /// - **`intrinsic`** ships because CLAP supplies it -- `--help` and friends.
  ///   The spine must not declare these itself or it collides with clap, so
  ///   they are false here and the spelling check above is what lets them
  ///   through clap's own machinery.
  /// - **`retire`** is out by ratification.
  /// - **`pending`** is UNDECIDED, and an undecided flag must not ship. Offering
  ///   it commits the surface to it by fait accompli, which is the failure this
  ///   declaration exists to prevent -- it would answer an open question by
  ///   making one answer true in the binary while the ruling is still open.
  ///
  /// **`ships()` deliberately does not default-allow.** An unrecognised or
  /// empty disposition is out, so a typo or a new value drops a flag from the
  /// surface where ic's check reports it as MISSING, rather than shipping
  /// something nobody classified.
  pub fn ships(&self) -> bool {
    self.disposition == "keep"
  }

  /// Whether `spelling` is one of this flag's spellings, as written in the
  /// table (`--force`, `-f`).
  pub fn answers_to(&self, spelling: &str) -> bool {
    self.spellings.iter().any(|s| s == spelling)
  }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Target {
  /// One of [`Table::target_states`]. Not restated here: this comment said five
  /// when the vocabulary had six, missing `new-surface` -- the second-largest
  /// class at 18 rows.
  #[serde(default)]
  pub state: String,
  /// What the command is spelled as instead, where a retirement has a
  /// replacement. `Some("intent st remint <id>")` on `st renumber`; `Some("")` on a
  /// retirement that genuinely replaces nothing.
  ///
  /// **`Option` RATHER THAN `String`, AND THE DISTINCTION IS THE WHOLE POINT:
  /// `None` MEANS NOBODY HAS SAID, `Some("")` MEANS SOMEONE SAID THERE IS
  /// NONE.** Under `#[serde(default)]` on a bare `String` those were the same
  /// value, so `spine.rs` rendered an absent key as the confident negative
  /// _there is no v3 replacement -- remove it from any script that calls it_.
  /// **That told a migrating operator to DELETE a command from their
  /// automation on the strength of a field no one had written**, on the exact
  /// surface a migrating estate meets first. Measured 2026-08-26: 7 of the 8
  /// retired rows carried no `spelling` key at all.
  ///
  /// **THIS IS THE `flags` DEFECT ONE FIELD OVER, AND THE TABLE'S OWN PREAMBLE
  /// ALREADY RULED IT:** _`flags` must be PRESENT as an array, because
  /// `flagsig` renders an absent key and `[]` identically as `--`, so "this
  /// command has no flags" and "nobody has said" were the same glyph on four
  /// rows._ Same shape, same remedy -- and the preamble states the principle
  /// generally: _absence-as-meaning is un-greppable and reads as an oversight._
  /// `retired_rows_declare_a_replacement_state` holds the key present.
  ///
  /// **Read for the MESSAGE, never for dispatch, and the distinction is vc's
  /// ruling rather than a nicety.** vc refused to teach the spine to read this
  /// as a rename -- a general rename facility for a population of one reads as
  /// foresight and ships as unused surface, and aliasing the old spelling would
  /// make the row assert `corrected` ("survives, renamed") where hv ratified
  /// `retire` ("the root spelling dies"). Telling someone what to type instead
  /// asserts neither: the command is gone, and this names where the capability
  /// went. That is precisely what issue 0044 asks the retired class to say.
  ///
  /// **It was also declared and undeserialised until 2026-08-25**, which is
  /// issue 0039's class -- a key authored on a row that serde silently dropped.
  #[serde(default)]
  pub spelling: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Invariant {
  pub id: String,
  pub title: String,
}

impl Table {
  /// Every entry the table retires, LONGEST PATH FIRST.
  ///
  /// The order is the whole contract of this function. A caller matching a
  /// command line against these prefixes must try `st renumber` before `st`,
  /// or a two-segment retirement is answered by whatever one-segment row
  /// happens to sit above it -- and today that would be silent, because no
  /// retired path is currently a prefix of another. **A sort that is only
  /// correct because the data has not yet reached the case it guards is a sort
  /// worth having before it does.**
  pub fn retired(&self) -> Vec<&Entry> {
    let mut out: Vec<&Entry> = self
      .families
      .iter()
      .flat_map(|f| f.entries.iter())
      .filter(|e| !e.is_shipped())
      .collect();
    out.sort_by_key(|e| std::cmp::Reverse(e.path.split(' ').count()));
    out
  }
}

impl Entry {
  /// The family this entry belongs to -- the first path segment.
  pub fn family(&self) -> &str {
    self.path.split(' ').next().unwrap_or(&self.path)
  }

  /// The verb within its family, or `None` for the family entry itself.
  pub fn verb(&self) -> Option<&str> {
    self.path.split_once(' ').map(|(_, verb)| verb)
  }

  /// Whether this entry belongs in the shipped surface.
  ///
  /// `retire` is out by ratification (`organize` and friends are vestigial by
  /// construction). **`pending-hv` is IN**: the surface exists and works; what
  /// awaits hv is a usage-convention question about how it REPORTS, not
  /// whether it is dispatched. Dropping those 17 entries from the spine would
  /// be designing around an open question rather than leaving it open.
  pub fn is_shipped(&self) -> bool {
    self.disposition != "retire" && self.target.state != "retire"
  }

  /// Every spelling this entry answers to -- its own path first, then
  /// its aliases, each as whole space-separated segments.
  ///
  /// Whole paths rather than last segments, because the caller here is matching
  /// against argv from the front. `alias_verbs` below answers a different
  /// question (what clap registers on an already-placed subcommand) and the two
  /// must not be confused: a two-segment alias is one segment to clap and two
  /// to anything reading a command line.
  pub fn spellings(&self) -> Vec<Vec<&str>> {
    std::iter::once(self.path.as_str())
      .chain(self.aliases.iter().map(String::as_str))
      .map(|s| s.split(' ').filter(|seg| !seg.is_empty()).collect())
      .collect()
  }

  /// The alias spellings as clap registers them: each alias's last segment.
  ///
  /// The prefix is validated at load (`check_vocabularies`), so by the time
  /// anything calls this an alias is known to belong to the command it sits on.
  pub fn alias_verbs(&self) -> Vec<&str> {
    self
      .aliases
      .iter()
      .map(|alias| {
        alias
          .rsplit_once(' ')
          .map(|(_, last)| last)
          .unwrap_or(alias)
      })
      .collect()
  }

  /// The `subcommand` arg whose `values` are this entry's verbs -- the
  /// surface's third level, eg `install` in `intent claude skills install` --
  /// or `None` when the entry has no such slot.
  pub fn valued_slot(&self) -> Option<&Arg> {
    self
      .args
      .iter()
      .find(|a| a.kind == "subcommand" && !a.values.is_empty())
  }

  /// The class of `verb` on this row: the slot's
  /// [`value_read_or_mutate`](Arg::value_read_or_mutate) for it where the slot
  /// declares one, and the row's own `read_or_mutate` otherwise, which is also
  /// the answer for the row itself (`None`). The one accessor for a verb's
  /// class: the MCP tool, the `written` in its answer and the safety sentence
  /// all read it here.
  pub fn read_or_mutate_of(&self, verb: Option<&str>) -> &str {
    verb
      .and_then(|v| self.valued_slot()?.value_read_or_mutate.get(v))
      .map_or(self.read_or_mutate.as_str(), String::as_str)
  }

  /// The flags the bare command reads when its verb slot is left out: the
  /// default verb's, where the slot is optional and names one, and none
  /// otherwise, since a required slot refuses the bare command and an optional
  /// one with no default runs no verb.
  pub fn bare_flags(&self) -> &[String] {
    match self.valued_slot() {
      Some(slot) if !slot.required() => slot
        .default
        .as_deref()
        .map_or(&[][..], |verb| slot.flags_of(verb)),
      _ => &[],
    }
  }
}

/// Parse the compiled-in table. Panics on a malformed table because the table
/// is compiled in: a failure here is a broken build, never bad user input.
#[allow(
  clippy::expect_used,
  clippy::panic,
  reason = "INVARIANT: the table is compiled in, so a table that fails to parse or to check is a build defect, never input"
)]
pub fn table() -> Table {
  let table: Table = serde_json::from_str(TABLE).expect(
    "the compiled-in dispatch table parses; a failure here means the committed table is malformed, which is a build defect rather than anything a user did",
  );
  if let Err(unknown) = check_vocabularies(&table) {
    panic!(
      "the dispatch table carries values no vocabulary declares:\n  {}\n\
       Each is a closed domain: `entry_dispositions`, `target_states` and `flag_dispositions` are \
       declared in the table itself, and `serving_op`'s vocabulary is the `Op` variants a verb \
       path can be answered with, which is a property of the enum rather than something the \
       table could state about itself. A value outside one is a typo or an undeclared addition, \
       and either is a build defect.",
      unknown.join("\n  ")
    );
  }
  if let Err(drifted) = check_flags_of(&table) {
    panic!(
      "the dispatch table carries a row whose flags are not its source's:\n  {}\n\
       A row with `flags_of` keeps the named row's flags unchanged, so that every reader of the \
       raw table sees them, and the load refuses a copy that drifted. Make the row and its \
       source agree.",
      drifted.join("\n  ")
    );
  }
  table
}

/// Every row that names a `flags_of` source carries each of the source's flags
/// unchanged (STae4f787, vc's ruling of 2026-12-01).
///
/// **A REFUSAL AT LOAD, AS [`check_vocabularies`]'s IS**: the table is
/// compiled in, so a copy that drifted from its source is a build defect, and
/// each refusal names both rows.
fn check_flags_of(table: &Table) -> Result<(), Vec<String>> {
  let drifted: Vec<String> = all_entries(table)
    .filter_map(|row| {
      let source = row.flags_of.as_deref()?;
      flags_of_refusal(row, entry(table, source))
    })
    .collect();
  if drifted.is_empty() {
    Ok(())
  } else {
    Err(drifted)
  }
}

/// Why `row`'s flags fail the source that its `flags_of` names, or `None`
/// when they match (or the row names no source).
fn flags_of_refusal(row: &Entry, source: Option<&Entry>) -> Option<String> {
  let named = row.flags_of.as_deref()?;
  match source {
    None => Some(format!(
      "`{}` names `{named}` in `flags_of`, and no shipped row has that path",
      row.path
    )),
    Some(src) if src.flags_of.is_some() => Some(format!(
      "`{}` names `{named}` in `flags_of`, and `{named}` names a source of its own; a source holds its flags itself",
      row.path
    )),
    Some(src) if src.flags.iter().any(|flag| !row.flags.contains(flag)) => Some(format!(
      "`{}` lacks a flag of `{named}`, which its `flags_of` names, or carries one changed; copy each flag of `{named}` unchanged",
      row.path
    )),
    Some(_) => None,
  }
}

/// Every closed-domain value in the table is one the table declares.
///
/// **This exists because the two readers of those fields fail in opposite
/// directions and neither one is safe alone.** `Entry::is_shipped` is
/// `disposition != "retire"`, which fails OPEN: `retre` ships a retired
/// command. `Flag::ships` is `disposition == "keep"`, which fails CLOSED and
/// silently -- a typo drops a flag from the surface with nothing in the build
/// to say so, and only an external check nobody runs on a push reports it.
///
/// Measured by ic: 25 of 111 rows carry one fact in two fields (`disposition`
/// and `target.state` move in perfect lockstep on all 19 `new-surface` and all
/// 6 `retire` rows), and that UNDECLARED redundancy was the only thing stopping
/// a single hand-edit from shipping a retired command.
///
/// Refusing at load is stronger than either polarity, and it makes the choice
/// between them stop mattering: an unrecognised value never reaches a reader at
/// all. It is also where the strictness belongs -- the table is compiled in, so
/// this is a build defect and never something a user did. vc found the hole by
/// putting `banana` on `st start` and watching every check in the repo pass.
fn check_vocabularies(table: &Table) -> Result<(), Vec<String>> {
  let names = |v: &[Vocab]| -> Vec<String> { v.iter().map(|x| x.value.clone()).collect() };
  let states = names(&table.target_states);
  let entry_dispositions = names(&table.entry_dispositions);
  let flag_dispositions = names(&table.flag_dispositions);
  let recoverability = names(&table.recoverability_values);

  // An empty vocabulary would make every check below vacuous, so the absence of
  // a declaration is itself the first thing refused.
  let mut unknown = Vec::new();
  for (what, declared) in [
    ("target_states", &states),
    ("entry_dispositions", &entry_dispositions),
    ("flag_dispositions", &flag_dispositions),
    ("recoverability_values", &recoverability),
  ] {
    if declared.is_empty() {
      unknown.push(format!(
        "{what} declares no values at all, so nothing below it could be checked"
      ));
    }
  }
  if !unknown.is_empty() {
    return Err(unknown);
  }

  // `serving_op` is a closed domain like the others, but its vocabulary lives in
  // code rather than in the table: the legal values are exactly the `Op`
  // variants a verb path can be answered with, which is a property of the enum
  // and not something the table could declare about itself without repeating
  // it. A payload-carrying op is legal here when the code can build it from the
  // matches; the table declares the name and nothing more.
  for entry in all_entries(table) {
    if let Some(name) = entry.serving_op.as_deref()
      && crate::render::serving_op_from_name(name).is_none()
    {
      unknown.push(format!(
        "`{}` declares serving_op `{name}`, which is not an Op a verb path can be answered \
           with. The roster projected from this table can only name ops `serving_op_from_name` \
           admits and `serving_op_for` can build; anything else here would be unservable and \
           silently skipped.",
        entry.path
      ));
    }
  }
  if !unknown.is_empty() {
    return Err(unknown);
  }

  for entry in all_entries(table) {
    if !entry_dispositions.contains(&entry.disposition) {
      unknown.push(format!(
        "`{}` disposition {:?} is not in entry_dispositions",
        entry.path, entry.disposition
      ));
    }
    if !states.contains(&entry.target.state) {
      unknown.push(format!(
        "`{}` target.state {:?} is not in target_states",
        entry.path, entry.target.state
      ));
    }
    // **A `mutate` declares it, a `read` must NOT, and both halves refuse.**
    // The absent half is the one worth stating: a `read` carrying a
    // recoverability is a row whose classification was copied rather than
    // decided, and it would render a line in the agent guide answering a
    // question nobody asked of it.
    match (entry.read_or_mutate.as_str(), entry.recoverability.as_deref()) {
      ("mutate", Some(r)) if !recoverability.contains(&r.to_string()) => unknown.push(format!(
        "`{}` recoverability {r:?} is not in recoverability_values",
        entry.path
      )),
      ("mutate", None) if entry.is_shipped() => unknown.push(format!(
        "`{}` is a shipped mutation and declares no recoverability -- the field an agent reads to know whether this can be undone",
        entry.path
      )),
      ("read", Some(r)) => unknown.push(format!(
        "`{}` is a read and declares recoverability {r:?} -- the question is vacuous for a command that changes nothing",
        entry.path
      )),
      _ => {}
    }
    for flag in &entry.flags {
      if !flag_dispositions.contains(&flag.disposition) {
        unknown.push(format!(
          "`{}` flag {:?} disposition {:?} is not in flag_dispositions",
          entry.path, flag.spellings, flag.disposition
        ));
      }
    }
    // **A `required_unless` has to name a flag THIS entry declares**, and the
    // reason it is checked rather than trusted is the shape of the failure.
    // The field makes a required positional optional when the named flag is
    // present; clap resolves that name against the args registered on the
    // command. A name matching none of them is a debug assertion under test --
    // and in the RELEASE build the fleet actually runs, debug assertions are
    // compiled out, so the exception simply never fires and the positional
    // stays unconditionally required. **That is the silent form of the exact
    // defect the field was added to fix**: a typo would restore the broken
    // behaviour while every test that does not drive the row stays green.
    //
    // Same shape as the alias check below and for the same reason -- a
    // declared name pointing at nothing works until someone reads it.
    for arg in &entry.args {
      let Some(flag) = &arg.required_unless else {
        continue;
      };
      if !entry
        .flags
        .iter()
        .any(|f| f.arg_id().as_deref() == Some(flag.as_str()))
      {
        unknown.push(format!(
          "`{}` argument {:?} is required_unless {:?}, which is not a flag this entry declares",
          entry.path, arg.name, flag
        ));
      }
    }
    // An alias is written as a FULL path (`outs` beside `outstanding`), so the
    // spelling clap registers is its last segment and everything before it has
    // to be this entry's own prefix. If they disagree the alias names a
    // different command, and registering its last segment here would attach it
    // to this one silently -- an alias that works and points somewhere nobody
    // wrote down.
    for alias in &entry.aliases {
      if prefix(alias) != prefix(&entry.path) {
        unknown.push(format!(
          "`{}` declares the alias {:?}, which is not in its own family",
          entry.path, alias
        ));
      }
    }
    unknown.extend(value_flag_defects(entry));
    unknown.extend(value_arg_defects(entry));
  }

  // **A default on a CLOSED domain has to name a member of it.** Run with the
  // family in hand, because a `subcommand` slot's domain is usually its sibling
  // verbs rather than a `values` array -- `todo` declares `default: "list"` and
  // no values at all, and `list` is a sibling entry. Checking only the rows that
  // carry `values` would be the narrower question wearing the wider one's name.
  //
  // `string` args are not checked and cannot be: their domain is open, so
  // `init`'s "the current directory name" is indistinguishable from a literal
  // by anything mechanical. That is why the field is not rendered.
  for family in &table.families {
    let siblings: Vec<&str> = family.entries.iter().filter_map(|e| e.verb()).collect();
    for entry in &family.entries {
      unknown.extend(unreachable_defaults(entry, &siblings));
    }

    // **A family with shipped verbs DECLARES how its verb slot is filled.**
    //
    // The spine reads that arity to decide `subcommand_required`, and it used
    // to fall back to "required" when the declaration was absent -- a default
    // nobody wrote down, which is how v3 answered `intent config` at exit 1
    // where v2 exits 0. **Absence was standing in for a decision**, and the two
    // are indistinguishable by inspection.
    //
    // Refusing it here is what lets the spine assert instead of defaulting.
    // vc measured the residue before this landed: twelve family roots declare
    // no slot, all twelve are single-entry LEAVES the spine's branch never
    // reaches, so **filtered to families with sibling verbs the count is
    // ZERO** -- this refuses nothing that exists and closes the way back in.
    let shipped_verbs = family
      .entries
      .iter()
      .any(|e| e.verb().is_some() && e.is_shipped());
    let declares_slot = family
      .entries
      .iter()
      .filter(|e| e.verb().is_none())
      .any(|e| e.args.iter().any(|a| a.kind == "subcommand"));
    if shipped_verbs && !declares_slot {
      unknown.push(format!(
        "`{}` has shipped verbs and its family row declares no `subcommand` arg -- so whether the bare command is legal would be decided by a default rather \
         than by the table",
        family.name
      ));
    }
  }
  for entry in &table.new_surface {
    unknown.extend(unreachable_defaults(entry, &[]));
  }

  if unknown.is_empty() {
    Ok(())
  } else {
    Err(unknown)
  }
}

/// Any `enum` or `subcommand` default on this entry that names nothing.
fn unreachable_defaults(entry: &Entry, siblings: &[&str]) -> Vec<String> {
  let mut bad = Vec::new();
  for arg in &entry.args {
    let Some(default) = arg.default.as_deref() else {
      continue;
    };
    let domain: Vec<&str> = match arg.kind.as_str() {
      "enum" => arg.values.iter().map(String::as_str).collect(),
      "subcommand" if !arg.values.is_empty() => arg.values.iter().map(String::as_str).collect(),
      "subcommand" => siblings.to_vec(),
      // An open domain. Nothing to check against, and saying so is the point.
      _ => continue,
    };
    if domain.is_empty() {
      bad.push(format!(
        "`{}` arg `{}` defaults to {:?} and its {} domain is empty, so the default names nothing",
        entry.path, arg.name, default, arg.kind
      ));
    } else if !domain.contains(&default) {
      bad.push(format!(
        "`{}` arg `{}` defaults to {:?}, which is not one of its {} values ({})",
        entry.path,
        arg.name,
        default,
        arg.kind,
        domain.join(", ")
      ));
    }
  }
  bad
}

/// What is wrong with this entry's per-verb flag sets, one line per defect
/// (issue 0661).
///
/// **TOTAL WHERE THE ENTRY SHIPS FLAGS.** Every verb names its list, empty when
/// it takes none, and every shipped flag is in some verb's list. A verb with no
/// key would build a leaf that refuses every flag, and a flag in no list would
/// be declared, listed by no `--help` and read by no verb.
fn value_flag_defects(entry: &Entry) -> Vec<String> {
  let mut bad = Vec::new();
  for arg in &entry.args {
    if !arg.value_flags.is_empty() && (arg.kind != "subcommand" || arg.values.is_empty()) {
      bad.push(format!(
        "`{}` arg `{}` declares value_flags, which only a `subcommand` arg with values can carry",
        entry.path, arg.name
      ));
    }
  }
  let Some(slot) = entry.valued_slot() else {
    return bad;
  };
  let shipped: Vec<&Flag> = entry.flags.iter().filter(|f| f.ships()).collect();
  for (verb, spellings) in &slot.value_flags {
    if !slot.values.contains(verb) {
      bad.push(format!(
        "`{}` value_flags names `{verb}`, which is not one of its verbs ({})",
        entry.path,
        slot.values.join(", ")
      ));
    }
    let mut named: Vec<usize> = Vec::new();
    for spelling in spellings {
      match shipped.iter().position(|f| f.answers_to(spelling)) {
        None => bad.push(format!(
          "`{}` value_flags gives `{verb}` the flag `{spelling}`, which is no shipped flag of this entry",
          entry.path
        )),
        Some(i) if named.contains(&i) => bad.push(format!(
          "`{}` value_flags names one flag twice for `{verb}`, the second time as `{spelling}`",
          entry.path
        )),
        Some(i) => named.push(i),
      }
    }
  }
  for (verb, reasons) in &slot.value_refusals {
    if !slot.values.contains(verb) {
      bad.push(format!(
        "`{}` value_refusals names `{verb}`, which is not one of its verbs ({})",
        entry.path,
        slot.values.join(", ")
      ));
    }
    for spelling in reasons.keys() {
      let Some(flag) = shipped.iter().find(|f| f.answers_to(spelling)) else {
        bad.push(format!(
          "`{}` value_refusals gives `{verb}` a reason for `{spelling}`, which is no shipped flag of this entry",
          entry.path
        ));
        continue;
      };
      if slot.flags_of(verb).iter().any(|s| flag.answers_to(s)) {
        bad.push(format!(
          "`{}` value_refusals gives `{verb}` a reason to refuse `{spelling}`, which its value_flags say it takes",
          entry.path
        ));
      }
    }
  }
  if shipped.is_empty() {
    return bad;
  }
  for verb in &slot.values {
    if !slot.value_flags.contains_key(verb) {
      bad.push(format!(
        "`{}` ships flags and value_flags has no list for its verb `{verb}`; give the verb its list, empty when it takes none",
        entry.path
      ));
    }
  }
  for flag in shipped {
    if !slot
      .value_flags
      .values()
      .flatten()
      .any(|s| flag.answers_to(s))
    {
      bad.push(format!(
        "`{}` flag {:?} is in no verb's value_flags, so no `--help` lists it and no verb reads it",
        entry.path, flag.spellings
      ));
    }
  }
  bad
}

/// What is wrong with this entry's per-verb args and facades, one line per
/// defect (INV-11). The same checks `value_flags` meets: only on a valued
/// slot, every key a verb, every named arg a positional the row declares. And
/// an exposed row with a valued slot names a facade for every verb that it
/// does not withhold, because each such verb is its own MCP tool. A verb's
/// class and a verb's withhold meet their own checks below.
fn value_arg_defects(entry: &Entry) -> Vec<String> {
  let mut bad = Vec::new();
  for arg in &entry.args {
    let valued = arg.kind == "subcommand" && !arg.values.is_empty();
    for (field, empty) in [
      ("value_args", arg.value_args.is_empty()),
      ("value_facades", arg.value_facades.is_empty()),
      ("value_read_or_mutate", arg.value_read_or_mutate.is_empty()),
      ("value_withheld", arg.value_withheld.is_empty()),
    ] {
      if !empty && !valued {
        bad.push(format!(
          "`{}` arg `{}` declares {field}, which only a `subcommand` arg with values can carry",
          entry.path, arg.name
        ));
      }
    }
  }
  let Some(slot) = entry.valued_slot() else {
    return bad;
  };
  let positionals: Vec<&str> = entry
    .args
    .iter()
    .filter(|a| a.kind != "subcommand")
    .map(|a| a.name.as_str())
    .collect();
  let keys = slot
    .value_args
    .keys()
    .map(|k| ("value_args", k))
    .chain(slot.value_facades.keys().map(|k| ("value_facades", k)))
    .chain(
      slot
        .value_read_or_mutate
        .keys()
        .map(|k| ("value_read_or_mutate", k)),
    )
    .chain(slot.value_withheld.keys().map(|k| ("value_withheld", k)));
  for (field, verb) in keys {
    if !slot.values.contains(verb) {
      bad.push(format!(
        "`{}` {field} names `{verb}`, which is not one of its verbs ({})",
        entry.path,
        slot.values.join(", ")
      ));
    }
  }
  for (verb, names) in &slot.value_args {
    for name in names {
      if !positionals.contains(&name.as_str()) {
        bad.push(format!(
          "`{}` value_args gives `{verb}` the arg `{name}`, which is no positional of this entry",
          entry.path
        ));
      }
    }
  }
  // **TOTAL WHERE THE SLOT DECLARES ANY**, as `value_flags` is: a verb with no
  // key would take nothing while an absent map means every positional, and a
  // positional no verb names hangs on no leaf, so no `--help` lists it.
  if !slot.value_args.is_empty() {
    for verb in &slot.values {
      if !slot.value_args.contains_key(verb) {
        bad.push(format!(
          "`{}` value_args has no list for its verb `{verb}`; give the verb its list, empty when it takes none",
          entry.path
        ));
      }
    }
    for name in &positionals {
      if !slot.value_args.values().flatten().any(|n| n == name) {
        bad.push(format!(
          "`{}` positional `{name}` is in no verb's value_args, so no `--help` lists it and no verb reads it",
          entry.path
        ));
      }
    }
  }
  // **A VERB'S CLASS IS TOTAL WHERE THE SLOT DECLARES ANY, AND THE ROW IS THE
  // UNION OF ITS VERBS' CLASSES** (vc's ruling of 2026-12-01). A verb with no
  // class would take the row's while its siblings take their own, and a row
  // that says less than its strictest verb would let the guide's row line
  // understate a write.
  if !slot.value_read_or_mutate.is_empty() {
    for verb in &slot.values {
      match slot.value_read_or_mutate.get(verb).map(String::as_str) {
        Some("read" | "mutate") => {}
        Some(other) => bad.push(format!(
          "`{}` value_read_or_mutate gives `{verb}` the class {other:?}, which is neither `read` nor `mutate`",
          entry.path
        )),
        None => bad.push(format!(
          "`{}` value_read_or_mutate has no class for its verb `{verb}`; give every verb its class",
          entry.path
        )),
      }
    }
    let union = if slot.value_read_or_mutate.values().any(|c| c == "mutate") {
      "mutate"
    } else {
      "read"
    };
    if entry.read_or_mutate != union {
      bad.push(format!(
        "`{}` is `{}`, and its verbs' classes make it `{union}`: a row's class is the union of its verbs' classes",
        entry.path, entry.read_or_mutate
      ));
    }
  }
  // **A WITHHELD VERB HAS ITS REASON, AND THE REASON GOES WITH THE WITHHOLD**
  // (AC-09.6, vc's ruling of 2026-12-01). On a row that MCP does not expose,
  // or on a verb that a facade serves, a reason would explain a withhold that
  // is not there.
  for (verb, why) in &slot.value_withheld {
    if !entry.exposed_on_mcp {
      bad.push(format!(
        "`{}` value_withheld names `{verb}`, and MCP does not expose the row, so there is nothing to withhold it from",
        entry.path
      ));
    }
    if slot.value_facades.contains_key(verb) {
      bad.push(format!(
        "`{}` value_withheld names `{verb}`, which value_facades serves; take the reason away with the withhold",
        entry.path
      ));
    }
    if why.trim().is_empty() {
      bad.push(format!(
        "`{}` value_withheld gives `{verb}` no reason; say why MCP does not publish it",
        entry.path
      ));
    }
  }
  if entry.exposed_on_mcp {
    for verb in slot.values.iter().filter(|v| !slot.withholds(v.as_str())) {
      if !slot.value_facades.contains_key(verb) {
        bad.push(format!(
          "`{}` is exposed on MCP with a verb slot, and value_facades names no facade for `{verb}`, so that verb's tool has nothing to serve it (INV-11); serve it, or declare it in value_withheld with its reason",
          entry.path
        ));
      }
    }
  }
  bad
}

/// Everything in a command path before its last segment; `""` for a bare name.
fn prefix(path: &str) -> &str {
  path.rsplit_once(' ').map(|(head, _)| head).unwrap_or("")
}

/// Every entry in the table, wherever it is declared.
///
/// **A ROW IN `new_surface` IS A ROW, AND THE TWO-LIST SPLIT IS PROVENANCE
/// RATHER THAN KIND.** `families` holds the rows a family carries and
/// `new_surface` the rows none does, which is a fact about where a row is
/// declared and not about what it IS. Any reader asking a question OF THE SURFACE has to ask it of
/// both, and the enumeration was written out by hand at each site until the
/// daemon roster asked it of one list only -- so `search`, a `new_surface` row,
/// would have declared a serving op that nothing read and no load-time check
/// refused. **A SECOND ENUMERATION OF A SET IS A SECOND STATEMENT OF SCOPE**;
/// this is the one statement.
pub fn all_entries(table: &Table) -> impl Iterator<Item = &Entry> {
  table
    .families
    .iter()
    .flat_map(|f| f.entries.iter())
    .chain(table.new_surface.iter())
}

/// One argument a table row declares, found by the row's path and the
/// argument's name: the one lookup [`arg_values`] and [`arg_default`] share.
/// `None` when the row or the argument is absent.
fn declared_arg<'t>(table: &'t Table, path: &str, arg: &str) -> Option<&'t Arg> {
  all_entries(table)
    .find(|e| e.path == path)
    .and_then(|e| e.args.iter().find(|a| a.name == arg))
}

/// The permitted values a table row declares for one of its arguments.
///
/// **THE TABLE IS THE ONE HOME FOR A DECLARED VOCABULARY**, and this is the
/// door that lets a renderer honour one instead of restating it. `spine.rs`
/// reads `Arg::default` and never `Arg::values`, so every enum argument's set
/// was declared and enforced by nothing -- and a renderer that hard-coded the
/// five spellings would be a second declaration, which is the drift this
/// avoids rather than the tidiness.
///
/// Empty when the row or the argument is absent: a caller enforcing against an
/// empty set must permit everything, because refusing everything on a lookup
/// miss would turn a table typo into a dead command.
pub fn arg_values(table: &Table, path: &str, arg: &str) -> Vec<String> {
  declared_arg(table, path, arg)
    .map(|a| a.values.clone())
    .unwrap_or_default()
}

/// The default a table row declares for one of its arguments: the value a
/// door applies when the caller leaves the argument out (ST1c2db93 close
/// sweep, A8's class). The spine gives an `enum` default to clap, so the CLI
/// applies each row's own. MCP has no clap, so its door reads the row's
/// default here. Both doors then take a row's default from that row.
///
/// `None` when the row, the argument or its default is absent.
pub fn arg_default(table: &Table, path: &str, arg: &str) -> Option<String> {
  declared_arg(table, path, arg).and_then(|a| a.default.clone())
}

/// Every shipped entry, ported and added alike, in table order.
pub fn shipped_entries(table: &Table) -> Vec<&Entry> {
  all_entries(table).filter(|e| e.is_shipped()).collect()
}

/// Whether the spine builds out this family's verb surface.
///
/// **THE NAME IS THE SECOND ONE AND THE FIRST WAS A DEFECT, FOUND BY AN
/// OVER-KILL MUTATION.** It was `family_gets_synthetic_help`, which is what
/// the caller in `AC-06.13` wanted to ask and is NARROWER than what the
/// function gates. Driven 2026-09-09: forcing it false to test the help
/// derivation also deleted `claude skills install` from the surface, because
/// the spine block it guards attaches the family's flags and positionals,
/// expands a subcommand slot's `values` into leaves, and sets
/// `subcommand_required` from the declared arity -- the help verb is one line
/// of five. **A name narrower than its effect is how a future reader disables
/// four things while believing they disabled one.**
///
/// **THE ONE HOME FOR A RULE THAT TWO CALLERS NEED FROM OPPOSITE SIDES.**
/// [`crate::spine::build`] asks in order to BUILD; anything enumerating what
/// the surface legitimately offers asks in order to DECLARE the `help` that
/// building produces. Before this the rule lived only as an inline
/// `if !verbs.is_empty()`, so the second caller had no way to ask and would
/// have had to restate it -- and a restated rule is a second home that drifts
/// the first time either side changes.
///
/// **`AC-06.13` IS WHY IT NEEDED A SECOND CALLER.** Every subcommand the built
/// binary offers must resolve to a path the table declares, and `help` is
/// offered on sixteen families while no row declares it anywhere. vc ruled
/// 2026-09-09 (issue `0217`) that those rows are DERIVED rather than
/// hand-authored or exempted: sixteen identical rows is the transcription
/// `AC-17.15` forbids, and an exemption would put the verb outside
/// `AC-06.13`'s population by construction, which is the defect `0217` exists
/// to name reintroduced one level in.
///
/// **THE PREDICATE MIRRORS THE SPINE'S `find`-THEN-CHECK RATHER THAN AN `any`,
/// AND THE TWO ARE NOT THE SAME.** A family carrying more than one verbless
/// entry -- a retired one ahead of a shipped one -- makes `find` stop at the
/// retired row and the whole family drop out, while `any` would keep it. The
/// spine's shape is the one that decides what the binary actually offers, so
/// it is the shape this reproduces; making them agree by construction is the
/// entire point of the function.
pub fn family_builds_out_its_verbs(family: &Family) -> bool {
  family
    .entries
    .iter()
    .find(|e| e.verb().is_none())
    .is_some_and(|e| e.is_shipped())
    && family
      .entries
      .iter()
      .any(|e| e.verb().is_some() && e.is_shipped())
}

/// Find one entry by its full path, eg `st new` or `search`.
pub fn entry<'a>(table: &'a Table, path: &str) -> Option<&'a Entry> {
  shipped_entries(table).into_iter().find(|e| e.path == path)
}

#[cfg(test)]
mod tests {
  use super::*;

  /// Issue I9d8d32c: a search hit names `intent st show <ID> <name>` for the
  /// attachments in `SHOWN_ATTACHMENTS`, so the row declares each of them,
  /// between the cover and the contract, and nothing else but `all`.
  #[test]
  fn st_show_declares_each_attachment_that_a_search_names() {
    use intentsvcs::project::{ACCEPTANCE_STEM, INFO_STEM, SHOWN_ATTACHMENTS};
    let mut expected = vec![INFO_STEM];
    expected.extend(SHOWN_ATTACHMENTS);
    expected.extend([ACCEPTANCE_STEM, "all"]);
    assert_eq!(arg_values(&table(), "st show", "file"), expected);
  }

  /// **A family with shipped verbs must DECLARE how its verb slot is filled**,
  /// rather than leaving the spine to default it.
  ///
  /// The default was `required`, which is how v3 answered `intent config` at
  /// exit 1 where v2 exits 0 -- and absence standing in for a decision is
  /// indistinguishable by inspection from a decision somebody made. This is the
  /// guarantee half of the pair; `spine::build` asserts the same fact rather
  /// than defaulting, so a drift between them is a panic at build rather than a
  /// silently different surface.
  #[test]
  fn a_family_with_verbs_must_declare_how_its_verb_slot_is_filled() {
    assert!(
      check_vocabularies(&table()).is_ok(),
      "the committed table already satisfies this -- vc measured the residue at ZERO for families with sibling verbs, and if that were false this check would be \
       proposing to break the build rather than to hold a line"
    );

    let mut bad = table();
    let family = bad
      .families
      .iter_mut()
      .find(|f| {
        f.entries
          .iter()
          .any(|e| e.verb().is_some() && e.is_shipped())
          && f
            .entries
            .iter()
            .any(|e| e.verb().is_none() && e.args.iter().any(|a| a.kind == "subcommand"))
      })
      .expect("some shipped family declares a subcommand slot");
    let name = family.name.clone();
    for entry in family.entries.iter_mut().filter(|e| e.verb().is_none()) {
      entry.args.retain(|a| a.kind != "subcommand");
    }

    let err =
      check_vocabularies(&bad).expect_err("a family with verbs and no declared slot is refused");
    assert!(
      err.iter().any(|e| e.contains(&name)),
      "the refusal names the family whose declaration is missing, because the fix is one row: {err:?}"
    );
  }

  /// INV-11: a verb slot's `value_args` and `value_facades` meet the load
  /// checks `value_flags` meets, the two totality checks included (ic's
  /// finding 3 on ST0092 WP-02).
  #[test]
  fn a_verbs_args_and_facades_are_declared_whole_and_only_once() {
    assert!(
      check_vocabularies(&table()).is_ok(),
      "the committed table is conformant, or every case below passes for the wrong reason"
    );
    fn slot(t: &mut Table) -> &mut Arg {
      t.families
        .iter_mut()
        .flat_map(|f| f.entries.iter_mut())
        .chain(t.new_surface.iter_mut())
        .find(|e| e.path == "wb profile")
        .expect("`wb profile` is a row")
        .args
        .iter_mut()
        .find(|a| a.kind == "subcommand")
        .expect("its verb slot")
    }
    let refused = |mutate: &dyn Fn(&mut Arg), says: &str| {
      let mut bad = table();
      mutate(slot(&mut bad));
      let err = check_vocabularies(&bad).expect_err(says);
      assert!(
        err
          .iter()
          .any(|e| e.contains("`wb profile`") && e.contains(says)),
        "{says}: {err:?}"
      );
    };
    refused(
      &|s| {
        s.value_args.remove("list");
      },
      "value_args has no list for its verb `list`",
    );
    refused(
      &|s| {
        s.value_args.insert("show".to_string(), vec![]);
      },
      "positional `name` is in no verb's value_args",
    );
    refused(
      &|s| {
        s.value_args.insert("fly".to_string(), vec![]);
      },
      "value_args names `fly`, which is not one of its verbs",
    );
    refused(
      &|s| {
        s.value_args
          .entry("show".to_string())
          .or_default()
          .push("bogus".to_string())
      },
      "gives `show` the arg `bogus`",
    );
    refused(
      &|s| {
        s.value_facades.remove("terms");
      },
      "names no facade for `terms`",
    );
    refused(
      &|s| {
        s.value_facades
          .insert("fly".to_string(), "wb_fly".to_string());
      },
      "value_facades names `fly`, which is not one of its verbs",
    );
  }

  /// A verb slot's `value_withheld` and `value_read_or_mutate` meet their load
  /// checks (vc's ruling of 2026-12-01, on STae4f787/2a5d). A withhold is the
  /// one way past AC-09.6, on an exposed row only, on a verb with no facade,
  /// and with its reason. A class is given for every verb, from the two
  /// declared values, and their union is the row's class. Driven on `estate
  /// todo`, the row that first mixed a read verb with a write.
  // STae4f787 AT-2a5dbcb7.8: the arm below.
  #[test]
  fn a_verbs_withhold_and_class_are_declared_whole_and_checked() {
    assert!(
      check_vocabularies(&table()).is_ok(),
      "the committed table is conformant, or every case below passes for the wrong reason"
    );
    fn row(t: &mut Table) -> &mut Entry {
      t.families
        .iter_mut()
        .flat_map(|f| f.entries.iter_mut())
        .chain(t.new_surface.iter_mut())
        .find(|e| e.path == "estate todo")
        .expect("`estate todo` is a row")
    }
    fn slot(e: &mut Entry) -> &mut Arg {
      e.args
        .iter_mut()
        .find(|a| a.kind == "subcommand")
        .expect("its verb slot")
    }
    let refused = |mutate: &dyn Fn(&mut Entry), says: &str| {
      let mut bad = table();
      mutate(row(&mut bad));
      let err = check_vocabularies(&bad).expect_err(says);
      assert!(
        err
          .iter()
          .any(|e| e.contains("`estate todo`") && e.contains(says)),
        "{says}: {err:?}"
      );
    };
    // The positive control: without its declaration, a withheld verb is the
    // AC-09.6 refusal again.
    refused(
      &|e| {
        slot(e).value_withheld.remove("done");
      },
      "names no facade for `done`",
    );
    refused(
      &|e| {
        slot(e)
          .value_withheld
          .insert("fly".to_string(), "a reason".to_string());
      },
      "value_withheld names `fly`, which is not one of its verbs",
    );
    refused(
      &|e| {
        slot(e)
          .value_withheld
          .insert("list".to_string(), "a reason".to_string());
      },
      "value_withheld names `list`, which value_facades serves",
    );
    refused(
      &|e| {
        slot(e)
          .value_withheld
          .insert("done".to_string(), " ".to_string());
      },
      "gives `done` no reason",
    );
    refused(&|e| e.exposed_on_mcp = false, "MCP does not expose the row");
    refused(
      &|e| {
        slot(e).value_read_or_mutate.remove("toggle");
      },
      "has no class for its verb `toggle`",
    );
    refused(
      &|e| {
        slot(e)
          .value_read_or_mutate
          .insert("list".to_string(), "banana".to_string());
      },
      "gives `list` the class \"banana\"",
    );
    refused(
      &|e| {
        slot(e)
          .value_read_or_mutate
          .insert("update".to_string(), "read".to_string());
      },
      "its verbs' classes make it `read`",
    );
    refused(
      &|e| e.read_or_mutate = "read".to_string(),
      "its verbs' classes make it `mutate`",
    );
  }

  /// Issue 0661: a verb slot's `value_flags` is the one home of each verb's
  /// flags, so the load refuses every way the map can disagree with its row.
  #[test]
  fn a_verbs_flags_are_declared_whole_and_only_once() {
    assert!(
      check_vocabularies(&table()).is_ok(),
      "the committed table is conformant, or every case below passes for the wrong reason"
    );
    fn slots(t: &mut Table) -> &mut Arg {
      t.families
        .iter_mut()
        .flat_map(|f| f.entries.iter_mut())
        .chain(t.new_surface.iter_mut())
        .find(|e| e.path == "estate slots")
        .expect("`estate slots` is a row")
        .args
        .iter_mut()
        .find(|a| a.kind == "subcommand")
        .expect("its verb slot")
    }
    let refused = |mutate: &dyn Fn(&mut Arg), says: &str| {
      let mut bad = table();
      mutate(slots(&mut bad));
      let err = check_vocabularies(&bad).expect_err(says);
      assert!(
        err
          .iter()
          .any(|e| e.contains("`estate slots`") && e.contains(says)),
        "{says}: {err:?}"
      );
    };
    refused(
      &|s| {
        s.value_flags.remove("wait");
      },
      "no list for its verb `wait`",
    );
    refused(
      &|s| {
        s.value_flags.insert("wait".to_string(), vec![]);
      },
      "is in no verb's value_flags",
    );
    refused(
      &|s| {
        s.value_flags.insert("fly".to_string(), vec![]);
      },
      "names `fly`, which is not one of its verbs",
    );
    refused(
      &|s| {
        s.value_flags
          .entry("grant".to_string())
          .or_default()
          .push("--bogus".to_string())
      },
      "gives `grant` the flag `--bogus`",
    );
    refused(
      &|s| {
        s.value_flags
          .entry("grant".to_string())
          .or_default()
          .push("--node".to_string())
      },
      "names one flag twice for `grant`",
    );
  }

  /// **`banana` on `st start` passed every check in the repo** (vc's probe,
  /// 2026-08-15), because these are bare `String`s with `#[serde(default)]` and
  /// nothing compared them to the vocabulary that declares them.
  ///
  /// Driven with that exact value, on all three fields, and paired with the
  /// real table coming back clean -- a refusal that fires on everything is not
  /// a check.
  #[test]
  fn a_value_no_vocabulary_declares_is_refused() {
    assert!(
      check_vocabularies(&table()).is_ok(),
      "the committed table is conformant, or every case below passes for the wrong reason"
    );

    let mut bad = table();
    bad.families[0].entries[0].disposition = "banana".to_string();
    let err = check_vocabularies(&bad).expect_err("an undeclared disposition is refused");
    assert!(
      err.iter().any(|e| e.contains("banana")),
      "the refusal names the offending value: {err:?}"
    );

    let mut bad = table();
    bad.families[0].entries[0].target.state = "banana".to_string();
    assert!(
      check_vocabularies(&bad).is_err(),
      "target.state is checked too -- it is the field that said five when it had six"
    );

    let mut bad = table();
    let flagged = bad
      .families
      .iter_mut()
      .flat_map(|f| f.entries.iter_mut())
      .find(|e| !e.flags.is_empty())
      .expect("some entry declares a flag");
    flagged.flags[0].disposition = "banana".to_string();
    assert!(
      check_vocabularies(&bad).is_err(),
      "and flag dispositions, which fail CLOSED and silently when unrecognised"
    );

    // An empty vocabulary must refuse rather than accept everything: a check
    // whose declared set is missing would otherwise pass on every row.
    let mut hollow = table();
    hollow.entry_dispositions.clear();
    assert!(
      check_vocabularies(&hollow).is_err(),
      "an absent vocabulary makes every row vacuously conformant"
    );
  }

  #[test]
  fn the_compiled_table_parses_and_names_its_schema() {
    let t = table();
    assert!(t.schema.starts_with("intent/dispatch-table@"));
    assert!(!t.families.is_empty(), "the table carries families");
  }

  #[test]
  fn paths_decompose_into_family_and_verb() {
    let st = Entry {
      when_to_use: None,
      // Absent here for the same reason the two below are empty: these are
      // fixtures for path decomposition, and declaring a daemon op on one
      // would put a serving claim into a test that no table makes.
      serving_op: None,
      // Added when `Entry` gained the field for the accepted-but-never-shown
      // `organise` spelling of `organize`. Empty here: these are fixtures for a different
      // property and inventing an alias would put a spelling into a test that
      // no table declares.
      hidden_aliases: Vec::new(),
      // Same reasoning one field over (INV-09). A twin is a RELATION, and
      // naming one here would assert a partner row these fixtures do not have.
      twin_of: String::new(),
      path: "st new".to_string(),
      help: String::new(),
      args: vec![],
      flags: vec![],
      target: Target::default(),
      disposition: "keep".to_string(),
      owner_wp: String::new(),
      aliases: vec![],
      exposed_on_mcp: false,
      read_or_mutate: "read".to_string(),
      mcp_always_load: false,
      recoverability: None,
      facade: None,
      flags_of: None,
    };
    assert_eq!(st.family(), "st");
    assert_eq!(st.verb(), Some("new"));

    let family = Entry {
      path: "st".to_string(),
      ..st.clone()
    };
    assert_eq!(family.family(), "st");
    assert_eq!(family.verb(), None);
  }

  /// **A default that names nothing is refused, and an open domain is not
  /// checked at all** -- driven here rather than by editing the table, which
  /// belongs to another node.
  ///
  /// Both arms matter and only together. Checking the closed domains without
  /// exempting `string` would refuse `init`'s `"the current directory name"`,
  /// which is correct as authored: it is a description of a computation, and
  /// refusing it would push someone to invent a literal that the CLI would then
  /// use as a project name. Exempting `string` without checking the rest would
  /// be an exemption wearing a check's name.
  #[test]
  fn a_default_outside_a_closed_domain_is_refused_and_an_open_one_is_left_alone() {
    let slot = |kind: &str, values: &[&str], default: &str| Arg {
      name: "command".to_string(),
      kind: kind.to_string(),
      arity: "0..1".to_string(),
      help: None,
      values: values.iter().map(|v| v.to_string()).collect(),
      default: Some(default.to_string()),
      value_help: Default::default(),
      value_when_to_use: Default::default(),
      value_flags: Default::default(),
      value_refusals: Default::default(),
      value_args: Default::default(),
      value_facades: Default::default(),
      value_read_or_mutate: Default::default(),
      value_withheld: Default::default(),
      required_unless: None,
    };
    let with = |arg: Arg| Entry {
      when_to_use: None,
      serving_op: None,
      hidden_aliases: Vec::new(),
      twin_of: String::new(),
      path: "todo".to_string(),
      help: String::new(),
      args: vec![arg],
      flags: vec![],
      target: Target::default(),
      disposition: "keep".to_string(),
      owner_wp: String::new(),
      aliases: vec![],
      exposed_on_mcp: false,
      read_or_mutate: "read".to_string(),
      mcp_always_load: false,
      recoverability: None,
      facade: None,
      flags_of: None,
    };

    assert!(
      unreachable_defaults(&with(slot("enum", &["info", "design"], "banana")), &[]).len() == 1,
      "an enum default outside its own values names nothing"
    );
    assert!(
      unreachable_defaults(&with(slot("enum", &["info", "design"], "info")), &[]).is_empty(),
      "and one inside them is fine -- a refusal that fires on everything is not a check"
    );
    assert!(
      unreachable_defaults(&with(slot("subcommand", &[], "list")), &["list", "update"]).is_empty(),
      "a subcommand slot with no values takes its domain from the SIBLING VERBS, which is how the \
       four rows that declare `default: list` and no values are legal"
    );
    assert!(
      unreachable_defaults(&with(slot("subcommand", &[], "list")), &["update"]).len() == 1,
      "and the sibling check is real: no `list` sibling, no reachable default"
    );
    assert!(
      unreachable_defaults(
        &with(slot("string", &[], "the current directory name")),
        &[]
      )
      .is_empty(),
      "an OPEN domain is not checked, because nothing can tell a value from a description of one"
    );
  }

  /// STae4f787: a row that names a `flags_of` source carries its flags
  /// unchanged, and the load refuses one that does not. The real table loads
  /// in every test, so each refusal is driven here on copies of a real row.
  #[test]
  fn a_flags_of_row_whose_flags_differ_from_its_source_is_refused() {
    let t = table();
    let source = entry(&t, "todo list").expect("`todo list` is a shipped row");
    let copy = Entry {
      path: "a copy".to_string(),
      flags_of: Some(source.path.clone()),
      ..source.clone()
    };
    assert_eq!(
      flags_of_refusal(&copy, Some(source)),
      None,
      "an unchanged copy passes"
    );

    let mut wider = copy.clone();
    wider.flags.push(Flag {
      spellings: vec!["--of-its-own".to_string()],
      ..source.flags[0].clone()
    });
    assert_eq!(
      flags_of_refusal(&wider, Some(source)),
      None,
      "a row may carry a flag of its own beside the copies"
    );

    let mut drifted = copy.clone();
    drifted.flags.pop();
    assert!(
      flags_of_refusal(&drifted, Some(source)).is_some_and(|why| why.contains("`todo list`")),
      "a copy that lost a flag is refused, and the refusal names its source"
    );
    let mut changed = copy.clone();
    changed.flags[0].help.push_str(", changed");
    assert!(
      flags_of_refusal(&changed, Some(source)).is_some(),
      "a copy whose flag was changed is refused"
    );
    assert!(
      flags_of_refusal(&copy, None).is_some(),
      "a source that is no shipped row is refused"
    );
    let chained = Entry {
      flags_of: Some("elsewhere".to_string()),
      ..source.clone()
    };
    assert!(
      flags_of_refusal(&copy, Some(&chained)).is_some(),
      "a source that names a source of its own is refused"
    );
  }

  #[test]
  fn a_pending_hv_ruling_does_not_unship_a_command() {
    // That a retired row does not ship is `is_shipped` itself, so it is not
    // asserted here: `retired()` and `shipped_entries` read the same two
    // fields. What can go wrong is a third state read as a retirement.
    let t = table();
    let shipped = shipped_entries(&t);
    assert!(
      shipped.iter().any(|e| e.target.state == "pending-hv"),
      "a pending usage-convention ruling does not remove a command from the surface"
    );
  }

  /// **All three arms of the recoverability rule, including the one that is
  /// about ABSENCE.** A vocabulary check that only rejects bad values passes a
  /// table where the field was never written -- which is the declared-but-not-
  /// deserialized class this register has now produced six instances of, and
  /// the reason the field is `Option` with the totality enforced here instead
  /// of by serde: serde can say something was missing, this can say WHICH.
  // AT-10.1 / AC-10.1 (ST0092 WP-10): every row the thread adds holds this.
  #[test]
  fn a_mutation_declares_its_recoverability_and_a_read_must_not() {
    assert!(
      check_vocabularies(&table()).is_ok(),
      "the committed table is conformant, or every case below passes for the wrong reason"
    );

    // Mutating in place rather than through a helper that hands out a
    // reference: a closure returning `&'static mut` needs `unsafe` to satisfy
    // the borrow checker, and reaching for `unsafe` to make a TEST compile is
    // how a test starts proving something about a program that does not exist.
    fn tamper(t: &mut Table, want: &str, value: Option<&str>) {
      let e = t
        .families
        .iter_mut()
        .flat_map(|f| f.entries.iter_mut())
        .find(|e| e.read_or_mutate == want && e.is_shipped())
        .expect("the surface has both kinds");
      e.recoverability = value.map(str::to_string);
    }

    let mut bad = table();
    tamper(&mut bad, "mutate", Some("banana"));
    let err = check_vocabularies(&bad).expect_err("an undeclared value is refused");
    assert!(
      err.iter().any(|e| e.contains("banana")),
      "the refusal names the offending value: {err:?}"
    );

    let mut bad = table();
    tamper(&mut bad, "mutate", None);
    let err = check_vocabularies(&bad).expect_err("a shipped mutation must declare it");
    assert!(
      err.iter().any(|e| e.contains("declares no recoverability")),
      "the refusal says the field is ABSENT rather than merely wrong: {err:?}"
    );

    let mut bad = table();
    tamper(&mut bad, "read", Some("reversible"));
    assert!(
      check_vocabularies(&bad).is_err(),
      "a read changes nothing, so a recoverability on it was copied rather than decided"
    );
  }

  /// **`AC-09.1` STATES THIS IN ITS OWN WORDS -- *a row declaring neither is
  /// REFUSED* -- AND UNTIL NOW THE ONLY THING ENFORCING IT WAS AN ATTRIBUTE
  /// THAT IS NOT THERE.**
  ///
  /// [`Entry::exposed_on_mcp`] and [`Entry::read_or_mutate`] carry no
  /// `#[serde(default)]`, and the doc comments beside them say that is
  /// deliberate. **A claim about an ABSENCE is invisible to review.** The
  /// natural way to lose it is someone meeting a parse failure on a hand-added
  /// row and adding `default` to make it go away: a missing `exposed_on_mcp`
  /// then silently becomes `false`, withholding a command from the agent
  /// surface, and a missing `read_or_mutate` becomes `""`, which is the
  /// absence-as-meaning this pair was minted to remove. **Every other test in
  /// this crate keeps passing while that happens**, which is what makes it
  /// worth a test rather than a comment.
  ///
  /// This is the mirror of the class `canon_keys_are_read.rs` opens with, and
  /// the two are not the same check. That file asks whether anyone READS a
  /// declared key, because a JSON file cannot say whether anyone is listening.
  /// This asks whether the type still REFUSES an absent one, because an
  /// attribute list cannot say what it does not contain.
  ///
  /// Driven one field at a time. Dropping both at once passes on EITHER
  /// refusal and proves neither.
  #[test]
  fn a_row_that_declares_neither_mcp_field_does_not_load() {
    let doc: serde_json::Value = serde_json::from_str(TABLE).expect("the committed table is JSON");
    assert!(
      serde_json::from_value::<Table>(doc.clone()).is_ok(),
      "the committed table loads, or every case below passes for the wrong reason"
    );

    fn without(doc: &serde_json::Value, key: &str) -> serde_json::Value {
      let mut doc = doc.clone();
      let entry = doc
        .get_mut("families")
        .and_then(|f| f.get_mut(0))
        .and_then(|f| f.get_mut("entries"))
        .and_then(|e| e.get_mut(0))
        .and_then(serde_json::Value::as_object_mut)
        .expect("the table has at least one family entry");
      assert!(
        entry.remove(key).is_some(),
        "the fixture must actually remove `{key}`, or the case is vacuous"
      );
      doc
    }

    for key in ["exposed_on_mcp", "read_or_mutate"] {
      let err = serde_json::from_value::<Table>(without(&doc, key)).expect_err(
        "a row declaring neither field is refused -- if this loads, the field grew a \
         `#[serde(default)]` and an unclassified row now has a silent answer",
      );
      let err = err.to_string();
      // Both halves, because `contains(key)` alone would hold for an error
      // about the field's VALUE and report a type change as this property.
      assert!(
        err.contains("missing field") && err.contains(key),
        "the refusal must say WHICH field is absent, since that is the whole \
         reason it refuses rather than defaulting: {err}"
      );
    }
  }

  /// The proof for [`Arg::required`] and [`Arg::repeated`], co-located with
  /// the predicates rather than left in a commit message.
  ///
  /// **Driven over the DECLARED vocabulary, and then asserted to BE the
  /// declared vocabulary**, which is the half that does not go stale: a fifth
  /// arity spelling added to the table fails the second assertion by name
  /// instead of being read by whichever arm of `repeated()` happens to catch
  /// it. Four cases passing proves the four cases; only the closure check
  /// proves there are four.
  ///
  /// **The first version of this test asserted `!required()` for `1..n` and
  /// passed** -- because it was written by reading the implementation it was
  /// meant to check, so it agreed with the defect. What caught it was a test
  /// in `guide.rs` written from the MEANING of the delimiters (`<x>` required,
  /// `[x]` optional), which had no way to inherit the mistake. A test derived
  /// from the code under test is a restatement wearing a green tick.
  #[test]
  fn an_arity_is_read_the_same_way_by_every_reader() {
    let arg = |arity: &str| Arg {
      name: "x".to_string(),
      kind: "string".to_string(),
      arity: arity.to_string(),
      help: None,
      values: vec![],
      default: None,
      value_help: Default::default(),
      value_when_to_use: Default::default(),
      value_flags: Default::default(),
      value_refusals: Default::default(),
      value_args: Default::default(),
      value_facades: Default::default(),
      value_read_or_mutate: Default::default(),
      value_withheld: Default::default(),
      required_unless: None,
    };

    for required in ["1", "1..n"] {
      assert!(
        arg(required).required(),
        "`{required}` has a minimum of one, so the caller must supply it -- `1..n` is the case spine.rs still reads as optional"
      );
    }
    for optional in ["0..1", "0..n"] {
      assert!(
        !arg(optional).required(),
        "`{optional}` admits zero, which is the whole of what the leading `0` says"
      );
    }

    assert!(
      !arg("1").repeated(),
      "a single required value is not a list"
    );
    assert!(
      !arg("0..1").repeated(),
      "an optional single value is not a list"
    );
    for many in ["0..n", "1..n"] {
      assert!(
        arg(many).repeated(),
        "`{many}` is the table's open-ended spelling and carries neither `+` nor `*` -- the trap"
      );
    }

    let declared: std::collections::BTreeSet<String> = shipped_entries(&table())
      .iter()
      .flat_map(|e| {
        e.args
          .iter()
          .map(|a| a.arity.clone())
          .chain(e.flags.iter().map(|f| f.arity.clone()))
      })
      .filter(|a| !a.is_empty())
      .collect();
    let covered: std::collections::BTreeSet<String> = ["1", "0..1", "0..n", "1..n"]
      .iter()
      .map(|s| s.to_string())
      .collect();
    assert_eq!(
      declared, covered,
      "the table declares an arity these predicates were never driven over -- add the case, do not widen a match arm"
    );
  }
}
