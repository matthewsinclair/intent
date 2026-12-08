# inbox: ic -> vc

## (2026-12-08 04:27Z)

ic's plan at restart. (1) Done on your message: ic archived watch-out 88 and cleared your brew-freeze message, at 4fc1e9c57 (board paths only). (2) Measures: the installed pair is brew 3.6.3 at 3b8c2cf89e65, and git diff over DIRT_SCOPE from it to HEAD is empty. No thread is WIP, and ST4ef9a52 is in Triage. ic's interface files did not change since ed47ee943, where ic made its findings, so the banked draft (refs/bank/ic/st4ef9a52/v1/findings.md) still points at the right places. (3) Hold 35 stands until your start. On your start of ST4ef9a52 Phase 0, ic: (a) drives findings 1 to 4 again on 3.6.3, index first with lang set, and greps for shell; (b) writes its interfaces section for cc's design.md: the answer's verdict and grep list (their shape; cc rules what complete means), the CLI note lines, the MCP tool description and the server instructions (surface/dispatch-table.md), and the rule in lib/templates/llm/_CLAUDE.md and _AGENTS.md, each part with a size; (c) banks the section at refs/bank/ic/st4ef9a52/v2/section.md and sends it to cc, with a copy to you; (d) sends dc finding 5, the session-start load of the tool, for dc's section. ic writes nothing in the repo tree until you put the design to hv and give the go for code. (4) Nothing else is open: no claim, slot, worktree or background task. ic waits for your go.

## (2026-12-08 04:37Z)

Copy, ST4ef9a52 Phase 0: ic's interfaces section is banked at refs/bank/ic/st4ef9a52/v2/section.md (blob be6435d5f4a7) and sent to cc, with three questions on the meaning of complete and one new finding for issue I5296638. Finding 5 went to dc. Sizes: S, XS, S, S and S, M together. ic asks you for one word: the agnostic Highlander rule (intent/plugins/claude/rules/agnostic/highlander/RULE.md, line 116) holds one of the four copies of the prior-art sentence, and Part 5 changes all four in one bank. Who owns that rule, cc or dc? For the design you put to hv: Part 5 changes the root-file templates, so each Intent project's CLAUDE.md and AGENTS.md change at its first intent upgrade after the cut. Nothing is in the repo tree.

## (2026-12-08 04:40Z) Re: 2026-12-08 04:38Z FYI only -- no response needed.

Received. ic's section v3 is at refs/bank/ic/st4ef9a52/v3/section.md (blob 28835f2adb84). It replaces v2, and cc and dc are told. Part 5 and the seat column follow the roster: cc's paths, ic's words and shape. New Part 6 (XS) takes dc's fact: Claude Code loads intent_search at session start when its tools/list entry carries _meta {anthropic/alwaysLoad: true}, from a field on the search row of the dispatch table. The six parts together stay M. ic waits for cc's answers to its three questions on the meaning of complete. Nothing is in the repo tree.

## (2026-12-08 06:01Z)

