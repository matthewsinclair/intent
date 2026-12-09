---
id: IN-AU-CRAFT-004
language: author
category: craft
severity: recommendation
title: Citation and attribution discipline
summary: >
  Quotations, data, named studies, and borrowed ideas carry attribution;
  nothing sourced is presented as original, and no fact is asserted without a
  traceable source. LLM-drafted prose is especially prone to confident but
  fabricated or unsourced citations.
applies_to:
  - "**/*.md"
  - "**/*.mdx"
references: []
related_rules: []
status: active
---

# Citation and attribution discipline

Every quotation, statistic, named source, and borrowed idea is attributed, and every asserted fact is traceable to a real source.

## Problem

Non-fiction earns its authority by being checkable. An unsourced quote, statistic or study, a borrowed idea shown as original, or an invented citation leaves the reader no way to verify it. LLMs produce fluent, invented author-title-year citations. One that a reader catches costs trust in the whole work.

## Detection

This is a critic-as-reader judgement. Grep can find a bare URL but cannot tell a real citation from a fabricated one. Read for:

- Quotations with no attributed speaker or source.
- Statistics, dates, or named studies asserted with no citation.
- Confident factual claims that read like an LLM hallucination: a plausible author, title, and year that cannot be verified against any real source.
- Ideas or framings borrowed from a named source but presented as original.

Where a citation is given and the critic cannot check it, report it as unverified for the author to check. The violation is not "no link present". It is a claim the reader cannot trace, or a citation that does not survive verification.

## Bad

```markdown
Studies show that 73% of developers prefer this approach (Henderson, 2019), and as Dijkstra famously said, "recursion is the root of all clarity."
```

## Good

```markdown
In a 2019 survey of roughly 90,000 developers, a majority reported preferring this approach [1]. (The line about recursion is often attributed to Dijkstra but is hard to source, so it is left out rather than misattributed.)
```

## When This Applies

- Non-fiction, courseware, and technical writing that makes factual claims or quotes sources.
- Any LLM-assisted draft: fabricated citations are a known and frequent failure mode.

## When This Does Not Apply

- Fiction, opinion, and editorial writing, where claims are not offered as sourced fact.
- Common knowledge that conventionally needs no citation ("water boils at 100 degrees C at sea level").

## Further Reading

- `/in-detrope`, the full trope diagnosis: fabricated citations often travel with other LLM tells.
