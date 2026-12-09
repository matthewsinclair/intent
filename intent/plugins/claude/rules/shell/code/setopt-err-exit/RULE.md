---
id: IN-SH-CODE-004
language: shell
category: code
severity: warning
title: setopt err_exit pipe_fail no_unset in zsh
summary: >
  Zsh's equivalent of bash strict mode is `setopt err_exit pipe_fail
  no_unset`. Semantics diverge from bash on specific corner cases
  (subshell behaviour, trap interactions), so name each option
  explicitly rather than assume bash-compatible defaults.
principles:
  - no-silent-errors
applies_to:
  - "**/*.zsh"
tags:
  - zsh-specific
references:
  - IN-AG-NO-SILENT-001
related_rules:
  - IN-SH-CODE-003
  - IN-SH-CODE-005
status: active
---

# setopt err_exit pipe_fail no_unset in zsh

Zsh is not bash. `set -euo pipefail` works in zsh, but the idiomatic form uses `setopt` and exposes the semantic differences.

## Problem

Zsh accepts `set -euo pipefail` for bash compatibility, but its native form is `setopt err_exit pipe_fail no_unset`. `err_exit` differs from bash `-e` in traps and subshells, so name each option.

For scripts genuinely targeting zsh (shebang `#!/bin/zsh`), use `setopt`. For cross-shell scripts, either pick a dominant shell or add a dialect check at the top.

## Detection

Static signals:

- Zsh scripts (shebang `#!/bin/zsh`) that begin with `set -e` only, or no `set`/`setopt` at all.
- Cross-shell scripts that set `set -e` and rely on identical behaviour under zsh without documentation.
- Zsh scripts that use bash-only syntax without `emulate -L sh` or `emulate -L ksh`.

No greppable proxy is authoritative for this rule, and no tool reads zsh (shellcheck refuses it with SC1071). `critic-shell` applies it by reading.

## Bad

```zsh
#!/bin/zsh
# A deployment script.

release_dir=/tmp/release
mkdir $release_dir
cp -r dist/* $release_dir/
```

No strict mode, no explicit dialect. Unquoted variables (IN-SH-CODE-001 violation) compound the problem.

## Good

```zsh
#!/bin/zsh
setopt err_exit pipe_fail no_unset

# A deployment script.
release_dir="/tmp/release"
target="${1:?target host required}"

mkdir -p "$release_dir"
cp -r dist/* "$release_dir/"
rsync -a "$release_dir/" "$target:/opt/app/"
```

Explicit zsh strict mode. Script fails loudly on any step. Required args checked.

## When This Applies

- Every `#!/bin/zsh` or `#!/usr/bin/env zsh` script.
- Zsh autoload functions under `$fpath`.
- Zsh completion definitions where a bug would fire repeatedly per tab-key press.
- Cross-shell scripts that must behave strictly under both bash and zsh.

## When This Does Not Apply

- Interactive `.zshrc`: users want tolerant startup behaviour; one failing theme line shouldn't leave them at a broken prompt.
- Scripts that run under `emulate sh` and set their strict options in sh form (`set -eu`): emulation turns none of them on, so the `set` line is what arms them.
- Scripts explicitly targeting both shells that set `set -e` and document the accepted behavioural differences.

## Further Reading

- Zsh manual, `setopt` (<https://zsh.sourceforge.io/Doc/Release/Options.html>)
- Z-Shell FAQ, Chapter 2 "How does zsh differ from...?" (<https://zsh.sourceforge.io/FAQ/zshfaq02.html>)
- IN-SH-CODE-003: the bash equivalent (`set -euo pipefail`) with rationale.
- IN-SH-CODE-005: no-silent-exit-codes applies across both shells.
- IN-AG-NO-SILENT-001: the agnostic principle this rule concretises.
