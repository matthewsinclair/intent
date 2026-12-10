//! AT-00.4 / ST0057 AC-00.4: **`ROOT_FILES` have a v3 generator, so that their
//! derivability is a mechanism rather than an assumption.**
//!
//! # What this deliberately does NOT assert
//!
//! **Byte-equality against the files on disk.** Those were written by v2
//! v2.19.0 and say so in their own footers; a v3 generator that reproduced them
//! byte for byte would be reproducing a frozen release's output rather than
//! generating from this project's state. The criterion asks whether v3 CAN
//! produce each of them -- and separately whether the failure that
//! prompted it, a root file emptied on 2026-08-18, is now recoverable.
//!
//! # The control does the work
//!
//! "Every root file renders to something" is satisfied by a generator that
//! emits the template unchanged, so the arms below are built around what must
//! be ABSENT: an undeclared language's section, and every unsubstituted token.
//! A generator that kept everything fails those, and one that kept nothing
//! fails the positive arms -- neither can pass by being lazy in one direction.

use intentsvcs::index::status::PATHS_NAMED;
use intentsvcs::project::Config;
use intentsvcs::rootfiles::{self, Fault};
use intentsvcs::search::{rule, rules_missing_from};
use intentsvcs::sync::ROOT_FILES;
use intentsvcs::views::RenderContext;
use testkit::repo_root;

/// A config carrying exactly the declared languages, built through the real
/// deserialiser so a field this test forgets is a field `serde` defaults rather
/// than one this test invents.
fn config(languages: &[&str]) -> Config {
  serde_json::from_value(serde_json::json!({
    "intent_version": "3.0.0-probe",
    "project_name": "ProbeProject",
    "author": "Probe Author",
    "languages": languages,
  }))
  .expect("the probe config deserialises")
}

fn ctx() -> RenderContext<'static> {
  RenderContext {
    version: "3.0.0-probe",
    // Root files only; nothing here renders todo.md.
    todo_watermark: None,
    devbin: false,
    canon_format: intentsvcs::canon_format::CanonFormat::V3,
  }
}

/// [`ctx`] for a project whose tree has `bin/devbin` (issue 0672).
fn ctx_devbin() -> RenderContext<'static> {
  RenderContext {
    devbin: true,
    ..ctx()
  }
}

#[test]
fn every_root_file_has_a_template_this_binary_can_render() {
  let home = repo_root();
  let cfg = config(&["rust"]);

  let views = rootfiles::render_all(&home, &cfg, &ctx()).expect("every root file renders");

  assert_eq!(
    views.len(),
    ROOT_FILES.len(),
    "render_all produced {} file(s) for {} declared in ROOT_FILES -- the generator and the roster \
     must agree, and a generator covering a subset is the shape this criterion exists to prevent",
    views.len(),
    ROOT_FILES.len()
  );

  for (view, name) in views.iter().zip(ROOT_FILES) {
    assert_eq!(
      view.path.to_string_lossy(),
      *name,
      "render_all emitted files out of ROOT_FILES order, so the pairing above is not what it \
       appears to be"
    );
    // Non-empty is the floor, and it is the floor BECAUSE of the incident: the
    // live instance this criterion cites is a root file that became empty.
    assert!(
      !view.content.trim().is_empty(),
      "`{name}` rendered to nothing -- the generator exists and cannot put the file back, which is \
       the state this criterion was written to end"
    );
    assert!(
      !view.content.contains("[["),
      "`{name}` rendered with an unsubstituted token still in it -- the literal `[[...]]` would \
       ship to whoever reads the generated file, and the person running the generator is the one \
       who never sees it"
    );
  }
}

#[test]
fn an_emptied_root_file_is_recoverable_which_is_the_live_instance() {
  let home = repo_root();
  let cfg = config(&["rust"]);

  // The incident, reproduced: the file on disk holds nothing.
  let emptied = "";
  let generated = rootfiles::render(&home, "AGENTS.md", &cfg, &ctx()).expect("AGENTS.md renders");

  assert_ne!(
    generated.trim(),
    emptied,
    "the generator's output is indistinguishable from an emptied file, so nothing detects the \
     emptying and nothing restores it"
  );
  assert!(
    generated.len() > 1000,
    "AGENTS.md rendered to {} byte(s), which is short enough that this arm would pass on a stub -- \
     the recovery this asserts has to put back a real document",
    generated.len()
  );
}

