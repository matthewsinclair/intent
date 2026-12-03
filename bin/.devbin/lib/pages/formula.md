    bin/devbin formula render <tag> <out> [<cask-out>] [--sums <file>]
    bin/devbin formula check
    bin/devbin formula publish [--tap <url>] [--pull]

Render this project's Homebrew formula from a release, and publish it to the project's tap. The formula is rendered, never typed: it is kept as a template in the project, and devbin fills its placeholders from git and from the release, so nobody types a tag, a commit or a checksum.

It is opt-in: absent until a project asks for it with `commands.formula.enabled: true`. A project's own `bin/.devbin/cmd/formula` handler, or a `commands.formula.run:` line, still wins over devbin's, as for any built-in, and then `bin/devbin help formula` prints the project's own page.

    render <tag> <out>     write the formula for <tag>, an annotated tag in this
                           checkout, to <out>, and the cask to <cask-out> where
                           formula.cask names one; a relative path is read from
                           the project root, where devbin runs every command
    check                  run every check render makes of the templates that
                           needs no tag, before one exists, and write nothing;
                           every cut's pre-flight runs it, wherever this
                           built-in is enabled
    publish [--tap <url>]  render the newest release into a fresh clone of the
                           tap, and once you say yes, commit it and push it. A
                           tap that already carries the render is left as it is,
                           and nobody is asked
      --pull               then bring this machine's clone of the tap forward,
                           where Homebrew keeps it (brew --repository, then
                           Library/Taps/<owner>/<name>), with git pull --ff-only,
                           so brew upgrade sees the formula; no brew on PATH, a
                           tap url that names no OWNER/NAME on a host, and no
                           clone there are each said and are no failure, while a
                           clone that cannot be brought forward fails, the
                           formula published. A cut's formula step runs this
                           (release.formula)

## The declaration

    formula.mode      source, a formula brew builds from the tag's checkout,
                      or assets, a formula for the release's own assets;
                      default source
    formula.name      the formula's name; default project.name
    formula.template  the template, from the project root; default
                      packaging/homebrew/<name>.rb
    formula.tap       the tap's git url; default homebrew-<name> under the
                      release repository's owner, over ssh
    formula.repo      assets: the repository whose release carries the
                      assets; default the release repository
    formula.sums      assets, and a source formula's cask: the sums file's
                      name on the release; default SHA256SUMS
    formula.assets    assets: the assets the templates take a sha256 of, each
                      a name on the release, which may hold {version}
    formula.cask      either mode: a cask template, from the project root;
                      none: no cask
    formula.bash      true: on macOS each of the tool's links is an env
                      script that puts the formula's bash first on PATH;
                      default false, a link

The keg's manifest, under libexec, is the tool's own, `install.manifest`, or `.<name>-install` where it is not declared, and devbin's is `bin/.devbin/manifest.sha256`. The keg's executables are the tool's link set, `install.links`, each at `bin/<name>` in the tree.

A key the mode does not read is refused rather than ignored.

## The install body

In both modes the template's install holds exactly one `@@INSTALL@@`, on a line of its own, and render writes there the install body every formula takes:

- from a tag's checkout, which holds `bin/devbin`: the core's publish, `bin/devbin install --prefix libexec --managed-by brew`, which writes the manifest itself;
- from the release's assets, each packed rooted at the install root: everything the stage holds into libexec, or into libexec/bin where Homebrew entered an archive that holds only `bin/`, then 0755 on each link at `bin/<name>`, and the manifest;
- then each link of the set into bin, or, with formula.bash true, on macOS an env script for each that puts the formula's bash first on PATH, and a link elsewhere. A template that sets it depends on bash, and one that does not is refused.

A source template's body is the publish alone. An assets template's asks the stage which it holds, so one formula can build one platform from the tag's checkout and install the release's assets on another. Lines the template keeps in its install go after `@@INSTALL@@`. Nothing else comes before it in the install, blank and comment lines aside: a template whose install runs a line there is refused, naming the line, since the body devbin generates lays out the stage it is given, and an asset is packed rooted at the install root. `@@FINISH@@`, a second form, is retired, and a template holding it is refused by name, as formula.bin is in the config.

