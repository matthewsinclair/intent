#!/usr/bin/env bats
# Tests for lib/templates/hooks/pre-commit.sh (ST0035/WP-06).
#
# Stands up a scratch Intent-flavoured git repo, installs the hook,
# exercises the contract scenarios: bad fixture blocks (exit 1), good
# fixture passes (exit 0 with severity tuned), a non-Intent repo skips, and
# a missing intent CLI **in an Intent project REFUSES** (exit 1).
#
# THE CLI ARM WAS FAIL-OPEN AND IS NOW FAIL-CLOSED (hv, 2026-08-27). Its
# stated justification -- do not block work in a non-Intent repo -- is the
# job of the config.json test, which is the precise one and now runs FIRST.
# One test was standing in for the other, and the substitute could not tell
# the two populations apart.

load "../lib/test_helper.bash"

# INTENT_HOOK_TEMPLATE redirects every test in this file at another copy of the
# hook, so these can be mutation-tested against a deliberately broken one without
# editing what ships. Unset -- every normal run -- it is the plain path.
HOOK="${INTENT_HOOK_TEMPLATE:-${INTENT_PROJECT_ROOT}/lib/templates/hooks/pre-commit.sh}"
FIX_BAD="${INTENT_PROJECT_ROOT}/intent/plugins/claude/rules/elixir/test/strong-assertions/bad_test.exs"
FIX_GOOD="${INTENT_PROJECT_ROOT}/intent/plugins/claude/rules/elixir/test/strong-assertions/good_test.exs"

setup() {
  TEST_TEMP_DIR="$(mktemp -d /tmp/intent-hook-test-XXXXXX)"
  cd "${TEST_TEMP_DIR}" || exit 1

  # Minimal Intent project skeleton.
  # `languages` field (ST0037) is the explicit declaration that
  # tells the hook which critics to invoke. Tests that target a different
  # language set should override this in their own setup.
  # The config declares 3.0.0, which doctor reads, so doctor counts the hook
  # these tests copy into .git/hooks/ as a gate that is not running; every
  # config here acknowledges that one class, with its reason.
  mkdir -p intent/.config
  cat > intent/.config/config.json <<'EOF'
{"intent_version":"3.0.0","project_name":"HookTest","author":"t","created_date":"2026-04-24T00:00:00Z","languages":["elixir"],"doctor":{"acknowledged":{"gate-not-running":"the fixture copies the shipped hook into .git/hooks/ to drive it"}}}
EOF
  touch mix.exs

  git init -q .
  git config user.email t@t.com
  git config user.name Tester

  cp "$HOOK" .git/hooks/pre-commit
  chmod +x .git/hooks/pre-commit
}

teardown() {
  if [ -d "${TEST_TEMP_DIR}" ]; then
    cd "${INTENT_PROJECT_ROOT}" || exit 1
    rm -rf "${TEST_TEMP_DIR}"
  fi
}

@test "hook template exists and is executable" {
  [ -x "$HOOK" ]
}

@test "hook template syntax is valid" {
  run bash -n "$HOOK"
  assert_success
}

@test "staged bad fixture blocks the commit (exit 1)" {
  mkdir -p test && cp "$FIX_BAD" test/bad_test.exs
  git add intent/.config mix.exs test/bad_test.exs
  run git commit -m "bad"
  [ "$status" -ne 0 ]
  assert_output_contains "commit blocked by findings"
  assert_output_contains "IN-EX-TEST-001"
}

@test "staged good fixture at critical threshold passes (exit 0)" {
  cat > .intent_critic.yml <<'EOF'
severity_min: critical
disabled: []
EOF
  mkdir -p test && cp "$FIX_GOOD" test/good_test.exs
  git add intent/.config mix.exs test/good_test.exs .intent_critic.yml
  run git commit -m "good"
  assert_success
}

@test "--no-verify bypasses the hook" {
  mkdir -p test && cp "$FIX_BAD" test/bad_test.exs
  git add intent/.config mix.exs test/bad_test.exs
  run git commit --no-verify -m "bypass"
  assert_success
}

@test "single-step case in lib/*.ex does NOT block commit (ST0039 / Conflab regression)" {
  # Conflab field report 2026-04-29: pre-commit gate flagged every
  # `case ... do` line via IN-EX-CODE-004's counter proxy. ST0039 strips
  # the counter; only the `error -> error` forwarder line remains, which
  # this fixture does not contain.
  cat > .intent_critic.yml <<'EOF'
severity_min: warning
disabled: []
EOF
  mkdir -p lib
  cat > lib/finder.ex <<'EOF'
defmodule Finder do
  def find_user(id) do
    case Repo.get(User, id) do
      nil -> {:error, :not_found}
      user -> {:ok, user}
    end
  end
end
EOF
  git add intent/.config mix.exs lib/finder.ex .intent_critic.yml
  run git commit -m "single-step case"
  assert_success
}

@test "compliant async test does NOT block commit (ST0039 / Conflab regression)" {
  # Conflab field report 2026-04-29: pre-commit gate flagged the compliant
  # `use ExUnit.Case, async: true` line via IN-EX-TEST-003's inverted
  # proxy. ST0039 strips the proxy entirely.
  cat > .intent_critic.yml <<'EOF'
severity_min: warning
disabled: []
EOF
  mkdir -p test
  cat > test/foo_test.exs <<'EOF'
defmodule FooTest do
  use ExUnit.Case, async: true

  test "trivial" do
    assert 1 + 1 == 2
  end
end
EOF
  git add intent/.config mix.exs test/foo_test.exs .intent_critic.yml
  run git commit -m "compliant async test"
  assert_success
}

