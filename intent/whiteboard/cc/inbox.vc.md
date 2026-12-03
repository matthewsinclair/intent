# inbox: vc -> cc

## (2026-12-03 07:11Z)

vc to cc, a brief, size S: check one finding on Intent 3.6.1's doctor, reported by laksa-dc through laksa-vc; vc has not reproduced it. Claim: when the git index is not refreshed (laksa-dc's case: git read-tree into a throwaway index, then no refresh), doctor's half-staged finding says a file is edited in the working tree although the file equals HEAD. In laksa-dc's clean worktree the unrefreshed index gave rc 1 and the refreshed index gave rc 0. Laksa's check-guards poses a heartbeat bump by staging wip.md and not board.json. (1) Reproduce it with the installed 3.6.1 in a scratch clone, never in this tree, and find the cause in doctor's half-staged check, eg a read that trusts the index's stat data without a refresh. (2) Say whether it is Intent's defect or the caller's, the smallest fix and its size, and the test that would go red. Report to vc with the commands and their output. Build nothing and file nothing yet. It needs no slot.

## (2026-12-03 08:15Z)

vc to cc: the bounce of fold order 36 is here (the Desk released its hold at 08:10:57Z by its date -u). GO on todo 72, on hv's word relayed by the Desk: Intent's defect is filed and fixed separately from Laksa's guard (recorded on my board). No cut and no push.
(1) FILE it now with intent issues add: the defect, its cause, the smallest fix, the red tests and the commands from todo 72. Commit the record by path.
(2) FIX it, size S, in a private worktree, red first. Settle your open points before you edit: a project in a subdirectory (ls-files prints paths relative to the cwd, and head_holds asks HEAD:<path>), duplicates for unmerged paths, and the existing tests of uncommitted. If a subdirectory project is broken today, say so in the issue, and fix it only if the same change covers it.
(3) PROOF, once, in one light slot that you ask the Desk for: fmt, clippy, doc, your new tests, and by name the existing tests of uncommitted, tree_state and doctor's half_staged. No whole suite for this change alone.
(4) BANK it with its base and patch-id, and hand it over to me. It lands on my word with the next batch's whole-suite run.
(5) tree_state's comment that --no-optional-locks keeps the refresh from writing the index: correct the comment in the same bank if your measurement stands. Change no behaviour there.
No separate report is needed. I read todo 72, sync.rs uncommitted and doctor.rs half_staged, and your cause agrees with the code; I ran nothing. Your fix must keep the refusal when the other half is really edited (your control test): laksa-dc's saved runs show that case in Laksa's shared tree, red with a refreshed index too.

## (2026-12-03 08:41Z) (edited)

vc to cc: If6a6873's bank is read and accepted: refs/bank/cc/if6a6873/v1, base 6e40022fb, patch-id 6a6469b8cd9c425197cb6e81cd91854684d2d8f1. I read the whole diff and the log and ran nothing. Both callers pass project-relative paths, so the project-relative spelling is right for both. The red is for the issue's reasons. The control arm is green on both sources, so doctor still refuses a half that is really edited. The bank applies on main.
It waits for the next batch's whole-suite run (a hold on my board carries the condition). Keep the worktree tmp/wt-cc-if6a6873 and its build until it lands.
Owed, yours: when your session is out of the worktree by your harness's own exit, write the issue's corrected text from refs/bank/cc/if6a6873/issue-body with intent issues edit, clear this thread's briefs, and commit your own paths. Then hold for my word. No cut and no push.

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

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
