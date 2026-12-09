---
description: "Phoenix LiveView rules: two-phase mount, streams for lists, thin LiveViews and thin controllers"
---

# Phoenix LiveView Essentials

Load the Intent LiveView and Phoenix rule pack into context. LiveView rules are the elixir pack's `lv` category and controller-layer rules its `phoenix` category; read each with `intent claude rules show <id>`.

## Procedure

### 1. Load the LiveView rules

| Rule ID        | Slug                | What it enforces                                                    |
| -------------- | ------------------- | ------------------------------------------------------------------- |
| `IN-EX-LV-001` | `two-phase-mount`   | Guard `subscribe`, timers, async work with `if connected?(socket)`. |
| `IN-EX-LV-002` | `streams-for-lists` | Use `stream/3` for lists that grow; only deltas go over the wire.   |
| `IN-EX-LV-003` | `thin-liveviews`    | LiveView event handlers delegate to the domain; no business logic.  |

### 2. Load the Phoenix controller rules

| Rule ID         | Slug               | What it enforces                                              |
| --------------- | ------------------ | ------------------------------------------------------------- |
| `IN-EX-PHX-001` | `thin-controllers` | Controllers parse, call, shape. No business logic in actions. |

### 3. Additional operational convention

- **`assign_async/3` for slow data loads.** Never block `mount/3` with an expensive query. Wrap it in `assign_async/3` and render a loading state with `<.async_result>`.

### 4. Check Phoenix / LiveView Usage Rules

Read `deps/phoenix/usage-rules/liveview.md`, and `html.md` beside it for HEEx. Upstream Usage Rules govern anything the rules above do not cover.

## Red Flags

| Rationalisation                                          | Reality                                                                |
| -------------------------------------------------------- | ---------------------------------------------------------------------- |
| "Subscribing in mount is fine; it works."                | See IN-EX-LV-001. It does the work twice and wastes the static render. |
| "Assigning the full list is simpler than streams."       | See IN-EX-LV-002. Simpler until the list grows; then it is a refactor. |
| "The business logic is too small to move to the domain." | See IN-EX-LV-003. Even small logic duplicates when Oban needs it.      |
