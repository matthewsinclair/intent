    bin/devbin test <option> [args...]
    bin/devbin test all

The project's test gates. Each option devbin ships exits non-zero when it fails and seals its verdict in a file. An option is offered when `project.languages` declares its language; `bin/devbin test -h` lists the options active here.

    mix      elixir  mix test
    credo    elixir  mix credo --strict
    rust     rust    cargo test
    swift    swift   xcodebuild test
    lua      lua     busted
    shell    shell   bats tests, in two lanes (below)
    all      every active option in one pass

Arguments after one of these options are added to its command line, apart from devbin's own flags: `bin/devbin test mix --trace` runs `mix test --trace`. Each runs at the project root, apart from `rust`, which runs at `project.cargo_root` when the config names one.

## shell runs in two lanes

Handed nothing, which is what `all` hands it, `shell` runs the project's test directory in two lanes: every test not tagged `serial`, N at a time under `bats --jobs N`, then the tests tagged `serial`, one at a time. Its first line names N and the GNU parallel it found. Without GNU parallel, or with `DEVBIN_TEST_JOBS=1`, it runs one lane, one test at a time, and says why. N is half the CPUs and never fewer than twenty-four. `DEVBIN_TEST_JOBS` sets it, to a whole number or to `all`, every CPU the machine has, and where it is unset `DEVBIN_JOBS` does. The run fails when either lane fails, and when the lanes did not run every test `bats --count` counts, each exactly once. Before its verdict it names each file of the parallel lane with its wall time, the slowest first, then the serial lane's time and the load average at its start and end. Whenever its output has been quiet for a while, it says on stderr how many of the parallel lane's files and tests are done, since bats holds each file's results until every earlier file has printed. Handed paths or bats flags, `shell` runs bats with them, in one lane, and adds `tests` only when none of them is a path, as devbin's own `test bats` does.

A test that cannot share a host with another, eg one that binds a fixed port or writes outside its own temp directory, takes bats's `serial` tag, on the line before it or, for every test in its file, as a file tag:

    # bats test_tags=serial
    # bats file_tags=serial

A project whose suite has a runner of its own, declared as the option's `run:`, calls the same lanes runner in place of bats, once it has exported what its suite needs. devbin exports `DEVBIN_LIB` to every command it runs, and the runner reads a relative directory from wherever it is called, so hand it an absolute one:

    export BATS_LIB_PATH=<your bats library>
    "$DEVBIN_LIB/bats-lanes" <your test directory>

The runner needs bash 5 or later. The suite runs under the bash the PATH finds, which is the bash `bats` and each test start with. So a gate that runs the suite under an older bash, such as macOS's `/bin/bash` 3.2, puts that bash first on PATH and calls the runner as above, and needs no other setting. When the runner itself starts under a bash below 5, it looks for one at 5 or later where Homebrew installs it (`$HOMEBREW_PREFIX/bin/bash`, else `/opt/homebrew/bin/bash` and `/usr/local/bin/bash`) and runs itself again under that bash, once. The PATH does not change, so every test still runs under the older bash, and the run's first line names both bashes. Where it finds none, it refuses and names the fallback: plain `bats` with the project's own flags, in one lane.

## The verdict is a file

A sealed gate writes `tmp/test/<stamp>.<SUFFIX>.out` under the project root, with an `.errors` companion beside it. `<SUFFIX>` names the gate, eg `MIX`, and `<stamp>` is the UTC date and minute, with seconds and then a counter added on a collision. The `.out` log opens with a record of the command line devbin ran, one argument per line.

The `.errors` file starts as an in-flight marker and is sealed when the run ends, so it is EMPTY exactly when a completed run was green: a killed run keeps the marker, and a failed run always leaves its failures or its log tail. Each run prints `verdict: <path>` naming its own seal, and `LATEST_<SUFFIX>.out` and `.errors` follow the newest run. `--purge` after the option deletes that gate's older runs, keeping the newest five, or `RUNLOG_KEEP_RUNS` of them.

