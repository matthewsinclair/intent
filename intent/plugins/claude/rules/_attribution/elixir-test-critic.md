# Attribution: elixir-test-critic

Intent's rule library adopts schema and principle content from the upstream `elixir-test-critic` project. This file is the single canonical source of MIT attribution: copyright notice, pinned commit, and the list of Intent rules that derive from upstream.

The authoring guide, https://github.com/builtwith-intent/intent/blob/main/intent/docs/rules.md, says when a rule needs a row here.

## Source

| Field                  | Value                                               |
| ---------------------- | --------------------------------------------------- |
| Repository             | https://github.com/iautom8things/elixir-test-critic |
| License                | MIT                                                 |
| Copyright              | 2026 Manuel Zubieta                                 |
| Pinned commit          | `1d9aa40700dab7370b4abd338ce11b922e914b14`          |
| Pin date               | 2026-04-22                                          |
| Upstream branch at pin | `main`                                              |

The pinned commit is load-bearing. Every Intent rule with `upstream_id:` references an upstream rule at this exact commit. Upstream changes after the pin do not affect Intent rules; re-pinning is its own steel thread (see "Re-pinning" below).

## License (MIT)

The following license text is reproduced verbatim from the `LICENSE` file at the pinned commit. It applies to all upstream content that Intent adapts, references, or substantially reproduces.

```
MIT License

Copyright (c) 2026 Manuel Zubieta

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Rules derived from upstream principles

These Intent rules borrow principle and/or Detection heuristic from upstream rules at the pinned commit. Each Intent rule is re-written in Intent's voice; the `upstream_id:` frontmatter field points to the source slug.

| Intent rule      | Upstream slug      | Upstream path                         | What was borrowed                                                                                                                       |
| ---------------- | ------------------ | ------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| `IN-EX-TEST-002` | `no-process-sleep` | `rules/core/no-process-sleep/RULE.md` | Principle (never sleep for synchronisation) + Detection signals (`Process.sleep` near an assertion).                                    |
| `IN-EX-TEST-003` | `async-by-default` | `rules/core/async-by-default/RULE.md` | Principle (async by default, opt out deliberately) + Detection signal (`use ExUnit.Case` without `async: true`).                        |
| `IN-EX-TEST-004` | `start-supervised` | `rules/core/start-supervised/RULE.md` | Principle (supervise processes for per-test cleanup) + Detection signal (`GenServer.start_link` in `setup` without `start_supervised`). |

Voice, runnable examples, and section structure are Intent's. Upstream is credited by slug in each rule's "Further Reading" section.

`intent claude rules validate` refuses a rule whose `upstream_id:` has no matching row here.

No rule is substantially derived from upstream, and no upstream reference dangles.

## Schema compatibility

Intent's rule schema (`../_schema/rule-schema.md`) adopts upstream's frontmatter shape. Intent adds these optional fields that upstream tools ignore:

- `upstream_id:`: pointer to source slug
- `language:`: required
- `applies_to:`: machine-readable glob patterns
- `references:`, `concretised_by:`, `conflicts_with:`: Intent cross-references (`related_rules:` is upstream's own field, which Intent shares)
- `aliases:`: previous slugs, for readers

Upstream rules do not drop into Intent's discovery unchanged. An upstream rule has no `language:` (required here), its `ETC-` id fails `intent claude rules validate`'s id check, and its `related_rules:` cite `ETC-` ids no Intent rule declares; porting one means rewriting it as an Intent rule, as the three above were. Intent does not publish rules upstream.

## Re-pinning

Re-pinning to a new upstream commit is a scope-bearing change, not a patch or slipstream. Process:

1. Fetch the new commit SHA from upstream.
2. Diff upstream rules at the new SHA against the pinned versions at `1d9aa40700dab7370b4abd338ce11b922e914b14`.
3. For each Intent rule with `upstream_id:`:
   - If upstream slug unchanged and principle unchanged: no action.
   - If upstream slug renamed: update the rule's `upstream_id:` and its row above.
   - If upstream principle changed materially: review the Intent rule for drift; rewrite if needed.
   - If upstream rule removed: keep Intent rule, and say here that its upstream reference dangles.
4. Update the `Pinned commit` and `Pin date` fields in the Source table.
5. Update the `curl` commit-verification snippet's SHA below.
6. Run `intent claude rules validate` full pass.
7. Commit in a dedicated ST, never bundled with unrelated work.

## Commit hash verification

Before re-pinning or auditing, verify the pinned commit has not been force-pushed away:

```bash
curl -fsSL https://api.github.com/repos/iautom8things/elixir-test-critic/commits/1d9aa40700dab7370b4abd338ce11b922e914b14 \
  | jq -r '.sha'
# Expected: 1d9aa40700dab7370b4abd338ce11b922e914b14
```
