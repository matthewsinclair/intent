---
id: IN-PR-STYLE-004
language: prose
category: style
severity: warning
title: No unremediated mechanical AI tropes
summary: >
  One named pattern engine catches the LLM tropes that a regex can detect:
  AI-identity leaks, fourth-wall breaks and the rest of the
  `detection: automated` set. It runs before a human reads the draft. This is
  the default, mechanical form of detrope. The full contextual diagnosis is a
  separate pass, on instruction.
applies_to:
  - "**/*.md"
  - "**/*.mdx"
  - "**/*.html"
references: []
related_rules: []
aliases:
  - IN-AU-STYLE-005
status: active
---

# No unremediated mechanical AI tropes

The greppable AI tropes are caught mechanically before a human reads the draft.

## Problem

LLM-assisted prose carries mechanical tells, eg AI-identity references ("as an AI") and fourth-wall breaks ("in this story"). The catalog marks each of these `detection: automated` and gives it a regex. Catch them before a human reads the draft. Text that keeps them reads as unedited machine output and costs the reader's trust.

## Detection

Highlander: the trope knowledge has one home, the `in-detrope` skill's trope catalog, `data/trope-catalog.md`. An installed Intent keeps it at `${CLAUDE_CONFIG_DIR:-$HOME/.claude}/skills/in-detrope/data/trope-catalog.md`. This rule does not restate it. For each trope whose frontmatter says `detection: automated`, the catalog supplies a `**Regex**:` line. Apply each pattern, exactly as the catalog writes it, with this one program and no other:

```bash
LC_ALL=C.UTF-8 /usr/bin/perl -CSDA -ne 'BEGIN { $re = shift; $re = qr/$re/i } print "$ARGV:$.: $_" if /$re/; close ARGV if eof' "$pattern" <files>
```

`$pattern` holds the `**Regex**:` text between its backticks; read it from the file or a quoted heredoc. Use this program only: grep engines read these patterns in different ways. A pass that uses another tool names that tool in its report. `-CSDA` and the UTF-8 locale make a curly quote in a pattern or the text one character. A hit is a candidate. Confirm that the document is not itself about AI and that the text is not a verbatim quote.

This is the mechanical, default form of detrope. The full diagnosis is `/in-detrope` (see its "Two forms, one home").

## Bad

```markdown
As an AI, I find this topic fascinating. In this story, the player enters a dark forest.
```

## Good

```markdown
The topic rewards a closer look. She stepped into the dark forest, listening.
```

## When This Applies

- Every prose file in a prose project (author or content), particularly LLM-assisted drafts.
- As the first, cheap pass before a human review.

## When This Does Not Apply

- Content that is legitimately about AI (the AI-identity vocabulary is on-topic there).
- Verbatim quotations.

## Further Reading

- `${CLAUDE_CONFIG_DIR:-$HOME/.claude}/skills/in-detrope/data/trope-catalog.md`, the installed `in-detrope` skill's catalog: the one home for trope knowledge, and the source of the regexes this rule applies.
