//! **`intent critic` -- the surface `tests/unit/intent_critic.bats` guarded,
//! carried onto the binary that now provides it (ST0056, the `bin/` prune).**
//!
//! The v2 file's arms ran against `bin/intent_critic`, a population-A script
//! the prune deletes. The standard applied is vc's, from
//! `no_absolute_home_paths`: **does v3 cover the PROPERTY** -- not does the v2
//! test still pass, because a passing test whose subject is being deleted is
//! evidence about the past. Most of its properties are covered and are asserted
//! here against the shipped binary. The rest are not carried, and each is named
//! below rather than dropped in silence.
//!
//! **THE v2 FILE IS STILL PRESENT AND STILL GREEN, AND THAT IS DELIBERATE.**
//! The `bin/` delete is held on an hv ruling, so for as long as it is held both
//! files run. This is a migration in flight, not a second home to be resolved
//! by deleting whichever copy a reader meets first: `tests/unit/intent_critic.bats`
//! goes WITH its subject, in the one commit that removes population A, or it
//! does not go at all.
//!
//! # What v3 does BETTER, so the migration is not read as a downgrade
//!
//! v2's JSON was a bare array of findings, so `[]` was its whole answer for a
//! clean run and **a run that examined nothing was byte-identical to a run that
//! examined everything and found nothing.** v3 emits an object carrying
//! `armed`, `asked`, `census`, `refused` and `total` beside `findings`, and its
//! text mode says so in words: _a clean result covers what was ASKED and says
//! nothing about the rest_. That is the denominator discipline this estate has
//! been adding everywhere, already present here.
//!
//! # THE PROPERTIES THAT DID NOT COME ACROSS
//!
//! **Some are retirements with their subject**, needing no decision: v2's arm 1
//! (`bin/intent_critic` exists and is executable) and arm 21 (`intent critic`
//! dispatches to `bin/intent_critic`) are about a script that will not exist.
//! v2's arm 2 asserts the v2 usage STRING (`intent critic <lang>`), which is
//! v2's rendering of its own help; clap owns that now.
//!
//! **TWO WERE LIVE DIVERGENCES WHERE v2 REFUSED AND v3 ANSWERED SUCCESS. ONE
//! IS CLOSED AND ONE IS STILL OPEN.** They were pinned below as assertions on
//! TODAY's behaviour, not endorsed -- the technique `plugin_surface.rs` uses:
//! couple the record to the behaviour, so that fixing either one REDS THE ARM
//! and sends the next reader back to this header instead of letting the
//! divergence be absorbed by a quiet edit. **That coupling worked as designed:
//! the second divergence was fixed on 2026-09-12 and the arm reddened**, which
//! is why this header changed in the same commit as the code.
//!
//! **(1) A BARE `intent critic <lang>` ASKS NOTHING OVER ZERO FILES AT EXIT 0,
//! AND THE OUTPUT, NOT THE EXIT, SAYS SO.** v2 exited 2 with _no files specified_ rather than guess a population.
//! Measured in this repository, which tracks many `.rs`, `.sh` and Elixir
//! files: `critic rust`, `critic shell` and `critic elixir` each exit 0, and
//! print `no <lang> rule was asked of any of the 0 file(s) given` -- until
//! issue 0536 the line was `ok: no <lang> findings ... across 0 file(s)`, an
//! `ok:` over nothing asked. **The population is not empty; the run examined
//! none of it.** The stdout line says so, so this is not a silent zero to a
//! human reading it, and `--format json` carries `files_asked: 0`. Issue 0648
//! gave the run exit 4 so the code alone would say nothing was judged, and
//! every caller that reads nonzero as failure broke on it (devbin's `check
//! critic`), so it is 0 again: **a judge reads coverage from the output, never
//! from the exit.** The shipped gate passes on 0 and prints the line: `lib/templates/hooks/pre-commit.sh` invokes
//! `--staged`, where an empty population genuinely means nothing to check.
//!
//! **(2) AN UNKNOWN `--format` WAS ACCEPTED AT EXIT 0 AND SILENTLY RENDERED
//! TEXT. CLOSED 2026-09-12, hv's v3.0.2 ruling, `intent/wip.md` item 8.** v2
//! exited 2 with _invalid --format_; `--help` declares the flag as
//! `--format <text|json>` -- a closed set -- and the binary took any
//! string, so a script whose `--format json` was typoed to `--format jsonl` got
//! text at exit 0 and parsed garbage. **Its sibling on the same command already
//! validated**: `--severity-min bogus` is refused at exit 2, so the two flags
//! disagreed about whether a declared value set is enforced. That was vc's own
//! class from 2026-08-31 -- the declaration promising what the binary does not
//! do, raised there against `intent daemon status` declaring
//! `--format terminal|json` and projecting neither.
//!
//! It now refuses at exit 2 with a remedy naming the set, which is this
//! command's usage code by INV-04's named exception rather than a slip. The arm
//! below asserts the REFUSAL; the record of what it used to do is this
//! paragraph.
//!
//! Both were `IN-AG-NO-SILENT-001`'s subject. (1) is still open: it is a
//! question about what a bare invocation should do, which nobody has ruled.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use testkit::repo_root;

/// The bad/good pair the v2 file used: the `strong-assertions` rule's own
/// fixtures, which ship in the rule library and are not population A.
fn fixture(name: &str) -> PathBuf {
  repo_root().join(format!(
    "intent/plugins/claude/rules/elixir/test/strong-assertions/{name}"
  ))
}

/// Drive the shipped binary from the repository root, which is where its canon
/// discovery finds the real rule library.
fn critic(args: &[&str]) -> Output {
  crate::common::intent()
    .arg("critic")
    .args(args)
    .current_dir(repo_root())
    .stdin(testkit::lifeline_for(args))
    .output()
    .expect("run the v3 binary")
}

fn out(o: &Output) -> String {
  String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
  String::from_utf8_lossy(&o.stderr).into_owned()
}

/// v2 arm: `--languages` lists the code-critic languages and NOT the prose
/// disciplines, which have no headless critic.
///
/// The refutation is the half that carries the meaning -- listing `author`
/// would advertise a runner that does not exist.
#[test]
fn the_registry_lists_code_critics_and_withholds_the_prose_disciplines() {
  let o = critic(&["--languages"]);
  assert_eq!(o.status.code(), Some(0), "`--languages` must succeed");
  let printed = out(&o);
  let listed: Vec<&str> = printed
    .lines()
    .map(str::trim)
    .filter(|l| !l.is_empty())
    .collect();

  for lang in ["elixir", "rust", "swift", "lua", "shell"] {
    assert!(
      listed.contains(&lang),
      "the registry dropped `{lang}`: {listed:?}"
    );
  }
  for prose in ["author", "content"] {
    assert!(
      !listed.contains(&prose),
      "`{prose}` has no headless critic, so listing it advertises a runner that \
       does not exist: {listed:?}"
    );
  }
}