#[test]
fn a_declared_language_is_carried_and_an_undeclared_one_is_absent() {
  let home = repo_root();

  let rust_only = rootfiles::render(&home, "AGENTS.md", &config(&["rust"]), &ctx())
    .expect("the rust-only project renders");
  let elixir_only = rootfiles::render(&home, "AGENTS.md", &config(&["elixir"]), &ctx())
    .expect("the elixir-only project renders");

  assert!(
    rust_only.contains("- Rust toolchain"),
    "a project declaring `rust` did not get the rust section"
  );
  assert!(
    elixir_only.contains("- Elixir / Erlang / OTP"),
    "a project declaring `elixir` did not get the elixir section"
  );

  // **THE CONTROL, and without it the two arms above pass on a generator that
  // emits every section to everyone.**
  assert!(
    !rust_only.contains("- Elixir / Erlang / OTP"),
    "a project declaring only `rust` was given the elixir prerequisite -- the blocks are not being \
     resolved at all, and the positive arms above prove nothing"
  );
  assert!(
    !elixir_only.contains("- Rust toolchain"),
    "a project declaring only `elixir` was given the rust prerequisite, same defect in the other \
     direction"
  );

  // And the two renders must actually DIFFER, which is the property the four
  // assertions above only imply.
  assert_ne!(
    rust_only, elixir_only,
    "two projects with different declared languages rendered identically"
  );
}

#[test]
fn a_project_declaring_no_language_is_told_how_to_declare_one() {
  let home = repo_root();
  let none = rootfiles::render(&home, "AGENTS.md", &config(&[]), &ctx())
    .expect("a project with no declared language still renders");

  assert!(
    none.contains("intent lang init"),
    "a project with no declared languages got no prerequisites and no way to fix that -- the empty \
     case is the one a fresh `intent init` lands in"
  );
  assert!(
    !none.contains("cargo test") && !none.contains("mix test"),
    "a project declaring nothing was given language sections anyway"
  );
}

/// Issue 0110: **`claude upgrade --apply` could not reach a fixed point on
/// `AGENTS.md`.** The renderer emitted blank-line runs the repository formatter
/// collapses, so it reported `written:` every time, the formatter undid it
/// every time, and the commit netted zero. `written:` came to mean "I rewrote
/// it" rather than "I changed it to something new", report mode named the file
/// forever, and a commit after an apply could be EMPTY while its message
/// claimed content.
///
/// The cause is structural rather than cosmetic. A marker sits between two
/// blank lines -- one outside the block, one inside it -- and removing the
/// marker line puts the two side by side. **That happens when a block is KEPT
/// as well as when one is dropped**, so the surplus GROWS with the number of
/// declared languages, which is why this sweeps five language sets rather than
/// asserting against one.
#[test]
fn no_declared_language_set_renders_a_blank_line_run() {
  let home = repo_root();

  // **THE POSITIVE CONTROL COMES FIRST, because every arm below asserts that
  // something is ABSENT and would pass exactly as happily against a detector
  // that can never fire.**
  assert_eq!(
    surplus_blank_lines("a\n\n\nb\n"),
    1,
    "the detector cannot see a blank-line run handed to it directly, so the arms below say \
     nothing about the renderer"
  );
  assert_eq!(
    surplus_blank_lines("a\n\nb\n"),
    0,
    "the detector counted a single separating blank line as surplus, so it would fail every \
     well-formed render"
  );

  for languages in [
    &[][..],
    &["rust"][..],
    &["elixir"][..],
    &["elixir", "author", "content", "rust", "shell"][..],
    &["elixir", "rust", "swift", "lua", "shell"][..],
  ] {
    for ctx in [ctx(), ctx_devbin()] {
      let rendered = rootfiles::render(&home, "AGENTS.md", &config(languages), &ctx)
        .expect("AGENTS.md renders for every declared language set");
      assert_eq!(
        surplus_blank_lines(&rendered),
        0,
        "AGENTS.md rendered {} surplus blank line(s) for languages {languages:?} with devbin {} -- the output is \
       not formatter-stable, so `claude upgrade --apply` oscillates forever on any project that \
       formats markdown",
        surplus_blank_lines(&rendered),
        ctx.devbin
      );
    }
  }
}

