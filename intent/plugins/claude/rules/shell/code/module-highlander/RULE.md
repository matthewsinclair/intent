---
id: IN-SH-CODE-006
language: shell
category: code
severity: warning
title: One helper function per concern across bin/
summary: >
  Helper functions live in one place. When a new script in a multi-script
  project needs an error-printer, a version-getter, or a config-parser, it
  sources the shared library rather than re-implementing the function.
  Shell codebases drift fastest when every script carries its own copy
  of `die()`.
principles:
  - highlander
applies_to:
  - "bin/*"
  - "**/*.sh"
references:
  - IN-AG-HIGHLANDER-001
related_rules:
  - IN-EX-CODE-006
status: active
---

# One helper function per concern across bin/

There can be only one `die()`. Copies drift.

## Problem

Shell scripts accumulate by copy-paste. A new dispatcher command needs `die()`, so the author copies the four-line function from a sibling. Six months later, one copy prints to `stderr` with a prefix, another prints without, a third exits with `1`, a fourth exits with the `$?` it received. The behaviour of "what does `die()` do in script X?" depends on which script and which era of authoring, and nobody notices until the error messages start looking inconsistent in production.

The remedy is the Highlander Rule applied at the shell layer: one helper function per concern, one location, every script sources it. Any new `die()` / `warn()` / `read_version()`-style helper has a canonical home, such as `lib/common.sh`, and scripts that need it source it.

The secondary benefit: changes to the helper propagate to every caller at once. No more "fix this bug in four different scripts".

## Detection

Static signals:

- Multiple scripts defining a function with the same name (`grep -l '^die()' bin/*`).
- Nearly identical function bodies across scripts (a `diff` would show one or two trivial differences).
- A new script that does not source the project's shared helper library and yet invokes helpers such as `die` or `warn`.
- Pull requests adding a utility function to one script while an identical function already exists in the shared library.

No greppable proxy is authoritative for this rule: it needs a count across files, which neither a grep nor shellcheck gives. `critic-shell` applies it by reading.

## Bad

```bash
#!/bin/bash
# bin/new_tool: yet another dispatcher

die() {
  echo "Error: $1" >&2
  exit 1
}

# ... dispatcher body ...
```

`die` already exists in `lib/common.sh`; this copy will drift.

## Good

```bash
#!/bin/bash
# bin/new_tool: yet another dispatcher
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/../lib/common.sh"

# Everything that follows uses the canonical die(), warn(), etc.
[ -f VERSION ] || die "VERSION missing"

# ... dispatcher body ...
```

`die` comes from one place. Bug fixes and refactors happen once.

## When This Applies

- Any multi-script project where helpers cross script boundaries.
- Shell libraries in larger projects (`lib/common.sh`, `scripts/bootstrap.sh`) whose existence is the shared-helper architecture.
- A helper copied from another script rather than sourced, or one more definition of a utility that already exists elsewhere.

## When This Does Not Apply

- Genuinely one-off scripts that have no siblings. A `bin/one-time-backfill` run once and deleted does not benefit from the Highlander discipline.
- Scripts bundled for deployment to a system where sourcing is impossible (installer payload, embedded-systems bootstrap). Use a build step to inline the shared content rather than duplicating by hand.
- Teaching examples where the duplication is pedagogical.

## Further Reading

- IN-AG-HIGHLANDER-001: the agnostic principle this concretises.
- IN-EX-CODE-006: the Elixir module-Highlander counterpart (same logic, different language).
