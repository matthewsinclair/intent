# AGENTS.md

This is the primary tool-agnostic config file for AI coding agents working on this project. Agentic CLIs that follow the AGENTS.md convention (Codex, Cursor, Copilot, Aider, Continue, Cline, Gemini CLI) read it as the canonical project contract. Claude Code reads `CLAUDE.md`, which imports this file with an `@AGENTS.md` line. Spec: https://agents.md.

## Project Overview

[[PROJECT_NAME]]: an Intent project. See `CLAUDE.md` for the Claude-specific overlay.

**Run `intent llm guide` before you start.** It prints the agent guide for the exact build you are standing on: every command this build ships, what each one is for, whether it reads or mutates, and whether it can be undone. It is generated from the tool rather than maintained by hand, so it cannot describe a command that is not there or omit one that is. That is the failure a written command reference has whenever the tool moves and the document does not.

## Development Environment

### Prerequisites

[[#lang elixir]]

- Elixir / Erlang / OTP
  [[/lang]]
  [[#lang rust]]
- Rust toolchain
  [[/lang]]
  [[#lang swift]]
- Swift toolchain
  [[/lang]]
  [[#lang lua]]
- Lua
  [[/lang]]
  [[#lang shell]]
- Bash or Zsh
  [[/lang]]
  [[#nolang]]
- None declared. Declare the project's languages with `intent lang init <lang>`.
  [[/nolang]]

### Setup

```bash
intent doctor     # verify Intent configuration
```

## Build and Test Commands

[[#devbin]]

This project builds and tests through `bin/devbin`, and only through it: `bin/devbin --help` lists its verbs. Do not run a language's own build or test tools directly. `bin/devbin` books no slot itself, so where `intent estate status` shows the estate has a controller, ask it for one with `intent estate slots ask` before a build or a test.

Run `bin/devbin howto forllms` before your first `bin/devbin` command. It tells an agent how to find and follow the instructions that devbin carries for LLMs.

[[/devbin]]
[[#commands]]

This project declares its own build and test commands, in `intent/.config/config.json`, and they are these. `intent config set commands.build` and `intent config set commands.test` change them.

[[DECLARED_COMMANDS]]

[[/commands]]
[[#nocommands]]

This project declares no build or test commands, so none is listed here. Its README, and its `usage-rules.md` where it keeps one, say how it builds and tests. `intent config set commands.build` and `intent config set commands.test` declare them.

[[/nocommands]]

### Validation

```bash
intent doctor       # check Intent configuration
intent st list      # list steel threads
```

## Code Style

[[#lang elixir]]

- Follow Elixir conventions enforced by `mix format`.
  [[/lang]]
  [[#lang rust]]
- Follow Rust conventions enforced by `cargo fmt`.
  [[/lang]]
  [[#lang swift]]
- Follow Swift conventions enforced by `swift format`.
  [[/lang]]
  [[#lang lua]]
- Follow the project's Lua conventions; 2-space indentation.
  [[/lang]]
  [[#lang shell]]
- Shell scripts: 2-space indentation, POSIX-compliant where practical.
  [[/lang]]
- Markdown: no manual line wrapping; verblock frontmatter (`IN-PR-STYLE-005`) on hand-authored persistent docs such as `intent/wip.md` (generated views such as a thread's `info.md` carry none).
- Where the project keeps one, `usage-rules.md` carries the terse "DO / NEVER" contract.

## Finding code

Search source code with Intent's index first, and fall back to grep only where its answer is not complete. Ask the index with these commands:

- `intent search --kind def --lang <lang> <name>` finds where a name is defined.
- `intent search --context <name> --lang <lang>` finds a definition and the places that call it.
- `intent search --outline <path>` lists the symbols in a file, with their lines.

Set `--lang` to the language of the code: `--lang` and `--path` narrow what the answer must cover, and `complete` is judged for that reach alone. When the answer is not complete, grep the files that it lists, and trust the index for every other file. Its notes and warnings list them. In `--json` they are under `index.unindexed[].paths`, under `index.stale`, and under `index.skipped` where the reason is `too-large` or `unreadable`. A note on a language names up to 20 files and counts all of them, and `intent index status` lists them all.

The index names symbols only in the languages that the project declares and this build can parse, and `intent index status` shows each declared language's grammar. The index finds a file's language by its extension, and for a file whose extension names none, by a `#!` line or a `# shellcheck shell=` line on its first line. An index that has not read the whole tree answers not complete. When a note says that the index has not read this tree: grep, and tell the person that `intent index rebuild` reads it.

Grep is also the tool for a regular expression, for each literal occurrence of a text, and for text that is not source code.

## Steel Thread + Work Package Process

Work is organised into **steel threads**, each containing **work packages** (`WP`). Threads live in the project store. A thread's directory, `intent/st/<ID>/` with `info.md` as the entry point, is on disk while the thread is realised (`intent st hydrate` / `intent st dehydrate`).

**Intent mints every id, and you read it off the `created:` line.** A thread, package or issue made now has a git-style id: `ST3f9a2c1` for a thread, `ST3f9a2c1/c2e4` for one of its work packages, `I3f9a2c1` for an issue. One made before the project took git-style ids keeps its ordinal: `ST0000`, `ST0000/01`, issue `0000`. Every command takes both, and any unique prefix of at least four hex of a git-style id, or five if they are all digits.

```bash
intent st list                 # list steel threads
intent st new "Title"          # create new
intent st show <id>            # inspect
intent st start <id>           # mark WIP, before any of its packages
intent wp list <thread>        # list work packages
intent wp new <thread> "..."   # create work package
intent wp start <thread>/<pkg> # mark WIP
intent wp done <thread>/<pkg>  # mark done
```

Never create steel thread or work package directories by hand. Always use the CLI.

## Critic Family

Per-language rule enforcement via thin subagents that read the rule library at invocation time: `critic-<lang>` for code, `critic-prose` for prose. `intent claude subagents list` names them. Invoke:

```
Task(subagent_type="critic-<lang>", prompt="review <targets>")
Task(subagent_type="critic-<lang>", prompt="test-check <targets>")
```

The installed Intent tool's headless runner (`intent critic <lang>`: rules armed with a greppable proxy or a named tool such as `shellcheck`; no LLM required) powers the pre-commit gate. Its exit codes, and every other command's, are in `intent llm guide`.

## Rules of the Road

Cross-language principles govern all Intent projects. Every language pack concretises them; the critics enforce them.

- **Highlander** (`IN-AG-HIGHLANDER-001`): there can be only one; no divergent copies of the same concern.
- **PFIC** (`IN-AG-PFIC-001`): Pure Function, Impure Coordination. Read it with `intent claude rules show IN-AG-PFIC-001`.
- **Thin Coordinator** (`IN-AG-THIN-COORD-001`): coordinators parse to call to render; business logic lives elsewhere.
- **No Silent Errors** (`IN-AG-NO-SILENT-001`): every failure surfaces; rescue-and-swallow is forbidden.

Read any of them with `intent claude rules show <id>`. The terse DO / NEVER contract for this project lives in `usage-rules.md`, where the project keeps one.

## Rule Library

The coding-rule library is served by the installed Intent tool, not vendored into this project. Access rules through the CLI below. Each rule carries YAML frontmatter, a Detection heuristic, and bad/good examples. Skills cite rule IDs; critics enforce them.

```bash
intent claude rules list        # enumerate
intent claude rules show <id>   # inspect
intent claude rules validate    # schema check
```

What is installed is read live, never listed here: `intent claude skills list` and `intent claude subagents list`.

## Session Hooks

`.claude/settings.json`, once `intent claude upgrade --apply` has written it, wires Claude Code lifecycle hooks: **SessionStart** (inject context + `/in-session` reminder), **UserPromptSubmit** (strict gate: block first prompt until `/in-session` runs), **Stop** (name the uncommitted paths at the end of a turn; `/in-finish` stays a session-end step).

## Testing Instructions

1. Run the project's tests, as Build and Test Commands says, before making changes, to establish a baseline.
2. Make changes.
3. Run the suite again; confirm no regressions.
4. Add new tests for new functionality.
5. Before commit, the pre-commit gate (installed by `intent claude upgrade --apply`) runs the shipped guards, `intent critic <lang>` on the staged files and `intent doctor`, and refuses the commit on a finding, a refusing guard or a doctor exit 1.

## Commit Guidelines

- Descriptive commit messages; reference steel thread or work package IDs where applicable.
- No AI attribution in commit messages (no `Co-Authored-By`, no tool signatures).
- Small, coherent commits preferred over large batches.

## Additional Resources

In the Intent source repository (https://github.com/matthewsinclair/intent), not this project:

- `intent/docs/working-with-llms.md`: canon tech note (narrative).
- `intent/docs/critics.md`: critic contract.
- `intent/docs/rules.md`: rule library authoring guide.
- `intent/docs/writing-extensions.md`: extension author guide.
- `intent/docs/pre-commit-hook.md`: pre-commit critic gate install + configure.

In this project:

- `intent/llm/MODULES.md`: OPTIONAL module registry (Highlander enforcement). To check for prior art, search with Intent's index first, as the "Finding code" section of AGENTS.md says. Where the project keeps a registry, `intent modules find <name>` searches that as well. `intent init` does not create a registry, so for most projects the index is the whole answer.
- `intent/llm/DECISION_TREE.md`: OPTIONAL code-placement flow chart. `intent init` does not create one; where a project has one, it was chosen for that project and describes that project's own stack.
- `intent/llm/RULES.md`, `intent/llm/ARCHITECTURE.md`: this project's own rules and architecture, seeded empty by `intent init` for the project to author.
- `intent/`: steel threads (`st/`), project docs (`docs/`), work tracking (`wip.md`, `restart.md`); `intent/.config/`: configuration.
- `CLAUDE.md`: Claude-specific overlay.
- `usage-rules.md`: DO / NEVER contract for this project, where it keeps one (seeded by `intent claude upgrade --apply` in the root layout when absent, not seeded in the `.claude/` layout, and never overwritten; `intent init` does not create it).

---

_Generated by Intent v[[INTENT_VERSION]] from `lib/templates/llm/_AGENTS.md`._
