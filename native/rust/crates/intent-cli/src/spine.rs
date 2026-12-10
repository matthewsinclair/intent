//! The clap surface, BUILT from the dispatch table (AC-05.1).
//!
//! clap's builder API rather than its derive macros, and that is the whole
//! design: the table is runtime data, so the surface can be constructed FROM
//! it. A derive-based spine would be a second declaration of the same facts,
//! kept in step by whoever remembered -- which is the drift AC-05.1 forbids.
//! Here the table IS the surface, and `dispatch_ssot.rs` proves it in both
//! directions.
//!
//! **INV-02 lives here.** v2 exits 1 on every usage error; clap exits 2. D17
//! carries v2's codes over, so the override is applied once, at the framework
//! layer, rather than discovered as a hundred red conformance tests.

use clap::{Arg, ArgAction, Command};

use crate::dispatch::{self, Entry, Table};

/// v2's exit codes (INV-04): success, failure, and the `intent critic` 2.
///
/// **The third one was named in this comment and never declared** -- which is
/// issue 0038. Every v3 failure took `EXIT_ERROR`, so a command this build has
/// not implemented yet reported itself in the code that means "your code is
/// bad", and the consumer that reads that code -- the shipped pre-commit gate
/// -- blocked the commit and printed a remedy naming findings that do not
/// exist. Measured against v2 in this repository rather than inferred:
///
/// | event                                    | v2 | v3 |
/// | ---------------------------------------- | -- | -- |
/// | success                                  | 0  | 0  |
/// | unknown subcommand                       | 1  | 1  |
/// | usage error (a required argument absent) | 1  | 1  |
/// | a negative verdict from a gate           | 1  | 1  |
/// | the tooling cannot answer                | 2  | 2  |
///
/// **Two of the three cases issue 0038 proposed separating are already right
/// and have to stay 1**, because that is what v2 does and D17 carries v2's
/// codes over. Only the last row was wrong, and v2 reaches it by one route
/// (`intent critic` with a language it does not have) where v3 reaches it by
/// another (a table row this build has not wired), which is the same event:
/// the question was well formed and this binary cannot answer it.
pub const EXIT_OK: i32 = 0;
pub const EXIT_ERROR: i32 = 1;
/// **EVERY SHIPPED CONSUMER OF THIS BINARY'S EXIT CODES, ENUMERATED ONCE**
/// (issue 0043, swept 2026-08-16 at `caff2d17`). A comment here naming only the
/// pre-commit gate is how 0043 happened: `2` was chosen against the one caller
/// in view, and a different caller spells the opposite decision with the same
/// number.
///
/// | consumer                                   | invokes                    | what `2` MEANS there | action              |
/// | ------------------------------------------ | -------------------------- | ------------------- | ------------------- |
/// | `.claude/settings.json` `UserPromptSubmit`  | `claude hook require-in-session` | deliberate refusal | **blocks the prompt** |
/// | `.claude/settings.json` `SessionStart`      | `claude hook session-context`    | advisory | does NOT block -- **and the hook never runs** |
/// | Claude Code `Stop` (not wired to `intent`)  | --                         | refuse to stop      | 24s hang, zero output |
/// | `hooks/pre-commit.sh:175` (critic loop)     | `critic <lang>`            | tooling unavailable | **fails open**, commit proceeds |
/// | `.claude/scripts/post-tool-advisory.sh:73`  | `critic <lang>`            | nothing -- `\|\| true` | advisory suppressed |
/// | `hooks/pre-commit.sh:104`                   | `info`                     | **nothing at all**  | see below |
///
/// **The first three rows are MEASURED against Claude Code 2.1.233** (vc, five
/// arms, 2026-08-16), not read off a contract. Two of them matter beyond the
/// count. `SessionStart` failing open is a finding rather than a relief: the
/// session opens, `session-context.sh` never executes, and the project context
/// plus the `/in-session` reminder -- the documented entry to the whole gate --
/// **silently do not arrive**, so the migrated experience was a contextless
/// session that then refused its first prompt. And `Stop` is clean only by
/// accident of being a bare `echo`; routing it through `intent claude hook`,
/// which is the obvious tidying move, would arm a fourth distinct failure from
/// this one constant.
///
/// **So `2` has four measured meanings across four contracts, and there is no
/// value of this constant that is right for four contracts that disagree.**
/// The fix is not a better number, it is per-caller -- and for the Claude Code
/// side it is already structural rather than a choice: **`claude hook` is the
/// single door Claude Code reaches this binary through, and it DELEGATES.** It
/// execs the script, so every `2` a hook consumer sees is the script's own
/// deliberate one; no path inside `render::hook` produces `Unavailable`, which
/// `the_hook_door_never_answers_in_the_callers_refusal_code` holds it to.
///
/// **The last row is the one that changes the shape of the problem, and it is
/// why 0042 could never have been fixed by choosing a better number.** That
/// consumer does not read the exit code; it parses `INTENT_HOME:` out of
/// STDOUT and ignores the status entirely. An unimplemented command writes
/// nothing to stdout, so the path came back empty and both whiteboard guards
/// stopped enforcing -- at ANY exit code. **Some callers have a stdout
/// contract, not an exit-code contract**, and a command they depend on is
/// unfixable from this constant in either direction.
///
/// One more, from the same measurement, because it defeats the obvious
/// detector: **on a blocked prompt the `claude` process itself exits 0.** The
/// block is in-band, in the output stream. Any wrapper checking the process
/// status sees success while the model never saw the prompt -- a second silent
/// failure sitting in the exact layer somebody would reach for to catch the
/// first. Assert on OUTPUT there, never on the code.
///
/// **The table declares the shipped consumers its scan reaches** -- the
/// executable files of the canon a consumer project receives, as
/// `exit_code_consumers.rs` reads it -- **and the repository's own dev tooling
/// under `bin/.devbin` is outside it by that scope.**
///
/// **The general rule the table exists to make unmissable: an exit code is a
/// property of the CALLER's contract, not of this tool.** Before changing any
/// value here, or before routing a new failure to one, read the column that
/// says what each consumer does with it.
///
/// # The RETIRED class takes this code, and the reasoning is recorded because
/// # the number is the arguable half
///
/// Issue 0044: a command this build retired used to get clap's generic `1` --
/// the same number as a genuine runtime refusal and as a critic run that found
/// real problems. It now answers `2`, and `retired_refusal` is what makes that
/// possible: the class reaches a decision about WHAT it is instead of being
/// answered by WHERE in the parse tree it failed.
///
/// `2` over the alternatives, on the trade rather than on taste:
///
/// - **Over keeping `1`.** That is the measured live defect. "This command no
///   longer exists" and "your code has findings" are on opposite sides of a
///   safety decision and were the same number.
/// - **Over a NEW code.** vc's 0045 measured both gates: git pre-commit blocks
///   on `1` and fails open on everything else; Claude Code `UserPromptSubmit`
///   blocks on `2` and passes everything else. **A third value would block
///   neither**, so a retired command would sail through both gates -- the
///   fail-open this issue exists to close, rebuilt with a fresh number.
/// - **Accepting the residual**: retired and unimplemented are now
///   indistinguishable BY CODE. They are distinguished by message, and both
///   mean "do not expect this build to do that". A caller that must tell them
///   apart is asking a question no exit code has ever answered here.
///
/// **The mechanism is the fix and the number is a parameter.** A v2 script or
/// a person now reads `was retired in Intent v3` with the replacement where one
/// exists; that information arrives whatever hv rules the code should be.
///
/// **CONSTRAINT ON `intent critic`, WHICH IS NOT IN THIS BUILD YET AND MUST NOT
/// ARRIVE WITH THESE TWO CODES SWAPPED.** v2 exits `1` for findings at or above
/// the threshold (`bin/intent_critic:254`) and `2` for an invocation error
/// (`:89`, `:95`), and the shipped pre-commit gate writes the contract out in
/// its own comment at `lib/templates/hooks/pre-commit.sh:262`: _0 = clean, 1 =
/// findings at or above threshold, 2 = invocation error (fail-open for that
/// language)_.
///
/// **So `2` is the code the gate FAILS OPEN on.** A `critic` that landed here
/// exiting 1 for "cannot run" would put every migrated project in the fleet
/// into refusing every commit, with a remedy nobody can follow -- and one
/// exiting 2 for findings would have the gate wave through the code it was
/// built to stop. The two errors fail in opposite directions and neither is
/// visible from inside this crate.
///
/// **The agent guide asserted the swap in shipped prose until 2026-08-17**,
/// telling every agent that `intent critic` exits 2 when it has findings and
/// that this is "a verdict about your code and not a broken run". Both halves
/// were backwards. It is recorded here rather than only fixed there because
/// this is the file someone reads when they add the third exit code.
pub const EXIT_UNAVAILABLE: i32 = 2;

/// A rule the project ARMED could not be enforced here.
///
/// **THE THIRD EXIT CODE THE NOTE ABOVE ANTICIPATED, AND IT BLOCKS WHERE 2
/// FAILS OPEN.** `bin/intent_critic` uses it at `:334` and `:347`, and the
/// gate template gives it a dedicated arm that sets `AGGREGATE`. The
/// distinction is whose problem it is: 2 says the checker is broken, which is
/// ours and must not stop anyone committing; 3 says the checker works and this
/// project asked for a rule it cannot enforce, which has two ordinary remedies
/// the developer owns -- install the tool, or disarm the rule.
///
/// **`surface/dispatch-table.json` did not mention this code at all until
/// 2026-08-20** -- INV-04 named 0, 1 and 2 and titled itself accordingly while
/// the shipped surface had used 3 for the whole of v2. Corrected by ic at
/// `dc8ee802` on the measurement; recorded here because this is the file
/// someone reads when they add the FOURTH.
pub const EXIT_REFUSED: i32 = 3;

/// **THE ESTATE COULD NOT BE JUDGED, WHICH IS NOT THE SAME AS BEING FOUND
/// WANTING** (vc, 2026-09-12, issues `0308` and `0309`). `intent doctor`
/// answers this where there is no project here, where the config will not
/// parse, and where the project has not migrated to v3: it read nothing, so
/// nothing it printed is a verdict on anyone's work.
///
/// **IT IS 4 AND NOT 2, AND THE REASON IS A MEASUREMENT RATHER THAN A
/// PREFERENCE.** 2 is [`EXIT_UNAVAILABLE`], which this estate's own ST0058
/// `AC-00.5` records as already carrying FOUR meanings separated only by
/// prose -- and `retirement_is_enumerable` enumerates the unbuilt population
/// by the predicate *refuses at 2*, so a fifth meaning there would have made
/// `doctor` read as COMING SOON to every caller of that population. A code
/// already carrying four meanings does not take a fifth.
///
/// Consumers: the pre-commit gate fails OPEN on it, through the same `*)` arm
/// it has had since issue 0043, and says the estate went unenforced rather than
/// pretending it passed. The release preflight aborts on any non-zero, which is
/// right from the other direction -- a project the tool cannot judge does not
/// cut.
pub const EXIT_UNJUDGEABLE: i32 = 4;

