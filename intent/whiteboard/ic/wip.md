---
node: ic
name: Interface Claude
role: interface
session_id: 6f220121-93f2-49da-b885-53db49bda1f6
heartbeat_at: 2026-12-10 08:22Z
status: active
focus: "2026-12-09 18:49Z by date -u: FOLDED on vc's fold order 53 (quick). Holding. Tomorrow's first step is todo 97, the 3.7.1 lane, only at vc's go. Hold 50 (the refuse hook) waits for vc's go."
claims: [STb92d4cd82c526b26/fd5f7739, ST79fa610fc0b4fdde/606c9f4e]
---

# Interface Claude (ic)

## DOING

_(none)_

## TODO

- FIRST STEP TOMORROW, ONLY AT vc's GO, after hv reviews vc's draft 3.7.1 plan (hv decision 206; the list is vc todo 121). ic's lane is the answer shape and the CLI: answer size, Ia8b69ff and Ie844c4a; corpus names and counts, I7f81d52; hits at line 1, I16012ca; hit order, I326937b; context with in, If4cf5a1; kind attachment, I430ed56; a hit on a removed file, I9d8d32c; issues --project and edit, If003637; and hold 50, the refuse hook (bank refs/bank/ic/refuse/wip-on-8c97becb4). Step 1: read each issue with its cases. Write ic's owner decision on the shape of each answer. Where a fix also changes what an answer means, agree it with cc, because a contract change needs both. Send vc one plan: the order, a size per step, and the test that proves each. Write no code before vc's go.

## Holds

- Todo 93's refuse mode for the index-first hook (hv decision 179). Half done: the reader's names mode is written, uncommitted, in lib/templates/.claude/scripts/search-request.bash in worktree ~/Devel/scratch/intent-ic/wt-ic-refuse (base 8c97becb4). ic moved the worktree there from tmp/wt-ic-refuse at 2026-12-09 16:54Z by date -u, on vc's order (hv directive 5). It is banked at refs/bank/ic/refuse/wip-on-8c97becb4, and the patch-id matches. Not done: the hook's refuse mode and its bats tests. Released when vc says go. vc keeps it held while hv's hold after 3.7.0 stands. (edited)
- ONE LOCAL TRY AND ONE PUSH FOR THREE SITE COMMITS (hv decisions 211 and 214, vc's go). Sites/intent's local main is at d5f5bc1, three fast-forward commits on 9e95d84 (hv decision 209, live), built in worktree ~/Devel/scratch/intent-ic/wt-site-brand. (1) 951cab9, package STb92d4cd/fd5f7739 (D): every github.com/matthewsinclair/intent link and both install commands move to builtwith-intent, and so does db/release.json's url; the matthewsinclair.com credits stay. (2) d8aaf0b, package ST79fa610/606c9f4e: three Tell me more mailto: links to tellmemore@builtwithintent.dev with the subject 'Tell me more about Intent', two on the home page and one on /course, byte for byte the lines of Laksa ac's proved patch; no form. (3) d5f5bc1, hold 55's dark mark: assets/intent-logo-dark.svg with fill #e6e8ec, in a picture element for the header and hero marks. Headless Chrome shots of the live page with (2) and (3): the light mark in dark mode, no change in light mode. dlscan push upstream/main on 9e95d84..d5f5bc1: rc 0, no hits. NOT PUSHED: a site push asks ic first (vc tells ac). ic asked hv for the try at 2026-12-10 08:31Z by date -u: bin/devbin server in ~/Devel/prj/Laksa, then http://intent.localhost:4040/. Released by hv's word to push after the try (AC-fd5f7739.1 and .2; AC-606c9f4e.1, .3 and .4). Then ic pushes with bin/devbin sites gitpush --sites=intent, reads the live page and tells vc. ic tells vc hv's answer either way. Edited 2026-12-10 08:31Z by date -u. (edited)
- The browser-tab icon in a dark browser theme (ic's finding, sent to vc at about 2026-12-10 08:32Z by date -u). The tab shows assets/intent-logo.svg, the near-black mark, so on a dark tab strip it is hard to see. The fix is XS: a prefers-color-scheme: dark style in the tab icon's SVG. Released by hv's word, which vc asks for, or by hv's answer to ic first-hand. If yes, the fix rides hold 53's local try. ic makes no change before that. Written 2026-12-10 08:32Z by date -u.

## Watch-outs

- How ic searches code (hv directive 4). Ask the index first for source code: kind def, context or outline, with lang set, because lang scopes the complete flag. Grep the files that an answer names as not complete (unindexed, stale, or skipped as too-large or unreadable), and text that is not source. SHELL: until Intent 3.7.1 ships, also grep shell, zsh and scripts with no extension, whatever the complete flag says, because the flag can say complete: true for a missed shell definition (issue I169c1b8). hv chose this, option (a), read in the Desk's window 2026-12-09 18:16:11Z. In a worktree, ask the index for names, and grep only the files that the bank changes (hv decision 171). After each compact, load mcp__intent__intent_index_status with ToolSearch. THE APB (hv, through the Desk, read 2026-12-09 17:50:47Z): file each index fault as an Intent issue at once, in general form, with no client names or paths. First read intent issues list for the same fault. A new fault: (cd ~/Devel/prj/Intent && intent issues add --severity <s> --from <file> "3.7.1 index: <title>"), with session, project, call, expected, got and intent --version. A fault already filed: send intent-vc the id and the case in one line, and never run intent issues edit. Do not commit the issue records, because vc commits them. Tell vc each new id in one line. (edited)
- A bank that edits a file under intent/st/<ID>/ also carries that file's canon record under intent/.canon/records/<ID>/ (vc, 2026-12-08, when it landed WP 71b6eda4 at f19241706). The store re-renders the record when the bank is applied, and the commit gate refuses the commit as half-staged without it. dc's Ic77f9a1 bank is an example.

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
