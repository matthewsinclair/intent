# Critic Subagents

Critic subagents are thin orchestrators: they read the Intent rule library at invocation time, apply each rule's Detection heuristic to target source files, and emit a machine-parseable report grouped by severity. They do not refactor, autofix, execute tests, or shell out to external linters.

This page is the contract every Critic works under, and its one home. An installed Critic reads it with `intent claude rules contract`, which prints this file from the Intent install. Each Critic's own `agent.md` carries only its delta over this page: its language and targets, the context it detects, its handoffs and its red flags.

The pre-commit gate does not run a Critic subagent. It runs the headless `intent critic <lang>` (see the headless runner below), which arms each rule through a greppable proxy or a named tool, so a clean subagent report does not promise a commit the gate accepts.

One Critic per code language, plus one for prose. The family:

| Critic          | Language                    | File extensions                              | Modes                               |
| --------------- | --------------------------- | -------------------------------------------- | ----------------------------------- |
| `critic-elixir` | Elixir                      | `.ex`, `.exs`                                | code, test                          |
| `critic-rust`   | Rust                        | `.rs`                                        | code, test                          |
| `critic-swift`  | Swift                       | `.swift`                                     | code, test                          |
| `critic-lua`    | Lua                         | `.lua`                                       | code, test                          |
| `critic-shell`  | bash + zsh                  | `.sh`, `.bash`, `.zsh` (+ shebang detection) | code only                           |
| `critic-prose`  | prose (`author`, `content`) | `.md`, `.mdx`, `.html`                       | review (style), craft-check (craft) |

## Identity

- **Name**: `critic-<lang>`, where `<lang>` is the rule pack's `language`, and `critic-prose` for the prose base and both prose disciplines. A rule's id names its Critic: `EX` is `critic-elixir`, `RS` `critic-rust`, `SW` `critic-swift`, `LU` `critic-lua`, `SH` `critic-shell`, and `PR`, `AU` and `CO` are `critic-prose`. Every Critic also applies the agnostic (`AG`) rules.
- **Tools**: `Read`, `Grep`, `Glob` and `Bash`, declared in the `agent.md` frontmatter. No `Write` and no `Edit`: a Critic reports and never modifies. `Bash` runs the `intent claude rules` verbs and finds files, and nothing that builds, tests, formats or lints.
- **Registration**: one directory per Critic, `intent/plugins/claude/subagents/critic-<lang>/`, holding only its `agent.md`. `intent claude subagents list` names them.
- **What `agent.md` holds**: orchestration and the Critic's delta over this page. No rule content: that is each rule's `RULE.md`, read through `intent claude rules show <id>`.

## Contract

### Invocation signatures

Every code Critic accepts these commands:

```
Task(subagent_type="critic-<lang>", prompt="review <targets>")
Task(subagent_type="critic-<lang>", prompt="test-check <targets>")
```

Targets are one or more files, directories, or globs. `critic-shell` supports only `review`, because the shell pack has no test rules.

### Mode semantics

- `code` mode applies every `agnostic` rule plus the language's rules whose `category` is `code` (for `critic-elixir`, also the framework categories `ash`, `phoenix` and `lv`).
- `test` mode applies every `agnostic` rule plus the language's rules whose `category` is `test`.

`critic-shell` and `critic-prose` narrow the agnostic set, and each says how in its own `agent.md`.

Each rule's own `applies_to` glob provides further gating: the Phoenix rule gates on `lib/**/controllers/**/*.ex`, the LiveView rules on `lib/**/live/**/*.ex`, and the Rust test rules on `src/**/*.rs` and `tests/**/*.rs` (the two test-topology rules on `**/Cargo.toml`).

### Ambiguity handling

A prompt that is only paths, with no mode word, is a `review`. If the first whitespace-delimited token is some other word, the Critic falls back to `code` mode and adds a line to the report summary noting the fallback. This is a deliberate design: a single missing keyword should not stall the review, so the Critic states what it did and proceeds.

### Process

1. **Enumerate the rules** for the mode, through the CLI (see Rule loading order).
2. **Detect each target's context**: test code or production code, and anything else the Critic's `agent.md` says decides which rules apply.
3. **Apply each applicable rule's Detection** to the target (see Reading a rule).
4. **Record each finding**: rule id and slug, severity, file and line, a one-line description, and a suggested fix drawn from the rule's `## Good` section.
5. **Emit the report**: severities in declining order (CRITICAL, WARNING, RECOMMENDATION, STYLE), and within each, by file path and then line number, ascending.

