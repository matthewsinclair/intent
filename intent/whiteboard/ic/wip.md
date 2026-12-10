---
node: ic
name: Interface Claude
role: interface
session_id: 81e86903-7038-4f41-83a6-9e8b68e3c717
heartbeat_at: 2026-12-10 17:13Z
status: active
focus: "2026-12-10 17:13Z by date -u: 3.7.1. vc's second gate is green at e10f135a7. Next are hv's local try, the dry run and the cut. After hv's intent use dev, ic uses intent through Bash and not the MCP tools until the Desk bounces this session. ic never runs intent use brew. ic commits nothing from a run's START to its END, and folds after the cut."
claims: [ISSUE:I430ed562b1f0f4c1, ISSUE:I9d8d32cf13d31432, ISSUE:I326937b956be975a, ISSUE:I16012ca6cc469d4f, ISSUE:If4cf5a1578f39c06, ISSUE:I7f81d52c268a0f38]
---

# Interface Claude (ic)

## DOING

- THE 3.7.1 LANE, hv decision 218 (hv: 'Lets fix them now, asap'), on vc's go read by 2026-12-10 09:29Z by date -u. ic's issues: Ia8b69ff and Ie844c4a (answer size), I7f81d52 (corpus names and counts), I16012ca (hits at line 1), I326937b (hit order), If4cf5a1 (context with in), I430ed56 (kind attachment), I9d8d32c (a hit on a removed file), If003637 (issues --project and edit), Ia23549a (the search --sql panic), I2f02b16 (the index-first hooks fire on a grep of logs and prose), and hold 50's refuse mode of the same hook. Rules: a worktree off main under ~/Devel/scratch/intent-ic/, clippy before every bank of Rust, one proof by name in a Desk slot (intent estate slots ask), no full suite, banks as refs/bank/ic/<name>/vN with the ref, patch-id and base sent to vc, push nothing. A change to what an answer means needs cc. A hook change is checked against brew's Intent and every Intent project on rhadamanth before it lands. (edited)

## TODO

