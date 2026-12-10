# STb92d4cd design: Intent moves to the builtwith-intent org

vc surveyed this on 2026-12-10, with `rg` over Intent's tree, the site and the other projects under `~/Devel/prj` and `~/Devel/cfg`, and with `gh` on GitHub. Each fact below comes from that survey or from the docs it names.

## Packages

Each package's title starts with its label.

| Label | Package            | Title                                                                     |
| ----- | ------------------ | ------------------------------------------------------------------------- |
| A     | STb92d4cd/5d63c5c9 | Intent's tree and the tap's README name the builtwith-intent home         |
| B     | STb92d4cd/b1537835 | GitHub: the repo and the tap transfer to builtwith-intent                 |
| C     | STb92d4cd/87980ccb | Each machine moves to the new tap and the new remote                      |
| D     | STb92d4cd/fd5f7739 | The site links to the new home                                            |
| E     | STb92d4cd/ae548aaa | Other projects' teams hear of the move                                    |
| F     | STb92d4cd/50a4bd61 | 3.7.1 is cut from the new home                                            |
| G     | STb92d4cd/564b9d98 | The builtwith-intent org page shows a profile README like the site's hero |

## 1. The names

| What                       | Now                                                         | After                                                        |
| -------------------------- | ----------------------------------------------------------- | ------------------------------------------------------------ |
| Source repository          | github.com/matthewsinclair/intent                           | github.com/builtwith-intent/intent                           |
| Tap repository             | github.com/matthewsinclair/homebrew-intent                  | github.com/builtwith-intent/homebrew-intent                  |
| Tap name                   | `matthewsinclair/intent`                                    | `builtwith-intent/intent`                                    |
| Formula                    | `matthewsinclair/intent/intent`                             | `builtwith-intent/intent/intent`                             |
| Cask                       | `matthewsinclair/intent/intent-app`                         | `builtwith-intent/intent/intent-app`                         |
| Intent's `upstream` remote | `git@github.com-matthewsinclair:matthewsinclair/intent.git` | `git@github.com-matthewsinclair:builtwith-intent/intent.git` |

The repository names stay `intent` and `homebrew-intent`. The SSH host alias `github.com-matthewsinclair` stays, because it names hv's key, and hv's account is an admin of the org.

## 2. The method: a GitHub transfer

Both repositories move by GitHub's transfer. Nobody makes a new repository and pushes to it.

GitHub's docs ("Transferring a repository", read 2026-12-10) say:

- The issues, the pull requests, the wiki, the stars and the watchers move with the repository. The forks stay linked to it.
- Secrets, webhooks and deploy keys "remain associated after the transfer is complete."
- "All links to the previous repository location are automatically redirected to the new location." This includes git clone, fetch and push.
- "If you create a new repository or fork at the previous repository location, the redirects to the transferred repository will be permanently deleted." So nobody makes `matthewsinclair/intent` or `matthewsinclair/homebrew-intent` again.
- The docs do not say whether release download URLs redirect. The tap's 3.7.0 formula and cask name such URLs. WP B checks them at once (AC). If they do not redirect, dc renders the 3.7.0 formula and cask again with the new URLs, before any machine moves.
- The org's default repository permissions and member privileges apply after the move. WP B reads the settings after the move.

A new repository and a push would leave the releases, the issues and the stars behind, and the old links would not redirect.

GitHub's state, read by vc with `gh` on 2026-12-10:

- The org builtwith-intent exists, on the free plan. It requires two-factor authentication and holds no repositories. hv's account is an admin.
- The org's Actions policy: Actions on for all repositories, all actions allowed, and the default workflow permission is read. The Intent repository has the same default today.
- The Intent repository is public. It has one ruleset, `can_push_to_main`, and no branch protection. It has no Actions secrets, variables, webhooks, deploy keys or environments. Its homepage field still says https://intent.laksa.io.
- The tap repository is public, with no secrets and no webhooks. Its description is out of date.
- The site's content repository, `matthewsinclair/laksa-site-intent`, is private, and no public link names it. It stays (§8, decision 2).

## 3. Homebrew: each machine moves to the new tap