/// v2 arms: an unknown language and an unknown severity are both refused at
/// exit 2, and each refusal names what it would have accepted.
#[test]
fn an_unknown_language_or_severity_is_refused_and_the_refusal_names_the_set() {
  let lang = critic(&["cobol", "--files", "/tmp/x"]);
  assert_eq!(
    lang.status.code(),
    Some(2),
    "an unknown language must be refused"
  );
  assert!(
    err(&lang).contains("must be a language"),
    "the refusal must say what the argument had to be: {}",
    err(&lang)
  );

  let good = fixture("good_test.exs");
  let sev = critic(&[
    "elixir",
    "--files",
    good.to_str().unwrap(),
    "--severity-min",
    "bogus",
  ]);
  assert_eq!(
    sev.status.code(),
    Some(2),
    "an unknown severity must be refused"
  );
  assert!(
    err(&sev).contains("not a severity"),
    "the refusal must name the offending value: {}",
    err(&sev)
  );
}

/// v2 arms: a prose discipline is a clean no-op, NOT an argument error.
///
/// The distinction is the whole point -- `author` is a real Intent discipline
/// with no headless runner, so refusing it as an unknown language would tell an
/// operator their configuration is wrong when it is right.
#[test]
fn a_prose_discipline_is_a_clean_no_op_and_not_an_argument_error() {
  for discipline in ["author", "content"] {
    let o = critic(&[discipline]);
    assert_eq!(
      o.status.code(),
      Some(0),
      "`critic {discipline}` must be a clean no-op, not a refusal.\nstderr: {}",
      err(&o)
    );
  }

  // The control: the same shape with a genuinely unknown word IS refused, or
  // the arm above would pass for a binary that accepted anything at all.
  let control = critic(&["notadiscipline"]);
  assert_eq!(
    control.status.code(),
    Some(2),
    "anti-vacuity: an unknown word must still be refused, or the no-op above \
     says nothing"
  );
}

/// v2 arms: the bad fixture produces a CRITICAL finding naming its rule and
/// exits 1; the good fixture at the same threshold is clean at exit 0.
///
/// **Asserted as a PAIR, because neither half means anything alone.** A runner
/// that reported everything would pass the first; one that reported nothing
/// would pass the second.
#[test]
fn the_bad_fixture_fires_its_rule_and_the_good_one_is_clean_at_the_same_threshold() {
  let bad = fixture("bad_test.exs");
  let o = critic(&[
    "elixir",
    "--files",
    bad.to_str().unwrap(),
    "--severity-min",
    "critical",
  ]);
  assert_eq!(o.status.code(), Some(1), "a critical finding must exit 1");
  let printed = out(&o);
  assert!(
    printed.contains("CRITICAL"),
    "the severity must be named: {printed}"
  );
  assert!(
    printed.contains("IN-EX-TEST-001"),
    "the finding must name the rule that produced it: {printed}"
  );
  // v2's severity-filter arm, folded in: at `critical`, warnings are excluded.
  assert!(
    !printed.contains("WARNING"),
    "`--severity-min critical` let a warning through: {printed}"
  );

  let good = fixture("good_test.exs");
  let clean = critic(&[
    "elixir",
    "--files",
    good.to_str().unwrap(),
    "--severity-min",
    "critical",
  ]);
  assert_eq!(
    clean.status.code(),
    Some(0),
    "the good fixture must be clean"
  );
  assert!(
    out(&clean).contains("ok:"),
    "a clean run must say so: {}",
    out(&clean)
  );
}

/// v2 arms: `--format json` is parseable, carries findings when there are any,
/// and is empty when there are none.
///
/// **Widened deliberately.** v2 asserted a bare array, so its clean answer was
/// `[]` -- indistinguishable from a run over nothing. v3's object is asserted
/// to carry the denominator too, because that is the property worth guarding
/// and the reason the shape changed.
#[test]
fn json_carries_both_the_findings_and_the_denominator_the_bare_array_could_not() {
  let bad = fixture("bad_test.exs");
  let o = critic(&[
    "elixir",
    "--files",
    bad.to_str().unwrap(),
    "--severity-min",
    "critical",
    "--format",
    "json",
  ]);
  assert_eq!(
    o.status.code(),
    Some(1),
    "findings still exit 1 under --format json"
  );

  let v: serde_json::Value =
    serde_json::from_str(&out(&o)).expect("`--format json` must emit parseable JSON on stdout");
  let findings = v["findings"].as_array().expect("a findings array");
  assert!(
    !findings.is_empty(),
    "the bad fixture must produce findings: {v}"
  );

  for key in ["armed", "asked", "total"] {
    assert!(
      v.get(key).is_some(),
      "the JSON dropped `{key}` -- without the denominator a clean answer cannot \
       be told from a run that examined nothing, which is what v2's bare array \
       could not express: {v}"
    );
  }

  let good = fixture("good_test.exs");
  let clean = critic(&[
    "elixir",
    "--files",
    good.to_str().unwrap(),
    "--severity-min",
    "critical",
    "--format",
    "json",
  ]);
  assert_eq!(clean.status.code(), Some(0));
  let cv: serde_json::Value = serde_json::from_str(&out(&clean)).expect("parseable JSON");
  assert_eq!(
    cv["findings"].as_array().map(Vec::len),
    Some(0),
    "a clean run must report an empty findings list: {cv}"
  );
  // **THE ASSERTION THAT MAKES THIS MIGRATION WORTH MORE THAN THE ARM IT
  // REPLACES.** `total` is the RULE denominator, not a findings count, so a
  // clean run reports `findings: []` beside a NON-ZERO population -- which is
  // exactly the sentence v2's bare `[]` could not say. A clean answer over an
  // empty rule library would be a very different fact, and under v2 the two
  // were the same three bytes.
  let total = cv["total"].as_u64().expect("a rule denominator");
  assert!(
    total > 0,
    "a clean run reported an empty findings list over a ZERO-rule population, \
     which is the reassuring answer from an instrument that asked nothing: {cv}"
  );
  assert_eq!(
    cv["census"].as_array().map(Vec::len),
    Some(total as usize),
    "the census must account for every rule the denominator claims: {cv}"
  );
}

/// The code span that `lead` opens in the critic contract, which declares it
/// once.
fn contract_span<'a>(contract: &'a str, lead: &str) -> &'a str {
  let parts: Vec<&str> = contract.split(lead).collect();
  let [_, rest] = parts.as_slice() else {
    panic!("the contract does not say `{lead}` exactly once");
  };
  let (span, _) = rest.split_once('`').expect("the code span closes");
  span
}

/// The keys of one object in the contract's notation, eg `{a, b: [{c}]}`, each
/// with the notation of its value, which is empty for a plain key.
fn declared_keys(object: &str) -> BTreeMap<&str, &str> {
  let inside = object
    .trim_matches(['[', ']'])
    .strip_prefix('{')
    .and_then(|rest| rest.strip_suffix('}'))
    .unwrap_or_else(|| panic!("not an object in the contract's notation: {object}"));
  let mut keys = BTreeMap::new();
  let mut depth = 0;
  let mut from = 0;
  for (at, c) in inside.char_indices().chain([(inside.len(), ',')]) {
    match c {
      '{' | '[' => depth += 1,
      '}' | ']' => depth -= 1,
      ',' if depth == 0 => {
        let item = &inside[from..at];
        let (key, value) = item.split_once(':').unwrap_or((item, ""));
        keys.insert(key.trim(), value.trim());
        from = at + 1;
      }
      _ => {}
    }
  }
  keys
}

