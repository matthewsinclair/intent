#!/usr/bin/env bats
# Tests for lib/templates/.claude/scripts/session-context.sh
#
# Exercises the SessionStart hook script in three scenarios: git repo
# with intent/wip.md present, git repo without wip.md, and a non-git
# directory (graceful degradation).
#
# v2.11.8: the hook no longer persists session_id anywhere. Identity now
# comes from $CLAUDE_CODE_SESSION_ID on both gate sides; the shared
# per-project state file that concurrent sessions stomped was removed. A
# negative test asserts no such file is written.

load "../lib/test_helper.bash"

SCRIPT="${INTENT_PROJECT_ROOT}/lib/templates/.claude/scripts/session-context.sh"

# Compute the (now-retired) per-project state file path for a given project
# directory. Used only by the negative test that asserts it is NOT written.
state_file_for() {
  local proj="$1"
  local key
  key="$(printf '%s' "$proj" | cksum | awk '{print $1}')"
  printf '/tmp/intent-claude-session-current-id-%s' "$key"
}

setup() {
  TEST_TEMP_DIR="$(mktemp -d /tmp/intent-test-session-XXXXXX)"
  cd "${TEST_TEMP_DIR}" || exit 1
}

teardown() {
  if [ -d "${TEST_TEMP_DIR}" ]; then
    cd "${INTENT_PROJECT_ROOT}" || exit 1
    rm -rf "${TEST_TEMP_DIR}"
  fi
}

@test "session-context.sh exists and is executable" {
  [ -x "$SCRIPT" ]
}

@test "emits the WIP line, and no project name or git line, for a git project with wip.md" {
  mkdir -p "$TEST_TEMP_DIR/proj/intent"
  cd "$TEST_TEMP_DIR/proj"
  git init -q .
  git -c user.email=t@t.com -c user.name=Test commit --allow-empty -q -m init
  cat > intent/wip.md <<'EOF'
# Work In Progress

## Current State

**ST0035 (Canonical LLM Config + Fleet Rollout) active.**
EOF

  CLAUDE_PROJECT_DIR="$PWD" run bash "$SCRIPT" < /dev/null
  assert_success
  refute_output_contains "Intent project:"
  refute_output_contains "Git: "
  assert_output_contains "WIP: ST0035"
}

@test "the WIP line is the first bold line, so a git-style id whose hex opens with a letter is found (ST0095 WP-12)" {
  mkdir -p "$TEST_TEMP_DIR/proj/intent"
  cd "$TEST_TEMP_DIR/proj"
  cat > intent/wip.md <<'EOF'
# Work In Progress

Lead each focus item with its thread's id in bold.

## Current Focus

**STa3f9c21: git-style ids everywhere**

**ST0035 (Canonical LLM Config) next.**
EOF

  CLAUDE_PROJECT_DIR="$PWD" run bash "$SCRIPT" < /dev/null
  assert_success
  assert_output_contains "WIP: STa3f9c21: git-style ids everywhere"
  refute_output_contains "WIP: ST0035"
}

@test "the unfilled template's placeholder focus line is not shown as WIP" {
  mkdir -p "$TEST_TEMP_DIR/proj/intent"
  cd "$TEST_TEMP_DIR/proj"
  cp "${INTENT_PROJECT_ROOT}/lib/templates/prj/_wip.md" intent/wip.md

  CLAUDE_PROJECT_DIR="$PWD" run bash "$SCRIPT" < /dev/null
  assert_success
  refute_output_contains "WIP: "
}

@test "emits no project name or git line, and no WIP line, without wip.md" {
  mkdir -p "$TEST_TEMP_DIR/proj"
  cd "$TEST_TEMP_DIR/proj"
  git init -q .
  git -c user.email=t@t.com -c user.name=Test commit --allow-empty -q -m init

  CLAUDE_PROJECT_DIR="$PWD" run bash "$SCRIPT" < /dev/null
  assert_success
  refute_output_contains "Intent project:"
  refute_output_contains "Git: "
  refute_output_contains "WIP: "
  assert_output_contains "Next: "
}

@test "degrades gracefully with no git" {
  mkdir -p "$TEST_TEMP_DIR/bare"
  cd "$TEST_TEMP_DIR/bare"

  CLAUDE_PROJECT_DIR="$PWD" run bash "$SCRIPT" < /dev/null
  assert_success
  assert_output_contains "Next: "
  refute_output_contains "Git: "
}

@test "does not persist session_id to a shared state file" {
  mkdir -p "$TEST_TEMP_DIR/proj"
  cd "$TEST_TEMP_DIR/proj"
  state_file="$(state_file_for "$PWD")"
  rm -f "$state_file"

  run bash -c "printf '%s' '{\"session_id\":\"abc-123\"}' | CLAUDE_PROJECT_DIR=\"$PWD\" bash \"$SCRIPT\""
  assert_success
  # The shared file was the concurrent-session corruption source; it must
  # never be written. Identity comes from \$CLAUDE_CODE_SESSION_ID instead.
  [ ! -f "$state_file" ]
}

@test "the Next line looks for the releaser under CLAUDE_CONFIG_DIR when it is set" {
  mkdir -p "$TEST_TEMP_DIR/proj" "$TEST_TEMP_DIR/home"
  cd "$TEST_TEMP_DIR/proj"
  local config="$TEST_TEMP_DIR/claude-config"
  mkdir -p "$config/skills/in-session/scripts"
  : > "$config/skills/in-session/scripts/release-gate.sh"

  HOME="$TEST_TEMP_DIR/home" CLAUDE_CONFIG_DIR="$config" CLAUDE_PROJECT_DIR="$PWD" run bash "$SCRIPT" < /dev/null
  assert_success
  assert_output_contains "Next: run /in-session."

  HOME="$TEST_TEMP_DIR/home" CLAUDE_CONFIG_DIR="$TEST_TEMP_DIR/empty-config" CLAUDE_PROJECT_DIR="$PWD" run bash "$SCRIPT" < /dev/null
  assert_success
  assert_output_contains "the in-session skill is not installed"
}