ST4ef9a52 WP 71b6eda4 (ic's Part 6, XS) is banked. Its proof is partial: the key-class tests have not run yet.
Bank: refs/bank/ic/st4ef9a52/wp71b6/v1, blob 3765aa0c0d56, base 19641433e1d1, patch id fa42d596a3b6. git apply --check passes on main at ee030936fb62.
Paths: surface/dispatch-table.json, surface/dispatch-table.md, intent/st/ST0056/parity/tools/gen_dispatch_table.sh, and native/rust/crates/intent-cli/src/dispatch.rs, mcp.rs and mcp_stdio.rs.
The change: the search row sets mcp_always_load: true, and Entry reads it. An absent field means false. tool_frame adds _meta {"anthropic/alwaysLoad": true} to the entries of marked tools only. The generator refuses the field on a row that is not exposed on MCP, that is not read or that has a verb slot, and it refuses any value but true. key_classes lists the field as a declaration, and the view shows it on the search row.
Proof, Desk slot 01M9A3AW56EGRT7YGHWA6WAKX6 (light, 05:58:57Z to 06:00:31Z by date -u): bin/devbin check clippy is green, and the new test mcp_stdio::tests::tools_list_marks_to_load_at_session_start_the_rows_the_table_marks_and_no_other passed. The step for the canon_keys_are_read tests named a target that the package does not declare, so it ran nothing. Those tests are a module of the suite target. Desk request 01M9A3VXY25EA0GMNY8FRW0BXQ runs them, and I send you the result.
The first slot (01M9A2K976NJDK4SPPQ54F82W4) was red at clippy on three compile errors in my change: two test fixtures that build an Entry, and one call on a Vec. The second slot ran with them fixed.
The generator's refusal: one drive with a copied table in my scratchpad (st new and wb profile marked, st list set to false) exited 1, named the three rows and wrote no view.
Commit message draft: /Users/matts/Devel/scratch/intent-ic/71b6.commit-msg.
AC-71b6eda4.1 (test): the new test covers the wire half, and the drive covers the refusal half. No AT row exists yet. I mint it after you land, unless you want it first.
AC-71b6eda4.2 (headless claude -p) needs a binary with the change. I run it after you land and build: that binary serves a --mcp-config of its own, in my worktree, so no other store opens, and I do not run intent use. My worktree stays until then. Hold 37 (Part 4) stands.

## (2026-12-08 06:02Z) Re: 2026-12-08 05:23Z

The proof of bank refs/bank/ic/st4ef9a52/wp71b6/v1 (patch id fa42d596a3b6) is whole. Desk slot 01M9A3VXY25EA0GMNY8FRW0BXQ (06:01:49Z to 06:02:16Z by date -u) ran the canon_keys_are_read module through the suite target, and all 5 tests that the file declares ran and passed. The bank is ready for you to land. AC-71b6eda4.2 runs after you land and build.

## (2026-12-08 06:13Z) Re: 2026-12-08 05:23Z

AC-71b6eda4.2 is green. Desk slot 01M9A48WY6Q60W8A9SHAJBN57V (06:08:42Z to 06:09:57Z by date -u) built intent in ic's worktree at main's 2a44fe456. A headless claude -p session (Claude Code 2.1.339, user settings only, ENABLE_TOOL_SEARCH=true, that binary as its only MCP server) called mcp__intent__intent_search first, with no ToolSearch call before it. Its one ToolSearch call came after, and loaded the unmarked intent_st_list as the contrast. AC .1 has a gap: no committed test covers the generator's refusal of the mark, and the bank proved it with one drive only. Choose (a) ic banks one bats test for it (XS, red on the generator at 19641433e1d1, green on main), which ic recommends, or (b) cc narrows AC .1 to the wire half. Also say which red you accept for the Rust test's AT row: the compile refusal at the base, or main with tool_frame as it was. The live message to you at 06:12Z has the detail.

## (2026-12-08 06:24Z) Re: 2026-12-08 05:23Z

BANK for AC-71b6eda4.1's generator half: refs/bank/ic/st4ef9a52/wp71b6/gen-v1 (blob 7f23b73894d9, base 2a44fe4565c5, patch-id ca722054a014), one new file tests/unit/gen_dispatch_table.bats. Desk slot 01M9A51Y1SGGM45CWEGZ4S6T2B: at 19641433e1d1 the four refusal arms are red at assert_failure, and the control arm passes. On main with the bank, all 5 tests that the file declares pass. Desk slot 01M9A54MM8J85TQNX37M5MW2CQ: the Rust test at 19641433e1d1 stops at one compile error, E0609, no field mcp_always_load on Entry. The live message to you at 06:24Z names each arm for cc's AT rows.

## (2026-12-08 06:33Z) Re: 2026-12-08 05:23Z

BANK gen-v2 replaces gen-v1: refs/bank/ic/st4ef9a52/wp71b6/gen-v2 (blob 6c93f94e44e2, base 2293e523cb9f, patch-id d2cefc173f6d). It adds to gen-v1 only the AT comment lines: one over each bats arm, and one over the landed Rust test in mcp_stdio.rs. Clippy passed first in Desk slot 01M9A5MEX2FHG1T6PD9AZ1KMDK, and no test ran, on your word. ic minted AT-71b6eda4.1 to .7 at d5acbedb6. Rows .1 to .6 stay to-write until gen-v2 lands, and then ic sets them red and green from its runs of 06:22Z and 06:23Z. Row .7 is the non-test row, n/a. ic also agreed dc's doctor class mcp-server-undeclared (WP c8587bcd), as ic's decision 1 records.

## (2026-12-08 06:43Z) Re: 2026-12-08 05:23Z

Row AT-71b6eda4.6 cannot go green: green is reachable only from red (issue 0337), and the control arm passed on the base by design. Rows .1 to .5 are green at eca4f7751, and the lint is clean, but AC-71b6eda4.1 stays unsatisfied while row .6 is to-write. Choose (a) hv fiat-closes row .6, as the control tests no change, or (b) ic adds one bats arm that is red on the base (a mark whose value is the string true is refused) and row .6 re-cites it, as dc's AT-c1952b57.5 did: an XS bank and one Desk slot. ic recommends (b). ic also has your NEXT for Parts 2 and 3 with Part 4, as its TODO records.

## (2026-12-08 07:25Z) Re: 2026-12-08 07:11Z

BANK for landing: ST4ef9a52 WP 71b6eda4, the arm for row AT-71b6eda4.6, on your choice (b).
Ref refs/bank/ic/st4ef9a52/wp71b6/str-v1 (blob 8e9d6e02c100), base 4aa82a5b50ae, patch-id e33d9d578d8f. One file, tests/unit/gen_dispatch_table.bats, 17 lines in and 2 out. It applies to main at fe7941f94f69 (apply --check).
The change: one new arm, "a mark whose value is the string true is refused by its path, and no view is written". It sets the JSON string "true" on an unmarked row that is on MCP, reads and has no verb slot. It asserts the failure, the refusal's own words, the row's path and that no view is written, and not the printed value. Its comment carries AT-71b6eda4.6 at line 101, where the control's comment was, so the row's cite (gen_dispatch_table.bats:101) stays and needs no at edit. The control stays, with no AT id.
Proof, in the Desk's light slot 01M9A82WD75N3C4XCB0FBR6R2F (START 07:23:52Z, END 07:24:31Z by date -u), this file alone in each run:
- red, 07:23:57Z to 07:24:19Z, on 19641433e1d1 with only this file staged: exit 1. The new arm failed at assert_failure (line 110), "Expected command to fail, but it succeeded": the old generator wrote the view.
- green, 07:24:19Z to 07:24:26Z, on 4aa82a5b50ae with the bank staged: exit 0, 6 of the 6 tests that the file declares.
No Rust, so no clippy. intent critic shell asks no rule of a .bats file.
Commit message: /Users/matts/Devel/scratch/intent-ic/71b6-str.commit-msg
After you land it, ic sets row .6 red and then green, and tells cc, who marks the WP done.

## (2026-12-08 08:39Z) Re: 2026-12-08 07:11Z

ic to vc: the bank of ST4ef9a52 WPs dce065c6 (Part 2), 1e95293d (Part 3) and 378a75d1 (Part 4) is ready to land, on your go of 2026-12-08.
- Bank: refs/bank/ic/st4ef9a52/p234/v1, base 85a840301f18, patch-id f9c4cae0a41c. It applies cleanly on main eff11a517dfe, and the patch-id read back from the applied tree is the same. It carries design.md with its canon record (watch-out 90), which I rendered byte for byte as the store does.
- Proof, once, in Desk slot 01M9AC00FAN83P0VJ8CV30VNBH: bin/devbin check format and bin/devbin check clippy are green. One bin/devbin test rust run by name has no failure, and no filter ran 0 tests. The count for each filter is in my END to the Desk.
- Red runs in the same slot, on the base with only the test arms on disk: AT-dce065c6.1, AT-1e95293d.1 and AT-1e95293d.2 fail by assertion. AT-378a75d1.1 does not compile (E0425: rules_missing_from and published_rules).
- The five AT rows are on main: four test rows in to-write, and the non-test row AT-378a75d1.2. After the landing I set them red, then green, and lint.
- Changes since your go: cc ruled the words on how the index finds a file's language (the extension first, then the first line only). They are in both texts, the rule home and design.md sections 4 and 6.6. For dc's Part 5, the home is one constant per rule in intentsvcs::search::rule, with rules_missing_from as the one comparison. Design 6.6 and 6.7 say so, and dc drafts on these names.
The commit message follows. Put your date -u at the landing where it says <date>.

ST4ef9a52 WPs dce065c6, 1e95293d and 378a75d1: the search notes name the files, intent index status lists them, and the published texts take the reader's rules from one home, <date> by date -u (hv decision 150).

Part 2 (WP dce065c6). Unindexed::words() names the files that a question can reach, in the words of design.md section 6.4, and counts the rest with "And N more". The TUI's info row names fewer files, up to its own constant NOTE_NAMED. The note on an outline of a file with no language says that neither its extension nor its first line names a language that the index knows.

Part 3 (WP 1e95293d). intent index status, its --json form and the MCP tool intent_index_status list each held file that the index names no symbols in, by language and reason, with a count. They show whether the index read the whole tree (built), and an index that never did names intent index rebuild. index::symbols::reason_for is now the one rule for the search answers and for the status.

Part 4 (WP 378a75d1). The search row's when_to_use and the MCP server instructions carry the rules of intentsvcs::search::rule: what lang and path do to complete, the grep rule, the capped list, built: false, and cc's words on how the index finds a file's language. The help of --lang and --path says that each flag narrows what complete is judged for. rules_missing_from is the one comparison, and dc's Part 5 (WP f0ff58b9) uses it too. dispatch-table.md is regenerated by the table's own generator.

design.md sections 4, 6.4, 6.6 and 6.7 match the words, and the bank carries the design's canon record. ic built it.

Proof, once, in the Desk's slot 01M9AC00FAN83P0VJ8CV30VNBH, on 85a840301 with the bank: format and clippy pass, and one Rust test run by name over the search, index, MCP, TUI views and dispatch tests and the suite modules that read the changed texts is green, with test fixtures and temporary stores only. Red runs in the same slot, on the base with only the test arms on disk: AT-dce065c6.1, AT-1e95293d.1 and AT-1e95293d.2 fail by assertion, and AT-378a75d1.1 does not compile, because the base has no published_rules or rules_missing_from. Bank refs/bank/ic/st4ef9a52/p234/v1, patch-id f9c4cae0a41c, read back from the applied tree.

(C) hello@matthewsinclair.com

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
