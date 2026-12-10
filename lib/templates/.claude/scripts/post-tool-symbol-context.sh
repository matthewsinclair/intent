#!/usr/bin/env bash
#
# post-tool-symbol-context.sh -- Intent PostToolUse index advisory
#
# Purpose:
#   After a search whose pattern is one symbol, append what the index knows
#   about that symbol: where it is defined and where its name occurs, as source
#   spans. The search is the Grep tool, or a Bash command that runs exactly one
#   `grep`, `rg` or `git grep`. The search has already run and its
#   result stands; this only ever ADDS.
#
# Status:
#   ON IN EACH INTENT PROJECT. The settings template wires it on PostToolUse
#   with the matcher `Grep|Bash`, so a project runs it from its next
#   `intent claude upgrade --apply`. Until 2026-12-08 it was off by default,
#   and a project turned it on in its own settings. A
#   Claude must search source code with the index first, and this hook puts
#   the index's answer beside the answer of each grep for a name. A project
#   that also wires it in `.claude/settings.local.json` can remove that
#   stanza. Claude Code runs the hook once for each call either way.
#
# WHICH SEARCHES IT ANSWERS. The Grep tool, or a Bash command that runs one
# `grep`, `rg` or `git grep` for one name, which reads a file in the project
# that holds the name as a symbol. `search-request.bash`, beside this file,
# holds that reading, once, and the PreToolUse hook `pre-tool-index-first.sh`
# reads searches with it too. A grep of a log, of prose or of a git-ignored
# script looks for a word, so it gets nothing (I2f02b16). A grep of a file
# that calls the name gets the whole answer, the definition elsewhere
# included.
#
# Contract:
#   - Invoked by PostToolUse with the tool-use JSON on stdin.
#   - Exit 0 ALWAYS. It never blocks, never replaces, and its worst outcome is
#     saying nothing.
#   - The answer is printed as JSON, `hookSpecificOutput.additionalContext`.
#     PLAIN STDOUT NEVER REACHES THE MODEL, and this hook once
#     printed plain stdout. Driven 2026-09-16 with a headless session: a
#     PostToolUse hook that printed a nonce at exit 0 FIRED (its marker file was
#     written) and the model reported seeing nothing; the same nonce as
#     `additionalContext` was quoted back verbatim.
#
# WHY AN APPEND AND NOT A REDIRECT. A PreToolUse redirect would replace the
# model's own tool call before it sees any result, so it can be wrong in a way
# the model cannot detect. Intent does not ship one. This form shows a better
# answer after the fact; the worst it can do is be ignored. The PreToolUse hook
# that Intent ships only names the index question, and the search still runs.
#
# TWO THINGS IT WILL NOT DO, each a way the rule could be lost:
#
#   1. IT APPENDS NOTHING WHEN THE INDEX CANNOT ANSWER FOR THE PATHS INVOLVED.
#      Not `index.complete`: see `index-freshness.bash` for why that field is
#      the WHOLE index's claim and not this rule. One function, so no second
#      reading of *can the index answer this* can grow beside it.
#   2. IT DOES NOT RECONCILE. `--context` answers from the index as it stands and
#      never walks the tree, so a hook on every Grep cannot turn into a repository
#      walk on every Grep. Staleness is not hidden by that: it is exactly what
#      condition 1 reads.
#
# AT MOST `CONTEXT_ROWS_MAX` ROWS. Its text goes into the session's context
# after each grep for a name, so it adds only what the grep's reader can use
# (2026-12-08: a grep for `commit` in a file outside the tree, and
# `intent wb show vc | grep commit`, each added the whole answer for `commit`;
# `search-request.bash` now declines both). A common name has many references.
# The definitions come first, so the cap cuts references before definitions.
# When rows are left out, the last line says how many. The header names the
# command that lists them all.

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
search_reach_names || exit 0

answer="$(cd "$project_dir" && intent search --context "$symbol" --json 2>/dev/null || true)"
[ -z "$answer" ] && exit 0

# shellcheck source=/dev/null
. "$scripts_dir/index-freshness.bash" 2>/dev/null || exit 0

# **THE PATHS INVOLVED ARE THE PATHS THIS WOULD APPEND, NOT THE PATHS THE GREP
# SEARCHED, AND THE FIRST BUILD OF THIS HOOK HAD IT WRONG.** It read the grep's
# own `path` scope, so a grep confined to `docs/` passed the freshness gate on
# the strength of `docs/` being clean -- and then appended two hits in a
# `src/lib.rs` that had moved underneath the index, spans already dropped. The
# subject of *complete for the paths involved* is whatever the appended answer
# NAMES. That is the difference between this hook and a redirect, which would
# REPLACE the grep and whose paths involved really are the ones the pattern
# would have reached -- which is why the shared predicate takes the prefix as an
# argument instead of deciding the subject for its callers.
#
# **ALL OR NOTHING, PER ANSWER.** One stale path among the hits silences the
# whole append rather than dropping that hit: a partial answer that did not say
# it was partial is a silent subset, which is the defect class this estate names
# most often.
while IFS= read -r hit_path; do
  [ -n "$hit_path" ] || continue
  intent_index_answers_for "$answer" "$hit_path" || exit 0
done <<EOF
$(printf '%s' "$answer" | jq -r '[.groups[]? | .hits[]? | .path] | unique | .[]' 2>/dev/null || true)
EOF

# Limit 2: the most rows that the hook adds.
CONTEXT_ROWS_MAX=10

# The definitions first, then the cap, then one line for the rows left out.
rows="$(printf '%s' "$answer" | jq -r --argjson max "$CONTEXT_ROWS_MAX" '
  [ .groups[]? | .hits[]? ] as $hits
  | ([ $hits[] | select(.kind == "def") ] + [ $hits[] | select(.kind != "def") ]) as $rows
  | if ($rows | length) == 0 then empty
    else
      ( $rows[:$max][]
        | .path
          + ( if .span then ":" + (.span.start_line | tostring) else "" end )
          + "  " + .kind ),
      ( ($rows | length) - $max
        | select(. > 0)
        | "\(.) more \(if . == 1 then "row" else "rows" end)." )
    end
' 2>/dev/null || true)"
[ -z "$rows" ] && exit 0

# The backticks are markdown for the reader, so the header is assembled first
# rather than written into a format string where they read as substitution.
header="Intent index, from \`intent search --context $symbol\`:"
jq -n --arg context "$(printf '%s\n%s' "$header" "$rows")" \
  '{hookSpecificOutput: {hookEventName: "PostToolUse", additionalContext: $context}}'
exit 0