A source formula's install runs `bin/devbin`, which needs bash 5 or later, and Homebrew's build on macOS has the system's bash, 3.2, unless the formula depends on a newer one. So render writes `depends_on "bash" => :build` itself, at the formula's top level, before its first dependency, OS block, resource, patch or install, and before the comment lines directly above that line, on Linux too, since nothing promises a system bash at that floor. Where the template already depends on bash at runtime, as one with formula.bash true does, that dependency is there at the build too, and render writes nothing. A source template holding a bash build dependency of its own is refused, since render keeps the one line. An assets formula's install runs `bin/devbin` only where the stage holds a tag's checkout, and render writes no bash dependency for it.

Each line of the assets' layout answers a way such a keg fails. GitHub serves a release asset with no executable bit and Homebrew's install keeps the mode it is given, so without the 0755, brew installs the keg and nothing in it runs. The manifest is the dev/opt/brew contract's, T3's: `tool`, `version`, `source_commit` and `managed_by: brew` as `# key: value` lines, and `line`, the keg's version line, then one `<sha256>  <path>` line for each file under libexec, the manifest itself left out, sorted bytewise.

## Source mode

Below its header, the template holds exactly one `@@TAG@@` and one `@@REVISION@@`, and render fills them with the tag and the commit it names, read with `git rev-parse <tag>^{commit}`. brew checks out the tag at install and stops when its commit is not the formula's revision, so a wrong revision fails every install, and the offline `brew audit` accepts any 40 hex digits, so it does not catch one. render refuses:

- a tag this checkout does not have;
- a lightweight tag, since every release tag is annotated;
- a template without exactly one tag placeholder and one revision placeholder: with two, which one is the pin is not knowable, and with none there is nothing to fill;
- a tag holding a character a release tag never does, since it is written into a Ruby string that brew evaluates;
- a `url` that names another repository than the one the revision is read from: `release.publish.url`'s where it is declared, else the release repository. Only a mismatch is refused: a url, or a side, that names no repository as HOST/OWNER/NAME has nothing to compare.

## Assets mode

For a formula that installs the release's assets rather than building from source. The templates hold:

    @@VERSION@@          the release's version, read from the tag through
                         release.tag; at least once
    @@SHA256:<asset>@@   the sha256 of an asset in formula.assets, read from
                         the release's sums file by its exact name; exactly
                         once for each asset, across the formula and the cask
    @@REVISION@@         the tag's commit, where the template wants it

The formula holds its install body's `@@INSTALL@@` (above), and the cask holds none.

The sums come from the release, never from a download hashed here: `gh release download <tag> --pattern <sums>` on formula.repo, or the file `--sums` names, for a render offline. Each line is `<sha256>  <name>`, the form a sha256 check reads, and render refuses a file with any other line, one that names an asset twice, and one that does not name an asset formula.assets lists.

render also refuses:

- a formula with no url at top level, two spaces in: `brew tap` checks a formula under every simulated OS and arch, and one whose only url sits inside `on_macos` has none on Linux, so the whole tap is refused;
- a top-level `version` line when the top-level url names the version, which brew reads from it, and `brew audit --strict` refuses the second statement;
- an `@@SHA256:<asset>@@` naming no asset formula.assets lists.

The cask, where formula.cask names one, is rendered from the same release and goes to the tap in the same commit as the formula, as `Casks/<template's name>`, so the tap never holds a formula and a cask from different releases.

## A cask beside a source formula

