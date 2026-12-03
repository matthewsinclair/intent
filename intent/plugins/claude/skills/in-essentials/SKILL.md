---
description: "Core Intent workflow rules for steel threads, work packages, agents, skills, commits, formatting, and session management"
---

# Intent Essentials

Core Intent workflow rules enforced on every interaction. These are mandatory -- no exceptions.

## Rules

### 1. Use `intent st` commands for steel thread management

NEVER manually create directories under `intent/st/`. NEVER manually edit `status:` fields in steel thread frontmatter. Use the CLI to manage lifecycle.

```bash
# BAD -- manual creation
mkdir -p intent/st/ST0000
echo "status: active" > intent/st/ST0000/info.md

# GOOD -- use the CLI
intent st new "My steel thread"
intent st list
intent st show ST0000
intent st edit ST0000
```

**AN ID IS MINTED, NEVER CHOSEN OR PREDICTED.** `intent st new`, `intent wp new` and `intent issues add` print the id they made on their `created:` line, and that line is where you read it. A record made now gets a git-style id, taken from the act that created it: a thread shows as `ST` and seven hex, eg `ST3f9a2c1`, an issue as `I` and seven hex, eg `I3f9a2c1`, and a work package as its thread's id, a slash and four hex, eg `ST3f9a2c1/c2e4`. A record made before its project took git-style ids keeps its ordinal for good: `ST0000`, issue `0000`, work package `ST0000/01`. Every command takes both families, and any unique prefix of at least four hex of a git-style id, or five if they are all digits. Never work out the next id from the ones you can see. `intent id <token>` says whether a token is an id, of which kind, and which record it names.

Beyond `new`, `start` and `done`, a thread moves with `intent st triage`, `hold`, `resume`, `reopen`, `reinstate` and `cancel`. `hold`, `reopen`, `reinstate` and `cancel` refuse without `--reason "<why>"`, which is recorded as the reason for the new state. The help for `intent st` lists them all.

### 2. Use `intent agents sync` to update AGENTS.md

NEVER edit `AGENTS.md` directly -- it is auto-generated from project state by `intent agents sync`. Manual edits will be overwritten on the next sync. `AGENTS.md` lives at the project root, or in `.claude/` when the project's `contracts` key is `dotclaude`, as a real file (not a symlink); older projects may still have a legacy `intent/llm/AGENTS.md` which is retired and should be removed.

```bash
# BAD -- direct edit
echo "New section" >> AGENTS.md

# GOOD -- regenerate from project state
intent agents sync
```

### 3. Use `intent claude skills` for skill management

NEVER manually create or edit files in `${CLAUDE_CONFIG_DIR:-$HOME/.claude}/skills/`. Use the CLI for install, sync, and removal. Installs are tracked by a SHA256 manifest at `~/.local/share/intent/skills/installed-skills.v3.json`.

```bash
# BAD -- manual copy
cp some-skill/SKILL.md "${CLAUDE_CONFIG_DIR:-$HOME/.claude}/skills/my-skill/SKILL.md"

# GOOD -- use the CLI
intent claude skills install in-elixir-essentials
intent claude skills sync
intent claude skills uninstall in-elixir-essentials
```

**`sync` and `uninstall` both hold a skill you edited locally.** `uninstall` reports it as HELD, deletes nothing and exits non-zero; `--force` removes it and reports the checksum of what it discarded, so copy your edits out first.

### 4. Steel thread document conventions

Each steel thread's record lives in the store; `intent/st/<ID>/` is its realised tree, and its views are GENERATED.

- `info.md` -- the cover, a generated view. Write its `## Objective` and `## Context` with `intent set <ID> objective|context --from <file>`, the direct route. A hand edit to those two sections is kept too: after editing, run `intent sync --to-store <ID>` to carry it into the store, and until then an Intent command that would render the file over it refuses and names that step. `intent st edit <ID>` opens the file; it is not a writer, and a hand edit anywhere else in the cover is overwritten by the next render.
- `acceptance.md` -- changed with `intent ac` / `intent at`.
- `WP/<pkg>/info.md` -- changed with `intent set <ID>/<pkg> objective|body --from <file>`, the package's address as `wp new` prints it, and the `intent wp` verbs.
- `design.md`, `impl.md`, `tasks.md` -- optional ATTACHMENTS: a thread carries one once `intent st attach <ID> <name>.md --from <file>` records it, or once `intent sync --to-store` or a running intentd takes in a file you put in the thread's directory, and from then on the file on disk is its authoring surface.

Frontmatter is written by v3 from the store, so do not hand-author it: `info.md` carries `st_id`, `title`, `status`, `created`, `completed`; `WP/<pkg>/info.md` carries `wp_id`, `title`, `scope`, `status`. A thread view never carries `verblock:`; `verblock` is the house style only for HAND-AUTHORED persistent documents such as `intent/wip.md`.