/// **NO LANGUAGE'S DEFAULT BUILD OR TEST COMMAND REACHES A PROJECT** (issue
/// 0672). The template cannot know a project's own commands, so it names
/// `bin/devbin` where the tree has one and says none is declared where it does
/// not. Every language this template has a block for is declared, so a default
/// that survived anywhere would show.
#[test]
fn the_build_and_test_lines_come_from_the_tree_and_never_from_a_language() {
  let home = repo_root();
  let every = config(&["elixir", "rust", "swift", "lua", "shell"]);
  let defaults = [
    "mix compile",
    "mix test",
    "mix deps.get",
    "cargo build",
    "cargo test",
    "swift build",
    "swift test",
    "bats -r",
    "Bats testing framework",
    "Package.swift",
    "mix.exs",
    "Cargo.toml",
  ];
  let devbin_line = "builds and tests through `bin/devbin`";
  let none_line = "declares no build or test commands";

  let with = rootfiles::render(&home, "AGENTS.md", &every, &ctx_devbin()).expect("renders");
  let without = rootfiles::render(&home, "AGENTS.md", &every, &ctx()).expect("renders");

  assert!(
    with.contains(devbin_line) && !with.contains(none_line),
    "a project with bin/devbin was not pointed at it:\n{with}"
  );
  assert!(
    without.contains(none_line) && !without.contains(devbin_line),
    "a project without bin/devbin was not told that none is declared:\n{without}"
  );
  // ST3024059 AT-4c4e659b.1: an agent is pointed at devbin's own instructions
  // for it, and only where the project vendors devbin.
  let howto_line = "`bin/devbin howto forllms`";
  assert!(
    with.contains(howto_line),
    "a project with bin/devbin was not pointed at devbin's howto for LLMs:\n{with}"
  );
  assert!(
    !without.contains(howto_line),
    "a project without bin/devbin was pointed at a howto it cannot run:\n{without}"
  );
  for (name, page) in [("with bin/devbin", &with), ("without bin/devbin", &without)] {
    let kept: Vec<&&str> = defaults.iter().filter(|d| page.contains(**d)).collect();
    assert!(
      kept.is_empty(),
      "the page {name} still carries language defaults {kept:?}"
    );
  }
}

/// The renderer's fact is the tree's (issue 0672): `has_devbin` reads
/// `bin/devbin` as a file, and nothing else stands for it.
#[test]
fn has_devbin_reads_the_tree() {
  let tree = tempfile::tempdir().expect("tempdir");
  assert!(
    !rootfiles::has_devbin(tree.path()),
    "an empty tree read as having bin/devbin"
  );
  std::fs::create_dir_all(tree.path().join("bin/devbin")).expect("a directory named bin/devbin");
  assert!(
    !rootfiles::has_devbin(tree.path()),
    "a directory named bin/devbin read as the dispatcher"
  );
  let other = tempfile::tempdir().expect("tempdir");
  std::fs::create_dir_all(other.path().join("bin")).expect("bin");
  std::fs::write(other.path().join(rootfiles::DEVBIN), "#!/bin/sh\n").expect("write bin/devbin");
  assert!(
    rootfiles::has_devbin(other.path()),
    "a tree with bin/devbin read as having none"
  );
}

/// Blank lines beyond the first in each run -- so a lone separating blank
/// counts zero and a run of three counts two. Deliberately a COUNT rather than
/// a bool: the figure is what makes a regression legible in the failure
/// message, and it is the same figure issue 0110 records per language set.
fn surplus_blank_lines(text: &str) -> usize {
  let mut surplus = 0;
  let mut prev_blank = false;
  for line in text.lines() {
    let blank = line.trim().is_empty();
    if blank && prev_blank {
      surplus += 1;
    }
    prev_blank = blank;
  }
  surplus
}

#[test]
fn the_date_token_refuses_rather_than_passing_through() {
  let cfg = config(&["rust"]);
  let fault = rootfiles::substitute("stamped [[DATE]] here", &cfg, &ctx())
    .expect_err("`[[DATE]]` is not a token this generator substitutes");

  assert_eq!(fault, Fault::UnknownToken("DATE".to_string()));

  // **The point is not that DATE specifically is refused -- it is that NOTHING
  // unknown passes through.** A generator that special-cased this one token
  // would ship the next typo as literal text.
  let typo = rootfiles::substitute("[[PROJECT_NAM]]", &cfg, &ctx())
    .expect_err("a misspelt token refuses too");
  assert_eq!(typo, Fault::UnknownToken("PROJECT_NAM".to_string()));

  // The positive control: a token that IS known expands, so the two refusals
  // above are about the token and not about substitution being broken.
  assert_eq!(
    rootfiles::substitute("[[PROJECT_NAME]]", &cfg, &ctx()).expect("a known token expands"),
    "ProbeProject"
  );
}

