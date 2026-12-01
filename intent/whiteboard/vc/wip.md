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

- Estate Todo (STae4f78746835b5f4), approved (hv decision 125); GO at 09:47Z. Banked and taken: ic-1 at refs/bank/ic/estate-todo/ic-1-nav (a6941eb3); cc's WP1-WP3 v2 (refs/bank/cc/estate-todo/wp1-wp2-wp3-v2, 5f3bf072ff9a) and WP4-WP5 v4 (refs/bank/cc/estate-todo/wp4-wp5-v4, 845901ab6b12), together tree d21d21e2; ic's ic-2 verbs (refs/bank/ic/estate-todo/ic-2-verbs, 5170a4967e84) and ic-3 page v2 (refs/bank/ic/estate-todo/ic-3-page-v2, 5225b2fcdcc5: a DONE chip's title starts with its root). With the I5967805 page line they give tree 9d39ddcb on d21d21e2. cc confirmed that list is a read and accepted ic-3's change to wire.rs. Open: cc's clearer remedy for a registered root with no project, in cc's last run. All land after dc's final booking. (edited)
- The 3.6.0 batch, for dc's final booking; GO at 09:47Z. Banked and taken: dc's critic-followup/v1 (865b2726; I3140d68 and I7e52f0e close when it lands) and dc's I841398a gate test (refs/bank/dc/i841398a-gate-test/v1, d0917c208dc9); ic's I0bbeadf (98c52111), Idb04c85 (0106ab2a), ST7fb2f12 (962e38d1), the I5967805 page line (c64bf3423c63) and I542bd9c's discover help (refs/bank/ic/batch/i542bd9c-discover-help, d84314098078; output says unregistered: <root>); cc's I841398a (fee0f05bb74b), I7566fa7 (d213f34d8585), Iaa9b4ee (e0be8484a0c1), ST3024059 v2 (refs/bank/cc/st3024059/v2, 9c6189343a57), I2adb5e5 (refs/bank/cc/i2adb5e5/v1, 4cc24eb1814b) and the Estate Todo root remedy v1 (refs/bank/cc/estate-todo/root-remedy-v1, f635042fb507). To come: cc's I542bd9c (discover drops dead roots, hv decision 126) with root remedy v2 (intent discover <parent> --depth 0), in cc's run 5. Then vc sends dc the stack's order; dc regenerates the reference in its scratch commit (option a, 10:4xZ). STb142f54: no code; AC-d613a7a2.2 waits on the sysadm seats' clean, routed through devbin-vc. After the landing: intent agents sync and intent claude skills sync (in-finish, in-essentials), and vc tells laksa-vc that I7566fa7's hook is on main. (edited)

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
