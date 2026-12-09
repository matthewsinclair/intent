# Rule Schema

The shape of a `RULE.md` file in Intent's rule library. `intent claude rules validate` reads the two field tables below: a key in `### Required fields` must be present, and a key in neither table is refused. The authoring guide, https://github.com/matthewsinclair/intent/blob/main/intent/docs/rules.md, says what the validator checks and how to write a rule. The critic contract, which `intent claude rules contract` prints, says how a critic reads one.

## Frontmatter

YAML frontmatter between `---` delimiters. Every key is a column-zero scalar, string, or flat list. The reader (`rules::parse_front`) does not read a nested map.

### Required fields

| Field      | Type   | Purpose                                                                                                          |
| ---------- | ------ | ---------------------------------------------------------------------------------------------------------------- |
| `id`       | string | `IN-<LANG>-<CAT>-<NNN>`. The authoring guide gives the codes.                                                    |
| `title`    | string | One line. The same text as the H1.                                                                               |
| `language` | enum   | `agnostic`, `elixir`, `rust`, `swift`, `lua`, `shell`, `prose`, `author` or `content`. Selects the pack.         |
| `category` | string | Kebab-case category slug (`code`, `test`, `ash`, `phoenix`, `lv`, `style`, `craft`, or the agnostic rule's own). |
| `severity` | enum   | `critical`, `warning`, `recommendation` or `style`. Critics filter on it.                                        |
| `summary`  | string | One or two sentences.                                                                                            |

### Optional fields

| Field                 | Type         | Purpose                                                                                                                                                                                         |
| --------------------- | ------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `principles`          | list[string] | The short-name of each pattern principle that the rule cites in `references`: `highlander`, `pfic`, `thin-coordinator` or `no-silent-errors`. The validator checks that the three fields agree. |
| `upstream_id`         | string       | The slug of the elixir-test-critic rule that this rule borrows from. The validator requires a row for it in `_attribution/`.                                                                    |
| `applies_to`          | list[glob]   | The files the rule checks. The headless critic matches each glob suffix-anchored, so `lib/**/*.ex` also matches `apps/x/lib/foo.ex`. Absent means every file.                                   |
| `references`          | list[id]     | The agnostic rules that this rule concretises.                                                                                                                                                  |
| `concretised_by`      | list[id]     | On a pattern agnostic rule: every language rule that cites it in `references`, and at least two. Not on a language rule. A procedural agnostic rule carries none.                               |
| `aliases`             | list[string] | Previous slugs or ids, for readers. Nothing resolves an alias.                                                                                                                                  |
| `tags`                | list[string] | Keywords. The shell pack uses `bash-specific` and `zsh-specific`.                                                                                                                               |
| `related_rules`       | list[id]     | Rules worth reading together. The validator resolves each id.                                                                                                                                   |
| `sources`             | list[url]    | Supporting docs.                                                                                                                                                                                |
| `conflicts_with`      | list[id]     | Rules that contradict this one. The validator resolves each id.                                                                                                                                 |
| `status`              | enum         | `active` (the default), `draft` or `deprecated`. The headless critic arms, and the critics apply, only `active` rules.                                                                          |
| `critic_tool`         | string       | An external tool that enforces the rule (`shellcheck`, `clippy`). `classify` in `critic.rs` reads it, and it takes precedence over a greppable proxy.                                           |
| `critic_tool_context` | enum         | `per-file` (the default) or `workspace`. Any value but `per-file` reports the rule `not-run:out-of-context` in a per-file run.                                                                  |
| `critic_tool_codes`   | list[string] | The tool's diagnostic codes that the rule claims (`[SC2086, SC2046]`). The runner keeps only these. With no codes, the rule reports nothing.                                                    |
| `applies_when`        | list[string] | Being removed in 3.7.1. The body section `## When This Applies` holds this text.                                                                                                                |
| `does_not_apply_when` | list[string] | Being removed in 3.7.1. The body section `## When This Does Not Apply` holds this text.                                                                                                         |
| `version`             | integer      | Being removed in 3.7.1. Nothing reads it.                                                                                                                                                       |

When `intent claude rules validate` refuses a key that `critic.rs` reads, declare the key here. Do not delete it from the rules: the runner depends on it.

Every field has a reader. A field that nothing reads does not go in this table.

## Markdown body

Every rule has these sections, in this order. A section with nothing to say holds "N/A", so a reader can tell that the author considered it.

```markdown
# <Title, the same text as `title`>

<The rule in one line.>

## Problem

<What goes wrong when the rule is broken. Name the failure.>

## Detection

<How a critic finds a break: grep patterns and structural signals, then a list of signals.>

## Bad

<A short fenced block of the antipattern.>

## Good

<A short fenced block of the correct pattern.>

## When This Applies

<The situations in which the rule applies. Name situations, not virtues.>

## When This Does Not Apply

<The exceptions. If there are none, write "No known exceptions.">

## Further Reading

<A list of complete citations: title and source.>
```

### Section headings are load-bearing

- Use the exact H2 headings above. Critics read sections by name. `intent claude rules validate` does not check the body.
- Under `## Detection`, a line that names a `Greppable proxy`, followed by a fence opened as ` ```bash `, arms the headless critic. A line that says `No greppable proxy is authoritative for this rule` declares that the rule has none. A `critic_tool` in the frontmatter takes precedence over both. The critic contract gives the Strict-proxy contract.

## Examples

Elixir `code` and `test` rules ship runnable examples beside `RULE.md`: `good.exs` and `bad.exs`, or `good_test.exs` and `bad_test.exs`. Both exit 0, and line 1 of each is `# EXPECTED: passes`. A critic finds a break by reading the source, not by running it. Every other rule puts its examples in fenced blocks under `## Bad` and `## Good`. Code in a rule uses two-space indentation.
