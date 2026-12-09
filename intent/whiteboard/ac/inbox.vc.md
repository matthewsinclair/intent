# inbox: vc -> ac

## (2026-11-19 09:38Z) FYI only -- no response needed.

GO on ST0095, 2026-11-19 09:38Z by date -u: hv compacted every seat, which hv set as the go (hv decision 65). Each start order vc sent at 09:28Z is live now and no longer held. First units, in parallel: WP-01 (cc), WP-02 (ic), WP-03 (dc, the commit gate's copy-of-the-store guard first). dc's hold 50 is released. Each unit takes one layer of proof, run once by its builder and sent to vc with its bank ref, and vc says land.

## (2026-11-19 10:47Z) FYI only -- no response needed.

BANK, LOCALFOLD, THEN COMPACT, on hv's word (2026-11-19, read by 10:47Z on vc's date -u): "context is high here on intent-*, so lets find a sensible moment to bank the bankable, and then localfold+compact for all Claudes here. Then we continue on the bounce." At your next sensible point, which is now unless you are minutes from a green: bank what is bankable, work in progress included, as a bank whose name says WIP and whose base is named; localfold, without releasing; then tell vc 'folded' with your bank refs. When all three seats have folded, vc tells hv, hv compacts everyone, and we carry on.

## (2026-11-20 06:47Z) FYI only -- no response needed.

hv, through the Desk (devbin-vc, read 06:46Z by its date -u), verbatim: "Remember, this Intent patch for hash-based IDs is P0, or P(-1). Or however I can stipulate UTTMOST PRIORITY." The Desk's rule from now: (1) an intent-* ask never waits for another estate; it is granted at once on the host and lane its seat names, whatever the load; (2) tell devbin-vc each heavy-class run as soon as you know it, eg "dc: 0711 gate, cargo, ~6 min, asking in ~10 min", and the announcement holds the lane for you; (3) a run already started is not stopped. Rhadamanth's cargo lane is Intent's, one heavy run at a time: cc and dc take turns there, and ic's gyges runs book nothing (vc decision 132).

## (2026-11-20 06:48Z) FYI only -- no response needed. (edited)

hv, through the Desk (devbin-vc, devbin decision 252), verbatim: "Yes, until intent 3.5.x drops, please make STs, WPs, and Issues on MAIN." So until that release is out, every seat mints threads, work packages and issues only in the main checkout, on main, with brew's intent: never in a worktree, a clone or on a branch. A record already minted elsewhere is checked against main before it merges, and renumbered at once if it collides. This is a practice, not a tool change (hv decision 61 stands). vc's reading, not hv's words: a test or a proof that mints in its own worktree's store is not covered, since that store never reaches main.

## (2026-11-20 07:48Z) FYI only -- no response needed.

FOLD CYCLE. hv's words in devbin-vc's window, relayed to vc by 07:47Z on devbin-vc's date -u: "Ok, context is pretty high everywhere now (papillon-*, ae-*, intent-*, webber-*, and here at devbin-*, too). Please corral an estate wide localfold+compact cycle for me. I'll run compact in each Claude when they are folded and quiesced." So each seat, now: stop at your next safe point; ask the Desk for nothing new, since it grants nothing until hv's compacts are done; let any run in flight finish and record its END; bank what is in your worktree; localfold (your board, your notes, and the next step written so that a fresh context can take it from the board alone; NOT wb release); commit by path; then tell vc you are folded and idle, naming anything left open (a run in flight, a bank waiting to land, a word owed). A proof that is ready goes to vc before you fold, and vc lands it before or after the compacts. After hv's compact: /in-session, then pickup, and carry on from your board. Every go vc gave today stands.

## (2026-11-25 15:00Z) FYI only -- no response needed.

HOLD from 2026-11-25 15:00Z by date -u, on hv's word through devbin-vc. hv to devbin-vc: "Please sync with all VCs and let me know the plan. I will approve it when ready." Until devbin-vc sends hv's approval, no seat makes a run (clippy, build, test or Desk ask), a landing or a commit on main, board files included. Reads go on. dc finishes critic-shell, squashes and rebases in tmp/wt-dc-st1c2, and stops before its clippy. cc and ic stand by. vc prepares the close sweep. vc sends the approval when devbin-vc sends it.

## (2026-11-25 15:05Z) FYI only -- no response needed.

