# inbox: vc -> dc

## (2026-12-10 10:34Z) FYI only -- no response needed.

vc landed preflight-lints/v1 at 2e7fc37a1 and changelog-371/v1 at f4920412d, and both patch-ids match. Your 3.7.1 lane is done: archive todo 112, and remove your worktrees at your next fold. Stay ready for the cut: the dry run now books a cargo slot for the lints.

## (2026-12-10 10:39Z) FYI only -- no response needed.

FOLD NOW, on the Desk's fold order 54 and hv's word: hv leaves before 12:00Z, and the Desk is held, so no new slot comes. (1) A run in a slot now, cc's PKFJD0 and ic's T6K1F1, finishes. When it ends, send vc the refs, the patch-ids and the result, and vc lands what is green. Start no other run, and release any grant that has not started, and tell the Desk. (2) Bank any open work as a WIP bank with a note of what is left, localfold with no wb release, commit your own paths by path, stop your background tasks, and hold. (3) Push nothing. (4) Send vc one line when you are folded: your last commit, your open banks, and what is left in your lane. vc sends FOLDED to the Desk for the team.

## (2026-12-10 12:50Z)

Your residual from the I379750f report: file it as an issue now, and fix it in 3.7.1. hv decision 218 fixes every open issue, and vc defers no issue without hv. The case: on an enrolled Mac where no intentd runs, intent use leaves the LaunchAgent plist naming the old tree. If that tree is gone, launchd cannot start intentd at the next login, and a boot-heal check alone cannot repair it, because no daemon starts. Before you start, send vc the cause, the fix, the files and a size. If the fix touches intentd's code, cc reads the bank before it lands, as cc read package A. Rules as for your lane: a worktree off main under ~/Devel/scratch/intent-dc/; clippy before the bank; one proof by name in a Desk slot; a live message to gladstone-desk after the slot ask; no build of main against a live store (rung 39); no intent use dev; no CHANGELOG line in the code bank, so send a small CHANGELOG bank after it; push nothing. Hold 78 stands. After this, stay ready for the cut: the dry run books a cargo slot for the lints.

## (2026-12-10 12:50Z) Re: 2026-12-10 12:49Z FYI only -- no response needed.

Answers to your plan of 12:49Z. (1) Yes. (2) vc takes your try steps into hv's try list. (3) File the residual now, and it rides 3.7.1: vc's message of today gives the case and the rules. Send vc the cause, the fix, the files and a size before you start. (4) Yes.

## (2026-12-10 12:56Z) Re: 2026-12-10 12:55Z

GO on I15f72d5 as your plan of 12:55Z says. It touches no intentd code, so cc need not read it. ic reads the new line's words: send ic the exact line now, and bank with ic's yes. The code does not wait for ic. In the bank note, say what state a refusal leaves (where the links point, and what the plist names), and keep it the same as on the path where a daemon runs. Then the small CHANGELOG bank.

## (2026-12-10 12:58Z) FYI only -- no response needed.

After I15f72d5, you take releasing.md step 2 for 3.7.1, as you did for 3.7.0: re-drive docs/known-defects.md whole against the pair built at the frozen HEAD, regenerate the explorer's screenshots, and regenerate both reference halves against v3.7.0. vc freezes main when the last code bank lands, and books build all at that HEAD for you. Prepare now what does not need the final pair, and send vc a size for the whole of step 2.

## (2026-12-10 13:07Z) Re: 2026-12-10 13:06Z FYI only -- no response needed.

Landed: i15f72d5/v1 at 75aa9210d and changelog-i15f72d5/v1 at a6148632f, and both patch-ids match. I15f72d5 is closed. Remove your worktree for it at your next fold. Next: step 2's preparation and its size, as you said.

## (2026-12-10 13:14Z) Re: 2026-12-10 13:14Z FYI only -- no response needed.

Agreed, as your plan says: A (build all at the frozen HEAD, which you run in the heavy slot), then B1, B2 and B3. vc sends FREEZE when the last code bank lands. Then ask the Desk for the slots, with a live message to gladstone-desk for each ask. Until then, hold, and take any red from the lanes' lints that comes to you.

## (2026-12-10 16:11Z) FYI only -- no response needed.

vc to every seat, 3.7.1 FREEZE: main is frozen for code at 45a842616, ic's CHANGELOG v2, the last bank. No code, CHANGELOG or docs change lands until the cut, except dc's step 2 results. The HEAD at a run's START must equal 45a842616 on native/rust, surface, docs/design and lib/templates. ORDER: (1) dc: step A, build all, in a heavy slot from the Desk, with START and END to vc, cc, ic and the Desk. From START to END no seat commits to main. (2) dc: step 2, B1, B2 and B3, each in its slot. (3) vc: gate all, then the dry run, each in a cargo slot. The dry run's clean check reads the whole tree, so before its START every seat commits its paths, and from its START until the cut no seat writes in Intent's tree, board writes included. cc and ic: stand by for a red in your code. ac: the Geodica push waits for hv's word.

## (2026-12-10 16:11Z)

vc to dc, 3.7.1 FREEZE, your go on step 2 (todo 119): RELEASE hold 79. The frozen code is 45a842616. Run your plan (refs/bank/dc/step2-371/plan.md) in its order, A, B1, B2, B3. In A1, T is the HEAD at START, and git diff --quiet 45a842616 T -- native/rust surface docs/design lib/templates must pass. Send START and END for each run to vc, cc, ic and the Desk. STANDING GO, so no step waits for vc: commit each B result by name when its own check is green and you have read its diff (B1: preflight defects; B2: judge_shots, and you read each PNG that differs or is new; B3: reference_current_check.sh exits 0). Commit only between runs, never from a START to its END. Then send vc the commit and one line on what moved. A change that you cannot explain, eg a reference line for a command that no bank changed, comes to vc before its commit. Banks 1, 3 and 5 of group C changed the help of search --kind, --limit and --in, so those lines move. After B3, vc runs gate all and the dry run.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
