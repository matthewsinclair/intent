#!/usr/bin/env bats
# AT-24.4: lib/templates/.claude/scripts/post-tool-symbol-context.sh
#
# The PostToolUse hook that appends the index's structural answer for the symbol
# a grep pattern named. Its obligations, and one arm each: it appends the
# answer, it appends NOTHING when the index cannot answer for the paths that
# answer names, it never blocks, it adds nothing for a search that reads no file
# in the project, it adds at most the rows its cap allows, and the shipped
# settings wire it.
#
# THE FRESHNESS ARMS DRIVE A REAL INDEX RATHER THAN A FIXTURE ENVELOPE. A hand
# written JSON blob would test this file's jq and nothing about whether the
# envelope really carries what the rule reads -- which is the shape that let the
# search envelope ship write-only for as long as nothing read it back.

load "../lib/test_helper.bash"

SCRIPT="${INTENT_PROJECT_ROOT}/lib/templates/.claude/scripts/post-tool-symbol-context.sh"

# **THE BINARY UNDER TEST IS THE ONE THE HELPER NAMES, AND IT IS PUT ON `PATH`
# RATHER THAN CALLED BY PATH.** The hook is served from the install and resolves
# `intent` off `PATH` by design -- that is how a hook fix reaches every project
# through the installed Intent -- so a test that handed it an absolute path
# would be driving a different resolution from the shipped one. Prepending the
# built binary's own directory is what makes the hook run THIS build.
setup() {
  TEST_TEMP_DIR="$(mktemp -d /tmp/intent-test-symctx-XXXXXX)"
  export HOME="${TEST_TEMP_DIR}/home"
  mkdir -p "$HOME"
  export PATH="$(dirname "$INTENT_BIN"):$PATH"
  PROJ="${TEST_TEMP_DIR}/proj"
  mkdir -p "$PROJ/src"
  cd "$PROJ" || exit 1
  "$INTENT_BIN" init SymCtx >/dev/null 2>&1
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

# Feed the hook one PostToolUse payload.
fire() {
  printf '%s' "$1" | CLAUDE_PROJECT_DIR="$PROJ" bash "$SCRIPT"
}

# **A STALE INDEX THE WAY A WATCHED PROJECT HAS ONE.** Where intentd watches a
# project, `intent search` leaves the reconcile to the watcher and answers from
# the index as it stands, saying `reconciled: false` and naming what moved;
# everywhere else it reconciles first and cannot answer stale. A shim first on
# `PATH` makes the hook's search answer as the watched case does, through the
# CLI's own `--no-reconcile`, so the gate's silence is driven without a daemon.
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

# The file rewritten under the index the setup built.
move_the_file() {
  printf 'pub fn kestrel(a: u32, _b: u32) -> u32 { a }\n\npub fn caller() -> u32 { kestrel(1, 2) }\n\n// moved underneath the index\n' > "$PROJ/src/lib.rs"
}

@test "the hook exists and shellcheck-clean bash parses it" {
  [ -f "$SCRIPT" ]
  bash -n "$SCRIPT"
}

@test "the sourced freshness predicate is NOT a hook" {
  # `hook_compat.rs` reads every *.sh in the scripts directory as a shipped hook
  # name, so the shared library carries a different extension. If it is ever
  # renamed to .sh this goes red before the Rust guard does.
  [ -f "${INTENT_PROJECT_ROOT}/lib/templates/.claude/scripts/index-freshness.bash" ]
  [ ! -f "${INTENT_PROJECT_ROOT}/lib/templates/.claude/scripts/index-freshness.sh" ]
  run "$INTENT_BIN" claude hook index-freshness
  [ "$status" -ne 0 ]
}

@test "a symbol-shaped pattern gets the index's definition and references" {
  run fire '{"tool_name":"Grep","tool_input":{"pattern":"kestrel"}}'
  [ "$status" -eq 0 ]
  [[ "$output" == *"src/lib.rs"* ]]
  [[ "$output" == *"def"* ]]
  [[ "$output" == *"ref"* ]]
}

@test "the answer is additionalContext, the one PostToolUse output the model receives" {
  # Issue 0427, driven: exit-0 plain stdout from a PostToolUse hook is never
  # shown to the model, so an answer printed that way is an answer nobody reads.
  run fire '{"tool_name":"Grep","tool_input":{"pattern":"kestrel"}}'
  [ "$status" -eq 0 ]
  printf '%s' "$output" | jq -e '.hookSpecificOutput.hookEventName == "PostToolUse"'
  printf '%s' "$output" | jq -e '.hookSpecificOutput.additionalContext | contains("src/lib.rs")'
}

# ST4ef9a52 AT-c1952b57.5: a Bash command that runs one search for one name is answered,
# also after cd, in a subshell and after command.
@test "a Bash command running one search for a symbol is answered" {
  for cmd in \
    'git grep -n kestrel' \
    'grep -rnw kestrel src 2>/dev/null | head -20' \
    'rg \"\\bkestrel\\b\" src' \
    'cd src && git -C . grep -e kestrel -- .' \
    '( cd src && command grep -n kestrel lib.rs )'; do
    run fire "{\"tool_name\":\"Bash\",\"tool_input\":{\"command\":\"$cmd\"}}"
    [ "$status" -eq 0 ]
    printf '%s' "$output" | jq -e '.hookSpecificOutput.additionalContext | contains("src/lib.rs")' \
      || { echo "not answered: $cmd -> $output"; return 1; }
  done
}

# ST4ef9a52 AT-c1952b57.6: a Bash command that is not one search for one name adds nothing,
# also when a second command follows on a new line.
@test "a Bash command is silent unless it is one search with one symbol" {
  # The control first: the same hook answers a plain one-symbol grep here, so the
  # silences below are the rule and not a hook that never speaks for Bash.
  run fire '{"tool_name":"Bash","tool_input":{"command":"grep -rn kestrel src"}}'
  [ -n "$output" ]
  for cmd in \
    'grep -rn \"kes.*el(\" src' \
    'grep -e kestrel -e caller src' \
    'grep -rn kestrel src; git grep caller' \
    'grep -rn kestrel src\ngit grep caller' \
    'grep -r kestrel src | grep -v test' \
    'grep -f patterns.txt src' \
    'grep $(echo kestrel) src' \
    'echo kestrel'; do
    run fire "{\"tool_name\":\"Bash\",\"tool_input\":{\"command\":\"$cmd\"}}"
    [ "$status" -eq 0 ]
    [ -z "$output" ] || { echo "answered, should be silent: $cmd -> $output"; return 1; }
  done
}

@test "a Bash command over the length bound is silent even when it is one symbol search" {
  # The bound exists because the recogniser's walk is quadratic and the hook runs
  # on every Bash call. The control answers; the only difference below is length:
  # each `./` names the same file again.
  run fire '{"tool_name":"Bash","tool_input":{"command":"grep -rn kestrel src/lib.rs"}}'
  [ -n "$output" ]
  long="src/$(printf './%.0s' $(seq 1 300))lib.rs"
  run fire "{\"tool_name\":\"Bash\",\"tool_input\":{\"command\":\"grep -rn kestrel $long\"}}"
  [ "$status" -eq 0 ]
  [ -z "$output" ]
}

@test "word anchors around the symbol are still a symbol" {
  run fire '{"tool_name":"Grep","tool_input":{"pattern":"\\bkestrel\\b"}}'
  [ "$status" -eq 0 ]
  [[ "$output" == *"src/lib.rs"* ]]
}

@test "a pattern that is not one identifier is never answered" {
  run fire '{"tool_name":"Grep","tool_input":{"pattern":"kes.*el\\("}}'
  [ "$status" -eq 0 ]
  [ -z "$output" ]
}

@test "a tool that is not Grep or Bash is never answered" {
  run fire '{"tool_name":"Read","tool_input":{"pattern":"kestrel"}}'
  [ "$status" -eq 0 ]
  [ -z "$output" ]
}

@test "a symbol the index does not hold appends nothing" {
  run fire '{"tool_name":"Grep","tool_input":{"pattern":"pelican"}}'
  [ "$status" -eq 0 ]
  [ -z "$output" ]
}

@test "a search that reconciles first answers for a moved file, so the hook speaks" {
  # Where no daemon watches, the hook's search reconciles the index before it
  # answers, so a file moved under the index is read again and the answer is
  # current: the hook appends it, and the stale-path gate has nothing to hold.
  move_the_file
  run fire '{"tool_name":"Grep","tool_input":{"pattern":"kestrel"}}'
  [ "$status" -eq 0 ]
  [ -n "$output" ]
}

@test "it appends NOTHING once a path in its own answer has moved" {
  # The control first: the same payload answers while the index is current, so a
  # silence below is the freshness rule and not a hook that never spoke.
  watched
  run fire '{"tool_name":"Grep","tool_input":{"pattern":"kestrel"}}'
  [ -n "$output" ]

  move_the_file

  run fire '{"tool_name":"Grep","tool_input":{"pattern":"kestrel"}}'
  [ "$status" -eq 0 ]
  [ -z "$output" ]

  # And it speaks again once the index has caught up, so the rule is a gate
  # rather than a one-way latch.
  "$INTENT_BIN" index rebuild >/dev/null 2>&1
  run fire '{"tool_name":"Grep","tool_input":{"pattern":"kestrel"}}'
  [ -n "$output" ]
}

@test "the grep's own scope does not excuse a stale path in the answer" {
  # THE DEFECT THE FIRST BUILD HAD. Gating on the paths the GREP searched let a
  # grep pass on the strength of its own paths being clean, and then append
  # hits in a src/ file that had moved. The subject of "complete for the paths
  # involved" is what the APPENDED ANSWER names. The grep here reads a file
  # that calls the name and has not moved, so it passes the gate on the files
  # that the search reads (I2f02b16), and its answer names the moved file.
  printf 'pub fn other() -> u32 { kestrel(3, 4) }\n' > src/other.rs
  "$INTENT_BIN" index rebuild >/dev/null 2>&1
  watched
  run fire '{"tool_name":"Grep","tool_input":{"pattern":"kestrel","path":"src/other.rs"}}'
  [ -n "$output" ] || fail "the control is not answered"
  move_the_file
  run fire '{"tool_name":"Grep","tool_input":{"pattern":"kestrel","path":"src/other.rs"}}'
  [ "$status" -eq 0 ]
  [ -z "$output" ]
}

# I2f02b16: a grep of a log, of prose or of a git-ignored file looks for a word.
# The name is defined in src/lib.rs, and the hook adds nothing for each of them.
# The index reads .gitignore only in a git repository, so the project is one.
@test "a search of files that hold no symbol of the name appends nothing" {
  git init -q .
  printf 'tmp/\n' > .gitignore
  mkdir -p tmp docs
  printf 'pub fn kestrel() {}\n' > tmp/scratch.rs
  printf 'kestrel seen at 09:00\n' > notes.log
  printf '# Notes\n\nThe kestrel flies.\n' > docs/notes.md
  "$INTENT_BIN" index rebuild >/dev/null 2>&1
  fake_rg_type_list "${TEST_TEMP_DIR}/fake-rg"
  local cmd input
  # The control first: each search of the source is answered, so each silence
  # below is the rule and not a hook that never speaks.
  for cmd in 'grep -n kestrel src/lib.rs' 'grep -rn --include=*.rs kestrel .' 'rg -g *.rs kestrel' 'rg -t rust kestrel'; do
    run fire "{\"tool_name\":\"Bash\",\"tool_input\":{\"command\":\"$cmd\"}}"
    [ -n "$output" ] || fail "not answered: $cmd"
  done
  run fire '{"tool_name":"Grep","tool_input":{"pattern":"kestrel","type":"rust"}}'
  [ -n "$output" ] || fail "not answered: a Grep call with the rust type"
  for cmd in 'grep -n kestrel notes.log' 'grep -rn kestrel docs' 'grep -rn --include=*.md kestrel .' 'rg -g *.md kestrel' 'grep -n kestrel tmp/scratch.rs' 'rg -t md kestrel' 'rg --type=log kestrel' 'rg -t nosuch kestrel'; do
    run fire "{\"tool_name\":\"Bash\",\"tool_input\":{\"command\":\"$cmd\"}}"
    [ "$status" -eq 0 ]
    [ -z "$output" ] || fail "answered, should be silent: $cmd -> $output"
  done
  for input in '"glob":"*.md"' '"type":"md"'; do
    run fire "{\"tool_name\":\"Grep\",\"tool_input\":{\"pattern\":\"kestrel\",$input}}"
    [ "$status" -eq 0 ]
    [ -z "$output" ] || fail "answered a Grep call with $input: $output"
  done
}

@test "a search of a file that calls the name gets the definition in another file" {
  # The gate reads the files that the search reads, and the answer does not:
  # the definition is what the reader of a call wants to find.
  printf 'pub fn other() -> u32 { kestrel(3, 4) }\n' > src/other.rs
  "$INTENT_BIN" index rebuild >/dev/null 2>&1
  run fire '{"tool_name":"Bash","tool_input":{"command":"grep -n kestrel src/other.rs"}}'
  [ "$status" -eq 0 ]
  printf '%s' "$output" | jq -r '.hookSpecificOutput.additionalContext' | grep -qE '^src/lib\.rs:[0-9]+  def$' \
    || fail "the definition in src/lib.rs is not in the answer: $output"
}

@test "it never blocks: exit 0 on rubbish, on no stdin payload, and outside a project" {
  run fire 'not json at all'
  [ "$status" -eq 0 ]

  run fire ''
  [ "$status" -eq 0 ]

  cd "$TEST_TEMP_DIR"
  run env CLAUDE_PROJECT_DIR="$TEST_TEMP_DIR" bash -c "printf '%s' '{\"tool_name\":\"Grep\",\"tool_input\":{\"pattern\":\"kestrel\"}}' | bash '$SCRIPT'"
  [ "$status" -eq 0 ]
}

# ST4ef9a52 AT-c1952b57.4: a search that reads no file in the project adds nothing: its paths,
# its cd or its git -C point outside the project, or a pipe feeds it.
@test "a search that reads no file in the project adds nothing" {
  # The control first: the same search of the project is answered, so each
  # silence below is the rule and not a hook that never speaks.
  run fire '{"tool_name":"Bash","tool_input":{"command":"grep -rn kestrel src"}}'
  [ -n "$output" ]
  local outside="${TEST_TEMP_DIR}/elsewhere" cmd payload
  for cmd in \
    "grep -rn kestrel $outside" \
    'grep -rn kestrel ../elsewhere ~/nowhere' \
    "cd $outside && grep -rn kestrel ." \
    "( cd $outside && command grep -rn kestrel . )" \
    "git -C $outside grep -n kestrel" \
    'cat src/lib.rs | grep -n kestrel' \
    'intent wb show vc |& grep kestrel'; do
    run fire "{\"tool_name\":\"Bash\",\"tool_input\":{\"command\":\"$cmd\"}}"
    [ "$status" -eq 0 ]
    [ -z "$output" ] || fail "answered, should be silent: $cmd -> $output"
  done
  for payload in \
    "{\"tool_name\":\"Grep\",\"tool_input\":{\"pattern\":\"kestrel\",\"path\":\"$outside\"}}" \
    "{\"tool_name\":\"Bash\",\"cwd\":\"$outside\",\"tool_input\":{\"command\":\"git grep -n kestrel\"}}"; do
    run fire "$payload"
    [ "$status" -eq 0 ]
    [ -z "$output" ] || fail "answered, should be silent: $payload -> $output"
  done
}

@test "a search that reads one file in the project is answered, whatever else it names" {
  local outside="${TEST_TEMP_DIR}/elsewhere" payload
  for payload in \
    "{\"tool_name\":\"Bash\",\"tool_input\":{\"command\":\"grep -rn kestrel $outside src\"}}" \
    "{\"tool_name\":\"Bash\",\"tool_input\":{\"command\":\"cd src && grep -n kestrel lib.rs | head -5\"}}" \
    "{\"tool_name\":\"Bash\",\"cwd\":\"$outside\",\"tool_input\":{\"command\":\"git -C $PROJ grep -n kestrel\"}}" \
    "{\"tool_name\":\"Grep\",\"cwd\":\"$outside\",\"tool_input\":{\"pattern\":\"kestrel\",\"path\":\"$PROJ/src\"}}"; do
    run fire "$payload"
    [ "$status" -eq 0 ]
    printf '%s' "$output" | jq -e '.hookSpecificOutput.additionalContext | contains("src/lib.rs")' >/dev/null \
      || fail "not answered: $payload -> $output"
  done
}

# ST4ef9a52 AT-c1952b57.3: the hook adds at most CONTEXT_ROWS_MAX rows, the definition first,
# and its last line counts the rows it left out and names the command that lists them.
@test "it adds at most the rows its cap allows, the definition first, and names the command for the rest" {
  local max total context
  max="$(sed -n 's/^CONTEXT_ROWS_MAX=\([0-9][0-9]*\)$/\1/p' "$SCRIPT")"
  [ -n "$max" ] || fail "the hook names no CONTEXT_ROWS_MAX"
  # The control: the setup's answer is under the cap, and says nothing is left out.
  run fire '{"tool_name":"Grep","tool_input":{"pattern":"kestrel"}}'
  [ -n "$output" ]
  [[ "$output" != *"more row"* ]] || fail "an answer under the cap says rows were left out: $output"
  # One more caller for each row that the cap allows, so the answer is longer than the cap.
  {
    printf 'pub fn many() -> u32 {\n'
    for _ in $(seq 1 "$max"); do printf '  kestrel(1, 2);\n'; done
    printf '  0\n}\n'
  } > src/many.rs
  "$INTENT_BIN" index rebuild >/dev/null 2>&1
  total="$("$INTENT_BIN" search --context kestrel --json | jq '[.groups[]?.hits[]?] | length')"
  [ "$total" -gt "$max" ] || fail "the index answers with $total rows, which the cap of $max does not cut"
  run fire '{"tool_name":"Grep","tool_input":{"pattern":"kestrel"}}'
  [ "$status" -eq 0 ]
  context="$(printf '%s' "$output" | jq -r '.hookSpecificOutput.additionalContext')"
  [ "$(printf '%s\n' "$context" | grep -cE '^[^ ]+:[0-9]+  [a-z]+$')" -eq "$max" ] || fail "not $max rows: $context"
  printf '%s\n' "$context" | sed -n 2p | grep -q '  def$' || fail "the first row is not the definition: $context"
  [[ "$context" == *"$((total - max)) more row"*"." ]] \
    || fail "the last line does not count the rows left out: $context"
  [[ "$context" == 'Intent index, from `intent search --context kestrel`:'* ]] \
    || fail "the header does not name the command: $context"
}

# ST4ef9a52 AT-c1952b57.1: the settings template wires the hook once, on PostToolUse for Grep and Bash.
@test "the shipped settings wire it once, on PostToolUse for Grep and Bash" {
  # **ON IN EACH INTENT PROJECT, BY DECISION** (ST4ef9a52, 2026-12-08). Before
  # that it shipped off, for each project to turn on. Its two limits keep its
  # text short: nothing for a search that reads no file in the project, and a
  # cap on its rows.
  run jq -e '[.hooks | to_entries[] | .key as $event | .value[] | .matcher as $matcher | .hooks[]
      | select(.command == "intent claude hook post-tool-symbol-context") | [$event, $matcher]]
    == [["PostToolUse", "Grep|Bash"]]' "${INTENT_PROJECT_ROOT}/lib/templates/.claude/settings.json"
  [ "$status" -eq 0 ]
}