fn json_keys(object: &serde_json::Value) -> BTreeSet<&str> {
  object
    .as_object()
    .expect("a JSON object")
    .keys()
    .map(String::as_str)
    .collect()
}

/// **THE JSON IS THE DOCUMENT THAT THE CRITIC CONTRACT DECLARES**: the keys of
/// the document, of a findings row and of a census row, and the four arming
/// words, each from a rule planted for it. A reader outside this repository
/// reads them (devbin), so the keys and the words come out of the contract's own
/// declaration, and one that moves on one side alone goes red here.
#[test]
fn json_is_the_document_the_contract_declares() {
  let contract = std::fs::read_to_string(repo_root().join(intentsvcs::rules::CRITIC_CONTRACT))
    .expect("read the critic contract");
  let document = declared_keys(contract_span(&contract, "The JSON document is `"));
  let words: BTreeSet<&str> = contract_span(&contract, "`arming` is `")
    .split('|')
    .collect();

  let dir = tempfile::tempdir().expect("tempdir");
  let root = dir.path();
  let rules = planted_rules(root, &[]);
  let planted = [
    (
      "IN-LU-TEST-951",
      "armed",
      "Greppable proxy (not authoritative):\n\n```bash\ngrep -nE 'PLANTED'\n```",
    ),
    (
      "IN-LU-TEST-952",
      "declared",
      "No greppable proxy is authoritative for this rule.",
    ),
    (
      "IN-LU-TEST-953",
      "unrunnable",
      "Greppable proxy (not authoritative):\n\n```bash\ngrep -n 'PLANTED' | grep -v 'fine'\n```",
    ),
    ("IN-LU-TEST-954", "undeclared", "A reader decides."),
  ];
  for (id, _, detection) in planted {
    plant_rule(&rules, "lua", id, "", detection);
  }
  std::fs::write(root.join("m.lua"), "-- PLANTED\n").expect("write");

  let o = crate::common::intent()
    .args([
      "critic",
      "lua",
      "--rules",
      rules.to_str().expect("utf-8 path"),
      "--files",
      "m.lua",
      "--format",
      "json",
    ])
    .current_dir(root)
    .output()
    .expect("run the v3 binary");
  assert_eq!(
    o.status.code(),
    Some(1),
    "the armed rule finds the line it is planted for, or there is no findings row to read: {}{}",
    out(&o),
    err(&o)
  );
  let v: serde_json::Value = serde_json::from_str(&out(&o)).expect("parseable JSON");

  let top: BTreeSet<&str> = document.keys().copied().collect();
  assert_eq!(json_keys(&v), top, "the document's keys: {v}");
  for rows in ["findings", "census"] {
    let row_keys: BTreeSet<&str> = declared_keys(document[rows]).into_keys().collect();
    let printed = v[rows].as_array().expect("an array of rows");
    assert!(
      !printed.is_empty(),
      "no `{rows}` row to read the keys of: {v}"
    );
    for row in printed {
      assert_eq!(json_keys(row), row_keys, "a `{rows}` row's keys: {v}");
    }
  }

  let arming: BTreeMap<&str, &str> = v["census"]
    .as_array()
    .expect("a census")
    .iter()
    .map(|row| {
      (
        row["rule"].as_str().expect("a rule id"),
        row["arming"].as_str().expect("an arming word"),
      )
    })
    .collect();
  let expected: BTreeMap<&str, &str> = planted.iter().map(|(id, word, _)| (*id, *word)).collect();
  assert_eq!(arming, expected, "each rule's arming word: {v}");
  assert_eq!(
    words,
    arming.into_values().collect::<BTreeSet<_>>(),
    "the contract declares the words the census uses, and no other"
  );
}

/// v2 arms: `--staged` outside a git repository is refused; inside one with
/// nothing staged it is clean.
///
/// **The pair is the point.** An empty population under `--staged` genuinely
/// means nothing to check, which is why exit 0 is right there and wrong for the
/// bare form recorded in this file's header.
#[test]
fn staged_is_refused_outside_a_repository_and_clean_inside_one_with_nothing_staged() {
  let dir = tempfile::tempdir().expect("tempdir");

  let outside = crate::common::intent()
    .args(["critic", "elixir", "--staged"])
    .current_dir(dir.path())
    .output()
    .expect("run the v3 binary");
  assert_eq!(
    outside.status.code(),
    Some(2),
    "`--staged` outside a repository must refuse, not report clean.\nstdout: {}",
    String::from_utf8_lossy(&outside.stdout)
  );
  assert!(
    err(&outside).contains("git repositor"),
    "the refusal must name the reason: {}",
    err(&outside)
  );

  for args in [
    vec!["init", "-q", "."],
    vec![
      "-c",
      "user.email=t@t.com",
      "-c",
      "user.name=T",
      "commit",
      "--allow-empty",
      "-q",
      "-m",
      "init",
    ],
  ] {
    let st = Command::new("git")
      .args(&args)
      .current_dir(dir.path())
      .status()
      .expect("git");
    assert!(st.success(), "fixture setup failed: git {args:?}");
  }
  // A project, because critic refuses outside one like every other verb.
  std::fs::create_dir_all(dir.path().join("intent/.config")).expect("config dir");
  std::fs::write(
    dir.path().join("intent/.config/config.json"),
    r#"{"intent_version":"3.0.0","project_name":"CriticStaged","author":"t","created_date":"2026-04-24T00:00:00Z"}"#,
  )
  .expect("project marker");

  let inside = crate::common::intent()
    .args(["critic", "elixir", "--staged"])
    .current_dir(dir.path())
    .output()
    .expect("run the v3 binary");
  // Nothing staged is nothing asked: 0, and the line says so.
  assert_eq!(
    inside.status.code(),
    Some(0),
    "`--staged` with nothing staged is genuinely nothing to check.\nstderr: {}",
    String::from_utf8_lossy(&inside.stderr)
  );
}