Homebrew's docs (Taps; How to Create and Maintain a Tap, read 2026-12-10) give no way to move users from one tap name to another. Homebrew's code does. `brew update` follows GitHub's redirect (`Library/Homebrew/tap.rb`, `apply_redirected_remote!`, read in Homebrew 7.0.20 on 2026-12-10). It renames the tap `matthewsinclair/intent` to `builtwith-intent/intent`, sets the new remote, and rewrites the receipts of the installed formula and cask. It also drops the trust entries of the old name. The install stays in place, so intentd and Intent.app keep running. On rhadamanth this happened at about 08:26Z on 2026-12-10, in an update that another brew command ran.

The plan for one machine:

1. Run `brew update`. A brew command that updates first does the same, eg `brew upgrade molt`.
2. Run `brew trust builtwith-intent/intent`. Homebrew loads no formula from a tap that the user does not trust, and the move drops the old name's trust. An install by the full name trusts what it installs (`cmd/install.rb`), so a new install needs no trust step.
3. Check: `brew info intent` names the tap `builtwith-intent/intent`, `brew info --cask intent-app` loads on a Mac, and `intent --version` names the brew tree.

The manual move is the fallback, for two cases: `brew update` refuses the redirect, or the machine has tapped `builtwith-intent/intent` already, so Homebrew changes the old tap's remote and keeps its name. Then the machine uninstalls the cask and the formula, untaps `matthewsinclair/intent`, and installs both from the new tap, as `docs/install.md` says. The keg is out in that time, so a hook or an MCP server on that machine fails.

## 4. Intent's tree (WP A)

### What changes

Build and release:

- `bin/.devbin/config.yaml`: `release.repo` becomes `builtwith-intent/intent`, and the comment that names the tap changes. devbin derives the tap repository from `release.repo`.
- `bin/.devbin/cmd/shared/brew.lib`: `REPO` and `BREW_TAP`, and the comments that name them.
- `packaging/homebrew/intent.rb`: the three release URLs.
- `packaging/homebrew/intent-app.rb`: the release URL and `depends_on formula:`.
- `tests/unit/release_publish.bats`: the expected `--repo`.
- `intent/docs/releasing.md`: the brew commands and the tap name.

Code:

- `native/rust/crates/intentsvcs/src/macapp.rs`: the remedy text (the cask command and the release URL) and the test that reads it.

Docs and text:

- `README.md`: the install command and the GitHub Issues link.
- `docs/install.md`, `docs/index.md`, `docs/concepts/working-in-a-team.md`, `docs/design/design-system.md`.
- `intent/docs/working-with-llms.md`.
- `lib/templates/_intent_critic.yml`. Intent seeds it into a new project once, so a project's existing copy keeps its text.
- `intent/plugins/claude/rules/_schema/rule-schema.md`, `intent/plugins/claude/rules/_attribution/elixir-test-critic.md`, `intent/plugins/claude/rules/rust/test/trim-test-debuginfo/RULE.md`, `intent/plugins/claude/rules/rust/test/one-declared-test-target/RULE.md`.
- `native/macos/Intent/Intent/Masthead/about.md`: Intent.app's About page.
- `CHANGELOG.md`: the 3.7.1 entry says that Intent moved and how a user moves to the new tap. Earlier entries stay.
- `docs/install.md`: a section, "Moving to the builtwith-intent tap", that tells an existing user how to move to the new tap. It opens with §3's three steps, which Homebrew's own move needs, and the machines run them as written. The manual move follows as the fallback, in six steps. A line at the top of Upgrading points to the section. In the fallback, a paragraph gives the stop and start commands for an intentd that runs under `brew services`. No machine's run proves that paragraph, because no machine here runs intentd under `brew services`. Its commands are the form that the release notes have used since 3.2.1. The fallback's steps 4 and 5 are written for 3.7.0, and they change with the fix for issue I379750f.

Outside the tree, by dc in the same pass: the tap's `README.md` names the new tap and the new repository. It also drops two claims that no longer hold: Linux packages ship since 3.2.4, and the `intent-app` cask installs Intent.app.

### What stays, and why

