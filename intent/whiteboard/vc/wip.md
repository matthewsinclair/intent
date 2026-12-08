---
node: vc
name: Validation Claude
role: validation
session_id: 822575a8-b2b6-40b5-a82d-83257393e9f4
heartbeat_at: 2026-12-08 11:34Z
status: active
focus: "2026-12-08 11:34Z by date -u: folded for the Desk's fold order 48. ST4ef9a52 build (doing 80): every part is on main but 9aa3a24d (cc, HEEx with a query cache, on vc's word; its measure waits for the bounce) and 9f8c7406 (dc, decided by D1 in hv's trial). Next: land 9aa3a24d, dc's build all (hold 68), hv's trial with D1, step 2, the dry run, the cut. Trial plan and landing script: ~/Devel/scratch/intent-vc/."
claims: []
---

# Validation Claude (vc)

## DOING

- ST4ef9a52 build, on hv decision 150 (go for code at 05:23Z by date -u). cc folds hv's choices into design.md in one commit, then builds the index parts (detection, the shell grammar and query, HEEx with the ~H sigils, complete, the daemon build, the text ranking) and ic's Parts 1, 2, 3 and 5 and dc's B2. dc builds 3d66f911, 0d379129, 204f35b6, then c1952b57 at M, and 9f8c7406 last on 0d379129's findings. ic builds 71b6eda4, then 378a75d1. Each part comes to vc banked with its one proof. vc reads it against its WP and lands it, and runs watch-out 37's check on each landing that changes a shipped hook or template. Each builder asks the Desk for slots.

## TODO

- WAITS ON hv: a prod remote for Intent in the builtwith-intent org (hv's question of 2026-12-08, answered by vc in vc's window). hv rules whether Intent's whole history may go to the new org. Yes: hv makes an empty repo with Actions off, vc adds the remote, and dc adds prod to release.remotes before the cut. No: it goes to STb92d4cd. Releases and brew stay on matthewsinclair/intent until STb92d4cd.

## Holds

_(none)_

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
- (hv, 2026-12-03, in gladstone-desk's window, read 08:51:31Z on gladstone-desk's date -u; relayed to vc by direct message, not heard first-hand by vc; hv's words: "1A, 2A, and A for the Intent push", where 1A and 2A are Laksa's; the option's wording the Desk's) DECISION B, WIDENED AGAIN: ISSUE RECORDS GO WITH THE BOARDS. Option A as hv saw it: "Push, and add issue records to the standing word (recommended)": "The 6 go to both remotes, after intent-vc checks every path. Later issue records go with the boards." Cost: "Public issue text goes out with no look from you". Before hv answered, the Desk told hv that the push was 10 records at f5977527b, including two issue records. THE PATHS OF DECISIONS 138 AND 139 ARE NOW intent/whiteboard/, intent/.canon/, intent/st/ AND intent/issues/. intent/.canon/ covered intent/.canon/issues/ already. The rest of 139 stands: any seat's records, a clean scan first, only local and upstream (hv decision 132), and a commit with code, a release or any other path needs hv's word.
- (2026-12-08 06:12Z by date -u, vc's ruling on cc's question of 06:09Z, under hv's standing rule that a red is the code as it was) EACH AT ROW'S RED CITES A RUN OF ITS ARM ON THE CODE BEFORE THE CHANGE. No row goes red without a run. A row made after its code landed gets its red from a run of its arm on the landing's base, eg dd58c0742. The note of AT-4c4e659b.1 (2026-12-01) is not a precedent, because that red claims a fact that nobody saw. A compile failure on the base is the red of an arm whose own code calls what the base lacks, and the note names the missing item. Arms that compile run on the base in the same slot, without the arms that do not compile. An arm that is not red on the base, eg a regression arm or a control, says so in its note. Its row still goes red, as the AT machine's entry step to green (issue 0337), and that red's note says that the arm passed on the base and cites the run. Then the row goes green. The red runs of one bank, or of one landing, share one slot. (The sentences on an arm that is not red on the base were added at 2026-12-08 07:40Z by date -u, on dc's red run for 1044351f and c8587bcd.) (edited)

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