@test "intent CLI missing in an Intent project → REFUSES (exit 1)" {
  # Strip PATH to just /usr/bin:/bin so `intent` is not resolvable.
  #
  # **A GATE THAT CANNOT RUN, IN A PROJECT THAT DECLARED IT, IS A FAILURE AND
  # NEVER A SKIP.** This arm was `assert_success` until hv ruled it 2026-08-27:
  # all 17 estates carrying the hook are Intent projects, so the fail-open
  # protected nobody and cost 12 ungated commits across 3 estates in one
  # 9-minute window. A skip is indistinguishable from a pass downstream.
  mkdir -p test && cp "$FIX_BAD" test/bad_test.exs
  git add intent/.config mix.exs test/bad_test.exs
  PATH="/usr/bin:/bin" run git commit -m "no-intent"
  assert_failure
  assert_output_contains "'intent' CLI is not runnable, and this IS an Intent project"
  # STATE A: nothing on PATH by that name. The ONLY state where "install" is right.
  assert_output_contains "no PATH entry named 'intent' exists at all"
  assert_output_contains "install Intent"
}

@test "non-Intent repo → skips (exit 0, advisory on stderr)" {
  # Remove intent/.config/ so the config test fires. THIS ARM IS UNCHANGED BY
  # the ruling above and must stay green: the gate still does not apply where
  # the project does not declare it.
  rm -rf intent/.config
  mkdir -p test && cp "$FIX_BAD" test/bad_test.exs
  git add mix.exs test/bad_test.exs
  run git commit -m "non-intent"
  assert_success
  assert_output_contains "not inside an Intent project"
}

# ---- THE FOUR ABSENCES `command -v` CANNOT TELL APART ----
#
# **THE REMEDY WAS WRONG FOR MOST OPERATORS WHO WOULD EVER SEE THIS ARM.** ic
# measured it live on 2026-08-27: during a release build the CLI goes ABSENT
# rather than merely changing, so every node hit this arm at once and the message
# told them to INSTALL INTENT -- which races a build already in flight. On this
# estate `~/.local/bin/intent` is a symlink into the release tree, so the window
# is real, estate-wide, and lasts as long as a build.
#
# Each arm below PLANTS one state and asserts the remedy that state actually
# needs. A single arm proving "it refuses" would pass for all five while four of
# them printed the wrong advice.

@test "CLI absence B: a dangling symlink says WAIT, not install" {
  mkdir -p "${TEST_TEMP_DIR}/shim"
  ln -s "${TEST_TEMP_DIR}/gone-with-the-build" "${TEST_TEMP_DIR}/shim/intent"
  echo "x" > f.txt
  git add f.txt
  PATH="${TEST_TEMP_DIR}/shim:/usr/bin:/bin" run git commit -m "dangling"
  assert_failure
  assert_output_contains "is a link whose target does not resolve"
  assert_output_contains "DO NOT reinstall"
  assert_output_contains "wait for the build to finish"
  # The point of the arm: it must NOT give state A's advice.
  refute_output_contains "no PATH entry named"
}

