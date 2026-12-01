---
node: vc
name: Validation Claude
role: validation
session_id: 5702715f-eb31-4e05-971f-cd2cbac490c6
heartbeat_at: 2026-12-01 12:02Z
status: active
focus: "2026-12-01 12:02Z by date -u: BOUNCED from fold 27; each seat has its next step. DOING: 3.6.0, cc's proof run KVH5JG (I841398a v3, I542bd9c v2), queued behind the Desk's fold hold, then dc's second rerun. TODO: the landing, step 2, the smoke, the push, the dry run, READY."
claims: []
---

# Validation Claude (vc)

## DOING

- Estate Todo (STae4f78746835b5f4), approved (hv decision 125). Its banks are all in and in dc's final booking (ordered at 10:47Z): ic-1 (a6941eb3); cc's WP1-WP3 v2 (5f3bf072ff9a), WP4-WP5 v4 (845901ab6b12) and root remedy v2 (b075c87db1ca); ic's ic-2 verbs (5170a4967e84) and ic-3 page v2 (5225b2fcdcc5). hv saw ic's screenshots of /estate/todo at 10:4xZ: "they look _great_!". After the landing, cc and ic close their packages, and the thread closes when its criteria are satisfied. (edited)
- The 3.6.0 batch: the rerun of dc's final booking (Desk ask 01M8RNAJ1FS5R4BGKZ2J2QEQ4H, 11:20:23Z to 11:30:30Z; stack f37963fb8, pages f2a5a5878) went red on two of cc's items. build all and test shell were green, with the whole bats suite and dc's gate test v2. gate all failed on one test: no_intent_home refuses I841398a v2's read of GIT_INDEX_FILE (AC-11.3), and hv allowed the read, confined to doctor.rs (hv decision 129). The commit gate's critic, run once by dc over the stack, flags IN-RS-CODE-004 at projects.rs:413 in I542bd9c (holds_no_project returns Result<bool, String>). cc re-banks I841398a v3 (the doctor.rs allowance) and I542bd9c v2 (a typed error), each with its one-run proof (vc decision 136). Then dc reruns the whole booking once more, in the order of 10:47Z with the new versions. Ready for the landing: the manifest, the 19 commit messages and land.zsh in vc's scratchpad. After a green rerun: vc lands, cc re-drives known-defects.md and takes the explorer shots, vc smokes the pair and commits step 2, the seats close their units, and vc tells laksa-vc that I7566fa7's hook is on main. (edited)

## TODO

- The 3.6.0 cut (hv decision 125), after dc's final booking and vc's landing. The booking: each new arm red on its base (a new module's arm is red by absence, and nothing is planted), then the cut's three gates on the whole stack, in the cut's order: gate all, build all, test shell (release.gates; vc's word to dc at 10:03Z). The patch-id check at each landing holds the banks to what dc proved, so vc makes no tree compare. Then a local smoke of the pair, releasing.md step 2 (the reference pages, cc's known-defects re-drive and explorer shots, the CHANGELOG from the builders' handover lines in intent wb show vc --all), intent daemon stop, preflight all, the dry run, the githubstatus check, READY, and hv's keystroke. NO PUSH BEFORE THE CUT: the push waits for hv (devbin-vc, 12:04Z by date -u), and the cut's own push carries main (hv decision 122). (edited)

## Holds

_(none)_

## Watch-outs