/// v2 arms: a rule disabled in `.intent_critic.yml` is suppressed, and
/// disabling a DIFFERENT rule leaves it firing.
///
/// **Both halves or neither.** The suppression arm alone passes for a runner
/// that stopped finding anything, which is the failure mode that matters most
/// in a gate: the config silently disabling everything looks exactly like a
/// clean estate.
#[test]
fn a_disabled_rule_is_suppressed_and_disabling_another_leaves_it_firing() {
  let dir = tempfile::tempdir().expect("tempdir");
  std::fs::create_dir_all(dir.path().join("intent/.config")).expect("config dir");
  std::fs::write(
    dir.path().join("intent/.config/config.json"),
    r#"{"intent_version":"3.0.0","project_name":"CriticConfig","author":"t","created_date":"2026-04-24T00:00:00Z"}"#,
  )
  .expect("project marker");

  let bad = fixture("bad_test.exs")
    .canonicalize()
    .expect("the bad fixture");
  let drive = |disabled: &str| {
    std::fs::write(
      dir.path().join(".intent_critic.yml"),
      format!("disabled:\n  - {disabled}\nseverity_min: critical\n"),
    )
    .expect("critic config");
    crate::common::intent()
      .args([
        "critic",
        "elixir",
        "--files",
        bad.to_str().unwrap(),
        "--severity-min",
        "critical",
      ])
      .current_dir(dir.path())
      .output()
      .expect("run the v3 binary")
  };

  let other = drive("IN-EX-TEST-999");
  assert_eq!(
    other.status.code(),
    Some(1),
    "disabling an unrelated rule must leave this one firing, or the suppression \
     below is a statement about a runner that found nothing.\nstdout: {}",
    out(&other)
  );
  assert!(
    out(&other).contains("IN-EX-TEST-001"),
    "the rule must still be named: {}",
    out(&other)
  );

  let suppressed = drive("IN-EX-TEST-001");
  assert_eq!(
    suppressed.status.code(),
    Some(0),
    "the disabled rule was still counted.\nstdout: {}",
    out(&suppressed)
  );
  assert!(
    !out(&suppressed).contains("IN-EX-TEST-001"),
    "a disabled rule must not be reported: {}",
    out(&suppressed)
  );
}

/// **A FILE THE TOOL DECLINED IS NOT A FILE THAT PASSED** (`intent/wip.md`
/// item 8, ruled by hv 2026-09-12).
///
/// shellcheck refuses zsh outright (`SC1071`) and exits 1 with one `error`
/// line carrying a code no rule claims, so the finding filter dropped it, the
/// rule reported nothing, **and the census said `ran`.** A `.zsh` file passed
/// every shellcheck-armed rule at exit 0, examined by nothing, with the census
/// -- whose whole job is to say what was NOT asked -- asserting it had been.
///
/// **THE BASH CONTROL IS THE ARM, NOT DECORATION.** Identical content in a
/// `.sh` file must still be ASKED, or a fix that simply stopped running
/// shellcheck everywhere would pass this test.
///
/// **AND IT ASSERTS ON BOTH KINDS OF MACHINE.** Where shellcheck is installed
/// the subject is the decline; where it is not, the same rules are `ToolAbsent`
/// and the run REFUSES at 3 -- so this never degrades into a skip that reads as
/// a pass on a machine without the tool.
#[test]
fn a_file_shellcheck_declines_is_reported_not_counted_as_asked() {
  let dir = tempfile::tempdir().expect("tempdir");
  let body = "for f in $(ls *.txt); do\n  echo \"$f\"\ndone\n";
  let zsh = dir.path().join("probe.zsh");
  let sh = dir.path().join("control.sh");
  std::fs::write(&zsh, format!("#!/usr/bin/env zsh\n{body}")).expect("write zsh");
  std::fs::write(&sh, format!("#!/usr/bin/env bash\n{body}")).expect("write sh");

  let have_shellcheck = Command::new("shellcheck")
    .arg("--version")
    .output()
    .is_ok_and(|o| o.status.success());

  let declined = critic(&["shell", "--files", zsh.to_str().unwrap()]);
  let control = critic(&["shell", "--files", sh.to_str().unwrap()]);

  if !have_shellcheck {
    assert_eq!(
      declined.status.code(),
      Some(3),
      "with no shellcheck on this machine both runs are ARMED-but-absent and \
       must REFUSE, which is the other half of the same contract: {}{}",
      out(&declined),
      err(&declined)
    );
    assert_eq!(control.status.code(), Some(3));
    return;
  }

  assert!(
    out(&declined).contains("DECLINED to read") && out(&declined).contains("probe.zsh"),
    "the census must name the rules that did not run and the file they did not \
     run on: {}",
    out(&declined)
  );
  assert!(
    out(&declined).contains("0 of "),
    "a run whose every armed rule declined the file asked NOTHING, and the \
     headline is where a reader sees it: {}",
    out(&declined)
  );
  assert!(
    !out(&control).contains("DECLINED") && !out(&control).contains("0 of "),
    "THE CONTROL: identical content in a .sh file is still asked, or a fix that \
     stopped running shellcheck at all would pass the arm above: {}",
    out(&control)
  );
}

/// **A DECLINE IS A PROPERTY OF ONE FILE, SO IT MUST NOT UNCOUNT THE RULE FOR
/// THE REST** (issue 0581). One `.zsh` file in a run rewrote the whole rule's
/// disposition, so a run that reported shellcheck findings on a `.sh` file
/// headlined "0 of 6 rule(s) ASKED" -- the false-clean direction, on the line a
/// reader uses to judge a clean result.
///
/// **THE `.sh` RUN ALONE IS THE CONTROL**: the mixed run must headline exactly
/// what it headlines, and name the `.zsh` file, and only that file, as
/// declined.
#[test]
fn a_decline_on_one_file_leaves_the_rule_asked_of_the_others() {
  let have_shellcheck = Command::new("shellcheck")
    .arg("--version")
    .output()
    .is_ok_and(|o| o.status.success());
  if !have_shellcheck {
    // The machine without the tool is held by the arm above, at exit 3.
    return;
  }
  let dir = tempfile::tempdir().expect("tempdir");
  let body = "for f in $(ls *.txt); do\n  echo \"$f\"\ndone\n";
  let zsh = dir.path().join("probe.zsh");
  let sh = dir.path().join("control.sh");
  std::fs::write(&zsh, format!("#!/usr/bin/env zsh\n{body}")).expect("write zsh");
  std::fs::write(&sh, format!("#!/usr/bin/env bash\n{body}")).expect("write sh");

  let headline = |o: &std::process::Output| {
    out(o)
      .lines()
      .find(|l| l.contains("rule(s) ASKED"))
      .map(str::to_string)
      .unwrap_or_default()
  };
  let control = critic(&["shell", "--files", sh.to_str().unwrap()]);
  let mixed = critic(&[
    "shell",
    "--files",
    sh.to_str().unwrap(),
    "--files",
    zsh.to_str().unwrap(),
  ]);

  assert!(
    !headline(&control).is_empty()
      && headline(&control).contains(" -- ")
      && !headline(&control).contains("-- 0 of "),
    "the control must ask something, or the equality below compares two zeroes: {}",
    out(&control)
  );
  assert_eq!(
    headline(&mixed),
    headline(&control),
    "a .zsh file in the run must not uncount the rules that ran on the .sh file.\nmixed: {}\ncontrol: {}",
    out(&mixed),
    out(&control)
  );
  let declined_line = out(&mixed)
    .lines()
    .find(|l| l.contains("DECLINED to read"))
    .map(str::to_string)
    .unwrap_or_default();
  assert!(
    declined_line.contains("probe.zsh") && !declined_line.contains("control.sh"),
    "the declined file, and only it, is named: {}",
    out(&mixed)
  );

  let json = critic(&[
    "shell",
    "--format",
    "json",
    "--files",
    sh.to_str().unwrap(),
    "--files",
    zsh.to_str().unwrap(),
  ]);
  let doc: serde_json::Value = serde_json::from_str(&out(&json)).expect("critic json");
  let rows = doc["census"].as_array().expect("census rows");
  let shellchecked: Vec<&serde_json::Value> =
    rows.iter().filter(|r| r["by"] == "shellcheck").collect();
  assert!(
    !shellchecked.is_empty(),
    "no shellcheck-armed row: {}",
    out(&json)
  );
  for r in shellchecked {
    assert_eq!(r["disposition"], "ran", "{r}");
    let files: Vec<&str> = r["declined"]
      .as_array()
      .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
      .unwrap_or_default();
    assert!(
      files.len() == 1 && files[0].ends_with("probe.zsh"),
      "the JSON row names the declined file beside a `ran` disposition: {r}"
    );
  }
}

