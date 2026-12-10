---
id: IN-RS-TEST-003
language: rust
category: test
severity: warning
title: One declared test target per crate
summary: >
  A crate with integration tests turns off automatic discovery and declares its
  targets. Under the default `autotests = true` every `.rs` under `tests/`
  becomes its own target: a separate compile and a full link of the crate and
  all its dependencies.
applies_to:
  - "**/Cargo.toml"
references: []
related_rules:
  - IN-RS-TEST-001
  - IN-RS-TEST-004
status: active
---

# One declared test target per crate

Cargo's default is one linked binary per test file. Nothing warns you, and it grows one file at a time.

## Problem

Under `autotests = true` (the default, in force whenever the key is absent), **every `.rs` file directly under a crate's `tests/` directory becomes its own cargo target.** Each is a separate compile and a separate full link against the crate and its whole dependency graph.

It is invisible in the output, it is nobody's decision, and it is paid on every `cargo test`.

The fix is `autotests = false` and a declared `[[test]]` target in the manifest, plus a `tests/suite.rs` whose members are `#[path]` module declarations. Use `#[path]` so that no test file moves, and nothing that cites a test by path breaks.

Turning discovery off makes an unlisted `tests/*.rs` compile as nothing, with no report. Ship `autotests = false` with a guard that fails on an orphan file.

Cargo stops at the first failing target, so a bare `cargo test` hides the results of every target after it: pass `--no-fail-fast` at every `cargo test` call site in the same change.

## Detection

Static signals:

- A crate directory holding `tests/*.rs` whose `Cargo.toml` carries no `autotests` key.
- `autotests = false` with no `[[test]]` declared: any file under `tests/` is compiled by nothing.
- `cargo test --workspace --no-run 2>&1 | grep -c 'Executable tests/'` returning more targets than the manifests declare.

No greppable proxy is authoritative for this rule. The violation is a missing key, and a grep for the key also matches a comment that documents it. Enforce it with a workspace test that strips comments; `critic-rust` applies it in review.

## Bad

```toml
# crates/mycrate/Cargo.toml: one linked binary per file under tests/
[package]
name = "mycrate"
```

```toml
# Worse: discovery off, nothing declared. Passes today; the first file
# added under tests/ is compiled by nothing and runs nowhere.
autotests = false
```

## Good

```toml
autotests = false

[[test]]
name = "suite"
path = "tests/suite.rs"
```

```rust
// tests/suite.rs: the files stay exactly where they were.
#[path = "cli_routing.rs"]
mod cli_routing;

// The orphan guard's own declaration is load-bearing: dropped from the suite it
// stops being compiled and stops reporting, which is its own defect applied to
// itself. No test closes that. Do not tidy it away.
#[path = "no_orphan_suite_member.rs"]
mod no_orphan_suite_member;
```

## When This Applies

- Any crate with at least one `.rs` directly under `tests/`.
- A new crate at the moment it gains its first integration test. Greenfield is the cheapest time, with nothing to migrate.
- A review of a `Cargo.toml` whose crate gained a `tests/` directory.

## When This Does Not Apply

- A crate whose tests are entirely inline `#[cfg(test)]` modules. There is no `tests/` directory, nothing is auto-discovered, and setting `autotests = false` would only arm the quiet hole. Leave the default and guard the transition instead.
- A test that genuinely needs process isolation (it changes the process cwd, binds a fixed port, or drives a per-process watch stream). It keeps its own `[[test]]`, and the reason belongs at the declaration. **Ask what the test asserts: a test asserting something about the process it runs in wants its own process; a test asserting something about the product wants the product fixed.**

## Further Reading

- Intent's tech note tn001, "One test target per crate" (<https://github.com/builtwith-intent/intent/blob/main/intent/docs/notes/tn001-one-test-target-per-crate.md>): the ruling, its measured cost, and the verification traps.
- The cargo book, `autotests` and target auto-discovery.
