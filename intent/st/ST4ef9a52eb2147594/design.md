# ST4ef9a52 design: Claudes use Intent's index for every form of source code

Phase 0, 2026-12-08. cc wrote the index parts and this document. dc wrote the Claude side (section 7) and ic wrote the interfaces (section 6), and cc folded both in. vc puts the design to hv before any code. Nothing in it is built.

## 1. The ask

- hv directive 4, 2026-12-07: "it is _critical_ that Claudes use this index for all source code forms."
- hv decision 148, 2026-12-07: "we need to index shell as part of the work of eneuring that Claude uses rhe index". The shell grammar and scripts with no extension are in scope. vc's reading, which hv can correct: issue I5296638 is in scope too, because the grep rule of directive 4 depends on the index's `complete` flag.
- The thread's context names three causes. Claude Code defers the intent MCP tools. The index finds a language by extension only and has no shell grammar. Nothing measures which tool a session used.

The thread is done when a Claude searches source code with the index first, and greps only the files that the index's answer names as not read.

## 2. Decisions for hv

These decisions set how far the index covers the fleet's source code, and how each Claude reaches it. Each item says what happens, what it costs, who does it and what waits for it. The seat that raised an item recommends its first option, and cc agrees with each.

### (a) Intent writes its own shell query, which reverses AC-20.2 for shell

ST0069's AC-20.2 says: "Symbols come from each grammar's own tags query; adding a language is a grammar and nothing else." tree-sitter-bash 0.25.1 ships a highlight query and no tags query, so the shell grammar names no symbols. On 2026-09-16 hv ruled that Rust and Elixir use queries that Intent writes (ST0076, `index/queries/rust.scm` and `elixir.scm`). cc raises this item.

| Option                                        | What happens                                                                                                      | Cost                                                                                                                                          | Who |
| --------------------------------------------- | ----------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------- | --- |
| a1. Intent writes `queries/shell.scm`         | Shell files name their functions and their top-level variables. `lang-bash` goes into the default features.       | Part of WP 3397c337 (M). Intent keeps the query current with tree-sitter-bash. The binary grows by the grammar, which AC-20.4 measures first. | cc  |
| a2. Wait for an upstream tags query           | Shell names no symbols. After WP 8d3b94c2, each answer that reaches a shell file names it, and a Claude greps it. | No build cost. Directive 4 is not met for shell. No upstream date is known.                                                                   | -   |
| a3. A line scanner for shell, with no grammar | A pattern finds `name() {` and `function name` lines.                                                             | S. It is the per-language extractor that AC-20.2 exists to stop, and it misreads heredocs and strings.                                        | cc  |

Waits for it: the default change in WP 3397c337.

**hv's choice:** a1 (2026-12-08, relayed by vc, read by 05:09Z on vc's clock).

### (b) The forms that the bash grammar does not fully parse: zsh and bats

The fleet holds 31 zsh files and 277 bats files (section 3.1). bats is bash with `@test "name" {` blocks, which are not bash. zsh shares most of bash's syntax, and has its own forms, eg `${(k)map}`, glob qualifiers and `print -r --`. The official tree-sitter-zsh repository is archived. A maintained zsh grammar exists, reworked from the bash grammar (georgeharker/tree-sitter-zsh, published to PyPI and npm; cc did not check crates.io). cc raises this item.

| Option                                          | What happens                                                                                                                                                                                           | Cost                                                                                                   | Who |
| ----------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------ | --- |
| b1. The bash grammar parses zsh and bats        | Before the parse, each bats `@test "..."` header becomes spaces of the same length, so the body parses as bash. A file whose tree has an error node is named as not fully read, and a Claude greps it. | Inside WP 3397c337. Some zsh definitions can sit in an error region, and the answer names those files. | cc  |
| b2. Add the community zsh grammar for zsh files | zsh files parse with their own grammar and a second query that Intent writes.                                                                                                                          | L. A grammar from one maintainer, maybe vendored C, a second query to keep, and more binary size.      | cc  |
| b3. zsh and bats stay text only                 | Detection names them as shell files with no symbols, and each answer that reaches them names them.                                                                                                     | XS. Directive 4 is not met for those files.                                                            | cc  |

Waits for it: the zsh and bats part of WP 3397c337. That WP first measures how far the bash grammar parses the fleet's zsh and bats (AC-3397c337.1). If the measure shows that b1 hides many zsh definitions, cc puts (b) to hv again with the numbers.

**hv's choice:** b1 (2026-12-08, relayed by vc, read by 05:09Z on vc's clock).

### (c) HEEx templates

Laksa holds 59 `.heex` files and Conflab 9. A HEEx template defines no function. It calls Phoenix function components, eg `<.button>`. Today a `.heex` file has no language, so section 4's rule leaves it out of the reach. A `context` answer for a component then lists no HEEx call site and says `complete: true`: the false absence that this thread removes. A `~H` sigil inside an `.ex` file is a string to the Elixir grammar, so its component calls are not references either, whatever hv chooses here. cc raises this item.

| Option                                                                                      | What happens                                                                                                                                                | Cost                                                                                                          | Who |
| ------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------- | --- |
| c1. Detection gives `.heex` a language with no grammar, and a later thread adds the grammar | A structural answer whose reach holds a `.heex` file says `complete: false` and names the file. With `lang` set to elixir, the reach holds no `.heex` file. | XS, in WP f2b25cd5. Until the later thread, an answer with no `lang` in Laksa or Conflab names `.heex` files. | cc  |
| c2. This thread adds tree-sitter-heex                                                       | Component calls in `.heex` files become references, through a query that Intent writes.                                                                     | M, on top of this thread. A third query to keep, and binary size, which AC-20.4 measures first.               | cc  |
| c3. `.heex` stays with no language                                                          | No change.                                                                                                                                                  | No cost. A `context` answer for a component misses each HEEx call site and says `complete: true`.             | -   |

Waits for it: the `.heex` row of WP f2b25cd5.

