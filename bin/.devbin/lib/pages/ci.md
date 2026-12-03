    bin/devbin ci [--ref <ref>] [--macos] [--wait [<seconds>]]

Start a run of the project's CI workflow on GitHub by `workflow_dispatch`, print the run it started, and with `--wait` read that run's verdict. It dispatches `release.ci.workflow` (default `tests.yml`) on `<ref>`, the current branch where no ref is given, in `release.repo`, or in the repository of the remote a release pushes to first, through `gh`. The workflow must declare `workflow_dispatch` in its `on:`, and `bin/devbin ci-state --fires` says whether it does: its answer is `dispatch` where a push of the branch starts no run and a dispatch does.

## Why on demand

devbin's own test workflow runs on a push of a release tag, `v*`, and on a dispatch, and on nothing else (issue I811bd27): a push to a branch starts no run. So a commit on `main` has a verdict only when a person asks for one, and this is how to ask. A cut asks for its own: it pushes its candidate's branch and dispatches the workflow on it through the same code as this verb, and tags nothing until that run is green.

## Options

    --ref <ref>        the branch or tag to run on; it must be on the
                       repository the workflow runs in; with no --ref, the
                       current branch, and a detached HEAD is refused
    --macos            pass the workflow's macos input as true, for its macOS
                       leg; without it devbin's tests.yml runs no macOS job
    --wait [<seconds>] read the run's verdict until it ends, at most
                       <seconds>, or release.ci.wait, the bound a cut gives
                       its candidate, when no number is given

## The run it started

Before the dispatch it lists the workflow's dispatch runs on the ref. After it, the run it started is the newest dispatch run on the ref that was not on that list, looked for for up to 120 seconds (`DEVBIN_CI_FIND_SECONDS`). It prints that run's id. With `--wait` the verdict is `bin/devbin ci-state`'s, on the run's commit and ref, with the runs listed before the dispatch passed over: `green`, `failed`, `pending`, `none` or `unknown`, the release core's words.

A newer dispatch on the same ref cancels a run an older one started, as devbin's workflow's `concurrency` key says. A run still going at the bound goes on: read it again with `bin/devbin ci-state <sha>`, or `gh run watch <id>`.

## Exit status

    0   the run started and was found; with --wait, it ended green
    1   with --wait: the run ended and failed
    3   with --wait: the run was still going at the bound
    4   the run could not be started, found or read, or ci refused

It never exits 2, the code devbin gives a command it does not know. It refuses, exit 4, where `release.ci.query` is `-`, the opt-out, or a query of the project's own, since the runs such a query reads come from a workflow devbin does not know. It refuses too where `gh` is not installed, and where the config does not validate.

## The macOS leg

In devbin's own workflow, macOS runs only when `--macos` asks for it (issue Ie737547): GitHub's macOS runners are slow to take a job, and a macOS minute costs ten times a Linux one. A cut's dispatch sends no input, so its candidate has no macOS leg: the cut's local gates are the release's macOS leg. Ask for it when a change touches how the project installs or starts on a clean Mac. A red there blocks no cut: read it, and fix or file what it finds. A workflow that declares no `macos` input refuses a dispatch that sends one.
