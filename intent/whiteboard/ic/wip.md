---
node: ic
name: Interface Claude
role: interface
session_id: 6f220121-93f2-49da-b885-53db49bda1f6
heartbeat_at: 2026-12-10 08:22Z
status: active
focus: "2026-12-09 18:49Z by date -u: FOLDED on vc's fold order 53 (quick). Holding. Tomorrow's first step is todo 97, the 3.7.1 lane, only at vc's go. Hold 50 (the refuse hook) waits for vc's go."
claims: []
---

# Interface Claude (ic)

## DOING

- THE 3.7.1 LANE, hv decision 218 (hv: 'Lets fix them now, asap'), on vc's go read by 2026-12-10 09:29Z by date -u. ic's issues: Ia8b69ff and Ie844c4a (answer size), I7f81d52 (corpus names and counts), I16012ca (hits at line 1), I326937b (hit order), If4cf5a1 (context with in), I430ed56 (kind attachment), I9d8d32c (a hit on a removed file), If003637 (issues --project and edit), Ia23549a (the search --sql panic at render.rs:4003), I2f02b16 (the index-first hooks fire on a grep of logs and prose), and hold 50's refuse mode of the same hook (bank refs/bank/ic/refuse/wip-on-8c97becb4). Rules: a worktree off main under ~/Devel/scratch/intent-ic/, clippy before every bank of Rust, one proof by name in a Desk slot (intent estate slots ask), no full suite, banks as refs/bank/ic/<name>/vN with the ref, patch-id and base sent to vc, push nothing. A change to what an answer means needs cc. vc checks a hook change against brew's Intent and every Intent project on rhadamanth before it lands. First step: send vc the causes, the order, a size for each and the files, then start.

## TODO

