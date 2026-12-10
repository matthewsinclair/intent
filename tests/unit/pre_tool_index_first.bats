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

# The same, with the include globs that the reader read.
read_globs() {
  CLAUDE_PROJECT_DIR="$PROJ" bash -c '
    . "$1"
    search_request "$2" || { echo "declined"; exit 0; }
    printf "symbol=%s reach=%s globs=%s\n" "$symbol" "${search_reach[*]}" "${search_globs[*]}"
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

# I2f02b16: a grep of a log, of prose or of a git-ignored file looks for a word.
# The name is defined in src/lib.rs, and the hook is silent for each of them.
# The index reads .gitignore only in a git repository, so the project is one.
@test "a search of files that hold no symbol of the name gets no line" {
  git init -q .
  printf 'tmp/\n' > .gitignore
  mkdir -p tmp docs
  printf 'pub fn kestrel() {}\n' > tmp/scratch.rs
  printf 'kestrel seen at 09:00\n' > notes.log
  printf '# Notes\n\nThe kestrel flies.\n' > docs/notes.md
  "$INTENT_BIN" index rebuild >/dev/null 2>&1
  fake_rg_type_list "${TEST_TEMP_DIR}/fake-rg"
  # The control first: each search of the source gets the line, so each
  # silence below is the rule and not a hook that never speaks.
  for cmd in 'grep -n kestrel src/lib.rs' 'grep -rn --include=*.rs kestrel .' 'rg -g *.rs kestrel' 'rg -t rust kestrel'; do
    run fire "{\"tool_name\":\"Bash\",\"tool_input\":{\"command\":\"$cmd\"},\"cwd\":\"$PROJ\"}"
    [ -n "$output" ] || { echo "not answered: $cmd"; return 1; }
  done
  run fire "{\"tool_name\":\"Grep\",\"tool_input\":{\"pattern\":\"kestrel\",\"type\":\"rust\"},\"cwd\":\"$PROJ\"}"
  [ -n "$output" ] || { echo "not answered: a Grep call with the rust type"; return 1; }
  # A type that the table does not name is a reach that the reader cannot
  # follow, so it is silent too.
  for cmd in 'grep -n kestrel notes.log' 'grep -rn kestrel docs' 'grep -rn --include=*.md kestrel .' 'rg -g *.md kestrel' 'grep -n kestrel tmp/scratch.rs' 'rg -t md kestrel' 'rg --type=log kestrel' 'rg --type md kestrel' 'rg -t nosuch kestrel'; do
    run fire "{\"tool_name\":\"Bash\",\"tool_input\":{\"command\":\"$cmd\"},\"cwd\":\"$PROJ\"}"
    [ "$status" -eq 0 ]
    [ -z "$output" ] || { echo "answered, should be silent: $cmd -> $output"; return 1; }
  done
  for input in '"glob":"*.md"' '"type":"md"'; do
    run fire "{\"tool_name\":\"Grep\",\"tool_input\":{\"pattern\":\"kestrel\",$input},\"cwd\":\"$PROJ\"}"
    [ "$status" -eq 0 ]
    [ -z "$output" ] || { echo "answered a Grep call with $input: $output"; return 1; }
  done
}

@test "the reader reads the include glob and the file type of a grep, an rg and a Grep call" {
  fake_rg_type_list "${TEST_TEMP_DIR}/fake-rg"
  for cmd in 'grep -rn --include=*.rs kestrel src' 'grep -rn --include *.rs kestrel src' 'rg -g *.rs kestrel src' 'rg --glob=*.rs kestrel src' 'rg -g !*.md -g *.rs kestrel src' 'rg -t rust kestrel src' 'rg -trust kestrel src' 'rg --type=rust kestrel src' 'rg --type rust kestrel src' 'rg -T md -t rust kestrel src'; do
    run read_globs "{\"tool_name\":\"Bash\",\"tool_input\":{\"command\":\"$cmd\"},\"cwd\":\"$PROJ\"}"
    [ "$output" = "symbol=kestrel reach=src globs=*.rs" ] || { echo "$cmd -> $output"; return 1; }
  done
  for input in '"glob":"*.rs"' '"type":"rust"'; do
    run read_globs "{\"tool_name\":\"Grep\",\"tool_input\":{\"pattern\":\"kestrel\",\"path\":\"src\",$input},\"cwd\":\"$PROJ\"}"
    [ "$output" = "symbol=kestrel reach=src globs=*.rs" ] || { echo "Grep $input -> $output"; return 1; }
  done
  run read_globs "{\"tool_name\":\"Bash\",\"tool_input\":{\"command\":\"rg -t md kestrel src\"},\"cwd\":\"$PROJ\"}"
  [ "$output" = "symbol=kestrel reach=src globs=*.markdown *.md" ]
  run read_globs "{\"tool_name\":\"Bash\",\"tool_input\":{\"command\":\"rg -t nosuch kestrel src\"},\"cwd\":\"$PROJ\"}"
  [ "$output" = "declined" ]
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

# HOLD 50, THE REFUSE MODE (hv decision 179): a trial that ships off. The
# payloads below are built with jq, because their patterns hold quotes and
# backslashes.
bash_payload() {
  jq -cn --arg c "$1" --arg d "$PROJ" '{tool_name: "Bash", tool_input: {command: $c}, cwd: $d}'
}

fire_refuse() {
  printf '%s' "$1" | CLAUDE_PROJECT_DIR="$PROJ" INTENT_INDEX_FIRST=refuse bash "$SCRIPT"
}

# The names that the reader's names mode reads from one Bash command.
names_of() {
  CLAUDE_PROJECT_DIR="$PROJ" bash -c '
    . "$1"
    search_request "$2" names || { echo "declined"; exit 0; }
    printf "%s\n" "${search_names[*]}"
  ' reader "$READER" "$(bash_payload "$1")"
}

@test "the names mode reads one name or several, and declines a part that is not a name" {
  local cmd want got
  while IFS=$'\t' read -r cmd want; do
    got="$(names_of "$cmd")"
    [ "$got" = "$want" ] || fail "$cmd -> $got, not $want"
  done <<'EOF'
grep -n kestrel src	kestrel
grep -n 'kestrel\|caller' src	kestrel caller
grep -n '\(kestrel\|caller\)' src	kestrel caller
grep -nE 'kestrel|caller' src	kestrel caller
rg 'kestrel|caller' src	kestrel caller
grep -e kestrel -e caller src	kestrel caller
grep -n 'kestrel\|kestrel' src	kestrel
grep -n 'kestrel|caller' src	declined
grep -nE 'kestrel\|caller' src	declined
grep -e kestrel -e 'kes.el' src	declined
EOF
}

@test "the refuse mode ships off: without the switch a search gets the line and no decision" {
  run fire "$(bash_payload 'grep -rn kestrel src')"
  [ "$status" -eq 0 ]
  printf '%s' "$output" | jq -e '(.hookSpecificOutput | has("permissionDecision") | not) and (.hookSpecificOutput.additionalContext | contains("kestrel"))'
  # The hint reads one name, so a search for two gets nothing.
  run fire "$(bash_payload "grep -rn 'kestrel\|caller' src")"
  [ "$status" -eq 0 ]
  [ -z "$output" ] || fail "the hint answered a search for two names: $output"
}

@test "the refuse mode denies a search for names that the index defines, and names the question for each" {
  run fire_refuse "$(bash_payload "grep -rn 'kestrel\|caller' src")"
  [ "$status" -eq 0 ]
  printf '%s' "$output" | jq -e '.hookSpecificOutput.hookEventName == "PreToolUse" and .hookSpecificOutput.permissionDecision == "deny"'
  printf '%s' "$output" | jq -e '.hookSpecificOutput.permissionDecisionReason | contains("kind def and query kestrel") and contains("kind def and query caller")'
  run fire_refuse "{\"tool_name\":\"Grep\",\"tool_input\":{\"pattern\":\"kestrel\"},\"cwd\":\"$PROJ\"}"
  [ "$status" -eq 0 ]
  printf '%s' "$output" | jq -e '.hookSpecificOutput.permissionDecision == "deny"'
}

@test "the refuse mode denies nothing that the index cannot answer for" {
  # The control first: the same search is denied, so each silence below is the
  # rule and not a mode that never denies.
  run fire_refuse "$(bash_payload 'grep -rn kestrel src')"
  printf '%s' "$output" | jq -e '.hookSpecificOutput.permissionDecision == "deny"'
  printf 'kestrel seen at 09:00\n' > notes.log
  fake_rg_type_list "${TEST_TEMP_DIR}/fake-rg"
  local cmd
  for cmd in "grep -rn 'kestrel\|pelican' src" 'grep -n kestrel notes.log' "grep -rn 'kes.*el' src" "grep -rn 'kestrel|caller' src" "rg -t log 'kestrel|caller'" 'rg -t nosuch kestrel src'; do
    run fire_refuse "$(bash_payload "$cmd")"
    [ "$status" -eq 0 ]
    [ -z "$output" ] || fail "denied or answered, should be silent: $cmd -> $output"
  done
  # An index that cannot answer for the path that the search reads.
  watched
  move_the_file
  run fire_refuse "$(bash_payload 'grep -rn kestrel src')"
  [ "$status" -eq 0 ]
  [ -z "$output" ] || fail "denied a search of a moved file: $output"
}
