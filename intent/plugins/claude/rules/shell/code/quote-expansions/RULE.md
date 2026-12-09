---
id: IN-SH-CODE-001
language: shell
category: code
severity: critical
title: Always quote variable expansions
summary: >
  Every variable expansion goes in double quotes: `"$var"`, `"${arr[@]}"`,
  `"$(cmd)"`. Bare `$var` undergoes word-splitting and pathname expansion,
  which silently breaks on filenames with spaces, globs, and empty
  arguments.
applies_to:
  - "**/*.sh"
  - "**/*.bash"
  - "**/*.zsh"
  - "bin/*"
related_rules:
  - IN-SH-CODE-005
critic_tool: shellcheck
critic_tool_context: per-file
critic_tool_codes: [SC2086, SC2046, SC2206, SC2068]
status: active
---

# Always quote variable expansions

Unquoted `$var` is word-splitting plus pathname expansion in bash, every time, and in zsh under `sh` or `ksh` emulation. Quote it in both.

## Problem

Bash and zsh (in its POSIX-emulation mode) perform word-splitting and pathname expansion on unquoted variable references. `rm $file` where `$file` is `"My Documents"` becomes `rm My Documents`: two arguments, neither of which exist. `cp $src $dst` where `$src` is empty becomes `cp $dst`: a `cp` with one argument that typically fails in a confusing way. `for f in $files` where `$files` contains a `*` expands every matching filename in `$PWD`, often with catastrophic results.

Double quoting is the universal fix. `"$var"` is expanded but not split, not globbed. `"${arr[@]}"` expands an array to one argument per element, preserving empty elements. `"$(cmd)"` captures command output without splitting on internal newlines.

The mistake is not catching this until production: the dev's home directory has no spaces, the CI runner has no spaces, the user's `~/My Stuff` has spaces, and the script silently produces wrong output for months.

## Detection

Static signals:

- Bare `$var` in command arguments: `rm $file`, `mv $src $dst`, `echo $msg`.
- `$(...)` unquoted in assignments or arguments: `result=$(cmd)` is fine for scalars; `args=$(cmd)` fed to another command is risky.
- `${arr[@]}` without surrounding quotes: this is _especially_ dangerous, because it collapses empty elements and splits the rest.
- Test expressions: `[ -f $file ]` fails on filenames with spaces; use `[ -f "$file" ]` or `[[ -f $file ]]`.

Tool-armed on shellcheck: SC2086, SC2046, SC2206, SC2068. A parser does not fire inside a comment or a quoted string, which a regex cannot avoid. shellcheck refuses zsh (SC1071), so for a `.zsh` file the run reports this rule as declined; `critic-shell` reads it.

## Bad

```bash
#!/bin/bash
file="$1"
other_files=$(find . -name '*.log')

rm $file
for f in $other_files; do
  echo Processing $f
  cp $f $BACKUP_DIR
done
```

Fails the moment any filename contains a space, a glob character, or the variable is empty.

## Good

```bash
#!/bin/bash
file="$1"

# Collect filenames safely with find -print0 + read -d ''.
other_files=()
while IFS= read -r -d '' f; do other_files+=("$f"); done < <(find . -name '*.log' -print0)

rm "$file"
for f in "${other_files[@]}"; do
  echo "Processing $f"
  cp "$f" "$BACKUP_DIR"
done
```

Every expansion is quoted. Filenames with spaces, globs, and other special characters flow through untouched.

## When This Applies

- Every new shell script or shell function.
- Every variable reference in an argument position, test, or string context.
- Arrays in particular: `"${arr[@]}"` is the invariant. Unquoted is always wrong.

## When This Does Not Apply

- Intentional word-splitting: rare. Put `# shellcheck disable=SC2086 # deliberate splitting of whitespace-separated list` on the line above; the directive is what turns the alert off, in shellcheck and therefore in the headless gate, and a comment that merely names the code does not.
- `[[ ]]` right-hand sides of comparison operators. Bash does not split there, but keep quotes for consistency: readers who scan for violations learn to skip any `[[ ]]` context.
- `case "$var" in ... esac` patterns: inside the `in ... esac`, word-splitting rules differ; still, keep the matching variable quoted.

## Further Reading

- BashFAQ #50: "I'm trying to put a command in a variable" (<https://mywiki.wooledge.org/BashFAQ/050>)
- ShellCheck SC2086 (<https://www.shellcheck.net/wiki/SC2086>), SC2046, SC2068
- Google Shell Style Guide, Quoting (<https://google.github.io/styleguide/shellguide.html#quoting>)