/// How a command failed, and therefore which code reports it.
///
/// The error channel was a bare `String`, which answers "what do I print" and
/// nothing else. **Two further questions were already riding on it out of
/// band**: an EMPTY string meant "the verdict is on stdout, print nothing
/// more" (four sites -- the close gate, `at lint`, `doctor`, `sync`), and
/// there was no way at all to say "this build cannot answer", which is why
/// that case borrowed the code for "the answer is no".
///
/// A sentinel value standing in for a kind is readable exactly once, by
/// whoever wrote it. Naming the kinds puts the exit code beside the meaning
/// instead of leaving it to the caller to remember.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
  /// The command ran and the answer is no. Exit 1, message to stderr.
  Error(String),
  /// The verdict is already on stdout, where machines read it. Exit 1, silent.
  Verdict,
  /// This build cannot answer the question at all. Exit 2 -- v2's code for an
  /// unavailable tool, which consumers written against v2 treat as fail-open
  /// rather than as a negative verdict about their own work.
  Unavailable(String),
  /// The command ran, and a rule this project armed could not be enforced.
  /// Exit 3 -- the gate BLOCKS on this, unlike 2. See [`EXIT_REFUSED`].
  ///
  /// **NOT A KIND OF `Error`, THOUGH BOTH BLOCK.** `Error` says the answer is
  /// no; this says there was no answer for part of what was asked. Collapsing
  /// them would hand the operator "fix your code" when the honest message is
  /// "we could not check some of it".
  Refused(String),
  /// The command ran and could not judge the estate at all. Exit 4 -- see
  /// [`EXIT_UNJUDGEABLE`] for why it is not 2.
  ///
  /// **NOT A KIND OF `Unavailable`, THOUGH BOTH FAIL OPEN.** That one says this
  /// BUILD cannot answer; this says this ESTATE could not be read. A consumer
  /// enumerating what is not implemented yet keys on the first and must not
  /// collect the second.
  Unjudgeable(String),
}

impl Failure {
  pub fn code(&self) -> i32 {
    match self {
      Failure::Error(_) | Failure::Verdict => EXIT_ERROR,
      Failure::Unavailable(_) => EXIT_UNAVAILABLE,
      Failure::Refused(_) => EXIT_REFUSED,
      Failure::Unjudgeable(_) => EXIT_UNJUDGEABLE,
    }
  }

  /// What to write to stderr, if anything. `None` is not "the empty string" --
  /// it is the verdict case, which has already written to stdout.
  pub fn message(&self) -> Option<&str> {
    match self {
      Failure::Error(m)
      | Failure::Unavailable(m)
      | Failure::Refused(m)
      | Failure::Unjudgeable(m) => Some(m),
      Failure::Verdict => None,
    }
  }
}

/// So `?` still carries the message-only helpers (`arg`, `open`, `fail`) that
/// have no opinion about the code, and they keep the default.
impl From<String> for Failure {
  fn from(message: String) -> Self {
    Failure::Error(message)
  }
}

impl From<&str> for Failure {
  fn from(message: &str) -> Self {
    Failure::Error(message.to_string())
  }
}

/// **THE SHIPPED SURFACE: what `intent --help` prints, built from the
/// committed dispatch table.**
///
/// [`build`] takes a table so a test can hand it one; this takes none, and the
/// distinction is the point. Four callers wanted *the real surface* -- the
/// help page, the palette's allow-list, the dispatcher, and their tests -- and
/// each was spelling `build(&dispatch::table())` for itself. That is not a
/// Highlander violation yet, and it is the shape of one: the day a caller
/// needs the surface built differently, the other three keep agreeing with
/// each other and stop agreeing with it.
pub fn surface() -> Command {
  build(&crate::dispatch::table())
}

/// Build the whole surface from the table.
#[allow(
  clippy::panic,
  reason = "INVARIANT: check_vocabularies refuses this table shape at load, so reaching the panic is a build defect"
)]
pub fn build(table: &Table) -> Command {
  let mut root = Command::new("intent")
    // **ONE CAPABILITY, TWO SPELLINGS, PRINTING THE SAME BYTES BY
    // CONSTRUCTION.** `intent version` and the flag both print
    // `crate::version_line()` rather than composing a line of their own, so the
    // two cannot drift. That drift is the defect the row was raised on: the flag
    // answered rc=0 with a version and the subcommand refused rc=2 as
    // unimplemented, in one binary, with the failing spelling the one a person
    // types first.
    //
    // THE COMMIT IS BAKED IN PER THE `corrected` RATIFICATION (hv 2026-08-14),
    // and the reason is that a version alone does not identify a build here:
    // every binary in this estate reports `3.0.0-dev`, so the version answers
    // "which line" and only the commit answers "which build". `SOURCE_COMMIT`
    // carries its dirt INSIDE the value (`dirty-<sha>`, or `unknown` when git
    // could not answer), so this line cannot report a dirty build as a clean
    // one by dropping a second field nobody reads.
    //
    // THE KIND IS A WORD AFTER THE BUILD, `release` or `dev` (issue 0534):
    // the commit alone could not say whether this is the tagged release or a
    // dev-tree build.
    //
    // **CLAP HOLDS ONLY THE VERSION, SO THE FLAG EXISTS; THE LINE IS
    // `crate::version_line`** (ST0087 WP-01), which [`parse`] prints for
    // `DisplayVersion` and `intent version` prints too. The line names the
    // running tree, which costs a read of git in a dev tree, so it is built
    // when asked for rather than whenever the Command is.
    .version(env!("CARGO_PKG_VERSION"))
    // FROM THE TABLE, like every other help string on the surface (EXP-08).
    // This was the ONE `.about("...")` literal in the CLI: every family, entry,
    // verb and flag below already reads its help from the table, so the root was
    // the single place the SSOT claim was false -- and it is the first line an
    // agent reads from `intent --help`. It also went through a different code
    // path from the rest, so `help_text_is_the_tables_help_text()` could not see
    // it: that test spot-checks one command on the argument that the MECHANISM
    // carries the others, and the root was not on the mechanism.
    .about(table.root_help.clone())
    // **LEAST-CHARS-NECESSARY-TO-BE-UNIQUE, ON EVERY LEVEL OF THE TREE** (hv,
    // 2026-08-30). `intent explo` reaches `explore`; `intent st l` reaches
    // `st list`. clap propagates this to child subcommands, so it is declared
    // once here rather than at each of the families -- which also means a family
    // added later inherits it without anyone remembering to.
    //
    // **AN AMBIGUOUS PREFIX STILL REFUSES, AND THAT IS THE HALF THAT MATTERS.**
    // `intent exp` is `explore` OR `export`, and resolving it either way would
    // be picking for the user. The failure this setting could introduce is not
    // ambiguity -- it is a prefix that resolves TODAY and silently resolves to
    // something ELSE tomorrow when a new verb lands beside it, which is why
    // `prefix_resolution.rs` pins the currently-unique ones against the shipped
    // table rather than against a list.
    .infer_subcommands(true)
    // v2 prints its own usage block and exits 1; clap's help/version exit 0
    // and write to stdout, which is the one place we take clap's behaviour
    // deliberately (INV-07 records that v2's `--help` reporting failure on 10
    // of 27 commands is a DEFECT, not a contract).
    .subcommand_required(false)
    .arg_required_else_help(false)
    .disable_help_subcommand(true)
    // **ROUTING TO THE DAEMON IS OPT-IN, AND THIS FLAG IS THE WHOLE TRIGGER**
    // (hv, 2026-08-30). The build shipped for half a day with routing as the
    // DEFAULT -- a verb the daemon could serve went over the wire whenever a
    // daemon happened to be answering -- and hv reversed it: *it should just
    // use intentsvcs when run locally ... intentd is for cross-project work,
    // like looking at a ST in another project on the same machine. So, whilst
    // it is possible for the intent cli to use the daemon, that shouldn't be
    // the default.*
    //
    // **THE PROPERTY THIS BUYS IS BIGGER THAN THE LATENCY, AND THE SAME DAY
    // PAID FOR IT.** An `intentd --help` typed while diagnosing something else
    // started a real daemon under the developer's own `$HOME`, and every
    // session on the machine had its store verbs refused for three minutes.
    // **Under opt-in routing an accidental daemon changes nothing**, because a
    // daemon being up no longer changes what a local command does.
    //
    // **THE SPELLING IS hv's OWN** (`intent --daemon ...`, verbatim), which is
    // why it is here rather than routed as a naming question. It is `global`
    // so `intent --daemon st list` and `intent st list --daemon` are the same
    // invocation -- a flag that worked in only one position would be a trap
    // whose only symptom is being silently ignored.
    //
    // **NOT IN THE DISPATCH TABLE, AND THAT IS A GAP RATHER THAN A DESIGN.**
    // The table describes families, entries and their flags; a flag row's
    // `global` key (issue If003637) carries a family's flag to its verbs, and
    // there is still no row shape for a ROOT-level global, so this is the
    // second home for one piece of surface. It is recorded here rather than
    // left to be discovered, and the fix is a table shape, not a comment.
    .arg(
      Arg::new("daemon")
        .long("daemon")
        .global(true)
        .action(ArgAction::SetTrue)
        .help("ask a running intentd instead of this process"),
    );

  for family in &table.families {
    let Some(family_entry) = family.entries.iter().find(|e| e.verb().is_none()) else {
      continue;
    };
    if !family_entry.is_shipped() {
      continue;
    }

    let mut cmd = command_for(&family.name, family_entry);
    let verbs: Vec<&Entry> = family
      .entries
      .iter()
      .filter(|e| e.verb().is_some() && e.is_shipped())
      .collect();

    for entry in &verbs {
      cmd = cmd.subcommand(leaf(entry));
    }
    // **THE PREDICATE MOVED TO `dispatch`, AND THE CONDITION IS UNCHANGED.**
    // At this point `family_entry` is already known shipped, so
    // `family_builds_out_its_verbs` is exactly the `!verbs.is_empty()` this
    // line used to read. It is a function rather than an inline test because
    // `AC-06.13` enumerates what the binary OFFERS and must be able to ask the
    // same question from the other side -- see the doc comment there for why a
    // restated rule would have been a second home, and for why the name
    // describes this WHOLE block rather than the help verb alone.
    if dispatch::family_builds_out_its_verbs(family) {
      // **`intent <family> help`, ADDED EXPLICITLY RATHER THAN BY CLEARING
      // `disable_help_subcommand`** (issue 0203, vc ruled (ii) 2026-09-02).
      // v2 answers this on six of nine families and v3 answered it on none,
      // which `parity.md:7` puts in scope as command grammar.
      //
      // **THE OBVIOUS FIX IS THE ONE THAT CANNOT BE TAKEN, AND ITS FAILURE
      // MODE IS WHY THIS COMMENT IS HERE.** Clearing the root's
      // `.disable_help_subcommand(true)` would give clap a generated `help` on
      // every family -- and a SECOND one at the root, which already ships an
      // explicit `help` entry from the table served by `render::help_root`.
      // clap answers a duplicate with a DEBUG assertion, so, driven both ways:
      // debug panics at rc=101 on EVERY invocation including `--help`, while
      // release returns rc=0 and works, because `debug_assert` is compiled
      // out. **Loud in the profile nobody ships, silent in the profile
      // everybody runs.** Verifying against the shipped binary -- the natural
      // thing to reach for -- would have reported success.
      //
      // **AND THE SETTING PROPAGATES FROM THE ROOT AND OVERRIDES THE
      // FAMILIES**, so `disable_help_subcommand(false)` per family leaves all
      // nine still refusing: there is no surgical form of the obvious fix.
      // Adding the verb here costs a line and hands nothing to clap.
      cmd = cmd.subcommand(help_verb());
      // **THE FAMILY'S OWN FLAGS AND POSITIONALS ARE ATTACHED HERE**, and
      // before this they were not: `with_args` was called only on the verbless
      // branch, so a flag declared on the family row existed on every leaf and
      // nowhere else. `todo` declares `--json`; `intent todo --json` exited 1
      // while `intent todo list --json` worked. The flag existed everywhere
      // except on the command that declares it (ic, measured).
      //
      // Not routed through `with_args`, deliberately: that function also
      // expands a slot's `values` into subcommands, and here the verbs are
      // sibling ENTRIES rather than slot values, so it would build them twice.
      cmd = flags(positionals(cmd, family_entry), family_entry, None);

      // **`subcommand_required` COMES FROM THE DECLARED ARITY**, and was
      // hardcoded `true`. `arity: "0..1"` with a default verb means the bare
      // command is legal -- v2 exits 0 on `intent todo`, v3 exited 1, on 8 of
      // 8 reachable families that declare it. The rule was already implemented
      // correctly three lines away in `with_args` and hardcoded wrongly here:
      // **one rule, two implementations, and only one of them right** is the
      // Highlander failure rather than a typo.
      //
      // **Third instance, and this is the collapse.** The rule was then spelled
      // a THIRD way -- `arity == "1"` inline, here and in `with_args` -- beside
      // `Arg::required`, which asks the same question and answers it for `1..n`
      // as well. Measured across the shipped table: subcommand slots declare
      // only `1` and `0..1`, so the three agreed on every row and the divergence
      // was latent rather than absent. A rule that is correct only because its
      // domain has not yet reached the case that separates its implementations
      // is one row away from being wrong in two places.
      //
      // **The ABSENT slot no longer defaults, it asserts.** `is_none_or` made
      // an undeclared slot silently subcommand-REQUIRED, which is how v3
      // answered `intent config` at exit 1 where v2 exits 0. The table now
      // GUARANTEES the declaration for any family with shipped verbs and this
      // ASSERTS it -- the same fact stated at both ends, so neither can drift
      // into being the only one that knows.
      let slot = family_entry
        .args
        .iter()
        .find(|a| a.kind == "subcommand")
        .unwrap_or_else(|| {
          panic!(
            "`{}` has shipped verbs and declares no `subcommand` arg. `check_vocabularies` refuses this at table load, so reaching it here means the guarantee \
             and the assertion have come apart -- a build defect, never anything a user did",
            family_entry.path
          )
        });
      cmd = cmd
        .subcommand_required(slot.required())
        .arg_required_else_help(false);
    } else {
      cmd = with_args(cmd, family_entry);
    }
    root = root.subcommand(cmd);
  }

  // Commands v3 adds. They are top-level families with no sibling verbs, so
  // they take the same path a verbless family takes -- from the operator's
  // side `intent search` is a command or it is not, and where the table
  // recorded it makes no difference to that.
  for entry in &table.new_surface {
    if !entry.is_shipped() {
      continue;
    }
    root = root.subcommand(with_args(command_for(&entry.path, entry), entry));
  }
  root
}

