---
id: IN-LU-CODE-004
language: lua
category: code
severity: critical
title: pcall for error boundaries, tagged results
summary: >
  Wrap fallible calls in `pcall` at the boundary where you need to recover.
  Return tagged results (`ok, result_or_err`) so callers can branch
  explicitly. Never use `error(...)` as a general control-flow mechanism
  and never ignore `pcall`'s first return value.
principles:
  - no-silent-errors
applies_to:
  - "**/*.lua"
references:
  - IN-AG-NO-SILENT-001
related_rules:
  - IN-LU-CODE-001
status: active
---

# pcall for error boundaries, tagged results

Lua errors are exceptional. Either let them propagate and crash, or catch them deliberately with `pcall` and return a tagged result.

## Problem

Lua's error model is minimal: `error(msg)` raises, errors propagate up the call stack via `longjmp`-like mechanics, and `pcall(f, ...)` is the only way to catch them. Unlike Python's `try`/`except` or Java's typed exceptions, there is no structural help: a caller who forgets to wrap a risky call gets crashed; a caller who wraps too broadly silently swallows bugs.

The discipline: use `pcall` at exactly the boundary where recovery is meaningful. Inside the boundary, let `error` raise. At the boundary, call `pcall`, then branch explicitly on the `ok` flag, then return a tagged result to your own caller (`return true, value` or `return false, reason`). The boundary is explicit; above it, callers can `assert`, retry, log, or propagate on their own terms.

Lua has a second error convention: many functions do not raise, but return `nil` and a message. `io.open` does this, and so does `dkjson.decode`, which returns `nil`, a position and a message on bad JSON. `pcall` does not catch these. Test the return value.

The worst shape is `pcall(f)` with the return values discarded: `pcall` becomes a silent error swallower that lets the program continue in an invalid state. Just as bad: `local _, _ = pcall(f)` with both returns thrown away.

## Detection

Static signals:

- `pcall(f, ...)` where the return values are discarded or bound to `_`.
- `pcall` wrapping a call that cannot `error` (defensive over-use), eg `pcall(dkjson.decode, s)`, which returns `true, nil` on bad JSON.
- Module entry points that call risky libraries without any `pcall`: the error propagates to the embedding host.
- Error messages passed as bare strings with no structure: `error("bad")` vs `error({code = "bad_input", msg = "..."})`.
- `xpcall` without a handler that actually inspects the error.

No greppable proxy is authoritative for this rule. `critic-lua` applies it by reading.

## Bad

```lua
local function load_plugin(path, plugin)
  local content = io.open(path):read("*a")
  pcall(plugin.setup, dkjson.decode(content))
end
```

`io.open` returns `nil` on failure, and `:read` on `nil` errors and crashes the host. `dkjson.decode` returns `nil` on bad JSON, so `setup` gets `nil`. The result of `pcall` is discarded, so a plugin whose `setup` failed reads as loaded.

## Good

```lua
local dkjson = require("dkjson")

local M = {}

function M.load_plugin(path, plugin)
  local file, open_err = io.open(path, "r")
  if not file then
    return false, "open failed: " .. open_err
  end
  local content = file:read("*a")
  file:close()

  -- dkjson.decode does not raise: it returns nil, a position and a message.
  local parsed, _, err = dkjson.decode(content)
  if parsed == nil then
    return false, "json parse failed: " .. tostring(err)
  end

  -- plugin.setup is user code and can call error(): pcall is the boundary.
  local ok, setup_err = pcall(plugin.setup, parsed)
  if not ok then
    return false, "plugin setup failed: " .. tostring(setup_err)
  end
  return true
end

return M

-- Caller: the plugin loader skips a plugin that fails, and says why.
local ok, err = M.load_plugin(path, plugin)
if not ok then
  log.warn("plugin skipped: %s", err)
end
```

Every failure has a named path. The caller branches on `ok`. No crash leaks out.

## When This Applies

- Any function that wraps a library known to call `error(...)` (`cjson`, host-application APIs).
- Module public APIs that want to express "this can fail" structurally, without using `error`.
- Plugin / extension architectures running user-supplied code.
- File I/O, network I/O, JSON parsing, regex compilation.

## When This Does Not Apply

- Invariant violations (a broken assertion about internal state): `assert` / `error` crashes loudly, which is what you want.
- Startup: config file unreadable at program launch, let it crash with a stack trace.
- Tests: `assert` is the failure mechanism; `pcall` wrapping defeats the test.
- Hot paths where `pcall`'s cost (stack-unwind setup) matters and the call is known to be safe.

## Further Reading

- Programming in Lua (Ierusalimschy), ch. 8.4 "Error Handling and Exceptions" (<https://www.lua.org/pil/8.4.html>)
- Lua 5.3 Reference Manual §6.1 "Basic Functions": `pcall`, `xpcall`, `error` (<https://www.lua.org/manual/5.3/manual.html#6.1>)
- Lua Wiki, "Error Handling" (<http://lua-users.org/wiki/ErrorHandling>)
- IN-AG-NO-SILENT-001: ignoring `pcall`'s first return is a silent-error flagship example.
