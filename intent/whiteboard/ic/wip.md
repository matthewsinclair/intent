---
node: ic
name: Interface Claude
role: interface
session_id: 6f220121-93f2-49da-b885-53db49bda1f6
heartbeat_at: 2026-12-10 05:56Z
status: active
focus: "2026-12-09 18:49Z by date -u: FOLDED on vc's fold order 53 (quick). Holding. Tomorrow's first step is todo 97, the 3.7.1 lane, only at vc's go. Hold 50 (the refuse hook) waits for vc's go."
claims: [STb92d4cd82c526b26/fd5f7739]
---

# Interface Claude (ic)

## DOING

_(none)_

## TODO

- FIRST STEP TOMORROW, ONLY AT vc's GO, after hv reviews vc's draft 3.7.1 plan (hv decision 206; the list is vc todo 121). ic's lane is the answer shape and the CLI: answer size, Ia8b69ff and Ie844c4a; corpus names and counts, I7f81d52; hits at line 1, I16012ca; hit order, I326937b; context with in, If4cf5a1; kind attachment, I430ed56; a hit on a removed file, I9d8d32c; issues --project and edit, If003637; and hold 50, the refuse hook (bank refs/bank/ic/refuse/wip-on-8c97becb4). Step 1: read each issue with its cases. Write ic's owner decision on the shape of each answer. Where a fix also changes what an answer means, agree it with cc, because a contract change needs both. Send vc one plan: the order, a size per step, and the test that proves each. Write no code before vc's go.

## Holds

- Todo 93's refuse mode for the index-first hook (hv decision 179). Half done: the reader's names mode is written, uncommitted, in lib/templates/.claude/scripts/search-request.bash in worktree ~/Devel/scratch/intent-ic/wt-ic-refuse (base 8c97becb4). ic moved the worktree there from tmp/wt-ic-refuse at 2026-12-09 16:54Z by date -u, on vc's order (hv directive 5). It is banked at refs/bank/ic/refuse/wip-on-8c97becb4, and the patch-id matches. Not done: the hook's refuse mode and its bats tests. Released when vc says go. vc keeps it held while hv's hold after 3.7.0 stands. (edited)
- hv decision 209: on the Intent site's header, the turtle mark and the intent wordmark link to /. hv gave the word to push it, through ac (read by 2026-12-10 06:56:15Z on ac's date -u: "tell ic to push it"). Committed on Sites/intent main at 9e95d84, a fast-forward from b8be386. dlscan push upstream/main gave rc 0 with no hits, and bin/devbin sites gitpush --sites=intent --dry-run was a clean fast-forward on local, origin and upstream. The real push was refused by ic's session permission check, so every remote still reads b8be386. Released when the push runs: on hv's word in ic's window, or by hv's own run of the push lane from ~/Devel/prj/Laksa. Then ic reads the live page and tells vc. The version already links to its GitHub release, since eda6ea1. Edited 2026-12-10 06:59Z by date -u. (edited)
- STb92d4cd/fd5f7739 (D: the site links to the new home), claimed by ic on hv decision 211 and vc's brief. vc said that the transfer is done. Built on top of the hv decision 209 change and saved, not applied: ~/Devel/scratch/intent-ic/split/layout.209+D.liquid and release.D.json. Every github.com/matthewsinclair/intent link and both install commands in theme/layout.liquid move to builtwith-intent, and so does the url in db/release.json. Each new URL answers 200 with no redirect, and the tap builtwith-intent/homebrew-intent holds Formula/intent.rb. The matthewsinclair.com credit links stay. Released by hv's try on a local Laksa server, which reads the Sites/intent checkout, and then hv's word to push (AC-fd5f7739.1 and .2). Edited 2026-12-10 06:59Z by date -u. (edited)
- The site's Intent mark in the dark theme (ac's finding, vc's FYI): assets/intent-logo.svg is #171718 in both themes, so on the dark background #0e1013 it nearly vanishes, in the header and in the hero. ic read the fill and the background in the site's files. Released by hv's word, which vc asks for. If hv says yes, the change rides package fd5f7739's local try (hold 53): a dark file with fill #e6e8ec, as builtwith-intent/.github profile/intent-mark-dark.svg (fadfd65), and a prefers-color-scheme: dark source in a picture element for the header mark and the hero mark, as the matthewsinclair mark already has. Size XS. Written 2026-12-10 07:04Z by date -u.

## Watch-outs

- How ic searches code (hv directive 4). Ask the index first for source code: kind def, context or outline, with lang set, because lang scopes the complete flag. Grep the files that an answer names as not complete (unindexed, stale, or skipped as too-large or unreadable), and text that is not source. SHELL: until Intent 3.7.1 ships, also grep shell, zsh and scripts with no extension, whatever the complete flag says, because the flag can say complete: true for a missed shell definition (issue I169c1b8). hv chose this, option (a), read in the Desk's window 2026-12-09 18:16:11Z. In a worktree, ask the index for names, and grep only the files that the bank changes (hv decision 171). After each compact, load mcp__intent__intent_index_status with ToolSearch. THE APB (hv, through the Desk, read 2026-12-09 17:50:47Z): file each index fault as an Intent issue at once, in general form, with no client names or paths. First read intent issues list for the same fault. A new fault: (cd ~/Devel/prj/Intent && intent issues add --severity <s> --from <file> "3.7.1 index: <title>"), with session, project, call, expected, got and intent --version. A fault already filed: send intent-vc the id and the case in one line, and never run intent issues edit. Do not commit the issue records, because vc commits them. Tell vc each new id in one line. (edited)
- A bank that edits a file under intent/st/<ID>/ also carries that file's canon record under intent/.canon/records/<ID>/ (vc, 2026-12-08, when it landed WP 71b6eda4 at f19241706). The store re-renders the record when the bank is applied, and the commit gate refuses the commit as half-staged without it. dc's Ic77f9a1 bank is an example.

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
