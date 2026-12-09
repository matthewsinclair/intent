---
id: IN-PR-STYLE-003
language: prose
category: style
severity: recommendation
title: One H1, no skipped heading levels
summary: >
  Each document has exactly one H1 (its title) and never skips a heading
  level on the way down (no H2 straight to H4). Generated tables of contents,
  navigation and screen readers depend on a clean heading tree.
applies_to:
  - "**/*.md"
  - "**/*.mdx"
  - "**/*.html"
references: []
related_rules: []
aliases:
  - IN-AU-STYLE-004
status: active
---

# One H1, no skipped heading levels

A document has one title-level heading and a heading tree that descends one level at a time.

## Problem

Two H1s in one document mean two competing titles. A generated table of contents cannot tell which is the page title, and screen readers announce a confusing structure. A skipped level, eg an H2 followed directly by an H4, breaks the outline. The H4 has no H3 parent, so the document tree is malformed and navigation tools nest it wrongly. The reader may not notice, but every tool that reads the structure does.

## Detection

- More than one line matching `^# ` in a single document (multiple H1s).
- A heading whose level is more than one deeper than the previous heading (eg a `##` followed later by a `####` with no `###` between).

## Bad

```markdown
# Setup

# Configuration

#### Advanced flags
```

## Good

```markdown
# Setup

## Configuration

### Advanced flags
```

## When This Applies

- Every standalone prose document with headings.
- Especially content feeding a generated table of contents or navigation sidebar.

## When This Does Not Apply

- Partial files included into a parent document, where the parent supplies the single H1.
- Systems where the H1 comes from front-matter or a template, and the body starts at H2 by design.

## Further Reading

- Each prose discipline's front-matter rule (eg `IN-AU-STYLE-003` in the author pack): headings and front-matter together define a document's structure.
