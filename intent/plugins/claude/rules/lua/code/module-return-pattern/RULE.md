---
id: IN-LU-CODE-005
language: lua
category: code
severity: warning
title: Module return pattern
summary: >
  Every module ends with `return M` exposing a local table of public
  functions. Never rely on side effects on `_G` for modules to be usable;
  callers should work purely through the return value of `require`.
principles:
  - no-silent-errors
applies_to:
  - "**/*.lua"
references:
  - IN-LU-CODE-001
  - IN-AG-NO-SILENT-001
status: active
---

# Module return pattern

A module is what you `require`. Lua's conventional shape is "build a local table, attach functions, return it".

## Problem

Lua's `require(name)` loads the file, executes it, and caches its return value. A file that ends without a `return` gives the caller `true`, not the module. The caller's `logger.info(...)` then fails far from the cause, with "attempt to index a boolean value". A project where some modules return tables, some return functions and some return nothing makes every caller check which shape it got.

The canonical shape, `local M = {}; function M.foo() ... end; return M`, gives the caller a handle they control. `require`'s cache keeps the table identity stable across multiple `require` calls, so calling modules can share state through it deliberately. Globals in a module are IN-LU-CODE-001's concern.

## Detection

Static signals:

- Files that end without a `return` statement.
- Files relying on the side effect of being `require`d rather than its return value.
- Inconsistent return shapes inside a single project: some modules return tables, some return functions, some return nil.

No greppable proxy is authoritative for this rule. `critic-lua` applies it by reading.

## Bad

```lua
-- logger.lua
local M = {}
function M.info(msg) print("[INFO] " .. msg) end
function M.warn(msg) print("[WARN] " .. msg) end
-- no return

-- usage from another file
local logger = require("logger") -- logger is `true`, not M
logger.info("hello")             -- error: attempt to index a boolean value
```

The module builds its table and then drops it. `require` hands back `true`, and the failure shows at the call site, not in `logger.lua`.

## Good

```lua
-- logger.lua
local M = {}

function M.info(msg) print("[INFO] " .. msg) end
function M.warn(msg) print("[WARN] " .. msg) end

return M

-- usage from another file
local logger = require("logger")
logger.info("hello")
```

Caller picks the local name. `require("logger")` returns the same table every time, so modules that want to share state can coordinate through it intentionally.

## When This Applies

- Every `.lua` file intended to be `require`d.
- Configuration modules that return tables (hosts like Neovim consume them via `require`).
- Libraries published to LuaRocks or vendored into host applications.
- A refactor of a global-heavy file into a module.

## When This Does Not Apply

- Application entry points executed with `lua script.lua`: they are not `require`d; no `return` is expected.
- Conventions imposed by a host application: Neovim's `init.lua`, some game engines' `main.lua`. Follow the host's contract there.
- Interactive REPL snippets.

## Further Reading

- Programming in Lua (Ierusalimschy), ch. 15 "Packages" (<https://www.lua.org/pil/15.html>)
- Lua 5.3 Reference Manual §6.3 "Modules" (<https://www.lua.org/manual/5.3/manual.html#6.3>)
- Lua Style Guide (<https://github.com/Olivine-Labs/lua-style-guide>)
- IN-LU-CODE-001: `local` discipline, and the globals half of module hygiene.
