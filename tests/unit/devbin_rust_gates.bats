#!/usr/bin/env bats
# The `int` rust gates reach the cargo workspace, and do not drift from CI.
#
# WHAT WENT WRONG, AND WHY NOTHING NOTICED FOR A DAY. `a1a949c` moved all native
# code to `native/rust/`, deleting the root `Cargo.toml`. Every catalogue-derived
# cargo line in devbin -- `test rust`, `check clippy`, `fmt rust`, and the
# `check format` builtin's rust arm -- runs in a subshell at PROJECT_ROOT, which
# is the right default (a declared `run:` is a project command). Every one died
# with `could not find Cargo.toml`, and stayed dead until matts ran one by hand.
#
# **CI WAS GREEN THE WHOLE TIME.** `.github/workflows/rust.yml` sets
# `working-directory: native/rust` and was updated by the move; devbin was not.
# The same checks, two homes, one of them followed the tree. That is the defect
# this file exists to catch -- not the missing manifest, which is a symptom, but
# **the two homes disagreeing**, which is the cause and which nothing observed.
#
# So the load-bearing test here is `every cargo check CI runs has a devbin twin`.
# It would have gone red at the moment `working-directory:` was added, a day
# before anyone ran the gate. The other tests are cheaper facts that hold the
# premises that one rests on.
#
# WHY NOT JUST PUT A Cargo.toml BACK AT THE ROOT. It is what the move deleted,
# and `bin/.devbin/cmd/prepush` now refuses a push that reintroduces a second
# workspace manifest outside `crates/`. Test 1 pins the same invariant here, so
# the two agree rather than one silently undoing the other.

load "../lib/test_helper.bash"

ROOT="${INTENT_PROJECT_ROOT}"
CONFIG="${ROOT}/bin/.devbin/config.yaml"
WORKFLOW="${ROOT}/.github/workflows/rust.yml"

# The cargo command lines devbin will actually run, one per line.
# THE WRAPPER IS NOT PART OF THE COMMAND LINE UNDER TEST. Every `run:` line is
# prefixed with `bin/.devbin/cmd/measured --exec`, which stamps the run's
# referent and then becomes the command; these tests are about the cargo
# invocation that follows it. Stripping the prefix here keeps that subject
# intact -- and this extractor going blind is not a silent failure, because the
# `found -ge 3` floor below refuses to pass on zero lines. It fired on exactly
# that when the wrapper first landed.
DEVBIN_RUN_WRAPPER="bin/.devbin/cmd/measured --exec "

#
# A LINE MAY OPEN WITH `env NAME=value`, and it is kept, because the value is
# part of the check: the doc twin gates only under RUSTDOCFLAGS (issue 0501).
devbin_cargo_lines() {
  sed -n 's/^ *run: \(.*\)$/\1/p' "$CONFIG" |
    sed "s|^${DEVBIN_RUN_WRAPPER}||" |
    grep -E '^(env ([A-Z_][A-Z0-9_]*=[^ ]* )+)?cargo ' || true
}

# Every `run:` line, wrapper prefix intact, for the pin below.
devbin_run_lines() {
  sed -n 's/^ *run: \(.*\)$/\1/p' "$CONFIG"
}

