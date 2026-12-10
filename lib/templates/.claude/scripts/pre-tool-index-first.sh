#!/usr/bin/env bash
#
# pre-tool-index-first.sh: Intent PreToolUse index hint
#
# Purpose:
#   Before a search whose pattern is one name, add one line that names the
#   index question for that name, when the index holds a definition of it. The
#   search is the Grep tool, or a Bash command that runs one `grep`, `rg` or
#   `git grep`. The line goes into the model's context, and the search still
#   runs.
#
# Status:
#   ON IN EACH INTENT PROJECT. The settings template wires it on PreToolUse
#   with the matcher `Grep|Bash`, so a project runs it from its next
#   `intent claude upgrade --apply`.
#
# WHY BEFORE THE SEARCH TOO. The PostToolUse hook `post-tool-symbol-context.sh`
# adds the index's answer after a grep for a name. By then the grep has run.
# hv decision 160 measured how often a Claude greps for one name before it asks
# the index, and hv decision 173 builds this line so that the Claude reads the
# index question first.
#
# Contract:
#   - Invoked by PreToolUse with the tool-use JSON on stdin.
#   - Exit 0 ALWAYS, with no `permissionDecision`. It never blocks, never
#     allows and never asks: the permission rules that apply to the call apply
#     unchanged. Its worst outcome is saying nothing.
#   - The line is printed as JSON, `hookSpecificOutput.additionalContext`,
#     because plain stdout never reaches the model (see the PostToolUse hook).
#
# WHEN IT SPEAKS. All four must hold, or it prints nothing:
#
#   1. `search_request` (`search-request.bash`, the reading that the PostToolUse
#      hook uses too) reads the call as one search for one name that reads a
#      file in the project.
#   2. `search_reach_names` (the same file) finds the name as a symbol in a file
#      that the search reads. A grep of a log, of prose or of a git-ignored
#      script looks for a word, so a hint about the name in code is not
#      related to it (I2f02b16).
#   3. `intent search --kind def <name>` finds a definition of the name.
#   4. The index answers for every path in the project that the search reads
#      (`intent_index_answers_for`, `index-freshness.bash`). A hint to ask an
#      index that cannot answer for those paths would send the Claude to a
#      wrong or partial answer.
#
# IT RUNS BEFORE EACH BASH CALL, so it must be cheap when it does not speak.
# `bash_search` declines a command with no grep word, or one longer than
# `SEARCH_COMMAND_MAX_BYTES`, before it walks the command, and the hook asks
# `intent` nothing until the call is one search for one name.

set -u

# Belt-and-braces: regardless of what happens below, never block the tool call.
trap 'exit 0' EXIT

command -v jq >/dev/null 2>&1 || exit 0
command -v intent >/dev/null 2>&1 || exit 0
[ -t 0 ] && exit 0

payload="$(cat)"
[ -z "$payload" ] && exit 0

scripts_dir="${BASH_SOURCE[0]%/*}"
# shellcheck source=/dev/null
. "$scripts_dir/search-request.bash" 2>/dev/null || exit 0
search_request "$payload" || exit 0

# Condition 2: the files that the search reads hold the name as a symbol.
search_reach_names || exit 0

answer="$(cd "$project_dir" && intent search --kind def "$symbol" --json 2>/dev/null || true)"
[ -z "$answer" ] && exit 0

# Condition 3: the index holds a definition of the name.
printf '%s' "$answer" | jq -e '[.groups[]? | .hits[]? | select(.kind == "def")] | length > 0' >/dev/null 2>&1 || exit 0

# shellcheck source=/dev/null
. "$scripts_dir/index-freshness.bash" 2>/dev/null || exit 0

# Condition 4: the index answers for each path that the search reads.
for reach in "${search_reach[@]}"; do
  intent_index_answers_for "$answer" "$reach" || exit 0
done

line="Intent index: \`$symbol\` is defined in the index. Ask intent_search with kind def and query $symbol."
jq -n --arg context "$line" \
  '{hookSpecificOutput: {hookEventName: "PreToolUse", additionalContext: $context}}'
exit 0