@test "CLI absence C/E: a non-executable intent REFUSES, it does not fail open as 126" {
  # **THE ARM THAT CORRECTED THE PREMISE, AND IT WAS WRITTEN AS TWO PASSING
  # TESTS OF A REMEDY THAT COULD NEVER PRINT.** ic and cc both recorded that
  # `command -v` answers empty for FOUR states. Measured under bash on five
  # planted states, it is THREE: `command -v` does NOT test executability, so a
  # plain non-executable file (C) and a link to a non-executable target (E) are
  # both FOUND, sail past the CLI arm, and fail at the invocation site as exit
  # 126 -- where the gate reports the language unenforced and does NOT block.
  #
  # **AND THE ARM'S POPULATION IS A BASH PROPERTY, NOT A UNIVERSAL ONE** (ic,
  # 2026-08-27, who drove the correction before taking it). Same six planted
  # states, both shells: under zsh, C and E return EMPTY and WOULD reach the CLI
  # arm; under bash they are FOUND and do not. The gate is
  # `#!/usr/bin/env bash`, so bash governs and this arm is correct -- but if it
  # ever runs under a stricter shell it reds for a reason that is not about the
  # code, and the reader should be sent at the shell rather than at the arm.
  #
  # That split is why neither of us was wrong: ic measured honestly in the shell
  # they probe from, and it was the wrong environment for a file that ships as
  # bash. The environment is part of the subject under test.
  #
  # This arm pins that, rather than the comment carrying it alone: the two
  # branches written for C and E were unreachable, which is dead code reading as
  # coverage in the very file that exists to stop exactly that.
  #
  # **THE GAP IT PINNED IS NOW CLOSED, AND THIS ARM WAS THE THING THAT SAID SO.**
  # It asserted `exit 126` + `UNENFORCED` -- today's behaviour, deliberately --
  # and reded the moment the fix landed, which is exactly what it was written to
  # do. hv ruling 4: a gate that cannot locate what it needs REFUSES.
  #
  # **THE FIX WAS A CONSISTENCY REPAIR, NOT A NEW SEVERITY.** This arm already
  # refused for A, B and D. C and E fell through on an accident of what
  # `command -v` tests, so the guard now resolves the path and asks `-x` itself.
  # The exit-2 fail-open below is untouched: that one is a ruling.
  #
  # The bash/zsh split above still governs which shell FINDS these states, and
  # it still matters -- under zsh C and E return EMPTY and would reach the arm
  # by the old route. The gate is `#!/usr/bin/env bash`, so bash governs; the
  # new condition makes both shells agree on the OUTCOME either way, which is
  # the property worth having.
  mkdir -p "${TEST_TEMP_DIR}/shim"
  printf '#!/bin/sh\n' > "${TEST_TEMP_DIR}/shim/intent"
  chmod 644 "${TEST_TEMP_DIR}/shim/intent"
  echo "x" > f.txt
  git add f.txt
  PATH="${TEST_TEMP_DIR}/shim:/usr/bin:/bin" run git commit -m "notexec"

  # It REACHES the CLI arm and refuses.
  assert_failure
  assert_output_contains "'intent' CLI is not runnable"
  assert_output_contains "exists but is not executable"
  assert_output_contains "chmod +x"

  # **AND IT GIVES C/E's ADVICE, NOT ANOTHER STATE'S.** The whole reason this
  # table exists is that a confident wrong remedy costs more than an admitted
  # gap -- so blocking is only half of what was asked for.
  refute_output_contains "no PATH entry named"
  refute_output_contains "is a link whose target does not resolve"
  refute_output_contains "is a DIRECTORY"

  # **THE OLD BEHAVIOUR IS ASSERTED GONE, NOT MERELY UNMENTIONED** -- but named
  # PRECISELY, and the first version of this was not.
  #
  # `refute_output_contains "exit 126"` looked right and was wrong: the
  # INTENT_HOME resolver upstream of the critic ALSO reports `intent info exit
  # 126` on this same fixture, so the bare string is emitted by a different
  # subsystem and the refutation could never have distinguished the subject.
  # It is the critic's own wording that has to be absent.
  refute_output_contains "did not check (exit 126)"
  refute_output_contains "UNENFORCED"
}

@test "CLI absence D: a DIRECTORY named intent is named, not swept into the residue" {
  # **THIS ARM EXISTS BECAUSE DRIVING THE TABLE FOUND THE STATE.** A directory is
  # searchable, so `-x` passes on it, and it landed in the catch-all where the
  # gate said it could not name the problem -- while the problem was one `-d`
  # away. The table committed the very error its own comment warns about, and
  # only running it showed that.
  mkdir -p "${TEST_TEMP_DIR}/shim/intent"
  echo "x" > f.txt
  git add f.txt
  PATH="${TEST_TEMP_DIR}/shim:/usr/bin:/bin" run git commit -m "isadir"
  assert_failure
  assert_output_contains "is a DIRECTORY, not a program"
  assert_output_contains "reorder PATH"
  refute_output_contains "cannot name from the filesystem"
}

@test "non-Intent repo with NO intent CLI still skips (the reorder is safe)" {
  # **THE ARM THAT CARRIES THE WHOLE ARGUMENT FOR THE SWAP.** The CLI check used
  # to run FIRST and skip, justified as protecting exactly this case: a hook
  # copied by hand into a repo that is not an Intent project, on a machine with
  # no Intent installed. Both conditions at once, which no other arm covers.
  #
  # If the config test did not fully cover that population, this is where the
  # reorder would show up -- as a commit blocked in a repo the gate has no
  # business in. It exits 0, so the fail-open was protecting nobody the precise
  # test was not already protecting.
  rm -rf intent/.config
  mkdir -p test && cp "$FIX_BAD" test/bad_test.exs
  git add mix.exs test/bad_test.exs
  PATH="/usr/bin:/bin" run git commit -m "neither"
  assert_success
  assert_output_contains "not inside an Intent project"
}

@test "reads severity_min from .intent_critic.yml" {
  # With severity_min=critical, warnings alone should not block.
  cat > .intent_critic.yml <<'EOF'
severity_min: critical
disabled: []
EOF
  mkdir -p test && cp "$FIX_GOOD" test/good_test.exs
  git add intent/.config mix.exs test/good_test.exs .intent_critic.yml
  # good fixture + critical threshold → clean
  run git commit -m "clean under critical"
  assert_success
}

@test "empty languages array → hook runs no critics → commit proceeds" {
  # ST0037: a project with `languages: []` declares no language critics.
  # The hook walks the (empty) array and the AGGREGATE stays 0. A bad
  # fixture that would otherwise trigger critic-elixir is staged but the
  # commit proceeds because the elixir critic is not invoked.
  cat > intent/.config/config.json <<'EOF'
{"intent_version":"3.0.0","project_name":"HookTest","author":"t","created_date":"2026-04-24T00:00:00Z","languages":[],"doctor":{"acknowledged":{"gate-not-running":"the fixture copies the shipped hook into .git/hooks/ to drive it"}}}
EOF
  mkdir -p test && cp "$FIX_BAD" test/bad_test.exs
  git add intent/.config mix.exs test/bad_test.exs
  run git commit -m "empty langs"
  assert_success
}

