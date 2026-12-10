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
# THE REFUSE MODE, A TRIAL THAT SHIPS OFF (hv decision 179). With
# `INTENT_INDEX_FIRST=refuse` in the hook's environment, eg in the `env` of a
# project's `.claude/settings.local.json`, the hook denies a search for names
# that the index defines, one name or several, and its reason names the index
# question for each name. The search does not run. Without that value, the hook
# only adds its line. The Desk trials the refuse mode on Intent and measures
# it, and it turns on by default only on hv's word after the trial.
#
# Contract:
#   - Invoked by PreToolUse with the tool-use JSON on stdin.
#   - Exit 0 ALWAYS. Without the refuse mode it prints no `permissionDecision`:
#     it never blocks, never allows and never asks, and the permission rules
#     that apply to the call apply unchanged. Its worst outcome is saying
#     nothing.
#   - In the refuse mode, it prints `permissionDecision: deny` only when all
#     four conditions below hold for each name. In every other case it prints
#     nothing, so an `intent` that fails or cannot answer never blocks a search.
#   - The line is printed as JSON, `hookSpecificOutput.additionalContext`,
#     because plain stdout never reaches the model (see the PostToolUse hook).
#     A denial's reason is `permissionDecisionReason`, which the model reads.
#
# WHEN IT SPEAKS. All four must hold for each name, or it prints nothing:
#
#   1. `search_request` (`search-request.bash`, the reading that the PostToolUse
#      hook uses too) reads the call as one search for one name that reads a
#      file in the project. In the refuse mode it reads one search for several
#      names too (its `names` mode).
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
# `intent` nothing until the call is a search for names.

set -u

# Belt-and-braces: regardless of what happens below, exit 0. A denial is a
# decision in the JSON, never an exit code.
trap 'exit 0' EXIT

command -v jq >/dev/null 2>&1 || exit 0
command -v intent >/dev/null 2>&1 || exit 0
[ -t 0 ] && exit 0

payload="$(cat)"
[ -z "$payload" ] && exit 0

# The switch. Any value other than `refuse`, or none, is the hint.
mode=hint
[ "${INTENT_INDEX_FIRST:-}" = refuse ] && mode=refuse

scripts_dir="${BASH_SOURCE[0]%/*}"
# shellcheck source=/dev/null
. "$scripts_dir/search-request.bash" 2>/dev/null || exit 0
# shellcheck source=/dev/null
. "$scripts_dir/index-freshness.bash" 2>/dev/null || exit 0

# Condition 1: one search for one name, or in the refuse mode for names.
if [ "$mode" = refuse ]; then
  search_request "$payload" names || exit 0
else
  search_request "$payload" || exit 0
fi

# Conditions 2 to 4, for each name. The hint mode reads one name.
for name in "${search_names[@]}"; do
  # Condition 2: the files that the search reads hold the name as a symbol.
  search_reach_names "$name" || exit 0

  answer="$(cd "$project_dir" && intent search --kind def "$name" --json 2>/dev/null || true)"
  [ -z "$answer" ] && exit 0

  # Condition 3: the index holds a definition of the name.
  printf '%s' "$answer" | jq -e '[.groups[]? | .hits[]? | select(.kind == "def")] | length > 0' >/dev/null 2>&1 || exit 0

  # Condition 4: the index answers for each path that the search reads.
  for reach in "${search_reach[@]}"; do
    intent_index_answers_for "$answer" "$reach" || exit 0
  done
done

if [ "$mode" = hint ]; then
  line="Intent index: \`$symbol\` is defined in the index. Ask intent_search with kind def and query $symbol."
  jq -n --arg context "$line" \
    '{hookSpecificOutput: {hookEventName: "PreToolUse", additionalContext: $context}}'
  exit 0
fi

# The refuse mode: one question for each name, in the order the search gave.
names=""
questions=""
count=0
for name in "${search_names[@]}"; do
  count=$((count + 1))
  if [ "$count" -eq 1 ]; then
    names="\`$name\`"
    questions="kind def and query $name"
  else
    names="$names, \`$name\`"
    questions="$questions; then with kind def and query $name"
  fi
done
reason="Intent index: refused, because the index defines each name that this search looks for ($names) and answers for the files that it reads. INTENT_INDEX_FIRST=refuse turns this trial on. Ask intent_search with $questions. Ask with context and a name for its definition and the places that call it."
jq -n --arg reason "$reason" \
  '{hookSpecificOutput: {hookEventName: "PreToolUse", permissionDecision: "deny", permissionDecisionReason: $reason}}'
exit 0
