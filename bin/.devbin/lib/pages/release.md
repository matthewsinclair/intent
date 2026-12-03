    bin/devbin release <vX.Y.Z|--patch|--minor|--major> [--dry-run] [--yes]
    bin/devbin release status <vX.Y.Z>
    bin/devbin release notes [--body <vX.Y.Z>]
    bin/devbin release check
    bin/devbin release attach <vX.Y.Z> [--from <dir>]
    bin/devbin release snapshot <vX.Y.Z | --commit <rev>> <new-dir> [--no-parent]
    bin/devbin release gates [--rerun] [--keep-going] [--only <gate>]... [--leg <host> [--undeclared] [--at <sha>]]
    bin/devbin release target [--ref <ref>]

Cut a release: confirm once, then stamp, commit, run every leg (the gates, here and on each host release.legs names, the macOS stage where it is declared, and the candidate's CI) under one wait loop, tag and push once all are green, make the release object, publish the formula where `release.formula` is true, and run `after:`, all under that one yes. `release` is opt-in: a project enables it with `commands.release.enabled: true` and declares how it releases in the `release:` block of `bin/.devbin/config.yaml`, where every key has a default. Every `release:` key is annotated in devbin's reference config, and `bin/devbin devbin` names where that file and devbin's releasing guide are.

`release.verbs` says which of these a project offers, every one by default: a project whose own command cuts its releases offers `check` and `attach` with the cut off. A verb it leaves out is refused, exit 2, and `release --help` shows only the verbs offered.

## The steps

    resolve      the version and the tag
    pre-flight   the branch, the tree, the version, the note, every remote, a macOS host with macos doctor green and the stage's paths ignored by git where the macOS stage is declared, formula check green where the formula built-in is enabled, a formula command where release.formula is true, release.assets.workflow in the commit, cargo on PATH where a Cargo.lock is synced, an existing tag's commit carrying the release,
                 gh signed in when the release object needs it, tmp/ ignored
                 by git; unless ci.query is -, the candidate's ref a branch
                 name git takes, and without release.publish.url a remote
                 naming the project's repository for the candidate and, with the built-in query, a
                 run of release.ci.workflow for its branch, started by its
                 push or by a dispatch (ci-state --fires: fires or dispatch); no gate in all that its platforms:
                 hold back on every leg; each host release.legs names that pre-flight reaches, gone
                 green since the previous release with HEAD's leg config
                 (release gates --leg <host> rehearses one); under
                 release.publish.url, no remote it pushes to naming the
                 publish repository, the snapshot list in the commit the cut stands on, and the
                 url's refs read
                 (Publishing a snapshot, below); then, while the tag is
                 absent, release.preflight's commands of the project's own,
                 every one run, in place, handed the release's target
                 (below); every refusal named in one run
    confirm      ask once, before the stamp, the commit or any leg runs, naming the tag, the release
                 commit, the candidate's push, the send to each host
                 release.legs names that pre-flight reached, the macOS stage's submission to Apple,
                 each remote's push, under release.publish.url the public
                 branch and tag, the object, its assets, the formula step where release.formula is true, and the after:
                 commands, which run under the same yes
    stamp        set the version, bring a Cargo.lock beside a Cargo.toml
                 version file in step through cargo metadata, refusing any
                 change but the crate's own version, run any derived:
                 commands, date the note, regenerate the notes views
    commit       the release commit, release: <tag>, with release.trailer's
                 lines as its second paragraph where they are declared
    legs         read by one wait loop: the declared gates on the release
                 commit (default: check all, test all), under one seal of
                 their own, already where a sealed green stands for it on
                 this platform; then the same gates on each host
                 release.legs names, one at a time, each once the leg
                 before it reads green, at the release commit there, their
                 seal copied back, a host pre-flight cannot reach named and
                 not run; beside the local gates, the macOS stage where
                 macos is enabled, app-sign and bin-sign, then app-notarize
                 and bin-notarize at once, under a seal of its own; and
                 from the start, unless ci.query is -, the candidate: the
                 release commit pushed to candidate/<tag> on the
                 repository's remote, or under release.publish.url the
                 release commit's snapshot, made first, pushed to
                 candidate/<tag> at the public repository, its run started
                 there by workflow_dispatch where ci-state --fires answers
                 dispatch, and its CI read by that ref; a red leg, or a leg other than the local
                 gates not green within ci.wait of its own start, stops the
                 run with nothing tagged and the candidate deleted
    tag          once every leg is green: every remote read again, a
                 change since the confirm stopping the run here; then an
                 annotated tag whose message is the note's body
    push         the release commit and the tag, to each remote in remotes:,
                 or to every remote git lists when none is declared, and
                 under release.publish.url the publish branch fast-forwarded
                 to the snapshot and the tag pushed at it, lightweight, each
                 read back after its push; then the candidate is deleted
    object       the release object -- made here (object: local, the
                 default), by the project's CI (object: ci), or none, under
                 release.publish.url on the public repository; under
                 object: local, then the assets assets.workflow's run built,
                 as release attach attaches them; then, where the macOS stage declares them, the binaries' archive through macos bin-publish and the app's zip through macos publish
    formula      where release.formula is true, and only once the object
                 step has succeeded: formula publish --pull under the
                 confirm step's yes, the formula pushed to its tap and this
                 machine's clone of the tap pulled; a failure stops the cut
                 here, the release standing, and after: does not run
    after        the declared after: commands, in order; the first that
                 fails stops the step, the release standing, and each
                 command after it is named as not run. The remedy prints
                 the failed command and each one not run as a line to run
                 by hand from the project root, handing it the release's
                 target and quoting each word

The push step reads each remote back after pushing to it, and a remote is slowest straight after a push, so a read that does not answer is asked again every 15 seconds for about 2 minutes, the bound the push itself has. A remote that answers without the release fails the step at once, as one that does not hold the release after the push. An answer that cannot be read here, such as a branch moved to a commit this checkout does not hold, fails it at once too, as a read that could not tell whether the remote holds the release, since no later ask can clear it. One that has not answered in that time fails it as a read that could not tell, never as a remote without the release: running the same command again reads it back.

Each step with a postcondition checks it first. Running the same command again after a failure therefore continues from where it stopped, and a step already done says `already`. A cut that stopped after its tag is resumed by naming the version: once the tag exists, `--patch` would name the NEXT version, so the summary prints the command to resume with. A dry run's prints the command to cut with.

A project with a `formula` command, devbin's built-in enabled or its own handler, publishes to Homebrew, and there a released cut ends on one more line, a note (a cut whose `after:` failed, or whose candidate would not go, ends on its remedy instead): once the tap has the tag, `brew upgrade <formula>`, then `<switch> brew` in this checkout when it is devbin's own or declares its tool in an `install:` block (a project that declares none has no link for `use` to point), after which `<link> --version` reads `<link> <version> (brew, <sha12>)` at the released version. `<switch>` is `install.switch`, or `bin/devbin use` where that is not declared. `<link>` is the first link in `install.links`, or the formula's name where none is declared. The switch among dev, opt and brew rests at brew, and this step puts the machine back there. The core runs no brew and points no link. The formula's name is `formula.name`, or `project.name` where that is not declared.

## CI green before the tag

Unless `release.ci.query` is `-`, the opt-out, the legs step pushes the release commit to its candidate ref, `release.publish.candidate` with `{tag}` filled in (default `candidate/{tag}`), on the remote that pushes to the project's repository, `release.repo` or the repository read from the remote it falls back to, each remote judged by where a push to it goes, its push urls where it has any, else all its urls, as configured: of the remotes `release.remotes` declares, in its order, then every other remote, the first that pushes to it on its own host, whatever the case, else the first that pushes to its OWNER/NAME on any host, an ssh host alias included; pre-flight refuses a cut where no remote pushes to it, and one where remotes push to its OWNER/NAME on more than one host and none on its own, naming each remote with each host and the repository's own host to point a push url at, since a mirror would take the candidate's push where CI never runs. Under `release.publish.url` the candidate is the release commit's snapshot instead, pushed to that ref at the public repository (Publishing a snapshot, below). The push comes first: one refused, or one that does not answer, stops the run before anything else starts. Where `ci-state --fires` answers `dispatch`, the cut then starts the workflow on the candidate's ref by `workflow_dispatch`, with no input, through the code `bin/devbin ci` uses (issue I811bd27); a dispatch that fails, or does not answer, stops the run there, as a refused push does. The query is then asked about the candidate's commit with `DEVBIN_RELEASE_TAG` set to the candidate ref, every 15 seconds, while the local gates run beside it; the run prints a line with the clock each time a leg's word changes, and a leg read green is not read again. The local gates are pending while their run is alive, and once it has ended its own exit status decides, the record giving the detail. A gate that opens the terminal itself to ask, as ssh, gpg or sudo can, is stopped there, since the local gates' run is not the terminal's foreground group, and the cut waits until it is interrupted: run such a gate under `release gates`. A cut run again after a red candidate pushes it again, and a red read the same before and after that push is the earlier run's, pending until CI answers anything else; with the built-in query, the runs already at the release commit on the candidate's branch before that push, an earlier attempt's, are read first and passed over in every later read, each named, so a run an earlier attempt left cancelled never decides the leg; a candidate a killed run left holding the release commit, read red, is deleted first, so that push makes a run of its own. The tag is made and pushed only once every leg is green. The candidate ref is deleted once the tag is pushed, as at any stop, only while it holds the release commit; one that will not go is named with the command that deletes it, and the run ends at exit 1, the release standing. A red leg stops the run with nothing tagged, the local gates' whole process group stopped and the candidate ref deleted on the same terms as after the tag's push, and so does a candidate not green within `ci.wait` of its own start; the local gates alone are not bounded by `ci.wait` and run to their end. Fix what the run names and run the same target again: the stamp and the commit read `already`, and a leg whose record is green for the release commit is not run again. The candidate must therefore get a run: by its push, or by a dispatch where the workflow declares `workflow_dispatch`. With the built-in query, pre-flight asks `bin/devbin ci-state --fires` which, and refuses a cut whose candidate would get neither (`quiet`), naming the fix first: add `workflow_dispatch` to the workflow's `on:`. A cut run again after a stop asks no trigger at pre-flight, so it asks at the legs step, on the release commit, with no paths. A query of the project's own reads its own trigger.

## Publishing a snapshot

A project that declares `release.publish.url` publishes each release as a snapshot of its product, the commit `release snapshot` makes of the release commit, and never as its development repository. Its cut pushes the workroom to `release.remotes` alone, refusing at pre-flight any remote of this project that names the publish repository by OWNER/NAME on any host or as the same path, pushed to or not, and any remote whose url names a host and no readable OWNER/NAME, and makes the snapshot public itself, once every leg is green, in the steps a cut always has:

    pre-flight   also: release.ci.query is not -, since CI on the
                 candidate is what stands before anything is public; the
                 commit the cut stands on holds release.snapshot.list, and with
                 release.assets.workflow declared the list selects that
                 workflow, since the assets' run is on the snapshot;
                 release.repo names the public repository where the release
                 object needs gh; and the url answers, its publish branch,
                 candidate branch and tag read
    legs         once the release commit exists, its snapshot is made in the
                 run's scratch, on the publish branch's tip, where a tip that
                 is this snapshot already is found, and a public tag at
                 another commit is refused, before anything is pushed, as is
                 with the built-in query, a snapshot that changes release.ci.workflow, or whose push
                 would start no run of it (ci-state --fires, asked at the
                 release commit with the files the snapshot changes); the
                 candidate is the snapshot, pushed to its candidate branch at
                 the url and read by that ref
    push         once every leg is green, the public refs read again, then
                 the publish branch fast-forwarded to the snapshot and the
                 tag pushed at it, lightweight, each read back; a tag
                 another hand pushed, or a publish branch that moved while
                 CI ran, is refused by name
    object       the public repository's, as release.repo names it; the
                 assets run is read on the snapshot's commit

Nothing is forced. A red candidate, a run still going at `ci.wait`, or no verdict at all stops the run at the legs step, with nothing tagged and nothing public, and the candidate deleted. A public tag already at another commit is refused, since a tag is never moved, and so is a publish branch that moved after the snapshot was made on it: running again makes the snapshot on the new tip, a new sha. An older version run again after a later one was published is refused as public already. A cut resumed after its tag makes the snapshot again, the same commit from the same inputs, and while it is not public reads the candidate's CI on it again before the push goes on, since a snapshot made on a public branch that moved is a new commit. `release status` reads the public repository's refs too, by the read the cut's pre-flight makes, so its push row is pending while the snapshot is not public there, and an older version, its tag in the publish branch's history, reads as public already; it reads no url one of the project's remotes names, as a cut reads none.

Every call to the public repository is made from a repository of the run's own, so the url is read as the person's git reads it, through no remote of this project: a push can go through `url.<base>.pushInsteadOf` in their own git config. The candidate's CI must run the whole matrix a tag runs, so the project's workflow runs on the candidate branch. With `release.publish.url` declared, CI on the candidate is what stands before anything is public, and the built-in `formula` reads its revision from the public repository's tag.

## Choosing the version

The bump is the one judgement in a release, so nothing infers it from commits. Name the version, or use `--patch`, `--minor` or `--major`, which bump the newest tag matching `release.tag` (by default `v{version}`) -- not the version file.

## --dry-run and --yes

`--dry-run` makes no stamp, commit, tag, push or release object, and runs no gate and no `after:`. It runs `release.preflight`'s commands as the cut does, so it refuses wherever the cut would. It prints each step as what it would do, naming anything it could not predict. Where it would make the release commit, it names that commit as the one the commit step makes, never HEAD, and plans its push to every remote, one already at HEAD included. Where the release commit exists already, its legs row reads each leg as a cut reads it at its start: `already` where every leg is green for that commit, and otherwise the legs that the cut would start. When no step failed, its last line is its verdict, saying so and whether the cut stops to ask at the confirm step.

The confirm step asks a person, once, before the stamp, the commit or any leg runs. Everything after it runs under that answer. `--yes` answers it. The `after:` commands run under the same yes: they are handed `DEVBIN_RELEASE_CONFIRMED`, naming the tag, whenever the confirm step was answered, at its prompt or by `--yes`, so `formula publish` as an `after:` command pushes to the tap the question named. A line the remedy prints for a hand run of an `after:` command does not carry that yes, since a hand run is a new run: a command that asks asks the person who runs it. A confirm step with nothing left to ask about gives no yes. With neither a terminal nor `--yes`, the cut stops there, before anything is stamped or committed and before any leg runs, and exits 1, its row saying nobody was there to ask. It never guesses consent.

Under `release.publish.url`, a dry run whose release commit exists already makes the snapshot in its own scratch, reads the public repository and the candidate on the snapshot, and pushes nothing.

## The release's target

Every command of the project's own that a cut runs is handed the release's target in two variables: `DEVBIN_RELEASE_VERSION`, the version being released, and `DEVBIN_RELEASE_TARGET_TAG`, the tag it is released under. They reach each `release.preflight` command, a dry run's included, each `derived:` command, the gates, the macOS stage, `macos leg` and the build it runs, before the tag, the formula step and each `after:` command, and nothing else a cut runs. The gates are handed the pair wherever they run: in place, on each host `release.legs` names, and under `release gates`, which reads both from the tree it stands on, the version the tree declares and the tag `release.tag` makes of it, and refuses to run where the version cannot be read. On the release commit, which carries the stamp, that is the cut's own pair, so a sealed green stands for gates that saw what the cut's would.

Neither is `DEVBIN_RELEASE_TAG`, which a cut hands `release.ci.query` alone: the ref the query reads its runs by, the candidate's branch, not the tag.

A CI workflow run on the candidate, started by its push or by the cut's dispatch, is none of the cut's own commands, so it is handed neither variable. It asks with `release target`, which prints the pair as the tree declares it, the derivation `release gates` makes, as `DEVBIN_RELEASE_VERSION=<version>` and `DEVBIN_RELEASE_TARGET_TAG=<tag>`, the lines a CI environment file takes. On the release commit the candidate carries, that is the cut's own pair. `--ref <ref>`, the ref the run was started by, prints them only for this release's candidate, `release.publish.candidate` filled with the tree's tag, or for that tag. Any other ref prints nothing and exits 0, saying so on stderr, so a push of main builds as it would without the step. A candidate branch of another release's tag is refused, exit 1, naming both tags. `release target` writes nothing, and reads the tree and the config alone, no tag and no history, so it answers in a shallow checkout detached at a tag. In a GitHub workflow the step is one line:

    bin/devbin release target --ref "$GITHUB_REF" >>"$GITHUB_ENV"

## The gates' own directories

The gates are handed `DEVBIN_GATE_CACHE`, a directory of their own that lasts from one run to the next, so a gate can keep a build there, eg a private worktree's `CARGO_TARGET_DIR`. What goes in it is the project's. It is held to `release.gate_cache.max`, 12G unless the project declares another size in M or G: before the gates start, a cache over it is emptied, said on the run's output, so that run builds cold, and so is one on a disk with less than that size free, since the run can grow it by a whole build; one within it, on a disk with that size free, is kept. Where the free space cannot be read, the size alone decides, and the run warns of it. A build grows a cache without end. A project whose one build is larger than the size declares a larger one, or every run builds cold. On this machine it is `.gate-cache` in the project's directory under the artefact cache's root (`DEVBIN_CACHE_HOME`, else the XDG cache directory's `devbin`), a name no artefact can take, so `cache` never reads it, unless the environment names one. It is made when missing, and one that cannot be named or made refuses the gates before any runs, saying why.