- The bundle ids `com.matthewsinclair.intent.macos` and `com.matthewsinclair.IntentTests`, and the launchd label `com.matthewsinclair.intentd`. They are in `userstate.rs`, `launchagent.rs`, `macapp.rs`, `bin/.devbin/cmd/macos`, the Xcode project, `project.yml`, `IntentCLI.swift`, `intent/llm/MODULES.md` and a test. They name the app and the daemon, not the repository. A change would break each machine's enrolled LaunchAgent and the app's identity and settings (§8, decision 4).
- The author address `hello@matthewsinclair.com`, in `CLAUDE.md`, `Cargo.toml`, `surface/dispatch-table.*` and a test.
- The link to github.com/matthewsinclair/llm-tropes in the in-detrope skill. It is a different repository.
- The credit links to matthewsinclair.com on the site and in Intent.app's About page, and to hv's GitHub account (`https://github.com/matthewsinclair`) in `docs/index.md`. They credit hv, not the repository.
- The old tap's name in the uninstall and untap commands that tell an existing user how to move: in `docs/install.md` and in the 3.7.1 release notes. A user needs that name to remove the old tap.
- History: the earlier CHANGELOG entries and their compare links, `docs/releases/<version>/`, thread records (eg ST0056, ST0081), issues, boards and events. They record what was true, and the redirect keeps their links working.

### The check

After WP A, a grep of Intent's tree for `matthewsinclair/intent`, `matthewsinclair/homebrew-intent` and `github.com/matthewsinclair` finds only what "What stays" keeps (AC).

### Proof

One bank, one proof. dc runs the cheap checks (fmt, clippy, doc, format), then the bank's own tests by name: the macapp.rs remedy test and `tests/unit/release_publish.bats`. The 3.7.1 cut's gates prove the stack. Before it lands, cc reads the macapp.rs change and ic reads Intent.app's About page.

### Timing

dc banks WP A after hv's review. vc lands it after WP B's transfer and gyges's proof of the commands (§7), so no committed link names a repository that does not exist yet.

## 5. The site (WP D)

`Sites/intent/theme/layout.liquid` names the repository in the docs, github, changelog and licence links, in each concept link, in the explorer and reference links, and in both install commands. `db/release.json` names the release URL. ic changes them to the new home. ic's work for hv decision 209 edits the same file, so WP D follows it.

The links to matthewsinclair.com stay: they credit hv. hv tries the site on a local Laksa server first (hv directive 3). The push deploys the site through Laksa's webhook, so it waits for hv's word. At the 3.7.1 cut, step 5 of `intent/docs/releasing.md` writes `db/release.json` again, with the new release URL.

### The org page (WP G)

hv decision 212 adds a profile README for github.com/builtwith-intent, like the site's hero. ac makes it in a public builtwith-intent/.github repository. It gives the hero word for word, the mark with a dark variant, and one line of links to the site, the repository, its docs and the Slack. It gives no install command, because the hero gives none.

## 6. Other projects (WP E)

These files name the old home. Each belongs to its own team, so vc sends one notice through the Desk, and each team's vc decides. The redirect keeps all of them working until they change. Intent's seats write none of them.

- Molt: `liberators/intent.sh` (`MOLT_INTENT_FORMULA`), `test/liberators/intent.bats` and `docs/guides/bootstrap-runbook.md`. Molt installs Intent on each sleeve, so this change matters most. Molt 1.5.6 installs the old formula, so a moved sleeve runs no `molt resleeve` until Molt's change is in (WP C's precondition).
- Devbin: `.github/workflows/tests.yml` (the release asset URL that its CI downloads), `README.md`, `CHANGELOG.md` and its records.
- Herdrtool: `README.md`.
- The project index: `~/Devel/prj/_index/index.yaml` and `index.data.js`.
- zeop-sc: the source of its mirror (hv decision 132).
- hv's other sites: `Sites/geodica/pages/tech.liquid.html`, a What Next episode and two matthewsinclair.com posts (§8, decision 3). On hv decision 215, ac moved the tech page's two GitHub links to the new home, in Sites/geodica commit c9d8747, and pushed it. hv's word overrides, for that one file, the rule that Intent's seats write none of these files.
- The fleet projects' `AGENTS.md`, `usage-rules.md` and `.intent_critic.yml`, and Molt-flynn's `AGENTS.md`. An older Intent rendered or seeded this text. Intent 3.7.0's templates name no repository in `AGENTS.md`. Each project's own team refreshes it, or keeps it.

## 7. The order of work, in one pass