/// `<family> help` -- the per-family spelling of `--help`, built explicitly.
///
/// **NOT `Command::new("help")` AT THE ROOT.** The root's `help` is a table
/// entry with a renderer arm; this is a sibling verb on each family, and the
/// two must not be made one thing -- see the call site for what clap does with
/// a duplicate.
fn help_verb() -> Command {
  Command::new("help").about("Print this command's help")
}

/// A clap command built from a table entry: its name, its help, and the v2
/// spellings it still has to answer to.
///
/// **Every Entry-backed Command is built here**, and that is the point rather
/// than tidiness. Issue 0039 was a property that had to hold at three separate
/// construction sites -- the family, the leaf verb, and the new-surface top
/// level -- and held at none of them, because there was no single place where
/// "a Command made from an Entry" was expressed. `.about(entry.help)` was
/// already being repeated at all three; the aliases would have been the fourth
/// thing to remember three times.
///
/// Callers filter on `is_shipped()` before reaching here, which is what keeps
/// an alias on a `retire` row retired: registering it would bring a withdrawn
/// command back through its old spelling while the canonical one stays gone.
fn command_for(name: &str, entry: &Entry) -> Command {
  let mut cmd = Command::new(name.to_string())
    .about(entry.help.clone())
    .disable_help_subcommand(true);
  for alias in entry.alias_verbs() {
    // VISIBLE, because a declared alias is a documented spelling: a hidden one
    // would work and be undiscoverable, which is a different way of not
    // shipping it.
    cmd = cmd.visible_alias(alias.to_string());
  }
  // **ACCEPTED AND NEVER SHOWN** -- `alias`, not `visible_alias`. See
  // `Entry::hidden_aliases` for why this is a separate list rather than a flag
  // on the one above: these are two dispositions, and the visible one's reason
  // (the spelling is documented, so hiding it would be a way of not shipping it)
  // is exactly what does NOT apply to a courtesy spelling.
  for alias in &entry.hidden_aliases {
    cmd = cmd.alias(alias.to_string());
  }
  cmd
}

/// One leaf verb, with its positional arguments and flags.
fn leaf(entry: &Entry) -> Command {
  let verb = entry.verb().unwrap_or(&entry.path);
  with_args(command_for(verb, entry), entry)
}

fn with_args(mut cmd: Command, entry: &Entry) -> Command {
  // A `subcommand` pseudo-arg carrying VALUES is the surface's third level:
  // `intent claude skills install` is `claude skills` with `install` in its
  // verb slot. Build those values as real subcommands, and hang the entry's
  // remaining positionals off each of them -- `install` takes the skill name,
  // the parent does not.
  //
  // Skipping them (as this did) cost more than the missing verbs. Where a
  // free-form positional sat beside the slot -- `claude skills` declares
  // `name` at arity `0..n` -- it silently swallowed whatever was typed, so
  // `intent claude skills bogus-verb` was ACCEPTED. A surface that accepts an
  // invented verb is a No Silent Errors failure, not a gap.
  //
  // **EACH LEAF CARRIES ITS OWN VERB'S FLAGS AND NO OTHER** (issue 0661), as
  // the slot's `value_flags` declares them. Every leaf used to carry the
  // entry's whole flag set, so `--help` listed flags the verb refused, and the
  // parent carried them too, where a flag given before the verb was parsed and
  // never read. The parent now carries only what the bare command reads.
  if let Some(slot) = entry.valued_slot() {
    for value in &slot.values {
      let mut leaf = Command::new(value.clone());
      // Issue 0332: each verb says what it does in its parent's `--help`.
      if let Some(help) = slot.value_help.get(value) {
        leaf = leaf.about(help.clone());
      }
      leaf = positionals_of(leaf, entry, slot.args_of(value));
      leaf = flags(leaf, entry, Some(slot.flags_of(value)));
      cmd = cmd.subcommand(leaf);
    }
    // The slot must be filled, or the bare command is legal and does something
    // of its own. Read through [`Arg::required`] like every other arity
    // question in this file -- the inline `arity == "1"` that used to be here
    // was the second of three copies of one rule.
    return flags(
      cmd.subcommand_required(slot.required()),
      entry,
      Some(entry.bare_flags()),
    );
  }

  cmd = positionals(cmd, entry);
  flags(cmd, entry, None)
}

fn positionals(cmd: Command, entry: &Entry) -> Command {
  positionals_of(cmd, entry, None)
}

/// The positionals one verb takes: those its slot's `value_args` names, or
/// every positional when `only` is `None` (INV-11).
fn positionals_of(mut cmd: Command, entry: &Entry, only: Option<&[String]>) -> Command {
  for arg in &entry.args {
    // A valueless `subcommand` pseudo-arg describes a family's verb slot,
    // which is filled by sibling entries rather than by a positional.
    if arg.kind == "subcommand" {
      continue;
    }
    if only.is_some_and(|names| !names.contains(&arg.name)) {
      continue;
    }
    // **BOTH predicates now come from the table's own type** (ic, measured
    // 2026-08-16). The inline `arity == "1"` here was false for `1..n`, which
    // declares a MINIMUM of one -- so `intent lang init` with no language
    // parsed cleanly and fell through to the renderer, where v2 refuses it
    // outright (`bin/intent_lang:251`). Two rows were affected, `lang init` and
    // `lang remove`, and both are latent only because `lang` is unwired: the
    // day WP-07 wires it, the renderer is handed an empty list.
    //
    // The `multiple` half was already correct and moves for the same reason
    // rather than a different one. Two readers of one grammar drift, and this
    // one drifted in the half nobody had a test for -- ic's own first test for
    // `required()` asserted the wrong answer and PASSED, because it was
    // written by reading the implementation instead of the meaning of `<x>`.
    // **A DECLARED FLAG CAN MAKE A REQUIRED SLOT OPTIONAL, AND UNTIL THIS LINE
    // THE GRAMMAR HAD NO WAY TO SAY SO** (ic, 2026-08-26). `critic` carries
    // `--languages`, which `render::critic` answers on its first line before a
    // language is read -- and clap refused the invocation before that line
    // could run, so a flag `--help` advertises as answering-and-exiting exited
    // 1 and printed nothing. `bin/.devbin/lib/cmd/check` was the one consumer
    // then, and it fails CLOSED, naming the cause. **The canon pre-commit gate
    // did NOT use this flag then and was never opened by it**: it read the
    // languages array from config with `jq` and dispatched the positional
    // spelling. Since issue Ic5f63aa the gate reads this flag to tell a code
    // language from an on-demand one, and a flag that gives no list leaves it
    // on that old dispatch. The measurement, and the fleet-wide claim it
    // corrects, are in `flag_reachability.rs` beside the test rather than
    // restated here.
    //
    // **THE TWO CALLS ARE EXCLUSIVE, AND THAT IS clap's RULE RATHER THAN A
    // PREFERENCE HERE.** `.required(true)` beside `required_unless_present` is
    // a debug assertion -- `Argument lang: required conflicts with
    // required_unless*`, exit 101 -- so the obvious spelling that adds the
    // exception to the existing call does not merely lose, it panics. Measured
    // by running it, which is the only reason the green below means anything.
    // `required_unless_present` already implies required, so nothing is lost:
    // the arm it replaces said the same thing without the exception.
    //
    // Read from the table rather than special-cased on the row's name, for the
    // reason `flag_reachability.rs` states about hand-listed populations: a
    // second instance arriving under another name would be invisible to a check
    // that knows only this one. The corollary is that the field IMPLIES a
    // minimum of one -- declared beside a `0..1` arity it would make an
    // optional slot conditionally required, which is a contradiction the table
    // has no instance of and which fails loudly rather than quietly if it ever
    // gains one.
    let mut a = Arg::new(arg.name.clone()).value_name(arg.name.to_uppercase());
    if let Some(help) = &arg.help {
      a = a.help(help.clone());
    }
    a = match &arg.required_unless {
      Some(flag) => a.required_unless_present(flag.clone()),
      None => a.required(arg.required()),
    };
    a = if arg.repeated() {
      a.action(ArgAction::Append).num_args(1..)
    } else {
      a.action(ArgAction::Set)
    };
    // **A LITERAL default reaches clap; a described one cannot** (issue 0039's
    // remaining item). `Arg.default` was validated by `unreachable_defaults`
    // and rendered by nothing, while `Flag.default` reached clap -- so the same
    // word meant "honoured" on a flag and "recorded" on an argument.
    //
    // **It is three claims wearing one field name, and only one of them is a
    // clap default.** Measured across the shipped table: two `enum` args carry
    // a literal from a closed domain (`st show`/`st edit`, `info`); five
    // `subcommand` slots carry a default VERB, which is a dispatch decision and
    // not a value -- `intent todo` runs `todo list`, measured; and one `string`
    // arg carries PROSE, `init`'s "the current directory name", which is a
    // description of a computation and would reach clap as that literal text.
    //
    // So the domain has to be closed for the value to be honourable, which is
    // the same question `unreachable_defaults` already asks in order to check
    // it. Rendering the open case would put the sentence "the current directory
    // name" into a project name.
    if let Some(default) = &arg.default
      && arg.kind == "enum"
    {
      a = a.default_value(default.clone());
    }
    cmd = cmd.arg(a);
  }
  cmd
}

