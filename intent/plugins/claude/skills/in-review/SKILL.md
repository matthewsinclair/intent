---
description: "Two-stage code review: spec compliance then rule-library compliance via critic-<lang>"
chains_to: ["in-verify"]
---

# Two-Stage Code Review

Review code in two distinct passes. Do not combine them -- each pass has a different focus.

## When to invoke

- After completing a work package or significant task
- Before marking a steel thread as done
- When the user asks for a code review

## Procedure

### Stage 1: Spec compliance

Does the implementation match the plan?

Checklist:

- [ ] All deliverables from the WP/ST `info.md` are implemented
- [ ] No extra features added beyond what was planned
- [ ] File paths match what was specified in the plan
- [ ] Edge cases identified in the design are handled
- [ ] No "TODO" or "FIXME" left unresolved from the plan

**For Elixir projects with test specifications**: delegate to the `diogenes` agent for test-spec validation. Provide the design doc and the implementation; ask diogenes to verify alignment between spec and tests.

### Stage 2: Rule-library compliance

Is the code consistent with the Intent rule library? This stage dispatches to the right `critic-<lang>` subagent based on the project's ecosystem.

#### Language dispatch

Read the project's declared languages, one per line, with the binary that parses `intent/.config/config.json`:

```bash
intent lang declared
```

For each language listed, dispatch to its critic subagent. Code languages map directly: `elixir` -> `critic-elixir`, `rust` -> `critic-rust`, `swift` -> `critic-swift`, `lua` -> `critic-lua`, `shell` -> `critic-shell`. The prose disciplines both map to the one `critic-prose`: `author` (books + courseware) and `content` (web pages + posts) each dispatch to `critic-prose`.

#### Generic rule checklist (applies to every language)

Confirm no concretised-by rule is violated at the agnostic level:

- [ ] `IN-AG-HIGHLANDER-001` -- no duplicated code paths. To check for prior art, search with Intent's index first, as the "Finding code" section of AGENTS.md says. Where the project keeps a registry, `intent modules find <name>` searches that as well.
- [ ] `IN-AG-THIN-COORD-001` -- coordinators parse -> call -> render
- [ ] `IN-AG-PFIC-001` -- Pure Function, Impure Coordination. **Read it before checking it: `intent claude rules show IN-AG-PFIC-001`.**
- [ ] `IN-AG-NO-SILENT-001` -- no rescue-and-swallow, no discarded fallible results

#### Delegate to `critic-<lang>`

The critic reads the rule library, applies each rule's Detection heuristic, and emits a report grouped by severity (CRITICAL, WARNING, RECOMMENDATION, STYLE). The skill invokes each critic with `review` on the code and `test-check` on the tests, then reports the union:

```
Task(subagent_type="critic-elixir", prompt="review lib/**/*.ex")
Task(subagent_type="critic-elixir", prompt="test-check test/**/*_test.exs")
Task(subagent_type="critic-rust",   prompt="review src/**/*.rs")
Task(subagent_type="critic-swift",  prompt="review Sources/**/*.swift")
Task(subagent_type="critic-lua",    prompt="review src/**/*.lua")
Task(subagent_type="critic-shell",  prompt="review bin/* scripts/*")
Task(subagent_type="critic-prose",  prompt="review docs/**/*.md")
```

The pre-commit gate runs the headless `intent critic <lang>` over the staged files at commit. It applies only the rules armed with a greppable proxy or a named tool, so it is a floor under this review, not a second copy of it.

**Prose projects (`author` or `content` in `languages`)**: run `critic-prose`'s mechanical `review` tier on the prose targets (`.md`/`.mdx`/`.html`). Its `craft-check` tier and `/in-detrope` run only on instruction. A prose-only project runs no code critic.

**Polyglot projects**: invoke each critic with a target glob narrowed to its own subtree. If `languages` is empty, no language critic runs; only the checklist above applies.

**Project-local config**: critics honour `.intent_critic.yml` at the project root for `disabled:` and `severity_min:`. `intent claude rules contract` prints the critic contract, and `intent claude upgrade --apply` seeds a `.intent_critic.yml` that shows a `disabled:` example.

### Stage 3: After both stages

- Fix critical issues before proceeding
- Log non-critical issues with `intent issues add "<title>" --severity low --body "<detail>"` (or in the thread's attached `tasks.md`, if it carries one)
- Invoke `/in-verify` to confirm fixes
