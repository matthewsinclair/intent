---
id: IN-RS-TEST-004
language: rust
category: test
severity: style
title: Trim test debuginfo
summary: >
  One `[profile.dev] debug = "line-tables-only"` at the workspace root reaches
  every test target, keeping file and line in a backtrace while dropping the
  detail only a debugger reads.
applies_to:
  - "**/Cargo.toml"
related_rules:
  - IN-RS-TEST-003
status: active
---

# Trim test debuginfo

One key at the workspace root makes every test binary smaller and faster to link.

## Problem

Cargo's default `dev` profile is `debug = true`: full debuginfo, emitted and linked into every test binary. `cargo test` inherits `dev`, so **one key at the workspace root reaches every test target**, with no `[profile.test]` beside it. `line-tables-only` keeps the file and line a person actually reads off a failure and drops the type and variable detail only a debugger consumes.

## Detection

Static signals:

- A workspace root `Cargo.toml` with no `[profile.dev]` section, or one carrying `debug = true`.

No greppable proxy is authoritative for this rule: the violation is a missing key, and a grep for `debug = true` matches a comment. `critic-rust` applies it in review.

## Bad

```toml
# workspace root: no profile at all. Every test binary carries full debuginfo.
[workspace]
members = ["crates/a", "crates/b"]
```

## Good

```toml
[profile.dev]
# `cargo test` inherits `dev`, so one key here reaches every test target.
debug = "line-tables-only"
```

## When This Applies

- Every cargo workspace, whether or not it has consolidated its test targets.
- A new cargo workspace, when you set it up.

## When This Does Not Apply

- A debugging session wanting full detail: override on the command line rather than committing a profile change that costs every future run.

## Further Reading

- Intent's tech note tn001, "One test target per crate" (<https://github.com/builtwith-intent/intent/blob/main/intent/docs/notes/tn001-one-test-target-per-crate.md>), part 4.
- The cargo book, profile inheritance and `[profile.dev]`.
