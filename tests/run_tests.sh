#!/bin/bash
# run_tests.sh - Run the Intent test suite
# Usage: ./run_tests.sh [test_path...]

set -e

# Scrub ambient project state BEFORE this script computes its own.
#
# PROJECT_ROOT is a generic name and Intent treats it as an answer, not a hint:
# `plugin_get_manifest_path` writes the project-local manifest when it is set
# and the $HOME one when it is not. A parent that exports it -- a Makefile,
# direnv, CI, or devbin, which exports it on every invocation -- silently flips
# suites onto the wrong branch. That is a real defect in its own right (filed
# separately); it is simply not the suite's business to inherit it. A test
# decides its own environment or it measures the machine it happens to run on.
#
# The assignment below is deliberately NOT exported, so child `intent`
# processes resolve the project themselves, which is what the suites test.
unset PROJECT_ROOT INTENT_ROOT BIN_DIR

# Locate the project root. The v2 shell's `bin/intent_helpers` was sourced here
# for `error` and `info` until the v2 trunk was pruned at the 3.0.1 cut; both
# are defined in place, exported as that file exported them.
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
error() {
  echo "error: $*" >&2
  exit 1
}
info() {
  echo "$*"
}
export -f error info

# Check if bats is installed
if ! command -v bats &> /dev/null; then
  error "Bats is not installed. Please install it first:

On macOS with Homebrew:
  brew install bats-core

Or install from source:
  git clone https://github.com/bats-core/bats-core.git
  cd bats-core
  ./install.sh /usr/local"
fi

# Export INTENT_HOME for tests
export INTENT_HOME="$PROJECT_ROOT"

# Fixtures declare the version of the binary this script drives.
#
# `create_test_project` in tests/lib/test_helper.bash writes
# INTENT_FIXTURE_VERSION into a fixture's config, and reads VERSION itself when
# it is not set, so a direct single-file `bats` run declares the same version.
# Read from VERSION, not written as a literal, so the version tracks the tool
# and is not a second place to remember at a release.
export INTENT_FIXTURE_VERSION="$(cat "$PROJECT_ROOT/VERSION")"

# Export BATS_LIB_PATH for bats libraries
export BATS_LIB_PATH="$SCRIPT_DIR/lib"

# devbin's runtime, for its lanes runner below. devbin exports DEVBIN_LIB to
# every command it runs; run by hand or by CI, the runtime is the copy vendored
# into this tree, which is the one devbin would export here.
export DEVBIN_LIB="${DEVBIN_LIB:-$PROJECT_ROOT/bin/.devbin/lib}"

# Each path that the caller names, or every Intent test when it names none.
# To run old STP tests: ./tests/run_tests.sh ../stp/tests
#
# **EACH PATH RUNS, OR NONE DOES** (issue I87e22fb). This script read only its
# first argument and dropped the others without a word, so `bin/devbin test
# shell a.bats b.bats` ran a.bats alone under a green seal for both. Each path
# is checked before any test runs, so a path that cannot run refuses the whole
# run and never makes it smaller.
[ "$#" -gt 0 ] || set -- "$SCRIPT_DIR"
for test_path in "$@"; do
  [ -e "$test_path" ] || error "Test path does not exist: $test_path"
  if [ -d "$test_path" ]; then
    [ -x "$DEVBIN_LIB/bats-lanes" ] ||
      error "devbin's lanes runner is not at $DEVBIN_LIB/bats-lanes: this tree vendors a devbin older than 0.1.23"
    [ -n "$(find "$test_path" -name "*.bats" -type f -not -path "*/lib/*")" ] ||
      error "No .bats file under $test_path"
  fi
done

# Display test information
echo
info "Intent Test Suite"
info "================"
info "INTENT_HOME: $INTENT_HOME"
for test_path in "$@"; do
  info "Test path: $test_path"
done
echo

# Run the tests. Capture the exit code without aborting under `set -e` so we
# can report a final pass/fail line.
EXIT_STATUS=0
files=()
for test_path in "$@"; do
  if [ -d "$test_path" ]; then
    # A DIRECTORY RUNS THROUGH devbin's LANES RUNNER (devbin issue 0339, ST0093
    # WP-06): the tests not tagged `serial` several at a time under `bats --jobs`,
    # then the ones tagged serial one at a time, with one verdict over both, which
    # also fails when the lanes did not run every test exactly once. Without GNU
    # parallel it runs one lane, and its first line says why. It runs the .bats
    # files of one directory, so each directory under the path that holds one,
    # tests/lib's libraries apart, runs in turn.
    info "Running all tests in directory: $test_path"
    dirs="$(find "$test_path" -name "*.bats" -type f -not -path "*/lib/*" | sed 's|/[^/]*$||' | sort -u)"
    while IFS= read -r dir; do
      "$DEVBIN_LIB/bats-lanes" "$dir" || EXIT_STATUS=$?
    done <<<"$dirs"
  else
    info "Running test file: $test_path"
    files+=("$test_path")
  fi
done
# The files run together, in one bats run.
if [ "${#files[@]}" -gt 0 ]; then
  bats "${files[@]}" || EXIT_STATUS=$?
fi

echo
if [ "$EXIT_STATUS" -eq 0 ]; then
  info "All tests passed!"
else
  error "Some tests failed!"
fi

exit "$EXIT_STATUS"