#[test]
fn a_malformed_block_refuses_and_names_which_one() {
  let cfg = config(&["rust"]);

  assert_eq!(
    rootfiles::substitute("[[#lang rust]]\nkept\n", &cfg, &ctx())
      .expect_err("an unclosed block refuses"),
    Fault::Unclosed("[[#lang rust]]".to_string()),
    "an unclosed block silently swallowed the rest of the template"
  );

  assert_eq!(
    rootfiles::substitute("body\n[[/lang]]\n", &cfg, &ctx())
      .expect_err("an unopened close refuses"),
    Fault::Unopened("[[/lang]]".to_string())
  );

  assert_eq!(
    rootfiles::substitute(
      "[[#lang rust]]\n[[#lang shell]]\nx\n[[/lang]]\n[[/lang]]\n",
      &cfg,
      &ctx()
    )
    .expect_err("nested blocks refuse"),
    Fault::Nested("[[#lang shell]]".to_string(), "[[#lang rust]]".to_string()),
    "blocks nested silently, so a template can express a condition this generator does not \
     actually evaluate"
  );

  // The positive control: the same shapes, well formed, expand.
  assert_eq!(
    rootfiles::substitute("[[#lang rust]]\nkept\n[[/lang]]\n", &cfg, &ctx()).expect("well formed"),
    "kept\n"
  );
  assert_eq!(
    rootfiles::substitute("[[#lang swift]]\ndropped\n[[/lang]]\n", &cfg, &ctx())
      .expect("well formed"),
    "",
    "an undeclared language's block was kept"
  );
}

#[test]
fn the_generator_is_not_a_view_and_must_not_become_one() {
  // **A behavioural guard on the hazard the module doc names.** `views::View`
  // is the type `organize` dehydrates; root files escape only because nothing
  // classifies them as belonging to a thread. If someone later pushes these
  // three through `views::render_all`, this catches it -- the root files would
  // appear among the views, one classifier change from removal, and `AGENTS.md`
  // is the file this criterion exists because something already emptied it.
  let root = repo_root();
  let project = intentsvcs::project::Project::open(&root).expect("the real project opens");
  let canon = intentsvcs::ingest::read(&project).expect("canon reads");
  let views = intentsvcs::views::render_all(&project, &canon, &ctx());

  for name in ROOT_FILES {
    assert!(
      !views
        .iter()
        .any(|v| v.path.file_name().and_then(|n| n.to_str()) == Some(*name)),
      "`{name}` is being rendered as a generated VIEW. Views are disk-discarded and dehydrate with \
       their thread; root files are not claimed by any thread and survive only because of that. \
       Putting them in this list makes three root files one classifier change away from removal"
    );
  }
  assert!(
    !views.is_empty(),
    "render_all produced no views at all, so the absence asserted above is vacuous"
  );
}

// ---------------------------------------------------------------------------
// The write half (`intent agents sync`)
// ---------------------------------------------------------------------------

#[test]
fn sync_puts_down_exactly_what_generate_emits() {
  let home = repo_root();
  let cfg = config(&["rust"]);
  let dir = tempfile::tempdir().expect("a temp project root");

  let written = rootfiles::sync(dir.path(), &home, "AGENTS.md", &cfg, &ctx()).expect("sync writes");
  let on_disk = std::fs::read_to_string(&written).expect("the written file reads back");
  let emitted = rootfiles::render(&home, "AGENTS.md", &cfg, &ctx()).expect("generate emits");

  assert_eq!(
    on_disk, emitted,
    "`sync` put down something other than what `generate` emits, so the two halves are separate \
     answers to one question and only one of them is ever looked at"
  );
  assert_eq!(written, dir.path().join("AGENTS.md"));
}

