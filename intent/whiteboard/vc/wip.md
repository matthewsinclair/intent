---
node: vc
name: Validation Claude
role: validation
session_id: 4004e5eb-1e2d-4e68-a6d9-6c0366f6693a
heartbeat_at: 2026-12-07 12:16Z
status: active
focus: "2026-12-07 11:51Z by date -u: builtwithintent.dev serves the site, so dc and ic make ST3c128c7's changes on vc's go (vc todo 111). vc reads each handover against the criteria. hv tries the About page on the local build before the cut. cc holds."
claims: []
---

# Validation Claude (vc)

## DOING

_(none)_

## TODO

- AFTER v3.6.2, WHAT IS LEFT (edited 2026-12-07 05:23Z by date -u: item 3 is done, as dc removed both leftovers on hv decision 138). (1) gyges: brew upgrade matthewsinclair/intent/intent, then intent use brew. An act on gyges is hv's, and the Desk lists it for hv. (2) Each team's vc runs intent upgrade in its own project and commits it, on hv's word relayed by the Desk at 10:12Z on 2026-12-04; Devbin after its cut. Projects with no team stay as they are. (edited)
- THE NEXT CUT WAITS FOR MORE WORK (hv decision 136, chosen first-hand in vc's dialog by 2026-12-07 05:17Z on vc's date -u). On the same word, vc pushes main to local and upstream: it holds the shell critic fix (I96a91ad), devbin 0.1.40 and the herdrtool rename. Main now also holds ST3c128c7, Intent's links to builtwithintent.dev (hv decisions 139 to 141). By hv decision 139 it rides the next release, and no cut is made for it alone. ic's todo 89 adds its CHANGELOG line at release prep. When more work comes, it rides one cut (hv directive 1): dc builds the pair at the tip and the reference halves, ic does the release prep, then the dry run, then READY to hv with the tip. No cut without hv's word. (edited)
- ST3c128c7, INTENT'S LINKS TO builtwithintent.dev: dc made ST3c128c7/d4df (920a2c34e) and ic made ST3c128c7/621d (27256523b), on vc's go after dc's read of 200 with the site at .dev at 11:49:24Z. hv decision 141: build, try and push now. The order: (1) dc commits the README help link and closes d4df, and ic satisfies AC-621dc8f2.1. (2) Main stays still while dc runs bin/devbin build all and bin/devbin macos app-run on one Desk slot (watchout 39). (3) hv tries the About page, and ic satisfies AC-621dc8f2.2 and closes 621d on hv's word. (4) vc gates and closes the thread, then pushes main to local and upstream after a clean scan. (edited)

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

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