/// The entry's shipped flags, as clap args on `cmd`: every one of them, or with
/// `only`, those answering to one of its spellings -- a verb leaf's own set.
#[allow(
  clippy::panic,
  reason = "INVARIANT: a flag with no usable spelling is refused as a table defect, so reaching the panic is a build defect"
)]
fn flags(mut cmd: Command, entry: &Entry, only: Option<&[String]>) -> Command {
  for flag in &entry.flags {
    if let Some(only) = only
      && !only.iter().any(|s| flag.answers_to(s))
    {
      continue;
    }
    // `help` spellings are clap's own; re-declaring them collides. This is a
    // fact about clap rather than a policy, so it stays even though the table
    // now also marks those rows `intrinsic` -- `ships()` would skip them
    // anyway, and the day it does not, this is what stops the collision.
    if flag
      .spellings
      .iter()
      .any(|s| s == "--help" || s == "-h" || s == "help")
    {
      continue;
    }
    // **THE DISPOSITION, HONOURED AT THE LEVEL IT IS DECLARED** (EXP-05). The
    // entry-level check drops a retired COMMAND; without this, a retired or
    // undecided flag on a SHIPPED command was built regardless, so `--help`
    // advertised what no renderer would answer. See [`Flag::ships`] for why
    // `pending` is out rather than in.
    if !flag.ships() {
      continue;
    }
    let short = flag.short();
    // **A SHORT-ONLY FLAG IS BUILT, NOT DROPPED.** This was `let Some(long) =
    // ... else { continue }`, so a flag with no long spelling vanished with no
    // diagnostic -- three `keep` flags declared in the table and present in no
    // surface (`claude subagents -v`, `claude skills -v`, `fileindex -r`).
    // IN-AG-NO-SILENT-001, three times, and invisible from either end: the
    // table said it shipped and the binary said no such flag.
    let long = flag.long();
    // A flag with neither spelling cannot be built at all, and the table and
    // the spine disagree about what exists. Refusing is the only honest move:
    // continuing here is what hid the three above.
    let id = match flag.arg_id() {
      Some(id) => id,
      None => panic!(
        "dispatch table: a flag on `{}` declares no usable spelling ({:?}); the table claims a \
         flag the spine cannot build",
        entry.path, flag.spellings
      ),
    };
    let mut a = Arg::new(id).help(flag.help.clone());
    if let Some(long) = long {
      a = a.long(long);
    }
    if let Some(short) = short {
      a = a.short(short);
    }
    a = if flag.kind == "bool" {
      a.action(ArgAction::SetTrue)
    } else {
      a.action(ArgAction::Set)
    };
    // **The authored placeholder, where clap otherwise prints the argument's
    // internal id.** `--evidence <evidence>` was clap's fallback showing our
    // own identifier back to the reader; the table says `<ref>`. 35 rows
    // declared one and the surface showed none of them (issue 0035).
    //
    // The delimiters are stripped because clap adds its own: the table writes
    // `<text>` and `[dir]` as the reader should SEE them, and passing either
    // through unstripped renders `<<text>>`. A value with no delimiters --
    // `open|closed|all` -- is passed whole and clap wraps it once.
    if let Some(value) = &flag.value
      && flag.kind != "bool"
    {
      // **THE `...` IS STRIPPED AND READ NO FURTHER.** It is a rendering, and
      // the fact it used to carry -- this flag takes a list -- is `arity`,
      // below. Passing the whole string through as a name is what produced
      // `--files <<path> ...>`, the double-bracket rendering this strip exists
      // to prevent.
      //
      // **THIS FUNCTION WROTE `num_args` TWICE, THIRTY LINES APART** (vc, under
      // hv's standing Highlander review): once from the `...` in this string
      // and once from `arity_bounds`. It was benign only while the two carriers
      // had disjoint populations, and the ruling that makes `arity`
      // authoritative ends that -- the three rows carrying `...` now declare
      // `arity: "1..n"`, so both writers would have covered them. **The fix is
      // the DELETION, not a test that the two agree**: a test would make the
      // second writer permanent and merely require it to be right.
      let name = placeholder(value);
      a = a.value_name(name.to_string());
    }
    // **A DECLARED ARITY REACHES clap, AND ON A FLAG THAT MEANS `=`.** The
    // register says `--editor` takes `0..1` values -- `intent edit st ST0001
    // --editor` uses `$VISUAL`, `--editor=vim` names one. Read as a plain
    // optional value it is AMBIGUOUS rather than merely loose: `edit` has three
    // positionals, so `--editor vim` gives clap no way to know whether `vim` is
    // the program or the next positional, and it will take it as the program
    // and then refuse the row for a missing argument. `require_equals` is what
    // makes the optional value decidable, so it is not a stylistic preference
    // about `=` -- it is the half without which the arity cannot be honoured at
    // all.
    //
    // Applied only where the table declares an arity, so the 100-odd flags that
    // declare none keep `ArgAction::Set`'s exactly-one and this changes nothing
    // for them.
    if let Some((min, max)) = dispatch::arity_bounds(&flag.arity)
      && flag.kind != "bool"
    {
      a = match max {
        Some(max) => a.num_args(min..=max),
        // **AN UNBOUNDED FLAG REPEATS; IT DOES NOT TAKE A GREEDY LIST**
        // (issue 0305). `num_args(min..)` beside `ArgAction::Set` inverted both
        // halves of what the row declares: the value list had no terminator, so
        // the next POSITIONAL was read as another value, and `Set` refused the
        // second occurrence outright. `intent search --kind def <name>` --
        // the spelling `CLAUDE.md`, `AGENTS.md`, the Highlander rule and three
        // skills all prescribe as THE prior-art check -- therefore answered
        // `nothing to search for`, while the `...` in its own help line
        // promised a repetition the parser rejected.
        //
        // **THE SWALLOW IS WORSE AWAY FROM `search`, WHICH IS WHY THIS IS
        // READ FROM THE ARITY AND NOT PATCHED ON THREE NAMES.** `at new
        // --covers <acid>... <STID> <ATID>` ate both required positionals and
        // `critic --files <path>... [LANG]` ate the language. A future seventh
        // row would inherit the defect in silence under a name-shaped fix, for
        // the reason `flag_reachability.rs` states about hand-listed
        // populations: the census is what misses the instance.
        //
        // Costs one undocumented spelling, stated rather than discovered:
        // `--kind def ref` no longer reads as two values. It is the same greed.
        None => a.action(ArgAction::Append).num_args(1),
      };
      if min == 0 {
        a = a.require_equals(true);
      }
    }
    // **Declared requiredness reaches the parser**, so the usage line stops
    // presenting a required flag as optional. It is belt-and-braces rather than
    // the only thing standing there: the facade guards the same values and
    // catches the case this cannot, an EMPTY value that satisfies clap.
    if flag.required {
      a = a.required(true);
    }
    // A default makes the flag always-present downstream, so it is applied only
    // where the table names a literal one.
    if let Some(default) = &flag.default
      && flag.kind != "bool"
    {
      a = a.default_value(default.clone());
    }
    // A flag the register marks `global` is taken after a verb as well as
    // before it (issue If003637), so `intent issues add --project <p>` is not
    // refused as an unknown flag.
    if flag.global {
      a = a.global(true);
    }
    cmd = cmd.arg(a);
  }
  cmd
}

/// A declared `value` split into the name clap should print and whether the row
/// describes a REPEATED value.
///
/// Three shapes, because the table writes three and collapsing them loses
/// something each time:
///
/// - `<name>` / `[dir]` -- the delimiters are the table showing the reader what
///   they will see, and clap adds its own pair, so they come off.
/// - `<path> ...` -- a name plus an arity. The name comes off the same way and
///   the ellipsis becomes `num_args`, which is where the fact belongs.
/// - `open|closed|all` -- no delimiters, so the whole string is the name and
///   clap wraps it once. The author wrote the alternation to be read as one.
fn placeholder(value: &str) -> &str {
  let head = value.trim();
  head
    .strip_prefix('<')
    .and_then(|v| v.strip_suffix('>'))
    .or_else(|| head.strip_prefix('[').and_then(|v| v.strip_suffix(']')))
    .unwrap_or(head)
}

/// Parse argv, applying INV-02: a usage error exits 1 in v2's voice.
///
/// clap's own rendering is replaced rather than reformatted. Its message shape
/// ("error: unexpected argument '--x' found", plus a usage block and a tip) is
/// a different contract from v2's single `error: ...` line, and the BATS estate
/// asserts v2's. Help and version are the exception: they are not failures, so
/// they print and exit 0.
pub fn parse(argv: &[String]) -> Result<clap::ArgMatches, i32> {
  let table = dispatch::table();
  let root = build(&table);
  match root.clone().try_get_matches_from(argv) {
    Ok(matches) => {
      // Before any verb runs, so a refusal here writes nothing: no row, no
      // event, no file. See `title_token_refusal` (issue 0223).
      if let Some(refusal) = title_token_refusal(&root, &matches, argv) {
        eprintln!("{refusal}");
        return Err(EXIT_ERROR);
      }
      Ok(matches)
    }
    Err(e) => {
      use clap::error::ErrorKind;
      match e.kind() {
        ErrorKind::DisplayHelp => {
          print!("{e}");
          Err(EXIT_OK)
        }
        ErrorKind::DisplayVersion => {
          println!("{}", crate::version_line());
          Err(EXIT_OK)
        }
        _ => {
          // **ISSUE 0044's structural half: a retired command now reaches a
          // decision about WHAT it is.** Before this, retirement removed the
          // name from the clap surface, so the refusal happened strictly
          // earlier than the code that chooses a meaningful answer -- and the
          // careful work in `d2b8e76d` was unreachable for exactly the class a
          // migration hits most.
          if let Some(refusal) = retired_refusal(&table, argv) {
            eprintln!("{refusal}");
            return Err(EXIT_UNAVAILABLE);
          }
          // **`unrecognized subcommand` IS FALSE FOR AN AMBIGUOUS PREFIX, AND
          // FALSE IN THE DIRECTION THAT COSTS.** `intent exp` fails because it
          // is `explore` AND `export`, and clap reports it as a command that
          // does not exist -- sending the user to look for a verb they have
          // already found. **A gate that cannot say WHICH of two things went
          // wrong eventually says the wrong one**, and here it says the one
          // that starts a search instead of ending it.
          if let Some(refusal) = ambiguous_prefix_refusal(&build(&table), argv) {
            eprintln!("{refusal}");
            return Err(EXIT_ERROR);
          }
          if e.kind() == ErrorKind::UnknownArgument
            && let Some(refusal) = slot_flag_refusal(&table, &root, argv, &e)
          {
            eprintln!("{refusal}");
            return Err(EXIT_ERROR);
          }
          // **A USAGE ERROR IN `critic` EXITS 2** (issue 0328, vc's ruling), as the
          // critic arm documents: a critic that cannot parse its own invocation
          // is the gate's breakage, and the gate fails open on 2. Every other
          // command keeps INV-02's 1.
          eprintln!("error: {}", first_line(&e.render().to_string()));
          if let Some(remedy) = usage_remedy(&e) {
            eprintln!("{remedy}");
          }
          let command = argv.iter().skip(1).find(|a| !a.starts_with('-'));
          if command.map(String::as_str) == Some("critic") {
            return Err(EXIT_UNAVAILABLE);
          }
          Err(EXIT_ERROR)
        }
      }
    }
  }
}

