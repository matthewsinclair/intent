---
id: IN-CO-CRAFT-003
language: content
category: craft
severity: recommendation
title: Reading level matches the audience
summary: >
  Content is pitched at the reading level its audience actually has, not the
  author's. General-web copy reads at roughly a grade 7-9 level; a specialist
  audience tolerates more, a broad consumer audience less. Sentences run short,
  jargon is defined or dropped, and the register fits who is reading. This is a
  judgement, not a formula.
applies_to:
  - "**/*.md"
  - "**/*.mdx"
  - "**/*.html"
references: []
related_rules: []
status: active
---

# Reading level matches the audience

Pitch the language to the reader you have, not the vocabulary you enjoy.

## Problem

Copy written at the author's reading level rather than the audience's loses readers who bounce off dense sentences, undefined jargon, and a register that does not fit them. A consumer landing page written in the sentence structure of an academic paper reads as cold and hard work; a specialist reference dumbed down to grade 5 reads as condescending. A readability score is a signal, not a verdict.

## Detection

A judgement read against the stated or evident audience. The critic asks:

- Who is this for, and does the language fit them, neither over their head nor beneath them?
- Are sentences short enough to parse on first read, or do they stack clauses?
- Is domain jargon defined on first use, or assumed?
- Does a long or nominalised phrase ("utilisation of the functionality") have a plainer form ("using it") that the audience would prefer?

## Bad

```markdown
Our solution facilitates the optimisation of cross-functional operational workflows through the utilisation of an integrated platform architecture that leverages synergistic capabilities to maximise stakeholder value realisation.
```

## Good

```markdown
Our tool helps teams work together in one place. They spend less time switching between tools.
```

## When This Applies

- Consumer and general-audience pages, where plain language widens reach.
- Any page where the audience is broader or less specialist than the author.

## When This Does Not Apply

- Technical content for a specialist audience that shares the vocabulary.
- Legal or regulatory copy whose exact wording is fixed.

## Further Reading

- IN-CO-CRAFT-001: scannability; short sentences and a low reading level reinforce each other.
- IN-PR-STYLE-001: banned filler; plain language and no filler are the same instinct.