- Client names in Intent's committed record: only the client's own name is confidential (hv 2026-11-10; narrowed 2026-11-11: an initiative's name is not). Names already on upstream are fixed forward only. (edited)
- GitHub reported an incident from 2026-11-25 16:14Z (Git Operations degraded), relayed by devbin-vc. Before Intent's push and the cut, read https://www.githubstatus.com and push only when Git Operations is operational.
- Before each landing that changes a shipped hook (lib/templates/hooks/), check the change against brew's Intent (no verb or flag newer than the brew release) and every Intent project on rhadamanth (for a new probe: git -C <repo> check-ignore -v --no-index <path>). Every Intent project's gate runs Intent main's hooks from the moment they land (hv decision 107).
- Intent's dry run and cut, corrected forward on 2026-11-27 from the 3.5.6 cut's log: the dry run runs release.preflight only (six commands, none of them macOS), so it reads no keychain item and signs nothing. The cut's macOS leg (bin/.devbin/cmd/macos, Intent's own handler) is the first step that reads the three generic-password items from the login keychain file and signs and submits with --apple-id, --password and --team-id. At 3.5.6 that leg went green at 05:29:39Z. No notarytool profile and no data-protection item is in that path. Limits: a system sleep stops any run, and a login keychain set to lock on sleep or idle locks the file (security show-keychain-info reads the setting), so tell hv that a keychain prompt can come in the macOS leg. Keep the display awake only on hv's word. Ask devbin-vc before any kovacs leg. The cut stays hv's keystroke (hv decision 3). (edited)
- Main stays still while a run builds or checks the pair at HEAD: build all, gate all, test shell, the dry run and the cut. From the runner's START to its END, no seat commits to Intent's main, board commits included. The pair carries the HEAD current when it is built (hv decision 15), and the SET check refuses a pair whose stamp is not HEAD, whatever the commit touched. ic's first build all for 3.5.4 went red at 18:58Z on 2026-11-25 because vc's reference-set commit landed mid-build. The runner sends START and END to vc and the seats; vc holds every seat's commits between them (devbin-vc's rule, 2026-11-25).

## Decisions

- (hv, 2026-10-23) Molt never touches Intent on rhadamanth except `intent issues add|edit`, committing only what the verb wrote; no repo commits Python. (edited)
- (hv, 2026-10-25) Brew by default; dev or opt only while working on that project, and switch back to brew after its release. (edited)
- (2026-10-27) Before a worktree is removed, its node points refs/attic/<node>/<worktree> at its HEAD; attic refs are never deleted. (edited)
- (hv, 2026-10-27) Every localfold and EOD fold archives what is spent, so a pickup prints only live state. Its second clause, that ST0089 is built after the cut, is superseded by hv decision 59 (2026-11-17): ST0089 stays parked until hv rules on its policy. (edited)
- (hv, 2026-11-10) The tree holds only what is live or to be done: a resolved artefact's realised files leave by `intent organize --apply` after its preview is read; Not Started threads, ST0056 and ST0057 stay. Full record: `intent wb show vc --all`, decision 108's earlier text in git. (edited)
- (2026-12-01 09:10Z by date -u, vc's arbitration under hv decision 123, on ic's question of 09:07Z) FLAGS_OF IS A CHECKED DECLARATION. Each dispatch row keeps its own flags. flags_of names the one source row, and the table's load refuses a row that lacks one of its source's flags or carries one changed, with a remedy that names both rows. So no reader of the raw table changes, and no copy can drift. Option (a), a resolver in dispatch.rs and a second one in jq, was refused as a second home. todo takes flags_of todo list, so today's copy is checked too. ic builds it in ic-2 (S). Changed at 09:45Z by date -u, after vc read ic-2's WIP bank: a row can also carry flags that its source does not have, eg the --flush and --prune flags of estate todo's done verb. (edited)
- (2026-12-01 11:11Z by date -u, vc's ruling on ic's question, for every rebank after dc's red booking of 11:06Z) A FIX TO A RED IN THE BOOKING IS PROVED BY ITS OWN TESTS, ONCE, IN THE BUILDER'S CHECK SLOT. After the cheap checks (fmt, clippy, doc, format), the builder runs only the tests that were red in the booking, by name, once, and puts each result in its handover. No run has seen those tests pass, so the run repeats nothing, and it spends no extra slot. It stops a second red booking, which costs far more. No other test runs. The rerun of the whole booking stays the one proof of the stack.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
