# [[PROJECT_NAME]] Usage Rules

This file is [[PROJECT_NAME]]'s DO / NEVER contract. `AGENTS.md` carries the Intent tooling. This file is seeded once and never overwritten.

This is [[PROJECT_NAME]]'s own hand-authored contract. It is not one of the `deps/<pkg>/usage-rules.md` files that Hex packages ship for the `usage_rules` library, which share its filename.

## Project conventions

<!--
Project-specific DO / NEVER rules. Terse and imperative. Examples:

- Use `mix format` before every commit.
- Tests live beside modules (`lib/foo/bar.ex` -> `test/foo/bar_test.exs`).
- Never commit directly to `main`; open a PR.
- Business logic lives in service modules, not in controllers or LiveViews.
-->

## NEVER DO

- Never edit `AGENTS.md` directly; `intent agents sync` regenerates it.
- Never edit the hook stanzas in `.claude/settings.json`; re-apply them with `intent claude upgrade --apply`.
- Never bypass the pre-commit hook with `--no-verify` on shared branches without a justification in the commit message.
- Never edit `status:` fields in a thread's frontmatter; use the `intent st` and `intent wp` lifecycle verbs.

<!-- Add project-specific NEVER DOs here. -->
