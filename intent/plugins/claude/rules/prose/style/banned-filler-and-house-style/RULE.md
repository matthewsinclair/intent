---
id: IN-PR-STYLE-001
language: prose
category: style
severity: warning
title: No banned filler; keep to house style
summary: >
  Prose in a project with a prose discipline (author or content) holds to
  the house style: no banned filler (`absolutely`), `eg` never `e.g.`, and no
  sycophantic openers ("You're right"). These are mechanical tells. They cost
  little to catch in any prose, and in LLM-assisted drafts they show that a
  machine smoothed the text.
applies_to:
  - "**/*.md"
  - "**/*.mdx"
  - "**/*.html"
references: []
related_rules:
  - IN-PR-STYLE-004
aliases:
  - IN-AU-STYLE-001
status: active
---

# No banned filler; keep to house style

Prose holds to the house style: banned filler is cut, `eg` is never `e.g.`, and no sentence opens by agreeing with the reader.

## Problem

A filler word like `absolutely` adds nothing. Delete it and the sentence is stronger. It accumulates in LLM-assisted drafts because the model uses it to join clauses. The dotted `e.g.` is needless punctuation where `eg` reads cleaner. The reflexive "You're right" (or worse, "You're absolutely right") opener is a sycophantic tell: it puts agreement before the substance. Each one is small. Together they mark prose as unedited machine output and cost the reader's trust.

## Detection

Case-insensitive greps over prose (skip fenced code blocks and verbatim quotes):

- `\babsolutely\b`: banned filler.
- `\be\.g\.`: the dotted form; the house style is `eg`.
- A sentence or paragraph opening with `You'?re (absolutely )?right`: the sycophantic opener.

Each hit is a candidate, not a certainty. Confirm that the context is prose, not a quotation or a discussion of the words themselves.

## Bad

```markdown
The results were absolutely conclusive (e.g. the second trial).

You're absolutely right that the earlier framing was off.
```

## Good

```markdown
The results were conclusive (eg the second trial).

The earlier framing was off. Here is the correction.
```

## When This Applies

- Every prose file in a project that declares `author` or `content`: chapters, courseware modules, pages, blog drafts, essays, long-form.
- Especially LLM-assisted drafts, where the model, not the author, adds filler and reflexive agreement.

## When This Does Not Apply

- Verbatim quotations: a cited source may contain `absolutely` or `e.g.` and must not be altered.
- Meta-text about the words: a style guide that lists the banned words to explain the rule.
- `overall` is not banned.

## Further Reading

- The project's own house-style list, where it keeps one. This rule's Detection list is what the critic applies.
- IN-PR-STYLE-004, the mechanical trope pass: the sibling mechanical-tell rule.
