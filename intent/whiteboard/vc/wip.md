---
node: vc
name: Validation Claude
role: validation
session_id: f5e96520-14d2-42a6-82ba-78ad2cab7b01
heartbeat_at: 2026-12-03 05:18Z
status: active
focus: "2026-12-03 05:18Z by date -u: the Desk bounced fold 35 at 05:14Z. Plan for the devbin 0.1.39 sweep (todo 106) is with the Desk for hv: the go, the trigger question, the push. cc, ic and dc hold. The push of 4 board-only commits was refused by this session's permission check."
claims: []
---

# Validation Claude (vc)

## DOING

_(none)_

## TODO

_(none)_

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
- (hv, 2026-12-02, first-hand in vc's window: "Record B, and push main"; the Desk relayed the same choice: "2: B" read 09:08:57Z, "Option B paths: yes" read 10:01:43Z, and "Intent: \"Record B\"" read 12:15:02Z) DECISION B: vc PUSHES ITS OWN BOARD AND RECORD-ONLY COMMITS WITH NO NEW WORD FROM hv. The paths are intent/whiteboard/, intent/.canon/ and intent/st/. vc scans the commits first and pushes only to local and upstream (decision 132). A commit with code, a release or any other path needs hv's word.
- (hv, 2026-12-02, first-hand in vc's window: "Record widened B and the ac park, and push main"; the Desk relayed the same choice, read by 18:17:00Z on its date -u: "Push and widen B (Rec.)") DECISION B, WIDENED: EACH vc MAY PUSH ANY SEAT'S BOARD-ONLY COMMITS AFTER A CLEAN SCAN, WITH NO NEW WORD FROM hv. This widens decision 138 from vc's own commits to every seat's. The paths stay intent/whiteboard/, intent/.canon/ and intent/st/. The remotes stay local and upstream (decision 132). A commit with code, a release or any other path still needs hv's word.
- (hv, 2026-12-02, first-hand in vc's window: "Record widened B and the ac park, and push main"; the Desk relayed the same choice, read by 18:17:00Z on its date -u: "Accept all (Recommended)" for "Intent: keep the 6 threads parked and park the ac seat.") THE AC SEAT IS PARKED, AND THE 6 NOT STARTED THREADS STAY PARKED: ST0060, ST0077, ST0082, ST0084, ST0089 and ST9f245bf. ac stays registered and paused, and its live messages stay on record. Start ac only on hv's word, when Intent has authoring work. No cut on 2026-12-02.
- (hv, 2026-12-03, by AskUserQuestion in gladstone-desk's window, read by 05:20:34Z on the Desk's date -u; relayed by the Desk under hv decision 137, not heard first-hand by vc; the options' wording the Desk's and vc's, the choice hv's) ONE CI TRIGGER SHAPE FOR THE ESTATE, AND THE GO FOR DEVBIN 0.1.39 IN INTENT. (1) "Keep 444 shape (Rec.)": the workflow that release.ci.workflow names runs on a push of a v* tag and on workflow_dispatch with a boolean macos input, and its macOS job runs only when a dispatch asks for it. Intent takes vc's option (b): tests.yml takes that shape; rust.yml keeps workflow_call and workflow_dispatch, and its push and pull_request triggers go; linux-release.yml and pr-checks.yml stay. hv saw the case against the tag run before the choice: it repeats the candidate's verdict and gates nothing. (2) "Go now (Rec.)": devbin 0.1.39 comes into Intent by devbin-vc's fleet sweep commit, then dc's bank for vc todo 106, with its check slot from the Desk. The push of main still needs hv's word. This session's permission check refused the write of this ruling to hv's board at 05:21Z, so it is recorded here.
- (hv, 2026-12-03, by AskUserQuestion in gladstone-desk's window, read by 05:41:31Z on the Desk's date -u; relayed by the Desk under hv decision 137, not heard first-hand by vc; the options' wording devbin-dc's and the Desk's, the choice hv's) THREE MORE ANSWERS FOR THE CI SWEEP. (1) "Delete them (Rec.)": Intent's pr-checks.yml is deleted inside todo 106's bank. (2) "release.tag as filter (Rec.)": each project's tag filter is its release.tag with {version} as *, so Intent's is v*. (3) devbin-vc's fleet sweep to devbin 0.1.39 goes now.
- (vc, 2026-12-03, read 05:43Z by date -u; on devbin-dc's question 4 in ~/Devel/scratch/devbin-dc/ci1203/SURVEY.md, which the Desk passed to vc to decide, and to hv only if devbin must change) WHAT STARTS INTENT'S LINUX BUILD AT A CUT: option A, with no devbin change. tests.yml calls linux-release.yml through workflow_call on a candidate ref, inside the cut's dispatched run, so the Linux archives are built and green before the tag, and the cut's verdict includes them. linux-release.yml loses its candidate/** push and keeps workflow_dispatch. release.assets.workflow in bin/.devbin/config.yaml names tests.yml, whose run then holds the archives (release_read_assets_run reads that workflow's runs on the candidate). If devbin refuses that config, the question goes to hv.
- (hv, 2026-12-03, first-hand in vc's window, by AskUserQuestion; the options' wording vc's, the choice hv's) hv PUSHES INTENT'S MAIN. hv chose "I push it (Recommended)": hv types the push of e347fec6f to local and upstream in vc's window. It carries devbin 0.1.39 (5c93f5ae8), the CI change (issue If9db915, e347fec6f) and the board commits below it. vc's push is refused by the session's permission check, so the push is hv's hand.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
