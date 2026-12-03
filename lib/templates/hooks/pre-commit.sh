#!/usr/bin/env bash
#
# pre-commit.sh -- Intent critic gate
#
# Purpose:
#   Run the guard roster (`pre-commit-guards.sh`), then
#   `intent critic <lang> --staged --severity-min <sev>` for each language
#   declared in `intent/.config/config.json`, then `intent doctor`. Block the
#   commit when a guard refuses, on findings at or above the configured
#   severity threshold, on a critic refusal (exit 3), or when doctor exits 1;
#   fail open when the critic or doctor answers a code the gate does not
#   recognise (its own breakage); and refuse when the `intent` CLI cannot be
#   run in an Intent project.
#
# Install:
#   Not copied into a project. `intent claude upgrade --apply` writes the
#   shim `pre-commit-shim.sh` to `pre-commit.intent` in the git hooks
#   directory and inserts a chain block that runs it into that directory's
#   `pre-commit`, creating the hook if absent and editing only the block if
#   present. The shim reads the install root from `~/.local/share/intent/home` and execs
#   this file from `<root>/lib/templates/hooks/`.
#
# Configuration:
#   Reads severity threshold from `.intent_critic.yml` at the project
#   root. Default: warning (block on CRITICAL + WARNING).
#   Reads `gate.on_no_guards` from `intent/.config/config.json`: "warn", the
#   default, lets a commit through when no guard ran; "refuse", or any other
#   value, blocks it.
#
# Opt-out:
#   `git commit --no-verify` bypasses the hook. Use sparingly.
#
# Exit codes:
#   0  the commit proceeds
#   1  the commit is blocked: a guard refused, no guard ran and the project
#      sets `gate.on_no_guards` to a value other than "warn", the `intent` CLI is not runnable
#      in an Intent project, a critic found issues at or above the threshold or
#      refused (its exit 3), or `intent doctor` exited 1
#   the hook exits nothing else

# Don't set -e: we need exit codes to propagate through variables.
set -u

# ---- Discover project root ----

if ! command -v git >/dev/null 2>&1; then
  echo "intent critic gate: git not on PATH; skipping." >&2
  exit 0
fi

PROJECT_ROOT="$(git rev-parse --show-toplevel 2>/dev/null)"
if [ -z "$PROJECT_ROOT" ]; then
  echo "intent critic gate: not inside a git worktree; skipping." >&2
  exit 0
fi
cd "$PROJECT_ROOT" || exit 0

# MOVED ABOVE BOTH FAIL-OPEN EXITS, 2026-08-17, because it was BELOW them and
# the comment below has always said otherwise. The exits between were: no
# `intent` on PATH, and no `intent/.config/config.json`. Either one returned 0
# and NO whiteboard guard ran, with nothing printed to say so -- an exit written
# when there was one arm is a claim that the run is over.
#
# The population is not exotic: the whiteboard is opt-in by DIRECTORY PRESENCE,
# so a board in a repo that has not been `intent init`-ed is a state the design
# permits, and every one of them was silently unguarded (cc's framing).
#
# Both cases now reach this block's OWN fail-open branch, which is loud and
# already existed. No new machinery -- the ordering was the whole defect.
# ---- Repo guards (delegated: this file names NO guard and holds NO roster) ----
#
# THE ROSTER IS NOT HERE, AND THAT IS THE POINT. This file is no longer copied
# into a project: the carrier `.git/hooks/pre-commit.intent` is the shim
# (`pre-commit-shim.sh`), which execs this file live from the install root. The
# roster is read live from the install `intent info` names (INTENT_HOME, below)
# -- the running binary's own, which can differ from the root the shim exec'd
# this file from (`intent info` marks that on its `Gate root:` line) -- in
# `pre-commit-guards.sh`. Anything a consumer holds a frozen copy of cannot be
# updated by shipping canon, so the roster must not be something they hold.
#
# It used to be, and the comment here claimed otherwise in those words --
# "this is also what makes a new guard propagate without touching a consumer's
# .git/hooks/". The guard BODIES propagated; the array naming them did not.
# Measured on this repository 2026-08-20: the installed hook ran a fraction of
# the guards canon rostered, and some had never run here at all. The full account,
# and the roster, are in `pre-commit-guards.sh`.
#
# NO APPLICABILITY PRE-FILTER HERE, DELIBERATELY, AND IT COSTS ONE `intent info`
# ON EVERY COMMIT IN EVERY PROJECT. The previous version tested
# the roster's `applies-when` paths first so a project owing nothing paid
# nothing -- which requires knowing the roster, which is the thing that must not
# live in a copied file. A cheap stand-in (`[ -e intent ]`) would be a second,
# weaker copy of the roster's own applicability rule, and the next guard whose
# subject sits outside `intent/` would be silently excluded by a file that never
# mentions it. That is the defect being fixed, one line lower. The runner
# answers applicability, per guard, and exits 0 in silence when nothing applies.
#
# Resolution is a RUNTIME question, answered the way it was already answered for
# the Claude Code hooks: ask the CLI where it lives rather than substituting an
# absolute path at install time. `sed` rather than `awk $2` so a home directory
# containing spaces still resolves.
#
# Captured WITHOUT a pipe before `$?` is read: `x="$(cmd | sed)"; rc=$?` gives
# sed's status, and that mistake has cost this estate wrong diagnoses.
wb_info_out="$(intent info 2>&1)"; wb_info_rc=$?
# Trailing whitespace is stripped as well as leading, and that is vc's measured
# hardening rather than a defensive reflex: the line is COLUMN-PADDED ON THE
# LEFT today (`  INTENT_HOME:     /path`) with no padding on the right, so a
# renderer that ever pads the other side would hand `-d` a path with trailing
# spaces and turn a working resolver into a loud false block. One token closes
# it. Written as a single addressed block rather than two `p` expressions,
# which would print the line twice, and without GNU's `T`, which BSD sed lacks.
INTENT_HOME_RESOLVED="$(printf '%s\n' "$wb_info_out" | sed -n '/^ *INTENT_HOME:/ { s/^ *INTENT_HOME: *//; s/ *$//; p; }' | head -1)"

