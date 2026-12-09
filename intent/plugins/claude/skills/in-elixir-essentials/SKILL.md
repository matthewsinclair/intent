---
description: "Elixir coding rules: pattern matching, tagged tuples, with-railways, @impl true, Highlander"
rules:
  - IN-EX-CODE-001
  - IN-EX-CODE-002
  - IN-EX-CODE-003
  - IN-EX-CODE-004
  - IN-EX-CODE-005
  - IN-EX-CODE-006
---

# Elixir Essentials

Load the Intent Elixir rule pack.

## Procedure

### 1. Load the production-code rules

Read each rule on demand when the situation matches. The full text of each rule is served by the installed Intent tool via `intent claude rules show <id>`.

| Rule ID          | Slug                              | What it enforces                                           |
| ---------------- | --------------------------------- | ---------------------------------------------------------- |
| `IN-EX-CODE-001` | `pattern-match-over-conditionals` | Multi-clause heads beat nested `if`/`case` on shape.       |
| `IN-EX-CODE-002` | `tagged-tuple-returns`            | `{:ok, v}` / `{:error, r}` instead of bare `nil`.          |
| `IN-EX-CODE-003` | `impl-true-on-callbacks`          | `@impl true` on every behaviour callback.                  |
| `IN-EX-CODE-004` | `with-for-railway`                | Chain fallible operations with `with`, not nested `case`.  |
| `IN-EX-CODE-005` | `no-silent-failures`              | Never `rescue _ -> :ok`; failures are handled or raised.   |
| `IN-EX-CODE-006` | `module-highlander`               | One canonical module per concern; no divergent duplicates. |

### 2. Additional operational conventions

These are not yet first-class rules in the library; treat them as mandatory style.

- **Assertive data access.** `struct.field` for required keys (fails fast). `map[:key]` only for genuinely-optional keys. Pattern-match to destructure.
- **No debug artifacts.** Strip `IO.inspect/2`, `dbg()` and debug `IO.puts` before commit.

### 3. Check Usage Rules for framework behaviour

If the task touches a framework, read its Usage Rules. A dep ships them at `deps/<dep>/usage-rules.md`, in `deps/<dep>/usage-rules/*.md`, or both, so look in both places. Read `deps/<dep>/AGENTS.md` where a dep ships one.

## Red Flags

| Rationalisation                         | Reality                                                                      |
| --------------------------------------- | ---------------------------------------------------------------------------- |
| "A single `if` is fine here."           | See IN-EX-CODE-001. If the branch is on shape, use multi-clause.             |
| "I'll return `nil` on not-found."       | See IN-EX-CODE-002. Tag failure; callers must see it.                        |
| "@impl true is clutter."                | See IN-EX-CODE-003. Without it, a misspelt callback compiles and never runs. |
| "Nested `case` is clearer than `with`." | See IN-EX-CODE-004. Three-deep pyramid is the Elixir arrow-code.             |
| "I'll just `rescue _ -> :ok` for now."  | See IN-EX-CODE-005. "For now" becomes production's silent failure.           |
