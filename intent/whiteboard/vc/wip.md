---
node: vc
name: Validation Claude
role: validation
session_id: 76cb5d60-9a56-4fb3-9eb2-b332805d2b5b
heartbeat_at: 2026-12-09 12:33Z
status: active
focus: "2026-12-09 by date -u 12:33Z: FOLDED on fold order 52. 3.7.0 is released, the site shows it with the new tagline. At the bounce: ic's form banks, then hv's word on each push."
claims: []
---

# Validation Claude (vc)

## DOING

_(none)_

## TODO

- ST79fa610, the Tell me more form (hv decision 192): ic builds a Laksa plugin with a self-hosted spam check and the site button. At the bounce, read ic's FOLDED bank refs, then land them and put each push and the Fly deploy to hv. hv sets the HMAC secret on Fly. ac drafts the privacy paragraph, and hv approves it.
- ST4ef9a52 is released as 3.7.0 (hv decision 194). After the bounce: close the thread's remaining ACs on the cut's evidence, and run intent claude upgrade in the fleet's Intent projects if the Desk asks. Waiting for hv: Plan A (dc todo 112, preflight lints), the trope density unit, the catalog's upstream, ic's owner decisions, and ic todo 93 (the refusing index hook, hv decision 179).

## Holds

_(none)_

## Watch-outs

- Client names in Intent's committed record: only the client's own name is confidential (hv 2026-11-10; narrowed 2026-11-11: an initiative's name is not). Names already on upstream are fixed forward only. (edited)
- Before each landing that changes a shipped hook (lib/templates/hooks/), check the change against brew's Intent (no verb or flag newer than the brew release) and every Intent project on rhadamanth (for a new probe: git -C <repo> check-ignore -v --no-index <path>). Every Intent project's gate runs Intent main's hooks from the moment they land (hv decision 107).
- Intent's dry run and cut, corrected forward on 2026-11-27 from the 3.5.6 cut's log: the dry run runs release.preflight only (six commands, none of them macOS), so it reads no keychain item and signs nothing. The cut's macOS leg (bin/.devbin/cmd/macos, Intent's own handler) is the first step that reads the three generic-password items from the login keychain file and signs and submits with --apple-id, --password and --team-id. At 3.5.6 that leg went green at 05:29:39Z. No notarytool profile and no data-protection item is in that path. Limits: a system sleep stops any run, and a login keychain set to lock on sleep or idle locks the file (security show-keychain-info reads the setting), so tell hv that a keychain prompt can come in the macOS leg. Keep the display awake only on hv's word. Ask devbin-vc before any kovacs leg. The cut stays hv's keystroke (hv decision 3). (edited)
- Main stays still while a run builds or checks the pair at HEAD: build all, gate all, test shell, the dry run and the cut. From the runner's START to its END, no seat commits to Intent's main, board commits included. The pair carries the HEAD current when it is built (hv decision 15), and the SET check refuses a pair whose stamp is not HEAD, whatever the commit touched. ic's first build all for 3.5.4 went red at 18:58Z on 2026-11-25 because vc's reference-set commit landed mid-build. The runner sends START and END to vc and the seats; vc holds every seat's commits between them (devbin-vc's rule, 2026-11-25).
- Until the fleet upgrade after the cut, a check of the Claude canon (eg devbin's 'Claude canon current', or intent claude upgrade's dry run) fails in every Intent project on rhadamanth but Intent. The dev pair renders ST4ef9a52's new canon: .claude/settings.json (c1952b57), AGENTS.md and CLAUDE.md (f0ff58b9), and .mcp.json (1044351f). Intent's own files are current: by 17:55Z on 2026-12-08 by vc's date -u, intent claude upgrade's dry run in Intent said 0 would be written and 13 already canonical, and the PostToolUse index hook fired in vc's session on the pair at 878b33a6473e (hv decision 168). No seat rewrites these files in another project before the cut; the fleet upgrade writes them from the release. Any other file named by such a check is a fault: send vc the path (vc to the Desk, 2026-12-08 15:19Z by date -u). (edited)
- A live message (SendMessage) carries no clock stamp of its own. Only the board copy carries one, read by date -u in the same command as its write. A stamp in a call that runs beside the clock read is not a read: on 2026-12-09, vc twice wrote a stamp that no clock gave, to cc and ic at 06:12Z and to dc and the Desk at 06:47Z.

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