# THE ABSENCES, KEPT APART. A defect once collapsed absences 1 and 3 into one
# `else`: when the RESOLVER fails every guard is missing at once, so the loop
# printed one benign-looking "not found" per guard and enforced nothing -- mild
# warnings read as small holes when the truth was that the gate was not
# running. Delegating the roster adds absence 2, and the same discipline applies.
#
#   1. resolver did not answer   ALL guards missing   the tool that finds them is broken
#   2. runner not in the install ALL guards missing   the install predates this mechanism
#   3. one guard file missing    ONE hole             reported by the runner itself
#
# 1 and 2 are both total, and they are still named separately because the
# remedies share nothing: 1 is `intent info` misbehaving (a shadowed binary, a
# binary outside its own tree), 2 is an install that needs updating.
#
# THE SIGNAL WAS ALREADY IN HAND AND WENT UNUSED. This tested EMPTINESS alone,
# which was the true signature of an unresolvable install on the day it was
# written: `intent info` was unimplemented, printed no INTENT_HOME line at all,
# and the `sed` above yielded nothing. It now prints `INTENT_HOME: <not set>`
# -- v2 always rendered that token and v3 reproduces it deliberately (`render.rs`
# `info`) so this parse never comes back empty -- which is better for a
# human and NON-EMPTY, so the branch below became unreachable in exactly the
# condition it exists for. Measured on a brew-shaped install (a binary sitting
# outside its own tree): exit 1, resolution `<not set>`, and the loop then hunted
# for guards under `<not set>/lib/templates/hooks/` and reported small holes.
# Neither change was wrong and nothing connected them, because the coupling is a
# `sed` over display text and is written down nowhere but here.
#
# So gate on `! -d`: it answered, and the answer is not a place. That subsumes
# the old emptiness test (an empty string is not a directory), it catches
# `<not set>` WITHOUT naming it, and it is exactly the property the dispatch
# below needs to hold. Matching the literal token would rebuild the identical
# coupling one token over, and the next rendering change would break it again
# in the same silence.
#
# `wb_info_rc` REPORTS AND DOES NOT GATE, WHICH IS A DELIBERATE DEPARTURE from
# the shape agreed with vc ("branch on rc as well as emptiness"), recorded here
# rather than resolved quietly. Gating on rc makes the guards conditional on an
# exit code whose meanings are still being settled -- a measurement showed
# that `Facade::open` gates EVERY command and the migration refusal returns 1.
# The day `info` inherits that, rc is non-zero in every unmigrated project (ie
# every consumer, the moment before it upgrades) while INTENT_HOME resolves
# perfectly, and gating would silently stop the guards estate-wide -- the exact
# class this branch exists to prevent, delivered by the fix for it. An
# unreachable branch under-enforces once; a gate keyed to a moving code
# under-enforces everywhere. So: if the runner can be located, it RUNS, and a
# failing resolver is said out loud instead of being acted on.
# A SELF-HOSTED INTENT CHECKOUT RESOLVES ITS GUARDS FROM ITSELF. THIS IS THE
# ONE EXCEPTION TO THE LIVE-ROSTER RULE ABOVE, AND THE RULE ITSELF IS UNCHANGED.
#
# Reading the roster live out of `INTENT_HOME` is deliberate and stays: it is
# how a guard added to canon reaches every consumer with no reinstall. It is
# correct for every project that USES Intent. It is wrong for a project that IS
# Intent, because there `INTENT_HOME` can name a DIFFERENT checkout, so the
# repo's commits are guarded by another tree's copy of its own files.
#
# THE PREDICATE IS "IS AN INTENT SOURCE TREE", NOT "IS THIS ONE REPO", AND THE
# TWO COME APART ON ANY MACHINE HOLDING MORE THAN ONE (cc, 2026-08-21).
# Measured with both `Intent` and `Intentv2` present: the marker fires in BOTH,
# which is correct -- each should read its own guards. In `Intentv2` it changes
# nothing, because `INTENT_HOME` already names that tree, so the old and new
# resolutions agree there. DO NOT narrow this to single out one checkout: the
# general predicate is the right one, and the narrow one would be wrong in the
# next clone of either tree.
#
# MEASURED 2026-08-21 at c8555d4e. With the v2 CLI split out to
# `~/Devel/prj/Intentv2`, `intent info` in the Intent source tree resolves to
# that frozen checkout. All the guard files were byte-identical that day, so
# nothing was broken -- and that is exactly the shape of the frozen-roster
# failure already on this estate's record, where an installed hook ran a
# fraction of the roster and nothing said so. The drift arms on the first change to
# `lib/templates/hooks/`; `pre-commit-guards.sh` IS the roster file, so a
# roster admission is the likeliest trigger.
#
# TWO CHEAPER ANSWERS WERE DECLINED BY NAME (hv, 2026-08-21). A `.envrc`,
# because git hooks do not reliably inherit direnv -- green where you look and
# absent where it matters. And refreshing the frozen copy by hand, because an
# advisory that requires remembering is not a control.
#
# THE MARKER IS THE RUNNER ITSELF PLUS `VERSION`. A repository carrying
# `lib/templates/hooks/pre-commit-guards.sh` in Intent's own source layout IS
# an Intent source tree, and `VERSION` beside it makes an accidental collision
# negligible. Deliberately NOT `bin/intent`: the v2 shell has since been pruned
# from this tree (`d5998ac37`), which is exactly how a marker on it would have
# failed silently -- the class this whole block exists to remove.
_repo_root="$(git rev-parse --show-toplevel 2>/dev/null || true)"
GUARD_HOME="$INTENT_HOME_RESOLVED"
GUARD_HOME_IS_SELF=""
if [ -n "$_repo_root" ] \
  && [ -f "$_repo_root/lib/templates/hooks/pre-commit-guards.sh" ] \
  && [ -f "$_repo_root/VERSION" ]; then
  GUARD_HOME="$_repo_root"
  GUARD_HOME_IS_SELF="yes"
fi
GUARD_RUNNER="${GUARD_HOME}/lib/templates/hooks/pre-commit-guards.sh"

# WHAT A PROJECT CHOOSES WHEN NO GUARD RAN.
# `gate.on_no_guards` in `intent/.config/config.json` is "warn", the default
# and the behaviour before the key, or "refuse". Absences 1 and 2 below each
# print what they print, then ask this.
#
# **READ WITHOUT THE BINARY AND WITHOUT jq.** Absence 1 is the binary not
# answering, so a read through it fails in the one case the key is for. The
# languages read left jq because a machine without jq disarmed every critic.
# So this is text: whitespace is taken out first, so a key written across
# lines reads the same. Every Intent version since 3.0 reads a config that
# carries the key, because `Config` keeps the keys it does not model (hv
# decision 107: this hook runs with brew's binary). The hook runs at the git
# toplevel, where config.json marks the project.
#
# **ONLY "warn", OR NO KEY, LETS THE COMMIT THROUGH** (vc, 2026-12-01). The key
# is read only on the day no guard runs, so a mistyped "refuse" that read as
# "warn" would give the project the warn it set the key to avoid, and say
# nothing. Any other value refuses and names the value read.
#
# The value as written, JSON quotes and all, or nothing when there is no key.
on_no_guards_value() {
  [ -f intent/.config/config.json ] || return 0
  tr -d ' \t\r\n' <intent/.config/config.json \
    | sed -n 's/.*"gate":{[^}]*"on_no_guards":\([^,}]*\).*/\1/p' | head -1
}

