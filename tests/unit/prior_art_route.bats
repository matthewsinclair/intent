#!/usr/bin/env bats
# AT-24.5 / AC-24.5: every artefact that tells a model how to check for prior
# art names the INDEX as the route, names grep as the FALLBACK, and keeps the
# registry where a registry exists.
#
# A model picks a lookup from what its canon tells it, and the canon told it to
# grep -- in `IN-AG-HIGHLANDER-001` itself, the rule the index's own Highlander
# check exists to serve. An index that answers a question nobody is told to ask
# is an index nobody calls.
#
# THE POPULATION IS AUTHORED, AND THAT IS A RULING RATHER THAN A SHORTCUT (vc,
# 2026-09-12). A derived population would have to decide mechanically what
# "tells a model how to find code" means, and the estate has ~20 RULE.md files
# whose Detection heuristics grep as a CRITIC's mechanism rather than as advice
# -- sweeping those would change what the critics detect, which is a different
# criterion. So the population is named here, with the exclusions recorded in the
# commit that landed them.
#
# THE ROUTE HAS ONE HOME SINCE ST4ef9a52 WP f0ff58b9: the "Finding code" section
# of _AGENTS.md, and of the AGENTS.md that it renders. Each artefact names that
# section by its heading and keeps the registry, so AC-24.5's meaning holds
# through the home, and no copy of the route can differ from it.

load "../lib/test_helper.bash"

# Each tells a model how to check for prior art, and each points to the home.
# _CLAUDE.md left the population in ST0088 WP-03: it loads _AGENTS.md through
# its @AGENTS.md line.
PRIOR_ART_ARTEFACTS=(
  "intent/plugins/claude/rules/agnostic/highlander/RULE.md"
  "intent/plugins/claude/skills/in-plan/SKILL.md"
  "intent/plugins/claude/skills/in-review/SKILL.md"
  "lib/templates/llm/_AGENTS.md"
)

# The one the template generates. It is OUTPUT: it must carry the route, and it
# is never edited by hand.
GENERATED_ROOTS=(
  "AGENTS.md"
)

# The home: the template's "Finding code" section, and the root's that it
# renders.
HOMES=(
  "lib/templates/llm/_AGENTS.md"
  "AGENTS.md"
)

# One file's "Finding code" section: the lines from its heading to the next one.
finding_code() {
  awk '/^## Finding code$/ { on = 1; next } /^## / { on = 0 } on' "$1"
}

@test "the home names the index route and grep as the fallback" {
  # The route is only trustable because the answer says when NOT to trust it.
  # A home naming the index and not the fallback tells a model to believe an
  # index that has just said it is incomplete.
  local missing=""
  local f section
  for f in "${HOMES[@]}"; do
    section="$(finding_code "${INTENT_HOME}/${f}")"
    [[ "${section}" == *'intent search --kind def'* ]] || missing="$missing ${f}(route)"
    [[ "${section}" == *'fall back to grep'* ]] || missing="$missing ${f}(fallback)"
  done
  [ -z "$missing" ] || fail "home(s) without the index route or the fallback:$missing"
}

# ST4ef9a52 AT-f0ff58b9.2: each artefact that tells a model how to check for
# prior art names the home by its heading, so that a reader can find it.
@test "every prior-art artefact points to the home" {
  local missing=""
  local f
  for f in "${PRIOR_ART_ARTEFACTS[@]}" "${GENERATED_ROOTS[@]}"; do
    grep -q '"Finding code" section of AGENTS.md' "${INTENT_HOME}/${f}" || missing="$missing $f"
  done
  [ -z "$missing" ] || fail "artefact(s) that do not point to the home:$missing"
}

@test "the registry is kept wherever it was named" {
  # `intent modules find` retires on hv's ruling (AC-20.6) and hv has not given
  # it, so this sweep must not have quietly retired it. The registry is searched
  # AS WELL, never INSTEAD.
  local missing=""
  local f
  for f in "${PRIOR_ART_ARTEFACTS[@]}"; do
    grep -q 'intent modules find' "${INTENT_HOME}/${f}" || missing="$missing $f"
  done
  [ -z "$missing" ] || fail "artefact(s) that lost the registry:$missing"
}

# ST4ef9a52 AT-f0ff58b9.3: no copy of the prior-art sentence is left, now that
# the route has one home.
@test "the old wording is gone from the estate" {
  # The red arm of the sweep, kept as a test so the class cannot come back: the
  # Highlander rule said *grep for prior art in adjacent modules*, which named
  # the tool the index replaces, in the rule the index serves. Since ST4ef9a52
  # WP f0ff58b9 the copies of the route's own sentence are gone too, because
  # the home says it once.
  local roots=()
  local f hits
  for f in "${GENERATED_ROOTS[@]}"; do
    roots+=("${INTENT_HOME}/${f}")
  done
  hits="$(grep -rn -e 'grep for prior art' -e 'To check for prior art, ask the index first' "${INTENT_HOME}/intent/plugins" "${INTENT_HOME}/lib/templates" "${roots[@]}" 2>/dev/null || true)"
  [ -z "$hits" ] || fail "the superseded wording is back: $hits"
}