In source mode, formula.cask names a cask too, eg for an app the release attaches as a zip (issue Iab013e2). The formula still builds from the tag's checkout, as above. The cask is filled as assets mode fills one: `@@VERSION@@` is the release's version, and each `@@SHA256:<name>@@` is the sum the release's sums file gives for `<name>`, with `{version}` read as the version. The names the cask's placeholders hold are its assets, since formula.assets is not read in source mode, and each is placed once. The sums come from the release repository's release, or from the file `--sums` names, and render then takes `<cask-out>`. publish pushes the cask to `Casks/<template's name>` in the same commit as the formula. formula.repo and formula.assets are still refused in source mode.

In both modes, a placeholder left after filling is refused by name, so a misspelt one cannot ship, and a refusal writes nothing.

In both modes, every line a render writes of its own, its header and the install body it generates, passes `brew style`, so a tap whose CI runs it needs no exception for them. The template's own lines are the project's to keep within Homebrew's style.

## The rendered file's header

In both modes, each file that render writes opens with a header of its own, below any magic comment it keeps. The header says the file was rendered by devbin's formula built-in, names the template by its path from the project root, the tag and the commit the tag names, and says to edit the template rather than the file, which the next render replaces. A template declared with an absolute path is read under the project root too, and named without its leading slashes, so no path on the maintainer's machine reaches the tap.

The template's own header, its leading run of `#` comment and blank lines, is about the template, so it is dropped; a `=begin` block is no part of it. Only what follows the header ships, so only that is validated and filled: a placeholder written in the header is neither counted nor filled, and a template with nothing after its header is refused. A Ruby magic comment in the header, such as `# frozen_string_literal: true`, an Emacs mode line, or an encoding named on the first line, is kept at the top with a blank line after it, since Ruby reads most of them only before the first code.

## Before the tag: check

`bin/devbin formula check` takes no argument and writes nothing. It fills the templates as render does, through the same code, with a stand-in tag, version and commit, and a stand-in sum for each asset, the names formula.assets lists in assets mode and the names a source formula's cask holds, so every refusal above that does not depend on the tag is reached before there is one: a placeholder missing, repeated or left over, the install body and what comes before `@@INSTALL@@`, the post-install step's place, and in assets mode each asset placed once, in the cask as in the formula. It exits 0 saying the template renders, and the cask with it where formula.cask names one, or exits 1 with render's own refusal.

What it cannot read is what only the tag gives: the commit the tag names, and in assets mode the release's sums file, which render reads at the publish.

Every cut runs it at pre-flight, before anything is stamped, tagged or pushed, wherever this built-in is enabled, whatever the cut's own lines say: a formula is published by release.formula's step, by an `after:` line, or by a project command an `after:` line runs, and no reading of those lines could see the last. A project that enables the built-in and publishes outside its cuts is refused for a template its next publish would refuse too. A formula that does not render refuses the cut there, in the same run as every other refusal, naming render's reason, so a release is never public without its formula. It runs for devbin's own formula built-in only: a project whose own handler or `commands.formula.run:` line answers `formula` decides for itself what its publish checks.

## Which release publish publishes

publish is handed no tag. It takes the newest release by the rule the release core's `--patch` reads: the newest X.Y.Z among the tags that match the project's `release.tag` template, which `bin/devbin release check` prints. The core runs each `after:` command with no input and no tag in its environment, so a cut whose `after:` names `bin/devbin formula publish` publishes the release it just made, and a person running it later brings the tap up to the newest release.

It publishes only committed templates. render reads a template as it stands, which is what a person editing it wants to see, but a formula pushed to the tap from bytes no commit holds is the provenance a published install refuses to fake, so publish refuses a template with changes no commit holds.

## The yes

publish names the tap it resolved, and the release, and asks before it pushes. There is no `--yes`. Run by itself, it asks the person at this terminal. Run as a cut's `after:` step, it takes the yes the cut's confirm step was given, whose question named the `after:` commands: the release core hands its `after:` commands `DEVBIN_RELEASE_CONFIRMED`, naming the tag, whenever that step was answered, at its prompt or by `--yes`, and not when it had nothing left to ask about. publish says so when it takes it, and honours it only for exactly the tag it publishes; any other value is ignored and it asks. With nobody to ask it refuses, nothing is published, and the after step says so. A tap that already carries the render asks nothing, so an `after:` step re-run after a cut is quiet.

It writes nothing in this tree. The tap is cloned into a temporary directory that is removed when publish exits, and the clone and the push run with git's terminal prompt off and ssh in batch mode, so publish fails rather than waits for a password. The commit in the tap is `<name> <version>`, made with your own git identity.

## See also

    bin/devbin help install      what a machine install is, and how a project
                                 finds the one Homebrew placed
    bin/devbin help release      the release core, and its after: step
