---
id: IN-RS-CODE-002
language: rust
category: code
severity: warning
title: Ownership before clone
summary: >
  Reflexive `.clone()` to silence the borrow checker is a smell. Prefer
  borrows (`&T`, `&mut T`, `&[T]`, `&str`) and move semantics; clone only
  when a new owned value is genuinely required.
applies_to:
  - "src/**/*.rs"
related_rules:
  - IN-RS-CODE-001
critic_tool: clippy
critic_tool_context: workspace
critic_tool_codes: [clippy::clone_on_copy, clippy::needless_pass_by_value]
status: active
---

# Ownership before clone

Think about who owns the data first. Clone is the fallback when ownership truly needs to split, not the first response to a borrow-checker error.

## Problem

The Rust borrow checker teaches by example: return an owned `Vec<T>` and you pay for an allocation, take a `&[T]` and you do not. Reflexive `.clone()` to make an error go away hides that lesson. Small clones are free in microbenchmarks; they are expensive in hot paths, serialisation loops, request handlers, trait impls that run per-element. Large clones (a `Vec<LargeStruct>`, a deserialised JSON tree) allocate, copy, and drop on every call.

The second cost is conceptual. A signature that takes `Vec<T>` by value tells the caller "I need to own this; you will not have it afterwards". A signature that takes `&[T]` says "I just read from it; keep your copy". Conflating the two blurs the contract.

## Detection

Static signals:

- `.clone()` calls in function bodies where the cloned value is only read (never mutated, never moved into an owned collection).
- Function signatures that take `Vec<T>` / `String` / `HashMap<K, V>` when the body only iterates, reads, or slices.
- `.to_owned()` immediately after `.clone()`: a double allocation.
- `.clone()` on iterator elements inside `.map(|x| x.clone())` where `.copied()` or `.cloned()` with a borrow would be cheaper.

Tool-armed on clippy, workspace context: `clone_on_copy` (in `clippy::all`) and `needless_pass_by_value` (pedantic, opt-in). `redundant_clone` answers the main signal, but it is a nursery lint and can give false positives, so it is not a tool code: a reviewer reads for it. A per-file run reports the rule ARMED but NOT RUN HERE.

## Bad

```rust
pub fn sum_lengths(items: Vec<String>) -> usize {
  let copy = items.clone();
  copy.iter().map(|s| s.len()).sum()
}

pub fn find_user(users: Vec<User>, id: u32) -> Option<User> {
  users.iter().find(|u| u.id == id).cloned()
}
```

`sum_lengths` takes ownership it does not need, then clones again for no reason. `find_user` forces the caller to hand over the whole `Vec`.

## Good

```rust
pub fn sum_lengths(items: &[String]) -> usize {
  items.iter().map(|s| s.len()).sum()
}

pub fn find_user(users: &[User], id: u32) -> Option<&User> {
  users.iter().find(|u| u.id == id)
}
```

The signatures declare "I only read". The caller retains ownership and pays no allocation cost.

## When This Applies

- Library API design: default to borrows in parameters, return owned values only when producing new data.
- Inner loops: scan `.clone()` calls; most are signals that the ownership model should be rethought, not a valid use.
- Trait impls called per-element (`Iterator::map`, `FromStr::from_str`): an allocation per call compounds.
- `.to_owned()` or `.to_string()` on a value that is already owned elsewhere.

## When This Does Not Apply

- Types that implement `Copy` (integers, small structs with `#[derive(Copy)]`). `.clone()` is synonymous with `*` and equally cheap.
- Thread or task boundaries: `tokio::spawn` and `std::thread::spawn` require `'static + Send` captures, forcing owned data.
- Reference-counted sharing: `Arc::clone(&x)` is the deliberate, cheap way to share ownership across threads.

## Further Reading

- The Rust Programming Language, ch. 4 "Understanding Ownership" (<https://doc.rust-lang.org/book/ch04-00-understanding-ownership.html>)
- Clippy lints: `clippy::needless_pass_by_value`, `clippy::redundant_clone`, `clippy::clone_on_copy`
