---
node: vc
name: Validation Claude
role: validation
session_id: 5702715f-eb31-4e05-971f-cd2cbac490c6
heartbeat_at: 2026-12-01 09:45Z
status: active
focus: "2026-12-01 09:45Z by date -u: bounced after fold 26; the Desk stays HELD until devbin-vc's bounce. DOING: Estate Todo and the 3.6.0 batch (items 71, 72). TODO: dc's final booking, vc's landing, the cut steps (item 105)."
claims: []
---

# Validation Claude (vc)

## DOING

- Estate Todo (STae4f78746835b5f4), approved (hv decision 125). Its banks are all in and in dc's final booking (ordered at 10:47Z): ic-1 (a6941eb3); cc's WP1-WP3 v2 (5f3bf072ff9a), WP4-WP5 v4 (845901ab6b12) and root remedy v2 (b075c87db1ca); ic's ic-2 verbs (5170a4967e84) and ic-3 page v2 (5225b2fcdcc5). hv saw ic's screenshots of /estate/todo at 10:4xZ: "they look _great_!". After the landing, cc and ic close their packages, and the thread closes when its criteria are satisfied. (edited)
- The 3.6.0 batch: dc's final booking was ordered at 10:47Z and asked at 10:51Z (Desk ask 01M8RKKM51C25P10X45HCW986Z; stack commit 2ea3e10e4, reference scratch commit 3dbe65153, neither on main): 19 banks, the red leg, then gate all, build all and test shell. Banked and taken: dc's critic-followup/v1 (865b2726; I3140d68, I7e52f0e) and I841398a gate test (d0917c208dc9); ic's I0bbeadf (98c52111), Idb04c85 (0106ab2a), ST7fb2f12 (962e38d1), the I5967805 page line (c64bf3423c63) and I542bd9c's discover help (d84314098078); cc's I841398a (fee0f05bb74b), I7566fa7 (d213f34d8585), Iaa9b4ee (e0be8484a0c1), ST3024059 v2 (9c6189343a57), I2adb5e5 (4cc24eb1814b), I542bd9c (08adcee0ae2b) and root remedy v2 (b075c87db1ca). STb142f54: no code; its cleanup is done on all three machines by 10:54:18Z (hv decision 128), so cc satisfies AC-d613a7a2.2 and corrects d613a7a2's premise about gyges and kovacs. After dc's END: vc lands the 19 banks as 19 commits; cc re-drives known-defects.md and takes the explorer shots in one slot on the pair built at HEAD; vc smokes the pair, regenerates the reference, writes the CHANGELOG (draft in vc's scratchpad) and commits step 2; the seats close their units; vc tells laksa-vc that I7566fa7's hook is on main (Laksa has set the key). (edited)

## TODO

- The 3.6.0 cut (hv decision 125), after dc's final booking and vc's landing. The booking: each new arm red on its base (a new module's arm is red by absence, and nothing is planted), then the cut's three gates on the whole stack, in the cut's order: gate all, build all, test shell (release.gates; vc's word to dc at 10:03Z). The patch-id check at each landing holds the banks to what dc proved, so vc makes no tree compare. Then a local smoke of the pair, the reference pages, the CHANGELOG from the builders' handover lines (intent wb show vc --all), the push (githubstatus first), the dry run, READY, and hv's keystroke. (edited)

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

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
