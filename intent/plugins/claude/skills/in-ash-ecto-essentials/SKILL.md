---
description: "Ash Framework database-access rules: domain code interfaces, actor on query/changeset"
---

# Ash/Ecto Essentials

Load the Intent Ash rule pack. In an Ash project, all database access goes through Ash, never raw Ecto in application code.

## Procedure

### 1. Load the Ash rules

Read each rule on demand. The full text is served by the installed Intent tool via `intent claude rules show <id>`.

| Rule ID         | Slug                   | What it enforces                                                        |
| --------------- | ---------------------- | ----------------------------------------------------------------------- |
| `IN-EX-ASH-001` | `code-interfaces-only` | All web/worker code hits the domain via a code interface, not `Ash.*`.  |
| `IN-EX-ASH-002` | `actor-on-query`       | Actor goes on `for_read/3` or `for_create/3`, not on the terminal call. |

### 2. Check Ash Usage Rules

When the task deepens, read `deps/ash/usage-rules.md` -- plus any topical sub-rules Ash ships in `deps/ash/usage-rules/*.md` -- for the upstream authoritative contract. Intent's rules are a subset; framework Usage Rules are the ground truth for anything this skill doesn't cover.

## Red Flags

| Rationalisation                                          | Reality                                                                         |
| -------------------------------------------------------- | ------------------------------------------------------------------------------- |
| "I'll just `Ash.get!` here; it's one line."              | See IN-EX-ASH-001. The one-line bypass is how policies die quietly.             |
| "Actor on `Ash.read!` is fine; same effect."             | See IN-EX-ASH-002. Not the same -- calculations and policies see `nil`.         |
| "`mix ecto.gen.migration` is faster than `ash.codegen`." | It is also wrong. Ash needs to read your resource DSL to produce the migration. |
