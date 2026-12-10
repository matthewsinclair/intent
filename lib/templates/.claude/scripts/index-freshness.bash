#!/usr/bin/env bash
#
# index-freshness.bash -- can the index answer for these paths?
#
# ONE FUNCTION, AND NO HOOK OWNS A FRESHNESS RULE OF ITS OWN. Both index hooks
# beside this file call it. The PostToolUse hook calls it with each path its
# answer names, and the PreToolUse hook calls it with each path the search
# reads. Same rule, and one implementation, so the two cannot drift.
#
# AND THE FIELD NAMED `complete` IS NOT THAT RULE, WHICH IS THE WHOLE REASON
# THIS FILE EXISTS. `index.complete` is the index having read the whole tree
# (`built`), `stale` being empty, no `skipped` entry leaving a gap (an oversized
# or unreadable file leaves one; a binary or a symlink does not) and, for a
# structural answer, no file listed under `unindexed` -- a claim about the
# question's WHOLE reach -- so ONE unreadable file anywhere in it makes it false
# for a query about a path nowhere near it. Read as the rule, it silences a hook
# that had a perfectly good answer, and the failure is invisible: a hook that
# says nothing looks exactly like a hook with nothing to say.
#
# The envelope already carries what the criteria actually ask for. `stale`, and
# the `paths` of each `unindexed` entry and of each `skipped` entry that leaves a
# gap, are lists of PATHS, so complete FOR THESE PATHS means no entry in any of
# them beneath them. Two facts refuse for every path, because no path list can
# clear them: an index that has not read the whole tree (`built: false`), and an
# entry that names fewer files than it counts (`paths_total`), whose other files
# could be anywhere. `complete` is kept as a fast path -- when it is true the
# index is built, nothing is stale, no skip leaves a gap and nothing is
# unindexed -- and never as the rule.
#
# A SKIP BY POLICY HIDES NO PATH. A binary file or a symlink holds no text a
# query could match, so a `skipped` entry for one counts its files and names
# none (issue Ia8b69ff), as Intent's SkipReason::leaves_a_gap rules, and any
# other reason, one this file does not know included, is a gap. An Intent
# older than 3.7.1 sent one `skipped` entry for each file, with its `path` and
# no `paths`, and such a path refuses beneath it, whatever its reason.
#
# NOT A HOOK, AND THE EXTENSION IS WHY. Every `*.sh` in this directory is a hook
# `intent claude hook <name>` can run. That rule is right and this file is not a
# hook, so it carries a different extension rather than being carved out of a
# population by a predicate -- a filtered exemption and an accident look
# identical to the filter.
#
# Sourced, never executed:
#   . "${BASH_SOURCE[0]%/*}/index-freshness.bash"

# intent_index_answers_for <envelope-json> <path-prefix>
#
# 0 when the index is complete for everything beneath <path-prefix>, 1 otherwise.
# An empty or `.` prefix asks about the whole project.
#
# REFUSES RATHER THAN GUESSES. An envelope this cannot read -- no `index` block,
# jq absent, malformed JSON -- returns 1, because the caller's question is *may I
# trust this*, and an unreadable answer is not a yes.
intent_index_answers_for() {
  local envelope="$1" prefix="${2:-}"

  command -v jq >/dev/null 2>&1 || return 1
  [ -n "$envelope" ] || return 1

  printf '%s' "$envelope" | jq -e 'has("index") and (.index | has("skipped") and has("stale"))' >/dev/null 2>&1 || return 1

  # An index that has not read the whole tree answers for no path. An envelope
  # from an Intent older than the field reads as built, as Intent's own wire
  # does. Not `.built // true`: jq's `//` replaces a `false` too.
  printf '%s' "$envelope" | jq -e '.index | (has("built") | not) or .built == true' >/dev/null 2>&1 || return 1

  # The fast path, and it is only ever a shortcut for the rule below: `complete`
  # is true exactly when the index is built, nothing is stale, no skip leaves a
  # gap and nothing is unindexed, so nothing the index should hold is missing
  # beneath any prefix.
  if printf '%s' "$envelope" | jq -e '.index.complete == true' >/dev/null 2>&1; then
    return 0
  fi

  case "$prefix" in
    ""|".") prefix="" ;;
    */) prefix="${prefix%/}" ;;
  esac

  # A path is BENEATH the prefix when it equals it or continues it after a `/`.
  # Compared as strings after both are normalised, so `src` does not match
  # `srcfoo` -- the trap a bare `startswith` walks into. An `unindexed` entry, or
  # a `skipped` entry that leaves a gap, with no `paths` or with fewer than its
  # `paths_total`, refuses whatever the prefix: the files it does not name could
  # be beneath it.
  printf '%s' "$envelope" | jq -e --arg p "$prefix" '
    def beneath($path): $p == "" or $path == $p or ($path | startswith($p + "/"));
    def names_all: ((.paths // []) | length) as $named | $named > 0 and (.paths_total // 0) <= $named;
    def leaves_a_gap: (.reason == "binary" or .reason == "symlink") | not;
    (.index.unindexed // []) as $unindexed
    | [ .index.skipped // [] | .[] | select(has("paths") and leaves_a_gap) ] as $gaps
    | ($unindexed | all(names_all))
      and ($gaps | all(names_all))
      and ([ (.index.skipped // [] | .[] | (.path // empty)),
             ($gaps | .[] | (.paths // [])[]),
             (.index.stale // [] | .[]),
             ($unindexed | .[] | (.paths // [])[]) ]
        | map(select(beneath(.)))
        | length == 0)
  ' >/dev/null 2>&1
}
