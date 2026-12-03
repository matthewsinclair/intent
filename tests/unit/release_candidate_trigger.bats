#!/usr/bin/env bats
# The workflow a cut reads starts on a release tag and by dispatch alone, and a
# release's candidate run carries rust.yml's job and the Linux packages (issue
# If9db915, vc decisions 142 and 143; ST0091 WP-04, AC-04.1;
# devbin#I811bd27).
#
# ST0091 AT-04.1 cites this file for AC-04.1. AC-04.1's text records the
# triggers that ST0091 delivered on 2026-11-10: tests.yml and linux-release.yml
# on the candidate's push, and the macOS legs on the candidate. hv decision 97
# (2026-11-24) took the macOS legs off the candidate, and issue If9db915
# (2026-12-03) moved tests.yml to a release tag and a dispatch, and rust.yml and
# linux-release.yml to a call and a dispatch. These rows test the triggers in
# force now.
#
# THE CUT READS ONE WORKFLOW'S RUN, ON ITS CANDIDATE. devbin's release core
# pushes the release commit to its candidate (release.publish.candidate) and
# reads release.ci.workflow's run there, tests.yml's, before it tags anything.
# A push of the candidate starts no run of tests.yml, so the core starts one by
# workflow_dispatch where `bin/devbin ci-state --fires` answers `dispatch`, and
# its pre-flight refuses a workflow that answers `quiet`. The first test asks
# the same reader of HEAD, so a trigger that the cut cannot start goes red at
# the commit that breaks it rather than at the next cut.
#
# A RELEASE TAG STARTS tests.yml, AND ONLY A DISPATCH STARTS IT ELSE. Its tag
# filter is release.tag with {version} as `*`. No push to a branch and no pull
# request starts tests.yml, rust.yml or linux-release.yml.
#
# THAT ONE RUN CARRIES THE RUST LEG AND THE LINUX PACKAGES. tests.yml calls
# rust.yml for a candidate or a run by hand, and linux-release.yml for a
# candidate. Each call's `if:` and test-summary's rule for its leg key on the
# candidate's ref. A prefix that drifted from the one the cut pushes would skip
# a leg AND excuse the skip, so the run would read green with a leg missing.
# The third test holds each of those keys to the prefix config names. The cut
# takes its assets from the same run (release.assets.workflow), and its attach
# takes every file of every artifact of that run, so the third test also holds
# tests.yml, rust.yml and the local actions they use to uploading none.
#
# THE macOS LEGS RUN ONLY WHEN A RUN BY HAND ASKS FOR THEM (hv decision 97).
# The cut's local macos leg on rhadamanth is its macOS proof, and the cut's
# dispatch passes no input. tests.yml's test-macos job, test-summary's
# macOS-leg rule, the macos input that tests.yml passes to rust.yml, and
# rust.yml's macOS matrix entry each key on one expression: a dispatch whose
# macos input is true. The last test holds each of those sites to that key,
# holds each macos input to a boolean, and holds test-summary's gate line to
# pass each leg's rule with that leg's result.

load "../lib/test_helper.bash"

WF="${INTENT_PROJECT_ROOT}/.github/workflows"

# The value that `release check` prints for <key> in its declaration (eg
# publish.candidate, tag, ci.workflow, assets.workflow): the one config names,
# declared or devbin's default. Asked at the project root, since the helper's
# setup() stands each test in a directory outside the project.
release_decl() {
  (cd "${INTENT_PROJECT_ROOT}" && bin/devbin release check 2>/dev/null) |
    awk -v key="$1" '$1 == key { print $2; exit }'
}

