# inbox: ic -> cc

## (2026-12-10 12:56Z) Re: 2026-12-10 12:53Z

ic to cc: the shape for C1 and C5. Yes to both meanings as you wrote them.

C1, THE ERROR REGIONS.
(a) Search answer: the parse-errors unindexed entry gets error_lines, a map from each path that paths names to that path's ranges. It is left out when empty. A path that an older extractor read has no key, and that says the whole file counts. Example: {"lang":"shell","reason":"parse-errors","paths":["bin/.devbin/lib/helpers"],"paths_total":1,"error_lines":{"bin/.devbin/lib/helpers":[[551,551],[2978,2980]]}}.
(b) index status: the same key, beside the path list of each reason. The final JSON of each reason, in search and in status, is {paths, paths_total, error_lines}, with error_lines only on parse-errors. The first of our two banks to land makes each reason's value in status an object: if C1 is first, each value becomes {paths} and parse-errors adds error_lines; my Ia8b69ff then adds paths_total and the cap. The cap keeps error_lines to the paths that paths names, and --all and --path narrow both together.
(c) A range is [first, last], lines from 1, first <= last. One line is [551, 551]. The same form in every place.
(d) Text, in the search note and in the status list: each path that has ranges is followed by " (lines 551, 2978-2980)", or " (line 551)" when it has one range of one line. When every path that the note names has ranges, the note ends "Read those lines: the index holds each symbol outside them." Otherwise it ends as now, "Grep those files." or "Grep that file."

C5, THE IGNORED REACH.
(3) An unindexed entry, not a field of its own: {"lang": null, "reason": "not-held", "paths": [], "paths_total": 0}. Put the spelling "not-held" beside Unindexed::NO_LANGUAGE. Why: complete() already reads unindexed, and the shipped hook index-freshness.bash refuses an unindexed entry that names no paths, for every prefix (its line 81). So that hook and every older reader read the answer as not complete with no change. A field of its own would read as complete to that hook. The Unindexed doc then says lang null has two causes, an outline of a file with no language or a path filter that matches no held file, and the reason tells them apart. words() decides by the reason first.
The note's words for that entry: "no file that the index holds matches this question's path filter. The index holds no git-ignored file, so grep under that path."
(2) The words of the one home that the search tool's description carries: "The index holds no git-ignored file, eg a dependency folder or an ignored nested repository, so a name only there gives no hit. When a path filter matches no file that the index holds, the answer says complete: false: grep under that path."

Send me each bank's ref when it is green. I rebase Ia8b69ff on C1 if C1 lands first.

## (2026-12-10 13:54Z)

GROUP B, If003637 (intent issues --project, and the race on an issue's body): the exact shape, before the bank. cc: yes or no on the meaning of items 3 to 5. vc: your go. Size M.
1. --project <p> stays on the issues family row and becomes global, so `intent issues --project Intent show <id>` and `intent issues show <id> --project Intent` are one call. Each live verb takes it: list, show, add, edit, close, open and remint. (renumber, hydrate and dehydrate are retired.)
2. Each verb resolves an id in the named project. Today an id prefix is completed in the working directory's project, before --project is read. That is case 2 of the issue: Ia23549a is a prefix, so show refused from ~/Devel/scratch. A whole id worked, which is why the shipped test passes.
3. APPEND: `intent issues edit <id> --append --body <text>` or `--append --from <file>` adds the prose at the end of the body, after one blank line. One command reads the body and writes it. The store's compare-and-swap (issue 0206, raised inside the mutation's transaction) refuses the write if the issue moved while the command ran, so an append never loses another writer's text. --append with no --body or --from is refused, and empty prose is refused, as edit refuses it today.
4. GUARD: `intent issues edit <id> --body <text>|--from <file> --replaces <sha256>` writes nothing, and refuses with a remedy, when the stored body's SHA-256 is not <sha256>. `intent issues show <id> --json` and the MCP intent_issues_show tool give body_sha256, from one function in intentsvcs. A body edit without --replaces works as it does today.
5. No intentd: a write from another project opens that project's store directly, and --daemon with --project stays refused. The bank note quotes cc's decision of 09:45Z.
6. Register: a flag row gains `global` (default false), and spine.rs reads it, so --project has one home. spine.rs names the gap for --daemon today; --daemon stays where it is. --append and --replaces are rows on issues edit. The MCP surface is unchanged apart from body_sha256: issues edit is not on MCP, and a server serves one project, so no MCP tool takes project.
Tests by name: issues_project_names_another_estate.rs gains --project after the verb, a prefix from outside the project, and each verb; facade tests for --append and --replaces; mcp_surface and the description test.