# The one refusal the two absences share, unless the project lets them warn.
refuse_on_no_guards() {
  local value
  value="$(on_no_guards_value)"
  case "$value" in
    '' | '"warn"') return 0 ;;
  esac
  echo "intent gate: commit refused -- intent/.config/config.json sets gate.on_no_guards to ${value}, and only \"warn\", or no key, lets a commit through when no guard ran." >&2
  echo "  remedy: fix the cause named above so the guards run, or set gate.on_no_guards to \"warn\" to let such a commit through with the warning." >&2
  echo "  to bypass this one commit (eg the commit of an upgrade): git commit --no-verify" >&2
  exit 1
}

# THE THREE ABSENCE BRANCHES BELOW NOW TEST `GUARD_HOME`, NOT
# `INTENT_HOME_RESOLVED`, AND THAT IS LOAD-BEARING RATHER THAN TIDY. Absence 1
# blames the resolver by name. If the self-hosted branch won, the resolver is
# irrelevant to this commit, so keying the test to `INTENT_HOME_RESOLVED` would
# send an operator at `intent info` over a gate that never consulted it -- a
# true statement about the wrong component, which is the failure this file
# spends absences 1 and 2 keeping apart.
if [ ! -d "$GUARD_HOME" ]; then
  # ABSENCE 1. TOTAL non-enforcement, reported once and as itself. Nothing is
  # wrong with the guards and there is nothing to install -- the tool that
  # locates them did not answer, so fixing any one guard would change nothing.
  echo "intent gate: NO guard ran for this commit -- not one is missing, ALL are." >&2
  # The resolved value is QUOTED BACK rather than described, because the two
  # ways this fails look nothing alike to an operator and only one of them is
  # obviously wrong: an empty resolution reads as "the tool said nothing",
  # while `<not set>` reads as a legitimate answer until you notice it is not
  # a path. Naming it is what makes the second case self-evident.
  echo "  no usable INTENT_HOME (\`intent info\` exit ${wb_info_rc}, resolved to '${INTENT_HOME_RESOLVED}'), so the guard runner could not be located." >&2
  # NO LIST OF SKIPPED GUARDS, AND THE ABSENCE IS THE HONEST ANSWER. This used
  # to name the applicable ones, from the copied roster -- so a consumer whose
  # hook was stale was handed a STALE list of what had been skipped, omitting
  # precisely the guards added since they last installed. We cannot reach the
  # install, so we do not know its roster, and saying so beats reciting an old
  # one with no marking that it is old.
  echo "  which guards were owed is unknown -- the roster lives in the install this could not find." >&2
  echo "  the guards are fine; the tool that finds them is what did not answer." >&2
  echo "  check \`intent info\` -- a binary running outside its own install tree, or a v3 binary shadowing a v2 install on PATH, are the known causes." >&2
  # Deliberately fail-open, and this is a considered call rather than an
  # oversight. A gate that blocks every commit the moment `intent` is shadowed
  # is a tool that refuses everything, rebuilt on the git side, and that is a hard publication hold
  # precisely because a tool that refuses everything is worse than one that
  # says so. A guard that must be bypassed is a guard nobody keeps.
  #
  # A PROJECT MAY CHOOSE THE OTHER WAY: its config refuses.
  refuse_on_no_guards
elif [ ! -f "$GUARD_RUNNER" ]; then
  # ABSENCE 2. Also total, and deliberately NOT worded like absence 1: the
  # resolver worked and named a real directory, so telling the operator to go
  # and check `intent info` would send them at the one component that is fine.
  echo "intent gate: NO guard ran for this commit -- this install has no guard runner." >&2
  echo "  looked in: ${GUARD_RUNNER}" >&2
  if [ -n "$GUARD_HOME_IS_SELF" ]; then
    # The self-hosted branch cannot reach here by the marker test -- it REQUIRES
    # the runner to exist. So this is a race (the file removed between the test
    # and now) and must not be worded as a stale install, which is the one
    # remedy that would be wrong.
    echo "  this repository IS an Intent source tree, so the guards were taken from it and not from INTENT_HOME." >&2
    echo "  the runner was present when resolved and is gone now -- check for a concurrent write, not a stale install." >&2
  else
    echo "  INTENT_HOME resolved cleanly to '${INTENT_HOME_RESOLVED}', so the resolver is not the problem;" >&2
    echo "  that install predates the delegated roster. Update it, then re-run \`intent claude upgrade --apply\`." >&2
  fi
  # Fail-open, for absence 1's reason. An operator mid-upgrade must not be
  # unable to commit the upgrade. A project that chose to refuse commits the
  # upgrade with `--no-verify`, which the refusal names.
  refuse_on_no_guards
else
  # rc REPORTS, IT DOES NOT GATE -- and it is reported HERE rather than above
  # the branch, for two reasons vc priced before I did. The total-failure blocks
  # already name the code in their own messages, so saying it twice is how a
  # block starts getting skimmed. And this is the only place the code is
  # genuinely ANOMALOUS: the resolution worked, the guards are about to run,
  # and the tool still said it failed. That is the earliest signal this
  # coupling is breaking again, and it is the whole reason the code is read.
  #
  # Priced knowingly: the day `info` inherits the migration refusal's non-zero
  # code, this prints on every commit in every unmigrated project until it
  # upgrades. That is a line of noise where gating would have been silent
  # non-enforcement, which is the right direction -- but a line a reader cannot
  # act on is how a gate's output stops being read, so it says outright that
  # the guards ran and that nothing is owed.
  if [ "$wb_info_rc" -ne 0 ]; then
    echo "intent gate: \`intent info\` exited ${wb_info_rc}, but the guard runner WAS located and is running -- nothing to do here." >&2
  fi
  # WHICH TREE THE GUARDS CAME FROM, SAID OUT LOUD, AND ONLY WHEN IT IS NOT THE
  # DEFAULT. hv's constraint on this mechanism was that a wrong answer must be
  # LOUD, and the wrong answer here is a repo running another checkout's copy of
  # its own guards. One line names the tree, so the answer is checkable at the
  # point of use instead of reconstructible afterwards.
  #
  # SILENT IN THE ORDINARY CASE, DELIBERATELY. For every project that USES
  # Intent this branch never fires, and a line on every commit in every project
  # restating the expected outcome is how a gate's output stops being read --
  # measured on this estate the same day this was written, where a screenful of
  # entirely correct `ok:` lines masked guards that were not present at all.
  if [ -n "$GUARD_HOME_IS_SELF" ]; then
    echo "intent gate: guards read from THIS repository (${GUARD_HOME}/lib/templates/hooks), not from INTENT_HOME." >&2
  fi
  bash "$GUARD_RUNNER" || exit 1