# The cargo command lines CI runs. `rust.yml` is the only workflow that stands
# in the workspace, so it is the only one whose bare `cargo` lines are comparable.
#
# EACH LINE CARRIES ITS STEP'S OWN `env:`, WRITTEN AS `env NAME=value cargo ...`,
# which is the one form a devbin `run:` line can take. Until issue 0501 this read
# `run:` alone, and CI's doc step gated under RUSTDOCFLAGS while its devbin twin
# ran bare and reported: the same command, two verdicts, and this test green over
# both. The 3.2.0 tag passed `int check doc` with CI's doc step red on it.
#
# THE JOB'S `env:` IS NOT READ, DELIBERATELY. It blanks the XDG_* variables so the
# fixtures stay off the runner's own directories; that is the runner's
# isolation, not a flag of any check, and a devbin gate runs on a machine whose
# XDG paths are the user's.
ci_cargo_lines() {
  awk '
    /^      - name:/ { env = ""; inenv = 0; next }
    /^        env:[[:space:]]*$/ { inenv = 1; next }
    inenv && /^          [A-Z_][A-Z0-9_]*: / {
      k = $1; sub(/:$/, "", k)
      v = $0; sub(/^          [A-Z_][A-Z0-9_]*: /, "", v)
      env = env k "=" v " "
      next
    }
    /^        [a-z]/ { inenv = 0 }
    /^ *run: cargo / {
      l = $0; sub(/^ *run: /, "", l)
      print (env == "" ? "" : "env " env) l
    }
  ' "$WORKFLOW"
}

# Strip the two compensators that exist ONLY because devbin does not stand in
# the workspace, so what remains is the check itself and can be compared.
#
#   --manifest-path native/rust/Cargo.toml   cargo's answer to "not here"
#   --all on a fmt line                      required because that manifest is
#                                            VIRTUAL: without it cargo reports
#                                            `Failed to find targets` and exits
#                                            1, which reads exactly like a
#                                            formatting finding
#
# Anything else that differs is real drift and must fail.
normalise() {
  sed -e 's| --manifest-path native/rust/Cargo\.toml||' \
    -e 's|^cargo fmt --all|cargo fmt|'
}

# The `check` options and the command lines they run, as `<line><TAB><name>`,
# one per line, the wrapper prefix stripped as devbin_cargo_lines strips it. The
# line comes first so that `normalise` reads it as it reads any other line.
check_option_lines() {
  awk -v wrap="$DEVBIN_RUN_WRAPPER" '
    /^  [a-z][a-z0-9_-]*:[[:space:]]*$/ { incheck = ($1 == "check:"); next }
    incheck && /^      [a-z][a-z0-9_-]*:[[:space:]]*$/ { name = $1; sub(/:$/, "", name); next }
    incheck && /^        run: / {
      l = $0; sub(/^        run: /, "", l)
      if (index(l, wrap) == 1) l = substr(l, length(wrap) + 1)
      print l "\t" name
    }
  ' "$CONFIG"
}

@test "there is no cargo workspace manifest at the project root" {
  # The premise of every --manifest-path below, and the invariant cmd/prepush
  # enforces at push time. If this fails, the tree moved back and the gates
  # need rereading rather than the test relaxing.
  [ ! -f "${ROOT}/Cargo.toml" ]
}

@test "the workspace manifest is where the gates say it is" {
  [ -f "${ROOT}/native/rust/Cargo.toml" ]
}

@test "every cargo line devbin runs names the workspace manifest" {
  local line found=0
  while IFS= read -r line; do
    [ -n "$line" ] || continue
    found=$((found + 1))
    if [[ "$line" != *"--manifest-path native/rust/Cargo.toml"* ]]; then
      echo "devbin cargo line does not reach the workspace: $line" >&2
      return 1
    fi
  done < <(devbin_cargo_lines)
  # A config that declares NO cargo line is the state this whole file was
  # written about -- the gates falling back to the catalogue's root-relative
  # defaults. Passing on zero lines would be the exact false green.
  [ "$found" -ge 3 ]
}

@test "every fmt line devbin runs carries --all" {
  local line
  while IFS= read -r line; do
    case "$line" in
      cargo\ fmt*)
        if [[ "$line" != *"--all"* ]]; then
          echo "cargo fmt without --all on a virtual manifest exits 1 as 'Failed to find targets': $line" >&2
          return 1
        fi
        ;;
    esac
  done < <(devbin_cargo_lines)
}

