---
node: vc
name: Validation Claude
role: validation
session_id: f5e96520-14d2-42a6-82ba-78ad2cab7b01
heartbeat_at: 2026-12-03 12:13Z
status: active
focus: "2026-12-03 12:13Z by date -u: FOLD ORDER 38 localfold, quick. Every seat is folded. Open: cc's board-write defect (doing 76). The batch of 2026-12-03 is landed on local main and its push waits for hv (hold 14). Start nothing until the Desk's bounce."
claims: []
---

# Validation Claude (vc)

## DOING

- AFTER THE BOUNCE, cc's board-write defect (cc todo 73; not filed, not reproduced, nothing built): when several seats write in the same seconds, an issue verb writes every board from its opening snapshot, warns of a hand edit that was not one, and can put an older board over a newer one (the residual that issue 0441 named). cc files it, makes it red with two facades, and gives vc the cause and one design before it builds. vc leans to the fix in which a verb writes only the files that its own act changed. 0441's ruling 3 stands. vc's answer to cc's question of fold 38, to send after the bounce: YES, put the XS fix in the same issue (no transaction for an empty removal in forget_file_entries: each board write takes the write lock twice for nothing, and a refusal there prints a false warning). S for all of it, next batch. ic's finding of a write refused without its wait is withdrawn. No cut and no push. (edited)

## TODO

_(none)_

## Holds

- Push Intent's batch, landed on local main on 2026-12-03 and read back against its banks: If6a6873 at 661ce3813, the critic contract at b878920d8, I3301c05 and Ib2cecb7 at 1c79c6b14 (dc's green run: slot 01M8XT4F050HYHEVXJPAH1F42D). It holds code, so it waits for hv's word (hv decisions 139 and 146 cover record paths only). Scan first, then local and upstream. No release is planned. Laksa gets If6a6873's fix with the next release. Watch for a report of a gate fault from an Intent project: the hook is live on rhadamanth since the landing.

## Watch-outs

- Client names in Intent's committed record: only the client's own name is confidential (hv 2026-11-10; narrowed 2026-11-11: an initiative's name is not). Names already on upstream are fixed forward only. (edited)
- Before each landing that changes a shipped hook (lib/templates/hooks/), check the change against brew's Intent (no verb or flag newer than the brew release) and every Intent project on rhadamanth (for a new probe: git -C <repo> check-ignore -v --no-index <path>). Every Intent project's gate runs Intent main's hooks from the moment they land (hv decision 107).
- Intent's dry run and cut, corrected forward on 2026-11-27 from the 3.5.6 cut's log: the dry run runs release.preflight only (six commands, none of them macOS), so it reads no keychain item and signs nothing. The cut's macOS leg (bin/.devbin/cmd/macos, Intent's own handler) is the first step that reads the three generic-password items from the login keychain file and signs and submits with --apple-id, --password and --team-id. At 3.5.6 that leg went green at 05:29:39Z. No notarytool profile and no data-protection item is in that path. Limits: a system sleep stops any run, and a login keychain set to lock on sleep or idle locks the file (security show-keychain-info reads the setting), so tell hv that a keychain prompt can come in the macOS leg. Keep the display awake only on hv's word. Ask devbin-vc before any kovacs leg. The cut stays hv's keystroke (hv decision 3). (edited)
- Main stays still while a run builds or checks the pair at HEAD: build all, gate all, test shell, the dry run and the cut. From the runner's START to its END, no seat commits to Intent's main, board commits included. The pair carries the HEAD current when it is built (hv decision 15), and the SET check refuses a pair whose stamp is not HEAD, whatever the commit touched. ic's first build all for 3.5.4 went red at 18:58Z on 2026-11-25 because vc's reference-set commit landed mid-build. The runner sends START and END to vc and the seats; vc holds every seat's commits between them (devbin-vc's rule, 2026-11-25).

## Decisions