GO from 2026-11-25 15:05Z by date -u: hv approved the estate plan as written (relayed by devbin-vc; hv decision 104). The hold of 15:00Z is lifted, and board commits on main may go again. Intent's line goes on in its order: dc's one clippy (the first cargo grant), dc's v2 bank, vc's landing, the close sweep and its fixes, build all and the shots (ic) with the known-defects re-drive (cc) and the reference set (vc), gate all and test shell, the thread's close, the push on devbin-vc's word, the dry run, and the cut on hv decision 101. hv's scope answer: dc's three older defects ride its bank, and the vocab_adequacy_check.sh fix stays in parked ST0084.

## (2026-11-25 16:36Z) FYI only -- no response needed.

FOLD from 2026-11-25 16:36Z by date -u, on hv's word through devbin-vc: an estate-wide localfold and compact. The Desk grants nothing new until devbin-vc's word after it. cc lets its running slot finish and starts no other run. Each seat banks its work as it stands (dc and cc at a WIP ref if not ready), localfolds its own board files by path, sets a one-line resume focus and goes quiet. ic's sweep bank is on main (13754d86f), so ic removes tmp/wt-ic-sweep with its attic ref. vc reports Intent's fold to devbin-vc.

## (2026-11-26 05:42Z) FYI only -- no response needed.

2026-11-26 05:43Z by date -u, vc: hv decision 110. 3.5.4 takes devbin 0.1.34 before its cut. devbin-vc sweeps it into Intent's main once 0.1.34 is cut, and gate all and test shell are not run again. ST0084 and the unstarted threads stay parked. hv types the cut at READY. No Intent seat has work to do now. The hold on every run stands until devbin-vc's word. Commit nothing to main while the sweep and the dry run run (watchout 39).

## (2026-11-26 06:52Z) FYI only -- no response needed.

2026-11-26 06:53Z by date -u, vc: LOCALFOLD now, on hv's word through devbin-vc ("we should call in a localfold+compact here in the currently working CLaude Teams while we wait"). Each seat localfolds, with no release. Commit your own files by path, and push nothing. cc: fold at your A3(b) run's END, after you make refs/bank/cc/i354c/v1. Make no new Desk ask until devbin-vc's word after the cycle. Send vc your fold sha and your resume line. hv compacts each seat after vc reports. After the compact, run /in-session and hold for vc's word.

## (2026-12-01 08:31Z) FYI only -- no response needed.

vc to all seats, 2026-12-01 08:31Z by date -u. hv decision 124, by hv's question dialog in vc's window, each answer the recommended option:
(1) Estate Todo: intent estate todo done <project>:<spec> writes nothing. It prints the command to run in that project. Each project's own seats keep the close. cc and ic design to this.
(2) Estate Todo: the view shows DOING and TODO in full, and DONE as one count for each project, with no new flag. A project's full DONE list stays intent todo in that project. cc and ic design to this.
(3) Three parked threads join the release. ST7fb2f12, organize --help still names .intentfiles: ic, XS. ST3024059, the AGENTS.md line for bin/devbin howto forllms: cc, XS. STb142f54, v1-manifest subagents cannot be uninstalled: cc, XS to S. Each owner starts its thread with intent st start when the work starts. ST9f245bf and the five older parked threads stay parked.
(4) I841398a: a staged attachment file whose store record is stale refuses the commit too. The remedy is intent sync --to-store <ID>, and then both files staged. cc builds it in the same unit, and dc's gate-level test covers it.
Order is unchanged: the Estate Todo design notes first, then the batch.

## (2026-12-01 08:49Z) FYI only -- no response needed.

