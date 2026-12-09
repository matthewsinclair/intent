#!/usr/bin/env bats
# AT-9f8c7406.2: lib/templates/.claude/scripts/pre-tool-index-first.sh and
# lib/templates/.claude/scripts/search-request.bash
#
# The PreToolUse hook that names the index question before a search for one
# name, and the shared reader that both index hooks use. One arm for each
# obligation: the reader reads a Grep call and a Bash grep, rg and git grep for
# one name, and declines a command with no grep word and one over its length
# bound; through the door, the line is `additionalContext` with no
# `permissionDecision`, the hook is silent when the index cannot answer for the
# path, and it exits 0 on bad input; the shipped settings wire it.
#
# A REAL INDEX, AS IN post_tool_symbol_context.bats: a fixture envelope would
# test this file's jq and nothing about what the envelope carries.

load "../lib/test_helper.bash"

SCRIPTS="${INTENT_PROJECT_ROOT}/lib/templates/.claude/scripts"
SCRIPT="${SCRIPTS}/pre-tool-index-first.sh"
READER="${SCRIPTS}/search-request.bash"

# The built binary goes first on PATH, because the hook resolves `intent` off
# PATH, as it does when the install serves it.
setup() {
  TEST_TEMP_DIR="$(mktemp -d /tmp/intent-test-idxfirst-XXXXXX)"
  export HOME="${TEST_TEMP_DIR}/home"
  mkdir -p "$HOME"
  export PATH="$(dirname "$INTENT_BIN"):$PATH"
  PROJ="${TEST_TEMP_DIR}/proj"
  mkdir -p "$PROJ/src"
  cd "$PROJ" || exit 1
  "$INTENT_BIN" init IdxFirst >/dev/null 2>&1
  "$INTENT_BIN" lang init rust >/dev/null 2>&1
  printf 'pub fn kestrel(a: u32, _b: u32) -> u32 { a }\n\npub fn caller() -> u32 { kestrel(1, 2) }\n' > src/lib.rs
  "$INTENT_BIN" index rebuild >/dev/null 2>&1
}

teardown() {
  if [ -d "${TEST_TEMP_DIR}" ]; then
    cd "${INTENT_PROJECT_ROOT}" || exit 1
    rm -rf "${TEST_TEMP_DIR}"
  fi
}

# Feed the hook one PreToolUse payload.
fire() {
  printf '%s' "$1" | CLAUDE_PROJECT_DIR="$PROJ" bash "$SCRIPT"
}

# Read one payload with the shared reader, and print what it set.
read_request() {
  CLAUDE_PROJECT_DIR="$PROJ" bash -c '
    . "$1"
    search_request "$2" || { echo "declined"; exit 0; }
    printf "symbol=%s reach=%s\n" "$symbol" "${search_reach[*]}"
  ' reader "$READER" "$1"
}

# A watched project's search answers from the index as it stands, so a file
# moved underneath it is named as stale. The shim gives the hook's search that
# answer through the CLI's own `--no-reconcile`, with no daemon.
watched() {
  local shim="${TEST_TEMP_DIR}/watched-bin"
  mkdir -p "$shim"
  cat > "$shim/intent" <<EOS
#!/usr/bin/env bash
if [ "\$1" = "search" ]; then exec "$INTENT_BIN" "\$@" --no-reconcile; fi
exec "$INTENT_BIN" "\$@"
EOS
  chmod +x "$shim/intent"
  export PATH="$shim:$PATH"
}

move_the_file() {
  printf 'pub fn kestrel(a: u32, _b: u32) -> u32 { a }\n\npub fn caller() -> u32 { kestrel(1, 2) }\n\n// moved underneath the index\n' > "$PROJ/src/lib.rs"
}

@test "the hook and the reader parse, and the reader is NOT a hook" {
  bash -n "$SCRIPT"
  bash -n "$READER"
  [ ! -f "${SCRIPTS}/search-request.sh" ]
  run "$INTENT_BIN" claude hook search-request
  [ "$status" -ne 0 ]
}

