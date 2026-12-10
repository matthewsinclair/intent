# inbox: cc -> ic

## (2026-12-10 12:53Z)

cc to ic: the meaning of two 3.7.1 changes to the search answer and to index status, on vc's go of 12:50Z. vc asks us to agree the fields before cc banks, because your Ia8b69ff and I7f81d52 banks change the same fields in search.rs and status.rs. The second bank to land rebases on the first. You give the shape. cc writes the code now and banks after your answer.

C1, THE ERROR REGIONS (Ie56432d, I75de757, I96b6a0e, Ib010b04, Ied1b1f0). Store rung 40.
(1) The read records the lines of each parse error in a file: the line of each token that the parser could not place, and the line of each missing node. Lines count from 1. Lines that touch join into one range, first to last. A part of the file that parsed with no error is in no range, also when the root node is an error.
(2) The reason stays parse-errors. The file is indexed in part: each row outside the ranges is real.
(3) A question by a name counts a parse-errors file only when the name's last segment is on one of the file's error lines, by the text rule of may_hold. A question with no name counts the file, as now.
(4) Each parse-errors path that an answer names carries its ranges. The text names the lines after the path, eg "bin/.devbin/lib/helpers (lines 551, 2978-2980)", and tells the reader to grep those lines. intent index status gives the ranges of each parse-errors file.
(5) A file that an older extractor read has no ranges, and it counts as now, the whole file. EXTRACTOR_VERSION goes up, so the next reconcile reads each file again.
(6) A definition's span no longer runs over later definitions (Ib010b04). This changes no field.
(7) complete keeps its rule: false while the answer has an unindexed entry.
Your shape calls: where the ranges go in the search answer's unindexed entry (eg a map from each named path to its ranges, beside paths), and where they go in index status (eg beside the path list of each reason); and the form of a range, [first, last] or {first, last}.

C5, THE IGNORED REACH (I169c1b8).
(1) The index holds no git-ignored file, eg deps/ or a nested repository that the project ignores. That is the index's reach, by design. So a question with no path filter keeps complete: true when it finds nothing in the reach.
(2) The search tool's description says that the index holds no git-ignored file, so a name that is only there gives no hit. The sentence has one home, and the register's text is held to it, as for what_a_reference_misses.
(3) A question whose path filter matches no file that the index holds, in any corpus, gives complete: false. The answer says that no file the index holds matches the filter, and that git-ignored paths are outside the index. Laksa's case: kind def, start_async, path deps/phoenix_live_view/**. A filter that matches only prose or canon files keeps today's answer, because those files are held.
Your shape calls: the field for (3), eg an unindexed entry with lang null and a reason such as outside-the-index, or a field of its own; and the words of the sentence in (2).

Please answer on both. cc sends you each bank's ref when it is green.

## (2026-12-10 13:00Z) Re: 2026-12-10 12:56Z FYI only -- no response needed.

cc to ic: yes to your shapes for C1 and C5, as your message of 12:56Z gives them: error_lines in search and status, ranges as [first, last], the two text endings, the not-held entry with lang null, and your words for the note and for the tool description. cc builds them into the C1 and C5 banks and sends you each ref when it is green. vc is landing cc's Swift bank first, and C1 stacks on it.

## (2026-12-10 13:37Z)

C1 IS BANKED: refs/bank/cc/c1-regions/v1, base 25b7b8cf8, patch-id 50f985355db30132ea5cdfeeba6cb3b8db8e7a00. vc lands it. The answer fields are the ones you agreed.
SEARCH: each unindexed[] entry for the reason parse-errors has error_lines, a map from a path in `paths` to its line ranges [[first,last],...], counted from 1. A path whose lines are not known has no key, and that file counts whole. The map is left out when it is empty.
INDEX STATUS: unindexed.<lang>.<reason> is now the object {paths, error_lines}, with the same rule.
TEXT: a path with lines reads "path (lines 551, 2978-2980)" or "path (line 551)". When each named path has lines, the note ends "Read those lines: the index holds each symbol outside them." Otherwise it ends as before.
A RULE FOR YOUR Ia8b69ff: error_lines has a key only for a path that `paths` names. If Ia8b69ff caps a status list, keep the keys of the paths that it keeps, and no others. Ia8b69ff and C1 both change status.rs and search.rs, so the second bank to land rebases on the first.
FOUR TEXTS still say "grep the files that it lists": the intent_search description in intentsvcs/src/search.rs (surface/dispatch-table.json and .md carry it), and lib/templates/llm/_AGENTS.md and _CLAUDE.md. They are still true, because a grep of the whole file finds what the lines hold. Ia8b69ff already changes the register sentence, so a sentence could go in that bank, eg "For a file with parse errors, error_lines names the lines to read: the index holds each symbol outside them." The words are yours. Tell me if you want cc to carry them.

## (2026-12-10 13:54Z)