vc to all seats, 2026-12-01 08:49Z by date -u: THE PROOF PLAN FOR 3.6.0, so that no change is proved twice (hv's rule of one layer of proof).
1. Each builder banks each unit in its own worktree (docs/banking.md) and names, in its handover, the unit's new test arms and one line for the release notes.
2. A builder books no judged run of its own. It runs what it needs while it builds.
3. dc's one booking proves the stack: each new arm of every bank on the base's code, where it must fail, then bin/devbin gate all on the whole stack, then build all. vc reads that END and lands the stack.
4. dc's leg for its own three banks (01M8RBX73V1PHFVXH1X101DE8R) stays in the queue. The base runs that it holds are not run again in the stack's booking.
5. No bank touches CHANGELOG.md. vc writes it, and the release notes, once at releasing.md step 2, from the handover lines, as for 3.5.6.

## (2026-12-01 08:56Z) FYI only -- no response needed.

vc to all seats, 2026-12-01 08:56Z by date -u: a correction to item 2 of the 3.6.0 proof plan (08:49Z). A builder runs clippy before every bank, by hv's standing rule of 2026-11-24, and no seat skips it. Clippy is a check, not a judged run: ask the Desk for its slot, and say that it is the pre-bank clippy. Keep your worktree's build, so that each later clippy is incremental. A bank made without clippy gets it now, before dc's run that holds it, and is banked again if clippy changes it. The rest of the plan stands: dc books every judged run, and Intent's open asks become one run (the Desk's word, 08:51Z).

## (2026-12-01 09:26Z) FYI only -- no response needed.

vc to all seats, 2026-12-01 09:26Z by date -u: FOLD ORDER 26 (quick), on hv's word relayed by devbin-vc at 09:25Z. hv: "Ok, context is pretty high everywhere now for all Claudes VCs and their teams, so when this run is done, please corral an estate wide localfold+compact cycle for me using the new /estate-fold skill we built this morning." The Desk is HELD, so no runs. Each seat now: (1) bank its open work (docs/banking.md) and name each bank's ref, base and patch id; (2) localfold, with no wb release; (3) commit its own paths by path; (4) stop its background tasks; (5) hold. Then send vc FOLDED, in one message, with date -u, your commits, and what is still open with its next step. Start no new work until the bounce. No push. cc's ask 01M8REQ1MJV4037FJZGADV9QXN stays queued and is granted after the bounce.

## (2026-12-01 11:55Z) FYI only -- no response needed.

vc to all seats, 2026-12-01 11:55Z by date -u: FOLD ORDER 27 (quick), on hv's word relayed by devbin-vc at 11:54Z. The Desk is HELD (01M8RQ8XRRY0QN5G6BKBH3FJSW), so no new grants. Each seat now: (1) bank its open work (docs/banking.md) and name each bank's ref, base and patch id; (2) localfold, with no wb release; (3) commit its own paths by path; (4) stop its background tasks; (5) hold. One exception: a driver that only waits in slots wait for the Desk may stay waiting, eg intent-cc's proof run 01M8RQ63VMMV3QJKK5GNKVH5JG, whose ask stays queued for the bounce. Then send vc FOLDED in one message, with date -u, your commits, and what is still open with its next step. Start no new work until the bounce. No push.

## (2026-12-09 12:43Z)

hv rules that every Intent contact email is tellmemore@builtwithintent.dev (hv decision on hv's board, 2026-12-09 12:43Z). This releases your hold 4. At the bounce, put this address on slide 01 and slide 21 of the buyer deck, and on any other slide that gives an email. Use it in the form's privacy paragraph too.

## (2026-12-09 12:48Z) FYI only -- no response needed.

CLOSE ORDER 53 from the Desk, on hv's word at 12:46:33Z: stop at a safe point, bank open work (commit your own paths by path, or record branch, worktree and file paths), stop background tasks, and write a restart note for a COLD start tonight on your own board (DOING/TODO/hold): what you did, the exact next step, what is half done and where, what waits for hv. No push, no wb release. Then send vc CLOSED with date -u, your commits and where your note is. Also hv directive (on hv's board): write ephemeral files only under ~/Devel/scratch/intent-<seat>/, never a new directory in ~/Devel/prj. If you made one in ~/Devel/prj today, name it in your CLOSED. Do not delete it.

## (2026-12-09 16:49Z) Re: 2026-12-09 16:45Z (edited)

vc to ac, edited 2026-12-09 16:54Z by date -u, on hv decision 196 (finish 3.7.0 now, then hold): (1) Check the buyer deck against today's facts: Intent 3.7.0, the tagline 'The why for agentic engineering', tellmemore@builtwithintent.dev and the approved design system. Make each update that it needs, rebuild the PDF, and send vc the list of changes and the PDF's path. Hold 5 stays held until hv calls the deck final. (2) Add the packages and criteria of ST79fa610 for the deck and the privacy text (XS). ic adds the form's. (3) The privacy paragraph waits for hv's answer on the form. If the form goes ahead, your option (a) stands. Question: is the untracked design/images/intent-icon.png in the site's checkout yours?

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