/// The remedy line of a usage error that no arm above words: what the command
/// that refused takes, and the help that explains each part.
///
/// **INV-02 KEPT clap's FIRST LINE AND DROPPED THE FORM WITH THE REST.** clap
/// puts the refusing command's usage on the error (`ContextKind::Usage`) for
/// each kind that names an argument or a command, and the single line said what
/// was wrong and never what was right: `intent ac show` with no ids printed the
/// two names it lacked and nothing to type (issue I6166b34, found in hv's trial
/// of 3.7.0). What the command takes is the usage's first line after the
/// command's own words.
///
/// **THE LINE NAMES NO VERB TO RUN, ONLY ITS HELP.** clap refuses an unbuilt
/// verb's arguments before render can say that the verb is unbuilt, and a
/// remedy that named `intent ext new <NAME>` would send the reader to a verb
/// that is not implemented (`remedies_are_reachable.rs`). Every command's
/// `--help` answers, so the help is the reference.
///
/// `None` for a kind that carries no usage, eg a value that its parser refuses,
/// because that refusal is the parser's own line and names the value.
fn usage_remedy(e: &clap::Error) -> Option<String> {
  use clap::error::{ContextKind, ContextValue};
  let Some(ContextValue::StyledStr(usage)) = e.get(ContextKind::Usage) else {
    return None;
  };
  let usage = usage.to_string();
  let form = usage
    .lines()
    .next()?
    .trim()
    .trim_start_matches("Usage:")
    .trim();
  let words: Vec<&str> = form.split_whitespace().collect();
  let first_argument = words
    .iter()
    .position(|word| word.starts_with(['[', '<', '-']))
    .unwrap_or(words.len());
  let (command, takes) = words.split_at(first_argument);
  if command.is_empty() {
    return None;
  }
  let help = format!("`{} --help`", command.join(" "));
  Some(if takes.is_empty() {
    format!("  remedy: the command takes no argument; {help} explains it")
  } else {
    format!(
      "  remedy: the command takes `{}`; {help} explains each part",
      takes.join(" ")
    )
  })
}

/// A flag refused on a row with a verb slot, named with the command it was
/// given to, as two lines: the refusal and how to see that command's flags
/// (issue 0661).
///
/// **THE REFUSAL MOVED HERE FROM RENDER, AND KEPT ITS WORDS AND ITS EXIT.** A
/// verb's leaf now carries only the flags the table declares for that verb, so
/// clap refuses any other at parse, and clap's own line, `unexpected argument
/// '--x' found`, names neither the verb nor a remedy. Render used to refuse a
/// sibling verb's flag after parsing it, with the words below; with the flag
/// no longer on the leaf, that arm could not fire, and it went.
///
/// `None` sends the error to the generic usage line: a flag refused outside a
/// verb-slot row, or one this walk cannot place.
fn slot_flag_refusal(
  table: &Table,
  root: &Command,
  argv: &[String],
  e: &clap::Error,
) -> Option<String> {
  use clap::error::{ContextKind, ContextValue};
  let Some(ContextValue::String(given)) = e.get(ContextKind::InvalidArg) else {
    return None;
  };
  let flag = given
    .split_once('=')
    .map_or(given.as_str(), |(head, _)| head);
  // The command the flag was given to: every subcommand named before it. A
  // token that names no subcommand here is a positional or a flag's value.
  let mut cmd = root;
  let mut path: Vec<&str> = Vec::new();
  let mut reached = false;
  for token in argv.iter().skip(1) {
    if token == given || token == flag || token.starts_with(&format!("{flag}=")) {
      reached = true;
      break;
    }
    if let Some(sub) = cmd.find_subcommand(token.as_str()) {
      cmd = sub;
      path.push(sub.get_name());
    }
  }
  if !reached {
    return None;
  }
  let (row, verb) = match path.split_last() {
    Some((last, head)) if !head.is_empty() => match dispatch::entry(table, &head.join(" ")) {
      Some(row)
        if row
          .valued_slot()
          .is_some_and(|s| s.values.iter().any(|v| v == last)) =>
      {
        (row, Some(*last))
      }
      _ => (dispatch::entry(table, &path.join(" "))?, None),
    },
    Some(_) => (dispatch::entry(table, &path.join(" "))?, None),
    None => return None,
  };
  let slot = row.valued_slot()?;
  Some(match verb {
    // **THE REMEDY NAMES WHAT THE VERB DOES TAKE, AND WHY IT DOES NOT TAKE THIS
    // ONE WHERE THE TABLE SAYS** (agentic-engineering 0049). A refusal that
    // only points at `--help` leaves the operator to work out the rest.
    Some(verb) => {
      let full = format!("{} {verb}", row.path);
      let why = slot
        .refusal_of(row, verb, flag)
        .map_or(String::new(), |why| format!(": {why}"));
      let takes = match slot.flags_of(verb) {
        [] => "no flag".to_string(),
        flags => flags
          .iter()
          .map(|f| format!("`{f}`"))
          .collect::<Vec<_>>()
          .join(", "),
      };
      format!(
        "error: `{flag}` is not a flag of `{full}`{why}\n  remedy: `{full}` takes {takes}; `intent {full} --help` names the flags it reads"
      )
    }
    None => format!(
      "error: `{flag}` is not a flag of `{}`\n  remedy: a flag goes after the verb that reads it; `intent {} <verb> --help` names that verb's flags",
      row.path, row.path
    ),
  })
}

/// What an unrecognised token was ambiguous BETWEEN, when that is why it failed.
///
/// **PREFIX RESOLUTION AND ITS REFUSAL ARE ONE FEATURE, NOT A FEATURE AND A
/// POLISH** (hv, 2026-08-30). `infer_subcommands` resolves the unique case; this
/// answers the other one, and without it the feature reports its own working
/// boundary as a missing command.
///
/// **IT WALKS THE REAL COMMAND TREE, SO IT CANNOT DISAGREE WITH WHAT CLAP DID.**
/// A second opinion about which prefixes are unique would drift from the parser
/// the moment a verb was added -- and it would drift silently, because both
/// answers are plausible strings.
///
/// **AN EXACT MATCH IS NEVER AMBIGUOUS**, which is not a special case but the
/// rule that makes prefixes safe at all: `intent st` is a command even though
/// `status` would also begin with `st`, and a build that called that ambiguous would
/// retire a verb by adding one beside it.
fn ambiguous_prefix_refusal(root: &clap::Command, argv: &[String]) -> Option<String> {
  let mut cmd = root;
  let mut reached: Vec<String> = Vec::new();

  for token in argv.iter().skip(1) {
    // A flag ends the subcommand path; whatever failed after it is not this.
    if token.starts_with('-') {
      return None;
    }

    if cmd.find_subcommand(token.as_str()).is_some() {
      cmd = cmd.find_subcommand(token.as_str())?;
      reached.push(token.clone());
      continue;
    }

    let mut matching: Vec<&str> = cmd
      .get_subcommands()
      .map(clap::Command::get_name)
      .filter(|name| name.starts_with(token.as_str()))
      .collect();
    matching.sort_unstable();

    return match matching.len() {
      // Not a prefix of anything: clap's `unrecognized subcommand` is the
      // truth, and replacing a true message with a vaguer one is not a fix.
      0 => None,
      // Unique, so clap resolved it and the failure is further along.
      1 => None,
      _ => {
        let path = if reached.is_empty() {
          "intent".to_string()
        } else {
          format!("intent {}", reached.join(" "))
        };
        let shown = matching.join(", ");
        // **THE SHORTEST PREFIX THAT ACTUALLY RESOLVES, COMPUTED RATHER THAN
        // ASSUMED TO BE ONE MORE CHARACTER.** The first version offered
        // `token + 1` and produced `\u{60}exp\u{60} or \u{60}exp\u{60} or \u{60}ext\u{60}` for `intent ex` --
        // a remedy naming a spelling that is STILL ambiguous, twice. **A remedy
        // that does not work is worse than none**: it is confidently wrong at
        // the moment somebody is already stuck, and it reads as the tool
        // disagreeing with itself.
        let longer: Vec<String> = matching
          .iter()
          .map(|name| {
            ((token.len() + 1)..=name.len())
              .filter(|k| name.is_char_boundary(*k))
              .map(|k| &name[..k])
              .find(|prefix| {
                matching
                  .iter()
                  .filter(|other| other.starts_with(prefix))
                  .count()
                  == 1
              })
              .unwrap_or(name)
              .to_string()
          })
          .collect();
        Some(format!(
          "error: `{token}` is ambiguous under `{path}` -- it matches {shown}\n  remedy: type enough to be unique. `{}` are the shortest that resolve.",
          longer.join("` or `")
        ))
      }
    };
  }
  None
}