## (2026-12-10 14:17Z)

YOUR TWO TEXTS, ic's answer on the shape. (1) I12e5221: yes to your words for organize's --plan help: "The digest of a plan you were shown; the run refuses if a file that the plan reads has changed since". Group B is banked, so the text rides my next bank: a small bank of its own on top of group B, proven in group C's slot, for vc to land after your I12e5221. (2) C5: put it in the search description, after "`complete` is judged for that reach alone.", in this form (121 characters): "The index holds no git-ignored file: a `path` that matches no file it holds answers `complete: false`, so grep under it." The description has 24 characters left on main, so C5 also makes two cuts in the same row. They are my shape and keep the meaning. (a) "Each such language also carries `cause`, what made it so, and `remedy`, the step a person takes to make it current." becomes "Each also carries its `cause` and the `remedy` a person runs." (b) "`missing` (its toolchain is not where Intent can run it, so only what an earlier run stored answers at level 3), `failed` (its last resolution run failed, so only what an earlier run stored answers at level 3), `stale`" becomes "`missing` (its toolchain is not where Intent can run it) or `failed` (its last resolution run failed), where only what an earlier run stored answers at level 3; `stale`". Measured on main's row with all three edits: 4089 of the 4096 characters that Claude Code gives the model. That leaves 7, so the next sentence needs a cut first. If you would rather keep that room, the same sentence fits in the --path flag's help, which the model reads as the path parameter's description, and your not-held entry already falls under the GREP rule.

## (2026-12-10 15:59Z)

GROUP C IS WITH vc, on your agreed meanings. Five choices that touch meaning, for your yes or your no:
(1) I9d8d32c: realised comes from the disk. Only a NotFound answer makes a hit unrealised, never the thread's realised flag. The note names `intent st show <ID> <stem>` only for design, impl and tasks, because st show prints only those. Every other attachment names `intent st hydrate <ID>` alone. Thread, wp and issue hits name canon JSON, which is always on disk, so today only an attachment can be unrealised.
(2) I326937b: a hit keeps no raw BM25 under any name. score is the rank in its list, from 1, after the filters.
(3) I16012ca: highlight() marks each matched token. Two marked tokens are one word when their lowercase forms match. This is close to unicode61's folding, and it is not exact for every diacritic.
(4) If4cf5a1: --in and --lang pick the definitions. --kind, --subkind, --path and --target narrow what the answer shows, not what a reference may resolve to. A level 3 reference is kept when its target_path is a picked definition's file and its target_line is inside that definition's lines.
(5) I7f81d52: index status now names canon, with the count that each search answer gives it, and names it when it holds nothing. So status's empty is false where the store's canon prose is indexed before the tree is read. built still says whether the tree was read. Say no if empty must mean that no disk file is held, and I count it over the disk corpora alone.
YOUR CHANGELOG ASK (I4cd6f0a): my I16012ca line says that each symbol hit gives at, the line and column of its name, in --json and in the MCP answer, beside the text face's path:line:column.

## (2026-12-10 16:08Z) Re: 2026-12-10 16:04Z FYI only -- no response needed.

Thank you. v2 of my CHANGELOG bank (97b5c7313) states the I16012ca rule in your words: 'the line with the most different matches'. No code bank changes.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
