---
id: IN-RS-CODE-001
language: rust
category: code
severity: critical
title: Result over panic in library code
summary: >
  `.unwrap()`, `.expect()`, and `panic!()` in library code crash every caller.
  Prefer `Result<T, E>` and `?` so consumers can recover. Panics belong in
  `main()`, tests, and documented-infallible invariants only.
principles:
  - no-silent-errors
applies_to:
  - "src/**/*.rs"
references:
  - IN-AG-NO-SILENT-001
related_rules:
  - IN-RS-CODE-004
critic_tool: clippy
critic_tool_context: workspace
critic_tool_codes: [clippy::unwrap_used, clippy::expect_used, clippy::panic]
status: active
---

# Result over panic in library code

Library code must never decide that a caller's program should die. Return `Result` and let the caller choose.

## Problem

`.unwrap()` and `panic!()` terminate the current thread. In a binary, that is a user-facing crash. In a library, it is a crash inside _someone else's_ program (a web server, a CLI tool, a GUI app), which had no way to anticipate your failure mode. The caller's error handling, logging, retries, and graceful shutdown all bypass; the process dies with a stack trace nobody planned for.

Beyond the production impact, `.unwrap()` hides the API's fallibility. A signature `fn load(id: u32) -> User` tells the reader "this cannot fail". A signature `fn load(id: u32) -> Result<User, Error>` tells the reader "handle the error". The second one is honest; the first lies until it panics.

## Detection

Static signals (Clippy lints `unwrap_used`, `expect_used`, `panic` are the canonical enforcers):

- `.unwrap()` or `.unwrap_or_else(|| panic!(..))` on an `Option` or `Result` in non-test code.
- `.expect("...")` outside tests. Even with a message, this is still a panic.
- Bare `panic!()`, `unreachable!()`, or `todo!()` in production paths.
- `assert!`, `assert_eq!`, `debug_assert!` used for input validation in a library API rather than invariant checks.

Tool-armed on clippy: `unwrap_used`, `expect_used`, `panic`, all in the opt-in `restriction` group. Run them on the library targets without `--all-targets`, so colocated `#[cfg(test)]` code stays out. Context is `workspace`: a per-file run reports the rule ARMED but NOT RUN HERE.

## Bad

```rust
use crate::db;

pub fn load(id: u32) -> User {
  let user = db::find(id).unwrap();
  user
}

pub fn parse_port(s: &str) -> u16 {
  s.parse().expect("port must be numeric")
}
```

Both functions panic on normal failure paths (missing user, bad input). Callers have no way to recover; they crash with the caller's thread.

## Good

```rust
use crate::db;

#[derive(thiserror::Error, Debug)]
pub enum Error {
  #[error("user {0} not found")]
  NotFound(u32),
  #[error("invalid port: {0}")]
  InvalidPort(String),
}

pub fn load(id: u32) -> Result<User, Error> {
  db::find(id).ok_or(Error::NotFound(id))
}

pub fn parse_port(s: &str) -> Result<u16, Error> {
  s.parse().map_err(|_| Error::InvalidPort(s.into()))
}
```

Callers use `?` to propagate or `match` to handle. The API surface tells the truth.

## When This Applies

- Any function exported from a library crate that wraps a fallible operation: I/O, parsing, database lookup, network.
- An `Option` or `Result` that an upstream API returns.
- Internal helpers called from exported functions: propagating an `Option::None` up with `.unwrap()` leaks the panic through the public API boundary.
- Parser / validator / deserialiser entry points where user or network input is involved.

## When This Does Not Apply

- Binary crate `main()` where the application-level decision is "crash on unexpected state". `.expect("CONFIG must be set")` at startup is reasonable.
- Unit and integration tests and benches: panic _is_ the failure mechanism.
- Invariants the compiler cannot verify but the author can. A `// SAFETY:` or `// INVARIANT:` comment plus `.unwrap()` on `Option<T>` where the `Some` case is structurally guaranteed is acceptable, but rare.
- A test-support library crate, whose panic is how the test calling it fails. Its library code exists to be called from tests, so its panic IS the failing test's report, and turning it into a `Result` would hand every test a value to unwrap.

## Further Reading

- Rust API Guidelines, "Error types are meaningful and well-behaved" (C-GOOD-ERR) (<https://rust-lang.github.io/api-guidelines/interoperability.html#error-types-are-meaningful-and-well-behaved-c-good-err>)
- Clippy lints: `clippy::unwrap_used`, `clippy::expect_used`, `clippy::panic`
- The Rust Programming Language, ch. 9 "Error Handling" (<https://doc.rust-lang.org/book/ch09-00-error-handling.html>)
- IN-RS-CODE-004: error type selection (`thiserror` for libraries, `anyhow` for binaries).
- IN-AG-NO-SILENT-001: the agnostic no-silent-errors principle this rule concretises.
