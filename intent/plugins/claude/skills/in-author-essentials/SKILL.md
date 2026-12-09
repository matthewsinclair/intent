---
description: "Authoring essentials: the outline -> draft -> detrope -> revise -> structural-check pipeline for prose and courseware, backed by the author rule pack and critic-prose"
chains_to: ["in-detrope"]
---

# Authoring Essentials

Load the authoring discipline for a project that writes prose or courseware -- books, courses, long-form articles. Chained from `/in-session` when `author` is a declared language. The rules live in the `author` rule pack (`intent claude rules list --lang author`); this skill is the pipeline that applies them, and `critic-prose` is the reviewer.

## The authoring pipeline

Detrope at every step -- do not save it for the end:

1. **Outline** -- the spine first: parts, then chapters (book) or modules (course), in order. Each unit gets front-matter (`title` + an ordering key); courseware modules get learning objectives.
2. **Draft** -- write the unit in one voice and register throughout.
3. **Mechanical detrope** -- `Task(subagent_type="critic-prose", prompt="review <unit>.md")`: the mechanical trope pass + house-style checks. Fix the greppable tells before a human read.
4. **Revise** -- read for craft: voice, continuity against earlier units, citations. On instruction, `Task(subagent_type="critic-prose", prompt="craft-check <work>/")` and the full `/in-detrope <unit>.md`.
5. **Structural check**: clear every IN-PR-STYLE-003 and IN-AU-STYLE-003 finding from step 3.

## Detrope

The trope catalog has one home and two forms. critic-prose runs the mechanical pass on every `review`, and `/in-detrope` runs the full diagnosis on instruction. Both read `/in-detrope`'s `data/trope-catalog.md`, and that skill's "Two forms, one home" section says how they divide.

## Rules

The author discipline is the shared `IN-PR-*` prose base plus its own `IN-AU-*` rules -- read one with `intent claude rules show <id>` (`intent claude rules list --lang prose` / `--lang author`):

Prose base -- style (mechanical), shared with every prose discipline:

- `IN-PR-STYLE-001` -- banned filler and house style (`eg` not `e.g.`)
- `IN-PR-STYLE-002` -- no vanity metrics
- `IN-PR-STYLE-003` -- one H1, no skipped heading levels
- `IN-PR-STYLE-004` -- mechanical trope pass
- `IN-PR-STYLE-005` -- a verblock is the version and one short line

Author-specific -- style (mechanical):

- `IN-AU-STYLE-003` -- front-matter and learning objectives present

Author-specific -- craft (judgment):

- `IN-AU-CRAFT-001` -- voice and register consistency
- `IN-AU-CRAFT-002` -- cross-chapter continuity
- `IN-AU-CRAFT-004` -- citation and attribution

For the full trope diagnosis, run `/in-detrope` on instruction.

## Red Flags

| Rationalisation                                     | Reality                                                                         |
| --------------------------------------------------- | ------------------------------------------------------------------------------- |
| "The mechanical pass was clean, so it reads human." | The grep misses the contextual tells. Run `/in-detrope` before publishing.      |
| "It's just prose, no need to review."               | Voice drift, broken continuity, and fabricated citations are real defects.      |
| "One quote is fine without a source."               | A single fabricated citation poisons trust in the whole work (IN-AU-CRAFT-004). |