0. hv reviews this thread. Nothing below starts before hv's word.
1. dc banks WP A: Intent's tree. It does not land yet. The tap's README goes in dc's fix to the tap's 3.7.0 formula and cask (step 3).
2. On hv's word, vc runs WP B: the two transfers, the homepage and the descriptions, then the checks.
3. WP C on gyges and kovacs, by hv by hand (hv decision 213), after dc's fix to the tap's 3.7.0 cask is pushed and Molt 1.5.7 is cut: `brew upgrade molt`, then §3's steps, then `sudo molt resleeve`. dc writes WP A's install section from §3, and changes it only where a machine's output differs.
4. vc points Intent's `upstream` at the new home, lands WP A, and pushes main on hv's word, after the name scan.
5. WP C on rhadamanth: Homebrew moved its tap on 2026-12-10, so only §3's steps 2 and 3 remain, on hv's word. They need no quiet slot. Each Intent clone's `upstream` moves too.
6. WP D: ic changes the site after hv decision 209's change. hv tries it locally, then ic pushes on hv's word.
7. WP E: vc sends one notice through the Desk.
8. WP F: the 3.7.1 cut, which hv types. It publishes the release on builtwith-intent/intent, and the formula and the cask to builtwith-intent/homebrew-intent. Then `bin/devbin brew smoke --at-tag` installs 3.7.1 cold from builtwith-intent/intent. That run is the end-to-end proof of the build path. The release notes tell users how to move to the new tap.

WP G stands alone, on hv decision 212.

Steps 2 to 7 need no build or test run of their own. Step 1 costs one bank's checks. Step 8 is the cut that 3.7.1 runs in any case (hv directive 1).

## 8. Decisions for hv's review

vc's recommendation is first in each.

1. **The method.** (a) Transfer both repositories (recommended): history, issues, stars, forks and releases move, and old links redirect. (b) Make new repositories and push: the old ones stay, their releases and issues stay behind, and old links do not redirect.
2. **The site's content repository**, `matthewsinclair/laksa-site-intent`. (a) It stays (recommended): it is private, and no public link names it. (b) It moves too, and Laksa's sites config and its webhook change with it.
3. **hv's other sites.** (a) The Geodica tech page changes, and the What Next episode and the matthewsinclair.com posts stay as written, because they are dated writing and the redirect keeps them working (recommended). (b) All of them change. (c) None of them change.
4. **The bundle ids and the launchd label.** (a) They stay `com.matthewsinclair.*` (recommended): they name the app and the daemon, not the repository. (b) They move to a builtwith-intent form, in a thread of their own, because each machine must enrol its LaunchAgent again.

## 9. Sizes

| Package                                   | Who                             | Size              |
| ----------------------------------------- | ------------------------------- | ----------------- |
| WP A: Intent's tree and the tap's README  | dc; cc and ic read their lines  | S                 |
| WP B: the transfers and GitHub's settings | vc, on hv's word                | XS                |
| WP C: each machine                        | gyges-sysadm, vc, kovacs-sysadm | S                 |
| WP D: the site                            | ic; the push on hv's word       | XS                |
| WP E: notices to other teams              | vc, through the Desk            | XS                |
| WP G: the org's profile README            | ac                              | XS                |
| WP F: the 3.7.1 cut from the new home     | vc; hv types the cut            | XS beyond the cut |
| The whole move                            |                                 | M                 |

The move adds no release run. Its proof is WP A's own tests and the 3.7.1 cut.

## 10. Risks

- Release download URLs may not redirect. WP B checked them on 2026-12-10, and they redirect.
- The tap's 3.7.0 cask names `matthewsinclair/intent/intent` in its `depends_on` line, which no redirect covers. A cask install from the new tap would tap the old one again. dc rendered the tap's 3.7.0 formula and cask again with the new names, and vc pushed them on hv decision 213 (dc's finding, 2026-12-10).
- Molt 1.5.6's liberator installs `matthewsinclair/intent/intent`. A moved sleeve that runs `molt resleeve` taps the old tap again. Each sleeve upgrades to Molt 1.5.7 first, and runs `molt resleeve` only after it trusts the new tap (the Desk's finding, 2026-12-10).
- A machine that keeps both taps has two formulae named `intent`. Homebrew's own move leaves one tap. The manual fallback in §3 removes the old tap.
- Each existing user must trust the new tap once, or brew refuses to load `intent` from it. `docs/install.md` and the 3.7.1 release notes say so.
- The keg is out for a short time only in the manual fallback of §3.
- The cut's `brew smoke` on rhadamanth reads `BREW_TAP`. rhadamanth moves (WP C) before the cut.
- A repository made at an old location ends the redirect. Nobody makes one.
- The org's defaults apply to the moved repositories. WP B reads the settings after the move, and makes the ruleset again if it did not move.
