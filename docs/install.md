# Installation

Intent is a binary plus a support tree. The support tree is not optional: several commands resolve files out of it at runtime, and an install missing it breaks those commands. **Not all of them fail when it does**, so [the install check](#verifying-an-install) is read by its output rather than by its exit code.

## Homebrew (macOS on Apple silicon)

```
  $ brew install builtwith-intent/intent/intent
  $ intent --version
```

This is the supported path. The formula installs the CLI (`intent`), the daemon (`intentd`) and the support tree into the keg, and sets no environment variable: the binary finds the tree from its own location, as a source build does (below).

**Run `intent bootstrap` once on each machine, after installing.** It writes the install pointer, `~/.local/share/intent/home` (under `$XDG_DATA_HOME` when that is set), and your per-user config at `~/.config/intent/config.json` (under `$XDG_CONFIG_HOME` when that is set). A project's pre-commit gate finds Intent through that pointer, so until it exists every commit in a project with the gate installed is refused, and the refusal names `intent bootstrap`. Homebrew cannot run it for you, because a formula's `post_install` cannot write to your home directory, so the formula prints a caveat saying this. A source build needs it too. Re-running it repoints the pointer at the install you run it from and leaves an existing config alone, but it will not replace a pointer that names a working install with a scratch one (a linked git worktree, or a tree under the system temporary directory), and it writes nothing when it refuses. `--force` rewrites the config and keeps its `explorer` settings section. `intent bootstrap --check` writes nothing: it prints where the pointer sends the gate, and exits 1 when the pointer is missing or empty, names no install, or names an install that is missing the gate's own script, `lib/templates/hooks/pre-commit.sh` (`state: NO GATE`).

**`intent claude upgrade --apply` installs the `in-session` skill on a machine that lacks it.** The `.claude/settings.json` it writes wires a prompt gate that blocks a Claude Code session's first prompt until `/in-session` runs, so the run puts that skill under `~/.claude/skills/` first and reports it on its own line; `--skip-settings` writes neither. Where the skill is missing, the gate lets every prompt through and says so once per session, and `intent doctor` names `intent claude skills install in-session`.

**On macOS the formula is Apple silicon only.** It declares `depends_on arch: :arm64` inside `on_macos`, and no Intel Mac binary is built. On Linux it installs the package for the machine's architecture: see [Linux](#linux). Anywhere else, build [from source](#from-source).

**Intent's index hooks need `jq` on `PATH`.** The settings that `intent claude upgrade --apply` writes wire them by default, on PreToolUse and PostToolUse for Grep and Bash. macOS 15 and later ship `jq` at `/usr/bin/jq`; on an earlier macOS, or on Linux, install it (`brew install jq`, or your distribution's package). Without `jq` those hooks do nothing. The session gate and the pre-commit gate work without it: the pre-commit gate reads the declared languages through `intent lang declared`.

**The CLI does not need the daemon.** Every `intent` command does its work in-process unless you pass `--daemon`, with two exceptions: `intent graphql` is answered only by a running `intentd`, and `intent browse` (like `intent edit --browser`) opens a page that a running `intentd` serves. Neither starts one for you. If you want `intentd` running, `intent daemon start` starts it, and `intent daemon status` and `intent daemon stop` do what they say. `intent daemon start --at-login` also enrols it to start at login, as a LaunchAgent at `~/Library/LaunchAgents/com.matthewsinclair.intentd.plist`, and `intent daemon stop --at-login` removes that enrolment. Enrolment at login is macOS only: off macOS both forms refuse before writing anything, and the refusal names `intent daemon start` without the flag. The formula also declares a Homebrew service, so `brew services start builtwith-intent/intent/intent` keeps `intentd` running under launchd instead; its stdout goes to `intentd.log` and its stderr to `intentd.err.log` under `~/.local/state/intent`, the files `intent daemon logs` reads, and `intent bootstrap` makes that directory, so run it once before the first `brew services start`. A shell that sets `XDG_STATE_HOME` moves where `intent daemon logs` reads, while the service still writes under `~/.local/state/intent`, because a service's environment carries no `XDG_STATE_HOME`.

## Linux