fi

# ---- Not an Intent project: skip. THIS TEST COMES FIRST, AND THE ORDER IS
# ---- THE WHOLE FIX ----
#
# The hook may have been copied by hand into a non-Intent repo, where
# `intent critic` would exit non-zero with "not in an Intent project" and block
# the commit for the wrong reason. We already cd'd to the git toplevel, and
# every later read (languages, .intent_critic.yml) is relative to it, so the
# gate's definition of "Intent project" is config.json at the git toplevel.
#
# **THIS IS THE PRECISE TEST, WHICH IS WHY THE CLI CHECK BELOW NO LONGER NEEDS
# TO BE FAIL-OPEN.** The CLI check used to sit here and skip on a missing
# `intent`, justified as "do not block work in a non-Intent repo" -- a
# population this test already covers exactly. One test was standing in for the
# other, and the substitute was the one that could not tell the two apart.
if [ ! -f "intent/.config/config.json" ]; then
  echo "intent critic gate: not inside an Intent project (intent/.config/config.json absent); skipping." >&2
  exit 0
fi

# ---- An Intent project whose CLI is missing FAILS. It does not skip ----
#
# **A GATE THAT CANNOT RUN, IN A PROJECT THAT DECLARED IT, IS A FAILURE AND
# NEVER A SKIP.** Reaching this line means config.json is present, so this IS an
# Intent project and the gate was asked for; a missing CLI is then a broken
# installation, not a repo the gate does not apply to.
#
# **MEASURED BEFORE THE CHANGE (vc, 2026-08-27): every estate carrying this
# hook IS an Intent project, so the fail-open protected nobody** -- and it cost
# ungated commits across several estates inside a few minutes, some of them
# the committing node's own. A skip is indistinguishable from a pass to
# everything downstream, which is why the cost went unnoticed while the log
# looked healthy.
#
# **AND THIS FILE ALREADY DIAGNOSED THE CLASS ONE BLOCK UP.** The 2026-08-17
# comment recording the whiteboard guard's move ABOVE both fail-open exits says
# it exactly: *an exit written when there was one arm is a claim that the run is
# over.* Both exits below it were written when the critic gate was the only arm
# after them. The diagnosis was right and stopped at the arm that prompted it.
#
# The asymmetry -- skip where the tool does not apply, fail where it applies and
# cannot run -- is devbin-vc's, already implemented in `check format`.
# **RESOLVED, THEN TESTED FOR EXECUTABILITY -- because `command -v` does not do
# the second thing.** This condition used to be `! command -v intent`, and that
# is states C and E short: a plain non-executable file (C) and a
# link to a non-executable target (E) are both FOUND by `command -v`, sailed
# past this arm, and died at the invocation site as exit 126 -- where the gate
# reported the language UNENFORCED and let the commit through.
#
# **hv RULING 4 (2026-08-27): A GATE THAT CANNOT LOCATE WHAT IT NEEDS REFUSES,
# IT DOES NOT SKIP.** This arm ALREADY refused for A, B and D; C and E fell
# through on an accident of what `command -v` tests, not on a policy anyone
# chose. Closing it makes states A to E agree rather than adding a new
# severity: the gate is not becoming stricter, it is becoming consistent.
#
# **AND THIS IS NOT THE REFUSE-EVERYTHING GATE REBUILT ON THE GIT SIDE.** That objection applies
# to blocking when the tool RAN and answered; it does not apply here, because
# the tool did not run at all and this arm has blocked for states A, B and D
# since it was written. The fail-open below (exit 2 and any other unrecognised
# code -- the critic's own breakage) is untouched and remains a ruling.
_cv="$(command -v intent 2>/dev/null || true)"
if [ -z "$_cv" ] || [ ! -x "$_cv" ] || [ -d "$_cv" ]; then
  # ---- WHICH ABSENCE? `command -v` COLLAPSES STATES A, B AND D INTO ONE EMPTY ANSWER ----
  #
  # **THE REMEDY WAS WRONG FOR MOST OPERATORS WHO WOULD EVER SEE IT** (ic,
  # measured live 2026-08-27): during a release build the CLI goes ABSENT rather
  # than merely changing, so every node in the fleet hit this arm at once -- and
  # the message told them to INSTALL INTENT, which races a build already in
  # flight. `~/.local/bin/intent` is a symlink into the release tree here, so the
  # window is real and estate-wide, not hypothetical.
  #
  # **THE EMPTY-ANSWER STATES ARE A, B AND D, AND THE LIST WAS LONGER UNTIL A
  # TEST DROVE IT.** ic and I both recorded more empty-answer states than there
  # are, and I wrote a branch for each on that basis. Measured under bash on
  # every planted state:
  #
  #   A  nothing on PATH by that name      rc=1 EMPTY   reaches here
  #   B  link, target does not resolve     rc=1 EMPTY   reaches here
  #   D  a DIRECTORY of that name          rc=1 EMPTY   reaches here
  #   C  plain file, not +x                rc=0 FOUND   NEVER reaches here
  #   E  link, target resolves, not +x     rc=0 FOUND   NEVER reaches here
  #
  # **`command -v` DOES NOT TEST EXECUTABILITY**, which is why the condition
  # above resolves the path and asks `-x` itself. C and E USED TO sail through
  # here and die at the invocation site as exit 126, reported as UNENFORCED and
  # not blocking. They now arrive, so every state is handled in one place
  # and the `rc` column above describes `command -v` alone rather than this
  # arm's reach.
  #
  # **THE BRANCHES I ORIGINALLY WROTE FOR C AND E WERE UNREACHABLE** -- dead
  # code reading as coverage, in the very file that exists to stop that. They
  # were removed when the table was driven, and what follows is a single branch
  # written against a state that now actually arrives, which is a different
  # thing from restoring them.
  #
  # The discriminators are `-L` (is the PATH name a link at all) and `-e` (does
  # what it names resolve); `-e` is FALSE for a dangling symlink, which is why
  # `-L` is asked first. `-d` is asked because a directory is SEARCHABLE, so it
  # passes an executable test and would otherwise fall into the residue branch
  # while the answer was one test away.
  #
  # **AND ONE STATE CANNOT REACH ANY OF THIS: a binary that is executable and
  # TRUNCATED.** It satisfies `command -v`, so the gate never arrives -- it fails
  # when something runs it. Named rather than checked: a check that appeared to
  # cover it would be a claim this gate cannot make from the filesystem alone.
  # **WHAT `command -v` RESOLVED BEATS A PATH WALK, WHEN THERE IS ONE.** For C
  # and E the shell has already told us the exact file it would have run; re-
  # deriving it by walking PATH could name a DIFFERENT entry and give the
  # operator the wrong file to fix.
  _cand="$_cv"
  _ifs_saved="$IFS"
  IFS=':'
  if [ -z "$_cand" ]; then
    for _dir in $PATH; do
      [ -n "$_dir" ] || _dir="."
      if [ -L "$_dir/intent" ] || [ -e "$_dir/intent" ]; then
        _cand="$_dir/intent"
        break
      fi
    done
  fi
  IFS="$_ifs_saved"

  echo "intent critic gate: 'intent' CLI is not runnable, and this IS an Intent project." >&2
  echo "  refusing rather than skipping: a declared gate that cannot run is a failure." >&2
  if [ -z "$_cand" ]; then
    echo "  state: no PATH entry named 'intent' exists at all." >&2
    echo "  remedy: install Intent, or add its bin/ to PATH, then re-commit." >&2
  elif [ -L "$_cand" ] && [ ! -e "$_cand" ]; then
    echo "  state: $_cand is a link whose target does not resolve." >&2
    echo "         it points at $(readlink "$_cand" 2>/dev/null || echo '<unreadable>')" >&2
    echo "         a build has removed the artefact. DO NOT reinstall -- that races it." >&2
    echo "  remedy: wait for the build to finish, then re-commit." >&2
  elif [ -d "$_cand" ]; then
    echo "  state: $_cand is a DIRECTORY, not a program." >&2
    echo "         a directory is searchable, so it passes an executable test and" >&2
    echo "         still cannot be run. Something on PATH shadows the real CLI." >&2
    echo "  remedy: rename it, or reorder PATH so Intent's bin/ comes first." >&2
  elif [ ! -x "$_cand" ]; then
    # **C AND E, THE STATES THAT USED TO BE A FAIL-OPEN.** A single branch
    # rather than one each, and that is deliberate: C (a plain file without +x)
    # and E (a link to
    # a target without +x) differ in how the operator got here and not at all in
    # what they must do, and `chmod +x` is the remedy for both. The earlier
    # attempt at this gave them a branch each and neither could ever run.
    #
    # **THE HISTORY IS IN THIS COMMENT AND NOT ON THE OPERATOR'S TERMINAL.** A
    # draft of this branch printed "this used to reach the critic and fail as
    # exit 126 -- reported as UNENFORCED"; true, and none of the reader's
    # business, because our own backlog is not output. The draft also defeated
    # the test asserting the old wording was gone, because the message
    # contained the word the assertion was looking for.
    echo "  state: $_cand exists but is not executable." >&2
    if [ -L "$_cand" ]; then
      echo "         it is a link to $(readlink "$_cand" 2>/dev/null || echo '<unreadable>')," >&2
      echo "         and it is the TARGET that lacks the executable bit." >&2
    fi
    echo "  remedy: chmod +x the file above, or reorder PATH so Intent's bin/ comes first." >&2
  else
    # **RESIDUE, AND IT IS A NAMING RATHER THAN A GUARD.** A, B and D are each
    # driven by a test. Nothing reaches here that anyone has constructed: an
    # entry present, executable, not a directory, and still not found. It says
    # so plainly instead of guessing, because a confident wrong remedy costs
    # more than an admitted gap -- and a non-executable file is NOT this case,
    # it is C or E, which now have the branch directly above.
    echo "  state: $_cand looks executable, so the lookup failed for a reason this" >&2
    echo "         gate cannot name from the filesystem -- report it rather than" >&2
    echo "         working around it." >&2
    echo "  remedy: run 'command -v intent; type intent' by hand and read the answer." >&2
  fi
  echo "  to bypass this one commit (use sparingly): git commit --no-verify" >&2
  exit 1