# The keys directly under `on:` in workflow <file>, one a line.
on_keys() {
  awk '
    /^on:[[:space:]]*$/ { inon = 1; next }
    inon && /^[^[:space:]#]/ { inon = 0 }
    inon && /^  [A-Za-z_-]+:/ { k = $1; sub(/:.*$/, "", k); print k }
  ' "$1"
}

# The keys directly under `on:` -> `push:` in workflow <file>, one a line.
push_trigger_keys() {
  awk '
    /^on:[[:space:]]*$/ { inon = 1; next }
    inon && /^[^[:space:]#]/ { inon = 0; inpush = 0 }
    inon && /^  push:[[:space:]]*$/ { inpush = 1; next }
    inon && /^  [^[:space:]#]/ { inpush = 0 }
    inpush && /^    [A-Za-z_-]+:/ { k = $1; sub(/:.*$/, "", k); print k }
  ' "$1"
}

# The filters on the `tags:` line under `on:` -> `push:` in workflow <file>,
# one a line, each with its quotes taken off.
push_tag_filters() {
  awk '
    BEGIN { q = sprintf("%c", 39) }
    /^on:[[:space:]]*$/ { inon = 1; next }
    inon && /^[^[:space:]#]/ { inon = 0; inpush = 0 }
    inon && /^  push:[[:space:]]*$/ { inpush = 1; next }
    inon && /^  [^[:space:]#]/ { inpush = 0 }
    inpush && /^    tags:/ {
      v = $0
      sub(/^    tags:[[:space:]]*\[/, "", v)
      sub(/\][[:space:]]*$/, "", v)
      n = split(v, f, ",")
      for (i = 1; i <= n; i++) {
        gsub(/[[:space:]"]/, "", f[i])
        gsub(q, "", f[i])
        print f[i]
      }
    }
  ' "$1"
}

# The `type:` of input <input> under `on:` -> <trigger> -> `inputs:` in
# workflow <file>.
input_type() {
  awk -v trig="$2" -v name="$3" '
    /^on:[[:space:]]*$/ { inon = 1; next }
    inon && /^[^[:space:]#]/ { exit }
    inon && /^  [^[:space:]#]/ { intrig = ($0 ~ "^  " trig ":"); ininputs = 0; inname = 0; next }
    intrig && /^    [^[:space:]#]/ { ininputs = ($0 ~ /^    inputs:/); inname = 0; next }
    ininputs && /^      [^[:space:]#]/ { inname = ($0 ~ "^      " name ":"); next }
    inname && /^        type:/ { v = $0; sub(/^        type:[[:space:]]*/, "", v); print v; exit }
  ' "$1"
}

# The `<key>:` line of job <job> in workflow <file>.
job_line() {
  awk -v job="$2" -v key="$3" '
    $0 ~ "^  " job ":[[:space:]]*$" { injob = 1; next }
    injob && /^  [^[:space:]#]/ { injob = 0 }
    injob && $0 ~ "^    " key ":" { print; exit }
  ' "$1"
}

@test "AT-04.1: the cut starts release.ci.workflow on its candidate by dispatch, as committed at HEAD" {
  local tmpl ref line rc=0
  tmpl="$(release_decl publish.candidate)"
  echo "publish.candidate: ${tmpl:-(not read)}"
  [ -n "$tmpl" ]
  ref="${tmpl//\{tag\}/v0.0.0}"
  cd "${INTENT_PROJECT_ROOT}"
  line="$(bin/devbin ci-state --fires "$ref" "$(git rev-parse HEAD)" VERSION 2>/dev/null)" || rc=$?
  echo "ci-state --fires $ref: rc=$rc: $line"
  [ "$rc" -eq 0 ]
  [ "${line%%$'\t'*}" = "dispatch" ]
}

@test "AT-04.1: a release tag starts tests.yml, and no branch push or pull request starts tests.yml, rust.yml or linux-release.yml" {
  local tmpl want filters tests_on tests_push rust_on assets_on
  tmpl="$(release_decl tag)"
  echo "tag: ${tmpl:-(not read)}"
  [ -n "$tmpl" ]
  want="${tmpl//\{version\}/*}"
  filters="$(push_tag_filters "$WF/tests.yml")"
  tests_on="$(on_keys "$WF/tests.yml")"
  tests_push="$(push_trigger_keys "$WF/tests.yml")"
  rust_on="$(on_keys "$WF/rust.yml")"
  assets_on="$(on_keys "$WF/linux-release.yml")"
  echo "tests.yml on: ${tests_on//$'\n'/, }; push: ${tests_push//$'\n'/, }; tags: ${filters//$'\n'/, }"
  echo "rust.yml on: ${rust_on//$'\n'/, }"
  echo "linux-release.yml on: ${assets_on//$'\n'/, }"
  [ "$filters" = "$want" ]
  [ "$tests_push" = "tags" ]
  [ "$tests_on" = "push"$'\n'"workflow_dispatch" ]
  [ "$rust_on" = "workflow_call"$'\n'"workflow_dispatch" ]
  [ "$assets_on" = "workflow_call"$'\n'"workflow_dispatch" ]
}

@test "AT-04.1: a candidate's run carries rust.yml's job and the Linux packages, keyed on the prefix config names" {
  local tmpl key dispatch="github.event_name == 'workflow_dispatch'" ci assets
  local rust_uses rust_if rust_leg linux_uses linux_if linux_leg uploads up_rc=0
  tmpl="$(release_decl publish.candidate)"
  [ -n "$tmpl" ]
  key="startsWith(github.ref, 'refs/heads/${tmpl%%\{tag\}*}')"
  ci="$(release_decl ci.workflow)"
  assets="$(release_decl assets.workflow)"
  rust_uses="$(job_line "$WF/tests.yml" rust uses)"
  rust_if="$(job_line "$WF/tests.yml" rust if)"
  rust_leg="$(grep -m1 '^ *rust_leg=' "$WF/tests.yml")"
  linux_uses="$(job_line "$WF/tests.yml" linux-release uses)"
  linux_if="$(job_line "$WF/tests.yml" linux-release if)"
  linux_leg="$(grep -m1 '^ *linux_leg=' "$WF/tests.yml")"
  # grep's exit 1 is "no line matched". 0 is an upload, and 2 is a file or
  # directory it could not read, so neither passes.
  uploads="$(grep -rn 'actions/upload-artifact' "$WF/tests.yml" "$WF/rust.yml" "${INTENT_PROJECT_ROOT}/.github/actions")" || up_rc=$?
  echo "key: $key"
  echo "ci.workflow: ${ci:-(not read)}; assets.workflow: ${assets:-(not read)}"
  echo "rust uses: $rust_uses"
  echo "rust if: $rust_if"
  echo "rust_leg: $rust_leg"
  echo "linux-release uses: $linux_uses"
  echo "linux-release if: $linux_if"
  echo "linux_leg: $linux_leg"
  echo "uploads in tests.yml, rust.yml or .github/actions: grep rc=$up_rc: ${uploads:-(none)}"
  [ "$ci" = "tests.yml" ]
  [ "$assets" = "$ci" ]
  [ "$rust_uses" = "    uses: ./.github/workflows/rust.yml" ]
  [ "$rust_if" = "    if: \${{ $key || $dispatch }}" ]
  [ "$rust_leg" = "          rust_leg=\"\${{ $key || $dispatch }}\"" ]
  [ "$linux_uses" = "    uses: ./.github/workflows/linux-release.yml" ]
  [ "$linux_if" = "    if: \${{ $key }}" ]
  [ "$linux_leg" = "          linux_leg=\"\${{ $key }}\"" ]
  [ "$up_rc" -eq 1 ]
}

@test "AT-04.1: the macOS legs run only when a run by hand asks for them" {
  local key="github.event_name == 'workflow_dispatch' && inputs.macos == true"
  local macos_if macos_leg pass os gate tests_in call_in rust_in
  macos_if="$(job_line "$WF/tests.yml" test-macos if)"
  macos_leg="$(grep -m1 '^ *macos_leg=' "$WF/tests.yml")"
  pass="$(grep -m1 '^ *macos: [$]' "$WF/tests.yml")"
  os="$(grep -m1 '^ *os: ' "$WF/rust.yml")"
  gate="$(grep -m1 'needs.test-linux.result' "$WF/tests.yml")"
  tests_in="$(input_type "$WF/tests.yml" workflow_dispatch macos)"
  call_in="$(input_type "$WF/rust.yml" workflow_call macos)"
  rust_in="$(input_type "$WF/rust.yml" workflow_dispatch macos)"
  echo "test-macos if: $macos_if"
  echo "macos_leg: $macos_leg"
  echo "macos passed to rust.yml: $pass"
  echo "os: $os"
  echo "gate: $gate"
  echo "macos input types: tests.yml dispatch ${tests_in:-(none)}, rust.yml call ${call_in:-(none)}, rust.yml dispatch ${rust_in:-(none)}"
  [ "$macos_if" = "    if: \${{ $key }}" ]
  [ "$macos_leg" = "          macos_leg=\"\${{ $key }}\"" ]
  [ "$pass" = "      macos: \${{ $key }}" ]
  [ "$os" = "        os: \${{ fromJSON(($key) && '[\"ubuntu-latest\",\"macos-latest\"]' || '[\"ubuntu-latest\"]') }}" ]
  [ "$gate" = '          if [ "${{ needs.test-linux.result }}" == "success" ] && leg_ok "${{ needs.test-macos.result }}" "$macos_leg" && leg_ok "${{ needs.rust.result }}" "$rust_leg" && leg_ok "${{ needs.linux-release.result }}" "$linux_leg"; then' ]
  [ "$tests_in" = boolean ]
  [ "$call_in" = boolean ]
  [ "$rust_in" = boolean ]
}