On each host `release.legs` names, the gates are handed `work/<project>-leg.cache` under the host's home, beside the bare repository, whatever the host's own startup sets. They run there with a `TMPDIR` of their own too, `<worktree>.tmp` beside the run's worktree on the host's disk, made afresh for each run and removed with it, so a host whose `/tmp` is a small tmpfs runs a large build. The leg's log names both, and what the start did with the cache: kept, naming its size and the free space on its disk, emptied, naming the size it held and that free space, or left as it stands while another run of the project is going on the host, since its gates may be reading it. A run whose gates end red has each file at the top of its `TMPDIR` appended to its log, under a line naming the file, before the `TMPDIR` is removed, so a gate that keeps a failing step's output in a file there, and names that file when it refuses, leaves that output in the log this machine keeps. A directory there is not read. The host is sent the previous release's tag beside the release commit, so a gate that reads the last release finds it in a fresh repository.

Each start of a project's leg on a host first takes the project's lock there, `work/<project>-leg.lock` beside the bare repository, and its run holds the lock until that run has been read and cleared. While the lock is held, a second start of the same project on that host, from a second cut or `release gates --leg`, refuses at once and changes nothing there, naming the run that holds the host: its commit, when the lock was taken, and the machine, tree and process the start came from, with what ends it. A cut reads that refusal as its leg's red, and `release gates --leg` exits 1. A holder is stale when its run has no exit status and no runner, or when its run has ended unread, or has not yet launched, and the process that started it is gone from this machine: the next start breaks its lock, saying so, and goes on, and clears that run as it clears any ended run. A lock that names another machine is never broken from here, since only that machine can test its holder: its refusal names the command that removes the lock by hand, for when no start of it runs. One process holds one lock on a host, so a cut never refuses itself. Other projects' runs on the host stay outside the lock.