@test "every cargo check CI runs has a devbin twin with the same flags" {
  local ci_line normalised twins
  twins="$(devbin_cargo_lines | normalise)"
  [ -n "$twins" ] || {
    echo "devbin declares no cargo lines at all -- the gates are on catalogue defaults" >&2
    return 1
  }
  while IFS= read -r ci_line; do
    [ -n "$ci_line" ] || continue
    normalised="$(printf '%s\n' "$ci_line" | normalise)"
    if ! printf '%s\n' "$twins" | grep -qxF "$normalised"; then
      echo "CI runs a check devbin does not, or runs it with different flags:" >&2
      echo "  CI:     $ci_line" >&2
      echo "  devbin: $twins" >&2
      return 1
    fi
  done < <(ci_cargo_lines)
}

@test "RUST_LINTS is every check option that twins a cargo step of rust.yml, in rust.yml's order" {
  # THE ONE LIST THE CUT RUNS TWICE (hv decision 218): `preflight lints` runs
  # it before anything is stamped, and `gate rust` at the gates. A lint step
  # that rust.yml gains, with its devbin twin, must join it, or the cut runs
  # that step in neither place. A step whose twin is no `check` option, eg
  # `cargo test`, is not a lint.
  # shellcheck source=../../bin/.devbin/cmd/shared/rustlints.lib
  . "${ROOT}/bin/.devbin/cmd/shared/rustlints.lib"
  local options ci_line normalised name twins=""
  options="$(check_option_lines | normalise)"
  while IFS= read -r ci_line; do
    [ -n "$ci_line" ] || continue
    normalised="$(printf '%s\n' "$ci_line" | normalise)"
    name="$(printf '%s\n' "$options" | awk -F '\t' -v line="$normalised" '$1 == line { print $2; exit }')"
    [ -z "$name" ] || twins="${twins:+$twins }$name"
  done < <(ci_cargo_lines)
  [ "$RUST_LINTS" = "$twins" ] || {
    echo "RUST_LINTS is not the check options that twin rust.yml's cargo steps, in its order:" >&2
    echo "  RUST_LINTS: $RUST_LINTS" >&2
    echo "  the twins:  ${twins:-(none: the readers are blind)}" >&2
    return 1
  }
}

@test "check format reaches the workspace" {
  # Deliberately asserts the INVOCATION, not the verdict. Four sessions share
  # this tree, so a peer's mid-edit unformatted file would make a verdict
  # assertion fail for a reason that has nothing to do with this gate. Both a
  # green and a red run pass here; only the broken-invocation signatures fail.
  #
  # `fmt rust` is NOT exercised: it MUTATES, and a test that reformats a peer's
  # in-flight files is worse than the defect it guards. Its command line is
  # covered structurally above.
  run bash -c "cd '$ROOT' && bin/int check format 2>&1"
  [[ "$output" != *"could not find"*"Cargo.toml"* ]]
  [[ "$output" != *"Failed to find targets"* ]]
}