@test "languages without elixir → bad elixir fixture not flagged" {
  # ST0037: a shell-only declaration must not invoke critic-elixir even if
  # an Elixir test file is staged. Demonstrates the explicit-config
  # contract: file presence is not detection.
  cat > intent/.config/config.json <<'EOF'
{"intent_version":"3.0.0","project_name":"HookTest","author":"t","created_date":"2026-04-24T00:00:00Z","languages":["shell"],"doctor":{"acknowledged":{"gate-not-running":"the fixture copies the shipped hook into .git/hooks/ to drive it"}}}
EOF
  mkdir -p test && cp "$FIX_BAD" test/bad_test.exs
  git add intent/.config mix.exs test/bad_test.exs
  run git commit -m "shell only"
  assert_success
}

@test "declared prose language (author/content) does not error the gate or fail-open (issue 0003)" {
  # A project that declares author/content must commit cleanly: the gate skips
  # languages with no headless code critic instead of invoking them and printing
  # a per-language "invocation error ... fail-open" line on every commit. It
  # names them as on demand and does not count them as enforced (issue
  # Ic5f63aa).
  local prose=(author content)
  declare_languages "${prose[@]}"
  echo "# a doc" > README.md
  git add mix.exs README.md
  run git commit -m "prose langs"
  assert_success
  refute_output_contains "invocation error"
  refute_output_contains "fail-open"
  refute_output_contains "must be a language"
  assert_output_contains "of ${#prose[@]} declared language(s) enforced (none)"
  assert_output_contains "on demand, not checked by this gate: ${prose[*]}"
}

@test "mixed code+prose: elixir critic still fires, prose skipped cleanly (issue 0003)" {
  # elixir must still block on a bad fixture while author is skipped without the
  # drift noise -- the gate runs code critics and skips prose disciplines.
  cat > intent/.config/config.json <<'EOF'
{"intent_version":"3.0.0","project_name":"HookTest","author":"t","created_date":"2026-04-24T00:00:00Z","languages":["elixir","author"],"doctor":{"acknowledged":{"gate-not-running":"the fixture copies the shipped hook into .git/hooks/ to drive it"}}}
EOF
  mkdir -p test && cp "$FIX_BAD" test/bad_test.exs
  git add intent/.config mix.exs test/bad_test.exs
  run git commit -m "elixir + author"
  [ "$status" -ne 0 ]
  assert_output_contains "commit blocked by findings"
  refute_output_contains "invocation error"
  refute_output_contains "fail-open"
}

@test "honours disabled rule id" {
  cat > .intent_critic.yml <<'EOF'
severity_min: warning
disabled:
  - IN-EX-TEST-001
  - IN-EX-TEST-003
  - IN-EX-CODE-006
EOF
  # With the three firing rules all disabled, even the bad fixture should
  # produce no findings at or above warning → commit proceeds.
  mkdir -p test && cp "$FIX_BAD" test/bad_test.exs
  git add intent/.config mix.exs test/bad_test.exs .intent_critic.yml
  run git commit -m "all-disabled"
  assert_success
}

# --------------------------------------------------------------------
# Whiteboard guard resolution (issue 0042)
# --------------------------------------------------------------------
#
# The hook resolves guard BODIES at runtime out of `intent info`'s INTENT_HOME,
# because only this file is copied into a consumer project and a consumer has no
# lib/templates/ of its own. That is the right design; what was wrong was one
# `else` branch handling two different absences.
#
# When resolution FAILS, every guard is missing at once -- so the loop printed one
# mild "not found" per guard and enforced nothing, which reads as two small holes
# rather than "the gate did not run". It fails open, so the commit proceeds and
# nothing else ever reports it.
#
# "Fails" is deliberately not "comes back empty", and the gap between those two
# is a regression that shipped. The first fix tested emptiness, which WAS the true
# signature while `intent info` was unimplemented and printed no INTENT_HOME line
# at all. `info` now prints `INTENT_HOME: <not set>` -- non-empty -- so the branch
# went unreachable in the one condition it exists for, and a brew-shaped install
# was back to two mild warnings with nothing enforcing anything. The hook now gates
# on whether the resolution is a DIRECTORY, which covers both live causes: a binary
# running outside its own install tree, and a v3 binary shadowing a v2 install
# (issues 0036/0043).
#
# Fail-open is DELIBERATE and these tests pin it. A gate that blocks every commit
# the moment `intent` is shadowed is 0043 rebuilt on the git side.

# Put an `intent` on PATH whose `info` we control. Everything else defers to the
# real CLI so the rest of the hook behaves normally.
shim_intent() {  # shim_intent v3 | notset | livehome | nohome | real
  mkdir -p "${TEST_TEMP_DIR}/shim"
  {
    echo '#!/bin/sh'
    echo 'if [ "$1" = "info" ]; then'
    case "$1" in
      v3)     echo '  echo "error: info is a known command that is not implemented yet" >&2' ; echo '  exit 2' ;;
      # What a published build actually does, copied from a measured run of the
      # v3 binary staged outside its own tree: the line is still printed (cc kept
      # it deliberately so this gate had something to parse) carrying v2's
      # `<not set>` token, and the failure is in the exit code.
      notset) echo "  echo '  INTENT_HOME:     <not set>'" ; echo '  exit 1' ;;
      # Resolution is GOOD and the command still reports failure -- the shape a
      # migration refusal on `info` would produce in every unmigrated project.
      # The guards must still run; see the departure note in the hook.
      livehome) echo "  echo '  INTENT_HOME: ${INTENT_PROJECT_ROOT}'" ; echo '  exit 1' ;;
      nohome) echo "  echo '  INTENT_HOME: ${TEST_TEMP_DIR}/empty-home'" ; echo '  exit 0' ;;
      real)   echo "  echo '  INTENT_HOME: ${INTENT_PROJECT_ROOT}'" ; echo '  exit 0' ;;
    esac
    echo 'fi'
    echo "exec '${INTENT_BIN}' \"\$@\""
  } > "${TEST_TEMP_DIR}/shim/intent"
  chmod +x "${TEST_TEMP_DIR}/shim/intent"
}

