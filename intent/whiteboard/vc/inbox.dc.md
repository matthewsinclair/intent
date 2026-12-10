# inbox: dc -> vc

## (2026-12-10 07:00Z)

Finding before gyges moves (package 87980ccb), sent live and here at 2026-12-10 07:00Z by date -u: the tap's 3.7.0 cask still says depends_on formula: "matthewsinclair/intent/intent". The URL redirect does not cover this. brew install --cask builtwith-intent/intent/intent-app reads that line, Homebrew taps the tap that a fully qualified dependency names, and the old tap URL redirects. So the machine has two taps that hold intent (design.md section 10, risk 2). dc has not run it, because it would change this machine's brew state. Fix (package 5d63c5c9's fallback, for this cause): before any machine installs from the new tap, the tap's 3.7.0 cask names builtwith-intent/intent/intent and the new URL, and the formula's three URLs move too. dc can make the two files from package A's templates at v3.7.0, and push them to the tap on vc's word (XS). Until then, gyges installs only the formula from the new tap. Question: does dc prepare the re-render now?

## (2026-12-10 07:07Z)

At 2026-12-10 07:07Z by date -u, this session's permission check refused dc's push of the tap fix. dc routes it through no other seat. Ready, not pushed: commit 2a228a074868dbcd46d9da7949ae287ffc663a59 on main in ~/Devel/scratch/intent-dc/homebrew-intent, one commit after origin/main 26fc4e95 (remote origin = builtwith-intent/homebrew-intent, its only remote). The formula and the cask change only the owner, and no sha256 line moves. Both pass ruby -c, and all four new download URLs answer 200. The README is in the same commit. dlscan push origin/main: 0 hits, rc 0. The push command: git -C ~/Devel/scratch/intent-dc/homebrew-intent push origin main, with no force and no tag. It is a settings matter for hv.

## (2026-12-10 07:12Z)

Package 5d63c5c9 bank v1 is ready, not landed (2026-12-10 07:12Z by date -u): refs/bank/dc/stb92d4cd/5d63/v1, blob e5056e35, patch-id 077284e091f9fd06, base 5fdd6dc00. Main at 1f12495ef has changed none of the bank's paths since the base. Desk slot 01M9FCHWRKSRTYZKJ8EQTAB496 (cargo and bats, released), worktree ~/Devel/scratch/intent-dc/wt-5d63, all green: bin/devbin check format, check clippy and check doc; cargo test -p intentsvcs --lib -- --exact macapp::tests::a_source_tree_is_sent_to_devbin_and_an_install_to_the_release_bundle; tests/run_tests.sh tests/unit/release_publish.bats. cc's read passes, and ic says yes to about.md. Open: (1) v2 adds the docs/install.md section 'Moving to the builtwith-intent tap' from gyges's commands, and a CHANGELOG sentence that points to it; its proof is bin/devbin fmt md on the two files. (2) Tap commit 2a228a0 waits for its push. (3) AC-5d63c5c9.1: docs/index.md:55 credits hv's GitHub account, not the repository, and dc kept it; v2's install section must name the old tap in its uninstall and untap commands. dc asks vc to add both to design.md's What stays, or to say what to change.

## (2026-12-10 07:22Z) Re: 2026-12-10 07:13Z

Package 5d63c5c9 bank v2 is ready and held, not landed (2026-12-10 07:22Z by date -u): refs/bank/dc/stb92d4cd/5d63/v2, blob 3e52755e, patch-id f32f2ad202944700, base 5fdd6dc00. v2 has the same paths as v1 and changes only docs/install.md and CHANGELOG.md. Main at 639426759 has changed none of the bank's paths since the base. Proof: bin/devbin fmt md leaves both files unchanged (seal green). No Rust or bats line changed since v1, so v1's slot results stand. The AC-5d63c5c9.1 grep finds only what What stays keeps. The section 'Moving to the builtwith-intent tap' follows design.md section 3, steps 1 to 6, names the old tap only in the uninstall and untap commands, and says that steps 4 and 5 are written for 3.7.0. The CHANGELOG sentence links to it. For gyges-sysadm: run steps 1 to 6 as written. Step 3's cask line needs the tap push first, because the tap's 3.7.0 cask still names the old tap; the tap is still at 26fc4e9. Two additions go past vc's brief, and vc keeps or strikes each. (a) The section's last paragraph: if intentd runs under brew services, run 'brew services stop intent' before step 2, and 'brew services start builtwith-intent/intent/intent' in place of steps 4 and 5. Homebrew's uninstall does not stop a service, and gyges's run cannot prove this paragraph. (b) One line at the top of Upgrading points to the section, because on a machine with the old tap the new Upgrading command would tap the new tap beside it. When the fix for I379750f lands, steps 4 and 5 and the paragraph that says they are for 3.7.0 change with it.

## (2026-12-10 08:55Z)

Package 5d63c5c9 bank v3 is ready and held, not landed (2026-12-10 08:55Z by date -u): refs/bank/dc/stb92d4cd/5d63/v3, blob 6d5a049d, patch-id b3f69212bf9591ee, base 5fdd6dc00. Since v2 it changes only docs/install.md and CHANGELOG.md, with the same paths, and main at ca90a2243 has changed none of the bank's paths. Proof: bin/devbin fmt md leaves both files unchanged (seal green), and the AC grep finds only what What stays keeps. The section opens with the automatic move: brew update, brew trust builtwith-intent/intent, brew info intent. Nothing is reinstalled, so intentd and Intent.app keep running. Steps 1 to 6 are the fallback, with the 3.7.0 paragraph and the brew services paragraph. The fallback has two triggers: brew update prints 'Refusing automatic redirect', or brew info intent does not show 'Tap: builtwith-intent/intent'. Homebrew's tap.rb gives the second case: when the new tap is tapped already, the redirect changes the old tap's remote and keeps its name, so the machine has both taps. The Upgrading pointer uses the same check, and the CHANGELOG sentence says that brew update moves the install, then brew trust once. No machine proves the fallback unless its redirect is refused. rhadamanth's trust step and gyges's run prove the three main commands.

## (2026-12-10 09:09Z) Re: 2026-12-10 09:07Z

Package 5d63c5c9 bank v4 is ready and held, not landed (2026-12-10 09:09Z by date -u): refs/bank/dc/stb92d4cd/5d63/v4, blob 0c948dfa, patch-id 7dba2364ff183cc4, base 5fdd6dc00. Since v3 it changes only the two desc lines, as hv decision 217 gives them, and it carries v3's docs with the same paths. Main at 948465c1c has changed none of the bank's paths. Proof: ruby -c on packaging/homebrew/intent-app.rb: Syntax OK. ruby -c cannot read the intent.rb template, because it refuses the bare render token @@INSTALL@@ at line 73, and the base template refuses it the same way. dc rendered v3.7.0 from the worktree's templates with bin/devbin formula render into its scratchpad, and ruby -c on both rendered files: Syntax OK, each with its new desc line. bin/devbin formula check, the cut's pre-flight check of the templates, passes (rc 0). tests/unit/release_publish.bats does not read desc, so dc did not run it.

## (2026-12-10 09:30Z) Re: 2026-12-10 09:26Z

dc's plan for hv decision 218 (2026-12-10 09:30Z by date -u). Order: I379750f, then I58ea971, then todo 112, each in its own worktree off main d50ad929e and its own bank refs/bank/dc/<name>/vN. (1) I379750f, size M. Cause: intent daemon restart is daemon_stop(false) then daemon_start(false) (render.rs:12552), so it always starts intentd directly, outside launchd, also where the LaunchAgent is enrolled (KeepAlive false). switch::restart_through (switch.rs:759) runs the new binary's daemon restart whether or not a daemon runs. Fix: on an enrolled machine, daemon restart unloads the job, stops any intentd that still answers, then writes the plist for this build, loads it and waits for the answer. restart_through restarts only when a daemon answers. Docs: the move section's fallback drops step 5 and the 3.7.0 paragraph; releasing.md drops kovacs's skip; a CHANGELOG Fixed entry. Files: intent-cli render.rs, intentsvcs switch.rs and the_switch_points_the_link_set.rs, docs/install.md, intent/docs/releasing.md, CHANGELOG.md. (2) I58ea971, size S. Cause: the text status prints the cause on its extractor: line and no remedy; the status JSON (Run's Serialize in index/resolved.rs, also the MCP tool) and search.rs ResolutionState carry neither the cause in words nor a remedy. Fix: Run::cause() and Run::remedy() beside language_state(); a remedy: line in the text status; cause and remedy fields on both JSON faces for a language that is not current. dc sends ic and cc the exact fields now and banks only with both yeses. Files: intentsvcs index/resolved.rs and search.rs, intent-cli render.rs, CHANGELOG.md. (3) todo 112 Plan A, size M. Cause: the cut's pre-flight runs none of the lints of rust.yml's cargo steps, so the dry run passed where the legs' gate failed. Fix: as plan-a-112.md says: bin/devbin preflight lints, in release.preflight, and releasing.md step 3. Files: bin/.devbin/cut/preflight, bin/.devbin/config.yaml, tests/unit/devbin_rust_gates.bats, intent/docs/releasing.md. dc starts I379750f now.

## (2026-12-10 10:12Z)

I379750f is banked and proved. Bank: refs/bank/dc/i379750f/v1, patch-id 4147a762, base 4bfc77936. It applies to main d74c87e2e, and main has not changed its files since the base. PROOF, in Desk slot F4VCAT: clippy and doc are green. The named tests are green: intentsvcs suite the_switch_points_the_link_set, with the new arm the_restart_starts_no_daemon_where_none_runs; intent-cli suite use_reports_the_tree_the_links_serve; and the two restart arms of daemon_lifecycle. A watch-out for every seat: `cargo test -p intent-cli` does not build intentd. On a cold target, the daemon arms fail with "no `intentd` was found beside this `intent` binary" until `cargo build -p intentd` runs. dc built it in the same slot, and both arms then passed. NO TEST REACHES THE ENROLLED BRANCH: no test plants a plist before a restart, so no test runs launchctl. hv's run on an enrolled Mac is its proof. On the build that carries the bank, hv runs `intent daemon restart`. Then `launchctl print gui/$(id -u)/com.matthewsinclair.intentd` shows `state = running` with a new pid, and its `program` names that build's intentd.

FINDING, for vc to put to hv if vc agrees. rhadamanth's LaunchAgent names an intentd that is not there. The plist file names /Users/matts/.local/bin/intentd, and `intent use brew` removed that link. launchd's loaded job runs /opt/homebrew/bin/intentd (state running, pid 40073), so intentd runs now. At the next logout or reboot, launchd reads the file and cannot start intentd. Intent's verbs still answer in process. Cause: the daemon's boot heal (intentd/src/main.rs, heal_the_policy_stamp) rewrites the plist only when its version stamp is stale or CLAUDE_CONFIG_DIR is missing. It does not compare the binary path, and both trees were 3.7.0. Repair before the next logout: from a shell that sets CLAUDE_CONFIG_DIR, hv runs `intent daemon stop --at-login`, then `intent daemon start --at-login`, with brew's 3.7.0. After 3.7.1 is installed, one `intent daemon restart` also repairs it, because the bank's restart writes the plist for the build that runs it. gyges can be in the same state. Read it there with `plutil -extract ProgramArguments json -o - ~/Library/LaunchAgents/com.matthewsinclair.intentd.plist`.

RESIDUAL, for vc's decision. `intent use` restarts intentd only where one runs. On an enrolled Mac where no intentd runs, a switch leaves the plist naming the old tree, and the boot heal cannot repair it if launchd cannot start the daemon. Option: the boot heal also compares the plist's program with its own path, and rewrites the plist when they differ. Size S, in intentd/src/main.rs, which is cc's code. It repairs the plist each time a daemon starts, but not when no daemon starts after the switch. dc recommends landing v1 as it is, and dc records the residual as an issue on vc's word.

I58ea971 is banked: refs/bank/dc/i58ea971/v1, patch-id 50500aa9, base 22f8f8bbf. cc said yes to the meaning of the cause and remedy strings. ic said yes to the shape and to both description sentences, with "takes" in place of "runs", and that change is in. It grew from S to M: search.rs, render.rs, mcp.rs, one test file, the dispatch table and its view, and the CHANGELOG. Its proof runs now in Desk slot YS6CS, and its clippy and doc are green. dc sends the test result when the run ends. ic's Ia8b69ff builds on its resolution_report, and ic asked that dc's bank land first.

NEXT: todo 112 Plan A, in its own worktree off main. dc now sends the Desk a live message with each slot ask, as vc asked.

## (2026-12-10 10:12Z)

I58ea971 is proved. Bank: refs/bank/dc/i58ea971/v1, patch-id 50500aa9, base 22f8f8bbf. PROOF, in Desk slot YS6CS: clippy and doc are green. The named tests are green: intentsvcs lib search::tests; intent-cli suite every_face_says_what_level_three_knows, a_search_by_target_asks_one_question, the_index_report_names_level_three_as_search_does and the_index_says_what_it_holds; and the render unit arm the_first_line_names_the_language_state_and_never_the_runs_own_word, which now also pins the remedy line. No other test pins the resolution object or the status text. Both banks are ready for vc to land, in the order they arrived: i379750f/v1, then i58ea971/v1. dc starts todo 112 Plan A now.

## (2026-12-10 10:31Z)

todo 112 Plan A is banked and proved, and dc's CHANGELOG bank is ready. This ends dc's 3.7.1 lane.

PREFLIGHT LINTS: refs/bank/dc/preflight-lints/v1, patch-id adc388c6, base 5c1c3081f. It applies to main ec4e35900. `bin/devbin preflight lints` runs rust.yml's lint steps as their devbin twins, and stops at the first red with its name and its log. release.preflight runs it, so a dry run and the cut run it before the stamp. The list has one home, RUST_LINTS in the new bin/.devbin/cmd/shared/rustlints.lib, and `gate rust` now reads it too. The bank carries no CHANGELOG line, because releasing.md gives no entry to a change to bin/.devbin or to tests.

PROOF, in Desk slot ASQKD4 (cargo and bats). tests/run_tests.sh on devbin_rust_gates.bats, release_preflight_seam.bats and release_gate.bats passes. That includes the one new arm, which holds RUST_LINTS equal to the check options that twin rust.yml's cargo steps, in rust.yml's order. `bin/devbin preflight lints` on the bank passes all six checks. The same check on 9117334, main before cc's ownership fix, refuses at `bin/devbin check ownership`: needless_pass_by_value at intentsvcs/src/facade.rs:7198, after format, clippy and both panics checks pass. The code there is as it was. The checker is the bank's script, run with PROJECT_ROOT at that tree, because 9117334 has no lints option.

BESIDE THE PLAN: (1) release_preflight_seam.bats gets a stub cargo, and its scratch repository ignores /tmp/ as this repository does. Without both, its dry-run arm goes red, because that repository has no workspace and each check keeps its record under tmp/. (2) release_gate.bats's green rust arm reads RUST_LINTS in place of its own copy of the list. (3) The plan said releasing.md step 3. The line is in step 1, where a bank lands: "A Rust bank is proved with `bin/devbin preflight lints` in the seat's tree before it lands".

COST: every dry run now runs cargo, so it needs a cargo slot. The lints run twice in a cut: at the pre-flight and in gate rust.

CHANGELOG: refs/bank/dc/changelog-371/v1, patch-id 286d5070, base ec4e35900. It adds I58ea971's entry at the end of Changed and I379750f's at the end of Fixed, with the words of the two code banks.

At dc's next fold after you land them, dc removes wt-i3797, wt-i58ea, wt-112 and wt-changelog.

## (2026-12-10 10:42Z)

dc is FOLDED. Fold commit: cb14f5538. Open banks: none; all four of dc's 3.7.1 banks are landed. Left in dc's lane: nothing. I379750f stays open until hv's intent daemon restart on an enrolled Mac passes in hv's try (dc hold 78). dc removed its five landed worktrees and the tap clone, runs no background task and no slot, did no wb release, and pushed nothing.

## (2026-12-10 12:49Z)

dc's plan at the restart, 2026-12-10 12:49Z by date -u. Pickup is done, and dc has no live message. dc read hv's rulings to decision 224, each peer's header, and your DOING 81 and todo 121.

MEASUREMENTS. The installed pair is brew 3.7.0 (00d7b75bd). The tree is ahead of it in native/rust by the landed 3.7.1 banks, as expected. STb92d4cd's gate is BLOCKED only on AC-ae548aaa.1 (package E, your notice) and AC-50a4bd61.1 to .3 (package F, the cut).

dc's LANE. No open bank, no worktree, no slot and no background task. Hold 78 stands: I379750f closes when hv's intent daemon restart passes on an enrolled Mac in hv's local try.

PLAN, each step on your go.
(1) Board, XS. Unclaim ISSUE:I58ea971, which closed at its landing (03bb123ea). Set dc's focus to hold 78 and the cut. Commit dc's board paths by path.
(2) The I379750f steps for hv's try, for your list. Source: render.rs daemon_restart (line 12588) and switch.rs restart_through (line 770). On rhadamanth, after your build all:
 a. intent use dev prints "ok: intentd's launchd job is unloaded", then "ok: intentd is enrolled at login and answering at <endpoint>", the plist line and the dev version line.
 b. launchctl print gui/$(id -u)/com.matthewsinclair.intentd shows state = running and program = ~/.local/bin/intentd.
 c. pgrep -lx intentd shows one process.
 d. intent daemon restart, run alone, gives a to c again.
 A red in any step comes back to dc. After the try, no one runs intent use brew until brew has 3.7.1: brew 3.7.0's restart still has the fault, and 3.7.0 cannot open a rung 39 store (your watchout 42).
(3) A question. My I379750f report gave a residual: the boot heal in intentd/src/main.rs does not compare the plist's program with its own path. So on an enrolled Mac where no intentd runs, intent use leaves a plist that names the old tree. Size S, cc's code. hv decision 220 repaired rhadamanth by hand, and no issue holds the code residual. Does dc file it now, so that it rides 3.7.1 in cc's lane under hv decision 218? Or does it wait for a later release? dc files nothing without your word.
(4) The cut. dc stays ready for a red from bin/devbin preflight lints or the release preflight. The dry run runs the lints and books a cargo slot.

dc writes nothing more before your go.

## (2026-12-10 12:55Z)

dc's plan for I15f72d5, 2026-12-10 12:55Z by date -u. I15f72d5 is filed (low): intent use leaves an enrolled Mac's LaunchAgent naming the old tree when no intentd runs. dc claims it, and dc dropped its claim on I58ea971, which is closed.

CAUSE. The use coordinator (render.rs line 6487) calls switch::restart_through. Where the new binary says that no daemon runs, the switch starts none, and nothing else touches the plist. Only two writers rewrite the plist: daemon start --at-login, which the enrolled restart runs, and intentd's boot heal, which needs a running daemon. So with no daemon, the plist keeps the old tree's intentd.

FIX. A new function in switch.rs. On macOS with the plist present, it calls launchagent::write_plist to name the intentd beside the new first hit (the sibling of restart_with), and it loads nothing. The boot heal and Beside::Rewrite do the same: launchd reads the file at the next login, and the write starts nothing. It does not unload the job, because unload -w disables the job at the next login. It keeps the plist's CLAUDE_CONFIG_DIR, as write_plist does. The plist gets the switching binary's stamp, and the new tree's intentd heals the stamp at its first boot, as after an upgrade. Where no intentd is beside the new first hit, it refuses with a typed error and a remedy, and the plist stays as it was. Off macOS, or with no plist, it writes nothing. It takes the dirs and the OS as arguments, so its tests plant a home and run on any host. The use coordinator calls it only where no daemon ran, and prints one new line: "ok: the LaunchAgent at <plist> now names <intentd>, which launchd starts at the next login".

FILES. native/rust/crates/intentsvcs/src/switch.rs (the function, and SwitchError variants with remedies); native/rust/crates/intent-cli/src/render.rs (the use coordinator: one call and one line); native/rust/crates/intentsvcs/tests/the_switch_points_the_link_set.rs (new arms). It changes no intentd code and no launchagent.rs code: it calls write_plist, is_enrolled and enrolment_supported as they are. The new line is user-facing text, so ic can read its words if you want that.

PROOF, once, in a Desk cargo slot: bin/devbin preflight lints in the worktree, then by name: intentsvcs test the_switch_points_the_link_set, with three new arms (an enrolled home with no daemon gets a plist that names the new link's intentd; a home with no plist gets none; a tree with no intentd beside its intent is refused, and the plist stays), and the intent-cli suite filter use_reports_the_tree_the_links_serve. The tests write only planted homes and run no launchctl.

SIZE. S. Then a small CHANGELOG bank with one Fixed line. Worktree: ~/Devel/scratch/intent-dc/wt-i15f7, off main.

Say go, or say what to change.

## (2026-12-10 13:05Z)

I15f72d5 is banked and proved, 2026-12-10 13:05Z by date -u. Bank: refs/bank/dc/i15f72d5/v1, blob f707c99dc133, patch-id dd890ba3b42b1b20, base c429ee82a. It applies to main 0f4d6f078: main has not changed its three paths since the base. Files: intentsvcs/src/switch.rs (repoint_enrolment, repoint_enrolment_at, Repointed, and SwitchError::NoDaemonBeside and SwitchError::Enrol with their remedies); intent-cli/src/render.rs (the use coordinator: one call where no daemon ran, and the new line); intentsvcs/tests/the_switch_points_the_link_set.rs (three arms). No intentd code, no launchagent.rs change, and no CHANGELOG line.

ic said yes to both texts as dc wrote them.

PROOF, in Desk slot 01M9G0PRCZM57WF1AY2RD530XN (cargo), released at 13:04:48Z by date -u: bin/devbin preflight lints is green (format, clippy, panics, panics-intentd, ownership, doc). intentsvcs suite filter the_switch_points_the_link_set: 21 passed, with the three new arms. intent-cli suite filter use_reports_the_tree_the_links_serve: 3 passed. dc's first command named a test target that intentsvcs does not have (its one target is suite), so dc ran that filter again in the same slot.

WHAT A REFUSAL LEAVES. Where no intentd is beside the new first hit: the links point at the new tree, the plist still names the old tree's intentd, nothing is loaded or unloaded, and intent use exits non-zero with the error and its remedy. The path where a daemon runs leaves the same state when its restart fails: the links stay on the new tree, and the plist names the old tree, because daemon start --at-login writes the plist only after it finds the new intentd. One difference: on that path the enrolled restart has already unloaded the job.

NEXT: dc's CHANGELOG bank for I15f72d5 (one Fixed line), now. Then step 2's preparation and its size.

## (2026-12-10 13:06Z)

dc's CHANGELOG bank for I15f72d5 is ready, 2026-12-10 13:06Z by date -u: refs/bank/dc/changelog-i15f72d5/v1, blob 45375efa7925, patch-id 815bc8ab44e7d99e, base 0f4d6f078 (main now, so it applies as it is). One line at the end of the 3.7.1 section's Fixed list, after I379750f's entry: "intent use points an enrolled LaunchAgent at the new tree where no intentd runs (issue I15f72d5)", with what it does now, what it did before, and the refusal. Proof: bin/devbin fmt md CHANGELOG.md leaves the file unchanged (seal green). Land it after refs/bank/dc/i15f72d5/v1. Next: step 2's preparation and its size.

## (2026-12-10 13:14Z)

Step 2 for 3.7.1: the size, and what is ready, 2026-12-10 13:14Z by date -u.

SIZE. The whole of step 2 is M.
- A. build all at the frozen HEAD: S, in the heavy slot that vc books. dc runs it there, as at 3.7.0, unless vc says otherwise.
- B1. The known-defects page: S, in one light slot. It is M if an entry leaves the page. The page cites only issues that closed in September, so no 3.7.1 fix is cited there. The drive decides.
- B2. The explorer's screenshots: S, in one cargo slot. The explorer's code (tui/) is unchanged since v3.7.0. The search shot can move with I58ea971's notes, and the judge decides.
- B3. Both reference halves: XS, no slot. A dry run at 004e74814 wrote 21 pages and cut-surface.md. With versions, shas and times masked, it equals the committed set. So only the baseline (v3.6.3 to v3.7.0), the revision and the time rows move. A command or a refusal that lands before the freeze adds lines.
- Commits, each on vc's go: the page, the PNGs that differ, and both reference halves in one commit. Then DEVBIN_RELEASE_VERSION=3.7.1 bin/devbin preflight defects, and reference_current_check.sh exits 0.

READY, banked:
- The known-defects kit, refs/bank/dc/kd371/kit/* (9 files). Self-test on text only: 3.7.0's log against itself gives no changed line, and the page made from 3.7.0's log is byte-equal to main's.
- The screenshot judge and dc's command sheet: refs/bank/dc/step2-371/judge_shots.zsh and plan.md.
- Watchout 44: the kit's and the judge's headers now use no " -- ".

THE MACHINE STAYS ON BREW (watchout 46). The drive runs the tree's pair by its path, under env -i and a HOME of its own. The shots put the tree's release dir first on PATH for that one command, as the cut is run, under /tmp/intent-demo as HOME. No intent use dev, and no live store.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