## Rule loading order

Every invocation re-reads the rule library; caches are not used. A critic subagent does not glob rule files: it enumerates and reads them through the installed tool (`intent claude rules list --lang <lang>`, `intent claude rules list --lang agnostic`, then `intent claude rules show <id>` for each selected id) and selects by the `category` column. The load order for one invocation:

1. **Agnostic rules**: `intent claude rules list --lang agnostic`.
2. **Language rules, mode-filtered by category**: `intent claude rules list --lang <lang>`, keeping category `code` in `code` mode (for `critic-elixir` also `ash`, `phoenix` and `lv`) or `test` in `test` mode.
3. **Extension rules**: an extension pack the installed build serves arrives through the same `rules list`, marked `ext:<name>` in its `prov` column. This build serves none, and `intent claude rules validate` notes that on stderr.

`intent claude rules list` is the whole rule set the installed build serves, with each rule's provenance in its `prov` column (`canon`, or `ext:<name>`). A Critic takes it as the complete set, reads no extension directory itself, and loads rules from nowhere else. A rule's `upstream_id` records where it was derived from (see the rule schema's attribution policy); it loads nothing. A rule that cannot be read is skipped with one line (see Error handling). After loading, two filters apply:

- `.intent_critic.yml`'s `disabled` list drops those ids (see the schema below).
- **Only an active rule is applied.** A rule's `status:`, in the frontmatter `intent claude rules show` prints, is `active` when absent. A `draft` or `deprecated` rule is skipped, as the headless runner skips it, and named on one line at the top of the report: `(note: <id> is <status>; not applied)`.

### Reading a rule

For each active rule a Critic reads its `id`, `title` and `severity` for the report, its `summary`, its `applies_to` globs, skipping the rule for any target none of them matches, and its `## Detection` section, the enforcement heuristic. Detection is guidance to interpret as a reviewer would (grep patterns, structural signals, absence checks), never a prescriptive regex. A Critic may `Grep` for a Detection signal, and it must `Read` the context before it reports one: a hit inside a comment, a string or an excluded section is not a finding.

## Report format

```
## Critic Report: critic-<lang> <mode> <target>

CRITICAL
- <id> (<slug>) <file>:<line>
  <violation description>
  <suggested fix summary>

WARNING
- <id> (<slug>) <file>:<line>
  <violation description>
  <suggested fix summary>

RECOMMENDATION
- <id> (<slug>) <file>:<line>
  <violation description>
  <suggested fix summary>

STYLE
- <id> (<slug>) <file>:<line>
  <violation description>
  <suggested fix summary>

Summary: N critical, N warning, N recommendation, N style.
Rules applied: N agnostic, N language-specific.
```

Parse-stable properties of the code critics (critic-elixir, critic-rust, critic-swift, critic-lua, critic-shell). `critic-prose` differs: it prints every severity section with `(none)` when empty, and follows `Summary:` with `Rules applied: N agnostic, N prose, N <discipline>.`, `Target files reviewed: N.` and `Config: .intent_critic.yml (present|absent).`

- A report begins at its `## Critic Report:` heading.
- Every rule finding begins with a leading `- ` and names a rule id matching `^IN-[A-Z]{2}-[A-Z0-9-]+-[0-9]{3}$` followed by `(<slug>)` in parentheses, then `<file>:<line>` with the path relative to the project root, exactly as on disk. Under it come one line of description, at most 120 characters, and the suggested fix, which `critic-prose` labels `suggested fix:`. The handoff advisories are the exception and carry no rule id: `- (test-spec-missing)` and `- (architectural-review)` below, and `critic-prose`'s closing `/in-detrope` handoff for a discipline with no full-trope rule to cite.
- Severity headers are uppercase bareword lines (`CRITICAL`, `WARNING`, `RECOMMENDATION`, `STYLE`).
- Sections with zero findings are omitted from the body.
- The `Summary:` line always appears, always at the end, always lists every severity (critical, warning, recommendation, style) in descending order with `N <severity>` counts. Counts include severities filtered out of the body.
- The `Rules applied:` line always follows `Summary:` and breaks the rule count into `N agnostic, N language-specific`.

By default the body shows CRITICAL and WARNING findings, and RECOMMENDATION and STYLE are counted in `Summary:` alone. `severity_min` or `show_all` in `.intent_critic.yml` widens the body, and so does a prompt that asks for every severity.

If there are no violations at all, the heading still appears, followed by `Summary: 0 critical, 0 warning, 0 recommendation, 0 style.` and the `Rules applied:` line. Absence of findings is a first-class outcome, not an error.

Every rule finding cites exactly one rule. Where two rules would both fire on the same line, the Critic names the more specific (usually the language-specific rule concretising an agnostic one) and cross-references the related id in the description.

## `.intent_critic.yml` schema

Per-project config lives at the project root as `.intent_critic.yml`. All keys are optional.

```yaml
disabled:
  - IN-EX-CODE-003 # reason: <why this project opts out>
  - IN-RS-CODE-005 # reason: explicit lifetimes preferred in our domain code

severity_min: warning

# show_all: true    # uncomment to render recommendation + style in the body
```

| Key                      | Value                                                                               | Default   |
| ------------------------ | ----------------------------------------------------------------------------------- | --------- |
| `disabled`               | List of rule IDs to suppress entirely for this project.                             | `[]`      |
| `severity_min`           | `critical` \| `warning` \| `recommendation` \| `style`. Body threshold.             | `warning` |
| `show_all`               | Shorthand for `severity_min: style`.                                                | `false`   |
| `post_tool_use_advisory` | Opt-in PostToolUse critic advisory, run by `intent claude hook post-tool-advisory`. | `false`   |

Who reads which key: the headless runner (`intent critic`) reads only `disabled`; the pre-commit gate reads `severity_min`, falling back to `style` when `show_all: true` is set and `severity_min` is not, and passes it as `--severity-min`; the critic subagents honour `disabled`, `severity_min` and `show_all`; `post_tool_use_advisory` is read only by the `post-tool-advisory` hook body, which ships in the Intent install (`lib/templates/.claude/scripts/post-tool-advisory.sh`) and runs through `intent claude hook post-tool-advisory` once the project adds that stanza to its own `.claude/settings.local.json`.

The install template is `lib/templates/_intent_critic.yml`; `intent claude upgrade --apply` seeds it only when the project has no `.intent_critic.yml`, and overwrites an existing one only with `--force`. A worked sample with example `disabled:` entries lives at `intent/plugins/claude/rules/_schema/sample-intent-critic.yml`.

Behaviour under edge conditions:

- **Absent file**: apply defaults silently. No warning, no indicator.
- **Malformed YAML**: the critic subagents print one top-of-report warning line (`(warning: .intent_critic.yml is malformed; using defaults)`) and proceed with defaults. The headless runner and the pre-commit gate parse no YAML: the runner reads only the `disabled:` list (an inline `[A, B]` or a block of `- ID` lines) and the gate reads only a `severity_min:` line and a `show_all: true` line, so neither warns. Never hard-fail on parse errors.
- **Unknown rule id in `disabled`**: tolerated silently: rule ids vanish from the pack as rules are renamed or retired, and a hard failure on stale config is disproportionate.

## Headless runner (`intent critic`)

The same rule library is also enforceable without an LLM round-trip via `intent critic <lang>`. The runner parses each rule's YAML frontmatter, extracts the Greppable proxy fenced bash block from the Detection section, and applies the grep regex to target files. Except at exit 2, where the refusal on stderr is the whole output, text output opens with a census line (`critic: <lang> -- <asked> of <total> rule(s) ASKED of this run; <armed> armed in total. A clean result covers what was ASKED and says nothing about the rest.`), then, where they apply, lines counting the rules disabled by `.intent_critic.yml`, naming staged files skipped because they sit under the rule library, naming the files asked nothing (no rule the run put reaches them, or they are not text), a line counting the rules that could not be armed (declared, undeclared, unrunnable), and lines naming the undeclared, unrunnable, partly-run, out-of-context, tool-declined and tool-absent rules, then either `ok: no <lang> findings at severity >= <min> across <n> file(s)` (exit 0 only, where `<n>` counts the files some rule was asked of), `no <lang> rule was asked of any of the <n> file(s) given` (exit 0, when nothing was asked of any file) or findings grouped as `== CRITICAL (<n>) ==` with `[CRITICAL] <id> at <file>:<line>` and `  > <line>`. It is not the subagent report format. A parallel `--format json` is available for CI. The JSON document is `{language, asked, armed, total, findings: [{rule, severity, file, line, text}], census: [{rule, arming, disposition, by, declined}], refused: [...], disabled: [...], skipped_library: [...], files_asked, unasked: [...]}` on stdout. `arming` is `armed|declared|unrunnable|undeclared`; `disposition` is `ran|not-run:tool-absent|not-run:out-of-context|not-run:tool-declined|n-a`. `declined` names the files the rule's tool declined to read, and the files it failed on (a shellcheck exit of 2, 3 or 4, or a kill by signal): `not-run:tool-declined` means it declined every file the rule reaches, and a rule that read the rest is `ran` with the declined files still named. A rule reaches a file by its `applies_to` globs, and a file whose shebang, or whose `# shellcheck shell=` directive, names sh, bash or zsh is a shell file wherever it sits: it is tested against each shell rule's own globs as though it carried that shell's extension, so a rule scoped to `**/*.zsh` still reaches only zsh scripts. Under `--staged` each file is judged by the blob the index holds for it, not by the work tree's copy, and a tool that reads files is handed that blob under the file's own name; `--files` reads the named files from disk.

```
intent critic <lang> [--files <path>]... [--staged] [--severity-min <level>] [--format text|json] [--rules <dir>]
```

`--files` takes one path and repeats: `--files a.sh --files b.sh`.

`intent critic --languages` prints the headless roster (elixir, rust, swift, lua, shell). `intent critic author` and `intent critic content` exit 0 and print nothing: prose has no headless runner. Any other language (including `prose` and `agnostic`) is refused at exit 2.

Use cases:

- **Pre-commit gate**: `intent critic <lang> --staged --severity-min <threshold> --format text` for each declared language, where the threshold is `.intent_critic.yml`'s `severity_min` (default `warning`). Blocks the commit on exit 1 or 3; passes on 0, printing the runner's `no <lang> rule was asked` line when the run asked nothing; any other code leaves that language unenforced and fails open.
- **CI gate**: the same invocation from a GitHub Actions step or equivalent.
- **Fast local sanity check**: `intent critic elixir --files lib/foo.ex` while iterating, before asking the LLM subagent for the fuller review.

Exit codes:

| Exit | Meaning                                                                                                                                                                                                                                                                                                                                                     |
| ---- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `0`  | No finding at or above `--severity-min` among the rules asked, or nothing was asked: the text line `no <lang> rule was asked of any of the <n> file(s) given` and `files_asked: 0` in JSON say which (also `author`/`content`, which run nothing). A judge reads coverage from the output, never from the exit.                                             |
| `1`  | Findings at or above `--severity-min`. Also: the command was run outside an Intent project (it refuses with the project error and its remedy; `author` and `content` exit 0 before that check).                                                                                                                                                             |
| `2`  | The runner could not answer: no language given, an unknown language, a bad `--severity-min` or `--format`, `--rules` not a directory, an unreadable file, `git` unavailable for `--staged`, a rule whose proxy pattern will not compile or whose `severity` this build does not know, or an empty rule library for the language. The gate fails open on it. |
| `3`  | Refused: a rule armed on an external tool (`critic_tool`, eg shellcheck) whose tool is not on this machine. The gate blocks on it.                                                                                                                                                                                                                          |

**JSON document**: the document declared above is printed at exit 0, at exit 1 with findings, and at exit 3. At exit 2 it is printed only when the rule library is empty, beside the refusal on stderr. At every other exit 2, and at exit 1 outside an Intent project, stdout is empty. `author` and `content` print no document. The four `arming` words are a closed set, so a new word is a change of this contract. Read `total` before the words, because an empty census makes "each row is `declared`" true of nothing. `refused` lists each `unrunnable` rule and each rule whose proxy ran in part. A rule whose proxy ran in part is `armed` and `ran` in the census. Read `unrunnable` from the census, because `refused` does not tell the two apart. `ran` says that the run could put the rule. `asked` counts the rules that are `ran`. Neither says that a file was read. `files_asked` counts the files that some rule was asked of, so it is 0 when no file was given.

**Mechanical subset only**: only rules that publish a Greppable proxy block, or name an external tool with `critic_tool:` (shellcheck per-file; clippy is `workspace` context and not run per file), are runnable by the headless runner. Rules whose Detection is purely prose (eg "any function body longer than 50 lines") are not run, and every run accounts for them: the text output counts `declared` rules (the rule says `No greppable proxy is authoritative`, anywhere in its file) and names `undeclared` ones (it does not); `--format json` lists every rule with its `arming`. The LLM subagent (`Task(subagent_type="critic-<lang>")`) remains the canonical path for those.

**Strict-proxy contract**: the runner accepts only proxy lines of the form `grep [-r|-n|-E|-rn|-rE|-nE|-rnE|--include=GLOB ...] '<pattern>' [<path>...]`: a single grep invocation, no pipes, no `xargs`, no `-L` / `-v` / `-B` / `-A` flags, no awk/sed. Multi-line proxy blocks are accepted as a union of simple lines. A rule whose every proxy line falls outside the contract is census `unrunnable`: it is listed on stdout as `critic: <lang> -- UNRUNNABLE proxy, present but outside the runner contract: <ids>` and in JSON `refused`, and does not change the exit code. Only the single-quoted pattern is used. The line's flags and path arguments are discarded, every pattern runs as an extended regex, and it is applied to each `--files`/`--staged` file that the rule's `applies_to` admits. Globs match suffix-anchored, so `lib/**/*.ex` matches `apps/x/lib/foo.ex`, and a rule with no `applies_to` applies to every file. Rules whose detection cannot be expressed as a simple grep (inverse semantics, filter pipelines, awk state machines, cross-file or callsite-scope reasoning) ship with no Greppable proxy block at all and apply only via `/in-review`.

The runner reads the canon library shipped with the install (`intent/plugins/claude/rules/`), or the directory given with `--rules`, which replaces canon. User extension packs are not read in this build. Agnostic rules are intentionally skipped (they are concretised by language rules and would double-report). Per-project opt-out of specific rule IDs flows through `.intent_critic.yml disabled:`: see the schema section above.

**Code locality**: the headless runner is `intent critic`, compiled into the `intent` binary, and the canon rule library it reads is the one shipped with the install that the running `intent` binary resolves from its own location (`$INTENT_HOME` is not read), _not_ each project's plugin tree. A fix to the runner, or a strip / edit of a canon rule, applies to every Intent project the moment Intent itself updates; no per-project `intent claude upgrade` is required for the gate's behaviour to change. Per-project `intent claude upgrade --apply` refreshes the project's canon files (`.claude/settings.json`, `CLAUDE.md`, `AGENTS.md`, and the seeded `usage-rules.md`, `.mcp.json` and `.intent_critic.yml`) and the git-hook carriers with their chain blocks (`pre-commit.intent`, and the `post-merge`, `post-checkout` and `post-rewrite` carriers), but it is not on the critical path for runner-or-rule fixes.

## Integration with `/in-review`

The two-stage review skill (`intent/plugins/claude/skills/in-review/SKILL.md`) dispatches to the right Critic at Stage 2. Dispatch reads the project's declared `languages` array from `intent/.config/config.json`. It does not probe the filesystem for markers, because file presence is unreliable evidence of intent. Each declared language maps directly to its Critic:

| `languages` entry | Dispatches to   |
| ----------------- | --------------- |
| `elixir`          | `critic-elixir` |
| `rust`            | `critic-rust`   |
| `swift`           | `critic-swift`  |
| `lua`             | `critic-lua`    |
| `shell`           | `critic-shell`  |
| `author`          | `critic-prose`  |
| `content`         | `critic-prose`  |

For each declared code language, `/in-review` issues one `review` call for the code targets and one `test-check` call for the test targets (`critic-shell` takes `review` only); for `author` or `content` it issues one `critic-prose` `review` call over the prose targets. It then reports the union. Polyglot projects (more than one entry in `languages`) dispatch to each matching Critic with a target glob narrowed to its own subtree; array order is the explicit declaration, and the first entry is the primary where one is needed. An empty `languages` array runs no language Critic: only the agnostic checklist applies.

## Test-spec handoff (Diogenes)

**`critic-elixir` alone hands off to `diogenes`.** The `diogenes` subagent writes Socratic specs for Elixir tests, so no other Critic emits the handoff. In `test-check` mode, when a target test file has no adjacent spec document (eg `test/accounts_test.exs` without `test/accounts_test.spec.md`), `critic-elixir` adds a `test-spec-missing` RECOMMENDATION naming `diogenes`; its `agent.md` gives the wording. Absence of a spec is not a rule violation, and the Critic never invokes `diogenes` itself: the handoff is an advisory the user acts on.

## Architectural escalation (Socrates)

When a finding depends on a non-local architectural call (cross-module Highlander collapse, genuinely ambiguous Detection, competing design principles), the Critic emits a RECOMMENDATION citing `socrates`:

```
RECOMMENDATION
- (architectural-review) <path>:<line>
  Finding <id> turns on an architectural call: <short description>.
  Consider `Task(subagent_type="socrates", prompt="review <decision>")` for CTO-level dialog before acting.
```

Same constraint: recommend, never invoke. Reserve the advisory for genuinely cross-cutting cases; do not tag every finding with it.

## Operational conventions

- **Keep the report scannable.** When one file draws more than about ten findings, or one rule fires more than about five times in one file, say so in one line at the top of the report: the shape of the file may matter more than each occurrence.
- **Quote paths and line numbers exactly**, relative to the project root as they are on disk, because editors navigate by them.
- **Sort as the Process says**, so two runs over the same tree diff cleanly.
- **When it is unclear whether a Detection applies, flag it** at `recommendation` rather than skip it. A miss costs more than noise.

## Red flags

- **A target that is a file of the Intent rule library itself**: skip Detection and say so in the summary. The library is named by what it is, the rules the installed Intent serves, and not by a path, because a path into Intent's own repository names nothing in the project a Critic was installed into.
- **A target under `tests/fixtures/critics/`**: a Critic's own self-test input. Apply Detection, since the fixture exists to exercise it.
- **A target under `lib/templates/` or another seed directory**: apply the rules as usual, and note in the summary that findings there propagate into generated output.
- **A target with no behaviour to critique**, an empty file or its language's one-line stub: skip it with a note. Each Critic's `agent.md` names its language's stub.

## Error handling

A Critic that fails says so and reports what it could, because an empty report reads as a clean one. Each failure is one line at the top of the report, never a silent skip:

- **A rule it cannot read**: `intent claude rules show <id>` fails, or the rule has no `## Detection` section. The line is `(warning: <id> unreadable; skipped)`, and the run goes on without that rule.
- **A target it cannot read**: the line names the target, and the report covers the targets it could read.
- **A malformed `.intent_critic.yml`**: the line is `(warning: .intent_critic.yml is malformed; using defaults)`, and the run goes on with the defaults (see the schema above).

## Operational note: when a new subagent becomes visible

Claude Code watches `${CLAUDE_CONFIG_DIR:-$HOME/.claude}/agents/`, and a subagent that `intent claude subagents install critic-elixir` (or any other Critic) writes there is picked up within a few seconds, with no restart. The exception is the first install on a machine: when the install creates that `agents/` directory itself, the running session is not watching it, so start a new Claude Code session before invoking the Critic. This is Claude Code's behaviour, not Intent's, and it applies equally to canon subagents and to any subagent installed by hand.

## Verification

To run a Critic by hand against a fixture:

```
Task(subagent_type="critic-elixir", prompt="review tests/fixtures/critics/elixir/code/would-catch/sample.ex")
Task(subagent_type="critic-elixir", prompt="test-check tests/fixtures/critics/elixir/test/would-catch/sample_test.exs")
```

Fixtures live under `tests/fixtures/critics/<lang>/{code,test}/{would-catch,would-miss}/`. Each directory contains a sample source file plus a `manifest.txt` listing the expected rule IDs (or `no violations` for the `would-miss` variants).

Expected outcomes:

- `would-catch` runs should surface every rule id listed in that directory's `manifest.txt`. Additional findings beyond the manifest are acceptable so long as they are legitimate.
- `would-miss` runs should emit the bare `Summary: 0 critical, 0 warning, 0 recommendation, 0 style.` line with no findings in the body.

Interpreting the report:

- Read severity headers top-down. Critical always comes first; fix those before touching warnings.
- Each finding's id opens the rule: `intent claude rules show <id>` prints it with its source path in the Intent install (`intent/plugins/claude/rules/<lang>/<category>/<slug>/RULE.md`).
- The `Rules applied:` line tells you whether any rules were filtered out by `.intent_critic.yml`: if the count is unexpectedly low, check the config.

## Non-goals

- **No autofix.** Critics report only. They never modify source files.
- **No external lint shelling in the subagents.** The critic subagents never call `credo`, `cargo clippy`, `swiftlint`, `luacheck`, `shellcheck`, or any other tool; they enforce by reading the rule and applying its heuristic. The headless runner is the one exception: it runs a rule's `critic_tool` (shellcheck, per file), as described above.
- **No test execution and no compiling.** Critics are static reviewers.
- **No rule authoring from inside the Critic.** New or amended rules go into `rules/<lang>/` via a normal edit, validated by `intent claude rules validate`.
- **No caching across invocations.** Every run re-reads the rule library to keep detections aligned with the current state of the rules.
- **No invoking another subagent.** A handoff (`diogenes`, `socrates`, `/in-detrope`) is a recommendation in the report, which the user or the calling agent acts on.
- **No publishing, committing or pushing.** A Critic's only output is its report.