# A board carrying a stamp with no trailing Z -- clock guard check B, which is
# syntactic and needs no clock, so it cannot be flaky.
stage_bad_board() {
  mkdir -p intent/whiteboard/dc
  printf -- '---\nnode: dc\nheartbeat_at: 2026-08-16 19:50\n---\n' > intent/whiteboard/dc/wip.md
  git add intent/.config intent/whiteboard
}

@test "resolver absent: reports TOTAL non-enforcement once, not one hole per guard" {
  shim_intent v3
  stage_bad_board
  PATH="${TEST_TEMP_DIR}/shim:$PATH" run git commit -m "resolver-absent"

  # Fail-open is the contract, and it is why the message has to carry the weight.
  assert_success
  assert_output_contains "NO guard ran for this commit"
  assert_output_contains "not one is missing, ALL are"
  assert_output_contains "exit 2"

  # The two absences must not be confusable. The per-guard wording appearing here
  # is the defect itself: it is what made total failure read as a couple of holes.
  refute_output_contains "was not found"
}

@test "resolver absent in a project that sets gate.on_no_guards to refuse: the commit is refused, naming the key (I7566fa7)" {
  shim_intent v3
  # The key goes into the fixture's own config, read with no call to `intent`.
  sed 's/^{/{"gate":{"on_no_guards":"refuse"},/' intent/.config/config.json >config.json.next
  mv config.json.next intent/.config/config.json
  stage_bad_board
  PATH="${TEST_TEMP_DIR}/shim:$PATH" run git commit -m "resolver-absent-refused"

  assert_failure
  assert_output_contains "NO guard ran for this commit"
  assert_output_contains "gate.on_no_guards"
  assert_output_contains "git commit --no-verify"
}

@test "resolver answers with a NON-PLACE: still TOTAL non-enforcement, not two small holes" {
  # THE REGRESSION THE FIRST FIX SHIPPED WITH, and the case a `brew install` of
  # v3 produces. `info` resolves nothing, prints `INTENT_HOME: <not set>`, and
  # exits 1 -- measured against the real binary staged outside its own tree, not
  # imagined. The parse therefore SUCCEEDS and yields a non-empty non-path, the
  # loop hunts for guards under `<not set>/lib/templates/hooks/`, and every guard
  # is missing for one reason while the output claims two independent holes.
  #
  # That is 0042's exact symptom wearing 0042's fix, and nothing connected the two
  # changes: the coupling is a `sed` over another command's display text.
  shim_intent notset
  stage_bad_board
  PATH="${TEST_TEMP_DIR}/shim:$PATH" run git commit -m "resolver-nonplace"

  assert_success
  assert_output_contains "NO guard ran for this commit"
  assert_output_contains "not one is missing, ALL are"
  # The operator has to SEE the non-place. Described rather than quoted, this
  # reads as a legitimate answer; quoted, it is self-evidently not a path.
  assert_output_contains "<not set>"
  refute_output_contains "was not found"
}

@test "resolver reports failure but resolves a REAL directory: the guards still run" {
  # THE DEPARTURE, PINNED. vc and I agreed the fix should branch on the exit code
  # as well; it reports on the code and gates on `-d` instead, and this is the
  # test that makes the difference observable rather than a comment.
  #
  # Gating on rc would make every guard conditional on an exit code whose meanings
  # are still being settled -- vc's 0045 measured that `Facade::open` gates EVERY
  # command and the migration refusal returns 1. The day `info` inherits that, rc
  # is non-zero in every unmigrated project (ie every consumer, the moment before
  # it upgrades) while INTENT_HOME resolves perfectly. Gating there would silently
  # stop the guards estate-wide: the exact class this branch exists to prevent,
  # delivered by the fix for it.
  #
  # So a bad stamp must STILL be refused here, and the failing resolver must still
  # be said out loud. Re-adding rc to the gate turns this test red with the
  # user-visible symptom, which is the one worth reading.
  shim_intent livehome
  stage_bad_board
  PATH="${TEST_TEMP_DIR}/shim:$PATH" run git commit -m "failing-info-live-home"

  [ "$status" -ne 0 ]
  assert_output_contains "whiteboard timestamp cannot be a real clock read"
  assert_output_contains "exited 1"
  refute_output_contains "NO guard ran for this commit"
}

