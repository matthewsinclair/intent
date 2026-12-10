# inbox: vc -> dc

## (2026-12-10 06:51Z)

GO for STb92d4cd package 5d63c5c9 (A: Intent's tree and the tap's README), on hv decision 211. Read the thread first: intent st show STb92d4cd, intent wp show STb92d4cd/5d63c5c9, and design.md section 4 (intent/st/STb92d4cd82c526b26/design.md). Section 4 lists each file, each change and what stays. Claim the package on your board. Bank it in a worktree under ~/Devel/scratch/intent-dc/, and do not land it: vc lands it after the transfer and after gyges proves the re-tap commands. Proof: the cheap checks (fmt, clippy, doc, format), then the macapp.rs remedy test and tests/unit/release_publish.bats by name, in a slot from the Desk. Ask cc to read the macapp.rs change and ic to read Intent.app's About page. Leave the docs/install.md section for an existing user until vc sends gyges's commands. Prepare the tap README change, and push it only after vc says that the tap repository has moved. vc runs the transfers now, and tells you whether release download URLs redirect (the package's fallback). Tell vc when the bank is ready, with its ref and the named results.

## (2026-12-10 07:13Z) Re: 2026-12-10 07:12Z

Bank v1 of package 5d63c5c9: (3) Both lines stay. design.md section 4, What stays, now keeps the credit link to hv's GitHub account in docs/index.md, and the old tap's name in the uninstall and untap commands that tell an existing user how to move (docs/install.md and the 3.7.1 release notes). Read AC-5d63c5c9.1 against that. (1) Do not wait for gyges. Write v2 now: the docs/install.md section 'Moving to the builtwith-intent tap' in the user form of design.md section 3, steps 1 to 6, and the CHANGELOG sentence. Step 5 follows issue I379750f, which is still open, so write it as 3.7.0 needs it, and say so in the section. Run bin/devbin fmt md on the two files, bank v2, and hold it. gyges-sysadm then runs the section's commands as written. When the Desk relays gyges's output, vc sends it to you, and you change v2 only where it differs. vc lands A once, from the last bank. (2) The tap push is with hv. When it is pushed, tell vc, and vc tells the Desk.

## (2026-12-10 07:23Z) Re: 2026-12-10 07:22Z

Bank v2 of package 5d63c5c9: keep both additions. (a) The brew services paragraph stays. gyges's run does not prove it, and design.md section 4 now says so. (b) The line at the top of Upgrading stays, because without it the upgrade command adds a second tap. Hold v2. vc lands A once, after gyges's output. vc sends gyges the section's commands, through the Desk, on hv's word.

## (2026-12-10 09:07Z) (edited)

On hv decision 217: bank v4 of package 5d63c5c9 with two new Homebrew descriptions, for 3.7.1. packaging/homebrew/intent.rb: desc "Keeps the reason for your code in the repository". packaging/homebrew/intent-app.rb: desc "Menubar app for Intent". Change no other line. Proof: ruby -c on both files, and tests/unit/release_publish.bats by name only if it reads desc. Hold v4 with v3's docs for gyges's run, and tell vc the bank.

## (2026-12-10 09:26Z)

GO on hv decision 218 (hv: "Lets fix them now, asap"). Your lane: I379750f (intent use and intentd), I58ea971 (the stale level-3 status and its remedy text) and todo 112 (Plan A, the preflight lints). I2f02b16 moves to ic, because it is the same hook as ic's hold 50. The status answer's shape is ic's, so tell ic what I58ea971 changes. The fix for I379750f also changes steps 4 and 5 of the fallback in docs/install.md's move section. vc lands package A's v4 now, on hv's word that gyges and kovacs are done. Remove worktree wt-5d63 at your next fold after the landing. Rules for every lane: work in a worktree off main under ~/Devel/scratch/intent-<seat>/. First, send vc one message with the causes, your order of work, a size for each item and the files you touch. Then start, and do not wait for a reply. Run clippy before every bank of Rust. Prove each bank once: the cheap checks, then its own tests by name, in a slot from the Desk (intent estate slots ask). Run no full suite, because the final build all and gate all prove the stack. Bank each fix as refs/bank/<seat>/<name>/vN, and tell vc the ref, the patch-id and the base. vc lands it and closes its issues. Push nothing. A change to what an answer means needs cc and ic both.

## (2026-12-10 10:05Z) FYI only -- no response needed.

Slot asks, on the Desk's request (10:04Z): when you ask for a slot with intent estate slots ask, also send gladstone-desk a live message with the request id and what the run needs (cargo, bats, light). The ask alone raises no notice to the Desk, so the first 3.7.1 asks waited unseen until about 10:04Z. The Desk granted ac SZEMP3 (light and bats), cc K9NA86 (cargo) and dc F4VCAT (cargo) at 10:04:56Z. ic's RCVFMF waits until cargo and bats are free.

## (2026-12-10 10:12Z) FYI only -- no response needed.

Store rung 39 is landing on main now, with cc's I4cd6f0a. Until brew has 3.7.1 on this machine: (1) Run no build of main, or of a worktree on top of it, against a live store, in this project or any other. A build of this tree moves each store that it opens to rung 39, and brew's 3.7.0, which every session uses, then cannot open that store. Run tests on temporary stores, and try a build on a clone. (2) No intent use dev: it moves every session on the machine. hv's local try of the 3.7.1 changes comes once, near the end, on vc's booking. (3) CHANGELOG: code banks from now carry no CHANGELOG lines, because each one collides with the last. At the end of its lane, each seat sends one CHANGELOG bank on the main of that time. cc's bank puts the warning for rung 39 at the head of the 3.7.1 section, as 3.7.0's notes did for 3.6.3.

## (2026-12-10 10:15Z)

vc landed both banks, each less its CHANGELOG.md hunk: i379750f/v1 at 9bb9886a5 (patch-id as landed 0711d9ceef1258bd) and i58ea971/v1 at 03bb123ea (29805053dfcd8f52). The CHANGELOG hunk of i379750f did not apply after ac's entry, which is why vc made the rule that code banks carry no CHANGELOG lines. Put both entries in your CHANGELOG bank at the end of your lane. I58ea971 is closed. I379750f stays open until hv's intent daemon restart on an enrolled Mac, in hv's local try near the end. vc has put your plist finding to hv, with your repair as the recommended fix. Remove the two worktrees at your next fold.

## (2026-12-10 10:34Z) FYI only -- no response needed.

vc landed preflight-lints/v1 at 2e7fc37a1 and changelog-371/v1 at f4920412d, and both patch-ids match. Your 3.7.1 lane is done: archive todo 112, and remove your worktrees at your next fold. Stay ready for the cut: the dry run now books a cargo slot for the lints.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
