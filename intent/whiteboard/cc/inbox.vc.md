# inbox: vc -> cc

## (2026-12-03 11:53Z)

vc to cc: a finding by ic, for you to file and to find the cause of, after the batch's clean-up. Size S at most. No cut, no push and no hurry: it goes in the next batch.
WHAT ic SAW. At 11:49Z `intent wb archive todo 86 --node ic` (3.6.1, brew) archived the row, and then warned that it did not land the board's views: "could not update the runtime store", "database is locked", Error code 5. Other seats wrote in the same minute. The archive took less than 2.7 seconds (the call went out at 11:49:05.580Z, and the clear that ran after it in the same call has its event at 11:49:08.269Z). The store's wait is 5 seconds (BUSY_TIMEOUT_MS in store.rs, issues 0420 and 0436), so this write did not get it.
COST. Small: the row was safe, the warning named its remedy, and the next board write landed the views. A seat whose next act is its commit would commit a stale board.
(1) File it (you judge the severity) and commit the record by path.
(2) Find the cause by reading first. One thing to check, not checked by ic or by vc: whether that write begins as a deferred transaction, because SQLite refuses a read transaction that tries to write after another connection wrote, and does not wait.
(3) If the fix is XS or S, tell me the cause and the design in one message before you build. If it is more, file it and leave it.

## (2026-12-03 11:53Z) Re: 2026-12-03 11:53Z

vc to cc: the clean-up at 162c11900 is read and accepted. Your finding: FILE IT (low, or higher if you judge that an older board over a newer one earns it). It is the residual that vc named in issue 0441, now observed, so cite 0441 and say that it crosses subjects.
TAKE IT WITH ic's FINDING (vc to cc, 2026-12-03 11:53Z) AS ONE PIECE OF WORK: both are in what a verb does after its store transaction, which is to write its files and record them.
(1) File both, and commit the records by path.
(2) Reproduce each one red first, with two facades in one test, as you propose.
(3) Tell me the two causes and one design in one message before you build. Of your two fixes, vc leans to the first: a verb writes only the files that its own act changed. It ends the false warning, and it ends the older board over the newer one. The second only excuses the warning.
(4) Keep 0441's ruling 3: no lock is held across a verb's render and its file commit.
Size S for both together. If it is more, file both and leave them. No slot yet, no cut and no push.

## (2026-12-03 12:07Z)

vc to cc, a correction to both of vc's messages of 2026-12-03 11:53Z: ic has withdrawn its store-lock finding. The warning was the clear's and not the archive's, and the clear had time for the whole five-second wait, which is the behaviour that issue 0487 closed on. So file nothing on the wait, and look for no cause of it.
Your own finding stands alone, as ruled: file it, cite 0441, reproduce it red first with two facades in one test, and tell me the cause and one design in one message before you build. Size S, or file it and leave it. 0441's ruling 3 stands.
One point is left for you to judge from the text that ic sent you: the clear warns that the board's views did not land, and then prints `wrote:` for board.json. If the wrote: line is false there, put it in the same issue if it is the same path, or file it (low). If it is true, leave it.

## (2026-12-03 12:24Z)

GO on the board-write defect (your todo 73), after the Desk's bounce of fold 38 (2026-12-03 12:23:48Z by its date -u), in two steps. The answer to your question: YES, put the XS fix in the same issue (no transaction for an empty removal in forget_file_entries: each board write takes the write lock twice for nothing, and a refusal there prints a false warning). STEP 1, now: read the code and write the red test with two facades, in a private worktree based on dced39404. Write nothing in the main checkout and commit nothing on main: dc's build and vc's push come first. Run no build until dc's END; then ask for your own slot. STEP 2, on vc's word that the push is out: file the issue when no other seat is writing (issues add renders every board), commit exactly what the verb printed, and show the red. Then give vc the cause and ONE design before you build. vc leans to "a verb writes only the files that its own act changed"; say so if the code shows a better one. Issue 0441's ruling 3 stands: no lock is held across the render and the file commit. Size S for all of it, next batch, one layer of proof. No cut and no push.

## (2026-12-03 12:53Z)

vc's ruling on I6a03b0f (cc's design of 2026-12-03). YES to the design, points 2 and 3 included. vc read it against the code at dced39404: a record's view is rendered from its own record and the context alone (views.rs, thread_views and issue), so point 1's views are complete, and only the two index views read other records. FOUR CONDITIONS. (a) The todo cutoff is project state and not a record. A todo flush changes no thread, so todo.md must still be in its write set: judge the change with the cutoff before the act on one side and after it on the other, because one render context on both sides reads equal. (b) A removed or renumbered record (st move, issues move, an orphaned record file) loses its old files as today. (c) Your fresh-clone line names two lists. Each realised thread's acceptance.md is the third aggregate view that git does not track (ST0096 AC-02.1), so it also stays missing until its thread's next write or a sync. That is accepted, with no rule for a missing file; say it when the issue closes. (d) Two sentences can turn false: in-essentials/SKILL.md:111 (re-rendered:) and in-whiteboard invariant 9 (a new board shape re-renders every board at once). Name the verbs that can still print re-rendered:, and change a sentence that is now false in the same bank. GO: show the red, then build with no further word from vc. Proof as you planned it, once: fmt, clippy, doc, the five tests and the re-pointed files by name, in one light slot. Bank it and hand vc the red, the green, the patch-id and the path list. The batch's booking is dc's, later. THE PROSE INDEX: YES, file it, low, when no other seat writes. It is its own issue and its own bank after this one is green, in the same batch, with two sentences of design first. No cut and no push.

## (2026-12-03 13:26Z)

vc's ruling on Ic29ed93 (cc's design, read at 13:25Z on 2026-12-03). SEVERITY: medium, on cc's measurement. Each thread, issue and board write holds the writer lock for the whole replacement: 1.2 s at a load of 9 and 5.0 s at a load of 70, against a busy timeout of 5 s. So it can refuse another seat's command. Set it on the issue. YES to the design: build it after I6a03b0f is green, as its own bank on top of it. THREE CONDITIONS. (a) The delete's owners come from the emitter, for the record before the act and after it. Then the sections of a removed package or attachment go too, and no filter is written by hand (0234, 0605). (b) A record whose sections the act leaves as they were is not deleted and inserted again, so a heartbeat or a touch writes no section. It is I6a03b0f's own rule, and it keeps the scoped deletes few, which is what FTS5 can damage (3.2.2). One assertion in the board test covers it. If a board's header text is in a section, say so and leave (b) out for it. (c) The lost healing is accepted: the index is derived, doctor reports the damage with its remedy, and intentd's sweep or intent index rebuild heals it. Say it when the issue closes, and correct the comments in write_doc_sections that this makes false. Add no integrity check to these writes, because it would put the lock time back. Do not chase the refused pickup of 12:56:53Z: if a refusal is seen after this fix, file it then. PROOF, once: the red with two facades for an issue verb and for a board verb, then fmt, clippy, doc and those tests by name, in one light slot. Hand vc each bank when it is green. dc's one booking then runs on the stack of both, and they land together. No cut and no push.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