/// A `title` that is exactly a name the verb's own command group already uses,
/// typed bare, is refused rather than created (issue 0223).
///
/// **`st new help`, `st new start` and `issues add severity` each created a
/// permanent artefact at rc=0**, and this project's register carries seven of
/// them in two episodes. They are machine-paced, so the source is a walker
/// rather than a typist, and a confirmation prompt is no defence against that.
/// **The string is not what is refused.** An issue about the help system may
/// be titled `help`, and `intent st new -- help` still creates it. What is
/// refused is the one shape the walker produces: the whole title, bare, equal
/// to a subcommand name or a long-flag name of that verb's group.
///
/// **THE POPULATION IS READ FROM THE BUILT TREE, NEVER LISTED.** A verb or a
/// flag added to the table joins it by construction, the way
/// `ambiguous_prefix_refusal` stays in step with clap. The verbs it guards are
/// found the same way: whichever leaf declares a `title` positional.
///
/// **`--` IS READ OFF THE ARGV CLAP WAS HANDED, BECAUSE CLAP DOES NOT KEEP IT.**
/// In clap_builder 4.6.6, `Parser::get_matches_with` meets `--`, sets a local
/// flag and `continue`s without advancing `cur_idx`, so `index_of` cannot see
/// it. Its only record is `PendingArg.trailing_idx`, which is `pub(crate)` and
/// never reaches `ArgMatches`. So the matches for `st new help` and
/// `st new -- help` are identical. This is one positional comparison, not a
/// second parser: the door is open only when a literal `--` sits BEFORE the
/// title's last occurrence. A trailing `wp new ST0001 help --` has no `--`
/// ahead of its title, so it refuses like the bare form.
fn title_token_refusal(
  root: &clap::Command,
  matches: &clap::ArgMatches,
  argv: &[String],
) -> Option<String> {
  let mut group = root;
  let mut leaf = root;
  let mut leaf_matches = matches;
  let mut path: Vec<&str> = Vec::new();
  while let Some((name, sub)) = leaf_matches.subcommand() {
    group = leaf;
    leaf = leaf.find_subcommand(name)?;
    path.push(name);
    leaf_matches = sub;
  }
  if !leaf.get_positionals().any(|a| a.get_id() == "title") {
    return None;
  }
  let title = leaf_matches.get_one::<String>("title")?.as_str();

  let used_as = if let Some(sub) = group
    .get_subcommands()
    .find(|s| s.get_name() == title || s.get_all_aliases().any(|a| a == title))
  {
    format!("the `{}` subcommand", sub.get_name())
  } else {
    let flag = std::iter::once(group)
      .chain(group.get_subcommands())
      .flat_map(clap::Command::get_arguments)
      .find(|a| {
        a.get_long() == Some(title)
          || a
            .get_all_aliases()
            .is_some_and(|aliases| aliases.contains(&title))
      })?;
    format!("the `--{}` flag", flag.get_long()?)
  };

  let at = argv.iter().rposition(|a| a == title)?;
  if argv[..at].iter().any(|a| a == "--") {
    return None;
  }

  let group_path = path[..path.len().saturating_sub(1)].join(" ");
  // The operator's own command with the door put in, so it pastes back as
  // written. Anything a shell would split or expand is single-quoted, and a
  // `--` typed after the title is dropped: the door has moved in front of it,
  // and a second `--` would reach the parser as a surplus positional.
  let shell_word = |w: &str| {
    if !w.is_empty()
      && w
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "_-./:=@%+,".contains(c))
    {
      w.to_string()
    } else {
      format!("'{}'", w.replace('\'', r"'\''"))
    }
  };
  let remedy: Vec<String> = std::iter::once("intent".to_string())
    .chain(argv[1..at].iter().map(|w| shell_word(w)))
    .chain(std::iter::once("--".to_string()))
    .chain(
      argv[at..]
        .iter()
        .filter(|w| *w != "--")
        .map(|w| shell_word(w)),
    )
    .collect();
  Some(format!(
    "error: `{title}` is {used_as} of `intent {group_path}`, so it was not taken as a title and nothing was created\n  remedy: to create one titled `{title}`, put `--` before it: `{}`",
    remedy.join(" ")
  ))
}

/// What replaces a retired command, as three distinguishable FACTS rather than
/// as a sentence.
///
/// **`retired_refusal` and `surface retired` both need this and they render it
/// differently -- a refusal speaks a remedy line, a roster prints a column --
/// so the shared thing is the fact and not the prose.** Returning a string here
/// would force one door to parse the other door's wording, which is the
/// divergent-copy shape wearing a helper's clothes.
///
/// The three arms are three different facts and collapsing any two of them is a
/// defect this estate has already shipped once: under `#[serde(default)]` on a
/// bare `String`, `None` and `Some("")` were the same value, and the binary
/// rendered an absent key as the confident negative _there is no v3
/// replacement -- remove it from any script that calls it_. An operator was
/// told to strip a command out of their automation on the strength of a key
/// nobody had written.
pub enum Replacement<'a> {
  /// The row names where the capability went.
  Named(&'a str),
  /// The row declares that nothing replaces this. Only this arm earns the
  /// instruction to delete the call.
  DeclaredNone,
  /// Nobody has written the key. NOT the same as `DeclaredNone`.
  Unrecorded,
}

/// Read a retired row's replacement. See [`Replacement`] for why it is not a
/// string.
pub fn replacement(entry: &Entry) -> Replacement<'_> {
  match entry.target.spelling.as_deref() {
    Some("") => Replacement::DeclaredNone,
    Some(named) => Replacement::Named(named),
    None => Replacement::Unrecorded,
  }
}

/// Every retired row this build does not ALSO ship under the same spelling,
/// with the spellings that are genuinely gone.
///
/// **THIS IS THE ONE DEFINITION OF "retired", AND EVERY DOOR ONTO IT READS
/// THIS FUNCTION.** `retired_refusal` matches an argv against it to answer one
/// caller; an enumeration verb publishes it so a caller can branch on
/// MEMBERSHIP rather than on an exit code, which is what ST0058 AC-00.5 asks
/// for. Two doors are fine. Two answers to "is this retired" are the
/// divergent-copy shape, in the artefact whose whole job is to stop v3
/// re-deriving its own surface description.
///
/// **`table.retired()` ALONE IS NOT THAT ANSWER, AND PUBLISHING IT WOULD BE
/// WORSE THAN PUBLISHING NOTHING.** It selects on `!is_shipped()`, which reads
/// two declared fields and asks nothing about the built surface. A path with
/// TWO rows -- one under `families` dispositioned `retire`, one under
/// `new_surface` -- would be in `populations.shipped` AND
/// `populations.retired`, would satisfy `!is_shipped()` on the first row, and
/// would RUN, as `organize` did until its retired row was removed. A caller
/// branching on the unfiltered list deletes a working verb from their
/// automation, which is the exact harm `retired_refusal`'s own comment
/// records being measured: a shipped verb telling an operator who mistyped a
/// flag that the command does not exist and to remove it from their scripts.
///
/// So the reachability filter is not a refinement of the roster. It is the
/// half that makes the roster true, and it belongs to both doors or to
/// neither.
pub fn retired_and_unreachable(table: &Table) -> Vec<(&Entry, Vec<Vec<&str>>)> {
  let surface = build(table);
  let reachable = |spelling: &[&str]| {
    let mut node = &surface;
    for token in spelling {
      match node.find_subcommand(*token) {
        Some(next) => node = next,
        None => return false,
      }
    }
    true
  };
  table
    .retired()
    .into_iter()
    .filter_map(|e| {
      let gone: Vec<Vec<&str>> = e
        .spellings()
        .into_iter()
        .filter(|spelling| !reachable(spelling))
        .collect();
      (!gone.is_empty()).then_some((e, gone))
    })
    .collect()
}

/// A command this build retired, named as such, or `None`.
///
/// **Consulted only AFTER clap has failed, and that ordering is the safety
/// property.** The shipped surface stays the sole authority on what works: a
/// name clap can parse is dispatched and never reaches here, so this can only
/// ever improve a message that was already a failure. Checking argv first would
/// put a second authority in front of the surface, which is how a live command
/// gets shadowed by a stale row.
///
/// **Nothing from the table's ratification prose is printed.** Those notes cite
/// hv rulings, dates and our own design and criterion ids, and D37 rules that
/// Intent's own ST/WP/AC/D ids never reach a user's output. What is printed is
/// structural -- the name, the fact of retirement, and the replacement where
/// the row carries one -- so the message cannot drift from the table by being
/// paraphrased into the binary.
fn retired_refusal(table: &dispatch::Table, argv: &[String]) -> Option<String> {
  let given: Vec<&str> = argv.iter().skip(1).map(String::as_str).collect();
  // **The spelling the operator TYPED, not the canonical path.** Where a retired
  // row carries an alias, answering it by naming the canonical path asks the
  // operator to reconcile two spellings before they can read the one fact they
  // need.
  // **A NAME THIS BUILD SHIPS IS NEVER ANSWERED AS RETIRED, AND WITHOUT THIS THE
  // DOC COMMENT ABOVE IS ASPIRATIONAL RATHER THAN TRUE.** It says a name clap
  // can parse is dispatched and never reaches here. That holds for a name clap
  // parses SUCCESSFULLY -- and a usage error on a LIVE command lands here too,
  // carrying a name that a retired row may also spell.
  //
  // **MEASURED, ON THE ONE RECLAIMED NAME THE ESTATE HAD:** `intent organize
  // --zzz-not-a-flag` answered _`intent organize` was retired in Intent v3 and
  // is not a command in this build_, remedy _there is no v3 replacement --
  // remove it from any script that calls it_, at exit 2. A shipped, working verb
  // told an operator who mistyped a flag that the command does not exist and to
  // delete it from their automation -- confident, actionable, and wrong in the
  // direction that costs the user working scripts. Exit 2 is also the code the
  // pre-commit gate FAILS OPEN on, so the wrong answer arrives through the gate
  // that is meant to stop wrong answers.
  //
  // **THE SURFACE IS ASKED, NOT THE TABLE, BECAUSE THE SURFACE IS WHAT RAN.**
  // Re-deriving reachability from dispositions would put a second authority in
  // front of the built surface -- the exact failure the doc comment above warns
  // about, rebuilt inside the guard against it. Walking the spelling token by
  // token is what keeps a retired verb under a live family retired: the family is
  // reachable, the verb UNDER it is not, and only the whole path answers.
  let (entry, typed) = retired_and_unreachable(table)
    .into_iter()
    .find_map(|(e, gone)| {
      gone
        .into_iter()
        .find(|spelling| given.starts_with(spelling.as_slice()))
        .map(|spelling| (e, spelling.join(" ")))
    })?;
  // **AN ABSENT FIELD IS REFUSED, NEVER RENDERED, AND THE THREE ARMS ARE THREE
  // DIFFERENT FACTS.** `Some(s)` names where the capability went. `Some("")` is
  // a DECLARED "nothing replaces this", and only that earns the instruction to
  // delete the call. `None` is nobody having written the key -- and rendering
  // it as the middle arm is what this code did until 2026-08-26, telling a
  // migrating operator to strip a command out of their automation on the
  // strength of an omission. **The table's own preamble forbids exactly this:
  // _absence-as-meaning is un-greppable and reads as an oversight_**, already
  // applied once to `flags`. The `None` arm should be unreachable -- a test
  // holds every retired row's key present -- but it says what it knows rather
  // than asserting the stronger claim, because an unreachable arm that lies is
  // still the lie that ships if the table drifts.
  Some(format!(
    "error: `intent {typed}` was retired in Intent v3 and is not a command in this build\n  remedy: {}",
    retired_remedy(entry)
  ))
}

/// What a retired row tells its caller to do instead, in the one wording both
/// doors print: the CLI's refusal above and the MCP server's answer to a
/// retired tool's name ([`retired_tool`]).
pub fn retired_remedy(entry: &Entry) -> String {
  match replacement(entry) {
    Replacement::DeclaredNone => "there is no v3 replacement -- remove it from any script that calls it".to_string(),
    Replacement::Named(named) => format!("use `{named}` instead"),
    Replacement::Unrecorded => "no v3 replacement is recorded for this command -- check the release notes before removing it from a script".to_string(),
  }
}

/// The retired spelling a tool name spells, with the remedy its row names, or
/// `None` (ST0095 WP-10, AC-10.5).
///
/// **THE MCP DOOR'S HALF OF THE CLI'S RETIRED REFUSAL, READ FROM THE SAME
/// ROSTER AND MATCHED THE SAME WAY**: on the spellings that are gone, never on
/// a row's path, so a retired row whose path still runs is never named retired
/// here either. An agent that calls a retired command by its tool name, as
/// `intent_st_renumber` spells `st renumber`, is told where the capability went
/// rather than only that no tool has the name.
pub fn retired_tool(table: &Table, name: &str) -> Option<(String, String)> {
  retired_and_unreachable(table)
    .into_iter()
    .find_map(|(e, gone)| {
      gone
        .into_iter()
        .map(|spelling| spelling.join(" "))
        .find(|spelling| crate::mcp::tool_name(spelling) == name)
        .map(|spelling| (spelling, retired_remedy(e)))
    })
}

