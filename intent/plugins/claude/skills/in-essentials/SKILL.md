---
description: "Core Intent workflow rules for steel threads, work packages, agents, skills, commits, formatting, and session management"
---

# Intent Essentials

Core Intent workflow rules enforced on every interaction.

## Rules

### 1. Use `intent st` commands for steel thread management

NEVER manually create directories under `intent/st/`. NEVER manually edit `status:` fields in steel thread frontmatter. Use the CLI to manage lifecycle.

**AN ID IS MINTED, NEVER CHOSEN OR PREDICTED.** Read it off the `created:` line of the verb that made it, as `AGENTS.md` says. Never work out the next id from the ones you can see. `intent id <token>` says what a token names.

### 2. Use `intent agents sync` to update AGENTS.md

NEVER edit `AGENTS.md` directly: `intent agents sync` generates it from project state, and the next sync overwrites a manual edit. `AGENTS.md` lives at the project root, or in `.claude/` when the project's `contracts` key is `dotclaude`, as a real file (not a symlink).

### 3. Use `intent claude skills` for skill management

NEVER manually create or edit files in `${CLAUDE_CONFIG_DIR:-$HOME/.claude}/skills/`. Use the CLI for install, sync, and removal. Installs are tracked by a SHA256 manifest at `~/.local/share/intent/skills/installed-skills.v3.json`.

**`sync` and `uninstall` both hold a skill you edited locally.** `uninstall` reports it as HELD, deletes nothing and exits non-zero; `--force` removes it and reports the checksum of what it discarded, so copy your edits out first.

### 4. Steel thread document conventions

Each steel thread's record lives in the store; `intent/st/<ID>/` is its realised tree, and its views are GENERATED.

- `info.md` -- the cover, a generated view. Write its `## Objective` and `## Context` with `intent set <ID> objective|context --from <file>`, the direct route. A hand edit to those two sections is kept too: after editing, run `intent sync --to-store <ID>` to carry it into the store, and until then an Intent command that would render the file over it refuses and names that step. `intent st edit <ID>` opens the file; it is not a writer, and a hand edit anywhere else in the cover is overwritten by the next render.
- `acceptance.md` -- changed with `intent ac` / `intent at`.
- `WP/<pkg>/info.md` -- changed with `intent set <ID>/<pkg> objective|body --from <file>`, the package's address as `wp new` prints it, and the `intent wp` verbs.
- `design.md`, `impl.md`, `tasks.md` -- optional ATTACHMENTS: a thread carries one once `intent st attach <ID> <name>.md --from <file>` records it, or once `intent sync --to-store` or a running intentd takes in a file you put in the thread's directory, and from then on the file on disk is its authoring surface.

A thread view never carries `verblock:`; `verblock` is the house style only for HAND-AUTHORED persistent documents such as `intent/wip.md`.

**AND THE FILES ABOVE ARE REALISED LAZILY.** `intent st new` writes the store, not the tree, so `intent/st/<ID>/` does not exist until `intent st hydrate <ID>` or `intent edit st <ID> --path` realises it. An empty listing after `st new` is not a fault.

### 5. Session wrap-up workflow

Before ending a session, run `/in-finish`. It owns what the wrap-up updates and commits.

### 6. Use `intent wp` commands for work package management

NEVER manually create directories under `intent/st/<ID>/WP/`. Use the CLI.

### 7. Use `intent outstanding` for where things stand

`intent outstanding` shows the outstanding threads, work packages and issues from their real status. Do not keep a separate list by hand.

### 8. Never invoke `intent fc`: fiat close is the human's verb

Never run `intent fc`, and never ask another agent to run it. Read the rule with `intent claude rules show IN-AG-FIAT-001`.

### 9. Commit exactly what the verbs printed

Every verb that writes a tracked file names it after its `ok:` line, one line per file: `wrote:` for a file it wrote that is yours to commit, `removed:` for a file it took off disk, which is the deletion half of the same commit, and `re-rendered:` for a file it re-rendered that is not yours to commit: another node's, with whose it is in brackets, or an aggregate view, which git does not track and which has no brackets. Commit the `wrote:` and `removed:` paths by name, and leave a `re-rendered:` file to its owner. `intent upgrade` also prints `untracked:` for each aggregate view it took out of git's index and left on disk, its deletion staged: commit it with a plain `git commit`, because `git commit --only` takes a path it names from the working tree and would track it again. Never commit what `git status` happens to show: a shared checkout carries other sessions' work.

### 10. Formatting standards

- No non-printing characters (plain ASCII; emojis only when asked for).

## Red Flags

| Rationalisation                        | Reality                                                             |
| -------------------------------------- | ------------------------------------------------------------------- |
| "I'll use the CLI later"               | Manual creation causes drift. Use the CLI now.                      |
| "This is too small for a steel thread" | Then record it with `intent issues add`. Do not leave it untracked. |
| "I'll update docs at the end"          | Sessions get interrupted. Update docs as you go.                    |