/// **THE DIVERGENCE STILL OPEN, PINNED TO TODAY'S BEHAVIOUR AND NOT/// **THE DIVERGENCE STILL OPEN, PINNED TO TODAY'S BEHAVIOUR AND NOT
/// ENDORSED, AND THE ONE THAT CLOSED.**
///
/// See this file's header for both in full. The first assertion exists so the
/// divergence cannot be absorbed silently: **if it is fixed, this arm goes red
/// and sends the reader to the header rather than to a green suite that forgot
/// the question was open.** That is the coupling `plugin_surface.rs` uses for
/// the same purpose, and it did its job -- the `--format` half reddened here
/// when the fix landed, and the header and this arm moved in that commit.
#[test]
fn a_bare_language_says_nothing_was_asked_and_an_undeclared_format_is_refused() {
  // (1) A bare language read none of a population this repository holds, so
  // `0 file(s)` is a statement about the scan and not about the corpus. It
  // exits 0, and the line and `files_asked` carry the nothing, never the code.
  let bare = critic(&["rust"]);
  assert_eq!(
    bare.status.code(),
    Some(0),
    "a run that asked nothing exits 0, and its output says nothing was asked: {}",
    err(&bare)
  );
  assert!(
    out(&bare).contains("no rust rule was asked of any of the 0 file(s) given")
      && !out(&bare).contains("ok:"),
    "the run examined nothing and the line that says so is the only thing \
     distinguishing it from a real clean run, so it carries no `ok:` (issue \
     0536): {}",
    out(&bare)
  );

  // (2) CLOSED. An undeclared `--format` value is refused, and the refusal
  // names the set the row declares rather than leaving the operator to guess.
  let good = fixture("good_test.exs");
  let bogus = critic(&[
    "elixir",
    "--files",
    good.to_str().unwrap(),
    "--format",
    "xml",
  ]);
  assert_eq!(
    bogus.status.code(),
    Some(2),
    "an undeclared `--format` is a usage error, and 2 is this command's usage \
     code (INV-04's named exception): {}{}",
    out(&bogus),
    err(&bogus)
  );
  assert!(
    err(&bogus).contains("not a format this command serves") && err(&bogus).contains("text, json"),
    "the refusal must name the set, or the operator is told no and not what to type: {}",
    err(&bogus)
  );
  assert!(
    out(&bogus).is_empty(),
    "a refused invocation renders nothing: a caller that reads stdout must not \
     find a report there: {}",
    out(&bogus)
  );

  // **THE DECLARED VALUES BOTH STILL WORK**, or the arm above would pass over a
  // flag that refuses everything.
  for fmt in ["text", "json"] {
    let o = critic(&["elixir", "--files", good.to_str().unwrap(), "--format", fmt]);
    assert_eq!(
      o.status.code(),
      Some(0),
      "`--format {fmt}` is declared on this verb's row and must be served: {}{}",
      out(&o),
      err(&o)
    );
  }

  // The sibling flag on the same command validates the same way. Asserted here
  // so the two are read as one command's single rule rather than as two flags
  // that happen to agree today.
  let sev = critic(&[
    "elixir",
    "--files",
    good.to_str().unwrap(),
    "--severity-min",
    "xml",
  ]);
  assert_eq!(
    sev.status.code(),
    Some(2),
    "`--severity-min` and `--format` now agree: a declared value set is enforced"
  );
}

/// **The gate does not lint a rule library's own examples; a named file is still
/// read.** A staged file under the library the run loaded is one of its rules'
/// fixtures, and critiquing it refused the library's own commits. It is skipped
/// and named in `skipped_library`. The same file handed over with `--files` is an
/// ask, and fires.
#[test]
fn a_staged_rule_example_is_skipped_and_named_while_a_named_one_is_read() {
  let dir = tempfile::tempdir().expect("tempdir");
  let root = dir.path();
  std::fs::create_dir_all(root.join("intent/.config")).expect("config dir");
  std::fs::write(
    root.join("intent/.config/config.json"),
    r#"{"intent_version":"3.0.0","project_name":"CriticLibrary","author":"t","created_date":"2026-04-24T00:00:00Z"}"#,
  )
  .expect("project marker");
  let rule_dir = root.join("rules/elixir/test/strong-assertions");
  std::fs::create_dir_all(&rule_dir).expect("rule dir");
  for name in ["RULE.md", "bad_test.exs"] {
    std::fs::copy(fixture(name), rule_dir.join(name)).expect("copy the shipped rule");
  }
  for args in [
    vec!["init", "-q", "."],
    vec!["add", "rules/elixir/test/strong-assertions/bad_test.exs"],
  ] {
    let st = Command::new("git")
      .args(&args)
      .current_dir(root)
      .status()
      .expect("git");
    assert!(st.success(), "fixture setup failed: git {args:?}");
  }
  let rules = root.join("rules");
  let drive = |extra: &[&str]| {
    let mut args = vec!["critic", "elixir", "--rules", rules.to_str().unwrap()];
    args.extend_from_slice(extra);
    args.extend_from_slice(&["--severity-min", "critical", "--format", "json"]);
    crate::common::intent()
      .args(&args)
      .current_dir(root)
      .output()
      .expect("run the v3 binary")
  };

  let staged = drive(&["--staged"]);
  // The only staged file is skipped as a rule example, so nothing was asked:
  // 0, with `files_asked` saying so.
  assert_eq!(
    staged.status.code(),
    Some(0),
    "a staged rule example is not the project's code.\nstderr: {}",
    err(&staged)
  );
  let v: serde_json::Value = serde_json::from_str(&out(&staged)).expect("json");
  assert_eq!(
    v["skipped_library"],
    serde_json::json!(["rules/elixir/test/strong-assertions/bad_test.exs"]),
    "and the skip is named, not silent: {v}"
  );
  assert_eq!(
    v["files_asked"], 0,
    "nothing was asked, which the exit does not say: {v}"
  );
  assert!(v["findings"].as_array().is_some_and(Vec::is_empty), "{v}");

  let bad = rule_dir.join("bad_test.exs");
  let named = drive(&["--files", bad.to_str().unwrap()]);
  assert_eq!(
    named.status.code(),
    Some(1),
    "the same file named with --files is an ask, and fires.\nstdout: {}",
    out(&named)
  );
}