**hv's choice:** c2 (2026-12-08, relayed by vc, read by 05:09Z on vc's clock). Section 5.6 designs it. hv then extended c2 to `~H` sigils and HEEx expressions (2026-12-08, relayed by vc, answered by 05:23Z on vc's clock).

### (d) The PostToolUse index hook in each Intent project

`post-tool-symbol-context.sh` ships with Intent, and no settings template wires it, so a project opts in. After a Grep or a Bash grep for one name, it adds the index's answer for that name, and it never blocks. Its header says that turning it on is the project's decision. dc raises this item (dc's C1, section 7.4).

| Option                                   | What happens                                                                                                                                           | Cost                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | Who                            |
| ---------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------ |
| d1. The settings template wires the hook | Each Intent project gets it at its next `intent claude upgrade --apply`. After a one-name grep, the Claude reads the index's answer beside the grep's. | M (WP c1952b57). The hook runs after each Bash and Grep call, and declines a command with no grep word at once. The hook's opt-in rule changes. The hook adds the whole `context` answer, with no cap: in Intent, which wires it in `.claude/settings.local.json`, a grep for `commit` in a file outside the tree added about 90 lines (cc, 2026-12-08). WP c1952b57 caps the rows, and adds nothing when a pipe feeds the grep: dc saw the same whole answer after `intent wb show vc | grep commit` (dc, 2026-12-08). | dc  |
| d2. The hook stays opt-in                | Directive 4 rests on the loaded tool, the `/in-session` step and the rule text.                                                                        | No cost. dc's autopsy check (WP 0d379129) shows whether Claudes still grep first.                                                                                                                                                                                                                                                                                                                                                                                                      | -                              |

Waits for it: WP c1952b57.

**hv's choice:** d1, when its cost read S (2026-12-08, relayed by vc, read by 05:09Z on vc's clock). dc and cc then sized it M (section 7.4), and vc put it to hv again at M. hv kept d1 at M (2026-12-08, relayed by vc, answered by 05:23Z on vc's clock).

### (e) The `intent` server in a project's `.mcp.json`

`intent claude upgrade --apply` seeds `.mcp.json` with the `intent` server only when the file is absent, and it never rewrites the file (AC-24.1). On rhadamanth, Orac and Herdrtool have no `.mcp.json`, and Conflab and Lamplight have one that names other servers. A Claude in those projects has no `mcp__intent__` tools, and the CLI still answers. dc raises this item (dc's B3, section 7.3).

| Option                                                       | What happens                                                                                                                                                              | Cost                                                                                      | Who |
| ------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------- | --- |
| e1. AC-24.1 stays                                            | `intent doctor` gives an Advisory finding where a project that wires Claude Code declares no `intent` server, and says how to add it (WP c8587bcd). Each project decides. | S. Until a project adds the entry, its Claudes use the CLI form that `/in-session` names. | cc  |
| e2. Canon adds the `intent` entry to an existing `.mcp.json` | Each project gets the entry at its next `intent claude upgrade --apply`. Claude Code still asks each user to approve the server once.                                     | S. AC-24.1 changes: canon then rewrites a file that a project edited.                     | cc  |

Waits for it: the remedy words of WP c8587bcd.

**hv's choice:** e2 (2026-12-08, relayed by vc, read by 05:09Z on vc's clock). WP 1044351f carries it, and the remedy of WP c8587bcd names `intent claude upgrade --apply` for both cases.

### (f) Each project's root files change at its first upgrade after the cut

ic's Part 5 gives the rule one home, a new "Finding code" section in `_AGENTS.md`, and `_CLAUDE.md` points to it. Each Intent project renders its AGENTS.md and CLAUDE.md from these templates. vc raises this item from ic's Part 5.

| Option                           | What happens                                                                                                                                                                              | Cost                                                                    | Who                 |
| -------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------- | ------------------- |
| f1. The rule's home is AGENTS.md | At its first `intent upgrade` after the cut, each project's AGENTS.md gains the section, and its CLAUDE.md's "Finding code" points to it. Every agent that reads AGENTS.md gets the rule. | S (WP f0ff58b9). Both root files of each project change.                | cc, with ic's words |
| f2. The rule's home is CLAUDE.md | Each project's CLAUDE.md carries the rule, and AGENTS.md's MODULES bullet points to it.                                                                                                   | S. An agent that reads only AGENTS.md, eg Codex, does not get the rule. | cc, with ic's words |

Waits for it: WP f0ff58b9.

**hv's choice:** f1 (2026-12-08, relayed by vc, answered by 05:23Z on vc's clock).

### A cost that needs no decision

The tool that loads at session start (WP 71b6eda4) adds about 6 KB to the context of each session (dc's measure). Directive 4 asks for the tool in each session, so cc puts no separate question. hv can refuse it here. hv accepted it (2026-12-08, relayed by vc, answered by 05:23Z on vc's clock).

## 3. What is true now

Measured on brew Intent 3.6.3 (3b8c2cf89e65). Its diff to HEAD e3dd80ab9 over DIRT_SCOPE is empty, so the code read here is the code that runs.

### 3.1 The fleet's source forms

cc's inventory read the tracked files of the 12 working repos at 2026-12-08 04:31Z (`~/Devel/scratch/intent-cc/st4ef9a52/inventory.zsh`). It wrote nothing to a repo.

| Form                                                 | Files | Repos                                          | Language today | After WP f2b25cd5             |
| ---------------------------------------------------- | ----- | ---------------------------------------------- | -------------- | ----------------------------- |
| bash script with no extension (`#!` bash)            | 677   | all but Orac and Herdrtool                     | none           | shell                         |
| `.sh` or `.bash` file                                | 201   | all but Orac and Herdrtool                     | shell          | shell                         |
| sh script with no extension (`#!` sh)                | 22    | Gtools, Laksa, Conflab, Utilz, Cybri           | none           | shell                         |
| `.bats` file (`#!/usr/bin/env bats`, each one)       | 277   | Intent, Devbin, Molt, Utilz, Cybri, and 5 more | none           | shell (bats)                  |
| `.zsh` file                                          | 26    | Cybri, Herdrtool, agentic-engineering          | shell          | shell (zsh)                   |
| zsh script with no extension (`#!` zsh)              | 5     | agentic-engineering, Herdrtool, Conflab        | none           | shell (zsh)                   |
| shell library with only a `# shellcheck shell=` line | 15    | Intent (`.lib`), Laksa, Conflab                | none           | shell                         |
| elixir script with no extension (`#!` elixir)        | 6     | Gtools                                         | none           | elixir                        |
| `.heex` template                                     | 68    | Laksa, Conflab                                 | none           | elixir, as HEEx (WP 9aa3a24d) |
| `.lua` file                                          | 21    | Utilz, Intent, Conflab                         | lua            | lua                           |

- The fleet holds no zsh autoload function, that is a zsh file with no extension and no `#!` line.
- Each tracked file with no extension, no `#!` line and no shellcheck line is data: eg `.gitignore`, `VERSION`, `.devbin-tool`, a gitconfig, a test's `skip` marker. So the three detection rules of WP f2b25cd5 miss no source file in the fleet.
- 10 projects declare shell. Prodinfra declares no language, and agentic-engineering declares only `author`. Both hold bash scripts.
- Prodinfra holds 2 python3 scripts and Conflab, Laksa, Utilz and Gtools hold JavaScript. No project declares a language for them, and they are out of scope.

### 3.2 How the index finds a language, and which files name symbols

- `index::corpus::lang_of` maps an extension to a language: rs, ex and exs, swift, lua, and sh, bash and zsh (shell). Any other file is in the code corpus with no language.
- `index::symbols::LANGUAGES` names rust, elixir, swift, lua and shell. Shell's grammar is behind the feature `lang-bash`, which is declared and off. The default features are lang-rust, lang-elixir, lang-swift and lang-lua.
- `index::reconcile::read_content` extracts symbols only for a language that the project declares.
- `read_content` computes why a file named no symbols (`NoSymbols`: no grammar, unparsable, no tags query) and drops the reason. Its own comment says that nothing stores or shows it. A tree with an error node counts as parsed.
- `intent index status` on Intent reports elixir, rust and swift as ready, and shell as no-grammar.

### 3.3 How `complete` is decided

- `IndexFreshness::complete()` is true when `stale` is empty, no skip leaves a gap, and `unindexed` is empty. It does not read `reconciled_at`, and it does not read whether the index was ever built.
- `unindexed_for` makes each structural answer name a language when the index names no symbols in it and either half holds: the project declares it (the declared half), or the index holds a file of it inside the path (the held half). The declared half stands for scripts with no extension, which have no language. It does not read the path.
- The lexical tier reads every held file's text, whatever its language. Its answer has no `unindexed` entry.
- `is_empty()` is true only when every corpus holds no file. The store fills the canon corpus when it opens, so a project with records is never empty in this sense.
- An in-process search reconciles first. A search through a project that intentd watches does not, and intentd refreshes only the paths that change. Its timed backstop reconciles the canon scope, not the index. So an index that was never built stays unbuilt under a watching daemon, or is built only for the files that changed since.
- The lexical tier reads two FTS tables, `doc_sections` (prose and canon) and `src_sections` (code). It lists every prose and canon hit before the first code hit.

### 3.4 The cases of issue I5296638

Issue I5296638 holds each case with its evidence. Cases 1 to 5 came from four projects on 2026-12-07. Phase 0 added cases 6 to 8 and new evidence for cases 3, 4 and 5.

| Case | What the answer says                                                                                        | Cause in the code                                                                            | Fixed by                     |
| ---- | ----------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------- | ---------------------------- |
| 1    | `complete: true` for a name that a script with no extension defines, in a project that declares no language | the script has no language, and the declared half is empty                                   | f2b25cd5, 8d3b94c2           |
| 2    | `complete: false` names shell and no file                                                                   | the declared half stands for files that it cannot name                                       | f2b25cd5, 8d3b94c2, f1c524c5 |
| 3    | a word that a script holds gives no text hit                                                                | in Intent the text tier reads such a script; it lists the script's hit last                  | bf168759, 6baaa180           |
| 4    | `complete: true` and no note over an index that was never built                                             | `complete` does not read the build state; intentd refreshes only changed paths               | 8d3b94c2, 6baaa180           |
| 5    | `path` scopes only half of the verdict                                                                      | the declared half does not read the path                                                     | 8d3b94c2                     |
| 6    | `complete: true` while `limit` cut every code hit                                                           | the lexical tier lists code hits after all prose and canon hits                              | bf168759                     |
| 7    | `complete: true` for a file that the index did not parse                                                    | the reconcile drops the reason, and a tree with an error node counts as parsed               | 8d3b94c2                     |
| 8    | a hook reads `complete: true` as the whole truth                                                            | `index-freshness.bash` takes it as a fast path, and its path check does not read `unindexed` | 8d3b94c2, f1c524c5           |

## 4. What `complete` means (cc's ruling)

cc rules the meaning of the contract, and ic rules its shape (the team brief).

1. The reach of a question is the set of files that the index holds and that the question's filters let through: the `path` glob and the `lang` filter. For a structural question (def, context, outline or a listing by filter), the reach holds only files with a source language.
2. A file has a source language when detection gives it one: a known extension, or, for a file whose extension names none, a `#!` line or a `# shellcheck shell=` line on its first line (WP f2b25cd5). A file with no source language never makes an answer incomplete.
3. `complete` is true only when all of these hold:
   - the index has had a whole-tree reconcile (WP 6baaa180 records it);
   - no file in the reach is stale;
   - no skip in the reach leaves a gap;
   - for a structural question, the index parsed each file in the reach with a grammar that names symbols, for a language that the project declares, into a tree with no error node.
4. A `false` answer names each file in the reach that failed the last test, with its language and its reason. When the index was never built, the answer says so in a field of its own (`built`, ic's shape in section 6.2).
5. The reasons are `no-grammar`, `no-tags-query`, `not-declared`, `unparsable` (no tree) and `parse-errors` (a tree with an error node). `no-language` stays for an outline of a file with no source language.
6. The declared half of `unindexed_for` goes. Detection gives each script its language, so the held half is the whole verdict, and `path`, `lang` and the kind of question scope all of it.
7. An entry names up to 20 paths, a constant of its own beside `STALE_NAMED`. `paths_total` counts them all, and `intent index status` lists them all.
8. A question by a name is a def, ref or context question, or a text question that only the structural tier answers (hv decisions 162 and 166). For such a question, a file that fails the last test of item 3 counts only when the file's text holds the name's last segment (`search::last_segment`), in the same case. The rule is the same for each reason in item 5. Each symbol that the question can match holds that segment in its own name, and the index takes each name from the file's text, so a file whose text does not hold the segment cannot hide a match. For a file that the index did not parse, this is true of each name that a parse would take. The answer reads the file's bytes on disk. A file that cannot be read, or that is not UTF-8, counts. An empty last segment narrows nothing. An outline and a listing by filter keep item 3 as it is.

These answer ic's three questions: (1) yes, `path` scopes the whole verdict; (2) no file with no source language counts, and no project-declared paths are needed in this thread; (3) 20.

## 5. The index (cc's parts)

### 5.1 Detection (WP f2b25cd5, S)

- `lang_of` keeps the extension map. A known extension decides.
- For a file with no extension, or an extension that the map does not know, a new pure function in `index::corpus` reads the first line. A `#!` line names the interpreter, after `env` and its flags. bash, sh, dash, ksh, zsh and bats give shell. elixir, lua and swift give their own language. Any other interpreter gives none.
- If there is no `#!` line, a first line `# shellcheck shell=<dialect>` gives shell.
- The reconcile reads each code file already. It applies the function to the first line and writes `index_file.lang`.
- The parse reads the shell dialect (bash, sh, zsh or bats) from the same line.
- `EXTRACTOR_VERSION` goes up, so the next reconcile reads each file again.
- The `.heex` row is part of the HEEx grammar (WP 9aa3a24d, section 5.6).

### 5.2 The shell grammar (WP 3397c337, M, on hv's (a) and (b))

1. The measure comes first. Build with `lang-bash`, then parse each fleet file that detection gives shell. Report each dialect's files whose tree has an error node. Report the functions that the query finds against the `name() {` and `function name` lines in the same files. Report the binary's size with and without the grammar, by AC-20.4's method. The numbers go to vc and hv before the default changes. Phase 0 did not run this measure. The session's permission check refused a scratch install of the grammar's Python bindings, so the measure runs on Intent's own build.
2. `index/queries/shell.scm` names definitions and references. A definition is a function's name, or a variable that the file declares or assigns at its top level. A reference is a command's name, as a call.
3. bats: each `@test "..."` header becomes spaces of the same length before the parse, so each span and line stays true. A test then names no symbol, and the text tier still finds its description.
4. zsh: as hv rules in (b).
5. `lang-bash` joins the default features. The comments in `intentsvcs/Cargo.toml` and `index/symbols.rs` that say nobody writes a bash query change to cite hv's ruling.
6. `intent index status` then reports shell as ready.

### 5.3 What `complete` covers (WP 8d3b94c2, M)

- The verdict follows section 4. The declared half of `unindexed_for` goes.
- `index_file` gets a column for why a file named no symbols, which the reconcile writes from `Content.unparsed`, and `parse-errors` for a tree with an error node. A store migration adds it.
- The answer's `built` field (ic's shape, section 6.2) is true when the whole-tree marker of WP 6baaa180 is on record, and `complete` reads it. The empty-index note becomes the unbuilt note (ic's words, section 6.4). It no longer keys on "every corpus is empty".
- ic's WP f1c524c5 gives the entries their shape, and both land in one bank.

### 5.4 The daemon builds an index that was never built (WP 6baaa180, S)

- `index_state` gets a column for the last whole-tree reconcile. Only a reconcile of the whole tree writes it. A refresh of changed paths does not.
- When intentd starts to watch a project with no whole-tree reconcile on record, it runs one, off the request path. A search before it ends says that the index is not built, which is true.

### 5.5 The text search ranks code hits beside prose hits (WP bf168759, S)

- Measured in Intent, 2026-12-08: `notarytool` matched 28 hits. The answer listed the 23 prose and canon hits first and the 5 code hits after them, whatever their scores. `bin/.devbin/lib/cmd/macos`, a script that holds the word, came 24th. With `limit` 20, no code hit came back, and `complete` was true.
- The lexical tier takes hits from `doc_sections` and `src_sections` in turn, by rank within each. It does not compare BM25 scores across the two tables, because they are not on one scale.

### 5.6 The HEEx grammar (WP 9aa3a24d, L, hv's c2 with its extension)

- A `.heex` file answers to `lang` elixir, and a project that declares elixir covers it. So `lang` set to elixir reaches the templates of a Phoenix app, and a `context` question for a component reaches its `.heex` call sites. The reconcile parses a `.heex` file with tree-sitter-heex as a dialect of elixir, in the way that a shell file's dialect picks its parse (section 5.1).
- The measure comes first: the binary's size with and without the grammar, by AC-20.4's method; the fleet's `.heex` files whose tree has an error node; and a check that the grammar's crate builds against the workspace's tree-sitter. The numbers go to vc and hv before the default features change.
- `index/queries/heex.scm` is a query that Intent writes, as c2 says. A reference is a function component's call: `<.name>` is a call of `name`, and `<Module.name>` is a call of `name` with `Module` as its qualifier. The calls take the subkinds and levels of Elixir's calls: a local call is level 1, and a call with its module is level 2. A template defines no symbol.
- hv's extension of c2: the reconcile also parses each `~H` sigil in an `.ex` file with the HEEx grammar, and each HEEx expression, in a `.heex` file or a `~H` sigil, with the Elixir grammar. It uses tree-sitter's included ranges, so each span stays true. Counted with git grep in Laksa and Conflab on 2026-12-08, about 7 in 10 component calls sit inside a `~H` sigil in an `.ex` file, and 3 in 10 in `.heex` files.

## 6. The interfaces (ic's section, version 3, folded in)

ic wrote this section on vc's start of 2026-12-08 (read at 04:36Z by date -u), for cc to fold into design.md. It covers each face of the index that a Claude or a person reads: the shape of the search answer, the CLI and TUI notes, the MCP tool's description, the MCP server instructions, and the rule in the root-file templates. cc rules what `complete` means. ic rules the shape and the words. A change to the contract needs both seats (the team brief). The roster (`intent/whiteboard/README.md`) puts `native/rust/crates/`, `intent/plugins/` and `lib/templates/` on cc's paths, and the dispatch table and the TUI on ic's. cc names the builder of each part in its WP. dc's section covers the step that loads the tool at session start (ic's finding 5). Version 3, at 04:39Z by date -u: Part 5 and the seat column follow the roster, on vc's word, and Part 6 takes dc's fact on loading a tool at session start.

### 6.1 What is true now

Measured on brew 3.6.3 (3b8c2cf89e65), which is current with HEAD over DIRT_SCOPE.

1. The `lang` filter scopes the `complete` verdict, and the `path` filter scopes only part of it. `unindexed_for` takes each declared source language whatever the path, and the language of each held file inside the path. A context question limited to Rust files still names shell, and it does not name lua.
2. Intent declares shell, which has no grammar. So each def, outline or context answer without `lang` says `complete: false`, and the grep rule sends a Claude to grep on each question.
3. An `unindexed` entry names a language and a reason. It names no file.
4. `Unindexed::words()` is the one wording. Two faces print it: the CLI's notes on stderr and the TUI's search notes. Each note says "nor in any file without an extension", whether or not the question can reach such a file.
5. The MCP answer is the serialised `SearchAnswer`, which has no note text. An MCP caller has only `index.unindexed` and the two published texts.
6. The server instructions say "when it says complete: false, grep the paths it names". The answer names no paths.
7. `intent index status` lists each skipped path. It does not list the files that the index holds and finds no symbols in.
8. The prior-art sentence ("To check for prior art, ask the index first: `intent search --kind def <name>` ...") is in four files, each without `--lang`. No test keeps the four copies the same.
9. An outline of a file with no extension says "read the file". This is correct, and it stays.
10. Intent holds 81 scripts with no extension that start with a #! line, 88 files that end in .sh, .bash or .zsh, and 4 lua files (git ls-files at 04:35Z).

Locations: `native/rust/crates/intentsvcs/src/search.rs` (`SearchAnswer`, `IndexFreshness`, `Unindexed`, `unindexed_for`, `unindexed_outline`, `STALE_NAMED`); `native/rust/crates/intent-cli/src/render.rs` (the CLI's search notes); `native/rust/crates/intent-cli/src/tui/views.rs` (the TUI's search notes); `surface/dispatch-table.json` (the `search` row and `mcp_instructions`; `dispatch-table.md` beside it is generated); `lib/templates/llm/_CLAUDE.md` ("Finding code"); `lib/templates/llm/_AGENTS.md` (the `intent/llm/MODULES.md` bullet); `intent/plugins/claude/rules/agnostic/highlander/RULE.md`; `intent/plugins/claude/skills/in-plan/SKILL.md`; `intent/plugins/claude/skills/in-review/SKILL.md`. Issue I5296638, case 5.

### 6.2 The contract that the shape assumes

Section 4 is cc's ruling, and the shape below follows it. ic gave the shape of the build state on 2026-12-08, after v3:

- The answer's index block gets a field beside `reconciled_at`, named `built` (a bool). It is a fact about the whole index, not about a language or a file. `unindexed` lists files for a structural question and is empty for a lexical one, but an unbuilt index must make a lexical answer incomplete too.
- `complete` stays computed and is never stored: it is `built`, and no gap, no stale file and no unindexed entry.
- An absent `reconciled_at` does not carry the meaning. The named field does.
- On the wire, `built` takes `#[serde(default)]` as true, so an answer from an older daemon reads as it did then (the precedent of issue 0548), and no note says that a daemon did not read a tree that it did read.
- The two new reasons, `unparsable` and `parse-errors`, are values of `reason` in the entries of Part 1.

From 2026-12-08, design.md is the home of ic's words, and ic banks no version 4 of its section.

### 6.3 Part 1. Each unindexed entry names its files (WP f1c524c5, S)

- Each `Unindexed` entry keeps `lang` (null for a file with no language) and `reason`.
- Each entry gets `paths`: the files in the reach with that language and that reason, sorted, up to a named number.
- Each entry gets `paths_total`: the count of all those files.
- This is the shape of `resolution.<lang>.stale` with `stale_total`, which `STALE_NAMED` caps. The new list gets a constant of its own.
- The wire (`Op::Search` to and from intentd) reads both new fields with `#[serde(default)]`. An answer from an older daemon then reads as it does today. The `unindexed` list itself took this step after issue 0548.
- When cc's detection gives each script with no extension its language, the declared half of `unindexed_for` has no file left to stand for. cc's ruling (section 4, item 6): it goes.
- cc's addition: `lib/templates/.claude/scripts/index-freshness.bash` reads each entry's `paths` in its path check, so the hooks take the fix with the shape (issue I5296638, case 8).

### 6.4 Part 2. The words name the files (WP dce065c6, S)

`Unindexed::words()` stays the one home for the words of an unindexed entry, and the CLI prints them. The explorer prints none of them, because it asks only text questions and no entry reaches it (hv decision 163). The not-read note is `IndexFreshness::unbuilt_note()`, and every face prints it, the explorer too. The new words, by case:

| Case                                                    | Words                                                                                                                                                             |
| ------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A language, with each file named                        | `the index names no symbols in 3 shell files that this question can reach (no-grammar): a, b, c. Grep those files.`                                               |
| A language, with more files than named                  | The same words, then `And 12 more: intent index status lists them all.`                                                                                           |
| `unparsable`                                            | The words of `no-grammar`, with its own reason: `the index names no symbols in N <lang> files that this question can reach (unparsable): a, b. Grep those files.` |
| `parse-errors`, where the index holds part of each file | `the index can miss symbols in N <lang> files that this question can reach (parse-errors): a, b. Grep those files.`                                               |
| The index was never built (`built: false`)              | `the index has not read this tree yet, so this answer is not complete. Run intent index rebuild to read it.`                                                      |
| An outline of a file with no language                   | `the index gives this file no language: neither its extension nor its first line names a language that the index knows. Read the file.`                           |

- The clause "nor in any file without an extension" goes. The paths say which files.
- The answer names up to 20 files in each entry (section 4, item 7), for the terminal and for the hooks.
- The MCP answer gets no words. An MCP caller reads `paths`, and the tool description says what to do with them.
- The new words use a full stop where the old words used " -- " (house style; hv decision 91 asks the same of the seeded text).

### 6.5 Part 3. `intent index status` lists the unindexed files (WP 1e95293d, S)

- `intent index status` gets an `unindexed:` block in the form of its `skipped:` block: one line for each language and reason with its count, then each path. The block lists the two new reasons, `unparsable` and `parse-errors`.
- `intent index status` shows `built: no` for an index that was never built, with the remedy `intent index rebuild`.
- The MCP tool `intent_index_status` answers the same.
- A capped note points here. The block lists the whole index, so it can list more files than the question reached. A grep over more files gives no false absence.

### 6.6 Part 4. The two published texts (WP 378a75d1, S)

Both texts are in `surface/dispatch-table.json`. `dispatch-table.md` is generated from it, and `intent llm guide` renders from it.

- The `search` row's `when_to_use`: the passage from "AND WHEN THE ANSWER SAYS `complete: false`" to its end changes to: "SET `lang` TO THE LANGUAGE OF THE CODE YOU LOOK FOR: `lang` and `path` narrow what the answer must cover, and `complete` is judged for that reach alone. WHEN THE ANSWER SAYS `complete: false`, GREP THE FILES THAT IT LISTS, AND TRUST THE INDEX FOR EVERY OTHER FILE. It lists them under `index.unindexed[].paths`, under `index.stale`, and under `index.skipped` where the reason is `too-large` or `unreadable`. Where an entry's `paths_total` is more than its list, `intent index status` lists them all. A binary file or a symlink is listed under `skipped` and leaves the answer complete. WHEN THE ANSWER SAYS `built: false`, the index has not read this tree: grep, and tell the person that `intent index rebuild` reads it. The index finds a file's language by its extension, and for a file whose extension names none, by a `#!` line or a `# shellcheck shell=` line on its first line." Its last two sentences are the `built: false` sentence below and cc's sentence on how the index finds a file's language.
- The help of the `lang` flag: "Keep only hits in this language, and judge `complete` for it alone; repeatable".
- The help of the `path` flag: "Keep only hits whose project-relative path matches this glob (`*` within a segment, `**` across), and judge `complete` for these paths alone".
- `mcp_instructions`: the clause "when it says complete: false, grep the paths it names" becomes true, and it stays. The sentences on a file's language and on `index.unindexed` change as in the `when_to_use` passage. The sentence on ToolSearch stays.
- The tool description and the server instructions each get one sentence on `built: false`: "the index has not read this tree: grep, and tell the person that intent index rebuild reads it". `index rebuild` is withheld from MCP, and its row says that an agent does not start it unasked.
- The sentence "The index knows a file's language only by its extension" becomes cc's rule, in both texts: the extension decides first, and for a file whose extension names none, a `#!` line or a `# shellcheck shell=` line on its first line.
- One home for the shared words: one constant for each rule in `intentsvcs::search::rule` (`REACH`, `GREP`, `CAPPED`, `UNBUILT`, `LANGUAGE`), as `level_words` is for the reference levels. `published_rules()` lists the rules that both texts carry, and `rules_missing_from(text, rules)` is the one comparison, with case, backticks and a flag's `--` set aside. The rules name no face: a text says where its face lists the files in a sentence of its own. The test `the_published_text_carries_each_languages_reference_gap` (`native/rust/crates/intent-cli/src/mcp.rs`) pins both texts to that home for the levels. A sibling test does the same for the rules.
- Both texts give the rules first, and the levels and level 3 after them (issue I2cb3696). Claude Code gives the model only the first 4096 characters of a tool's description and of a server's instructions, and each text is longer. The test `each_rule_is_in_the_part_of_each_text_that_claude_code_gives_the_model` (`mcp.rs`) fails when a rule ends after that cut in either text. The cut has one name there, `CLAUDE_CODE_CUT`.

### 6.7 Part 5. The rule in the root files, and its copies (WP f0ff58b9, S)

- `lib/templates/llm/_AGENTS.md` gets a section of its own, "## Finding code", in the CLI form, for any agent (below, as it landed).
- `lib/templates/llm/_CLAUDE.md`'s "Finding code" points to that section for the rule, and keeps only what is Claude's: the MCP tool and the step that loads it (below, as it landed).
- The four copies of the prior-art sentence get one home: the new section of `_AGENTS.md`. The `MODULES.md` bullet, the Highlander rule and the two skills then point to it. The two templates, the two skills and the Highlander rule are all on cc's paths (vc, 2026-12-08, from the roster). cc names the builder in its WP, and ic gives the words and their shape. All four copies change in one bank, so no copy says something different.
- The sibling test of Part 4 also pins the two templates to the one home: each template carries `rule::REACH` and `rule::GREP`, and the test calls `rules_missing_from` with those two. The build embeds the templates.
- Each Intent project gets the new root files at its first `intent upgrade` after the cut. `agents_sync_parity.rs` asserts properties and lists no sections, so a new section passes it.

The section in `_AGENTS.md`, as it landed:

> ## Finding code
>
> Search source code with Intent's index first, and fall back to grep only where its answer is not complete. Ask the index with these commands:
>
> - `intent search --kind def --lang <lang> <name>` finds where a name is defined.
> - `intent search --context <name> --lang <lang>` finds a definition and the places that call it.
> - `intent search --outline <path>` lists the symbols in a file, with their lines.
>
> Set `--lang` to the language of the code: `--lang` and `--path` narrow what the answer must cover, and `complete` is judged for that reach alone. When the answer is not complete, grep the files that it lists, and trust the index for every other file. Its notes and warnings list them. In `--json` they are under `index.unindexed[].paths`, under `index.stale`, and under `index.skipped` where the reason is `too-large` or `unreadable`. A note on a language names up to 20 files and counts all of them, and `intent index status` lists them all.
>
> The index names symbols only in the languages that the project declares and this build can parse, and `intent index status` shows each declared language's grammar. The index finds a file's language by its extension, and for a file whose extension names none, by a `#!` line or a `# shellcheck shell=` line on its first line. An index that has not read the whole tree answers not complete. When a note says that the index has not read this tree: grep, and tell the person that `intent index rebuild` reads it.
>
> Grep is also the tool for a regular expression, for each literal occurrence of a text, and for text that is not source code.

The section in `_CLAUDE.md`, as it landed (the load step in dc's words):

> ## Finding code
>
> The "Finding code" section of AGENTS.md is the rule. In Claude Code, use the MCP tool `mcp__intent__intent_search` in place of the CLI. Claude Code loads it at session start, because the server marks it to load. Where it is deferred, `/in-session` loads it through ToolSearch. Where the project has no `intent` server, use the CLI. Call the tool with `kind` set to `def` and the name as `query`, with `context` set to the name, or with `outline` set to a path. Set `lang` to the language of the code: `lang` and `path` narrow what the answer must cover, and `complete` is judged for that reach alone. When the answer says `complete: false`, grep the files that it lists, and trust the index for every other file. It lists them under `index.unindexed[].paths`, under `index.stale`, and under `index.skipped` where the reason is `too-large` or `unreadable`.

The sentence in the four copies, as it landed:

> To check for prior art, search with Intent's index first, as the "Finding code" section of AGENTS.md says. Where the project keeps a registry, `intent modules find <name>` searches that as well.

### 6.8 Part 6. The MCP tool list loads `intent_search` at session start (WP 71b6eda4, XS)

- dc's fact, sent to ic on 2026-12-08: Claude Code 2.1.339 loads a tool at session start when its tools/list entry carries `_meta: {"anthropic/alwaysLoad": true}`. dc checked the key in the installed binary. dc's section proposes it for `intent_search` alone.
- The `search` row in `surface/dispatch-table.json` gets a field, eg `mcp_always_load: true`. An absent field means false.
- The generator (`gen_dispatch_table.sh`) refuses the field on a row that is not `exposed_on_mcp`, or that is not `read`. A tool that loads at session start must only read.
- `tool_frame` (`native/rust/crates/intent-cli/src/mcp_stdio.rs`) adds `_meta` with the key to the entry of each marked tool. No other entry changes.
- The ToolSearch sentence in `mcp_instructions` stays, for a client that does not read the key. The `/in-session` step stays as the fallback (dc's section).
- Proof: one test that the tools/list entry of each marked row carries the key, and that no other entry carries it. The test reads the marked rows from the table.

### 6.9 Proof, one layer for each change

- Parts 1 and 2: unit tests on `unindexed_for` and `Unindexed::words()`, which are pure. One test drives a path that reaches only Rust files, in a project that declares shell, to `complete: true`. One test drives a reach that holds a script the index cannot parse, and finds the script's path in the answer.
- Part 3: one test on the status report's `unindexed:` block.
- Parts 4 and 5: one test pins the two published texts and the two templates to the one home.
- The CLI and TUI notes are a UI change. hv tries them on the local build before any release run (hv directive 3).

## 7. The Claude side (dc's section, folded in)

dc wrote this section on vc's start of 2026-12-08, finished at 04:46Z by date -u at HEAD b23789d84, for cc to fold into design.md (bank `refs/bank/dc/st4ef9a52/v1/section.md`). It covers what makes a Claude in an Intent project search source code with the index first (hv directive 4): the index tool is loaded at session start and after each compact; a project gets Intent's MCP server, and a Claude works without it where it has none; a nudge on Grep and on a Bash grep; and a measure that shows whether Claudes follow the directive. ic's section owns the answer's shape and words, the root-file rule and the MCP tool list, and its Part 6 builds A1's mark. The roster (`intent/whiteboard/README.md`) puts the skills, the hook scripts and the settings template on cc's paths, so cc names the builder of each part in its WP. dc offers to build A2, A3, C1, C2 and D1, the Claude side that vc's todo 113 gives dc. cc folded this section in on 2026-12-08: each part names its WP, and section 7.8 answers dc's questions.

### 7.1 What is true now

Read on 2026-12-08, on brew Intent 3.6.3 and Claude Code 2.1.339 on rhadamanth. A fact from the Claude Code docs names its page.

1. Claude Code defers each MCP tool by default (`ENABLE_TOOL_SEARCH` unset). A Claude must call ToolSearch to load a deferred tool before its first call (code.claude.com/docs/en/mcp.md, "Scale with MCP tool search").
2. A server can mark one tool to load at session start: `_meta: {"anthropic/alwaysLoad": true}` on that tool's `tools/list` entry, from Claude Code 2.1.285 (mcp.md). The 2.1.339 binary carries the key.
3. A project can mark a whole server to load at session start: `"alwaysLoad": true` on its `.mcp.json` entry. Then each tool of the server loads, and session start waits for the server to connect (the setting's help text in the 2.1.339 binary).
4. Intent's server lists 84 tools. The `intent_search` entry is about 6 KB of JSON, and all the entries together are about 60 KB. No entry carries `_meta` today.
5. `allowed-tools` in a skill grants permission only. It does not load a deferred tool (skills.md).
6. SessionStart fires on startup, resume, clear and compact, automatic and manual, and its stdout reaches the model (hooks.md). Intent's `.claude/settings.json` uses the matcher `startup|resume|clear|compact`.
7. The server's `instructions` reach the model at session start, also when the server's tools are deferred (mcp.md). Intent's instructions already tell a client to load the tool through ToolSearch.
8. No session-start step names the index tool: not the SessionStart hook `session-context.sh`, and not `/in-session` (ic's finding 5).
9. `intent claude upgrade --apply` seeds `.mcp.json` with the `intent` server (`intent mcp`) only when the file is absent, and it never rewrites the file (AC-24.1, `canon.rs`). `--skip-settings` declines it. `intent init` does not write it.
10. On rhadamanth, Orac and Herdrtool have no `.mcp.json`. Conflab and Lamplight have one that names other servers and not `intent`, because a seed only fills an absent file. Each other Intent project under `~/Devel/prj` declares `intent`. A Claude in those four projects has no `mcp__intent__` tools, and the CLI still works (the Desk's note from Orac's fold).
11. Claude Code asks each user to approve the servers in a project's `.mcp.json`, in an interactive session. Until then the server is "Pending approval", and its tools are absent. The user settings `enableAllProjectMcpServers` and `enabledMcpjsonServers` approve them. A committed `.claude/settings.json` cannot approve them in an untrusted folder. A `claude -p` run loads them without a prompt (mcp.md).
12. The CLI asks the same index, and its `--json` answer is the same envelope as the tool's (`the_search_tool_and_json_are_one_envelope.rs`).
13. `post-tool-symbol-context.sh` ships in `lib/templates/.claude/scripts/` and in `install::HOOKS`, and no settings template wires it, so it is off by default. A project wires it in `.claude/settings.local.json`, with the matcher `Grep|Bash`. After a search whose one pattern is one name, by the Grep tool or by a Bash command that runs one `grep`, `rg` or `git grep`, it adds the answer of `intent search --context <name>` as `additionalContext`. It adds nothing when the index does not answer for the paths that it would name (`index-freshness.bash`). It never blocks. Its header records that almost all searches go through Bash, not the Grep tool.
14. Canon merges the settings template into each project's `.claude/settings.json` at `intent claude upgrade --apply`. It removes Intent's entries, puts the template's entries back, and keeps the owner's entries (`merge_settings`, issue 0606).
15. A PreToolUse hook can add text for the model with `hookSpecificOutput.additionalContext` (hooks.md). The docs show it with `permissionDecision: "allow"`. `allow` skips the permission prompt, so a hook that returns it for Bash approves commands that the user's settings would ask about. The docs do not say that `additionalContext` with no `permissionDecision` reaches the model on PreToolUse.
16. The header of `post-tool-symbol-context.sh` refuses a PreToolUse redirect, a hook that replaces the call, because a redirect can be wrong in a way that the model cannot see. A hook that only adds text replaces nothing.
17. vc's `search-use.jq` puts each tool call of a session transcript in one of two classes: index (the MCP tool, or a Bash `intent search` or `intent index`) or grep (the Grep tool, or a Bash `grep`, `rg`, `ugrep` or `ag`). It is in vc's session scratchpad, which a reboot clears.
18. `/in-autopsy` reads a seat's sessions with `autopsy.exs`, and reports each finding with its quote and its rule. Each check is one entry in `Autopsy.Checks.all/0`, with a name, a rule source and one pure function. By its own rule, it gives no totals. `tests/unit/test_autopsy.bats` tests it.

Locations: `intent/plugins/claude/skills/in-session/SKILL.md`; `lib/templates/.claude/scripts/session-context.sh`, `post-tool-symbol-context.sh` and `index-freshness.bash`; `lib/templates/.claude/settings.json`; `native/rust/crates/intentsvcs/src/canon.rs` (`merge_settings`, the `.mcp.json` seed); `native/rust/crates/intentsvcs/src/doctor.rs`; `intent/plugins/claude/skills/in-autopsy/scripts/autopsy.exs`; `tests/unit/test_autopsy.bats`.

### 7.2 Part A. The index tool is loaded at session start and after each compact

- **A1 (WP 71b6eda4, ic's Part 6, XS).** The server marks `intent_search` alone to load at session start. Where the user approved the server, Claude Code 2.1.285 or later loads the tool at session start, and it stays loaded after each compact. No Claude has a step to forget. The cost is about 6 KB of context in each session. dc does not propose `alwaysLoad` on the `.mcp.json` entry: it loads all 84 tools (about 60 KB), it holds session start until the server connects, and canon never rewrites `.mcp.json`, so no project that has the file would get the change.
- **A2 (WP 3d66f911, `/in-session`, XS).** A new step after step 1, in these words: "Load Intent's index tool. If `mcp__intent__intent_search` is deferred, load it with ToolSearch (`select:mcp__intent__intent_search`). If the session has no `mcp__intent__` tools, use `intent search` through Bash, with the same questions." `/in-session` runs at session start and after each compact. So the step covers an older Claude Code, a server that the user did not approve, and a client that does not read the mark. It reaches each machine through `intent claude skills sync`.
- **A3 (WP 204f35b6, `session-context.sh`, XS).** The `Next:` line names the tool: "Next: run /in-session to load coding skills and Intent's index tool, and release the UserPromptSubmit gate." The hook fires on startup, resume, clear and compact. A change to a shipped hook reaches each project on rhadamanth when it lands, because the install root is Intent's dev checkout (hv decision 107). Check it against brew's Intent first (vc's watch-out 37).

### 7.3 Part B. A project gets the server, and a Claude works without it

- **B1 (in WP 3d66f911 and WP f0ff58b9, XS).** Where the session has no `mcp__intent__` tools, a Claude asks the CLI the same questions: `intent search --kind def --lang <lang> <name> --json`, `intent search --context <name> --lang <lang> --json` and `intent search --outline <path> --json`. The answer is the same envelope (fact 12). The A2 step says this. ic's `_AGENTS.md` draft gives the CLI form, and its `_CLAUDE.md` draft points to it.
- **B2 (WP c8587bcd, `intent doctor`, S).** A new Advisory finding: the project wires Claude Code (its `.claude/settings.json` carries Intent's hook door), and its `.mcp.json` declares no `intent` server, because the file is absent or names other servers only. The remedy names both cases: `intent claude upgrade --apply` seeds an absent file, and a present file takes the `intent` entry by hand. An Advisory finding does not refuse a commit. A project that declined with `--skip-settings` carries no Intent hook door, so it gets no finding. Under hv's e2, its remedy names `intent claude upgrade --apply` for both cases, because canon now adds the entry (WP 1044351f).
- **B3 (hv chose it as e2 in decision (e): WP 1044351f).** Canon could add the `intent` entry to a `.mcp.json` that lacks it. That changes AC-24.1 (seed an absent file, never rewrite one), whose reason is that a project that edited the file decided something. B2 tells the project and leaves the decision with it.
- A1 and A2 do not reach a session whose user has not approved the server. The CLI form in A2 covers that session.

### 7.4 Part C. A nudge on Grep and on a Bash grep

- **C1 (WP c1952b57, the settings template, M with cc's and dc's additions).** The template wires `post-tool-symbol-context` on PostToolUse with the matcher `Grep|Bash`, and each project gets it at its next `intent claude upgrade --apply` (fact 14). The hook is built, it never blocks, and the model reads its text (driven on 2026-09-16). C1 changes the hook's own rule: its header says that turning it on is the project's decision, not one that an upgrade takes for the project. So C1 needs hv's word, through vc: decision (d). The hook's header and its "Opt in" text change with it.
- cc's addition to C1, with dc's two additions of 2026-12-08: the hook caps the rows that it adds. When it leaves rows out, its text says how many and names the command that lists them all. It adds nothing when the search reads no path inside the project: each path that it names is outside the project, or a pipe feeds it. So the recogniser returns each path operand and whether a pipe feeds the search, and the hook resolves each path against the payload's cwd. Decision (d) gives the reason. With the cap and its tests, C1 is M.
- **C2 (WP 9f8c7406, a PreToolUse hook, M, only if D1 shows the need).** A new hook, `pre-tool-index-first`, with the matcher `Grep|Bash`. Before a search whose one pattern is one name, it adds one line: the index question to ask in its place. It returns `additionalContext` and no `permissionDecision`, so it changes no permission (fact 15). It speaks only when the index answers for the name (`index-freshness.bash`). C1 and C2 then share one recogniser: `bash_search_pattern` moves from `post-tool-symbol-context.sh` to a sourced `.bash` file beside `index-freshness.bash` (Highlander). C2 adds an `install::HOOKS` entry and a template entry. Its gain over C1: the Claude reads the line before the grep runs. Its cost: one more hook run before each Bash call. The recogniser declines a command with no grep word at once, and a command over 512 bytes unread. Before C2 ships, a headless drive proves that `additionalContext` with no `permissionDecision` reaches the model on PreToolUse.

### 7.5 Part D. A standing measure

- **D1 (WP 0d379129, `autopsy.exs`, S).** A new check, `grep_before_index`, with the source "hv directive 4 (`intent wb show hv`)". In each part of a session, where a compact starts a new part, it gives one finding at the first search of the grep class that comes before any search of the index class. The classes are those of vc's `search-use.jq`, which this check replaces. It gives at most one finding for each part, and no total. The judge (in-autopsy step 5) drops a finding whose grep searched text that is not source code, or a shell file while shell has no grammar, because directive 4 allows both. A seat runs it at a fold, and the mediator runs it across the team before a release.

### 7.6 Issue I5296638 reaches the hooks

- `index-freshness.bash` takes `index.complete == true` as a fast path. Its path check reads `skipped` and `stale` only, not `unindexed`. So an answer that says `complete: true` for a name that a script with no extension also defines (I5296638, case 1) passes it. An answer that names shell under `unindexed` passes it too.
- C1 stays safe: it speaks after the grep, and the grep's own result stays beside its text. C2 is not safe until the flag is fixed and shell is indexed, because it speaks before the grep, and a Claude could skip a grep that would find the definition.
- When `unindexed` names files (ic's Part 1), the path check in `index-freshness.bash` reads them too. It is one function, so C1 and C2 get the fix together.
- cc filed this as case 8 of the issue. WP f1c524c5 carries the change to `index-freshness.bash` (section 6.3).

### 7.7 Proof, one layer for each change

- A1: ic's Part 6 test, and one headless session (`claude -p`) that calls `mcp__intent__intent_search` with no ToolSearch call.
- A2, A3 and B1: a read. A3 also takes the check of vc's watch-out 37.
- B2: one doctor test for each case: no file, a file with other servers only, and a project that declined.
- C1: canon's settings tests take the new entry, and one headless session shows the added text after a `git grep` for a Rust name. The same session checks that a project that also wired the hook in `.claude/settings.local.json` runs it once.
- C2: one headless drive before it ships, and a test of the shared recogniser.
- D1: cases in `tests/unit/test_autopsy.bats` with transcript fixtures: a grep before an index search (a finding), an index search before a grep (no finding), and a compact between the two (one finding in each part).

### 7.8 dc's questions, answered

1. C1, for hv: decision (d) in section 2.
2. B3, for hv: decision (e) in section 2.
3. A1's cost of about 6 KB of context in each session: cc puts no separate question. Section 2 names the cost, so hv sees it and can refuse it.
4. The builders: dc builds A2, A3, C1, C2 and D1, as dc offered, and each WP names dc. They are on cc's paths by the roster. ic builds A1 as its Part 6. cc builds B2.

## 8. The parts, their order and their sizes

| WP       | Part                                                                    | Size | Builder        | Waits for                                                    |
| -------- | ----------------------------------------------------------------------- | ---- | -------------- | ------------------------------------------------------------ |
| f2b25cd5 | Detection by the first line                                             | S    | cc             | none                                                         |
| 3397c337 | The shell grammar and Intent's shell query                              | M    | cc             | f2b25cd5                                                     |
| 8d3b94c2 | `complete` covers the reach                                             | M    | cc             | f2b25cd5, 6baaa180; lands with f1c524c5                      |
| 6baaa180 | The daemon builds an index that was never built                         | S    | cc             | none                                                         |
| bf168759 | The text search ranks code hits beside prose hits                       | S    | cc             | none                                                         |
| 9aa3a24d | The HEEx grammar, with Intent's own HEEx query (hv's c2), extended      | L    | cc             | f2b25cd5; its measure first                                  |
| f1c524c5 | Each unindexed entry names its files (ic's Part 1)                      | S    | cc, ic's shape | lands with 8d3b94c2                                          |
| dce065c6 | The search notes name the files (ic's Part 2)                           | S    | cc, ic's words | f1c524c5                                                     |
| 1e95293d | `intent index status` lists the files (ic's Part 3)                     | S    | cc, ic's shape | f1c524c5                                                     |
| 378a75d1 | The tool description and server instructions (ic's Part 4)              | S    | ic             | f1c524c5; f2b25cd5's words                                   |
| f0ff58b9 | The rule in the root files, and its copies (ic's Part 5)                | S    | cc, ic's words | 378a75d1's home                                              |
| 71b6eda4 | The MCP tool list loads `intent_search` at start (ic's Part 6)          | XS   | ic             | none                                                         |
| 3d66f911 | `/in-session` loads the index tool, or names the CLI (dc's A2 and B1)   | XS   | dc             | none                                                         |
| 204f35b6 | The SessionStart line names the index tool (dc's A3)                    | XS   | dc             | the check of vc's watch-out 37                               |
| c8587bcd | `intent doctor` finds a project with no `intent` server (dc's B2)       | S    | cc             | 1044351f                                                     |
| 1044351f | Canon adds the `intent` server to a `.mcp.json` that lacks it (hv's e2) | S    | cc             | none                                                         |
| c1952b57 | The settings template wires the PostToolUse index hook (dc's C1)        | M    | dc             | none                                                         |
| 9f8c7406 | A PreToolUse line before a one-name grep (dc's C2)                      | M    | dc             | 0d379129's findings; 8d3b94c2 and f1c524c5; a headless drive |
| 0d379129 | The autopsy finds a grep before the first index search (dc's D1)        | S    | dc             | none                                                         |

- The index parts together are XL, with the HEEx grammar. The interface parts together are M. The Claude side is L, and 9f8c7406 adds M to it if it goes ahead.
- The index and the interfaces: f2b25cd5 first. 3397c337 and 9aa3a24d start with their measures. 8d3b94c2 and f1c524c5 land in one bank, then dce065c6 and 1e95293d. 6baaa180 and bf168759 do not wait on the others. The texts and the root files go last, so their words describe what the code does.
- The Claude side: 3d66f911 and 204f35b6 first, because they wait for no ruling. 71b6eda4 with ic's other parts. 1044351f, c8587bcd and 0d379129 next, with 1044351f before c8587bcd. c1952b57 on hv's (d). 9f8c7406 last, and only if 0d379129's findings show that Claudes still grep first after the others land. If the findings do not show it before the cut, cc proposes to vc that 9f8c7406 is cancelled, with its reason.
- Everything rides one cut (hv directive 1). hv tries the CLI and TUI notes on the local build before the release run (hv directive 3).

## 9. Proof

One layer for each change (hv's standing rule). Each WP's acceptance criteria name its proof. The pure functions take unit tests: detection, `unindexed_for`, `complete`, `Unindexed::words()` and the merge of the two FTS tables. The reconcile, the store migration and the daemon take one test each. The measure in WP 3397c337 is a record. The Claude side's proof is in section 7.7: a headless session for the loaded tool and for the PostToolUse hook, a doctor test for each case of the Advisory finding, and transcript fixtures for the autopsy check.

## 10. Out of scope

- A language that no project declares: Python, JavaScript, CSS, HTML, YAML and TOML.
- A path in a project's config that declares a file's language. The fleet holds no source file that detection misses (section 3.1).
- Level 3 for shell. No toolchain resolves shell names.

## 11. Risks

- The `parse-errors` rule can make many answers say `complete: false` if tree-sitter-bash leaves error nodes in much of the fleet's bash. The measure in WP 3397c337 gives the rate before WP 8d3b94c2 lands. If the rate is high, cc puts the rule to hv again.
- The shell query follows tree-sitter-bash's node names. The workspace pins the grammar, and a test fails when a name moves.
- References to every command call make the store larger. The measure in WP 3397c337 reports the growth.
- The store migration of WP 8d3b94c2 runs on open. A dev build migrates the store it opens, so the work drives it on a clone.
- The wire changes. An answer from an older intentd lacks the new fields, and `#[serde(default)]` reads it as today.
- The loaded tool (WP 71b6eda4) reaches only a session whose user approved the server, on Claude Code 2.1.285 or later. The `/in-session` step (WP 3d66f911) covers the other sessions, and names the CLI where the server is absent.
- WP 9f8c7406 rests on a fact that the docs do not state: that `additionalContext` with no `permissionDecision` reaches the model on PreToolUse. A headless drive proves it before the hook ships.
- The PostToolUse hook adds the whole `context` answer for a common name, also after a grep that a pipe feeds. WP c1952b57 caps it, and keeps it silent for a search that reads no path inside the project.
- The HEEx grammar is one more grammar to keep current, with its own query and binary size. Its measure comes first. The parse of embedded ranges adds work to each reconcile of an `.ex` file that holds a `~H` sigil.
- Canon now rewrites a `.mcp.json` that a project edited (hv's e2). It writes the file again, so the file's layout can change, and a project that removed the `intent` entry on purpose gets it back at each upgrade.
