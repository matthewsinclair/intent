#!/usr/bin/env bash
#
# session-context.sh -- Intent SessionStart hook
#
# Purpose:
#   Emit Intent project context as a system-reminder to Claude Code so every
#   session knows which project, branch, and active steel thread it is
#   resuming. The focus is the first line of `intent/wip.md` that opens in bold,
#   which the wip.md template leads with the thread id as Intent printed it, of
#   either id family. No id pattern is read, so a git-style id whose hex opens
#   with a letter is found as an ordinal is. The template's unfilled
#   `**<thread id>` placeholder is skipped. A wip.md with no other bold line
#   gives the first list item under its `## DOING` heading, without the `- `.
#   A wip.md with neither yields no `WIP:` line.
#
# Contract:
#   - Invoked by `.claude/settings.json` SessionStart hook.
#   - Receives Claude Code SessionStart event JSON on stdin (unused).
#   - Writes to stdout; Claude Code injects the output as a system-reminder.
#   - Exit 0 always. Never blocks.
#   - Target runtime: < 200ms. All git/file calls are best-effort.
#
# Session identity:
#   This hook no longer persists the session_id anywhere. The cooperating
#   `/in-session` gate release (release-gate.sh) and the gate itself
#   (require-in-session.sh) both resolve identity from $CLAUDE_CODE_SESSION_ID,
#   the env var Claude Code exports. The earlier per-project state file was a
#   shared mutable bridge that concurrent sessions in one project stomped,
#   deadlocking the gate. It is gone.

# set -u only: all git/file calls below are best-effort and the hook must
# exit 0 regardless (see header). -e and -o pipefail are omitted so a missing
# git or unreadable wip.md cannot abort the context emission.
set -u

project_dir="${CLAUDE_PROJECT_DIR:-$PWD}"
project_name="$(basename "$project_dir" 2>/dev/null || echo unknown)"

git_branch=""
git_sha=""
if command -v git >/dev/null 2>&1 \
  && git -C "$project_dir" rev-parse --is-inside-work-tree >/dev/null 2>&1
then
  git_branch="$(git -C "$project_dir" rev-parse --abbrev-ref HEAD 2>/dev/null || true)"
  git_sha="$(git -C "$project_dir" rev-parse --short HEAD 2>/dev/null || true)"
fi

wip_summary=""
wip_file="$project_dir/intent/wip.md"
if [ -f "$wip_file" ]; then
  wip_line="$(grep -m1 -E '^\*\*[^*<[:space:]]' "$wip_file" 2>/dev/null || true)"
  if [ -z "$wip_line" ]; then
    # The first `- ` item between `## DOING` and the next `## ` heading.
    wip_line="$(
      sed -n -e '/^## DOING[[:space:]]*$/,/^## /{' -e '/^- /{' -e 's/^- //p' -e 'q' -e '}' -e '}' \
        "$wip_file" 2>/dev/null || true
    )"
  fi
  wip_summary="$(
    printf '%s\n' "$wip_line" \
      | sed -e 's/\*\*//g' -e 's/  */ /g' \
      | cut -c1-160 \
      || true
  )"
fi

printf 'Intent project: %s\n' "$project_name"
if [ -n "$git_branch" ]; then
  printf 'Git: %s @ %s\n' "$git_branch" "${git_sha:-?}"
fi
if [ -n "$wip_summary" ]; then
  printf 'WIP: %s\n' "$wip_summary"
fi
# The same releaser path require-in-session.sh checks: with it absent the
# gate fails open, so naming /in-session as the gate's release would be false.
if [ -f "${CLAUDE_CONFIG_DIR:-${HOME:-}/.claude}/skills/in-session/scripts/release-gate.sh" ]; then
  printf 'Next: run /in-session to load coding skills and the Intent index tool, and release the UserPromptSubmit gate.\n'
else
  # shellcheck disable=SC2016 # the backticks are the line's own markdown
  printf 'Next: the in-session skill is not installed, so the Intent prompt gate is off on this machine; `intent claude skills install in-session` installs it, then /in-session loads coding skills and the Intent index tool.\n'
fi

exit 0