@test "the set of disabled gates is pinned" {
  # `enabled: false` removes a gate from `int check all` AND from help, so a
  # disabled gate is invisible rather than merely off. That is the right lever,
  # but it is one that silently shrinks what "all" means -- so the set is pinned
  # rather than the mechanism forbidden: turning a gate off becomes a deliberate
  # act with a test to update, instead of a config line nobody reviews. Each
  # entry should carry its reason in config.yaml beside the flag.
  #
  # THE SET IS NOW EMPTY, AND IT CAUGHT THE CHANGE GOING THE OTHER WAY. The pin
  # read `toolchain ` from 2026-08-16, when `check toolchain` was disabled for
  # dying on a `.tool-versions` this project deliberately does not have. hv ruled
  # on 2026-08-19 that a project legitimately declaring no pin must not read as a
  # violation, so `2870b99d` made the arm report-and-pass and re-enabled the
  # gate -- and did not touch this pin, which went red the next run. A tripwire
  # written for gates being switched OFF fired on one being switched back ON,
  # which is the pin working rather than the pin being in the way.
  local disabled enabled
  # `[a-z0-9_-]` and not `[a-z-]`: the first mutation of this test disabled a gate
  # called `clippy2` and the extractor SILENTLY DID NOT SEE IT, so the test passed
  # over exactly the change it exists to catch. A needle that skips the names
  # nobody has invented yet is the allowlist-versus-needle-list lesson, one file
  # over, in a test written the same day.
  disabled="$(grep -B1 '^ *enabled: false' "$CONFIG" | sed -n 's/^ *\([a-z][a-z0-9_-]*\):$/\1/p' | sort | tr '\n' ' ')"

  # THE POSITIVE CONTROL IS REQUIRED BY THE EXPECTED VALUE BEING EMPTY, and
  # without it this assertion is the strictly weaker test that replaced it.
  # An empty needle result has two causes -- nothing is disabled, or the
  # extractor stopped matching the config's shape -- and `= ""` cannot tell them
  # apart, so a config restructure that blinded the grammar would turn this
  # green. That is the `clippy2` failure above with the polarity flipped, and it
  # arrives by editing the config rather than by editing a gate.
  #
  # So the same needle is driven at the opposite polarity, where the answer is
  # known to be non-empty: if the extractor can still see `enabled: true` it can
  # see `enabled: false`, and the empty set above is a fact about the config
  # rather than a fact about the grep.
  enabled="$(grep -B1 '^ *enabled: true' "$CONFIG" | sed -n 's/^ *\([a-z][a-z0-9_-]*\):$/\1/p' | sort | tr '\n' ' ')"
  [ -n "$enabled" ]

  [ "$disabled" = "" ]
}

@test "the declared language set is pinned" {
  # NOT tidiness. `commands.check.options.format.run` replaces devbin's
  # multi-language format builtin with ONE command line, because devbin refuses
  # to derive a check for a language whose `fmt` arm the config overrides. That
  # is equivalent while the languages are shell (no formatter) and rust -- and a
  # THIRD language's format check would then silently not happen. This is the
  # tripwire that makes adding one a decision rather than an accident.
  local langs
  langs="$(sed -n '/^  languages:/,/^[^ ]/p' "$CONFIG" | sed -n 's/^ *- \(.*\)$/\1/p' | sort | tr '\n' ' ')"
  [ "$langs" = "rust shell " ]
}

@test "EVERY gated run: line carries the referent wrapper" {
  # THE INVARIANT THE WRAPPER INTRODUCES, and it fails silently without a pin:
  # a `run:` line added or edited without the prefix runs perfectly, goes green,
  # and seals a verdict that names no tree. That is the whole defect the wrapper
  # exists to close, reachable by forgetting one path in a config file.
  #
  # `int measured` prints NONE RECORDED for such a run rather than omitting it,
  # so the loss is visible -- but visible at read time, to whoever thinks to
  # look. This is the check that does not rely on someone looking.
  #
  # THE CUT'S STAMP STEPS ARE THE ONE EXCEPTION (ST0091 WP-01). devbin's release
  # core reads a derived step's stdout as the paths the release owns, and the
  # wrapper prints its referent on stdout, so a wrapped step would hand the core
  # a path that is not one. A stamp step writes the release's files and seals no
  # verdict, so there is no verdict for the referent to name.
  local line found=0
  while IFS= read -r line; do
    [ -n "$line" ] || continue
    [[ "$line" != bin/.devbin/cut/stamp\ * ]] || continue
    found=$((found + 1))
    if [[ "$line" != "${DEVBIN_RUN_WRAPPER}"* ]]; then
      echo "this gate seals a verdict that names no tree -- it lacks the referent wrapper:" >&2
      echo "  run: $line" >&2
      echo "  fix: run: ${DEVBIN_RUN_WRAPPER}$line" >&2
      return 1
    fi
  done < <(devbin_run_lines)
  # Zero `run:` lines would pass the loop vacuously, which is the same false
  # green this file was written about.
  [ "$found" -ge 5 ] || {
    echo "expected at least 5 declared run: lines, found $found" >&2
    return 1
  }
}