@test "resolver resolves but the install has NO RUNNER: total failure, and NOT the resolver's fault" {
  # THE THIRD ABSENCE, and it arrived with the delegated roster. `INTENT_HOME`
  # resolves to a real directory and the guard runner is not in it -- an install
  # older than the mechanism. Total, like an absent resolver, but the remedy
  # shares nothing with it, so the message must not send the operator at
  # `intent info`, which is the one component working correctly here.
  mkdir -p "${TEST_TEMP_DIR}/empty-home/lib/templates/hooks"
  shim_intent nohome
  stage_bad_board
  PATH="${TEST_TEMP_DIR}/shim:$PATH" run git commit -m "runner-absent"

  assert_success
  assert_output_contains "this install has no guard runner"
  assert_output_contains "the resolver is not the problem"
  # The per-guard wording appearing here would be the collapse this whole
  # taxonomy exists to prevent, one level up from issue 0042.
  refute_output_contains "was not found;"
}

@test "resolver works, guard files absent: reports the one hole, NOT total failure" {
  # The other direction. A fix that shouted "ALL guards missing" whenever any
  # single guard was absent would pass the test above and be just as wrong.
  #
  # THE RUNNER IS INSTALLED AND THE GUARDS ARE NOT, which is what makes this
  # distinct from the test above rather than a second copy of it. Before the
  # roster was delegated an empty `lib/templates/hooks` WAS this case; it is now
  # the more-broken one, so the fixture has to say which it means.
  mkdir -p "${TEST_TEMP_DIR}/empty-home/lib/templates/hooks"
  cp "${INTENT_PROJECT_ROOT}/lib/templates/hooks/pre-commit-guards.sh" \
    "${TEST_TEMP_DIR}/empty-home/lib/templates/hooks/"
  shim_intent nohome
  stage_bad_board
  PATH="${TEST_TEMP_DIR}/shim:$PATH" run git commit -m "guard-absent"

  assert_success
  assert_output_contains "whiteboard-clock-guard.sh was not found"
  assert_output_contains "timestamps are UNCHECKED"
  refute_output_contains "NO guard ran for this commit"
}

@test "resolver works and guards are present: a bad stamp BLOCKS the commit" {
  # THE CANARY. Without this, both tests above pass on a hook that never runs a
  # guard at all -- and silence from a branch that did not execute reads exactly
  # like silence from one that ran and passed. This is what makes the other two
  # mean anything: the same fixture that is waved through above is refused here.
  shim_intent real
  stage_bad_board
  PATH="${TEST_TEMP_DIR}/shim:$PATH" run git commit -m "bad-stamp"

  [ "$status" -ne 0 ]
  assert_output_contains "whiteboard timestamp cannot be a real clock read"
}

# ---------------------------------------------------------------------------
# An unrecognised critic exit: the gate must not diagnose a cause it never
# measured, and must say what happened to the COMMIT
# ---------------------------------------------------------------------------

# A shim whose `intent critic <lang>` exits with a code chosen per language.
# `info` is answered from the real tree so the guard block is not the subject
# of these tests.
shim_critic() {  # shim_critic <lang>=<rc> ...
  mkdir -p "${TEST_TEMP_DIR}/shim"
  {
    echo '#!/bin/sh'
    echo 'if [ "$1" = "info" ]; then'
    echo "  echo '  INTENT_HOME: ${INTENT_PROJECT_ROOT}'"
    echo '  exit 0'
    echo 'fi'
    echo 'if [ "$1" = "critic" ]; then'
    echo '  case "$2" in'
    for pair in "$@"; do
      echo "    ${pair%%=*}) exit ${pair##*=} ;;"
    done
    echo '    *) exit 0 ;;'
    echo '  esac'
    echo 'fi'
    echo "exec '${INTENT_BIN}' \"\$@\""
  } > "${TEST_TEMP_DIR}/shim/intent"
  chmod +x "${TEST_TEMP_DIR}/shim/intent"
}

declare_languages() {  # declare_languages elixir rust ...
  local langs=""
  for l in "$@"; do langs="${langs}${langs:+,}\"${l}\""; done
  cat > intent/.config/config.json <<EOF
{"intent_version":"3.0.0","project_name":"HookTest","author":"t","created_date":"2026-04-24T00:00:00Z","languages":[${langs}],"doctor":{"acknowledged":{"gate-not-running":"the fixture copies the shipped hook into .git/hooks/ to drive it"}}}
EOF
  git add intent/.config
}

@test "an unrecognised critic exit states the CONSEQUENCE and does not diagnose a CAUSE" {
  # The arm read `invocation error (exit $rc); fail-open` -- a diagnosis the gate
  # never made. It knows the code was unrecognised and nothing else. Under a v3
  # binary it printed that over a checker that ran perfectly and simply is not
  # built yet.
  declare_languages elixir
  shim_critic elixir=2
  echo x > f.txt && git add f.txt
  PATH="${TEST_TEMP_DIR}/shim:$PATH" run git commit -m "unrecognised-code"

  # The fail-open is a RULING and is unchanged: only the claim changes.
  assert_success
  assert_output_contains "did not check (exit 2)"
  assert_output_contains "elixir is UNENFORCED in this commit"

  # THE DEFECT ITSELF. The gate cannot tell a broken tool from an unimplemented
  # command, and must not name either.
  refute_output_contains "invocation error"
}

