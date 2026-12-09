---
id: IN-PR-STYLE-002
language: prose
category: style
severity: warning
title: No vanity metrics; size in T-shirts, not clocks
summary: >
  Project meta-prose (module intros, progress notes, release notes) never
  reports counts as achievement, eg words written, chapters drafted or tests
  passing. It never estimates in clock-time. Size in T-shirts (XS to XXL).
  Counts inflate the work, and clock estimates are false precision.
applies_to:
  - "**/*.md"
references: []
related_rules:
  - IN-PR-STYLE-001
aliases:
  - IN-AU-STYLE-002
status: active
---

# No vanity metrics; size in T-shirts, not clocks

Effort and output are not achievements to be counted, and estimates are T-shirt sizes, not hours.

## Problem

"Drafted 12,000 words across 6 chapters, 40 exercises, 3 review passes" reads as padding. It counts activity, not value, and an LLM uses this kind of self-congratulatory metric to signal diligence. Clock-time estimates ("this module takes 2 hours to write") are false precision: the number is invented and soon wrong. A T-shirt size (XS, S, M, L, XL, XXL) gives the useful signal, relative effort, without the false accuracy.

## Detection

Over project meta-prose (not narrative or data content):

- Counts framed as merit: a number attached to `words|pages|chapters|modules|exercises|tests|lessons` presented as an accomplishment.
- Clock-time estimates where sizing is meant: a number attached to `min|minutes|hour|hours|day|days|week|weeks` for a unit of work.

Confirm the count is self-referential effort-reporting, not real subject-matter data.

## Bad

```markdown
This week: 8,000 words, 4 chapters done, roughly 6 hours of writing. Great progress.
```

## Good

```markdown
This week: chapters 3-6 drafted (size: L). Chapter 4 needs a second pass.
```

## When This Applies

- Progress notes, module and chapter intros, release notes, changelogs: the meta-prose around the content.
- Anywhere effort or output is quantified to signal merit.

## When This Does Not Apply

- Content where the number is the subject: a chapter reporting real research figures, a statistics or data lesson.
- Navigational counts (a bibliography of N entries) that inform rather than boast.

## Further Reading

- The project's `CLAUDE.md`, where it states a sizing rule. The canon `CLAUDE.md` has no vanity-metric rule, so this rule is its home.
- IN-PR-STYLE-001: the sibling house-style rule.