## An empty run fails

A run whose output shows it examined nothing (zero tests, zero source files for credo, or no rule asked by critic) is PROMOTED TO FAILED, and the reason is written into the seal: a filter that matches nothing exits 0 and would otherwise read as a pass. Pass `--allow-empty` after the option when an empty run is intended, or declare `grammar: generic` on the option in config, beside a `run:` of its own, to stop the count. `lua` is never promoted, because devbin cannot count its output, and neither is output with no summary line to count, except that of devbin's own `check critic` with arguments. A run whose count devbin could not read, because its own reading of the output failed, is promoted too, with the failure named, and `--allow-empty` does not cover it.

## The seal line

Each sealed gate also prints one line for a program to read, as the last line of its report, and writes the same line into its `.out` log after `commit at close`:

    devbin| seal: devbin-seal/1 {"verdict":"green","exit":0,"grammar":"shell","gate":"SHELL","counts":{"passed":41,"failed":0,"skipped":1},"examined":null,"commit":"<sha>","commit_at_close":"<sha>","log":"tmp/test/<stamp>.SHELL.out","errors":"tmp/test/<stamp>.SHELL.errors"}

A program that runs devbin takes each stdout line that starts with `devbin| seal: devbin-seal/1 ` and reads the rest of it as one JSON object. A verb that runs several gates prints one line at the end of each gate's report, so read all of stdout, not only its last line. A gate that runs inside another gate's command writes its line only into its own `.out`, so a parent's log and console hold only the parent's line. devbin knows such a gate by `DEVBIN_GATE_PARENT`, which a gate puts in its command's environment and which reaches each process below it. So a program that runs devbin to read its seal line starts devbin without it, eg `env -u DEVBIN_GATE_PARENT bin/devbin test all`. A devbin that a gate's command starts without it, as under `env -i` or ssh, prints its own line onto its parent's console. The fields, in their order:

    verdict          green or red, after the empty-run promotion; refused (below)
    exit             the tool's own exit code, or null when a signal ended the run
    grammar          the declared grammar's name
    gate             the suffix that names the gate's files
    counts           null, or passed, failed, and skipped, each an integer or null
    examined         the files credo or critic examined, or null
    commit           the commit at the start: the full sha, with " +dirty" or " +unreadable", or "unknown"
    commit_at_close  the commit at the close, in the same form
    log, errors      the kept pair, relative to the project root; null with --no-out

The counts come from the counter that decides an empty run, and they are null when the grammar has none or when the tool printed no summary line. When devbin's count failed, or gave a reading that is not four fields, each count is null, with a warning, so a reader can tell a gate whose count failed from a gate that counts no tests. cargo's ignored, measured, and filtered-out tests did not run, so they are in no count. A bats skip is a skip: TAP's SKIP directive, a `#`, blanks, and `skip` in any case, with no word character after it. A promoted run reads exit 0 and verdict red. A run that a signal ended reads exit null and verdict red, and its counts are those of what ran before the signal. A count and exit have at most 15 digits. A value outside its set is null, with a warning, so the line holds no absolute path. The line, its LF included, is at most 512 bytes, so it fits one write to a pipe that no other writer can split: a longer one drops gate, then errors, then log.

When devbin cannot write a seal green, the run prints REFUSING A VERDICT, and its console line says verdict refused, with null counts. So does the console line of a run that exited 0 and whose seal is gone at the close, because its directory could not be made again. The `.out` copy, written before the seal, still says green. In these cases only, the two copies differ, and the console's copy rules. Such a gate exits 1, so a reader of the exit alone does not take it as green. Inside `all`, the gate's own exit stays its tool's, the summary refuses its verdict once, under REFUSING A VERDICT, and `all` exits 1. A new field can come within devbin-seal/1, so a reader ignores a field it does not know. A change of a field's type or meaning is devbin-seal/2.

