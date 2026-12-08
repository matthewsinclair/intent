#!/usr/bin/env bats
# Issue I87e22fb: tests/run_tests.sh runs each path that it is given, and
# refuses a path that does not exist before any test runs.
#
# `bin/devbin test shell` hands its paths to this runner. The runner read only
# its first path and dropped the others without a word, so a run that named
# several files was sealed green over the first file alone.

load "../lib/test_helper.bash"

RUNNER="${INTENT_PROJECT_ROOT}/tests/run_tests.sh"

# Two suites. The one test in each leaves a mark when it runs.
setup() {
  TEST_TEMP_DIR="$(mktemp -d /tmp/intent-test-runner-XXXXXX)"
  MARKS="${TEST_TEMP_DIR}/marks"
  mkdir -p "$MARKS"
  local name
  for name in first second; do
    printf '@test "the %s suite runs" {\n  touch "%s/%s"\n}\n' "$name" "$MARKS" "$name" \
      > "${TEST_TEMP_DIR}/${name}.bats"
  done
}

teardown() {
  rm -rf "${TEST_TEMP_DIR}"
}

@test "each path that it is given runs" {
  run "$RUNNER" "${TEST_TEMP_DIR}/first.bats" "${TEST_TEMP_DIR}/second.bats"
  [ "$status" -eq 0 ] || fail "the runner failed: $output"
  [ -f "${MARKS}/first" ] || fail "the first path did not run: $output"
  [ -f "${MARKS}/second" ] || fail "the second path did not run: $output"
}

@test "a missing path refuses the run before any test runs" {
  run "$RUNNER" "${TEST_TEMP_DIR}/first.bats" "${TEST_TEMP_DIR}/missing.bats"
  [ "$status" -ne 0 ] || fail "the runner took a missing path: $output"
  [[ "$output" == *"${TEST_TEMP_DIR}/missing.bats"* ]] || fail "the refusal does not name the missing path: $output"
  [ ! -f "${MARKS}/first" ] || fail "a test ran before the refusal: $output"
}
