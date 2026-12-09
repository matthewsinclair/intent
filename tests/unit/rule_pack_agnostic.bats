#!/usr/bin/env bats
# Tests for the agnostic rule pack (WP04).
#
# These tests guard the invariants below:
#   1. Presence: every canonical agnostic rule exists at its expected
#      filesystem path with a well-formed RULE.md.
#   2. Frontmatter: each rule declares `language: agnostic` and carries the
#      required schema fields.
#   3. The anti-vagueness invariant. The pack has TWO KINDS of rule, and they
#      discharge it in different ways.
#
# The rosters below are the tripwire. A count only asks "how many". The rosters
# ask "which kind", so a new rule must be classified before this file goes
# green. The two kinds have opposite obligations.

load "../lib/test_helper.bash"

AGNOSTIC_ROOT="${INTENT_PROJECT_ROOT}/intent/plugins/claude/rules/agnostic"

# Shared helper: counts non-empty lines emitted by `rules list`-style helpers.
count_nonempty_lines() {
  grep -cE '^[A-Za-z0-9]' || true
}

# ====================================================================
# Presence
# ====================================================================

# PATTERN rules govern a code shape and MUST cite >=2 `concretised_by:`
# language rules. PROCEDURAL rules govern an ACTION, have no language-specific
# spelling to point at, and carry NONE. They discharge the same obligation
# through their `## When This Applies` section, which names situations.
# Schema: `_schema/rule-schema.md`, prose: `intent/docs/rules.md`.
AGNOSTIC_PATTERN="highlander pfic thin-coordinator no-silent-errors"
AGNOSTIC_PROCEDURAL="fiat-close-is-the-humans-verb"
AGNOSTIC_ALL="$AGNOSTIC_PATTERN $AGNOSTIC_PROCEDURAL"

@test "agnostic pack contains every canonical rule" {
  local rule
  for rule in $AGNOSTIC_ALL; do
    assert_file_exists "$AGNOSTIC_ROOT/$rule/RULE.md"
  done
}

@test "agnostic pack has no unexpected RULE.md files" {
  # Guards against a contributor adding an agnostic rule without updating
  # MODULES.md and this test. New agnostic rules require a conscious update.
  local found
  found=$(find "$AGNOSTIC_ROOT" -name 'RULE.md' -type f | wc -l | tr -d ' ')
  local declared
  declared=$(echo $AGNOSTIC_ALL | wc -w | tr -d ' ')
  [ "$found" -eq "$declared" ]
}