fi

# ---- Read declared languages from project config ----
#
# v2.11.0+: languages-in-use is an explicit `languages` array in
# intent/.config/config.json. The hook reads the field and
# dispatches one critic per language. Empty array means no language critics
# run (only the agnostic checklist applies upstream of this hook).

# **TWO ROUTES REACHED AN EMPTY `LANGS` HERE, AND BOTH USED TO BE SILENT**
# `jq` was not installed, or the array was empty. Each left the
# dispatch loop unentered, `UNENFORCED` empty, and the digest below suppressed
# -- so the gate ran no critic and said nothing about it, which is
# indistinguishable from a gate that enforced everything. The jq route went
# with the jq read; the empty array is the one route left, and it
# is named below.
#
# **A THIRD ROUTE, AN ABSENT `config.json`, CANNOT ARRIVE HERE.**
# Driven 2026-09-05: the project test at the top of this file `exit 0`s on that
# case with its own message, well before this block. A branch for it here would
# be unreachable code READING as coverage, which is the defect this fix is
# about, one level down. The first build of this fix had exactly that branch;
# it is removed rather than left in as defence.
#
# **THE LANGUAGES ARE THE BINARY'S, READ THROUGH `intent lang declared`.**
# This read was a jq program of its own beside the binary's
# `Config.languages`, and a machine without jq disarmed every language critic
# on every project. The verb reads the field the binary parses, from any
# directory in the project, and prints one language per line.
#
# **A REFUSAL REFUSES THE COMMIT**, as a refusal from
# `intent guards` does: a gate that cannot say which languages it enforces has
# not enforced them. The binary's own stderr is what names the cause and its
# remedy, and it reaches the terminal unchanged because only stdout is
# captured; the gate adds one line naming the binary that refused.
#
# **AND 4 IS NOT A REFUSAL**, as with `intent doctor`'s own 4: the
# binary answers 4, could not judge, when it cannot read the project's config
# at all, so there is no declaration to refuse. No language critic runs, the
# scope line below says why, and `intent doctor`, which answers 4 on the same
# config, names the cause.
#
# **AN EMPTY DECLARATION IS NOT A REFUSAL.** `languages: []` prints nothing at
# 0, and the scope note below says so, because a reader told only that the
# scope was empty could not tell it from a gate that read nothing.
LANGS=()
SCOPE_NOTE=""
langs_rc=0
langs_declared="$(intent lang declared)" || langs_rc=$?
case "$langs_rc" in
  0) ;;
  4)
    langs_declared=""
    SCOPE_NOTE="\`intent lang declared\` could not judge this project ($(intent --version 2>/dev/null || echo "\`intent --version\` did not answer")): intent/.config/config.json cannot be read, so its languages are unknown, and \`intent doctor\` names the cause"
    ;;
  *)
    echo "intent critic gate: \`intent lang declared\` refused, so this project's languages are unknown -- this commit is REFUSED ($(intent --version 2>/dev/null || echo "\`intent --version\` did not answer"))." >&2
    echo "  remedy: the binary's message above names what to fix; then commit again." >&2
    echo "  to bypass this one commit (use sparingly): git commit --no-verify" >&2
    exit 1
    ;;
esac
while IFS= read -r lang; do
  [ -n "$lang" ] && LANGS+=("$lang")
done <<<"$langs_declared"
if [ "${#LANGS[@]}" -eq 0 ] && [ -z "$SCOPE_NOTE" ]; then
  SCOPE_NOTE="intent/.config/config.json declares no languages -- \`languages: []\` is what \`intent init\` leaves behind, so this is the default rather than a decision anyone made"
fi

# ---- Load severity threshold from .intent_critic.yml ----

SEVERITY="warning"
if [ -f ".intent_critic.yml" ]; then
  config_sev="$(awk '
    /^severity_min:[[:space:]]*/ {
      v = $0
      sub("^severity_min:[[:space:]]*", "", v)
      gsub("[[:space:]\"'\'']", "", v)
      sub("#.*$", "", v)
      print v
      exit
    }
  ' .intent_critic.yml 2>/dev/null)"
  # `show_all: true` is shorthand for `severity_min: style`, and an explicit
  # `severity_min` wins over it.
  if [ -z "$config_sev" ] && grep -Eq '^show_all:[[:space:]]*true([[:space:]]|#|$)' .intent_critic.yml 2>/dev/null; then
    config_sev="style"
  fi
  case "$config_sev" in
    critical|warning|recommendation|style) SEVERITY="$config_sev" ;;
  esac
fi

# ---- Run critic per language ----
#
# **THE CODES BELOW ARE `intent critic`'s, AND THIS LEGEND WAS WRONG IN BOTH
# DIRECTIONS UNTIL 2026-08-20** -- it omitted 3 entirely and called 2 an
# invocation error, which is a CAUSE rather than a code. Driven, not read:
#
#   0 = clean
#   1 = findings at or above threshold          (BLOCKS)
#   3 = REFUSED -- a rule this project armed could not be enforced here (BLOCKS)
#   * = anything else. The gate does NOT know what it means. Fails open, LOUDLY.
#
# **`2` IS DELIBERATELY NOT LISTED, AND THAT IS THE FIX RATHER THAN AN OMISSION.**
# v2 uses 2 for a usage error; v3's `critic` uses it for a usage error or a run
# that loaded no rules (`critic.rs` `exit_code`), and a v3 verb that is declared
# but unbuilt also answers 2. One code, several meanings across v2 and v3 -- so
# a legend that named 2 would be false of whichever meaning it was not
# describing. The gate treats every
# unrecognised code identically and says so, which is the only claim it is
# entitled to make.

AGGREGATE=0
# Languages whose critic did not run. Collected rather than counted so the
# digest below can NAME them -- see the summary block after the loop.
UNENFORCED=()
# Declared languages that this build has no rule pack for.
# The gate does not call the critic for them: there is nothing to enforce,
# so a skip is the correct result and not the gate's own breakage.
NOPACK=()
# Declared languages whose critic gave an answer (0, 1 or 3) with a rule armed.
CHECKED=()
# Declared languages whose critic exited 0 with no rule armed: every rule of the
# pack is declared unanswerable, a rule lost its declaration or its proxy, or the
# project disabled the last armed rule. Nothing of them was checked, so the gate
# does not count them as enforced.
UNARMED=()
# The languages this build can serve, from `intent lang list`, so the gate
# keeps no language list of its own. When the binary does not answer, the
# set stays empty and every declared language goes to the critic, as before.
SERVED=" "
served_out="$(intent lang list 2>/dev/null)" && while IFS= read -r served_line; do
  case "$served_line" in
    "  "[a-z]*) SERVED="${SERVED}${served_line#  } " ;;
  esac
done <<<"$served_out"
# Declared languages that have no headless code critic: a prose discipline
# (author, content) that a critic subagent reviews on demand. The gate does not
# dispatch them and does not count them as enforced, because no check of them
# runs here: `intent critic <lang> --staged` is a no-op for them, and its
# exit 0 would read as an enforced language.
ONDEMAND=()
# The languages that have a headless code critic, from `intent critic
# --languages`, so the gate keeps no language list of its own. When the binary
# does not answer, the set stays empty and every served language goes to the
# critic, as before.
CRITICS=" "
critics_out="$(intent critic --languages 2>/dev/null)" && while IFS= read -r critic_line; do
  case "$critic_line" in
    [a-z]*) CRITICS="${CRITICS}${critic_line} " ;;
  esac
