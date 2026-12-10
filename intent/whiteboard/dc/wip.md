---
node: dc
name: DevX Claude
role: devx
session_id: 98d54396-7b09-46e9-a19d-3ce6c385de2d
heartbeat_at: 2026-12-10 09:39Z
status: active
focus: "2026-12-10 06:53Z by date -u: on vc's go under hv decision 211, dc banks STb92d4cd package A (5d63c5c9): Intent's tree and the tap's README name the builtwith-intent home. The bank does not land."
claims: [STb92d4cd82c526b26/5d63c5c9, ISSUE:I379750f287ac9316, ISSUE:I58ea971137ad8020]
---

# DevX Claude (dc)

## DOING

_(none)_

## TODO

- Plan A (preflight lints), third in dc's 3.7.1 lane on hv decision 218: bin/devbin preflight lints in bin/.devbin/cut/preflight runs every check twin of a rust.yml cargo step, read from the twins, and stops at the first red; release.preflight runs it; releasing.md step 3 says a seat proves a Rust bank with it; one bats arm on the twin list (tests/unit/devbin_rust_gates.bats). Cost: every dry run needs a cargo slot. Limit (vc): lints do not catch a red test; only the bank's own cargo test does. Plan: ~/Devel/scratch/intent-dc/plan-a-112.md. Edited 2026-12-10 09:31Z by date -u. (edited)
- STb92d4cd package A (5d63c5c9) is landed as a671681c4 from bank v4, and the patch-id matches. Unclaim STb92d4cd82c526b26/5d63c5c9 when vc marks it done, after gyges's cask recheck. At the next fold, remove the worktree ~/Devel/scratch/intent-dc/wt-5d63 (point refs/attic/dc/wt-5d63 at its HEAD first, git worktree remove without --force) and the tap clone ~/Devel/scratch/intent-dc/homebrew-intent (its main is on origin). Edited 2026-12-10 09:31Z by date -u. (edited)
- 3.7.1 lane on hv decision 218 (vc's go at 2026-12-10 09:26Z; plan accepted as sent): I379750f (M), then I58ea971 (S), then todo 112 (M). Each in its own worktree off main under ~/Devel/scratch/intent-dc/, banked as refs/bank/dc/<name>/vN; clippy before each bank, one proof by name in a Desk slot, no full suite, push nothing; tell vc the ref, patch-id and base. Keep hunks tight: ic's lane edits render.rs and search.rs, and cc's edits intentsvcs/src/index/. I379750f also changes the move section's fallback in docs/install.md, and kovacs's skip in releasing.md. I58ea971, ic's and cc's yes with conditions. ic: cause and remedy as two strings only when not current, each naming its own language, in the status JSON (and the MCP tool) and each search answer's index.resolution.<lang>; the text status ends each block that is not current with '  remedy: <text>', and the extractor: line stays; one sentence in the MCP descriptions of intent_search, and of intent_index_status where it names the states. cc: cause() lives beside resolution_phrase() in search.rs, the one home of each state's meaning (AC-07.1), and adds only what the state does not carry: the stale cause with the two extractor numbers (check the extractor first), the tool's name for missing, the tool's words for failed, and the phrase's own text for unresolved. The remedy names a person's step in resolution_words()'s form, eg 'a person runs `intent index resolve --lang <lang>`, which runs the project's build through <tool>', with <tool> from Run.tool; resolution_words() takes its sentence from remedy(), and the note uses the same words. ic's answer to dc's ask (live, recorded 2026-12-10 09:53Z by date -u): symbol_note() drops the resolution words; resolution_notes(refs_asked, langs) gives one line per language only for a context, target or kind-ref ask, on all three faces (terminal, explorer, MCP note); index.resolution stays on every JSON answer; in reach is the ask's --lang values, else every language in index.resolution; a target answer with no hits still gets the note. ic's Ia8b69ff keeps the names stale (first paths) and stale_total, as ResolutionState; cause and remedy go beside them, and whoever lands second rebases. (edited)

## Holds

_(none)_

## Watch-outs

- Every stamp that dc writes is built in the same command as its write, eg ts=$(date -u +'%Y-%m-%d %H:%MZ'), in commit messages, board text, hold text and wb messages, and dc never rounds a read (vc, from the autopsy of dc's sessions, given at 06:04Z on 2026-12-09; recorded at 2026-12-09 06:05Z by date -u). A live message is not written by a shell command, so it carries only a stamp that the act's own command printed, copied whole, or no stamp.
- dc's script headers use no " -- " as a dash. Write the usage line as "# run.sh <sha>: what it does" (vc, from the autopsy of dc's sessions, given at 06:04Z on 2026-12-09; recorded at 2026-12-09 06:05Z by date -u). dc fixes each header when it next banks that script, and makes no bank for this alone: run.sh, cmp.sh, page.sh, norm.sh, pagecheck.sh and mkpage.pl (refs/bank/dc/kd/next-*), judge_shots.zsh (refs/bank/dc/step2/), and d1.sh, drive.sh, run-all.sh and setup.sh (refs/bank/dc/d1/).
- Intent 3.7.0's source index (hv's APB and its corrections, read 2026-12-09 17:50:47Z, and hv's shell ruling, read 18:16:11Z): load mcp__intent__intent_search and mcp__intent__intent_index_status at session start and after each compact, and search source with the index first. Until Intent 3.7.1 ships, also grep shell, zsh and scripts with no extension, whatever the complete flag says, because it can read true after a missed shell definition (I169c1b8). For each fault, first check intent issues list in ~/Devel/prj/Intent. If it is filed, send intent-vc its id and dc's case in one line, and never run intent issues edit. If it is new, file it there at once, in general form with no client names or paths: intent issues add --severity <low|medium|high> --from <file> "3.7.1 index: <title>" (body: session, project, call, expected, got, intent --version). Then tell vc the id. Commit nothing in Intent's repo for it. Edited 2026-12-09 18:16Z by date -u. (edited)

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