/// clap renders a multi-line block; v2 speaks one line. Take the message and
/// drop its `error: ` prefix so ours is not doubled.
///
/// **Some clap errors put the whole message on the first line and some put a
/// HEADER there and the content beneath it**, indented, one item per line:
/// "the following required arguments were not provided:" names nothing at all
/// on its own. Taking line one was correct for every error this binary could
/// produce until `required` reached the parser -- **at which point the one
/// message that most needed to name a flag became the one that named
/// nothing.** A latent hole in a helper, opened by a change three files away,
/// and the output was a complete sentence promising information it had
/// dropped.
///
/// So a header ending in `:` absorbs the indented items that follow it, up to
/// the blank line before clap's usage block, and they join onto the one line v2
/// speaks.
fn first_line(rendered: &str) -> String {
  let mut lines = rendered.lines();
  let head = lines
    .next()
    .unwrap_or("invalid usage")
    .trim_start_matches("error: ")
    .trim()
    .to_string();
  if !head.ends_with(':') {
    return head;
  }
  let items: Vec<&str> = lines
    .take_while(|l| !l.trim().is_empty())
    .map(str::trim)
    .filter(|l| !l.is_empty())
    .collect();
  if items.is_empty() {
    return head;
  }
  format!("{head} {}", items.join(", "))
}

#[cfg(test)]
mod tests {
  use super::*;

  /// **A ROSTER OF RETIRED COMMANDS MUST NOT NAME ONE THAT RUNS, AND
  /// `table.retired()` DOES.** This is the property ST0058 AC-00.5 turns on:
  /// the criterion asks for retirement to be ENUMERABLE so a caller can branch
  /// on membership instead of on an exit code, and a caller branching on the
  /// unfiltered roster would delete a working verb from their automation.
  ///
  /// The case is a retired row whose path a shipped row also spells: it
  /// satisfies `!is_shipped()` and still dispatches. The committed table no
  /// longer holds one, so the subject is SYNTHETIC: a copy of the table with a
  /// retired twin of `st list` added beside the shipped row.
  ///
  /// **BOTH ARMS ARE LOAD-BEARING AND THEY FAIL FOR DIFFERENT REASONS.** The
  /// first says the naive roster really does carry the trap, so this test is
  /// not asserting a hazard that has already been designed away somewhere else.
  /// The second says the filter removes it. Dropping either leaves a test that
  /// passes against a roster with no filter at all.
  #[test]
  fn the_enumerable_roster_excludes_a_retired_name_this_build_reclaimed() {
    let real_retired: Vec<String> = retired_and_unreachable(&dispatch::table())
      .iter()
      .map(|(e, _)| e.path.clone())
      .collect();
    assert!(
      !real_retired.is_empty(),
      "the committed table retires nothing, so the last arm below would measure nothing"
    );
    let table = with_a_retired_twin_of_st_list();

    let naive: Vec<&str> = table.retired().iter().map(|e| e.path.as_str()).collect();
    assert!(
      naive.contains(&"st list"),
      "`table.retired()` does not carry the retired twin, so this test is measuring nothing. \
       naive roster: {naive:?}"
    );

    let enumerable: Vec<&str> = retired_and_unreachable(&table)
      .iter()
      .map(|(e, _)| e.path.as_str())
      .collect();
    assert!(
      !enumerable.contains(&"st list"),
      "`st list` is reachable in the built surface and this roster publishes it as retired. A \
       caller branching on membership would remove a working command from their scripts. \
       enumerable roster: {enumerable:?}"
    );

    // A filter that removed everything would satisfy the arm above and be
    // useless, so the roster must still name the commands that really are gone.
    for path in &real_retired {
      assert!(
        enumerable.contains(&path.as_str()),
        "the enumerable roster dropped `{path}`, which IS retired and unreachable -- the filter \
         is removing more than the reclaimed names. enumerable roster: {enumerable:?}"
      );
    }
  }

  /// The committed table, plus a retired twin of the shipped `st list`: a name
  /// this build reclaimed, which the committed table no longer holds.
  fn with_a_retired_twin_of_st_list() -> dispatch::Table {
    let mut table = dispatch::table();
    let st = table
      .families
      .iter_mut()
      .find(|f| f.name == "st")
      .expect("the table has an `st` family");
    let mut twin = st
      .entries
      .iter()
      .find(|e| e.path == "st list")
      .expect("`st list` is in the table")
      .clone();
    twin.disposition = "retire".to_string();
    twin.target.state = "retire".to_string();
    st.entries.push(twin);
    table
  }

  /// **A USAGE ERROR ON A SHIPPED NAME IS NEVER ANSWERED AS RETIRED**, even
  /// where a retired row spells the same name: `retired_refusal` is reached
  /// after clap fails, and a mistyped flag on a working verb is such a failure.
  /// The control is a retired name that is not shipped, which the same call
  /// does answer, so the `None` is the guard and not a refusal that never fires.
  #[test]
  fn a_shipped_name_with_a_bad_flag_is_not_answered_as_retired() {
    let table = with_a_retired_twin_of_st_list();
    let argv = |words: &[&str]| -> Vec<String> {
      std::iter::once("intent")
        .chain(words.iter().copied())
        .map(str::to_string)
        .collect()
    };
    let (gone, spellings) = retired_and_unreachable(&table)
      .into_iter()
      .next()
      .expect("the committed table retires a name this build does not ship");
    let typed = spellings
      .first()
      .expect("a retired row has a spelling")
      .clone();
    assert!(
      retired_refusal(&table, &argv(&typed)).is_some(),
      "the control: `{}` is retired and unreachable, and is not answered as retired",
      gone.path
    );
    assert_eq!(
      retired_refusal(&table, &argv(&["st", "list", "--zzz-not-a-flag"])),
      None,
      "a usage error on the shipped `st list` was answered as retired, because a retired row \
       also spells it"
    );
  }

  /// **The built surface's subcommand requirement IS the table's declared
  /// arity, for every family, measured rather than reasoned.**
  ///
  /// This rule had three implementations: hardcoded `true` here, `arity == "1"`
  /// in `with_args`, and `Arg::required` on the model -- which also answers
  /// `1..n`, where the other two say "optional". They agreed on every shipped
  /// row because subcommand slots declare only `1` and `0..1`, so the
  /// divergence was latent rather than absent, and a Highlander collapse that
  /// leaves no test behind is one that has to be re-argued the next time
  /// somebody reads the two sites.
  ///
  /// Driven over the whole surface, so a fourth copy added tomorrow is caught
  /// on the family it disagrees about rather than on a reviewer noticing.
  #[test]
  fn the_surfaces_subcommand_requirement_is_the_tables_declared_arity() {
    let table = dispatch::table();
    let surface = build(&table);
    let mut checked = 0;

    for family in &table.families {
      let Some(family_entry) = family.entries.iter().find(|e| e.verb().is_none()) else {
        continue;
      };
      if !family_entry.is_shipped() {
        continue;
      }
      let Some(slot) = family_entry.args.iter().find(|a| a.kind == "subcommand") else {
        continue;
      };
      let Some(cmd) = surface
        .get_subcommands()
        .find(|c| c.get_name() == family.name)
      else {
        continue;
      };

      assert_eq!(
        cmd.is_subcommand_required_set(),
        slot.required(),
        "`{}` declares its verb slot at arity {:?}, so `Arg::required` says {} -- and the built surface says {}. A bare `intent {}` is legal or it is not, and \
         the table is the one that decides",
        family.name,
        slot.arity,
        slot.required(),
        cmd.is_subcommand_required_set(),
        family.name
      );
      checked += 1;
    }

    assert!(
      checked >= 5,
      "only {checked} families were compared, so this passes by finding almost nothing -- the walk has stopped matching the surface it means to measure"
    );
  }

  /// **A LITERAL default reaches the surface; a DESCRIBED one must not.**
  ///
  /// Issue 0039's remaining item, and the reason it stayed open is that
  /// `Arg.default` is three claims wearing one field name. Measured across the
  /// shipped table: two `enum` args carry a value from a closed domain, five
  /// `subcommand` slots carry a default VERB (a dispatch decision -- `intent
  /// todo` runs `todo list`, measured through the binary), and one `string` arg
  /// carries PROSE.
  ///
  /// **The prose case is the one that decides the rule.** `init`'s
  /// `project_name` declares `"the current directory name"`, which is a
  /// description of a computation. Rendered as a clap default it becomes that
  /// sentence, and `intent init` in a fresh directory would create a project
  /// literally named `the current directory name` -- a plausible-looking value
  /// nobody typed, which is this thread's whole subject.
  #[test]
  fn a_literal_default_reaches_the_surface_and_a_described_one_does_not() {
    let table = dispatch::table();
    let surface = build(&table);

    let mut literal = 0;
    let mut described = 0;

    for family in &table.families {
      for entry in family.entries.iter().filter(|e| e.is_shipped()) {
        for arg in &entry.args {
          let Some(declared) = arg.default.as_deref() else {
            continue;
          };
          // `subcommand` slots are not values; their default is honoured by
          // dispatch, which `a_verb_slot_...` and the binary cover.
          if arg.kind == "subcommand" {
            continue;
          }
          let Some(cmd) = locate(&surface, entry) else {
            continue;
          };
          let rendered = cmd
            .get_arguments()
            .find(|a| a.get_id() == arg.name.as_str())
            .and_then(|a| a.get_default_values().first().cloned())
            .map(|v| v.to_string_lossy().into_owned());

          if arg.kind == "enum" {
            assert_eq!(
              rendered.as_deref(),
              Some(declared),
              "`{}` declares `{}` at a default of {declared:?} from a CLOSED domain, and the surface did not carry it. A declared default the surface ignores \
               is a value the renderer has to invent a second time",
              entry.path,
              arg.name
            );
            literal += 1;
          } else {
            assert_eq!(
              rendered, None,
              "`{}` declares `{}` at a default of {declared:?} on an OPEN domain -- that is a description of a computation, not a value. Rendered as a clap \
               default it becomes that sentence, and `intent init` would create a project literally named it",
              entry.path, arg.name
            );
            described += 1;
          }
        }
      }
    }

    assert!(
      literal > 0 && described > 0,
      "the table yielded {literal} literal and {described} described defaults -- this case needs BOTH to be measuring the distinction rather than one side of it"
    );
  }

