---
id: IN-PR-STYLE-005
language: prose
category: style
severity: warning
title: A verblock is the version and one short line, never history
summary: >
  A verblock records which version a document is at and says, in one short
  line, what that version is. Its history belongs to version control. An
  earlier version kept beside the current one, or a narrative of how the
  document got here, turns the frontmatter into a second log that drifts from
  the real one.
applies_to:
  - "**/*.md"
references: []
related_rules:
  - IN-PR-STYLE-001
status: active
---

# A verblock is the version and one short line, never history

A verblock carries the document's date, its version and one short line about that version, and nothing else. What came before is in version control.

## Problem

A verblock that grows is a changelog in the wrong place. Each earlier version or narrative appended to it gives the document's history a second home beside the commit log, which already holds that history exactly. The two drift, and only the commit log is ever checked. The growth is mechanical, not deliberate. An agent that ends a session rewrites a hand-authored document. The verblock is the one line that changes on every edit, so the session's account lands there and stays.

## Detection

Read the `verblock:` key at the top level of the document's leading frontmatter, with any indented or listed continuation lines joined to it:

- **A second version stamp.** A stamp is a version token (`v`, digits and at least one dotted group) that a colon precedes or follows: `2026-10-25:v3.24:`, `19 Sep 2026:v0.4:`, `2026-10-25: v1.2 -`. Two stamps in one verblock, or across two `verblock:` keys, is an earlier version kept beside the current one. A date alone is not a stamp: a line about this version may name one.
- **A value longer than 100 characters**, counted in characters, not bytes, with one pair of surrounding quotes removed.

The shipped pre-commit guard `verblock-guard.sh` applies both checks to the Markdown a commit stages and refuses the commit on either. A critic reading a document applies the same two.

## Bad

```markdown
---
verblock: "2026-10-25:v3.24: session fold: open work banked and verified, and tomorrow starts with a fresh check of each change"
---
```

```markdown
---
verblock: "19 Sep 2026:v0.4: citations re-synced to the tree and the declared languages completed. 15 Sep 2026:v0.3: citations and the install-root pointer re-synced to the tree"
---
```

The first is one version carrying a session's account. The second keeps the previous version beside the current one.

## Good

```markdown
---
verblock: "2026-10-25:v3.24: session fold"
---
```

```markdown
---
verblock: "19 Sep 2026:v0.4: citations re-synced to the tree"
---
```

A line that will not fit is cut at 97 characters and ends in `...`, to make 100:

```markdown
---
verblock: "2026-10-25:v3.24: session fold: open work banked and verified, and tomorrow starts with a fresh c..."
---
```

## When This Applies

- Every hand-authored Markdown document that carries verblock frontmatter: a work-in-progress file, restart notes, design and as-built notes, docs.
- Every edit that moves the version, an agent's end-of-session fold included. The line is rewritten to say what the new version is, and the old line is replaced, not kept.

## When This Does Not Apply

- Records kept verbatim, such as archived copies of earlier documents. The rule is going-forward only: a record keeps the verblock it was written with, and the guard reads only what a commit stages.
- Generated views, which carry no verblock.

## Further Reading

- IN-PR-STYLE-001: the house-style rule this one sits beside.