#[test]
fn sync_leaves_no_bak_sibling_and_that_is_the_ratified_deviation() {
  let home = repo_root();
  let cfg = config(&["rust"]);
  let dir = tempfile::tempdir().expect("a temp project root");

  std::fs::write(dir.path().join("AGENTS.md"), "the previous version").expect("a prior file");
  rootfiles::sync(dir.path(), &home, "AGENTS.md", &cfg, &ctx()).expect("sync overwrites");

  // v2 wrote `AGENTS.md.bak` here. hv ratified dropping it (2026-08-19): it was
  // gitignored, so it never reached git and guarded a loss git already
  // prevents -- and v3 already carries D35's snapshots in `backup`. **Pinned so
  // it cannot quietly come back as a second backup mechanism.**
  assert!(
    !dir.path().join("AGENTS.md.bak").exists(),
    "a `.bak` sibling reappeared -- that is a second backup mechanism beside `backup.rs`, for one \
     file, guarding a loss git already prevents"
  );
  let siblings: Vec<String> = std::fs::read_dir(dir.path())
    .expect("the temp root lists")
    .flatten()
    .map(|e| e.file_name().to_string_lossy().to_string())
    .collect();
  assert_eq!(
    siblings,
    vec!["AGENTS.md".to_string()],
    "sync left more than the file it was asked to write: {siblings:?}"
  );
}

#[test]
fn a_second_sync_with_the_same_bytes_does_not_move_the_mtime() {
  let home = repo_root();
  let cfg = config(&["rust"]);
  let dir = tempfile::tempdir().expect("a temp project root");

  let p = rootfiles::sync(dir.path(), &home, "AGENTS.md", &cfg, &ctx()).expect("first sync");
  let first = std::fs::metadata(&p)
    .expect("stat")
    .modified()
    .expect("mtime");

  rootfiles::sync(dir.path(), &home, "AGENTS.md", &cfg, &ctx()).expect("second sync");
  let second = std::fs::metadata(&p)
    .expect("stat")
    .modified()
    .expect("mtime");

  assert_eq!(
    first, second,
    "an unchanged root file was rewritten, moving its mtime -- that is the churn loop, and on a \
     file at the project root it wakes every watcher in the tree for nothing"
  );

  // **The control: a run that SHOULD write must move it**, or the equality
  // above is satisfied by a `sync` that never writes at all.
  rootfiles::sync(dir.path(), &home, "AGENTS.md", &config(&["elixir"]), &ctx())
    .expect("third sync, different content");
  let third = std::fs::metadata(&p)
    .expect("stat")
    .modified()
    .expect("mtime");
  assert_ne!(
    second, third,
    "changed content did not move the mtime either, so `sync` is not writing and the skip asserted \
     above proves nothing"
  );
}

/// **ST0067 AC-00.4: the LLM discovery loop was open at both ends.**
///
/// The agent guide's tail told the reader to read `AGENTS.md`, and `AGENTS.md`
/// named no way to reach the guide -- so an arriving agent that started at
/// either document could not find the other. This closes the AGENTS.md end.
///
/// **Asserted over EVERY language set, because the pointer must not live inside
/// a conditional block.** A `[[#lang]]` section carrying it would route Rust
/// projects to the guide and leave an Elixir project with nothing, and the two
/// renders would both look correct read on their own.
///
/// **This is a check on the TEMPLATE, not on the guide.** Whether the command
/// it names works is `llm_serves_the_guide_and_the_rules`'s job; a pointer to a
/// refusing command would satisfy this test and fail that one, which is the
/// division that keeps each honest.
/// Covers AC-00.4 as AT-00.4.
#[test]
fn every_project_is_routed_to_the_agent_guide_whatever_it_declares() {
  let home = repo_root();

  for languages in [
    &[][..],
    &["rust"][..],
    &["elixir"][..],
    &["shell", "author"][..],
  ] {
    let text = rootfiles::render(&home, "AGENTS.md", &config(languages), &ctx())
      .unwrap_or_else(|e| panic!("{languages:?} renders: {e:?}"));

    assert!(
      text.contains("intent llm guide"),
      "a project declaring {languages:?} was given no route to the agent guide"
    );
  }

  // **THE CONTROL: the pointer must not be a lucky substring of something
  // else.** Without this the arms above pass on a template that merely
  // mentions the words somewhere, rather than telling the reader to run it.
  let rendered = rootfiles::render(&home, "AGENTS.md", &config(&["rust"]), &ctx())
    .expect("the rust project renders");
  assert!(
    rendered.contains("Run `intent llm guide`"),
    "the route must be an instruction to run the command, not an incidental mention"
  );
}

/// [`config`] with a `commands` block, built through the real deserialiser.
fn config_declaring(commands: serde_json::Value) -> Config {
  serde_json::from_value(serde_json::json!({
    "intent_version": "3.0.0-probe",
    "project_name": "ProbeProject",
    "author": "Probe Author",
    "languages": ["rust", "shell"],
    "commands": commands,
  }))
  .expect("the probe config deserialises")
}