Intent installs on Linux through [Homebrew on Linux](https://docs.brew.sh/Homebrew-on-Linux), from the same tap as on macOS. With Homebrew installed by its own instructions:

```
  $ brew install builtwith-intent/intent/intent
  $ intent --version
  $ intent bootstrap
```

The formula installs the package for the machine's architecture, x86_64 or aarch64: `intent` and `intentd`, built static against musl, and the support tree, laid out under the keg's `libexec` as on macOS (see [What the install has to contain](#what-the-install-has-to-contain)). Nothing needs a checkout of Intent's source. `intent bootstrap` is the same step as on macOS ([above](#homebrew-macos-on-apple-silicon)), and the formula's caveat names it.

**No `brew trust` step is needed.** A fully qualified `brew install` from this tap goes through on a machine that has never run `brew trust`.

Then, in a new project:

```
  $ mkdir my-project && cd my-project
  $ git init
  $ intent init
  $ intent doctor
```

`intent doctor` reports `0 finding(s)` in a project `intent init` has just written, and [Getting started](getting-started.md) goes on from there. Intent's index hooks need `jq` on `PATH` here too ([above](#homebrew-macos-on-apple-silicon)).

**The daemon runs as it does on macOS, without enrolment at login.** `intent daemon start`, `intent daemon status` and `intent daemon stop` work as above, and both `--at-login` forms refuse before writing anything. The formula's Homebrew service would run `intentd` under systemd's user manager through `brew services`, and no run has proven that on Linux yet.

## The menubar app

The Intent menubar app ships as `Intent.app.zip` on each [GitHub release](https://github.com/builtwith-intent/intent/releases). **The Homebrew formula does not install it; the `intent-app` cask does**: `brew install --cask builtwith-intent/intent/intent-app` installs the app and, through its dependency, the CLI, and `brew upgrade` keeps both on the release. It needs macOS 26 or later, and it runs the `intent` that `/bin/zsh`, started as a login and interactive shell, finds on its `PATH` (falling back to `~/.local/bin/intent`), so install the CLI first. `defaults write com.matthewsinclair.intent.macos IntentBinary <path>` points it at a specific binary instead. Without Homebrew, download `Intent.app.zip` from the release, unzip it, and move `Intent.app` to `/Applications`.

On its first run the app registers itself as a login item, so the menubar comes back after you log in. `intent app status` reports whether it is running and where it found it, and exits 0 when it is running, 1 when it is installed and not running, and 2 when it is not installed. On another OS it says that Intent.app is macOS only (for now) and exits 0, and `intent app start` and `intent app restart` refuse. `intent app start` launches `/Applications/Intent.app`, or a development build of the app when `/Applications` has none; `intent app stop` asks the running app to quit wherever it was launched from; `intent app restart` does both.

## From source

Requires stable Rust 1.90 or later: the workspace is edition 2024, and 1.90 is the highest `rust-version` a locked dependency declares. CI builds with the current stable toolchain.

```
  $ git clone https://github.com/builtwith-intent/intent
  $ cd intent/native/rust
  $ cargo build --release
```

The binaries land in `native/rust/target/release/`. **The binary finds its own templates, rule library and skills, and nothing needs setting.** `intentsvcs::install::home()` resolves the running executable's symlinks and walks up from it to the first directory that contains `lib/templates`, so a source build's binary resolves to the repository root.

So a source build needs only the binary on `PATH`:

```
  $ export PATH="/path/to/intent/native/rust/target/release:$PATH"
```

**Do not set `INTENT_HOME`: nothing in Intent reads it.** The binary resolves its install root from its own location and nothing else, so setting the variable cannot point a binary at a different tree and cannot repair an install that is missing part of its support tree. `intent info` prints the resolved root on a line labelled `INTENT_HOME`; that line is output, not a setting.

## Per-user files

Intent keeps each user's files in the XDG Base Directory layout. Configuration lives under `$XDG_CONFIG_HOME/intent/` (default `~/.config/intent/`). Data lives under `$XDG_DATA_HOME/intent/` (default `~/.local/share/intent/`): the install pointer and the skill and subagent manifests. An `ext/` there is kept, but nothing reads it: `intent ext` is not implemented. `intentd`'s logs live under `$XDG_STATE_HOME/intent/` (default `~/.local/state/intent/`). Its runtime files live under `$XDG_RUNTIME_DIR/intent/`, or under `run/` in the state directory (`~/.local/state/intent/run/` by default) when that variable is unset, as it always is on macOS. A variable that is unset, empty or not an absolute path takes its default. The pre-commit gate's shim applies the same rule, so it reads the pointer `intent bootstrap` wrote.

## Verifying an install

```
  $ intent --version
  $ intent claude rules list
```

**`intent claude rules list` is the install check, and you read its output, not its exit code.** It reads the rule library out of the install root. A healthy install lists rules and ends with a `total:` line. An install missing the library ends instead with `total: 0 rule(s) -- and there is NO RULE LIBRARY at <path>, so this install is incomplete rather than empty`, and **both exit 0**. `intent claude skills list` answers `no skills in this install` and `intent claude subagents list` answers `no subagents in this install` when their trees are missing, also at exit 0.

**`intent doctor` is a different tool and it will not tell you this.** It reports on the _project_ you are standing in: backup staleness, a thread whose recorded status disagrees with its own gate, a generated view that differs from the store. Useful, and it does not check the support tree; the only parts of the install it reads are the templates it compares the project against: the root files, which it reports as `root-file-behind`, and the pre-commit gate. Run it once you have a project; it is not an installation check.

## What the install has to contain

Intent resolves these paths against its install root. **A binary on its own is not an installation**, and the failure mode is per-command rather than global, which is why it is worth knowing what is meant to be there.

| Path under the install root                   | Resolver                                                                                                                        | What stops working without it                                                                                                                                                                                                                                                                                                                                            |
| --------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `lib/templates/`                              | `intentsvcs::install::MARKER`, read through `intentsvcs::canon`, `intentsvcs::rootfiles` and `intentsvcs::install::hook_script` | Every row below, because without it no install root is found (`intent info` prints `INTENT_HOME: <not set>`); and directly `intent claude upgrade`, `intent agents sync`, every `intent claude hook <name>`, and the pre-commit gate with every guard it runs. `intent init` and `intent upgrade` do not need it: `init` renders from templates compiled into the binary |
| `intent/plugins/claude/rules/`                | `intentsvcs::rules::Library::new`                                                                                               | `intent claude rules list` / `show` / `validate`, `intent critic <lang>`                                                                                                                                                                                                                                                                                                 |
| `intent/plugins/claude/skills/`               | `intentsvcs::payload`                                                                                                           | `intent claude skills list` / `show` / `install` / `sync` (`uninstall` still works: it reads the manifest, not this tree)                                                                                                                                                                                                                                                |
| `intent/plugins/claude/subagents/`            | `intentsvcs::payload`                                                                                                           | `intent claude subagents list` / `show` / `install` / `sync` (`uninstall` still works: it reads the manifest, not this tree)                                                                                                                                                                                                                                             |
| `intent/plugins/<name>/plugin.json`           | `intentsvcs::plugins::root`                                                                                                     | `intent plugin list` / `show` (each plugin is a directory holding a `plugin.json`)                                                                                                                                                                                                                                                                                       |
| `intent/plugins/claude/bin/intent_claude_cwi` | `intentsvcs::install::cwi_script`                                                                                               | `intent claude start`                                                                                                                                                                                                                                                                                                                                                    |

On a Homebrew install, on macOS or Linux, these root at `$KEG/libexec`, which is what `intent info` reports on its `INTENT_HOME` line. The support archive, and on Linux the package that carries the binaries with it, is rooted at the install root, so the tree lands directly under `libexec`:

```
  $KEG/bin/intent, intentd                          symlinks into libexec
  $KEG/libexec/bin/intent, intentd
  $KEG/libexec/lib/templates/
  $KEG/libexec/intent/plugins/claude/rules/
  $KEG/libexec/intent/plugins/claude/skills/
  $KEG/libexec/intent/plugins/claude/subagents/
  $KEG/libexec/intent/plugins/claude/bin/intent_claude_cwi
  $KEG/libexec/intent/plugins/claude/plugin.json
  $KEG/libexec/intent/plugins/agents/plugin.json
```

If a command fails with an error naming a path rather than an argument, this table is where to look first. **Nothing in the tool audits this table for you**; the closest thing is running one command per row and seeing whether it works. For the rules, skills, subagents and plugins rows, "works" means it lists something, because their empty answer comes back at exit 0.

## Moving to the builtwith-intent tap

Intent's Homebrew tap is now `builtwith-intent/intent`. GitHub sends the old tap's address to the new repository, and Homebrew follows it. **At its first update after the move, Homebrew renames the tap on the machine**, and the installed formula and cask then come from the new tap. Nothing is reinstalled, so intentd and Intent.app keep running. The rename drops the trust of the old tap name. Homebrew does not load a formula from a tap that is not trusted, so trust the new tap once, after the rename. Update, then check the taps:

```
  $ brew update
  $ brew tap
```

The update that renames the tap prints a `Redirected tap` line that names `builtwith-intent/intent`. The update that `brew install` and `brew upgrade` run first can also do the rename, so you may not see that line. **The tap has moved when `brew tap` lists `builtwith-intent/intent` and no `matthewsinclair/intent`.** Only then, trust the new tap and check the install:

```
  $ brew trust builtwith-intent/intent
  $ brew info intent
```

`brew info intent` then shows `Tap: builtwith-intent/intent`.

**Do not trust the new tap before the rename.** Homebrew renames the tap only when its update reaches GitHub's API. Unless the old tap is trusted as a tap, a trust of the new name before the rename makes Homebrew refuse the rename. Each later update then prints `Refusing automatic redirect`. A `brew install` by the old full name trusts only the formula, so the old tap is not trusted as a tap.

**If the tap did not move**, the update did not reach GitHub's API, eg because the machine had no network. Run `brew update` again later, or with `HOMEBREW_GITHUB_API_TOKEN` set.

**If the machine trusted the new tap before the rename**, remove that trust, then update again:

```
  $ brew untrust builtwith-intent/intent
  $ brew update
```

**Move the install by hand if `brew update` still prints `Refusing automatic redirect`, or if `brew info intent` still does not show `Tap: builtwith-intent/intent`.** If the machine had the new tap already, Homebrew keeps the old tap too, and the machine has both. **Do not keep both taps**: each one holds a formula named `intent`. Homebrew has no command that moves an install from one tap to another, so remove the old tap and install from the new one. A `brew install` by the full name trusts what it installs, so these steps need no `brew trust`.

**The machine has no Homebrew `intent` between steps 2 and 3.** In that time, the hooks and the MCP server of a Claude Code session fail. Move the machine when no session is working.

1. **On a Mac with the `intent-app` cask** (`brew list --cask` names it), stop Intent.app and uninstall the cask:

   ```
     $ intent app stop
     $ brew uninstall --cask matthewsinclair/intent/intent-app
   ```

2. Uninstall the formula, then remove the old tap:

   ```
     $ brew uninstall matthewsinclair/intent/intent
     $ brew untap matthewsinclair/intent
   ```

3. Install the formula from the new tap. On a Mac where step 1 uninstalled the cask, install the cask again:

   ```
     $ brew install builtwith-intent/intent/intent
     $ brew install --cask builtwith-intent/intent/intent-app
   ```

4. Run `intent use brew`. It removes any links that `intent use dev` or `intent use opt` put in `~/.local/bin`, so Homebrew's `intent` answers. Where intentd runs, it restarts intentd through that `intent`, and through launchd where intentd starts at login. Where no intentd runs, it starts none.

   ```
     $ intent use brew
   ```

5. On a Mac where step 3 installed the cask, start Intent.app. Then check the install:

   ```
     $ intent app start
     $ intent --version
     $ brew info builtwith-intent/intent/intent
   ```

   `intent --version` names the release that the new tap serves, and `brew info` shows `Tap: builtwith-intent/intent`.

**If intentd runs under `brew services`**, run `brew services stop intent` before step 2. In place of step 4, run `brew services start builtwith-intent/intent/intent`.

**After the move, name the formula `intent` or `builtwith-intent/intent/intent`.** `brew upgrade` and `brew outdated` by the old full name, `matthewsinclair/intent/intent`, stop with an error that starts `This command requires the tap`. `brew install` by the old full name taps the old name again, beside the new tap, and the machine then has both taps. **Never install by the old full name.** Some release notes from before the move give `brew upgrade matthewsinclair/intent/intent`. Use the command in [Upgrading](#upgrading) in its place.

## Upgrading

**If `brew info intent` does not show `Tap: builtwith-intent/intent`, first [move this machine to the new tap](#moving-to-the-builtwith-intent-tap).**

```
  $ brew upgrade builtwith-intent/intent/intent
```

**The first command of a newer build to open a project's store migrates it in place, and nothing migrates it back.** An older build then refuses that store and says it was written by a newer Intent. If you might need to go back, take `intent backup` with the older build first. No restore verb ships: `intent backup --list` names the snapshots, under `intent/.backup/db/`, and each is a copy you recover from by hand.

**Views an older build rendered report as `stale-render` in `intent doctor --verbose`;** a default `intent doctor` run counts them only as advisory notes it does not show. This is advisory and does not block a commit. Each group's remedy line names the verb that clears its views: `intent sync --to-disk` re-renders a realised view, and `intent sync --apply` removes an unrealised one, which the store still holds in full.

**From v3.4.x or earlier, new ids are git-style, and nothing is renumbered.** From 3.5.0, Intent mints every new steel thread, work package and issue under an id taken from the event that created it, so two clones that create one at the same time can no longer pick the same id. A thread shows as `ST3f9a2c1`, an issue as `I3f9a2c1`, and a work package as `ST3f9a2c1/c2e4`, and any unique prefix of at least four hex, or five if they are all digits, names one. Every existing id stays exactly as it is and keeps working in every command: `ST0001`, `ST0001/02` and issue `0012` mean what they meant. To take it up:

1. **First, upgrade Intent on every machine that opens the project.** An older Intent cannot read an upgraded project's canon: it refuses, naming each file it cannot read, and changes nothing.
2. **Before you run `intent upgrade`, land or merge any open branch that adds work packages to a thread.** Two branches cut before the upgrade that each made the same ordinal package would meet, once upgraded, as an add/add on that package's one record file. Intent refuses that merge, naming the thread and the package, and says how to resolve it by hand.
3. **Run `intent upgrade` once in each project, on a clean tree**: it refuses one with uncommitted changes or untracked files, naming each path, because the upgrade is one commit that `git revert` undoes. It names every path it changed in `intent/.cache/upgrade.paths`, a file for this machine that nobody commits, and closes with the commit:

   ```
   ok: this project is now Intent ... -- from the project root, stage exactly what this run changed with `git add --pathspec-from-file=intent/.cache/upgrade.paths --pathspec-file-nul`, then commit with a plain `git commit`, which carries the deletions this run staged with it
   ```

   Run those two steps. The staged deletions are the aggregate views it takes out of git's index (the two generated lists and every thread's `acceptance.md`), `intent/.intentfiles`, which it folds into the records and removes, and the closed records' views it removes (below); `git commit --only` would track the aggregate views again. It rewrites the canon's format and changes no id. It also removes the views git still tracks of closed threads or issues the project no longer realises, each named on a `removed:` line and among the paths it stages, so no separate `intent organize --apply` is needed before or after. It removes such a view only when it is exactly what the Intent you upgraded from would have written for it, apart from its version line, so nothing a person wrote is lost. A view anyone has edited, committed or not, is kept and named, in case the edit is one you want to keep.

4. **Upgrade every other open branch the same way before it merges.** The rewrite is the same on every clone, so the format change merges cleanly. An ordinal that both the branch and `main` made before the upgrade still collides, and [Working in a team](concepts/working-in-a-team.md#ordinals-made-before-the-upgrade) shows the one command that moves yours.
5. **Run `intent claude upgrade --apply` in each project**, so its hooks and session context re-render.

Until a project is upgraded, the new Intent works on its existing ids as 3.4.x did. `st new`, `wp new`, `issues add` and the remints refuse, write nothing and name `intent upgrade`, and `intent doctor` names the upgrade as an advisory it does not count.

**From a release before 3.2.1**, each release's notes under [`docs/releases/`](releases/) say what its upgrade needs.

## For the maintainer of a dev checkout

Everything above names Homebrew alone, which is the tree every user runs. A maintainer also has a dev tree, the git checkout and the pair `bin/devbin build all` builds in it, and an opt tree, which `intent install --prefix <dir>` publishes from dev. `intent use` reports which of them the links in `~/.local/bin` serve and runs the shadow check; `intent use dev` and `intent use opt` point both links, `intent` and `intentd`, at that tree, and `intent use brew` removes them so Homebrew's links answer. Each switch ends by restarting the daemon through the new `intent`, so the old tree's daemon does not keep serving. Brew is the resting state: switch to dev or opt while working, and back with `intent use brew` once the patch is released. `~/.local/bin` must come before the first Homebrew bin entry on PATH.

**Each tree upgrades its own way.** Intent has no self-upgrade verb, and `intent upgrade` upgrades a project's `intent/` directory, not the tool:

- dev: `git pull`, then `bin/devbin build all`.
- opt: upgrade dev first, then `intent install --force` from it, which republishes the prefix over the manifest it wrote.
- brew: `brew update`, then `brew upgrade builtwith-intent/intent/intent`, then `intent daemon restart`.

The keg stays linked through all of it. `intent use` puts dev or opt in front of it, and nothing unlinks or pins it.

**The switch governs login shells only.** A process started without the login PATH, such as the Claude Code desktop app, a Claude Code session resumed from before `~/.local/bin` was put first, or cron, has Homebrew's bin and not `~/.local/bin`. It runs Homebrew's `intent` for Claude Code's hooks (`intent claude hook ...` in `.claude/settings.json`) and its MCP server (`"command": "intent"` in `.mcp.json`) while the shell runs dev or opt, and `intent doctor` cannot see it. Start such a session again from a login shell after a switch.

## Known defects

[Known defects](known-defects.md) lists every defect in the current release that a reader can reach by following the documentation correctly.

---

Next: [Getting started](getting-started.md).
