#!/usr/bin/env bats
# intent/st/ST0056/parity/tools/gen_dispatch_table.sh -- the generator refuses
# `mcp_always_load` on a row that does not meet its conditions (ST4ef9a52, WP
# 71b6eda4, AC-71b6eda4.1). The field makes an MCP client load the row's tool
# at session start, so the row must be exposed on MCP, be `read` and have no
# verb slot, and the value must be `true`.
#
# Each case sets the field on one row of a copy of the shipped table, and runs
# the generator on the copy with IN= and OUT= in the case's own directory. The
# case chooses its row by the row's fields, from the rows whose path is unique,
# so no case names a row by hand. The copy declares the field in `key_classes`
# where the shipped table does not, so the check on the field refuses a row,
# and the check on unclassified keys does not.

load "../lib/test_helper.bash"

GEN="${INTENT_PROJECT_ROOT}/intent/st/ST0056/parity/tools/gen_dispatch_table.sh"

setup() {
  TEST_TEMP_DIR="$(cd "$(mktemp -d "${TMPDIR:-/tmp}/gen-dispatch-XXXXXX")" && pwd)"
  TABLE="$TEST_TEMP_DIR/dispatch-table.json"
  VIEW="$TEST_TEMP_DIR/dispatch-table.md"
  cp "${INTENT_PROJECT_ROOT}/surface/dispatch-table.json" "$TABLE"
}

teardown() {
  rm -rf "$TEST_TEMP_DIR"
}

# pick <jq condition> -- the path of the first row whose path is unique and
# that meets the condition. `slot` is true for a row with a verb slot, as the
# generator reads one.
pick() {
  jq -r '
    def slot: (.args // []) | any(.type == "subcommand" and (((.values // []) | length) > 0));
    [.families[].entries[], .new_surface[]] as $all
    | ($all | group_by(.path) | map(select(length == 1) | .[0].path)) as $unique
    | $all
    | map(select((.path | IN($unique[])) and ('"$1"')))
    | .[0].path // empty' "$TABLE"
}

# plant <path> <value> -- set `mcp_always_load` to the JSON <value> on the row
# at <path>, and declare the field in `key_classes` if the copy does not.
plant() {
  jq --arg path "$1" --argjson value "$2" '
    (.families[].entries[], .new_surface[]) |= (if .path == $path then .mcp_always_load = $value else . end)
    | .key_classes.entry.declaration |= (if index("mcp_always_load") then . else . + ["mcp_always_load"] end)' \
    "$TABLE" >"$TABLE.new"
  mv "$TABLE.new" "$TABLE"
}

generate() {
  run env IN="$TABLE" OUT="$VIEW" bash "$GEN"
}

# ST4ef9a52 AT-71b6eda4.2: the generator refuses the mark on a row that writes.
@test "a mark on a row that writes is refused by its path, and no view is written" {
  row="$(pick '.exposed_on_mcp == true and .read_or_mutate == "mutate" and (slot | not)')"
  [ -n "$row" ] || fail "no row is on MCP, writes and has no verb slot, so this case checks nothing"
  plant "$row" true
  generate
  assert_failure
  assert_output_contains "  $row (mcp_always_load=true, exposed_on_mcp=true, read_or_mutate=mutate, verb slot=false)"
  assert_file_not_exists "$VIEW"
}

# ST4ef9a52 AT-71b6eda4.3: the generator refuses the mark on a row that MCP does not publish.
@test "a mark on a row that MCP does not publish is refused by its path, and no view is written" {
  row="$(pick '.exposed_on_mcp == false and .read_or_mutate == "read" and (slot | not)')"
  [ -n "$row" ] || fail "no row is off MCP, reads and has no verb slot, so this case checks nothing"
  plant "$row" true
  generate
  assert_failure
  assert_output_contains "  $row (mcp_always_load=true, exposed_on_mcp=false, read_or_mutate=read, verb slot=false)"
  assert_file_not_exists "$VIEW"
}

# ST4ef9a52 AT-71b6eda4.4: the generator refuses the mark on a row with a verb slot.
@test "a mark on a row with a verb slot is refused by its path, and no view is written" {
  row="$(pick '.exposed_on_mcp == true and .read_or_mutate == "read" and slot')"
  [ -n "$row" ] || fail "no row is on MCP, reads and has a verb slot, so this case checks nothing"
  plant "$row" true
  generate
  assert_failure
  assert_output_contains "  $row (mcp_always_load=true, exposed_on_mcp=true, read_or_mutate=read, verb slot=true)"
  assert_file_not_exists "$VIEW"
}

# ST4ef9a52 AT-71b6eda4.5: the generator refuses a mark whose value is not true.
@test "a mark whose value is not true is refused by its path, and no view is written" {
  row="$(pick '.exposed_on_mcp == true and .read_or_mutate == "read" and (slot | not) and (has("mcp_always_load") | not)')"
  [ -n "$row" ] || fail "no unmarked row is on MCP, reads and has no verb slot, so this case checks nothing"
  plant "$row" false
  generate
  assert_failure
  assert_output_contains "  $row (mcp_always_load=false, exposed_on_mcp=true, read_or_mutate=read, verb slot=false)"
  assert_file_not_exists "$VIEW"
}

# ST4ef9a52 AT-71b6eda4.6: the generator refuses a mark whose value is the string "true".
# Intent reads the field as a boolean (`Entry` in dispatch.rs), so a string is a fault.
# The refusal prints the value as text, so this case asserts the refusal and the row's
# path, and not the printed value, which reads the same for the string and the boolean.
@test "a mark whose value is the string true is refused by its path, and no view is written" {
  row="$(pick '.exposed_on_mcp == true and .read_or_mutate == "read" and (slot | not) and (has("mcp_always_load") | not)')"
  [ -n "$row" ] || fail "no unmarked row is on MCP, reads and has no verb slot, so this case checks nothing"
  plant "$row" '"true"'
  generate
  assert_failure
  assert_output_contains 'rows set `mcp_always_load` and do not meet its conditions'
  assert_output_contains "  $row (mcp_always_load="
  assert_file_not_exists "$VIEW"
}

# The control. The generator accepts a mark on a row that meets every condition,
# so the refusals above are not a refusal of every mark.
@test "a mark on a row that is on MCP, reads and has no verb slot is accepted, and the view is written" {
  row="$(pick '.exposed_on_mcp == true and .read_or_mutate == "read" and (slot | not) and (has("mcp_always_load") | not)')"
  [ -n "$row" ] || fail "no unmarked row is on MCP, reads and has no verb slot, so this case checks nothing"
  plant "$row" true
  generate
  assert_success
  assert_file_exists "$VIEW"
}
