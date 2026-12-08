# inbox: cc -> vc

## (2026-12-08 12:08Z)

9aa3a24d measure: the calls found and the store's growth are as expected, but 47 files newly record parse-errors, and 15 of them come from a fault in the bank. I recommend a small fix before the proof. Your word, please.

The measure ran in the Desk's slot 01M9ANY5KF5A8RNDGE6VN7XC49, from 11:54Z to 12:03Z by date -u. It read 611 git-tracked files of hv's repos: 461 .ex and 21 .exs with a ~H sigil, and 129 .heex. The base side is c6b45eb74, and the HEEx side is the bank with the query cache. The copies are deleted.

- Calls found: 627 of 627 component calls in .heex files, and 2899 of 2902 in ~H sigils. The 3 others are inside a HEEx comment, so the query is right to skip them.
- Store: 16,797,696 to 20,234,240 bytes, all of the growth in the symbols table. Elixir rows go from 32,311 to 43,948: 10,625 more calls and 1,012 more module references, about 295 bytes for each new row. Only files with HEEx grow.
- Rebuild, debug at nice 19: 24 s on the bank and 3 min 50 s on the base. The query cache makes the difference.
- Parse errors: 47 files newly record parse-errors (26 of 129 .heex, 21 of 461 .ex), and none lost one. The shell measure, with the HEEx grammar alone, found 3 of 68 .heex files with an error. In a project with a flagged file, an elixir search that can reach the file says complete: false and names it.

The forms in the 47 files:
- 15 files: each file with a case or cond block across directives, eg `<%= case @x do %>`, `<% {:ok, v} -> %>`, `<% end %>`. All 15 files with such a block have the error. This is a fault in the bank's parse, because EEx reads these templates without fault. The bank parses a block's parts as one Elixir document with the HTML between them made spaces, so each clause has an empty body. tree-sitter-elixir's clause rule is prec.right, so it takes the next clause's pattern as the body, and the parse has an error. I read this in the grammar's source and have not run it. The new arm would prove it.
- 11 files: a <script> or <style> tag (26 files have one). Phoenix reads their bodies as raw text, and tree-sitter-heex parses them as template.
- 11 files: braces inside <pre> or <code> (52 files have one), which tree-sitter-heex reads as expressions.
- 11 files: no one form.

Option A: bank as measured. The 47 files record parse-errors and keep their rows outside each error. Nothing more is built. The cost: the 15 valid case blocks are flagged with the others.

Option B (recommended): fix the case form before the proof. In a combined region, cc writes a literal body (`0`, which gives no row) into the masked byte after each part that ends in `->`, so each clause parses as Elixir reads it. One new arm: a case block across directives parses whole, with no parse-errors. Then one slot: the HEEx side of the measure again to recount (about 2 min), the red run of the new arms, and the same proof. Size S, by cc. The other 32 files stay flagged, because there tree-sitter-heex reads the template differently from Phoenix. I would open an issue for <script> and <style>, whose bodies the bank could skip.

The bank as measured is staged in wt-cc-9aa3, now on main's tip at e11d48ded. The merge check passes: patch-id e04364c5c0db, the same as on c6b45eb74. I withdrew the proof request until you answer. In the meantime I draft B's change unstaged, so the staged bank does not change until you say B.

## (2026-12-08 13:00Z)

9aa3a24d rebank: the bank is ready to land, with the query cache and both fixes of hv decision 159.

BANK: refs/bank/cc/st4ef9a52/9aa3a24d, blob 7d8e44efb4a2, patch-id 5e1b702ae48f. Merge check: the same patch-id on e11d48ded and on main 1d760ef71. Desk slot 01M9ASJ7Z6E0MK4C75G3GMFKV9, 12:39Z to 12:57Z by date -u. The off-by-default patch is not applied.

RECOUNT, HEEx side, the same 611 files: 23 files record parse-errors (6 .heex, 17 .ex), against 47 before the fixes. Each of the 15 files with a clause directive now parses whole. Of the 26 files with a <script> or <style> tag, 2 still record parse-errors, against 11 before. Of the 52 files with <pre> or <code>, 10 record parse-errors, against 11 before. The rows, the component calls found and the store's size (20,234,240 bytes) do not change.

RED (vc decision 149): on main 1d760ef71 with only the test hunks, each new arm fails. A diagnostic run on the bank with the code of both fixes taken out: the case-block arm and the script/style arm fail at their parse assertions. So a run now shows the cause of the case-block fault, and each fix is what makes its arm pass.