/// **A rule example in a checkout of the library is skipped, though the run
/// loaded another library; the same file beside no rule fires.** The gate runs
/// the `intent` on `PATH`, which loads its own install's library. A worktree that
/// edits the library staged its rule examples under no root the run loaded, and
/// the gate refused the commit on the bad examples' intended faults. The library
/// is known by the `RULE.md` beside a file, as the critic contract says.
#[test]
fn a_staged_file_beside_a_rule_is_skipped_when_the_run_loaded_another_library() {
  let dir = tempfile::tempdir().expect("tempdir");
  let root = dir.path();
  std::fs::create_dir_all(root.join("intent/.config")).expect("config dir");
  std::fs::write(
    root.join("intent/.config/config.json"),
    r#"{"intent_version":"3.0.0","project_name":"CriticCheckout","author":"t","created_date":"2026-04-24T00:00:00Z"}"#,
  )
  .expect("project marker");
  // The library the run loads, outside the checkout.
  let loaded = tempfile::tempdir().expect("loaded library");
  let loaded_rule = loaded.path().join("elixir/test/strong-assertions");
  std::fs::create_dir_all(&loaded_rule).expect("loaded rule dir");
  std::fs::copy(fixture("RULE.md"), loaded_rule.join("RULE.md")).expect("copy the rule");
  // The checkout's own copy of the library, with a bad example beside its rule,
  // and the same bad example in the project's own code, beside no rule.
  let example = "intent/plugins/claude/rules/elixir/test/strong-assertions/bad_test.exs";
  let project = "test/accounts/bad_test.exs";
  for (to, with_rule) in [(example, true), (project, false)] {
    let path = root.join(to);
    let parent = path.parent().expect("parent");
    std::fs::create_dir_all(parent).expect("mkdir");
    std::fs::copy(fixture("bad_test.exs"), &path).expect("copy the example");
    if with_rule {
      std::fs::copy(fixture("RULE.md"), parent.join("RULE.md")).expect("copy the rule");
    }
  }
  for args in [vec!["init", "-q", "."], vec!["add", example, project]] {
    let st = Command::new("git")
      .args(&args)
      .current_dir(root)
      .status()
      .expect("git");
    assert!(st.success(), "fixture setup failed: git {args:?}");
  }
  let run = crate::common::intent()
    .args([
      "critic",
      "elixir",
      "--rules",
      loaded.path().to_str().unwrap(),
      "--staged",
      "--severity-min",
      "critical",
      "--format",
      "json",
    ])
    .current_dir(root)
    .output()
    .expect("run the v3 binary");
  let v: serde_json::Value = serde_json::from_str(&out(&run)).expect("json");
  assert_eq!(
    v["skipped_library"],
    serde_json::json!([example]),
    "the example beside its rule is skipped and named: {v}"
  );
  let fired: Vec<&str> = v["findings"]
    .as_array()
    .expect("findings")
    .iter()
    .filter_map(|f| f["file"].as_str())
    .collect();
  assert!(
    !fired.is_empty() && fired.iter().all(|f| *f == project),
    "the same bytes beside no rule fire, and only there: {v}"
  );
  assert_eq!(
    run.status.code(),
    Some(1),
    "a finding in the project's own code still blocks.\nstderr: {}",
    err(&run)
  );
}

/// Issue 0437: **IN-RS-CODE-004's proxy reads the `Result`'s own error type,
/// never the last parameter of a generic inside it.** The gate refused a
/// `BTreeMap<String, String>` collected into a `Result` whose error is
/// `rusqlite::Error`, on the map's own `, String>`. Driven through the binary
/// against the real library, which is how the gate runs it.
#[test]
fn a_string_closing_a_generic_inside_a_result_is_not_its_error_type() {
  let dir = tempfile::tempdir().expect("tempdir");
  let file = dir.path().join("src/lib.rs");
  std::fs::create_dir_all(file.parent().expect("src")).expect("mkdir src");
  std::fs::write(
    &file,
    [
      "  .collect::<Result<std::collections::BTreeMap<String, String>, rusqlite::Error>>()?;",
      "pub fn load(path: &str) -> Result<Config, String> {",
      "pub fn check() -> Result<(), String> {",
      "pub fn open() -> Result<Config, Box<dyn std::error::Error>> {",
      "pub fn bytes() -> Result<Vec<u8>, String> {",
    ]
    .join("\n"),
  )
  .expect("write the fixture");

  let o = critic(&[
    "rust",
    "--files",
    file.to_str().unwrap(),
    "--format",
    "json",
  ]);
  let v: serde_json::Value = serde_json::from_str(&out(&o)).expect("parseable JSON");
  let struck: Vec<u64> = v["findings"]
    .as_array()
    .expect("a findings array")
    .iter()
    .filter(|f| f["rule"] == "IN-RS-CODE-004")
    .filter_map(|f| f["line"].as_u64())
    .collect();
  assert_eq!(
    struck,
    vec![2, 3, 4],
    "the map's `String>` is not the error type, so line 1 reads clean; a `String` or \
     `Box<dyn Error>` error still fires; and a first parameter carrying a generic (line 5) \
     is the stated false negative, pinned so that widening the pattern is a decision: {v}"
  );
}

/// Issue 0648: **IN-SW-CODE-006 arms the Swift pack headless.** Before it, no
/// Swift rule had a proxy, so `intent critic swift --files` asked nothing of a
/// file holding a `try!`, and a judge read the run as clean. Driven through the
/// binary against the real library, which is how the gate runs it: a positive
/// line for each proxy, the stated false positive and false negative pinned so
/// that changing a pattern is a decision, and a clean file that stays clean.
#[test]
fn a_force_operation_in_swift_is_found_and_a_clean_file_stays_clean() {
  let dir = tempfile::tempdir().expect("tempdir");
  let file = dir.path().join("Load.swift");
  std::fs::write(
    &file,
    [
      "let data = try! Data(contentsOf: url)",
      "let name = value as! String",
      "let first = user!.name",
      "var label: String!",
      "if a != b && !done { return }",
      "let config = try load()",
      "print(\"done!\")",
      "x!= y",
    ]
    .join("\n"),
  )
  .expect("write the fixture");

  let o = critic(&[
    "swift",
    "--files",
    file.to_str().unwrap(),
    "--format",
    "json",
  ]);
  assert_eq!(o.status.code(), Some(1), "{}", err(&o));
  let v: serde_json::Value = serde_json::from_str(&out(&o)).expect("parseable JSON");
  let struck: Vec<u64> = v["findings"]
    .as_array()
    .expect("a findings array")
    .iter()
    .filter(|f| f["rule"] == "IN-SW-CODE-006")
    .filter_map(|f| f["line"].as_u64())
    .collect();
  assert_eq!(
    struck,
    vec![1, 2, 3, 4, 7],
    "`try!`, `as!`, a postfix unwrap and an implicitly unwrapped declaration fire; \
     `!=` and a prefix `!` do not, nor a throwing call with `try`; a `!` in a string \
     after a word is the stated false positive (line 7) and `x!= y` the stated false \
     negative (line 8): {v}"
  );

  let clean = dir.path().join("Clean.swift");
  std::fs::write(
    &clean,
    [
      "guard let name = json[\"name\"] as? String else { throw ConfigError.missing }",
      "let config = try load()",
      "if a != b && !done { return }",
    ]
    .join("\n"),
  )
  .expect("write the clean fixture");
  let c = critic(&["swift", "--files", clean.to_str().unwrap()]);
  assert_eq!(c.status.code(), Some(0), "{}", err(&c));
  assert!(
    out(&c).contains("ok: no swift findings at severity >= warning across 1 file(s)"),
    "a clean file a rule was asked of is judged and clean, at 0 and with its `ok:` \
     line: {}",
    out(&c)
  );
}