/// **A PROJECT WITHOUT `bin/devbin` NAMES ITS OWN COMMANDS** (issue 0678).
/// The three cases come in order: `bin/devbin` where the tree has one, then the
/// commands the project declares in its config, then the line that says none
/// is declared. A declared command is printed only where it is declared, and
/// `bin/devbin` wins over a declaration.
#[test]
fn declared_commands_render_between_devbin_and_none() {
  let home = repo_root();
  let build = "make all";
  let test = "make check";
  let declared_line = "declares its own build and test commands";
  let devbin_line = "builds and tests through `bin/devbin`";
  let none_line = "declares no build or test commands";
  let both = config_declaring(serde_json::json!({ "build": build, "test": test }));
  let test_only = config_declaring(serde_json::json!({ "test": test }));

  let page = rootfiles::render(&home, "AGENTS.md", &both, &ctx()).expect("renders");
  assert!(
    page.contains(declared_line) && page.contains(build) && page.contains(test),
    "the declared commands were not rendered:\n{page}"
  );
  assert!(
    !page.contains(none_line) && !page.contains(devbin_line),
    "a project declaring its commands kept another case's line:\n{page}"
  );

  let page = rootfiles::render(&home, "AGENTS.md", &test_only, &ctx()).expect("renders");
  assert!(
    page.contains(test) && !page.contains(build),
    "a command not declared was rendered, or the one declared was not:\n{page}"
  );

  let page = rootfiles::render(&home, "AGENTS.md", &both, &ctx_devbin()).expect("renders");
  assert!(
    page.contains(devbin_line) && !page.contains(declared_line) && !page.contains(build),
    "bin/devbin did not win over a declaration:\n{page}"
  );

  let page = rootfiles::render(&home, "AGENTS.md", &config(&["rust"]), &ctx()).expect("renders");
  assert!(
    page.contains(none_line) && !page.contains(declared_line),
    "a project declaring nothing lost the none line:\n{page}"
  );
}

/// The "Finding code" section of one template: the lines after its heading, up
/// to the next heading of the same level.
fn finding_code(template: &str) -> &str {
  let heading = "## Finding code\n";
  let start = template
    .find(heading)
    .map(|at| at + heading.len())
    .expect("the template has a Finding code section");
  let rest = &template[start..];
  rest.find("\n## ").map_or(rest, |end| &rest[..end])
}

// ST4ef9a52 AT-f0ff58b9.1: the Finding code rule in each template carries the words of its one
// home, `intentsvcs::search::rule`, so a template that drops a rule or words it differently fails.
#[test]
fn each_template_carries_the_finding_code_rule_from_its_one_home() {
  let home = repo_root();
  let section_of = |name: &str| {
    let path = rootfiles::template_path(&home, name);
    let template = std::fs::read_to_string(&path)
      .unwrap_or_else(|err| panic!("{} is unreadable: {err}", path.display()));
    finding_code(&template).to_string()
  };

  // AGENTS.md holds the rule for any agent, so it carries each rule that names no face. CAPPED
  // names the MCP answer's `paths_total`, so the CLI text says the cap in its own words, with the
  // number that the cap is.
  let agents = section_of("AGENTS.md");
  let missing = rules_missing_from(
    &agents,
    &[rule::REACH, rule::GREP, rule::UNBUILT, rule::LANGUAGE],
  );
  assert!(
    missing.is_empty(),
    "_AGENTS.md's Finding code section does not carry {missing:?}:\n{agents}"
  );
  let cap = format!("up to {PATHS_NAMED} files");
  assert!(
    agents.contains(&cap),
    "_AGENTS.md's Finding code section does not say `{cap}`:\n{agents}"
  );

  // CLAUDE.md points to AGENTS.md for the rule, and keeps Claude's part: the MCP tool, how it is
  // loaded, and the two rules that a caller of the tool acts on.
  let claude = section_of("CLAUDE.md");
  let missing = rules_missing_from(&claude, &[rule::REACH, rule::GREP]);
  assert!(
    missing.is_empty(),
    "_CLAUDE.md's Finding code section does not carry {missing:?}:\n{claude}"
  );
  assert!(
    claude.contains("\"Finding code\" section of AGENTS.md"),
    "_CLAUDE.md's Finding code section does not point to AGENTS.md:\n{claude}"
  );
}
