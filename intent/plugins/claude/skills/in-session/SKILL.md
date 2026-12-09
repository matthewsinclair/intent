---
description: "Session bootstrap: auto-load coding skills for the detected project language after context reset or compact"
chains_to:
  [
    "in-essentials",
    "in-elixir-essentials",
    "in-elixir-testing",
    "in-ash-ecto-essentials",
    "in-phoenix-liveview",
    "in-author-essentials",
    "in-content-essentials",
    "in-whiteboard",
  ]
---

# Session Bootstrap

Thin coordinator that loads the right coding skills for the current project. Invoke once after `/compact`, context reset, or at the start of a coding session.

## Procedure

**After a `/compact`, invoke only the skills the compact did not carry whole.** The compact's summary carries each skill invoked before it, and a skill it carries in full is still active, so invoking it again loads it twice. Invoke a skill the summary marks as truncated or does not carry at all. When nothing in the summary says which skills it carried, invoke them all. Steps 4 to 7 run either way.

### 1. Load the universal skill

Invoke this skill via the Skill tool, whatever the project's languages:

- `/in-essentials` -- Intent workflow rules (use the CLI, never edit generated files, commit what the verbs printed) and the formatting standards

### 2. Read the project's declared languages

Languages-in-use is a configuration decision, not a filesystem detection. Ask the binary for the `languages` array in `intent/.config/config.json`, one language per line, from any directory in the project:

```bash
intent lang declared
```

**NOT AN INTENT PROJECT IS NOT A FAILURE.** When that command fails with `no Intent project found`, or when there is no `intent` on PATH at all, this session is outside an Intent project. Say `Not an Intent project, reestablishing context`, keep the skills step 1 loaded, skip the rest of this step and steps 3, 5 and 6, run step 4, and continue with what the user was already asking for, from the context the compact carried. **Never run `intent init`, and never install Intent or anything else**, whatever the error's remedy suggests: a remedy that names `intent init` is for someone making a project, and nobody here asked for one. Key on the text, not the exit code: `lang declared` exits 4 for that refusal and also for a config this binary cannot read inside a real project, which is a fault to report, not a reason to skip.

For each language listed, invoke the matching essentials skill if one exists.

| Language  | Skills to invoke (if listed in config)                                           |
| --------- | -------------------------------------------------------------------------------- |
| `elixir`  | `/in-elixir-essentials`, `/in-elixir-testing`; plus Ash and LiveView per step 3  |
| `rust`    | (no essentials skill; `intent claude rules list --lang rust`, critic-rust)       |
| `swift`   | (no essentials skill; `intent claude rules list --lang swift`, critic-swift)     |
| `lua`     | (no essentials skill; `intent claude rules list --lang lua`, critic-lua)         |
| `shell`   | (no essentials skill; `intent claude rules list --lang shell`, critic-shell)     |
| `author`  | `/in-author-essentials`; prose + courseware, `critic-prose` on demand (not code) |
| `content` | `/in-content-essentials`; web content, `critic-prose` on demand (not code)       |

If the array is empty or missing, no language-specific essentials skills load. The user can declare languages with `intent lang init <lang>` (or remove with `intent lang remove <lang>`).

### 3. Elixir dep-based fan-out

**Run this step only when `elixir` is a declared language.** When it is not, skip the step and report nothing for it: a project that does not declare `elixir` has nothing here to load and nothing here to fail. When it is, test for the file with `test -f mix.exs` before you read it, and never read a file to find out whether it exists. An absent `mix.exs` is not a failure: skip the fan-out and say nothing about it. When `mix.exs` is present, read it and invoke by dependency:

- Depends on `:ash` or `:ash_postgres` -> invoke `/in-ash-ecto-essentials`
- Depends on `:phoenix_live_view` -> invoke `/in-phoenix-liveview`

### 4. Release the UserPromptSubmit gate

A strict `UserPromptSubmit` hook blocks the first prompt until `/in-session` has run. This step writes the per-session sentinel that releases it. The sentinel records the languages this run loaded skills for, and the hook and `intent wb pickup` say so when the declaration moves.

Run the helper script (idempotent, fast):

```bash
bash "${CLAUDE_CONFIG_DIR:-$HOME/.claude}/skills/in-session/scripts/release-gate.sh"
```

If after running `/in-session` the gate is **still** firing on the next prompt -- visible as `Expected sentinel: /tmp/intent/in-session-<UUID>.sentinel` in the hook output -- copy the UUID from the gate's error message and run `touch /tmp/intent/in-session-<UUID>.sentinel`.

### 5. Pickup the whiteboard

If `intent/whiteboard/` exists, invoke `/in-whiteboard pickup`. After a compact that carried `/in-whiteboard` whole, run `intent wb pickup --node <you>` instead. If the directory does not exist, skip this step.

### 6. Load Intent's index tool

Intent's server marks `intent_search` to load at session start. Claude Code then loads `mcp__intent__intent_search` when the server connects, with no ToolSearch call. It defers the server's other tools. Make sure that the index tool is loaded, so that a search for code by name goes to the index before grep:

- If the session lists `mcp__intent__intent_search` as a tool that you can call, it is loaded. Do not call ToolSearch for it.
- If the session lists `mcp__intent__intent_search` as a deferred tool, eg in a Claude Code older than 2.1.285, load it with ToolSearch: `select:mcp__intent__intent_search`.
- If the session says that the `intent` server is still connecting, load the tool with ToolSearch: `select:mcp__intent__intent_search`. ToolSearch waits for the server to connect.
- If the session has no `mcp__intent__` tools and no `intent` server is connecting, the project declares no `intent` server in `.mcp.json`, or the user has not approved it. Use the CLI, as the "Finding code" section of `AGENTS.md` says.

### 7. Confirm and proceed

Report the skill set loaded in one line so the user can spot an unexpected match. Name only the skills for the declared languages, and report nothing as failed for a language the project does not declare. Do not wait for further instructions; proceed with whatever the user was already asking for.

## Red Flags

| Rationalisation                                | Reality                                                               |
| ---------------------------------------------- | --------------------------------------------------------------------- |
| "The skills loaded once already this session." | Only a skill the compact carried whole is active. Invoke the rest.    |
| "I loaded the index tool before the compact."  | Step 6 runs again, and calls ToolSearch only in the cases it names.   |
| "Not a project, so run `intent init`."         | Never. Say `Not an Intent project, reestablishing context` and go on. |
