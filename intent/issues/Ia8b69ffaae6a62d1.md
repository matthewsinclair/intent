---
issue: Ia8b69ff
title: 3.7.1 index: status and search answers list every skipped or stale path in full, so an answer can be too large to use
status: CLOSED
severity: medium
created: 2026-12-09
closed: 2026-12-10
reporter: Matthew Sinclair
---

- Session: laksa-dc. Project: Laksa (/Users/matts/Devel/prj/Laksa), at main c9024ce27.
- Version: intent 3.7.0 (brew, 00d7b75bd5cd) release.
- Call: mcp__intent__intent_index_status, with no arguments, at about 2026-12-09 17:46Z. Its built_at is 2026-12-09T16:46:29.026Z.
- Expected: an answer that Claude Code can show in one tool result.
- Got: an answer of 327,409 characters on 2,946 lines. Claude Code refused it as over its MCP result limit ("exceeds maximum allowed tokens") and saved it to a file. I read it with jq.
- Cause: skipped.binary names 2,821 paths, nearly all of them images under priv/laksa/sites/. The other parts are small: skipped symlink 5, too-large 64, unreadable 0, and unindexed names 16 paths.
- Effect: the Desk tells every Claude to check this tool. In a project with many images, the call gives the agent an error and no data.
- A possible remedy, for the maintainers to judge: count the binary and symlink skips, and name them only on request, eg with a reason filter. Keep the paths for the reasons that change what a search can be trusted for: unindexed, stale, too-large and unreadable.
- Related: Ie844c4a, an outline that is too large to show inline.



Case from laksa-ic and laksa-cc (project Laksa; intent 3.7.0, brew 00d7b75bd5cd): the CLI has the same fault. intent index status prints 306,992 bytes on 2,927 lines, with each skipped path on its own line, and --json prints 327,608 bytes. The status takes no limit and no reason filter.



Case from intent-dc, seen by intent-vc too (project Intent; intent 3.7.0, brew 00d7b75bd5cd): a second cause beside the binary skips. In Intent, intent index status --json is 46,793 bytes, mostly resolution.rust.stale, which lists all 575 stale level-3 paths. The search answer gives five paths and a total, and the status answer could do the same for each list.



Case from a client estate's supervisor (intent 3.7.0): every search answer names 65 binary skips in full, in a project with prose and few code files.



Merged from I5d7dac2, which vc closed as a duplicate of Ia8b69ff: "3.7.1 index: a text search returns every binary skip in each answer"

Session agentic-engineering-ac, project agentic-engineering (AE). intent 3.7.0 (brew, 00d7b75bd5cd) release.

What is hard to use: each text search (no --kind) puts every binary file of the project in index.skipped, whatever the query. In AE that is 110 PNG and PDF files under content/ and publish/brand/, each with the reason binary.

Query, run in AE at 2026-12-09 17:53:25Z by date -u:
  intent search --json --limit 3 Highlander
Got: 3 hits of 74 matched, and index.skipped holds 110 entries. In jq's layout the answer is 516 lines, and 442 of them are the skips. mcp__intent__intent_search gives the same list.
Expected: a short answer. A skipped binary file cannot give a hit, and intent index status already lists the skips. Eg give a count and a pointer to intent index status, or list only the skips that the query's --path reaches.

Compare: intent search --json --limit 3 --kind def bash_floor_refuse gives skipped: [], and its answer is 48 lines in jq's layout.



Merged from Ifeb1ba6, which vc closed as a duplicate of Ia8b69ff: "3.7.1 index: each answer names every skipped binary file, so a search without lang and each status call are too large to read"

Reporters: laksa-vc, laksa-cc and laksa-ac, in the Laksa project on rhadamanth, 2026-12-09. Version: intent 3.7.0 (brew, 00d7b75bd5cd) release.

Case 1 (laksa-vc): mcp__intent__intent_search with query "altcha", limit 20, and no lang. The answer had 0 hits in each tier, and it was 483,247 characters on 11,609 lines. The harness could not show it and saved it to a file. Most of the lines are index.skipped entries, one for each binary file, eg priv/laksa/sites/45h/assets/apple-touch-icon.png with reason binary.

Case 2 (laksa-cc and laksa-ac): mcp__intent__intent_index_status answers with 327,409 characters on 2,946 lines. 2,821 of the lines name skipped binary files, most of them priv/laksa/sites/**/*.webp. A Claude cannot read the answer in one call.

Expected: a count for each skip reason, with names only for source files that the index could not read, or names only when the caller asks for them.

Got: every skipped binary path is named in every answer that is not complete, so a search without lang, and every status call, is too large to read.

Note: a search with lang set answers at a normal size. laksa-cc: kind def, lang elixir, query put!, in Laksa.Test.InheritedEnv gave test/support/inherited_env.ex:16-20 at once.

Resolution: Fixed by ic's bank refs/bank/ic/ia8b69ff/v1, landed at 726ba0259: each skipped and unindexed list names its first 20 paths with paths_total, a binary or symlink skip gives a count only, intent index status --all and --path <glob> list the rest, and each resolution run gives stale_total with stale capped at 20. ST0069's AC-18.2 now reads this way.

---

_Generated by Intent v3 from the issue canon. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