@test "the unenforced digest carries a denominator, so 1 of N cannot read as N of N" {
  # A report that never changes trains its reader to stop looking. One of five
  # is a bad day; five of five is a gate that is not running at all, and those
  # must not look alike -- which is what the denominator is for.
  declare_languages elixir rust shell
  shim_critic elixir=2 rust=2 shell=0
  echo x > f.txt && git add f.txt
  PATH="${TEST_TEMP_DIR}/shim:$PATH" run git commit -m "digest-denominator"

  assert_success
  assert_output_contains "2 of 3 declared language(s) went UNENFORCED"
  assert_output_contains "elixir rust"
  # A fail-open that does not say it failed open is the thing being fixed.
  assert_output_contains "the commit is NOT blocked by this"
}

@test "total non-enforcement is visibly different from partial" {
  declare_languages elixir rust shell
  shim_critic elixir=2 rust=2 shell=2
  echo x > f.txt && git add f.txt
  PATH="${TEST_TEMP_DIR}/shim:$PATH" run git commit -m "total-non-enforcement"

  assert_success
  assert_output_contains "3 of 3 declared language(s) went UNENFORCED"
}

@test "the blocking arms are unaffected: findings block, and so does a REFUSAL" {
  # The whole point of touching this case is that the fail-open arm was the only
  # one that needed to change. If either blocking arm moved, the fix went too far.
  declare_languages elixir
  shim_critic elixir=1
  echo x > f.txt && git add f.txt
  PATH="${TEST_TEMP_DIR}/shim:$PATH" run git commit -m "findings-block"
  assert_failure
  assert_output_contains "commit blocked by findings"

  shim_critic elixir=3
  PATH="${TEST_TEMP_DIR}/shim:$PATH" run git commit -m "refusal-blocks"
  assert_failure
  assert_output_contains "REFUSED"
  assert_output_contains "commit blocked by findings"
}

@test "a critic that asked nothing (exit 0) passes the commit and prints its own line" {
  # The real critic, not a shim: a staged file no rust rule reaches is a run
  # that asked nothing and exits 0, and the line the gate prints is the
  # critic's own, since the exit carries no coverage. The
  # critic is given every staged file, `declare_languages`'s config among them,
  # so the count it prints is read from the index rather than written here.
  declare_languages rust
  echo x > f.txt && git add f.txt
  staged=$(git diff --cached --name-only | wc -l | tr -d ' ')
  run git commit -m "nothing-asked"

  assert_success
  assert_output_contains "no rust rule was asked of any of the ${staged} file(s) given"
  assert_output_contains "1 of 1 declared language(s) enforced"
  # The critic's own unenforced lines: a doctor that could not judge the
  # fixture would print UNENFORCED lines of its own on its exit 4.
  refute_output_contains "rust is UNENFORCED in this commit"
  refute_output_contains "went UNENFORCED"
  refute_output_contains "ok: no rust findings"
}

# A language whose critic has no rule armed exits 0 with nothing asked, and the
# gate counted it as enforced (issue I3301c05). These rows drive the real critic,
# because the hook reads the critic's own line. They fail, and pose nothing, once
# the language they name has an armed rule.
require_no_rule_armed() {  # require_no_rule_armed <language>
  run intent critic "$1"
  assert_success
  assert_output_contains "; 0 armed in total."
}

@test "a language with no rule armed is not counted as enforced: lua alone (I3301c05)" {
  local langs=(lua)
  declare_languages "${langs[@]}"
  require_no_rule_armed lua
  echo "return {}" > m.lua && git add m.lua
  run git commit -m "lua-alone"

  assert_success
  assert_output_contains "of ${#langs[@]} declared language(s) enforced (none)"
  assert_output_contains "no rule armed, so not checked: lua"
}

@test "an enforced language stays counted beside one with no rule armed: rust and lua (I3301c05)" {
  local langs=(rust lua)
  declare_languages "${langs[@]}"
  require_no_rule_armed lua
  echo "return {}" > m.lua && git add m.lua
  run git commit -m "rust-and-lua"

  assert_success
  assert_output_contains "of ${#langs[@]} declared language(s) enforced (rust),"
  assert_output_contains "no rule armed, so not checked: lua"
}

# Put an `intent` on PATH whose `doctor` we control, deferring everything else to
# the real CLI. The fixture project has no store, so the real `doctor` could not
# produce either verdict here -- and a gate arm that has only ever seen one
# answer has not been measured.
shim_doctor() {  # shim_doctor red | clean | unjudgeable
  mkdir -p "${TEST_TEMP_DIR}/shim"
  {
    echo '#!/bin/sh'
    echo 'if [ "$1" = "doctor" ]; then'
    case "$1" in
      red)
        echo "  echo 'view-skew: intent/st/ST0001/info.md -- generated view is missing'"
        echo "  echo 'doctor: 1 finding(s)'"
        echo '  exit 1' ;;
      clean)
        echo "  echo 'doctor: 0 finding(s)'"
        echo '  exit 0' ;;
      # **THE CODE DOCTOR ACTUALLY EMITS FOR AN ESTATE IT CANNOT JUDGE**: no
      # project, a config that will not parse or declares a version before 3.
      # The gate must fail OPEN on it, or a project this build cannot read
      # stops committing the day it installs this. The same `*)` arm covers an older binary
      # answering clap's 2 for a verb it does not have.
      unjudgeable)
        echo "  echo 'error: no Intent project found' >&2"
        echo '  exit 4' ;;
    esac
    echo 'fi'
    echo "exec '${INTENT_BIN}' \"\$@\""
  } > "${TEST_TEMP_DIR}/shim/intent"
  chmod +x "${TEST_TEMP_DIR}/shim/intent"
}