@test "every agnostic rule on disk is classified pattern or procedural" {
  # The tripwire proper. A new rule must be named in exactly one roster above
  # before this file goes green. Being merely COUNTED is not enough, because
  # the two kinds carry opposite `concretised_by:` obligations.
  local dir name
  for dir in "$AGNOSTIC_ROOT"/*/; do
    name=$(basename "$dir")
    [ -f "$dir/RULE.md" ] || continue
    echo " $AGNOSTIC_ALL " | grep -q " $name " || {
      echo "agnostic rule '$name' is on disk and in neither roster: classify it" >&2
      return 1
    }
  done
}

# ====================================================================
# Frontmatter shape
# ====================================================================

@test "each agnostic rule declares language: agnostic" {
  local rule
  for rule in $AGNOSTIC_ALL; do
    assert_file_contains "$AGNOSTIC_ROOT/$rule/RULE.md" 'language: agnostic'
  done
}

@test "each agnostic rule has a canonical id" {
  assert_file_contains "$AGNOSTIC_ROOT/highlander/RULE.md" 'id: IN-AG-HIGHLANDER-001'
  assert_file_contains "$AGNOSTIC_ROOT/pfic/RULE.md" 'id: IN-AG-PFIC-001'
  assert_file_contains "$AGNOSTIC_ROOT/thin-coordinator/RULE.md" 'id: IN-AG-THIN-COORD-001'
  assert_file_contains "$AGNOSTIC_ROOT/no-silent-errors/RULE.md" 'id: IN-AG-NO-SILENT-001'
  assert_file_contains "$AGNOSTIC_ROOT/fiat-close-is-the-humans-verb/RULE.md" 'id: IN-AG-FIAT-001'
}

@test "each agnostic rule has severity critical" {
  local rule
  for rule in $AGNOSTIC_ALL; do
    assert_file_contains "$AGNOSTIC_ROOT/$rule/RULE.md" 'severity: critical'
  done
}

# ====================================================================
# `concretised_by:` invariant
# ====================================================================
#
# Each pattern agnostic rule must list at least two language-specific rule IDs
# under `concretised_by:`. The schema sets that floor
# (`_schema/rule-schema.md`, the `concretised_by` row).

assert_concretised_by_at_least_two() {
  local rule_path="$1"
  # Extract the block form of concretised_by and count indented list items.
  # Block form looks like:
  #   concretised_by:
  #     - IN-EX-CODE-006
  #     - IN-EX-TEST-004
  local items
  items=$(awk '
    /^concretised_by:[[:space:]]*$/ { inside=1; next }
    inside == 1 && /^[[:space:]]+-[[:space:]]/ { print; next }
    inside == 1 && /^[A-Za-z]/ { inside=0 }
  ' "$rule_path" | wc -l | tr -d ' ')
  [ "$items" -ge 2 ] || {
    echo "expected >=2 concretised_by items in $rule_path, got $items" >&2
    return 1
  }
}

count_concretised_by() {
  awk '
    /^concretised_by:[[:space:]]*$/ { inside=1; next }
    inside == 1 && /^[[:space:]]+-[[:space:]]/ { print; next }
    inside == 1 && /^[A-Za-z]/ { inside=0 }
  ' "$1" | wc -l | tr -d ' '
}

@test "every PATTERN agnostic rule concretises in at least two language packs" {
  local rule
  for rule in $AGNOSTIC_PATTERN; do
    assert_concretised_by_at_least_two "$AGNOSTIC_ROOT/$rule/RULE.md"
  done
}

@test "every PROCEDURAL agnostic rule carries no concretised_by" {
  # The other half of the clause. Asserting the zero makes the exception a
  # contract rather than a gap: a procedural rule that grows a
  # `concretised_by:` has become a pattern rule and must move roster.
  local rule items
  for rule in $AGNOSTIC_PROCEDURAL; do
    items=$(count_concretised_by "$AGNOSTIC_ROOT/$rule/RULE.md")
    [ "$items" -eq 0 ] || {
      echo "procedural rule '$rule' carries $items concretised_by items, expected 0" >&2
      return 1
    }
  done
}

@test "every PROCEDURAL agnostic rule names situations under When This Applies" {
  # What a procedural rule discharges the anti-vagueness requirement WITH:
  # the bullets of its `## When This Applies` section. Structural only: this
  # asserts the section holds situations, never that they are good.
  local rule items
  for rule in $AGNOSTIC_PROCEDURAL; do
    items=$(awk '
      /^## When This Applies[[:space:]]*$/ { inside=1; next }
      inside == 1 && /^## / { inside=0 }
      inside == 1 && /^-[[:space:]]/ { print }
    ' "$AGNOSTIC_ROOT/$rule/RULE.md" | wc -l | tr -d ' ')
    [ "$items" -gt 0 ] || {
      echo "procedural rule '$rule' names no situation under '## When This Applies'" >&2
      return 1
    }
  done
}

# ====================================================================
# Cross-check: validator agrees every agnostic rule is well-formed
# ====================================================================

@test "every agnostic rule passes intent claude rules validate" {
  local rule
  for rule in $AGNOSTIC_ALL; do
    run run_intent claude rules validate "$AGNOSTIC_ROOT/$rule/RULE.md"
    assert_success
    assert_output_contains "1 ok"
  done
}

@test "rules list reports every agnostic rule" {
  run run_intent claude rules list --lang agnostic
  assert_success
  assert_output_contains "IN-AG-HIGHLANDER-001"
  assert_output_contains "IN-AG-PFIC-001"
  assert_output_contains "IN-AG-THIN-COORD-001"
  assert_output_contains "IN-AG-NO-SILENT-001"
  assert_output_contains "IN-AG-FIAT-001"
}