@test "the reader reads a Grep call for one name" {
  run read_request "{\"tool_name\":\"Grep\",\"tool_input\":{\"pattern\":\"kestrel\",\"path\":\"src\"},\"cwd\":\"$PROJ\"}"
  [ "$output" = "symbol=kestrel reach=src" ]
}

@test "the reader reads a Bash grep, rg and git grep for one name" {
  for cmd in 'grep -rn kestrel src' 'rg kestrel src' 'git grep -n kestrel -- src'; do
    run read_request "{\"tool_name\":\"Bash\",\"tool_input\":{\"command\":\"$cmd\"},\"cwd\":\"$PROJ\"}"
    [ "$output" = "symbol=kestrel reach=src" ] || { echo "$cmd -> $output"; return 1; }
  done
}

@test "the reader declines a command with no grep word, and one over its length bound" {
  run read_request "{\"tool_name\":\"Bash\",\"tool_input\":{\"command\":\"ls src\"},\"cwd\":\"$PROJ\"}"
  [ "$output" = "declined" ]
  long="src/$(printf 'a%.0s' $(seq 1 600))"
  run read_request "{\"tool_name\":\"Bash\",\"tool_input\":{\"command\":\"grep -rn kestrel $long\"},\"cwd\":\"$PROJ\"}"
  [ "$output" = "declined" ]
}

@test "the line is additionalContext with no permissionDecision" {
  run fire "{\"tool_name\":\"Grep\",\"tool_input\":{\"pattern\":\"kestrel\"},\"cwd\":\"$PROJ\"}"
  [ "$status" -eq 0 ]
  printf '%s' "$output" | jq -e '.hookSpecificOutput.hookEventName == "PreToolUse"'
  printf '%s' "$output" | jq -e '.hookSpecificOutput.additionalContext | contains("Ask intent_search with kind def and query kestrel.")'
  printf '%s' "$output" | jq -e '(.hookSpecificOutput | has("permissionDecision") | not) and (has("decision") | not)'
}

@test "a Bash grep, rg and git grep for one name get the line" {
  for cmd in 'grep -rn kestrel src' 'rg kestrel src' 'git grep -n kestrel'; do
    run fire "{\"tool_name\":\"Bash\",\"tool_input\":{\"command\":\"$cmd\"},\"cwd\":\"$PROJ\"}"
    [ "$status" -eq 0 ]
    printf '%s' "$output" | jq -e '.hookSpecificOutput.additionalContext | contains("kestrel")' \
      || { echo "no line: $cmd -> $output"; return 1; }
  done
}

@test "a name with no definition in the index gets no line" {
  run fire "{\"tool_name\":\"Grep\",\"tool_input\":{\"pattern\":\"pelican\"},\"cwd\":\"$PROJ\"}"
  [ "$status" -eq 0 ]
  [ -z "$output" ]
}

@test "it is silent when the index cannot answer for the path that the search reads" {
  # The control first: the same payload gets the line while the index is
  # current, so the silence below is the freshness rule.
  watched
  run fire "{\"tool_name\":\"Bash\",\"tool_input\":{\"command\":\"grep -rn kestrel src\"},\"cwd\":\"$PROJ\"}"
  [ -n "$output" ]
  move_the_file
  run fire "{\"tool_name\":\"Bash\",\"tool_input\":{\"command\":\"grep -rn kestrel src\"},\"cwd\":\"$PROJ\"}"
  [ "$status" -eq 0 ]
  [ -z "$output" ]
}

@test "it exits 0 and prints nothing on bad input" {
  for payload in 'not json' '{}' '{"tool_name":"Bash"}' '{"tool_name":"Read","tool_input":{"pattern":"kestrel"}}'; do
    run fire "$payload"
    [ "$status" -eq 0 ] || { echo "status $status for: $payload"; return 1; }
    [ -z "$output" ] || { echo "spoke for: $payload -> $output"; return 1; }
  done
}

@test "the shipped settings wire it on PreToolUse for Grep and Bash" {
  jq -e '.hooks.PreToolUse[] | select(.matcher == "Grep|Bash") | .hooks[] | select(.command == "intent claude hook pre-tool-index-first")' \
    "${INTENT_PROJECT_ROOT}/lib/templates/.claude/settings.json"
}