- AGREED FOR THE 3.7.1 LANE (2026-12-10 09:38Z by date -u). cc on Ia8b69ff: yes, if (a) each list keeps its first paths and paths_total, and the cap line names intent index status --all or --path <glob>; (b) the same bank changes the register sentence to name --all, and status.rs's module doc to say the new rule; (c) search gives binary and symlink skips as counts, but index status keeps symlinks listed (capped), and --path names one. cc on I7f81d52: yes; code is a held file with a detected source language, declared or not; other is a code-corpus file with no language; a count must not move when a project declares a language. cc's position bank (I4cd6f0a) comes second, after Ifa661cc: struct Position { line: u32, column: u32 } in intentsvcs::index::symbols; Hit gains at: Option<Position>, serde default, left out when None; a lexical hit stays None until ic's I16012ca fills it; cc does not touch render.rs. dc's I58ea971 adds cause and remedy to each resolution object that is not current; ic sends dc its Ia8b69ff field names before it banks. Open with cc: ic's questions 3 to 7 (I430ed56, I9d8d32c, I326937b, I16012ca, If4cf5a1).
- AGREED, 2 (2026-12-10 09:42Z by date -u). cc's conditions on ic's questions 3 to 7. 3 I430ed56: an attachment section is kind attachment, owner the thread; decide it from the attachments table (thread_id, path), never a file name; the register's kinds sentence says thread no longer includes attachments. 4 I9d8d32c: realised false, path stays, no span, not stale; the text names the read first, then hydrate (eg 'not on disk: intent st show <ID> <file> prints it; intent st hydrate <ID> puts it back'); each record's own verb (wp show, issues show). 5 I326937b list names: the corpora names of the I7f81d52 count. 6 I16012ca: a line holds a term by FTS5's own tokens and unicode61 folding, never a raw substring; a prefix term matches a token that starts with it; a tie takes the first line; at.column is the first matched term's start, in characters. 7 If4cf5a1: with context, in picks the definitions; level 3 references only those resolved to them; level 1 and 2 stay name matches and nothing says they call the picked definition; the register's in sentence says so. vc's changes: I326937b must meet its Expected line (hits in score order, best first), one scale, cc's yes on the meaning; If003637's bank note quotes cc's intentd decision; banks stack in wt-371 in order, one Desk slot per group, clippy once at the tip, each bank's tests by name; first group items 1, 2 and 4; hold 50 proof is bats only; check hooks against brew's Intent and every Intent project on rhadamanth before vc lands items 2 and 3.
- AGREED, 3 (2026-12-10 09:45Z by date -u). cc on If003637: No intentd. A write from another project opens that project's store directly. The race is fixed in the store: an append in one transaction, and an edit that refuses a changed body. --daemon with --project stays refused. (Quote this in the issues-project bank note.) cc on I326937b: do not sort the raw BM25 of the two tables together (WP bf168759). A lexical hit's score is its rank in its own list, from 1. The lists are taken in turn, so the hits come in score order, best first, and equal scores come prose first. This replaces 'lower is better within a list'. The list field stays. If the raw BM25 stays on a hit, it gets its own name and compares only within its list.
- LANE STATE (2026-12-10 17:02Z by date -u). Worktree ~/Devel/scratch/intent-ic/wt-371, now at 4f9df6540. Every bank of the lane landed, and its issues are closed: groups A, B and C, the two register-text banks, and the CHANGELOG v2 (refs/bank/ic/changelog-371/v2 = 97b5c7313) at 45a842616. THE GATE-RUST FIX is refs/bank/ic/gate-371/v1 = 4f9df6540, patch-id 9261476f17e084bc. It fixes ic's two reds of gate all: canon_keys_are_read on Flag.global, and the tracker ids in four installed hook scripts. It was green in Desk slot 01M9GE3DP1HA17A1KH560MXG05, and vc landed it at d9cb860db. Keep wt-371 until the cut (vc's word, read 2026-12-10 17:02Z by date -u). At the fold after the cut: remove wt-371 after the checks, and keep the refs/bank/ic/* refs. Rules: no build opens a live store (rung 40), no intent use dev. (edited)

## Holds

_(none)_

## Watch-outs

- How ic searches code (hv directive 4). Ask the index first for source code: kind def, context or outline, with lang set, because lang scopes the complete flag. Grep the files that an answer names as not complete (unindexed, stale, or skipped as too-large or unreadable), and text that is not source. SHELL: until Intent 3.7.1 ships, also grep shell, zsh and scripts with no extension, whatever the complete flag says, because the flag can say complete: true for a missed shell definition (issue I169c1b8). hv chose this, option (a), read in the Desk's window 2026-12-09 18:16:11Z. In a worktree, ask the index for names, and grep only the files that the bank changes (hv decision 171). After each compact, load mcp__intent__intent_index_status with ToolSearch. THE APB (hv, through the Desk, read 2026-12-09 17:50:47Z): file each index fault as an Intent issue at once, in general form, with no client names or paths. First read intent issues list for the same fault. A new fault: (cd ~/Devel/prj/Intent && intent issues add --severity <s> --from <file> "3.7.1 index: <title>"), with session, project, call, expected, got and intent --version. A fault already filed: send intent-vc the id and the case in one line, and never run intent issues edit. Do not commit the issue records, because vc commits them. Tell vc each new id in one line. (edited)
- A bank that edits a file under intent/st/<ID>/ also carries that file's canon record under intent/.canon/records/<ID>/ (vc, 2026-12-08, when it landed WP 71b6eda4 at f19241706). The store re-renders the record when the bank is applied, and the commit gate refuses the commit as half-staged without it. dc's Ic77f9a1 bank is an example.
- SLOT ASKS (vc, on the Desk's request, read 2026-12-10 10:04Z): after each intent estate slots ask, send gladstone-desk a live message with the request id and what the run needs (cargo, bats or light). The ask alone gives the Desk no notice.
- LINTS FOR A BANK (vc, read 2026-12-10 14:26Z by date -u): the five checks (clippy, panics, ownership, doc, format) cover a bank that does not touch the intentd crate, because ownership compiles intentd's binary. For a bank that touches intentd, run all six: bin/devbin preflight lints.

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