done <<<"$critics_out"
# Rules the PROJECT disabled in `.intent_critic.yml`, summed across languages
# (ruled by hv 2026-09-22). A COUNT and not the ids, matching what
# the critic itself prints: the ids are in the project's own committed file and
# the JSON carries them, so a second copy here would be a second home.
DISABLED_RULES=0
# Length-guard the loop. Under `set -u` (set above), expanding "${LANGS[@]}"
# on an empty array errors as "unbound variable" on some bash versions
# (notably the CI macOS runner). v2.11.0 introduced the empty-array path
# (config languages: [] = no critic runs); the explicit length check makes
# the iteration safe across bash versions.
if [ "${#LANGS[@]}" -gt 0 ]; then
  for lang in "${LANGS[@]}"; do
    # `intent critic` owns the code-vs-prose classification (its single
    # registry), and `--languages` is its answer, so the gate needs no language
    # knowledge of its own and cannot drift from the CLI. A served language
    # with no headless code critic is on demand: it is not dispatched, because
    # the critic's no-op exit 0 would count it as enforced.
    if [ "$SERVED" != " " ] && [ "${SERVED#* "$lang" }" = "$SERVED" ]; then
      NOPACK+=("$lang")
      continue
    fi
    if [ "$CRITICS" != " " ] && [ "${CRITICS#* "$lang" }" = "$CRITICS" ]; then
      ONDEMAND+=("$lang")
      continue
    fi
    # Capture output so we can surface findings only when present.
    out="$(intent critic "$lang" --staged --severity-min "$SEVERITY" --format text 2>&1)"
    rc=$?
    # **AN EXIT 0 WITH NO RULE ARMED CHECKED NOTHING**, and the critic's own line
    # says so. Its armed count is read from that line rather than worked out, so
    # the gate keeps no rule knowledge of its own. Where the line is absent, the
    # exit alone counts the language.
    armed="$(printf '%s\n' "$out" | sed -n 's/^critic: .*; \([0-9][0-9]*\) armed in total\..*/\1/p' | head -1)"
    case "$rc:$armed" in
      0:0) UNARMED+=("$lang") ;;
      0:*|1:*|3:*) CHECKED+=("$lang") ;;
    esac
    # EACH OUTCOME ITS OWN ARM, NOT A BUCKET. `*)` used to swallow every rc that
    # was not 0 or 1 and fail open on all of them, which was fine only while
    # exactly one such code existed. The rule is that a tool-armed rule REFUSES
    # when its tool is absent on a project that armed it, and that refusal needs
    # a code this gate can tell apart from "the critic could not start". Adding
    # the refusal without this branch would have put a THIRD condition in a
    # bucket that already conflated two -- deliberately this time, which is worse
    # than the accident. So both ends move together, in one commit.
    #
    # 3 BLOCKS AND 2 FAILS OPEN, AND THE DIFFERENCE IS WHETHER ANYONE CAN ACT.
    # An invocation error means the gate is broken; blocking every commit until
    # someone fixes the gate is the refuse-everything gate rebuilt on the git side, and a guard
    # that must be bypassed is a guard nobody keeps. A refusal is the opposite:
    # the project ARMED a rule, the tool is not here, and there are two ordinary
    # remedies the developer owns -- install the tool, or disarm the rule. **A
    # gate should fail open on its own breakage and closed on yours.**
    case "$rc" in
      0)
        # **A RUN THAT ASKED NO RULE OF ANY STAGED FILE EXITS 0 TOO, AND SAYS SO
        # IN ITS OWN LINE**, which this arm prints: a file no rule reaches must
        # not block a commit, and the pass must not read as a judged clean one.
        # The exit carries no coverage; the line does.
        printf '%s\n' "$out" | grep -E '^no [a-z]+ rule was asked of any ' >&2
        #
        # **THE CRITIC'S DISABLED CENSUS WAS ALREADY IN `$out` HERE AND THIS ARM
        # THREW IT AWAY** (hv 2026-09-22). `critic::Report::exit_code`
        # returns 0 for a project with a non-empty `disabled` and no findings --
        # deliberately, because the opt-out is the project's own committed
        # decision (that function's doc comment in `intentsvcs/src/critic.rs`,
        # and that ruling is NOT reopened here). The critic then prints the
        # count precisely so "a run the project disabled wholesale" cannot read
        # "as a clean pass over rules it never put" (`render_critic_text` in
        # `intent-cli/src/render.rs`). Discarding `$out` on success deleted that
        # sentence before the one person who acts on it, at the one checkpoint
        # every commit passes. **A DENOMINATOR NOBODY PRINTS IS A DENOMINATOR
        # NOBODY CHECKS**, which is why the count below is printed ALWAYS and
        # not only when it is non-zero: a reader who never sees the field has no
        # way to notice the run where it stops being zero.
        #
        # Parsed from the critic's own line rather than re-derived, so the gate
        # keeps no language knowledge of its own and cannot drift from the CLI
        # (the same argument as the `intent critic` call above).
        disabled_here="$(printf '%s\n' "$out" | sed -n 's/^[[:space:]]*\([0-9][0-9]*\) rule(s) disabled by .*/\1/p' | head -1)"
        [ -n "$disabled_here" ] && DISABLED_RULES=$((DISABLED_RULES + disabled_here))
        ;;
      1)
        printf '%s\n' "$out" >&2
        AGGREGATE=1
        ;;
      3)
        # The findings, if any, are still printed: a refusal does not make the
        # rest of the run uninteresting, and suppressing them would trade one
        # silent gap for another.
        [ -n "$out" ] && printf '%s\n' "$out" >&2
        echo "intent critic ($lang) REFUSED: a rule this project armed could not be enforced here." >&2
        echo "  this is not a gate failure -- the gate is telling you it cannot cover what you asked for." >&2
        echo "  remedy: install the missing tool, or disarm that rule for this project." >&2
        AGGREGATE=1
        ;;
      *)
        # **THE GATE DOES NOT KNOW WHY, AND MUST NOT SAY THAT IT DOES.** This
        # arm read `invocation error (exit $rc); fail-open` -- a DIAGNOSIS the
        # gate never made. It knows the code was unrecognised and nothing else.
        # Under a v3 binary it printed `invocation error` over a checker that
        # ran perfectly and simply is not built yet, which is a confident claim
        # about a cause it did not measure -- the class that cost this estate
        # a run of wrong readings on 2026-08-20, and the only one of them with a
        # live consumer in every project that installs this hook.
        #
        # **THE FAIL-OPEN IS UNCHANGED AND IS A RULING, NOT AN OVERSIGHT.** A
        # gate that blocks the moment `intent` is shadowed is the refuse-everything gate rebuilt
        # on the git side. What changes is only what the gate CLAIMS.
        #
        # **AND IT STATES THE CONSEQUENCE FOR THE COMMIT, NOT THE FATE OF THE
        # COMMAND** (dc). `did not check (exit 2)` is honest and is still a fact
        # about the tool; the operator's question is what happened to their
        # commit, and the answer is that a language they declared went
        # unenforced. A gate that fails open must at minimum be clear that it did.
        #
        # Only the LANGUAGE is named, never the rules: the gate knows what it
        # dispatched and does not know which rules would have fired. Naming
        # those would be the same overreach one level down.
        UNENFORCED+=("$lang")
        echo "intent critic ($lang) did not check (exit $rc) -- $lang is UNENFORCED in this commit." >&2
        [ -n "$out" ] && printf '%s\n' "$out" >&2
        ;;
    esac
  done