/// A project, which `critic` needs, and a synthetic rules root in it holding one
/// grep-armed shell rule per `(id, applies_to)`, each firing on `PLANTED`. The
/// arms below that use it prove the RUNNER, so they need no shellcheck.
pub(crate) fn planted_rules(root: &std::path::Path, rules: &[(&str, &[&str])]) -> PathBuf {
  std::fs::create_dir_all(root.join("intent/.config")).expect("config dir");
  std::fs::write(
    root.join("intent/.config/config.json"),
    r#"{"intent_version":"3.0.0","project_name":"CriticReach","author":"t","created_date":"2026-09-23T00:00:00Z"}"#,
  )
  .expect("project marker");
  let lib = root.join("rules");
  for (id, globs) in rules {
    let applies: String = globs.iter().map(|g| format!("  - \"{g}\"\n")).collect();
    plant_rule(
      &lib,
      "shell",
      id,
      &format!("applies_to:\n{applies}"),
      "Greppable proxy (not authoritative):\n\n```bash\ngrep -nE 'PLANTED'\n```",
    );
  }
  lib
}

/// One rule of `lang` in the rules root `lib`: `keys` are further lines of its
/// frontmatter, and `detection` is the whole of its Detection.
fn plant_rule(lib: &Path, lang: &str, id: &str, keys: &str, detection: &str) {
  let dir = lib.join(lang).join("code").join(id.to_lowercase());
  std::fs::create_dir_all(&dir).expect("rule dir");
  std::fs::write(
    dir.join("RULE.md"),
    format!(
      "---\nid: {id}\ntitle: \"Planted\"\nlanguage: {lang}\ncategory: code\nseverity: warning\n{keys}---\n\n# Planted\n\n## Problem\n\nN/A\n\n## Detection\n\n{detection}\n\n## Bad\n\nN/A\n\n## Good\n\nN/A\n\n## When This Applies\n\nAlways.\n\n## When This Does Not Apply\n\nNever.\n\n## Further Reading\n\nN/A\n"
    ),
  )
  .expect("rule");
}

pub(crate) fn git_in(root: &std::path::Path, args: &[&str]) {
  let st = Command::new("git")
    .args(args)
    .current_dir(root)
    .status()
    .expect("git");
  assert!(st.success(), "fixture setup failed: git {args:?}");
}

/// Issue 0536: a script is reached by its SHEBANG wherever it sits, under the
/// dialect each rule declares, and a clean verdict counts only the files a rule
/// was asked of. `IN-SH-TEST-951` declares `**/*.sh` and `IN-SH-TEST-952`
/// declares `**/*.zsh`; no file below carries either extension.
#[test]
fn a_script_is_reached_by_its_shebang_and_a_file_nothing_asked_is_named() {
  let dir = tempfile::tempdir().expect("tempdir");
  let root = dir.path();
  let rules = planted_rules(
    root,
    &[
      ("IN-SH-TEST-951", &["**/*.sh"]),
      ("IN-SH-TEST-952", &["**/*.zsh"]),
    ],
  );
  let write = |rel: &str, body: &str| {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().expect("a parent")).expect("mkdir");
    std::fs::write(&p, body).expect("write");
  };
  write("tools/nested/plant", "#!/usr/bin/env bash\necho PLANTED\n");
  write(".githooks/pre-commit", "#!/bin/sh\necho PLANTED\n");
  write("tools/zplant", "#!/usr/bin/env zsh\necho PLANTED\n");
  write("tools/clean", "#!/bin/bash\necho fine\n");
  write("notes.md", "PLANTED, and no shebang\n");
  let drive = |files: &[&str], format: &str| {
    let mut args = vec![
      "critic",
      "shell",
      "--rules",
      rules.to_str().expect("utf-8 path"),
      "--format",
      format,
    ];
    for f in files {
      args.extend(["--files", f]);
    }
    crate::common::intent()
      .args(&args)
      .current_dir(root)
      .output()
      .expect("run the v3 binary")
  };

  let all = drive(
    &[
      "tools/nested/plant",
      ".githooks/pre-commit",
      "tools/zplant",
      "notes.md",
    ],
    "json",
  );
  assert_eq!(all.status.code(), Some(1), "{}{}", out(&all), err(&all));
  let v: serde_json::Value = serde_json::from_str(&out(&all)).expect("json");
  let mut hits: Vec<String> = v["findings"]
    .as_array()
    .expect("a findings array")
    .iter()
    .map(|f| {
      format!(
        "{} {}:{}",
        f["rule"].as_str().unwrap_or_default(),
        f["file"].as_str().unwrap_or_default(),
        f["line"]
      )
    })
    .collect();
  hits.sort();
  assert_eq!(
    hits,
    vec![
      "IN-SH-TEST-951 .githooks/pre-commit:2",
      "IN-SH-TEST-951 tools/nested/plant:2",
      "IN-SH-TEST-952 tools/zplant:2",
    ],
    "bash and sh scripts meet the .sh rule, the zsh script only the .zsh rule, \
     and the markdown file, which carries the marker and no shebang, neither: {v}"
  );
  assert_eq!(v["files_asked"], 3, "{v}");
  assert_eq!(v["unasked"], serde_json::json!(["notes.md"]), "{v}");

  // NOTHING ASKED IS NOT `ok`, AND THE FILE IS NAMED.
  let none = drive(&["notes.md"], "text");
  assert_eq!(none.status.code(), Some(0), "{}", err(&none));
  assert!(
    out(&none).contains("no shell rule was asked of any of the 1 file(s) given")
      && !out(&none).contains("ok:"),
    "{}",
    out(&none)
  );
  assert!(
    out(&none).contains("1 file(s) asked nothing") && out(&none).contains("notes.md"),
    "{}",
    out(&none)
  );

  // AND A CLEAN RUN COUNTS ONLY WHAT WAS ASKED.
  let clean = drive(&["tools/clean", "notes.md"], "text");
  assert_eq!(clean.status.code(), Some(0), "{}", err(&clean));
  assert!(
    out(&clean).contains("ok: no shell findings at severity >= warning across 1 file(s)"),
    "{}",
    out(&clean)
  );
}

