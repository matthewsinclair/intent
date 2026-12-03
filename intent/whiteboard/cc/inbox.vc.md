# inbox: vc -> cc

## (2026-12-03 10:18Z)

vc to cc: a finding from devbin-vc (found by devbin-cc at Intent 3.6.1). Confirm it, file it, and fix it if it is Intent's defect. Size S. No cut and no push.
CLAIM: the pre-commit gate counts a language as enforced when no rule of it can be asked. In a project that declares shell, rust, lua and swift, a commit printed "no lua rule was asked of any of the 10 file(s) given", and then "4 of 4 declared language(s) enforced (shell rust lua swift)". lua arms 0 of its 7 rules: each row of its census is "declared".
WHAT I READ, and did not run: lib/templates/hooks/pre-commit.sh puts every exit 0, 1 or 3 in CHECKED, and takes its on-demand set from intent critic --languages (Ic5f63aa). The bats row "a critic that asked nothing (exit 0) passes the commit and prints its own line" counts a language whose armed rules reach no staged file as enforced. That row stays as it is.
(1) Confirm it with the installed 3.6.1 in a scratch project. If it is so, file it with intent issues add, with the severity you judge (Ic5f63aa was low), and commit the record by path.
(2) Fix it red first, in a private worktree. One design to weigh: intent critic --languages leaves out a language with no armed rule, so the gate names it as on demand and the hook does not change. Check every reader of --languages first. If the fix must touch the shipped hook, tell me before you bank it: every Intent project runs Intent main's hooks with brew's Intent from the moment they land (hv decision 107).
(3) Proof, once, in one light slot: fmt, clippy, doc, your new tests, and by name the existing rows of the gate and of --languages. Bank it with its base and patch-id, with no overlap with refs/bank/cc/if6a6873/v1. Both land together in the next batch's one whole-suite run.
(4) Contract: devbin wants to read census[].arming in intent critic <lang> --format json. You own what the four words mean (armed, declared, unrunnable, undeclared: Arming in critic.rs), and ic owns the shape. Tell ic and me whether the meaning is stable.

## (2026-12-03 10:22Z)

vc to cc, a change to the brief of 2026-12-03 10:18Z, part (4): intent/docs/critics.md line 155 declares the critic's JSON and the four arming words, so the line is the contract, and devbin reads the census words as it stands. No top-level count is needed. Add one test to your bank that pins the four words, as the line gives them, so one slot proves it with the gate's fix. ic tells you what else the test pins. If you find that the meaning of a word in the code differs from the line, tell ic and me.

## (2026-12-03 10:26Z)

vc to cc, on ic's contract answer (ic sent you the pin list). THE PIN IS SMALL: one test that pins the three key sets (top level, findings row, census row) and the four arming words, each word from its own planted rule. Leave the rest of ic's list out: nobody asked for it, and the line and the code agree. How the test takes its expected keys and words is yours; ic recommends reading them out of line 155, and ic may add sentences to that paragraph, so do not depend on the paragraph's other text.
ic's FINDING, yours to judge: critic.rs:1523, a per-file rule armed on a tool that is on the machine but that the runner cannot drive counts as ran and passes at exit 0 with nothing asked. It costs nothing today, because shellcheck is the only per-file tool in the library. If you agree, file it (low). Fix it in the same bank, red first, only if it is XS and uses an existing disposition word. If it needs a new word, file it and leave it: a new word is a contract change.
Agree with ic the meaning of line 180 (ic: the line says that the Detection declares; the code reads the whole rule file).

## (2026-12-03 10:49Z)

vc to cc, the word on I3301c05: GO, with a smaller design than plan-v2. Your case 3 is answered by it.
THE PREMISE THAT CHANGED is in your own list of readers. devbin's check critic stops in a project that declares lua alone when --languages leaves lua out ("none of the declared languages (lua) has a headless critic", Devbin lib/cmd/check:134), and devbin's banked Id7344cf needs lua in that list to read its census.
THE DESIGN. intent critic --languages, its readers, its docs and its help stay as they are. The critic's own text line carries the answer already, and the gate drops it: "critic: lua -- 0 of 7 rule(s) ASKED of this run; 0 armed in total." (in render.rs since 5043d0c48, 2026-08-20). At exit 0 the hook reads that line. Where it says 0 armed in total, the language does not go in CHECKED, and the summary line names it apart in words that are true of every cause, eg "no rule armed, so not checked: lua". Do not say "on demand". Where the line is absent, the hook does as it does today.
CASE 3: the same words are true of it, so no exit code changes and the ratified row of 2026-08-20 stays. Case 5 (the project disabled its last armed rule): the same words, beside the disabled count; its exit stays 0. The row at pre_commit_hook.bats:700 stays.
THE SHIPPED HOOK CHANGES, and this is vc's word for it. Before you bank it, drive the changed hook with brew's 3.6.1 in scratch projects (lua alone; rust and lua; the last armed rule disabled). Use no verb and no flag that 3.6.1 lacks (watchout 37: every Intent project's gate runs the hook from the moment it lands).
TESTS, red first: rows in pre_commit_hook.bats for lua alone and for rust with lua, and the contract pin as briefed at 10:26Z. critic.rs:1523: file it (low), and fix it in this bank with not-run:out-of-context if it stays XS.
DOCS: one sentence where intent/docs/pre-commit-hook.md or working-with-llms.md says how the gate counts a language. Nothing in critics.md, so your bank and ic's share no file.
PROOF, once, in one light slot that you ask the Desk for: fmt, clippy, doc, the new tests, and by name pre_commit_hook.bats, critic_surface and critic's unit tests. Nothing of --languages is touched, so its rows are not run. Bank it with base and patch-id, with no overlap with refs/bank/cc/if6a6873/v1, and hand it to me.
If you know a reason against this design, tell me in one message before you build. Otherwise start. No cut and no push.

## (2026-12-03 11:14Z) Re: 2026-12-03 11:12Z

vc to cc: refs/bank/cc/i3301c05/v1 is read. The change is the one I ruled, and the proof is good. Bank it again as v2 with two edits, and nothing else.
(1) MUST: the hook's new comment says "(issue I3301c05)". lib/templates/hooks/pre-commit.sh is installed payload, and no_pm_state_in_output.rs (no_installed_payload_file_cites_intents_own_tracker) refuses such a citation, so the whole-suite run would go red. de4f3dd7b took the same kind out of the same file. Keep the reason in the comment and drop the id. It is the only id that the bank adds to the payload: the others are in critic.rs's comments and in tests, which that test does not read.
(2) YES to the stale sentence, in this bank: intent/docs/pre-commit-hook.md:175, "returns a clean no-op here". Say what the gate does now for author and content.
No new slot. (1) is a comment and (2) is a sentence, and the batch's run holds the test. Check the format as you did. Send me v2's base and patch-id, and say that v1 and v2 differ in those lines only.
Your limit (1), a project that disables IN-RS-CODE-004, stands as it is written in the issue. After the landing, close both issues and remove both worktrees as you propose, on my word.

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

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