fi

# **ONE DIGEST WITH A DENOMINATOR, NOT N IDENTICAL LINES** (dc). Every declared
# language answering an unrecognised code printed its own near-identical
# line, and **a report that never changes trains its reader to stop looking**.
#
# **THE DENOMINATOR IS THE LOAD-BEARING PART.** `1 of 5` is a bad day; `5 of 5`
# is a gate that is not running at all, and those must never look alike. It is
# the same `of N` discipline this estate applies everywhere else, and it is what
# makes the line impossible to skim past on the day it changes.
#
# **AND THE REASONING ABOVE WAS APPLIED ONE LEVEL TOO LOW UNTIL 2026-09-05**
# It distinguishes `1 of 5` from `5 of 5` and distinguished
# neither from `0 of 0` -- **which is the case it was written for.** The block
# was guarded on `UNENFORCED` being non-empty, and an empty `LANGS` produces an
# empty `UNENFORCED`, so the one state the denominator exists to expose was the
# one state that printed nothing.
#
# **SO THE SCOPE LINE IS NOW UNCONDITIONAL**, which is the same `of N`
# discipline reaching its own edge case. That runs against this file's other
# rule -- *a report that never changes trains its reader to stop looking* -- and
# the two are reconciled by the line CHANGING: it names the count on every
# commit, so `5 of 5 enforced` and `0 of 0` are different text rather than one
# present line and one absent one. **An absence is not a report.**
if [ "${#LANGS[@]}" -eq 0 ]; then
  echo "" >&2
  echo "intent critic gate: 0 of 0 declared language(s) -- NO code critic ran in this commit." >&2
  echo "  why: $SCOPE_NOTE" >&2
  echo "  the commit is NOT blocked by this. Declare a language with \`intent lang init <lang>\` if" >&2
  echo "  this project has code the rule library covers; otherwise only the guards above are enforcing." >&2
