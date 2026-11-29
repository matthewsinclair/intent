    bin/devbin devbin [templates|bash|--version]

Help about the framework itself, not about this project. `help` answers "what can this project do"; this answers "what is the thing under bin/ and how do I work on it".

## Forms

    (bare)       the seam, the name this install answers as, where the
                 reference config and long-form guides are, and, when
                 vendored, where upgrades come from
    templates    what `bin/devbin new <cmd>` scaffolds from
    bash         the path of the bash that devbin's handlers run on
    --version    devbin's own version and the commit its bytes came from

`help` is the bare form; `-v` and `version` are `--version`. Printing is the job, so each form exits 0 when it can answer. An unknown form prints the usage line and exits 1, and a broken install manifest makes the bare form and `--version` refuse (below).

## The bash devbin runs under

`bin/devbin devbin bash` prints one path on stdout and nothing else: the bash that PATH finds, when it is at devbin's floor (bash 5 or later), because every handler runs on that bash; else the first bash at the floor that devbin's own search finds, the one its floor refusal says to put first on PATH. When no bash meets the floor, it prints that refusal on stderr and exits 1.

It answers under any bash, macOS's `/bin/bash` 3.2 included, before devbin refuses a bash below its floor, so a caller that runs below the floor can ask it, eg a test helper: `bash5="$(bin/devbin devbin bash)"`. The caller keeps no copy of the floor or of the search. A caller's own first choice of bash stays in the caller. The answer comes before devbin reads the project's config, so no config changes it.

## The seam

In a project, devbin is vendored:

    bin/devbin, devbin's runtime     devbin's -- replaced wholesale by upgrade
    config.yaml, cmd/, help/, howto/ yours -- never overwritten by install or upgrade

`install` writes a starter `config.yaml` only where there is none. The overview prints where the runtime is, derived from where it is actually running.

The long-form guides are named where they are on this machine: for Homebrew's devbin, the guides the formula installs beside its README, named through Homebrew's opt link for devbin; in a project, those of the install its upgrades read. Where no install this machine names carries them, the line says why.

## Whose version --version reports

devbin's, as recorded in the install manifest, not the project's: that is `bin/devbin --version`. If a project's manifest exists but records no devbin version, the bare form and `--version` refuse with exit 1 rather than print the project's version under devbin's name. With no manifest at all they fall back to the project's version file: right in devbin's own source checkout, where the project is devbin, and wrong in a vendored project, where `bin/devbin doctor` fails the missing manifest.
