//! **Every place the SHIPPED CANON invokes `intent`, declared with what it does
//! on a non-zero code.**
//!
//! Issue 0044's third proposed fix, and issues 0038, 0042, 0043 and 0045 are
//! the argument for it: **each was diagnosed against whichever consumer
//! happened to be in view.** The count of consumers was revised upward four
//! times -- one, then four, then "at least six", then eleven -- and every
//! revision was somebody noticing another one by hand. vc's words: *the twelfth
//! will be written by someone who has not read this table.*
//!
//! So the table is not prose. **A file in the shipped canon that names `intent`
//! must be classified here, and one that is not reds this test** -- which is
//! the only mechanism that reaches a consumer nobody has thought of yet.
//!
//! **Scope is the SHIPPED CANON, and that is a boundary rather than a
//! shortcut.** `lib/templates/` is what every consumer project receives, so a
//! wrong assumption here is replicated across the fleet. `bin/.devbin/` has
//! three more callers (vc enumerated them in 0045) and is dc's lane; a guard
//! that reds a peer's work without their agreement is a lane violation wearing
//! diligence, so that half is offered rather than imposed.
//!
//! **Markdown is excluded BY CONSTRUCTION, not by taste.** Documentation names
//! commands constantly -- 93 of the 99 matches across the canon are prose in
//! `.md` -- and none of it reads an exit code. A roster covering them would
//! fire on every documentation edit, and a check that fires on a routine state
//! is the one people learn to ignore.
//!
//! **The residual is stated rather than hidden**: the key is (file, command
//! family), so a SECOND invocation of an already-declared family in an
//! already-declared file is not caught. A new file is, and a new family in an
//! existing file is. That is a much smaller hole than the one it replaces, and
//! closing it would mean asserting a count -- which churns on every message
//! reworded near a call.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use testkit::workspace_root;