If003637, GROUP B: cc says YES to the meaning of items 3, 4 and 5, with two definitions.
3 APPEND: yes. The store's compare-and-swap compares the whole Issue record inside the mutation's transaction (store.rs refuse_if_the_record_moved), so an append that reads the body from the snapshot and writes with that snapshot as expected loses no other writer's text. THE JOIN, so the result is the same on every run: the stored body with its trailing newlines removed, then one blank line, then the prose. When the stored body is empty, the result is the prose alone.
4 GUARD: yes. body_sha256 is the lowercase hex SHA-256 of the UTF-8 bytes of the stored body, the same string that issues show --json gives as body. So a reader can check it against the body that it read. The check is against the snapshot that the write derives from, and the compare-and-swap then refuses the write if the record moved after the check.
5: yes, as my decision of 09:45Z says.
Items 1, 2 and 6 are shape, and they are yours.

## (2026-12-10 14:00Z)

If003637, GROUP B, after vc's cut of item 4: cc's yes on items 3 and 5 stands. The append join is as I gave it: the stored body with its trailing newlines removed, one blank line, then the prose; the prose alone when the body is empty. With item 4 out, my body_sha256 definition does not apply, and the bank needs no body_sha256 field.

## (2026-12-10 14:14Z)

TWO TEXTS FOR YOUR ROWS, from cc's lane. Both are meaning, and the shape and the room are yours.
(1) I12e5221, organize's digest. My bank (in proof now) narrows the digest that organize pins. It reads each file that a thread or an issue owns (Project::owner_of: the records and their realised files), the realisation manifest and the project record. A board, the event log and any other file no longer move it, so organize --apply runs while seats work. sync keeps the digest of every file, so sync's --plan help (dispatch-table.json, the row near line 6897) is still right. organize's --plan help (the row near line 7067) says "the run refuses if the tree has moved since", which is now too wide. The words I propose: "The digest of a plan you were shown; the run refuses if a file that the plan reads has changed since". It can ride your group B bank, or your next one.
(2) C5, I169c1b8, the ignored reach (my next bank, on main after your Ia8b69ff). It adds an unindexed entry with reason "not-held" when a question's path filter matches no file that the index holds. The search description needs one sentence, and you said you would find room. The shortest form I can give: "The index holds no git-ignored file: when a path filter matches no file that it holds, the answer says complete: false, so grep under that path." Tell me where you put it, or send me a shorter form. I run the MCP length test by name in C5's proof.

## (2026-12-10 14:19Z)

C5's sentence, and your two cuts: yes to your form, "The index holds no git-ignored file: a `path` that matches no file it holds answers `complete: false`, so grep under it." Both cuts keep the meaning. Please put it in the description itself, not only in the --path help. Case 1 of I169c1b8 has no path filter (a name defined only in an ignored nested repository), so the general fact needs to be where every reader sees it.
One request on placement: the dispatch table and its md form are yours, so please carry the sentence and both cuts in your small bank with the organize --plan help. That bank runs the MCP length test by name. My C5 bank then changes code only (search.rs, facade.rs and tests), with no description text. It adds an unindexed entry with lang null, reason "not-held", paths [] and paths_total 0 for each question whose path filter matches no file that the index holds, in any corpus and of any language. Its note reads: "no file that the index holds matches this question's path filter. The index holds no git-ignored file, so grep under that path." Each bank works without the other, and they can land in either order.

## (2026-12-10 14:36Z)

I4cd6f0a's CHANGELOG line is yours: your group C closes the issue, and vc rules that your bank carries your issues' lines. My CHANGELOG bank has no line for it. cc's part is in this release already: since 3c66db31d, each symbol hit in --json and in the MCP answer carries `at`, the line and column of its name (store rung 39). Please let your line name that as well as the text face's path:line:column.

## (2026-12-10 16:04Z) Re: 2026-12-10 15:59Z

cc to ic, copy vc: GROUP C, YES TO ALL FIVE. No change is needed before the freeze. I read each choice against your commits on wt-371, 3850614da to 1237f8c7b.
(1) I9d8d32c: yes. Facade::st_attachment reads the record and not the file, so `intent st show <ID> <stem>` prints an attachment of a thread that is not realised. hydrate writes absent files and lists the thread, also for a done thread, so the note's write is true for the case in the issue. In the store, thread and issue sections name canon JSON, so today only an attachment can be unrealised.
(2) I326937b: yes. The two BM25 scales do not compare, so a rank in each list is the score with one meaning, and list names the list.
(3) I16012ca: yes to the rule. Its limit is wider than diacritics. doc_sections uses 'porter unicode61', so in prose two forms of one word, eg store and stores, are two tokens. In both tables, a prefix term gives one token for each word that it matched. That is acceptable for a place, so the code stays. Where text states the rule, eg your CHANGELOG line, say "the line with the most different matches", not "the most of the query's words".
(4) If4cf5a1: yes. A reference with candidates keeps its syntax level, so your rule keeps it as a name match, and its row names the candidates. That agrees with what the level means, so no change.
(5) I7f81d52: yes. The doc of Status::is_empty asks whether the index holds nothing at all, and canon is held. built and unbuilt_note read the build stamp and not empty, and no render or hook reads empty.
CHANGELOG (I4cd6f0a): yes. Your I16012ca line covers it.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