  /// The command on the built surface an entry belongs to, family or verb.
  fn locate<'a>(surface: &'a clap::Command, entry: &Entry) -> Option<&'a clap::Command> {
    let family = surface
      .get_subcommands()
      .find(|c| c.get_name() == entry.family())?;
    match entry.verb() {
      None => Some(family),
      Some(verb) => family.get_subcommands().find(|c| c.get_name() == verb),
    }
  }

  /// **The case that SEPARATES the three implementations, constructed because
  /// the shipped table cannot reach it.**
  ///
  /// The test above passes on `Arg::required` and on the inline `arity == "1"`
  /// alike, because every subcommand slot in the committed table declares `1`
  /// or `0..1` and the two answers coincide on both. **So the collapse it
  /// documents was, until this, uncovered by anything that could fail** -- and
  /// a Highlander fix whose test cannot tell the old code from the new one is a
  /// claim rather than a guard.
  ///
  /// `1..n` declares a MINIMUM of one, so the slot is required. Under the
  /// inline spelling it reads as optional and the bare command becomes legal.
  /// The table is mutated in memory rather than on disk: this asks what the
  /// spine would DO with such a row, which is a question about the spine.
  #[test]
  fn a_verb_slot_declaring_a_minimum_of_one_is_required() {
    let mut table = dispatch::table();
    let family = table
      .families
      .iter_mut()
      .find(|f| {
        f.entries
          .iter()
          .any(|e| e.verb().is_some() && e.is_shipped())
          && f.entries.iter().any(|e| {
            e.verb().is_none()
              && e
                .args
                .iter()
                .any(|a| a.kind == "subcommand" && a.arity == "0..1")
          })
      })
      .expect("some shipped family declares an OPTIONAL verb slot to flip");
    let name = family.name.clone();
    for entry in family.entries.iter_mut().filter(|e| e.verb().is_none()) {
      for arg in entry.args.iter_mut().filter(|a| a.kind == "subcommand") {
        arg.arity = "1..n".to_string();
      }
    }

    let surface = build(&table);
    let cmd = surface
      .get_subcommands()
      .find(|c| c.get_name() == name)
      .expect("the family is still on the surface");
    assert!(
      cmd.is_subcommand_required_set(),
      "`{name}` declares its verb slot at `1..n` -- a MINIMUM of one -- and the surface made the bare command legal. That is the inline `arity == \"1\"` reading, \
       which this collapse removed: the slot is required and only `Arg::required` says so"
    );
  }

  /// **The SECOND site, and it needed its own case because a mutation escaped.**
  ///
  /// `with_args` builds a slot whose verbs come from a `values` array rather
  /// than from sibling entries -- `claude rules` is the shipped shape. The case
  /// above flips a family with SIBLING verbs, which takes the other branch
  /// entirely, **so reverting this site to the inline
  /// `arity == "1"` passed every test in the crate.**
  ///
  /// One rule with two call sites needs two cases; covering the site that was
  /// easier to reach and calling the rule covered is how the third copy came to
  /// exist in the first place.
  #[test]
  fn a_values_slot_declaring_a_minimum_of_one_is_required() {
    let mut table = dispatch::table();
    let mut flipped = None;
    for entry in table
      .families
      .iter_mut()
      .flat_map(|f| f.entries.iter_mut())
      .chain(table.new_surface.iter_mut())
    {
      if !entry.is_shipped() || entry.verb().is_none() {
        continue;
      }
      let Some(here) = entry
        .verb()
        .map(|v| (entry.family().to_string(), v.to_string()))
      else {
        continue;
      };
      let mut hit = false;
      for arg in entry.args.iter_mut() {
        if arg.kind == "subcommand" && !arg.values.is_empty() && arg.arity == "0..1" {
          arg.arity = "1..n".to_string();
          hit = true;
        }
      }
      if hit {
        flipped = Some(here);
        break;
      }
    }
    let (family, verb) =
      flipped.expect("some shipped verb declares an OPTIONAL values-backed slot");

    let surface = build(&table);
    let cmd = surface
      .get_subcommands()
      .find(|c| c.get_name() == family)
      .and_then(|f| f.get_subcommands().find(|c| c.get_name() == verb).cloned())
      .expect("the verb is still on the surface");
    assert!(
      cmd.is_subcommand_required_set(),
      "`{family} {verb}` declares a values-backed slot at `1..n` and the surface made the bare form legal -- the inline reading, at the site the other case \
       cannot reach"
    );
  }

  /// **No subcommand renders with a blank description** (issue 0332).
  /// `claude skills --help` listed its verbs with empty help, because a
  /// values slot built its leaves with no `.about()`. Walked at every depth,
  /// so a leaf added later without help is named here rather than shipped.
  #[test]
  fn no_shipped_subcommand_renders_a_blank_description() {
    fn walk(cmd: &Command, path: &str, blank: &mut Vec<String>) {
      for sub in cmd.get_subcommands() {
        let here = format!("{path} {}", sub.get_name());
        let about = sub.get_about().map(|a| a.to_string()).unwrap_or_default();
        if about.trim().is_empty() {
          blank.push(here.trim().to_string());
        }
        walk(sub, &here, blank);
      }
    }
    let table = dispatch::table();
    let mut blank = Vec::new();
    walk(&build(&table), "", &mut blank);
    assert!(
      blank.is_empty(),
      "these subcommands render with no description in their parent's --help: {blank:?}"
    );
  }

  #[test]
  fn the_surface_carries_every_shipped_family() {
    let table = dispatch::table();
    let root = build(&table);
    let names: Vec<String> = root
      .get_subcommands()
      .map(|c| c.get_name().to_string())
      .collect();
    for expected in ["st", "wp", "ac", "at", "issues", "todo", "doctor"] {
      assert!(names.contains(&expected.to_string()), "missing {expected}");
    }
    // **DERIVED, NOT NAMED.** A literal family name cannot tell a reclaimed
    // name from a retired command coming back. The property actually wanted is
    // that nothing reaches the surface without a shipped row behind it, which
    // covers every retire at once and needs no edit the next time one is ruled
    // either way.
    let shipped_families: std::collections::BTreeSet<&str> = dispatch::shipped_entries(&table)
      .iter()
      .map(|e| e.family())
      .collect();
    for name in &names {
      assert!(
        shipped_families.contains(name.as_str()),
        "`{name}` reaches the clap surface with no shipped row behind it -- a retired command must not be dispatchable"
      );
    }
  }

  /// **Every slot the table declares mandatory is mandatory ON THE SURFACE.**
  ///
  /// `dispatch::Arg::required()` already had a test; nothing checked that the
  /// spine CALLED it, and it did not -- an inline `arity == "1"` here read
  /// `1..n` as optional, so `intent lang init` with no language parsed cleanly
  /// where v2 refuses it. A correct predicate with a second, wrong copy at the
  /// only call site is indistinguishable from having no predicate at all.
  ///
  /// Driven through `try_get_matches_from` rather than by re-reading the table,
  /// because the question is what the BUILT surface does. Asserting over every
  /// declared row rather than the two measured ones: a fix that repaired
  /// `lang init` by name would pass a two-row test and leave the mechanism.
  #[test]
  fn a_slot_the_table_declares_mandatory_is_refused_when_it_is_absent() {
    let table = dispatch::table();
    let mut checked = 0;
    let mut accepted = Vec::new();

    for family in &table.families {
      for entry in &family.entries {
        if !entry.is_shipped() {
          continue;
        }
        // Only rows whose FIRST positional is mandatory: with a leading
        // optional slot, clap has no missing-argument to report.
        let Some(first) = entry.args.iter().find(|a| a.kind != "subcommand") else {
          continue;
        };
        if !first.required() {
          continue;
        }
        checked += 1;

        let argv: Vec<String> = std::iter::once("intent".to_string())
          .chain(entry.path.split_whitespace().map(str::to_string))
          .collect();
        if build(&table).try_get_matches_from(&argv).is_ok() {
          accepted.push(format!(
            "`{}` declares <{}> at arity {:?} and parsed with it absent",
            entry.path, first.name, first.arity
          ));
        }
      }
    }

    assert!(
      checked > 20,
      "only {checked} rows declared a mandatory first positional -- the walk is broken, and a broken walk passes this test vacuously"
    );
    assert!(
      accepted.is_empty(),
      "the surface accepted an invocation missing an argument the table declares mandatory:\n  {}\n\nThe renderer would be handed an empty value where v2 \
       refuses the invocation outright.",
      accepted.join("\n  ")
    );
  }

  #[test]
  fn a_first_line_keeps_one_error_prefix() {
    assert_eq!(
      first_line("error: unexpected argument '--x'\n\nUsage: intent st list"),
      "unexpected argument '--x'"
    );
  }

  /// **A header that names nothing absorbs the list beneath it.**
  ///
  /// clap puts required-argument errors on two levels: a sentence ending in
  /// `:`, then the arguments, indented, one per line. Taking line one alone
  /// printed "the following required arguments were not provided:" and stopped
  /// -- a complete sentence promising information it had just dropped, on the
  /// one error whose whole job is to name a flag.
  #[test]
  fn a_header_ending_in_a_colon_carries_its_items_onto_the_one_line() {
    assert_eq!(
      first_line(
        "error: the following required arguments were not provided:\n  --evidence <ref>\n\nUsage: intent ac satisfy --evidence <ref> <STID> <ACID>\n"
      ),
      "the following required arguments were not provided: --evidence <ref>"
    );
    assert_eq!(
      first_line("error: two are missing:\n  --a <x>\n  --b <y>\n\nUsage: ...\n"),
      "two are missing: --a <x>, --b <y>",
      "several items join rather than the first one winning"
    );
    // The usage block is NOT part of the message, and a header with nothing
    // under it stays exactly as it was rather than swallowing what follows.
    assert_eq!(
      first_line("error: something ended in a colon:\n\nUsage: intent st list"),
      "something ended in a colon:"
    );
  }

  /// **THE `...` CASE IS GONE FROM THIS TEST BECAUSE IT IS GONE FROM THE
  /// NOTATION.** `placeholder` used to return `(name, repeated)` and the
  /// `repeated` half was a SECOND carrier of a fact `arity` already held; vc
  /// ruled derive over test, so the register carries no ellipsis, this returns
  /// only the name, and `guide.rs` emits the ellipsis from `arity`. Asserting
  /// the old split here would keep the parser alive for a notation nothing
  /// writes.
  #[test]
  fn a_declared_placeholder_is_stripped_to_its_name() {
    assert_eq!(placeholder("<text>"), "text");
    assert_eq!(placeholder("[dir]"), "dir");
    // No delimiters: the alternation IS the name, and clap wraps it once.
    assert_eq!(placeholder("open|closed|all"), "open|closed|all");
  }

  /// **THE HALF THAT MAKES THE DERIVATION A GUARANTEE RATHER THAN A HABIT.**
  /// Removing the ellipsis from three rows removes today's duplicate; nothing
  /// stops a fourth row being written with one tomorrow, and `placeholder`
  /// would then hand clap `<path> ...` WHOLE as a value name -- the
  /// `--files <<path> ...>` double-bracket rendering, back again, because the
  /// strip only recognises a delimiter pair at the two ends.
  ///
  /// Driven over the SHIPPED table rather than a fixture, and named rather than
  /// counted, so the row that reintroduces it says which one it is.
  #[test]
  fn no_flag_authors_an_ellipsis_the_arity_already_states() {
    let table = dispatch::table();
    let offenders: Vec<String> = dispatch::shipped_entries(&table)
      .into_iter()
      .flat_map(|e| e.flags.iter().map(move |f| (e, f)))
      .filter(|(_, f)| {
        f.value
          .as_deref()
          .is_some_and(|v| v.trim_end().ends_with("..."))
      })
      .map(|(e, f)| format!("{} {}", e.path, f.spellings.join(",")))
      .collect();
    assert!(
      offenders.is_empty(),
      "`...` in a flag's `value` is a second home for what `arity` states -- declare `arity: \"1..n\"` and let the renderers emit the ellipsis. These rows author it: {offenders:?}"
    );
  }
}