/// What a consumer does when `intent` answers non-zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Policy {
  /// It runs `intent` and acts on the result.
  Invokes(&'static str),
  /// The name appears in a message, never as a command. Classified rather than
  /// filtered: "is this line prose" has no mechanical answer, and a heuristic
  /// that gets it mostly right is how a check earns its reputation for noise.
  Names(&'static str),
}

/// THE ROSTER. One row per (shipped canon file, `intent` family).
const CONSUMERS: &[(&str, &str, Policy)] = &[
  (
    ".claude/settings.json",
    "claude",
    Policy::Invokes(
      "TWO hooks. `SessionStart` -> session-context: non-zero is advisory, the session opens and the \
       context silently does not arrive. `UserPromptSubmit` -> require-in-session: **2 BLOCKS THE PROMPT**, \
       and the block cannot be cleared from inside the session. Both measured against Claude Code 2.1.233. \
       This is issue 0043, and what makes it safe is structural: `claude hook` DELEGATES to the script, so \
       every 2 a hook consumer sees is the script's own.",
    ),
  ),
  (
    "hooks/pre-commit.sh",
    "critic",
    Policy::Invokes(
      "The gate loop. 0 = clean, **1 = findings, BLOCKS THE COMMIT**, **3 = a rule the project armed \
       could not be enforced here, BLOCKS THE COMMIT**, and any other code fails open, loudly, because \
       the gate does not know what it means. \
       Issue 0038 is this row: every v3 failure took 1, so an unimplemented command read as findings that \
       did not exist. Issue 0045 is this row too, from the other side -- anything answering 1 for a \
       PROJECT-STATE reason blocks every commit, which is why `critic` must not be built on `Facade::open`. \
       Before the loop, `intent critic --languages` names the languages that have a headless code critic. \
       When it answers non-zero or names no language, the set stays empty and every served language goes \
       to the critic as before, so this read never blocks a commit (issue Ic5f63aa).",
    ),
  ),
  (
    "hooks/pre-commit.sh",
    "doctor",
    Policy::Invokes(
      "The estate-health arm (issue 0308). 0 = nothing blocking, **1 = a blocking class has findings and \
       the commit is REFUSED**, **4 = doctor could NOT JUDGE this estate** and the gate fails OPEN -- no \
       project, a config that will not parse, or a project that has not migrated. Anything else non-zero also \
       fails open, which is how a binary without the verb (clap's 2) is covered. 4 and not 2 because ST0058 \
       AC-00.5 records 2 as already carrying four meanings and one consumer enumerates the unbuilt population \
       by *refuses at 2*. Refusing on any of these would refuse every commit in every estate in that state, \
       which is issue 0043 again. **The gate reads the CODE and never doctor's prose**: `doctor` owns the split \
       between blocking and advisory classes and carries it in the code, and the release preflight reads the \
       same code, so two consumers agree by construction rather than by being kept in step. Issue 0045 is \
       this row too, from the direction that bit: a class that fires for a PROJECT-STATE reason rather than \
       a defect blocks every commit in every estate in that state.",
    ),
  ),
  (
    "hooks/pre-commit.sh",
    "info",
    Policy::Invokes(
      "**IT PARSES DISPLAY TEXT, WHICH IS WHY THIS ROW EXISTS.** It `sed`s `INTENT_HOME:` out of stdout and \
       builds the whiteboard guards' paths from the result. Issue 0042: with the value empty both guards \
       silently stopped enforcing, at ANY exit code -- so no choice of constant could have fixed it. \
       **What `intent info` owes it, and the only thing this side may assert: the `INTENT_HOME:` line is \
       printed even when the command FAILS, and the exit code is non-zero exactly when the install did not \
       resolve.** Stated as our guarantee rather than as a description of the hook's branching, because the \
       earlier wording described that branching and dc's own correct fix falsified the sentence within a day \
       -- and nothing here was watching it. A row describing a consumer's internals is a claim this file \
       cannot check; a row describing what we PROMISE is one `info_exit_code.rs` already does.",
    ),
  ),
  (
    "hooks/post-pull.sh",
    "sync",
    Policy::Invokes(
      "post-merge, post-checkout and post-rewrite run `intent sync --apply` after git has already moved the \
       tree, so **the hook ALWAYS EXITS 0**: a non-zero exit cannot undo a pull and only prints a failure \
       over one that succeeded. What it owes instead is that a failure is never silent. The verb runs \
       `doctor` last and exits with its verdict, so a non-zero code WITH a `doctor:` line is findings in an \
       estate the pass did bring up to date, and the hook prints that line and `intent doctor`; a non-zero \
       code WITHOUT one is the verb not running, and it prints ONE stderr line saying the store was NOT \
       brought up to date, with the code, the first line of the answer and the command to run by hand, as \
       it does for a missing `intent` on PATH. Whatever the code, it prints the `ok: took` line when the \
       store changed and the `left:` line when steps need a person, and nothing otherwise.",
    ),
  ),
  (
    "hooks/post-pull.sh",
    "doctor",
    Policy::Names(
      "the hook's line after a red verdict tells the person to run `intent doctor`; the hook never runs it",
    ),
  ),
  (
    ".claude/scripts/post-tool-symbol-context.sh",
    "search",
    Policy::Invokes(
      "`|| true` plus `2>/dev/null` on `intent search --context <name> --json`, and here the discard is the \
       CONTRACT rather than a hedge (AC-24.4). This is a PostToolUse hook: the grep it follows has already \
       answered, so the only thing a non-zero `intent` can cost is this hook's addition. **An empty or \
       unreadable answer therefore appends NOTHING and exits 0**, which is the same outcome the freshness \
       rule produces for a stale index -- one silence, reached two ways, and neither of them blocks. Unlike \
       `post-tool-advisory.sh` above, it has no clean-versus-findings distinction to read from a status, so \
       the discard costs it nothing. What it owes \
       in exchange is that `intent search` prints its envelope on stdout and its diagnoses elsewhere, so a \
       discarded stderr never removes part of the answer.",
    ),
  ),
  (
    ".claude/scripts/pre-tool-index-first.sh",
    "search",
    Policy::Invokes(
      "`|| true` plus `2>/dev/null` on `intent search --kind def <name> --json`, and the discard is the \
       contract (ST4ef9a52 WP 9f8c7406). This is a PreToolUse hook. Without `INTENT_INDEX_FIRST=refuse` it \
       prints no `permissionDecision`, so the grep runs whatever the hook prints, and the only thing a \
       non-zero `intent` can cost is this hook's one line. With it, a trial that ships off (hv decision \
       179), the hook denies only on a full answer for each name, so a non-zero `intent` never blocks a \
       search. **An empty or unreadable answer adds NOTHING and exits 0**, as an answer with no definition, \
       or one that the index cannot give for the searched paths, does. The line also names `intent search` \
       as a command for the Claude to run; the hook runs this call and the reader's gate in \
       `search-request.bash`, and no other. What `intent search` owes it is that it prints its envelope on \
       stdout and its diagnoses elsewhere, so a discarded stderr never removes part of the answer.",
    ),
  ),
  (
    ".claude/scripts/search-request.bash",
    "search",
    Policy::Invokes(
      "`|| true` plus `2>/dev/null` on `intent search --context <name> --path <glob> --limit 1 --json`, in \
       `search_reach_names`, the reader's decline 3 (I2f02b16). Both index hooks source the reader and call \
       it before their own question. **An empty or unreadable answer reads as no symbol of the name in the \
       files that the search reads**, so the hook adds nothing and exits 0, the same outcome as the hook's \
       own discard. It never blocks. What `intent search` owes it is that it prints its envelope on stdout \
       and its diagnoses elsewhere.",
    ),
  ),
  (
    ".claude/scripts/post-tool-advisory.sh",
    "critic",
    Policy::Invokes(
      "the status decides whether the hook SPEAKS and never whether the tool call proceeds: 0 is a clean \
       run and adds nothing (issue 0578 -- the census made every clean run non-empty, so an empty-output \
       test never fired), 1 and 3 pass the critic's text on as `additionalContext`, and 2 prints nothing on \
       stdout and adds nothing. An EXIT trap ends every path at 0, so no code can block. stderr is \
       discarded. Opt-in: it is wired into neither shipped `settings.json`.",
    ),
  ),
  (
    ".claude/scripts/post-tool-advisory.sh",
    "lang",
    Policy::Invokes(
      "`intent lang of <file>` names the critic to run, and its stdout is all the hook reads: the \
       language, or nothing when the extension maps to none. An empty answer for any reason, a non-zero \
       code included since stderr is discarded, runs no critic and adds nothing, and the EXIT trap ends \
       every path at 0, so no code can block the tool call.",
    ),
  ),
  (
    "hooks/pre-commit.sh",
    "gate",
    Policy::Names("the gate's own messages name themselves `intent gate:` / `intent critic gate:`"),
  ),
  (
    "hooks/canon-ignore-guard.sh",
    "gate",
    Policy::Names(
      "it INVOKES no `intent` at all -- every question it asks goes to `git check-ignore`, because the \
       subject is what git DOES with an ignore rule and `intent` has no opinion on that. The only \
       appearance is its own `intent gate:` message prefix on the inherited-breakage report, matching \
       the pre-commit gate it runs under. Its OWN exit codes are 0 clean/not-applicable/inherited-only \
       and 1 this commit adds a rule reaching `intent/.canon/`, or a step the check needs failed (a git \
       read, a command that reads git's answer, or the scratch tree of the staged ignore rules), so a \
       step that could not run blocks the commit and never reads as clean. **WIRED 2026-08-20** -- it is dispatched \
       from the delegated roster in `pre-commit-guards.sh`, and its 1 blocks the commit. The clause here \
       used to read `nothing consults this guard, unwired pending the roster generalisation`, which was \
       true for the day it was written and silently false afterwards.",
    ),
  ),
  (
    "hooks/pre-commit-guards.sh",
    "gate",
    Policy::Names(
      "THE ROSTER. This row is its `intent gate:` prefix on the one-guard-missing report; the one \
       `intent` it RUNS is `intent guards`, declared in its own row and found on the PATH \
       `pre-commit.sh` resolved before reaching it, so the gate and the guards are read by one binary. \
       It locates Intent's own guards as its siblings and `bash`es them. Exit codes are its own: 0 \
       clean or nothing applicable, 1 at least one guard refused, which `pre-commit.sh` turns into a \
       blocked commit. **It is READ LIVE out of `INTENT_HOME` and never copied into a project**, which \
       is the whole reason it is a separate file -- a roster a consumer holds a frozen copy of cannot \
       be updated by shipping canon, and for six days it was not.",
    ),
  ),
  (
    "hooks/pre-commit-guards.sh",
    "guards",
    Policy::Invokes(
      "the project's declared guards, one line each on stdout: 0 runs them, and a guard's own refusal \
       blocks the commit. 4, could not judge, means the config cannot be read at all (no file, not \
       JSON, or no `intent_version`), so the guards are NOT run, the commit is not refused on them and \
       the gate says so, failing open as it does on `intent doctor`'s 4. Any other code REFUSES the \
       commit, the binary's own stderr naming the declaration it refused.",
    ),
  ),
  (
    "hooks/pre-commit-guards.sh",
    "--version",
    Policy::Invokes(
      "inside the could-not-judge and refused lines only, to name the binary that answered `intent \
       guards`: its code is never read, and a binary that does not answer is named as not answering \
       rather than leaving the parenthesis empty.",
    ),
  ),
  (
    "hooks/pre-commit-guards.sh",
    "doctor",
    Policy::Names(
      "one `echo` under the not-judged report, pointing at `intent doctor`, which answers 4 on the same \
       unreadable config and names its cause. Never invoked here: `pre-commit.sh` runs doctor itself, \
       and a second run would be a second verdict on one tree.",
    ),
  ),
  (
    "hooks/pre-commit.sh",
    "claude",
    Policy::Names(
      "one `echo` in the no-guard-runner branch telling the operator to update their install and re-run \
       `intent claude upgrade --apply`. It NEVER invokes it -- a gate that ran the installer would be \
       rewriting the tree it is gating. Declared because the remedy it names is all-or-nothing: on a \
       self-hosted v3 tree that same command also regenerates AGENTS.md from 3.0.0 DOWN to 2.19.0, so \
       the advice is correct for a consumer and is not correct here.",
    ),
  ),
  (
    "hooks/pre-commit.sh",
    "init",
    Policy::Names(
      "one `echo` in the zero-scope branch, naming `intent init` as the origin of a `languages: []` \
       array so a reader knows the empty scope is the DEFAULT rather than a decision anyone made \
       (issue 0242). It is never invoked -- a gate that ran `init` would be creating the project it is \
       gating.",
    ),
  ),
  (
    "hooks/pre-commit.sh",
    "lang",
    Policy::Invokes(
      "`intent lang declared` is the gate's read of the project's languages: 0 prints one per line and \
       each gets its critic, nothing for `languages: []`, which the zero-scope note names. 4, could not \
       judge (no config file, not JSON, or no `intent_version`), runs no critic and the scope note says \
       why, failing open as the gate does on `intent doctor`'s 4. Any other code REFUSES the commit, the \
       binary's own stderr naming the cause. The zero-scope branch's `echo` also offers `intent lang \
       init <lang>`, which is never invoked: declaring a language is the operator's decision about what \
       the project IS.",
    ),
  ),
  (
    "hooks/pre-commit.sh",
    "--version",
    Policy::Invokes(
      "inside the could-not-judge note and the refusal message of `intent lang declared` only, to name \
       the binary that answered: its code is never read, and a binary that does not answer is named as \
       not answering rather than leaving the parenthesis empty.",
    ),
  ),
  (
    "hooks/pre-commit-shim.sh",
    "shim",
    Policy::Names(
      "IT INVOKES NO `intent` AT ALL, and cannot: it is the file that runs BEFORE anything has \
       resolved the install root, so its whole job is reading one line out of `$XDG_DATA_HOME/intent/home` and \
       `exec bash`ing the gate body it names. Asking the binary would be a fallback chain, which is \
       the class the shim exists to remove rather than relocate. The only appearance is its own \
       `pre-commit (intent shim)` self-label on the three refusal messages -- and it is the LABEL that \
       this scan matches, not a call. Its own exit codes are its own: 1 for each of the three refusals \
       (pointer absent-or-empty, pointer resolving to a non-install, a real install with no gate), and \
       otherwise it does not have one -- `exec` replaces the process, so the gate's status IS the \
       hook's with nothing in between to reinterpret it. That is deliberate and it is why this row is \
       `Names` rather than `Invokes` despite being the entrance to the whole gate.",
    ),
  ),
  (
    "hooks/pre-commit-shim.sh",
    "bootstrap",
    Policy::Names(
      "**THE REMEDY ON THE FIRST OF THE THREE REFUSALS, AND IT IS NAMED PRECISELY BECAUSE IT CANNOT BE \
       CALLED.** With `$XDG_DATA_HOME/intent/home` absent or empty the shim says to run `intent bootstrap` and \
       re-commit: that pointer is written by `install::publish_home` and by nothing else, so its absence \
       means this machine has never run bootstrap rather than that Intent is missing -- and the message \
       used to leave the operator to guess which. **Invoking it here is not an option that was passed \
       over.** The shim has no resolved install root to find a binary in, and that is the very condition \
       it is reporting; reaching for PATH instead would be the fallback chain the row above says the \
       shim exists to remove rather than relocate. So no call is made and there is no exit code to have \
       a policy about. The same sentence reaches the other audience as the generated formula's caveat, \
       which a fresh keg gets BEFORE a commit is attempted; this one arrives after one has been.",
    ),
  ),
  (
    ".claude/scripts/require-in-session.sh",
    "claude",
    Policy::Names(
      "**THE INSTALL VERB IN THE FAIL-OPEN NOTICE, NAMED BECAUSE THE GATE MUST NOT RUN IT.** Where the skill \
       that releases the gate is absent, the gate passes the prompt and prints one JSON notice naming \
       `intent claude skills install in-session`. Installing from inside a hook would write the user's \
       skills directory on a prompt they typed for something else, and the hook's exit code is the \
       prompt's verdict, so a failed install could only be swallowed or turned into a block. So no call \
       is made and there is no exit code to have a policy about.",
    ),
  ),
  (
    ".claude/scripts/require-in-session.sh",
    "estate",
    Policy::Invokes(
      "`intent estate slots pending`, the gate's second duty (ST0086 AC-04.4), on its two pass paths \
       only: a slash command and the sentinel present. Its stdout is the waiting slot asks of the \
       session that holds control of the host, which Claude Code adds to the prompt, and nothing in any \
       other session. ITS CODE IS NEVER READ AND ITS STDERR IS DROPPED: the verb exits 0 on every path \
       it has, an `intent` on PATH older than the verb refuses it on stderr, and on exit 0 a hook's \
       stderr reaches nobody, so no answer of it can block a prompt. It is never run on a block, nor \
       beside the fail-open notice, whose stdout is one JSON object.",
    ),
  ),
  (
    ".claude/scripts/require-in-session.sh",
    "lang",
    Policy::Invokes(
      "`intent lang declared`, the gate's third duty (issue 0676), on the sentinel-present pass path \
       only, and only when the sentinel carries the header `/in-session`'s releaser writes. Its lines \
       are compared with the languages the sentinel records, and a difference prints one notice naming \
       both and `/in-session`. A NON-ZERO CODE MEANS NO COMPARISON: an `intent` that cannot read the \
       project's declaration has no answer to hold the record against, so the gate prints nothing for \
       it and passes the prompt, and its stderr is dropped. A difference never blocks either: the \
       session has already run `/in-session`, and the notice says what clears it.",
    ),
  ),
  (
    ".claude/scripts/session-context.sh",
    "claude",
    Policy::Names(
      "**THE SAME INSTALL VERB, SAID AT SESSION START.** Where the releaser is absent the context's `Next:` \
       line says the gate is off and names `intent claude skills install in-session`, so the user reads \
       it before the first prompt rather than after. It is advice in the injected context, never a \
       command: a SessionStart hook that wrote under `~/.claude` would do it in every session of every \
       project, unasked.",
    ),
  ),
];

/// The shipped canon: what a consumer project receives.
fn canon_root() -> PathBuf {
  workspace_root()
    .parent()
    .and_then(Path::parent)
    .expect("the rust workspace sits two levels under the Intent install")
    .join(intentsvcs::install::MARKER)
}

/// Every (canon-relative path, `intent` family) an EXECUTABLE canon file names.
///
/// Full-line shell comments are skipped: they are documentation that happens to
/// live in a script, and the classification above already carries what the
/// comments say.
fn found() -> BTreeSet<(String, String)> {
  let root = canon_root();
  let mut out = BTreeSet::new();
  let mut stack = vec![root.clone()];
  while let Some(dir) = stack.pop() {
    let Ok(entries) = std::fs::read_dir(&dir) else {
      continue;
    };
    for entry in entries.flatten() {
      let path = entry.path();
      if path.is_dir() {
        stack.push(path);
        continue;
      }
      // `.bash` is a library that a hook sources (`search-request.bash`), and
      // it runs `intent` as the hook does, so it is read with the hooks.
      let executable = matches!(
        path.extension().and_then(|e| e.to_str()),
        Some("sh" | "bash" | "json" | "yml")
      );
      if !executable {
        continue;
      }
      let Ok(text) = std::fs::read_to_string(&path) else {
        continue;
      };
      let rel = path
        .strip_prefix(&root)
        .expect("under the canon root")
        .display()
        .to_string();
      for line in text.lines() {
        if line.trim_start().starts_with('#') {
          continue;
        }
        for (i, _) in line.match_indices("intent ") {
          // `bin/intent ...` and `.../intent ...` are a different binary being
          // invoked by path, which is a caller of v2 rather than a consumer of
          // these codes.
          if line[..i].ends_with('/') {
            continue;
          }
          let rest = &line[i + "intent ".len()..];
          let family: String = rest
            .chars()
            .take_while(|c| c.is_ascii_lowercase() || *c == '-')
            .collect();
          if family.is_empty() {
            continue;
          }
          out.insert((rel.clone(), family));
        }
      }
    }
  }
  out
}

/// **The fixture proves itself.** A scan that found nothing would agree with
/// every assertion below and would look exactly like a clean estate.
#[test]
fn the_scan_reaches_the_shipped_canon() {
  let found = found();
  assert!(
    found.len() >= 4,
    "the canon scan found {} (file, command) pairs under {}. Every assertion here iterates that set, so a scan reaching nothing passes silently -- which is the \
     shape of the problem this file exists for",
    found.len(),
    canon_root().display()
  );
}

/// **A canon file that names `intent` and is not on the roster REDS.**
///
/// This is the whole point: the twelfth consumer is written by someone who has
/// not read the table, and nothing except a check can put the table in front of
/// them at the moment they write it.
#[test]
fn every_shipped_consumer_is_declared() {
  let declared: BTreeSet<(String, String)> = CONSUMERS
    .iter()
    .map(|(f, c, _)| (f.to_string(), c.to_string()))
    .collect();

  let found = found();
  let undeclared: Vec<&(String, String)> =
    found.iter().filter(|k| !declared.contains(*k)).collect();

  assert!(
    undeclared.is_empty(),
    "these shipped-canon files invoke or name `intent` and are not declared in CONSUMERS:\n  {}\n\n**Declare it, with what it does when `intent` answers \
     non-zero.** Four issues -- 0038, 0042, 0043, 0045 -- were each diagnosed against whichever consumer happened to be in view, and the count of consumers was \
     revised upward four times by people noticing them one at a time. If it only NAMES the command in a message, say so with `Policy::Names` -- that is a \
     one-line declaration and it is what stops the next reader wondering.",
    undeclared
      .iter()
      .map(|(f, c)| format!("{f}  ->  intent {c}"))
      .collect::<Vec<_>>()
      .join("\n  ")
  );
}

/// **The mirror: a roster row for something that is no longer there.**
///
/// A stale declaration is worse than a missing one, because it reads as
/// coverage.
#[test]
fn no_roster_row_describes_a_consumer_that_is_gone() {
  let found = found();
  let stale: Vec<String> = CONSUMERS
    .iter()
    .map(|(f, c, _)| (f.to_string(), c.to_string()))
    .filter(|k| !found.contains(k))
    .map(|(f, c)| format!("{f}  ->  intent {c}"))
    .collect();

  assert!(
    stale.is_empty(),
    "these roster rows describe a consumer the shipped canon no longer has:\n  {}\n\nRemove the row. A table that lists consumers which do not exist is one \
     nobody trusts the rest of",
    stale.join("\n  ")
  );
}

/// **Every declaration says something.** A roster whose reasons are empty is a
/// list of filenames, and the reason is the entire value here -- the exit code
/// is a property of the CALLER's contract, so the contract is what has to be
/// written down.
#[test]
fn every_declaration_states_what_a_non_zero_code_does() {
  for (file, cmd, policy) in CONSUMERS {
    let text = match policy {
      Policy::Invokes(t) | Policy::Names(t) => t,
    };
    assert!(
      text.len() > 40,
      "`{file} -> intent {cmd}` is declared with {text:?}, which does not say what happens on a non-zero code. The filename was never the hard part"
    );
  }
}
