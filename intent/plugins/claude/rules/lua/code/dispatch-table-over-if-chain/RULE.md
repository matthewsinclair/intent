---
id: IN-LU-CODE-006
language: lua
category: code
severity: warning
title: Dispatch table over if-chain for value dispatch
summary: >
  When a function dispatches on one value to different functions, use a
  table of handlers keyed by that value and one lookup. Guard clauses stay
  as `if`.
applies_to:
  - "**/*.lua"
references:
  - IN-EX-CODE-001
status: active
---

# Dispatch table over if-chain for value dispatch

Lua has no pattern matching and no multi-head function definitions. The idiomatic substitute is a table-of-functions keyed by the discriminating value, with one lookup at the call site.

## Problem

Lua has no pattern matching. A chain of `if x.tag == ...` checks makes the reader walk every branch, and each new value adds a clause. A table keyed by the value shows the routing at a glance and adds one row per value.

## Detection

Static signals:

- A function (or returned function) with two or more sibling `if` statements at the same nesting level, each testing equality of the **same field** on the same value (`if x.tag == "..." then`).
- Each branch returns or calls a different function.
- A linear search over a closed set of string / atom values.

Negative signals (rule does not apply):

- Branches compute different values inline (not dispatching to functions).
- Conditions test different fields or derived booleans (guard clauses).
- Only one `if` branch: no dispatch.

No greppable proxy is authoritative for this rule. `critic-lua` applies it by reading.

## Bad

```lua
return function(state, perturbation)
  if perturbation.tag == "phase_entered" then
    return on_phase_entered(state, perturbation)
  end
  if perturbation.tag == "option_selected" then
    return on_option_selected(state, perturbation)
  end
  if perturbation.tag == "character_died" then
    return on_character_died(state, perturbation)
  end
  return state
end
```

A chain of equality checks dispatching on `tag`. The structure is repetitive; the dispatch information is mixed with the dispatch mechanism. Adding a fourth case is a copy-paste-edit operation.

## Good

```lua
local HANDLERS = {
  phase_entered   = on_phase_entered,
  option_selected = on_option_selected,
  character_died  = on_character_died,
}

return function(state, perturbation)
  local handler = HANDLERS[perturbation.tag]
  if handler then return handler(state, perturbation) end
  return state
end
```

The routing is a table you can read at a glance; the dispatcher is a single lookup. Adding a fourth handler is one row.

### Multiple values sharing one handler

When two keys route to identical behaviour, the table makes the sharing visible:

```lua
local function first_hand(state, p, pctx)
  return record_fact(state, p.fact, "self", pctx)
end

local function hearsay(state, p, pctx)
  return record_fact(state, p.fact, p.character_id, pctx)
end

local HANDLERS = {
  evidence_discovered  = first_hand,
  observation_recorded = first_hand,
  dialogue_revealed    = hearsay,
}
```

Two keys pointing to one function is cleaner than two near-duplicate `if` branches.

## When This Applies

- Event hooks dispatching on a `tag` field.
- Parsers dispatching on a token `kind`.
- State machines with named transitions.
- Any function whose primary job is "different incoming kind, different downstream function", with two or more branches at the same level.

## When This Does Not Apply

- **Guard clauses**: early returns on alive checks, nil checks, invariant violations. These are guards, not dispatch. They stay as `if`.
- **Two-arm conditionals** computing different values inline rather than dispatching to functions.
- **Single-branch** `if`: no dispatch to speak of.
- **Branches with non-trivial per-branch preamble** that differs across cases. A function-call dispatch may obscure rather than clarify there; refactor case by case.

## Further Reading

- Programming in Lua (Ierusalimschy), ch. 6 "More about Functions": functions as first-class values, the basis of the dispatch-table idiom (<https://www.lua.org/pil/6.html>)
- Lua-users wiki, "Function Tables" (<http://lua-users.org/wiki/FunctionTables>)
- IN-EX-CODE-001: the Elixir sister rule (multi-head function dispatch via pattern matching); same spirit, different language affordances.