**AND THE FILES ABOVE ARE REALISED LAZILY.** `intent st new` writes the store, not the tree, so `intent/st/<ID>/` does not exist until something realises it -- `intent edit <kind> <ID> --path` realises one, as does `intent st hydrate <ID>`, and `intent organize --apply` reconciles the tree against each record's realised field, and a thread `st new` has just made is not realised. An agent that runs `st new` and then lists the directory will find nothing, and nothing is wrong.

### 5. Session wrap-up workflow

Before ending a session, run `/in-finish`. It owns what the wrap-up updates and commits.

### 6. Use `intent wp` commands for work package management

NEVER manually create directories under `intent/st/<ID>/WP/`. Use the CLI.

```bash
# BAD -- manual creation
mkdir -p intent/st/ST0000/WP/01
echo "status: WIP" > intent/st/ST0000/WP/01/info.md

# GOOD -- use the CLI
intent wp new ST0000 "Implement core logic"
intent wp list ST0000
intent st start ST0000
intent wp start ST0000/01
intent wp done ST0000/01
```

A package starts only under a thread in WIP: `intent wp start` refuses under any other thread, and names the verb that moves the thread to WIP.

Beyond those, a package moves with `intent wp cancel`, `reopen`, `reinstate`, `unstart` and `rescope <spec> <XS|S|M|L|XL|XXL>`. `cancel`, `reopen` and `reinstate` refuse without `--reason "<why>"`. The help for `intent wp` lists them all.

### 7. Use `intent outstanding` for where things stand

`intent outstanding` (alias `outs`) shows the outstanding steel threads, work packages and issues in one table, read from their real status; `--show st,wp,issue` narrows it. Do not hand-maintain a separate list that would drift from the threads. `intent todo` prints the flat DOING / TODO / DONE view and writes nothing; `intent todo update` writes it to `intent/todo.md`.

### 8. Never invoke `intent fc` -- fiat close is the human's verb

`IN-AG-FIAT-001`, severity critical. Read it with `intent claude rules show IN-AG-FIAT-001`; it is not restated here.

**Nothing stops you from running it.** You share the human's uid and their shell, so this is a contract you hold and not a wall you would hit -- and every invocation is attributable to you, permanently. Do not run it, do not put it in a script, a hook, a skill or a Makefile, and do not ask a peer to run it on your behalf.

Proposing a fiat close to the human, with the reason you would give, is the correct move when a requirement genuinely is not worth finishing.

### 9. Commit exactly what the verbs printed

Every verb that writes a tracked file names it after its `ok:` line, one line per file: `wrote:` for a file it wrote that is yours to commit, `removed:` for a file it took off disk, which is the deletion half of the same commit, and `re-rendered:` for a file it re-rendered that is not yours to commit: another node's, with whose it is in brackets, or an aggregate view, which git does not track and which has no brackets. Commit the `wrote:` and `removed:` paths by name, and leave a `re-rendered:` file to its owner. `intent upgrade` also prints `untracked:` for each aggregate view it took out of git's index and left on disk, its deletion staged: commit it with a plain `git commit`, because `git commit --only` takes a path it names from the working tree and would track it again. Never commit what `git status` happens to show: a shared checkout carries other sessions' work.

### 10. Read the estate before a heavy run

`intent estate status` lists every Claude session on this machine, whatever project it is in, with its node, state, claims and WIP or focus line. Read it before starting something that contends with the others, such as a full build or test suite. A session that is not a whiteboard node says what it is doing with `intent estate wip "<line>"`.

### 11. What `intent doctor` and the gate's exit codes mean

`intent doctor` diagnoses the project's Intent configuration and reports findings for the live threads by default (`--scope all|closed` widens it); a doctor exit 1 refuses a commit. Every exit code is a verdict about a particular subject: `1` the command ran and the answer is no, so act on it; `2` this build could not answer, nothing was said about your work, and the pre-commit gate fails open; `3` a rule the project armed could not be enforced, and the gate blocks; `4` doctor could not read the project, and the gate fails open. A passing gate is a claim about what ran, so read each skipped check's own line.

### 12. Formatting standards

- All markdown tables are column-aligned.
- No non-printing characters (plain ASCII; emojis only when asked for).
- 2-space indentation in all code, in all languages.

## Red Flags

| Rationalization                        | Reality                                          |
| -------------------------------------- | ------------------------------------------------ |
| "I'll use the CLI later"               | Manual creation causes drift. Use the CLI now.   |
| "This is too small for a steel thread" | Every piece of work gets tracked. No exceptions. |
| "I'll update docs at the end"          | Sessions get interrupted. Update docs as you go. |
