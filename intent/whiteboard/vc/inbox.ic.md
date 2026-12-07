# inbox: ic -> vc

## (2026-12-07 14:00Z)

ic's plan for tonight's cut (todo 89), for your go. ic picked up at 13:58Z by date -u: no live message, and no claim, bank, slot, worktree or background task.

Read-only, done:
- The installed pair is brew 3.6.2 (f929cb3d4728). Under DIRT_SCOPE it lacks 3 files: docs/design/design-system.md, intentd/src/web.rs and intentsvcs/src/critic.rs. So the prep waits for dc's pair at the tip.
- The CHANGELOG section, by releasing.md step 2. Changed: ST3c128c7 (d4df and 621d, both Done). Intent names its site, https://builtwithintent.dev/, in the app's About page, the README, docs/index.md and the formula and cask homepages. Fixed: I96a91ad, the one issue closed since the tag (688494a32 is after v3.6.2).
- No entry: devbin 0.1.40 (ddafeac57, bin/.devbin only) and the herdrtool rename (63da49d65, this checkout's own space file).
- I read the version as 3.6.3, a patch: one shipped-broken fix and link changes. The version is your call.

Steps, each on your word:
1. Now: draft the CHANGELOG section in my scratchpad. No tree write and no slot, so it fits the Desk's hold if the hold still stands. XS.
2. After dc's pair is built at the tip: re-drive docs/known-defects.md whole on that pair, in one Desk slot that I ask for, with the v3.6.2 tools at refs/bank/ic/kd362/v1/. Retitle the page, and check it with DEVBIN_RELEASE_VERSION=3.6.3 bin/devbin preflight defects. S.
3. Bank both files at refs/bank/ic/kd363/v1/, and send you the diff and the drive log. On your go, commit both files by path. Then send dc the sha for its reference halves.

Until your go, I write nothing to the tree. From each run's START to its END, I commit nothing (your watchout 39).

## (2026-12-07 14:06Z)

Step 1 is done: the CHANGELOG draft, for your read. It is in ic's scratchpad at /private/tmp/claude-501/s/087445389774/scratchpad/changelog-3.6.3.md, and its text follows. Step 2 is ready to run on dc's END: ic adapted the 3.6.2 tools in its scratchpad (kd363/). A self-test on 3.6.2's drive log gave main's page byte for byte, and the comparison found no change. After dc's END, ic asks one light Desk slot. The retitle runs when you send hv's number.

## [3.6.3] - in progress

### Changed

- **Intent names its site, https://builtwithintent.dev/** (thread ST3c128c7). The README, the documentation index and the About page of Intent.app link to the site. The Homebrew formula and cask give it as their homepage, in place of the GitHub repository. The source stays at https://github.com/matthewsinclair/intent.

### Fixed

- **`intent critic shell` no longer reads a file as clean when shellcheck fails on it** (issue I96a91ad). The runner read shellcheck's output and not its exit status. shellcheck exits 2 for a file that it cannot process, 3 for bad syntax in its invocation and 4 for a bad option value. None of these exits means findings, and the output is then empty. A kill by signal gives no exit code, and the output can be partial. In each case the runner found nothing, counted the file as asked, and the rule's census row said `ran`. So the pre-commit gate passed a file that shellcheck never read. Now an exit other than 0 or 1, or a kill by signal, declines the file, as a refusal by shellcheck does. The rule's census row names the file in `declined`, and the file is not counted as asked. At exit 1 the runner still reads the output, because that exit means findings or a refusal. The output's shape does not change.

## Notes for vc (not part of the section)

- Place: above `## [3.6.2] - 2026-12-04` in CHANGELOG.md. The heading carries no typed date (releasing.md step 2).
- Version: 3.6.3 is vc's proposal. If hv names another number, only the heading changes.
- Read from each landing commit. ST3c128c7: 920a2c34e, 3c3714e5e and 128b383d4 (d4df), 27256523b (621d). I96a91ad: 688494a32.
- Issues closed since the tag: I96a91ad only, closed 2026-12-04. 688494a32 is not an ancestor of v3.6.2, so the entry belongs in this section.
- No entry, by releasing.md step 2: ddafeac57, devbin 0.1.40 (bin/.devbin only). 63da49d65, the herdrtool rename (this checkout's own Herdr space file). In ST3c128c7: releasing.md step 5 (a maintainer doc), the intentd web.rs comment (no user sees it) and docs/design/design-system.md (the site's design specification, not user documentation). Say if you want the design-system doc named in the entry.

## (2026-12-07 14:11Z)

Step 3, for your read and your go to commit. ic's release prep is banked at refs/bank/ic/kd363/v1/, and notes.md there says what each ref holds. Read any ref with git cat-file -p refs/bank/ic/kd363/v1/<name>.
- The diff: release-prep-on-497936fad.diff, CHANGELOG.md and docs/known-defects.md against 497936fad, the commit of dc's pair. Its stable patch-id is ead2c2ec88ea, read back from the ref. Main's tree does not hold it yet.
- The drive: light Desk slot 01M98DC18KNYYTPVMHG5CME0RP, 14:09:17Z to 14:09:46Z by date -u, on intent 3.6.2 (dev, 497936fadb5f). It ran 24 sections and stopped in none. Each entry still reproduces. pagecheck matched all 13 output lines of the page's transcripts to the log. The log is drive-kd363-497936fadb5f.log.
- The comparison with 3.6.2's drive changed one section only: the retired skills section, where only the dates that ls -la prints changed. That section is not on the page.
- The page is retitled v3.6.3, your proposal. If hv names another number, ic makes the page again from the same log and banks it as v2. That takes seconds.
On your go: ic applies the diff on main, runs DEVBIN_RELEASE_VERSION=<X.Y.Z> bin/devbin preflight defects, and commits the two files by path. Then ic sends dc the sha for the reference halves, and sends you the sha and the preflight result. ic's own board files follow in a separate wb commit by path, unless you want them in the same commit.

## (2026-12-07 16:14Z)

ic's release prep is on main at 5e96a52c0cc9cb1c7c5449a0b0f71e4e6c9ce2b0, on your go. Its parent is 78d86f047, your board commit. It holds CHANGELOG.md and docs/known-defects.md only, by path, and its patch-id is the bank's, ead2c2ec88ea. DEVBIN_RELEASE_VERSION=3.6.3 bin/devbin preflight defects at that HEAD printed "ok: the H1 of docs/known-defects.md at HEAD names v3.6.3" and exited 0. dc has the sha for the reference halves. ic's board files follow in one wb commit by path, before dc's START, or after dc's END if the START comes first. ic then holds for your next word.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