fi
# A skip for a language with no rule pack is reported on its own line, so it
# is not read as breakage. It does not block the commit.
if [ "${#NOPACK[@]}" -gt 0 ]; then
  echo "intent critic gate: skipped ${NOPACK[*]}: this build has no rule pack for it, so no critic can check it. The commit is not blocked. \`intent lang list\` names the languages this build can check." >&2
fi
# A language that this gate did not check is named on its own, on the line that
# counts the declared languages, and the count leaves it out: an on-demand
# discipline, and a language with no rule armed.
ondemand_note=""
[ "${#ONDEMAND[@]}" -gt 0 ] && ondemand_note="; on demand, not checked by this gate: ${ONDEMAND[*]}"
unarmed_note=""
[ "${#UNARMED[@]}" -gt 0 ] && unarmed_note="; no rule armed, so not checked: ${UNARMED[*]}"
if [ "${#LANGS[@]}" -eq 0 ]; then
  :
elif [ "${#UNENFORCED[@]}" -gt 0 ]; then
  echo "" >&2
  echo "intent critic gate: ${#UNENFORCED[@]} of ${#LANGS[@]} declared language(s) went UNENFORCED (${UNENFORCED[*]})${ondemand_note}${unarmed_note}." >&2
  echo "  the commit is NOT blocked by this -- the gate fails open on its own breakage by design." >&2
  echo "  nothing else reports this, so if it persists the gate is not protecting what you think it is." >&2
else
  # The disabled count rides the ENFORCED line and only that one.
  # The two arms above already say a critic did not run or went unenforced, and
  # a reader of either is not being told rules were enforced -- this line is the
  # one that makes that claim, so it is the one that owes its denominator.
  checked_names="none"
  [ "${#CHECKED[@]}" -gt 0 ] && checked_names="${CHECKED[*]}"
  echo "intent critic gate: ${#CHECKED[@]} of ${#LANGS[@]} declared language(s) enforced (${checked_names}), ${DISABLED_RULES} rule(s) disabled by this project${ondemand_note}${unarmed_note}." >&2
fi

# ---- Estate health: `intent doctor` ----
#
# **NOTHING BETWEEN A WORK-PACKAGE CLOSE AND THE RELEASE PREFLIGHT EVER ASKED
# WHETHER THE ESTATE STILL AGREES WITH THE STORE** (hv, 2026-09-12, ruled in
# prose). The guards read the commit and the critics read the code.
# Neither reads the estate, so findings accumulated and every commit passed over
# them.
#
# **THE VERDICT IS DOCTOR'S EXIT CODE AND NOTHING ELSE.** This gate does not
# parse doctor's prose, count its lines or decide which of its classes matter:
# `doctor` splits its own classes into blocking and advisory and carries the
# split in its exit code, and the release preflight reads that same code. Two
# readers, one rule, agreeing by construction rather than by being kept in step.
#
# **NO OPT-OUT FLAG, AND AN INHERITED RED IS THE ESTATE'S TO CLEAR.** A skip
# flag becomes the normal way to commit inside a week, and what it would hide is
# exactly the class nobody is already looking at. `--no-verify` remains, as it
# does for every other arm here, and it leaves a trace.
#
# **1 IS FINDINGS; ANY OTHER NON-ZERO IS THIS GATE'S OWN BREAKAGE AND FAILS
# OPEN**, which is the ruling the critic arm above already carries. A binary
# that does not have the verb exits 1 -- an unknown subcommand is a usage error
# on this surface (spine.rs's exit table) -- which this arm cannot tell from
# findings, so for that case it would refuse rather than fail open.
#
# **THE OUTPUT IS CAPTURED WITHOUT A PIPE BEFORE `$?` IS READ**, for the reason
# stated at the top of this file: `intent doctor | tail` answers `tail`'s exit
# code. That mistake was made once while building this arm and it read as a
# doctor that never fails.
DOCTOR_RED=0
doctor_out="$(intent doctor 2>&1)"
doctor_rc=$?
case "$doctor_rc" in
  # **A PASS SAYS SO, AND AN ABSENCE IS NOT A REPORT** (vc, 2026-09-12). Silent
  # on 0, a commit the arm PASSED and a commit where the arm never ran read
  # identically -- which is this file's own `0 of 0` lesson one level up, where
  # a block guarded on findings being non-empty printed nothing in the one state
  # it existed to expose. The line is the cheapest possible proof that the
  # question was asked.
  0)
    echo "intent doctor gate: estate clean." >&2
    ;;
  1)
    DOCTOR_RED=1
    echo "" >&2
    [ -n "$doctor_out" ] && printf '%s\n' "$doctor_out" >&2
    echo "intent doctor: the estate disagrees with the store -- commit refused." >&2
    echo "  each group's remedy line above names what clears it; regenerating a view" >&2
    echo "  DISCARDS a hand edit, so copy anything you meant to keep out of it first." >&2
    echo "  to bypass this one commit (use sparingly): git commit --no-verify" >&2
    ;;
  *)
    # Only the CONSEQUENCE, never a cause: this gate knows the code was
    # unrecognised and nothing else about why.
    echo "intent doctor did not check (exit $doctor_rc) -- estate health is UNENFORCED in this commit." >&2
    [ -n "$doctor_out" ] && printf '%s\n' "$doctor_out" >&2
    ;;
esac

if [ "$AGGREGATE" -eq 1 ]; then
  echo "" >&2
  echo "intent critic gate: commit blocked by findings at severity >= $SEVERITY." >&2
  echo "  review the findings above, fix them, and re-commit." >&2
  echo "  to bypass (use sparingly): git commit --no-verify" >&2
fi

# **BOTH ARMS REPORT BEFORE EITHER REFUSES.** They answer different questions,
# and a commit carrying both defects would otherwise show one and hide the other
# until the first was cleared.
if [ "$AGGREGATE" -eq 1 ] || [ "$DOCTOR_RED" -eq 1 ]; then
  exit 1
fi

exit 0
