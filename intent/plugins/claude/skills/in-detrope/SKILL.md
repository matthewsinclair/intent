---
description: "Detrope: diagnoses LLM writing tropes and stylometric tells, assesses in project context, shows remediation plan"
---

# Detrope

Scans documents for LLM writing tropes and stylometric tells. Assesses findings in context of the project where it runs. Produces a diagnostic report with severity-ranked findings and concrete rewrites.

## Two forms, one home

The trope catalog has one home: this skill's `data/trope-catalog.md`, forked from [llm-tropes](https://github.com/matthewsinclair/llm-tropes). Its Table of Contents lists every trope. Two forms read it:

- **Mechanical (default)**: `IN-PR-STYLE-004` applies the catalog's `detection: automated` regexes with the one perl program the rule names. critic-prose runs it on every `review`.
- **Full LLM (on instruction)**: this skill does the contextual and stylometric diagnosis. Run it under direct instruction before publication. critic-prose only recommends `/in-detrope`, and never runs it.

## Procedure

### Step 1: Gather parameters

Take the target (a file path or a glob pattern) from the invocation. Ask for it only when it is missing. The other parameters have defaults:

- **Mode**: `full` (diagnosis and rewrites) or `quick` (diagnosis only). Default: `full`.
- **Document type**: the user can give it. Else infer it in Step 2.
- **Severity floor**: `low`, `medium` or `high`. Default: `low`. Leave findings below the floor out of the report.
- **Save report**: default no (the report goes to the conversation). If yes, save it to `intent/detrope/YYYYMMDD-<slug>.md`.

### Step 2: Establish project context

Read these files in order:

1. The project's `CLAUDE.md`: purpose, conventions, audience.
2. The project's `README.md`: what the project is.
3. The target file's frontmatter and first paragraphs: what the document covers.

Note the audience and the document type. This context drives Step 5's contextual assessment. A trope in a published blog post is worse than the same trope in an internal design doc. A "serves as" in API documentation may be legitimate.

### Step 3: Read the trope catalog

The catalog is at `${CLAUDE_CONFIG_DIR:-$HOME/.claude}/skills/in-detrope/data/trope-catalog.md`. It is too large to read in one call. Read its Thresholds section and its Table of Contents (the first 67 lines), then read the trope sections in parts.

### Step 4: Resolve and read target files

Expand the target path or glob pattern.

```bash
ls -1 <target-pattern> | head -40
```

Rules:

- If more than 10 files match: show the list, ask the user to confirm or narrow
- If more than 30 files match: refuse, ask to narrow the pattern
- Process files one at a time to manage context

For each file, read its full contents.

### Step 5: Analyse each file

Perform two passes per file:

**Pass 1, pattern detection**: Scan for every trope in the catalog. For each finding, record:

- Trope slug (the canonical identifier from the catalog)
- Severity (high / medium / low)
- Exact text containing the trope, with line number or paragraph reference
- Threshold status: for a density trope, count its occurrences in the unit that its `density_unit` names, and apply the rule in the catalog's Thresholds section

**Pass 2, contextual assessment**: For each finding from Pass 1, decide whether it is a problem in the project context from Step 2. Give it one of three verdicts:

- `flag`: a problem in this context. Rewrite it.
- `note`: marginal. Tolerable here, because the surrounding text is clean or the project's style may permit it.
- `pass`: acceptable. The trope is used well, the word has its literal meaning, or the project context permits it.

When you assess context:

- Published blog posts have lower tolerance than internal docs.
- Trope clusters (3 or more different tropes in one paragraph) always flag, whatever the severity of each.

### Step 6: Generate remediation (full mode only)

For each finding marked `flag`:

- Rewrite the surrounding sentence or paragraph to remove the trope.
- Vary sentence rhythm. Do not replace one AI pattern with another.
- Use concrete, specific language instead of abstract generalities.

For each finding marked `note`:

- Suggest an alternative phrasing, marked as optional
- Explain why it might be worth changing even though it is not a hard flag

### Step 7: Produce the report

Output a structured report. For quick mode, omit the per-finding rewrites.

```markdown
# Detrope Report: [target]

**Date**: YYYY-MM-DD
**Mode**: full | quick
**Project**: [from CLAUDE.md]
**Document type**: [inferred]
**Files analyzed**: N

## Summary

| Severity | Flags | Notes | Passed |
| -------- | ----: | ----: | -----: |
| High     |     N |     N |      N |
| Medium   |     N |     N |      N |
| Low      |     N |     N |      N |

**Trope density**: N per 1000 words (clean: <2, moderate: 2-5, heavy: >5)
**AI signal strength**: low | moderate | strong | unmistakable
**Top tropes**: [top 3 slugs by frequency]

## Findings by File

### [filename]

#### Flags (action recommended)

**1. `negative-parallelism`** (high)

- Line NN: > "original text containing the trope"
- Verdict: flag. [One sentence: why this is a problem here.]
- Rewrite: > "improved text without the trope"

#### Notes (optional improvements)

**1. `magic-adverbs`** (low, 4 occurrences)

- Verdict: note. Density is borderline: review each one.
- Locations: lines NN, NN, NN, NN
- Alternative: [optional suggestion]

#### Suppressed

- `em-dash-addiction`: project style permits em dashes (per CLAUDE.md)

## Stylometric Profile

- **Densest section**: [which heading/section has highest trope concentration]
- **Assessment**: [1-2 sentence verdict on overall AI-ness of the document]
```

## Important Notes

- This skill reads files but never modifies them directly. All changes are proposals for the user to review and apply.
- Context assessment depends on CLAUDE.md being current. If the project lacks a CLAUDE.md, ask the user about the target audience and document purpose.
- The trope catalog covers English-language prose only.
- A `1000-words` threshold is calibrated for documents of 500 words or more. In a shorter file, one occurrence gives a high rate: note this in the report.
- For the mechanical pre-scan, run critic-prose `review` (`IN-PR-STYLE-004`) first.