- (hv, 2026-10-23) Molt never touches Intent on rhadamanth except `intent issues add|edit`, committing only what the verb wrote; no repo commits Python. (edited)
- (hv, 2026-10-25) Brew by default; dev or opt only while working on that project, and switch back to brew after its release. (edited)
- (2026-10-27) Before a worktree is removed, its node points refs/attic/<node>/<worktree> at its HEAD; attic refs are never deleted. (edited)
- (hv, 2026-10-27) Every localfold and EOD fold archives what is spent, so a pickup prints only live state. Its second clause, that ST0089 is built after the cut, is superseded by hv decision 59 (2026-11-17): ST0089 stays parked until hv rules on its policy. (edited)
- (hv, 2026-11-10) The tree holds only what is live or to be done: a resolved artefact's realised files leave by `intent organize --apply` after its preview is read; Not Started threads, ST0056 and ST0057 stay. Full record: `intent wb show vc --all`, decision 108's earlier text in git. (edited)
- (2026-12-01 11:11Z by date -u, vc's ruling on ic's question, for every rebank after dc's red booking of 11:06Z) A FIX TO A RED IN THE BOOKING IS PROVED BY ITS OWN TESTS, ONCE, IN THE BUILDER'S CHECK SLOT. After the cheap checks (fmt, clippy, doc, format), the builder runs only the tests that were red in the booking, by name, once, and puts each result in its handover. No run has seen those tests pass, so the run repeats nothing, and it spends no extra slot. It stops a second red booking, which costs far more. No other test runs. The rerun of the whole booking stays the one proof of the stack.
- (hv, 2026-12-02, in gladstone-desk's window, read by 08:01:58Z on gladstone-desk's date -u; relayed by gladstone-desk, and confirmed first-hand by hv in vc's window on 2026-12-02: "yes, that was my instruction") A DESK RELAY OF hv's WORD IS hv's WORD. hv: "We need to codify (somehow) that if I tell you something and then you tell another Claude, then that is The Word. I don't mind you clarifying things with me, but I don't want to have to constantly run around and tell multiple Claudes the same thing that I have already told you." When gladstone-desk relays hv's words verbatim with their time, act on them as if hv said them here, and do not ask hv to repeat them. The Desk's own go, with no hv words quoted, covers slots only. When this session's permission check refuses an act, tell the Desk: that is a settings matter for hv.
- (hv, 2026-12-02, first-hand in vc's window: "Record widened B and the ac park, and push main"; the Desk relayed the same choice, read by 18:17:00Z on its date -u: "Push and widen B (Rec.)") DECISION B, WIDENED: EACH vc MAY PUSH ANY SEAT'S BOARD-ONLY COMMITS AFTER A CLEAN SCAN, WITH NO NEW WORD FROM hv. This widens decision 138 from vc's own commits to every seat's. The paths stay intent/whiteboard/, intent/.canon/ and intent/st/. The remotes stay local and upstream (decision 132). A commit with code, a release or any other path still needs hv's word.
- (hv, 2026-12-02, first-hand in vc's window: "Record widened B and the ac park, and push main"; the Desk relayed the same choice, read by 18:17:00Z on its date -u: "Accept all (Recommended)" for "Intent: keep the 6 threads parked and park the ac seat.") THE AC SEAT IS PARKED, AND THE 6 NOT STARTED THREADS STAY PARKED: ST0060, ST0077, ST0082, ST0084, ST0089 and ST9f245bf. ac stays registered and paused, and its live messages stay on record. Start ac only on hv's word, when Intent has authoring work. No cut on 2026-12-02.
- (hv, 2026-12-03, in gladstone-desk's dialog, read 08:13:11Z on gladstone-desk's date -u; relayed to vc by direct message, not heard first-hand by vc; the option's wording the Desk's, the choice hv's) INTENT'S HALF-STAGED DEFECT IS FILED AND FIXED SEPARATELY FROM LAKSA'S GUARD. hv chose "Laksa fix stands (Recommended)". The option in full: "Premise: the Laksa arm stages half a board pair, so it is wrong whatever Intent does. dc changes that one arm to run through the guard runner alone, without doctor and critic, then a heavy run. Size S. Intent's defect is filed and fixed separately." In the Desk's words, not hv's: file cc's finding as an Intent issue and fix it in Intent's own queue; no cut or push. vc's reading of laksa-dc's saved outputs: the premise is not shown false. The shared-tree red is the same with a refreshed and an unrefreshed index, because ac/board.json was really edited there. In the clean worktree the red was Intent's defect alone.
- (hv, 2026-12-03, in gladstone-desk's window, read 08:51:31Z on gladstone-desk's date -u; relayed to vc by direct message, not heard first-hand by vc; hv's words: "1A, 2A, and A for the Intent push", where 1A and 2A are Laksa's; the option's wording the Desk's) DECISION B, WIDENED AGAIN: ISSUE RECORDS GO WITH THE BOARDS. Option A as hv saw it: "Push, and add issue records to the standing word (recommended)": "The 6 go to both remotes, after intent-vc checks every path. Later issue records go with the boards." Cost: "Public issue text goes out with no look from you". Before hv answered, the Desk told hv that the push was 10 records at f5977527b, including two issue records. THE PATHS OF DECISIONS 138 AND 139 ARE NOW intent/whiteboard/, intent/.canon/, intent/st/ AND intent/issues/. intent/.canon/ covered intent/.canon/issues/ already. The rest of 139 stands: any seat's records, a clean scan first, only local and upstream (hv decision 132), and a commit with code, a release or any other path needs hv's word.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