## Paths no gate reads

`release.unread` names paths no gate and no pre-flight command reads, such as a board that other sessions write in a checkout several of them share. A cut, `release status`, `release gates` and its `--leg`, and the macOS stage each read it once, and every check that the tree is clean or unchanged leaves those paths out: the tree rule at pre-flight and at the stamp step, the pre-flight commands' re-read of the tree, the commit, the gates' re-read of the tree and their seal's commit lines, and the clean tree app-sign and bin-sign ask for. So a write there while a cut runs never refuses it, and the release commit never holds a path under the list. Nothing is left out in silence: each row and record that passed such a path names it, and the gates' and pre-flight's records name the list whenever it holds a path. A path is under an entry when it is the entry or lies below it, a whole segment at a time. Entries are written from the project root, as git names them, and none may hold a path the release owns, which pre-flight and the commit step refuse.

A commit is never left out. HEAD moving while the gates or a pre-flight command run refuses the run, and the gates refuse to start when HEAD is not the commit they were started for, the release commit in a cut, naming both commits, so a commit that lands in a shared checkout after the cut chose its release commit stops the local gates before any runs. A change or a commit is named for what it is, never blamed on a gate: two reads of the tree cannot tell a gate's write from another session's.

## The other forms

    status <v>   the step table for that version, with each step's state and
                 evidence -- changes nothing
    notes        regenerate the notes views release.notes.kind generates:
                 CHANGELOG.md and RELEASES.md for releases, none for
                 changelog, and whatever notes.run writes for command;
                 --body <v> writes nothing and prints that version's notes
                 body, byte for byte, the text a release object carries, and
                 refuses a body with nothing but white space
    check        print the release: declaration, each key marked declared or
                 default, name every workflow step that writes a release
                 object under object: local, then check that every generated
                 view is current, that the project's version has a note, that the note passes the lint, and,
                 where a cut has a candidate read by the built-in query, that
                 the next cut's candidate branch gets a run of
                 release.ci.workflow, by its push or by a dispatch
                 (ci-state --fires)
    attach <v>   attach the files the earliest successful run of
                 release.assets.workflow at the release commit built, on
                 the candidate's branch or at the tag (under
                 release.publish.url, the commit the public tag names), to
                 its release object, and write one SHA256SUMS over every
                 asset on it;
                 never makes the object, never dispatches a run, reads no run
                 once SHA256SUMS agrees with the object, and a re-run
                 continues where it stopped
    attach <v> --from <dir>
                 attach the files under <dir> instead, built on this machine,
                 through the same checks, upload, SHA256SUMS and readback: the
                 one way an asset reaches a release, which the built-in macos
                 takes for its app. With release.assets.workflow declared, the
                 run's attach must have finished first. A relative <dir> is
                 read from the project root
    snapshot <v> <new-dir> [--no-parent]
                 make the tag's public snapshot in <new-dir>, which must not
                 exist yet and must be outside the project: one commit of its
                 tracked files over release.snapshot.list, read in its own
                 tree, made under release.snapshot.author with its date, never
                 signed, so the same inputs give the same commit. It is made on
                 the publish branch's tip at release.publish.url, whose history
                 must be snapshots, or with no parent under --no-parent or when
                 there is no tip. --commit <rev> in place of <v> makes it of any
                 commit. Prints its tree and commit; a refusal writes nothing
    gates [--rerun] [--keep-going] [--only <gate>]... [--leg <host> [--undeclared] [--at <sha>]]
                 run release.gates in order, in place, on the commit HEAD
                 is, under one sealed run of their own under tmp/release/,
                 as a cut's legs step runs them, each handed the version the
                 tree declares and its tag (The release's target): the
                 record that step reads. It reads that record first, as the
                 cut does, and where a sealed green stands for the commit on
                 this platform it prints the cut's row and runs nothing;
                 --rerun runs them all the same. Refuses a tree that is not
                 one commit, clean, or whose version cannot be read, before
                 anything runs, and fails a gate that writes to the tree or
                 commits, or a pass whose record does not read back.
                 --leg <host> runs instead the remote leg on a host
                 release.legs names, at HEAD, as a cut runs it at the
                 release commit: HEAD and the newest release's tag sent
                 there, the gates started, waited for under ci.wait, and
                 the pair kept under tmp/release/legs/<host>/, the record
                 a cut's pre-flight reads; exit 0 only on green, and a
                 green kept for HEAD runs nothing again, unless --rerun.
                 --keep-going runs each gate past a red, and fails at the
                 end, naming each red gate. --only <gate>, a whole line of
                 release.gates, once for each, runs those lines alone, in
                 release.gates' order, sealed under GATESPART, which no cut
                 reads. Under --leg, both reach the host's run, and one
                 line for each gate says its exit or why it did not run.
                 --undeclared runs --leg on a host release.legs does not
                 name, for one run no cut reads. --at <sha> runs --leg at
                 that commit, whatever the tree holds, with release.legs
                 and release.gates read at it

## Exit codes

    0    released; for a dry run, no step failed, and it predicted the rest
         or listed what it could not
    1    a step failed, or the arguments were refused; a failed step is
         named, and a re-run continues from it.
         The confirm step fails this way when nobody is there to ask, as when a
         person declines, and its row says which. For status, a row reads UNREADABLE. For check, a check found a problem. For gates and attach, the run failed. For target, the ref is the candidate of another release
    2    the verb is one this project's release.verbs leaves out, refused
         before its arguments are read, with no git or gh call

A real cut is itself a sealed gate: its full log goes to a file under `tmp/release/` rather than being left to scroll past. A dry run makes no release and runs no gate, so it seals nothing. Every sealed log says when it ran, a `start:` line and an `end:` line in UTC, and which host it ran on, as information only; a cut's own log adds one `leg:` line for each leg when the legs step ends or stops, a leg that never started and a host absent at pre-flight included: the leg, its last word, the commit it ran on, the seconds from the legs step's start to its last change of word, and its detail. When every leg is green, the cut's log also adds one `cache` line for each build artefact, with its key at the release commit.

A real cut's gates run under one seal of their own, `tmp/release/<stamp>.GATES.{out,errors}`, whose log names the commit the tree stood on when the run opened and again before its seal. A later cut of the same release commit on this platform (the operating system, its release and architecture, and bash's version, as the log's `platform:` line records them) reads the newest such pair, and where it is green and names that commit at both lines, with no `+dirty`, the local gates are `already` and are not run again. A pair whose tree was dirty when it opened is not a record of the commit: the cut reads the next older pair instead. A pair whose tree moved before its seal stands for no commit. So do two pairs of one commit with one modification time, since neither is the newer: the gates run again, and the row says why. A record that cannot be read is named, with what could not be read: `release status` reports it as `UNREADABLE`, and a cut runs the gates over it. `release gates` reads the same pair first and makes it, and `release status` reads it.

Every run of the gates has one line in its record for each gate it ran, `release: gates: gate "<gate>": exit <n>`. `release gates --keep-going` runs each gate of `release.gates` past a red one, and fails at the end, naming each gate that failed; without it the gates stop at the first red, as a cut's do. `--only <gate>`, given once for each line, runs those whole lines of `release.gates` alone, in its order, and refuses a line it does not hold, or one named twice, before anything runs. A part is sealed under `tmp/release/<stamp>.GATESPART.{out,errors}`, which no cut, pre-flight or `release status` reads, so a green part never stands for the gates. A green record of every gate stands for a part and for a run past a red, so either answers `already` where one is kept, unless `--rerun`. Under `--leg <host>`, both words reach the host's run in its environment, and once its record is read, one line for each gate of `release.gates` at the run's commit says its exit, or why it did not run: outside `--only`, after the red that the gates stopped at, or before the run's first gate. A devbin at that commit older than these words runs every gate to its first red, whatever it is handed, and a line names the mode its record shows. `--undeclared` runs `--leg` on a host that the commit's `release.legs` does not name, for one run no cut reads, and is refused for a host that it names. `--at <sha>` runs `--leg` at that commit, given as a full sha, in place of HEAD, whatever the tree holds, and `release.legs` and `release.gates` are read at that commit. Without `--leg`, `--undeclared` and `--at` are refused. A start on a host whose lock holds a run of the same commit in another mode refuses, naming that mode, since one worktree holds one run of a commit.

The cut, `release status` and `release gates` each work in the repository at the project root. Git's repository variables an outer command left set, such as `GIT_DIR` in a hook, are cleared at the start, and each one cleared is named, with the repository used instead.

## Never moved, never deleted

The core never moves or deletes a tag, and neither should a person. A defect found after the push is fixed forward: fix it, write the next patch's note, cut again.