A line is the verdict of one gate, and devbin's exit is the verdict of the whole run. They can differ: a step with no seal, eg an option with no `log:`, prints no line and can still fail the run, and so can `all`'s refusal of its own count. So a reader takes a run as green only when devbin exits 0 and each seal line that it printed says green. A verdict that the reader does not know, a line that it cannot read, and a line of a version that it does not know are each not green. With no line, because the verb ran no sealed gate or the devbin is older than the seal line, the exit is the whole verdict.

## all

`bin/devbin test all` runs every active option not marked `in_all: false`, those named in config first and then the rest in the order above, and does not stop at the first failure. It ends with a count of the options that ran, were inactive here and were skipped, then `FAILED:` naming each failed option and its seal, or `all test options passed`. The summary is a convenience; the seals are the record. It exits non-zero if any option failed, and refuses a verdict if no option ran.

## purge

    bin/devbin test purge [--prior-to <date>] [--dry-run]

`purge` removes old runs from `tmp/test`. One run is a `<stamp>.<SUFFIX>.out` and its `.errors`, and one gate is every run with one `<SUFFIX>`. For each gate, newest first by the time each log was last written, `purge` keeps the newest run, each run that a `LATEST_<SUFFIX>` file names, and the run that gives the gate's verdict on the commit the tree stands on, and every run newer than these. It removes each older run. So the verdict that a gate's runs give on a commit is the same after a purge, or the gate has no run of that commit and runs again: a purge never keeps a green of a commit and removes a later failed run of the same commit. A run still in flight, whose `.progress` file is beside its log, stays.

`--prior-to <date>` also removes each kept run whose log was last written before `<date>`, with each `LATEST_<SUFFIX>` file that names it. `<date>` is a day, `YYYY-MM-DD`, read as 00:00 UTC, or `<n>d`, n whole days before now: `--prior-to 7d` keeps no run that is more than a week old. Any other form is refused with the usage, and exits 1.

`--dry-run` prints each file that `purge` would remove, and removes nothing.

`purge` removes only run files, and each `LATEST_<SUFFIX>` file whose run is gone. It never removes another file, never enters a directory under `tmp/test`, and never follows a link: it refuses a `tmp/test` that is a link or is reached through one. It is not an option of `test`, so `test all` never runs it. In a project that declares a `test` option named `purge`, or that runs `test` through a handler or a `run:` of its own, the project's own runs in its place.

## Adding, replacing and dropping options

In `bin/.devbin/config.yaml`:

    commands:
      test:
        options:
          e2e:               # a new option, sealed as E2E
            run: mix test --only e2e
            log: true
            grammar: mix
            in_all: false    # runs by name, left out of `all`
          app:               # a new option, run on macOS alone
            run: xcodebuild test -scheme App
            log: true
            grammar: xcodebuild
            platforms:       # inactive here on any other host
              - macos
          mix:               # a new command line; keeps MIX and its grammar
            run: mix test --exclude e2e
          credo:
            enabled: false   # not offered here

A new option is offered whatever the languages, and is sealed only if it declares `log:` (`true`, or a suffix of its own). `grammar:` names the reader that extracts its failures and counts what it ran, one of `mix`, `credo`, `cargo`, `xcodebuild`, `lua`, `shell`, `critic` or `generic`; `generic` is the default, and it and `lua` count nothing. `log: false` beside a `run:` of the option's own runs it unsealed; `log:` or `grammar:` with no `run:` beside it changes nothing, and `bin/devbin doctor` fails it. `platforms:` lists the platform words an option runs on, `macos` or `linux`: on any other host it is inactive here, counted on `all`'s count line and named by `help --why`, never failed. A `run:` is split into words and never given to a shell, so quotes, `$`, `;` and redirections are literal. `bin/devbin devbin` names the annotated reference config, which lists every key.

## What is active here

Where `test` is offered here, `bin/devbin help test` prints an "In this project:" block below this page: where the command and each active option resolve from, then the options not offered here and why. `bin/devbin help --why` shows the same for every command. Asking for an option that is not offered here is refused with that reason.
