#!/usr/bin/env bats
# Issue I841398a: the pre-commit gate judges what the commit holds, not only the
# working tree. cc's doctor reads the staged state through GIT_INDEX_FILE, so
# the hook does not change. Two blocking findings refuse the commit:
#   half-staged   the commit stages one half of a rendered pair, and the other
#                 half is changed and not staged
#   staged-drift  the commit stages an attachment's file whose store record does
#                 not hold its bytes (hv decision 124)
#
# THE FIXTURE IS A REAL PROJECT BEHIND THE REAL GATE: `intent init`, `intent
# bootstrap` and `intent claude upgrade --apply` under a sandboxed HOME, with the
# build under test as the `intent` the gate runs. The gate passes the fixture's
# own commit, so each refusal below comes from the case and nothing else.
#
# Each case then follows the refusal's remedy, and the gate passes the commit:
# a refusal that its own remedy cannot clear stops every commit.

load "../lib/test_helper.bash"

setup() {
  TEST_TEMP_DIR="$(cd "$(mktemp -d "${TMPDIR:-/tmp}/staged-state-XXXXXX")" && pwd)"
  export HOME="$TEST_TEMP_DIR/home"
  mkdir -p "$HOME" "$TEST_TEMP_DIR/shim" "$TEST_TEMP_DIR/proj"
  unset_user_dirs
  # The gate runs the `intent` on PATH, so that is the build under test.
  ln -s "$INTENT_BIN" "$TEST_TEMP_DIR/shim/intent"
  export PATH="$TEST_TEMP_DIR/shim:$PATH"
  cd "$TEST_TEMP_DIR/proj" || exit 1
  git init -q . || fail "git init failed"
  git config user.email t@t.com
  git config user.name Tester
  intent init "Staged state" >/dev/null 2>&1 || fail "intent init did not make the fixture project"
  intent bootstrap >/dev/null 2>&1 || fail "intent bootstrap failed in the sandbox"
  intent claude upgrade --apply --skip-settings >/dev/null 2>&1 || fail "intent claude upgrade did not install the gate"
  THREAD="$(mint st new "Gate fixture")" || fail "st new minted no thread"
  printf 'one\n' >"$TEST_TEMP_DIR/design.md"
  intent st attach "$THREAD" design.md --from "$TEST_TEMP_DIR/design.md" >/dev/null 2>&1 || fail "st attach did not attach design.md"
  intent st hydrate "$THREAD" >/dev/null 2>&1 || fail "st hydrate did not realise the thread"
  DESIGN="intent/st/$THREAD/design.md"
  git add -A
  git commit -q -m "the fixture" >/dev/null 2>&1 || fail "the gate refused the fixture's own commit"
}

teardown() {
  cd "${INTENT_PROJECT_ROOT}" || exit 1
  [ -n "${TEST_TEMP_DIR:-}" ] && rm -rf "$TEST_TEMP_DIR"
}

@test "a commit that stages an attachment and not the record its sync rewrote is refused as half-staged (I841398a)" {
  printf 'two\n' >>"$DESIGN"
  intent sync --to-store "$THREAD" >/dev/null 2>&1 || fail "sync --to-store did not take the edit"
  git add "$DESIGN"
  run git commit -m "half of a pair"
  assert_failure
  assert_output_contains "the estate disagrees with the store"
  assert_output_contains "half-staged"

  git add -A
  run git commit -m "the whole pair"
  assert_success
}

@test "a commit that stages an attachment that its store record does not hold is refused as staged-drift (I841398a, hv decision 124)" {
  printf 'two\n' >>"$DESIGN"
  git add "$DESIGN"
  run git commit -m "a stale record"
  assert_failure
  assert_output_contains "the estate disagrees with the store"
  assert_output_contains "staged-drift"
  assert_output_contains "intent sync --to-store $THREAD"

  intent sync --to-store "$THREAD" >/dev/null 2>&1 || fail "sync --to-store did not take the edit"
  git add -A
  run git commit -m "the file and its record"
  assert_success
}