/// Issue 0544: a sourced library carries no shebang, and its `# shellcheck
/// shell=` directive is how it declares its dialect, so it is reached through
/// that. The control is the same library without the directive, which no glob
/// and no declaration reaches, and which is named as asked nothing.
#[test]
fn a_sourced_library_is_reached_by_its_shellcheck_directive() {
  let dir = tempfile::tempdir().expect("tempdir");
  let root = dir.path();
  let rules = planted_rules(root, &[("IN-SH-TEST-951", &["**/*.sh"])]);
  std::fs::create_dir_all(root.join("lib")).expect("mkdir");
  std::fs::write(
    root.join("lib/declared.lib"),
    "# shellcheck shell=bash\necho PLANTED\n",
  )
  .expect("write");
  std::fs::write(root.join("lib/bare.lib"), "# a library\necho PLANTED\n").expect("write");
  let o = crate::common::intent()
    .args([
      "critic",
      "shell",
      "--rules",
      rules.to_str().expect("utf-8 path"),
      "--files",
      "lib/declared.lib",
      "--files",
      "lib/bare.lib",
      "--format",
      "json",
    ])
    .current_dir(root)
    .output()
    .expect("run the v3 binary");
  assert_eq!(o.status.code(), Some(1), "{}{}", out(&o), err(&o));
  let v: serde_json::Value = serde_json::from_str(&out(&o)).expect("json");
  assert_eq!(v["findings"][0]["file"], "lib/declared.lib", "{v}");
  assert_eq!(v["findings"].as_array().map(Vec::len), Some(1), "{v}");
  assert_eq!(v["unasked"], serde_json::json!(["lib/bare.lib"]), "{v}");
}

/// Issue 0537: `--staged` judges the bytes the INDEX holds, in the three cases
/// gtools-vc drove on Gtools -- planted in the index only, planted in the work
/// tree only, and staged but gone from the work tree.
#[test]
fn staged_judges_the_bytes_the_index_holds_and_not_the_work_tree() {
  let planted = "#!/bin/bash\necho PLANTED\n";
  let clean = "#!/bin/bash\necho fine\n";
  let case = |staged: &str, work_tree: Option<&str>| -> Output {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    let rules = planted_rules(root, &[("IN-SH-TEST-951", &["**/*.sh"])]);
    git_in(root, &["init", "-q", "."]);
    std::fs::write(root.join("s.sh"), staged).expect("the bytes to stage");
    git_in(root, &["add", "s.sh"]);
    match work_tree {
      Some(bytes) => std::fs::write(root.join("s.sh"), bytes).expect("the work tree's bytes"),
      None => std::fs::remove_file(root.join("s.sh")).expect("remove from the work tree"),
    }
    crate::common::intent()
      .args([
        "critic",
        "shell",
        "--rules",
        rules.to_str().expect("utf-8 path"),
        "--staged",
        "--format",
        "json",
      ])
      .current_dir(root)
      .output()
      .expect("run the v3 binary")
  };

  let index_only = case(planted, Some(clean));
  assert_eq!(
    index_only.status.code(),
    Some(1),
    "a violation staged under a clean work tree is what gets committed: {}{}",
    out(&index_only),
    err(&index_only)
  );
  let work_tree_only = case(clean, Some(planted));
  assert_eq!(
    work_tree_only.status.code(),
    Some(0),
    "a clean stage under a dirty work tree commits clean bytes: {}{}",
    out(&work_tree_only),
    err(&work_tree_only)
  );
  let gone = case(planted, None);
  assert_eq!(
    gone.status.code(),
    Some(1),
    "a staged file missing from the work tree is judged by its blob, not refused: {}{}",
    out(&gone),
    err(&gone)
  );
  let v: serde_json::Value = serde_json::from_str(&out(&gone)).expect("json");
  assert_eq!(v["findings"][0]["file"], "s.sh", "{v}");
}

/// Issue 0537, vc's ruling: under `--staged` shellcheck reads a copy of the
/// STAGED blob under the file's own name, and the finding names the staged
/// path, never the copy. Where shellcheck is absent the rule is armed and
/// absent and the run refuses at 3, so this never reads as a pass by skipping.
#[test]
fn staged_shellcheck_reads_a_copy_of_the_blob_and_names_the_staged_path() {
  let dir = tempfile::tempdir().expect("tempdir");
  let root = dir.path();
  let rules = planted_rules(root, &[]);
  let rule_dir = rules.join("shell/code/quote-expansions");
  std::fs::create_dir_all(&rule_dir).expect("rule dir");
  std::fs::copy(
    repo_root().join("intent/plugins/claude/rules/shell/code/quote-expansions/RULE.md"),
    rule_dir.join("RULE.md"),
  )
  .expect("copy the shipped shellcheck-armed rule");
  git_in(root, &["init", "-q", "."]);
  std::fs::write(root.join("plant.sh"), "#!/usr/bin/env bash\necho $x\n").expect("stage bytes");
  git_in(root, &["add", "plant.sh"]);
  std::fs::write(root.join("plant.sh"), "#!/usr/bin/env bash\necho \"$x\"\n")
    .expect("clean work tree");

  let o = crate::common::intent()
    .args([
      "critic",
      "shell",
      "--rules",
      rules.to_str().expect("utf-8 path"),
      "--staged",
      "--format",
      "json",
    ])
    .current_dir(root)
    .output()
    .expect("run the v3 binary");
  let have_shellcheck = Command::new("shellcheck")
    .arg("--version")
    .output()
    .is_ok_and(|o| o.status.success());
  if !have_shellcheck {
    assert_eq!(o.status.code(), Some(3), "{}{}", out(&o), err(&o));
    return;
  }
  assert_eq!(o.status.code(), Some(1), "{}{}", out(&o), err(&o));
  let v: serde_json::Value = serde_json::from_str(&out(&o)).expect("json");
  assert_eq!(v["findings"][0]["rule"], "IN-SH-CODE-001", "{v}");
  assert_eq!(v["findings"][0]["file"], "plant.sh", "{v}");
  assert_eq!(v["findings"][0]["line"], 2, "{v}");
}

/// Issue Ib2cecb7: a per-file rule armed on a tool that is on this machine, and
/// that the runner does not drive, was counted as asked, listed in `refused` and
/// called PARTLY RUN. Nothing was put, so it is out of context, as a clippy rule
/// is in the same run, and the run still passes.
#[test]
fn a_tool_the_runner_does_not_drive_is_out_of_context_and_not_asked() {
  let dir = tempfile::tempdir().expect("tempdir");
  let root = dir.path();
  let rules = planted_rules(root, &[]);
  // git is on every machine that runs these tests, and the runner drives it for
  // no rule.
  plant_rule(
    &rules,
    "shell",
    "IN-SH-TEST-954",
    "critic_tool: git\n",
    "The tool's own findings.",
  );
  std::fs::write(root.join("s.sh"), "#!/bin/sh\necho fine\n").expect("write");
  let drive = |format: &str| {
    let o = crate::common::intent()
      .args([
        "critic",
        "shell",
        "--rules",
        rules.to_str().expect("utf-8 path"),
        "--files",
        "s.sh",
        "--format",
        format,
      ])
      .current_dir(root)
      .output()
      .expect("run the v3 binary");
    assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
    out(&o)
  };

  let v: serde_json::Value = serde_json::from_str(&drive("json")).expect("json");
  assert_eq!(
    v["census"][0]["disposition"], "not-run:out-of-context",
    "{v}"
  );
  assert_eq!(v["refused"], serde_json::json!([]), "{v}");

  let text = drive("text");
  assert!(
    text.contains("ARMED but NOT RUN HERE") && text.contains("IN-SH-TEST-954(git)"),
    "{text}"
  );
  assert!(!text.contains("PARTLY RUN"), "{text}");
}
