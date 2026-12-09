---
id: IN-AG-HIGHLANDER-001
language: agnostic
category: architecture
severity: critical
title: There can be only one
summary: >
  Never duplicate code paths, modules, or logic for the same concern. Two
  implementations drift over time: one gets a bug fix, the other does not.
  Before creating anything new, search for prior art.
references: []
related_rules:
  - IN-AG-PFIC-001
  - IN-AG-THIN-COORD-001
concretised_by:
  - IN-EX-CODE-006
  - IN-EX-TEST-007
  - IN-SH-CODE-006
status: active
---

# There can be only one

One concern, one module. Duplicate paths drift over time, and the system behaves inconsistently depending on which path executes.

## Problem

Two implementations of the same concern diverge. A validation check lives in one module and a near-copy lives in another. A bug fix lands in one copy. The other copy now accepts input that the fixed one rejects, or misses a security patch that the fixed one has. Nothing breaks loudly. The system becomes inconsistent depending on which module a call site happens to use.

The root cause is skipping the search: a contributor needs a utility, does not see one nearby, and writes a new one.

## Detection

Look for modules, functions, or configuration blocks with overlapping responsibilities. Signals:

- Two modules whose names are near-synonyms (`Utils.Email` and `Validators.Email`; `http_client` and `api_client`).
- A function in module `A` and a near-identical function in module `C`, each called from different coordinators.
- The same regex, format string, or constant repeated verbatim in three or more files.
- A new change that adds a helper function whose doc comment reads like the doc comment of an existing helper.

Where the project keeps a module registry, the new concern has no entry in it.

Language-specific detection heuristics live in the concretising rules.

## Bad

Textual (agnostic tier: see `concretised_by:` for language-specific examples):

```
# Module A
module users.validators
  function valid_email(s): return matches(s, "^[^@]+@[^@]+\.[^@]+$")

# Module B (created later, by a different contributor)
module admin.email_check
  function check(s): return contains(s, "@") and contains(s, ".")
```

Two "is this email valid" implementations. One is stricter than the other. Users succeed in one flow and fail in the other, with the same input.

## Good

Textual:

```
# One authoritative module.
module email
  function valid(s): return matches(s, "^[^@]+@[^@]+\.[^@]+$")

# Every call site uses the one module.
email.valid(params.email)
```

Before writing module B, the contributor searches for prior art, finds the `email` module, and extends it.

## When This Applies

Any code concern that could be implemented in more than one place:

- Validation of domain primitives (emails, phone numbers, identifiers, money).
- Error formatting and user-facing message generation.
- Configuration loading and parsing.
- I/O wrappers around external APIs, databases, filesystems.
- Data transformations between canonical shapes (JSON to struct, row to record).
- A new helper function whose responsibility overlaps an existing module.
- A CLI subcommand, skill or rule that restates logic already owned elsewhere.

Pre-flight: search for prior art before you create a module or a public function, as the "Finding code" section of AGENTS.md says. Where the project keeps a registry, `intent modules find <name>` searches that as well.

## When This Does Not Apply

- **Localisation.** Repeating a key across `en.yml`, `fr.yml` and `de.yml` is not duplication. It is the point of localisation.
- **Test fixtures.** A setup block that reads as five straightforward lines in each of three tests can be clearer than an extracted helper whose indirection readers must chase.
- **Vendor-specific adapters.** If a service integrates with Stripe, Shopify and PayPal, each vendor's client module is a distinct concern even if the shape looks similar. Shared abstraction over truly distinct APIs is premature coupling.
- **Generated code.** Two generated files that share structure because a schema generated both are not duplication. The schema is the one source.

The test for whether the exception applies is whether changing the behaviour of one copy would be a bug if the other copy did not change. If yes, it is duplication and this rule applies. If no (translations, fixtures, adapters), the exception holds.

## Further Reading

- Andy Hunt and Dave Thomas, _The Pragmatic Programmer_: the DRY principle as originally stated (broader than code duplication; it covers knowledge duplication).