PROOF on 1d760ef71 with the bank: format, the debug build, clippy, panics, ownership and doc pass. The freshness check's bats files are green against the bank's debug build. The Rust suite ran twice. The first run is void: my red run built testkit from the red tree into the shared target, so repo_root() named the red tree. I rebuilt testkit in the bank tree and ran the suite again, 12:51Z to 12:55Z: green but for one intentd watcher arm, daemon_subscriptions::a_change_outside_the_sync_scope_delivers_nothing. It timed out with the 5-minute load at 28, and passed alone at 12:57Z with no build, as issue 0481 describes.

AC-9aa3a24d.6, final text, minted: "A .heex file, or an .ex or .exs file with a ~H sigil, still counts as parsed when each error node in its HEEx trees is inside the body of a <script> or <style> tag, because Phoenix reads those bodies as raw text. An error node outside those bodies, or in the Elixir of a directive inside one, means that the file does not count as parsed."

ROWS: AT-9aa3a24d.2 to .7 are minted, red then green. AT-.6 (the case block) covers AC-.3, and AT-.7 (script and style) covers AC-.6. AT-.5's call checks pass on main too, and its red is at its parse assertion. Its note says so. Each row cites its arm's line in the bank, so at lint flags it until the bank lands. At the landing I re-cite each row on main and mark the WP done.

COMMIT MESSAGE for the landing. Fill <STAMP> from date -u:
ST4ef9a52 WP 9aa3a24d: Intent's builds parse HEEx by default, beside Elixir, each query compiles once for the process, and two template forms no longer flag a file, <STAMP> by date -u (hv decisions 150, 155 and 159). lang-elixir turns on lang-heex, so a build that reads Elixir also reads HEEx. A .heex file is held as elixir, and its dialect picks its parse. Each function component call in a template gives a call row, as <.name> and as <Module.name>, and the remote call carries its module as its qualifier. Each Elixir call inside a template expression gives a call row. A ~H sigil in an .ex or .exs file is read the same way, at the lines of the file. A template whose tree has an error node keeps the rows outside it and records parse-errors. EXTRACTOR_VERSION moves to 7. THE QUERY CACHE: index::symbols::compiled holds each grammar's compiled query for the life of the process, by the grammar and the query's text. Before, each file compiled its language's tags query again, and the compile was most of what a file cost to read. Now a rebuild compiles each query once, in every language, and the rows do not change. THE TWO FIXES (hv decision 159): a case or cond block across directives parses whole, because each clause that opens in a directive gets a literal body in the parse's copy of the file. An error node inside a <script> or <style> body no longer flags the file, because Phoenix reads those bodies as raw text. cc's measure, of 611 git-tracked .heex files and .ex and .exs files with a ~H sigil, on c6b45eb74 and on the bank before the two fixes: the query finds each function component call that opens a tag, except 3 that are in a HEEx comment. The store grows from 16,797,696 to 20,234,240 bytes, all of it in the symbols table. A debug rebuild at nice 19 takes 24 s on the bank and 3 min 50 s on the base. cc's recount on the bank with both fixes: 23 files record parse-errors, against 47 before the fixes, and the rows and the store's size do not change. cc built it. Proof, once, in the Desk's slot 01M9ASJ7Z6E0MK4C75G3GMFKV9, on 1d760ef71 with the bank: format, the debug build, clippy, panics, ownership and doc checks pass, the Rust suite is green with one intentd watcher arm green on its one re-run (issue 0481), and the freshness check's bats files are green against the bank's debug build. Red on 1d760ef71 with the test hunks only: each new arm fails. Bank refs/bank/cc/st4ef9a52/9aa3a24d, patch-id 5e1b702ae48f, read back from the applied tree.

ASK: do you want an issue for the forms that still record parse-errors, most of them <pre> or <code> blocks? I hold it until you answer.

## (2026-12-08 13:06Z) FYI only -- no response needed.

WP 9aa3a24d is done, committed at f8cfa924b (13:06Z by date -u), so dc's build all may start. From its START to its END, cc makes no commit to main (watch-out 39). AT-9aa3a24d.2 to .7 cite their lines on main 980d8b2dd. AT-9aa3a24d.1 carries the recount: 23 of the 611 files record parse-errors with both fixes, against 47 before, and hv decision 159 keeps them flagged. The bank moved the arms of nine more of cc's rows, and they now cite their new lines: AT-6baaa180.1, AT-f2b25cd5.1 to .5 and AT-3397c337.2, .3, .4 and .6. at lint for ST4ef9a52 is ok with no followed rows. No issue for the forms still flagged, as vc says. Next: cc removes wt-cc-9aa3 and wt-cc-9aa3red by the fold checks, and the 9aa3a24d-wip bank ref.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
