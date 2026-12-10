#!/usr/bin/env bats
# lib/templates/.claude/scripts/index-freshness.bash: intent_index_answers_for
#
# The predicate that a hook asks before it gives the model the index's answer.
# It reads only paths: an index answers for a path when nothing beneath it is
# stale, hidden by a skip, or in a file the answer could not see. Each arm
# drives a real index, as post_tool_symbol_context.bats does, so a rename on
# the wire fails here and not in a hook that falls silent.

load "../lib/test_helper.bash"

PREDICATE="${INTENT_PROJECT_ROOT}/lib/templates/.claude/scripts/index-freshness.bash"

# A project that declares rust, with one Rust file and one shell script that
# has no extension. The project does not declare shell, so a def question that
# reaches the script lists it under index.unindexed.
setup() {
  TEST_TEMP_DIR="$(mktemp -d /tmp/intent-test-freshness-XXXXXX)"
  export HOME="${TEST_TEMP_DIR}/home"
  mkdir -p "$HOME"
  PROJ="${TEST_TEMP_DIR}/proj"
  mkdir -p "$PROJ/src" "$PROJ/lib"
  cd "$PROJ" || exit 1
  "$INTENT_BIN" init Freshness >/dev/null 2>&1
  "$INTENT_BIN" lang init rust >/dev/null 2>&1
  printf 'pub fn kestrel() -> u32 { 1 }\n' > src/lib.rs
  printf '#!/usr/bin/env bash\nkestrel() {\n  echo 1\n}\n' > lib/tool
  # shellcheck source=/dev/null
  . "$PREDICATE"
}

teardown() {
  if [ -d "${TEST_TEMP_DIR}" ]; then
    cd "${INTENT_PROJECT_ROOT}" || exit 1
    rm -rf "${TEST_TEMP_DIR}"
  fi
}

# The envelope of a def question for kestrel over the whole project.
def_answer() {
  "$INTENT_BIN" search kestrel --kind def --json "$@"
}

# ST4ef9a52 AT-f1c524c5.3: an answer does not cover a path that an unindexed entry names.
@test "an answer does not cover a path that an unindexed entry names" {
  "$INTENT_BIN" index rebuild >/dev/null 2>&1
  envelope="$(def_answer)"
  # The control: the entry names lib/tool, so a path beside it is answered.
  printf '%s' "$envelope" | jq -e '.index.unindexed | any(.paths | index("lib/tool"))'
  intent_index_answers_for "$envelope" "src"
  run intent_index_answers_for "$envelope" "lib"
  [ "$status" -ne 0 ]
  run intent_index_answers_for "$envelope" "lib/tool"
  [ "$status" -ne 0 ]
}

# ST4ef9a52 AT-f1c524c5.4: an entry that counts more files than it names covers no path.
@test "an entry that counts more files than it names covers no path" {
  "$INTENT_BIN" index rebuild >/dev/null 2>&1
  envelope="$(def_answer)"
  intent_index_answers_for "$envelope" "src"
  # The same envelope, with an entry that counts one file it does not name.
  cut="$(printf '%s' "$envelope" | jq -c '.index.unindexed[0].paths_total = (.index.unindexed[0].paths | length) + 1')"
  run intent_index_answers_for "$cut" "src"
  [ "$status" -ne 0 ]
}

# ST4ef9a52 AT-8d3b94c2.7: an index that has not read the whole tree answers for no path.
@test "an index that has not read the whole tree answers for no path" {
  # No rebuild, and no reconcile before the answer: the index has read nothing.
  envelope="$(def_answer --no-reconcile)"
  printf '%s' "$envelope" | jq -e '.index.built == false'
  run intent_index_answers_for "$envelope" "src"
  [ "$status" -ne 0 ]
}

# Issue Ia8b69ff: a binary skip is counted and hides no path; a skip that hides
# text hides the paths it names, and every path once it counts more than it
# names; an entry from an Intent older than 3.7.1 hides the path it names.
@test "a skip hides the paths it names, and a binary skip hides none" {
  printf 'PNG\0\1' > src/logo.png
  "$INTENT_BIN" index rebuild >/dev/null 2>&1
  # Past the fast path, so the rule itself decides.
  envelope="$("$INTENT_BIN" search kestrel --json | jq -c '.index.complete = false')"
  # The control: the binary is counted, and its entry names no path.
  printf '%s' "$envelope" | jq -e '.index.skipped | any(.reason == "binary" and .paths == [] and .paths_total > 0)'
  intent_index_answers_for "$envelope" "src"
  gap="$(printf '%s' "$envelope" | jq -c '(.index.skipped[] | select(.reason == "binary")) |= (.reason = "unreadable" | .paths = ["src/logo.png"] | .paths_total = (.paths | length))')"
  run intent_index_answers_for "$gap" "src"
  [ "$status" -ne 0 ]
  intent_index_answers_for "$gap" "lib"
  cut="$(printf '%s' "$gap" | jq -c '(.index.skipped[] | select(.reason == "unreadable")) |= (.paths_total = (.paths | length) + 1)')"
  run intent_index_answers_for "$cut" "lib"
  [ "$status" -ne 0 ]
  older="$(printf '%s' "$envelope" | jq -c '.index.skipped = [{"path": "src/logo.png", "reason": "binary"}]')"
  run intent_index_answers_for "$older" "src"
  [ "$status" -ne 0 ]
  intent_index_answers_for "$older" "lib"
}