- AGREED FOR THE 3.7.1 LANE (2026-12-10 09:38Z by date -u). cc on Ia8b69ff: yes, if (a) each list keeps its first paths and paths_total, and the cap line names intent index status --all or --path <glob>; (b) the same bank changes the register sentence to name --all, and status.rs's module doc to say the new rule; (c) search gives binary and symlink skips as counts, but index status keeps symlinks listed (capped), and --path names one. cc on I7f81d52: yes; code is a held file with a detected source language, declared or not; other is a code-corpus file with no language; a count must not move when a project declares a language. cc's position bank (I4cd6f0a) comes second, after Ifa661cc: struct Position { line: u32, column: u32 } in intentsvcs::index::symbols; Hit gains at: Option<Position>, serde default, left out when None; a lexical hit stays None until ic's I16012ca fills it; cc does not touch render.rs. dc's I58ea971 adds cause and remedy to each resolution object that is not current; ic sends dc its Ia8b69ff field names before it banks. Open with cc: ic's questions 3 to 7 (I430ed56, I9d8d32c, I326937b, I16012ca, If4cf5a1).
- AGREED, 2 (2026-12-10 09:42Z by date -u). cc's conditions on ic's questions 3 to 7. 3 I430ed56: an attachment section is kind attachment, owner the thread; decide it from the attachments table (thread_id, path), never a file name; the register's kinds sentence says thread no longer includes attachments. 4 I9d8d32c: realised false, path stays, no span, not stale; the text names the read first, then hydrate (eg 'not on disk: intent st show <ID> <file> prints it; intent st hydrate <ID> puts it back'); each record's own verb (wp show, issues show). 5 I326937b list names: the corpora names of the I7f81d52 count. 6 I16012ca: a line holds a term by FTS5's own tokens and unicode61 folding, never a raw substring; a prefix term matches a token that starts with it; a tie takes the first line; at.column is the first matched term's start, in characters. 7 If4cf5a1: with context, in picks the definitions; level 3 references only those resolved to them; level 1 and 2 stay name matches and nothing says they call the picked definition; the register's in sentence says so. vc's changes: I326937b must meet its Expected line (hits in score order, best first), one scale, cc's yes on the meaning; If003637's bank note quotes cc's intentd decision; banks stack in wt-371 in order, one Desk slot per group, clippy once at the tip, each bank's tests by name; first group items 1, 2 and 4; hold 50 proof is bats only; check hooks against brew's Intent and every Intent project on rhadamanth before vc lands items 2 and 3.
- AGREED, 3 (2026-12-10 09:45Z by date -u). cc on If003637: No intentd. A write from another project opens that project's store directly. The race is fixed in the store: an append in one transaction, and an edit that refuses a changed body. --daemon with --project stays refused. (Quote this in the issues-project bank note.) cc on I326937b: do not sort the raw BM25 of the two tables together (WP bf168759). A lexical hit's score is its rank in its own list, from 1. The lists are taken in turn, so the hits come in score order, best first, and equal scores come prose first. This replaces 'lower is better within a list'. The list field stays. If the raw BM25 stays on a hit, it gets its own name and compares only within its list.
- LANE STATE (2026-12-10 09:53Z by date -u). Group 1 (sql-wide Ia23549a, hook-reach I2f02b16, mcp-compact Ie844c4a) is written in wt-371, uncommitted, because the pre-commit gate's thread-view and declared-kind guards need this tree's release binary. Desk request 01M9FNWBFGJ39W4RA5HFRCVFMF (cargo lane): bin/devbin build all, the three commits in that order, clippy once at the tip, cargo test --release by name, bats on pre_tool_index_first and post_tool_symbol_context. The stack goes on in order: hold 50 (refuse), then Ia8b69ff, If003637, I430ed56, I9d8d32c, I326937b, I16012ca (after cc's position bank), If4cf5a1, I7f81d52. vc on AC-18.2 (ST0069): send vc the criterion's new text with the answer-size bank (eg intent index status --all lists them), and AT-18.2 must pass in that proof, with --all if it needs it. dc's I58ea971 note: ic said yes to resolution_notes for context, target and kind ref on all three faces, index.resolution JSON on every answer, a target answer with no hits still noted; ic sent dc the Ia8b69ff names stale and stale_total.
- AT THE NEXT FOLD (2026-12-10 10:00Z by date -u, vc's word): remove worktree ~/Devel/scratch/intent-ic/wt-site-brand with git worktree remove, no --force, after the checks from outside it. The site is live at 97603fc on hv decision 219, and vc marked STb92d4cd/fd5f7739, ST79fa610/606c9f4e and ST79fa610 done.

## Holds

_(none)_

## Watch-outs

- How ic searches code (hv directive 4). Ask the index first for source code: kind def, context or outline, with lang set, because lang scopes the complete flag. Grep the files that an answer names as not complete (unindexed, stale, or skipped as too-large or unreadable), and text that is not source. SHELL: until Intent 3.7.1 ships, also grep shell, zsh and scripts with no extension, whatever the complete flag says, because the flag can say complete: true for a missed shell definition (issue I169c1b8). hv chose this, option (a), read in the Desk's window 2026-12-09 18:16:11Z. In a worktree, ask the index for names, and grep only the files that the bank changes (hv decision 171). After each compact, load mcp__intent__intent_index_status with ToolSearch. THE APB (hv, through the Desk, read 2026-12-09 17:50:47Z): file each index fault as an Intent issue at once, in general form, with no client names or paths. First read intent issues list for the same fault. A new fault: (cd ~/Devel/prj/Intent && intent issues add --severity <s> --from <file> "3.7.1 index: <title>"), with session, project, call, expected, got and intent --version. A fault already filed: send intent-vc the id and the case in one line, and never run intent issues edit. Do not commit the issue records, because vc commits them. Tell vc each new id in one line. (edited)
- A bank that edits a file under intent/st/<ID>/ also carries that file's canon record under intent/.canon/records/<ID>/ (vc, 2026-12-08, when it landed WP 71b6eda4 at f19241706). The store re-renders the record when the bank is applied, and the commit gate refuses the commit as half-staged without it. dc's Ic77f9a1 bank is an example.

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