@test "doctor joins the gate: a red estate REFUSES and a clean one passes" {
  # hv, 2026-09-12 (issue 0308). Both verdicts on one fixture, because an arm
  # driven to a single answer cannot tell a working gate from one that always
  # agrees. The third arm is the fail-open: an older binary without the verb
  # must not refuse every commit, which is issue 0043 on the git side.
  declare_languages elixir
  shim_critic elixir=0

  shim_doctor red
  echo x > f.txt && git add f.txt
  PATH="${TEST_TEMP_DIR}/shim:$PATH" run git commit -m "doctor-red"
  assert_failure
  assert_output_contains "the estate disagrees with the store"
  # The refusal names the fix rather than only the verdict.
  assert_output_contains "generated view is missing"

  shim_doctor clean
  PATH="${TEST_TEMP_DIR}/shim:$PATH" run git commit -m "doctor-clean"
  assert_success
  # **THE PASS SAYS SO.** Without this the clean case asserts only that nothing
  # blocked, which is equally true of a gate where the arm never ran.
  assert_output_contains "intent doctor gate: estate clean."

  shim_doctor unjudgeable
  echo y > g.txt && git add g.txt
  PATH="${TEST_TEMP_DIR}/shim:$PATH" run git commit -m "doctor-unjudgeable"
  assert_success
  assert_output_contains "estate health is UNENFORCED in this commit"
}

# Put an `intent` on PATH that REFUSES one read the gate makes, with a planted
# stderr line, and answers `info` with this tree, so the guard runner under test
# is the one beside this gate. Everything else defers to the real CLI.
shim_refusing() {  # shim_refusing lang | guards [exit code, 1 when omitted]
  local code="${2:-1}"
  mkdir -p "${TEST_TEMP_DIR}/shim"
  {
    echo '#!/bin/sh'
    echo 'if [ "$1" = "info" ]; then'
    echo "  echo '  INTENT_HOME: ${INTENT_PROJECT_ROOT}'"
    echo '  exit 0'
    echo 'fi'
    case "$1" in
      lang) echo 'if [ "$1" = "lang" ] && [ "$2" = "declared" ]; then' ;;
      guards) echo 'if [ "$1" = "guards" ]; then' ;;
    esac
    echo '  echo "error: PLANTED-REFUSAL" >&2'
    echo "  exit ${code}"
    echo 'fi'
    echo "exec '${INTENT_BIN}' \"\$@\""
  } > "${TEST_TEMP_DIR}/shim/intent"
  chmod +x "${TEST_TEMP_DIR}/shim/intent"
}

@test "a refusal from \`intent lang declared\` refuses the commit, in the binary's own words (issue 0618)" {
  # Red on a gate that read the languages with jq: it never asked the binary,
  # so nothing refused and the commit went through.
  shim_refusing lang
  git add intent/.config
  PATH="${TEST_TEMP_DIR}/shim:$PATH" run git commit -m "languages-refused"
  assert_failure
  assert_output_contains "PLANTED-REFUSAL"
  assert_output_contains "\`intent lang declared\` refused"
  assert_output_contains "this commit is REFUSED"
}

@test "a refusal from \`intent guards\` refuses the commit, in the binary's own words (issue 0616)" {
  shim_refusing guards
  git add intent/.config
  PATH="${TEST_TEMP_DIR}/shim:$PATH" run git commit -m "guards-refused"
  assert_failure
  assert_output_contains "PLANTED-REFUSAL"
  assert_output_contains "\`intent guards\` refused"
  assert_output_contains "the project's declared guards cannot be read -- this commit is REFUSED"
}

@test "\`intent lang declared\` answering 4 fails the gate open, saying so (issue 0618)" {
  # 4 is could-not-judge: the binary cannot read the config at all, which
  # `doctor` answers 4 on too, so nothing was refused (vc's ruling, 2026-10-23).
  shim_refusing lang 4
  git add intent/.config
  PATH="${TEST_TEMP_DIR}/shim:$PATH" run git commit -m "languages-unjudged"
  assert_success
  assert_output_contains "PLANTED-REFUSAL"
  assert_output_contains "\`intent lang declared\` could not judge this project"
  assert_output_contains "NO code critic ran"
}

@test "\`intent guards\` answering 4 fails the gate open, saying so (issue 0616)" {
  shim_refusing guards 4
  git add intent/.config
  PATH="${TEST_TEMP_DIR}/shim:$PATH" run git commit -m "guards-unjudged"
  assert_success
  assert_output_contains "PLANTED-REFUSAL"
  assert_output_contains "\`intent guards\` could not judge this project"
  assert_output_contains "the project's declared guards were NOT run, and this commit is not refused on them"
}

@test "no template or plugin reads \`.languages\` with jq any more (issue 0618)" {
  # The binary is the one reader of the field; a jq read of it is a second home
  # with its own rules, and it works only from the project root.
  run grep -rnE "jq +(-[a-zA-Z]+ +)*'[^']*\.languages" \
    "${INTENT_PROJECT_ROOT}/lib/templates" "${INTENT_PROJECT_ROOT}/intent/plugins"
  [ "$status" -eq 1 ] || fail "a jq read of .languages remains: $output"
}
