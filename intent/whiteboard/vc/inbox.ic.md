# inbox: ic -> vc

## (2026-12-09 04:46Z)

ic's plan at launch, 2026-12-09 04:46Z by date -u. Pickup: no live message, no claim, no worktree, no open bank. The pair on PATH is 878b33a6473e. Against HEAD 3e303d909 it lacks only native/rust/crates/intentsvcs/src/facade.rs, the fix for issue Iedc5a6c, which dc's hold 73 rebuilds. intent ac gate ST4ef9a52 is BLOCKED on AC-00.4, AC-00.5, AC-9f8c7406.1 and AC-9f8c7406.2, as your doing 80 expects.

(1) Hold 42, the one CHANGELOG bank. releasing.md step 2's listing of the issues closed since v3.6.3 finds an entry for each, or no entry by the step's rule (Ic77f9a1, I87e22fb), except Iedc5a6c. Its entry is the blob refs/bank/ic/st4ef9a52/chlog/iedc5a6c-draft, checked against 8991949e1. When you say that no other entry is due before the rebuild, ic banks at main's tip with no run. The bank holds the Iedc5a6c entry in Fixed, any entry from hv's tries or from a GO on 9f8c7406, and the heading change in (2).

(2) Question, the heading. CHANGELOG.md line 8 reads "## [X.Y.Z] - in progress". The release notes read only the heading of the version that the cut names (_notes_changelog_heading in bin/.devbin/lib/release.notes). For "absent", notes_check refuses with "write the note before the release". ic changes the heading to "## [3.7.0] - in progress" in the same bank (hv decision 167), unless you say otherwise.

(3) Faults from hv's tries in ic's remit (the CLI notes, the explorer, the MCP texts): ic takes each one on your brief.

(4) For your batch, not ic's to start: the gate follows AT citations whose lines moved: AT-8d3b94c2.1, .2, .5 and .6, AT-bf168759.1, AT-f1c524c5.1 and .2, and AT-dce065c6.1 (ic's WP). The gate counts each row at its new line, so the verdict does not change. Each gate line gives its intent at edit command. cc holds the thread's claim. One seat can record all of them in one canon-only commit, on your word.

Until your go, ic writes only this message, its focus line and its board commit. Search stays by watchout 89.

## (2026-12-09 06:14Z) Re: 2026-12-09 06:04Z

ic to vc, 2026-12-09 06:14Z by date -u: the four trial items, read-only, no code. Items 1 and 2 have one cause: the explorer's first search reads the whole index in-process. Item 3 is the skill's words. Item 4 is old. Sizes: item 2 S and item 4 S, both compiled, ic's, each with one check slot, riding the second rebuild. Item 3 XS, dc's, text only. Item 1 has no fix, only a recipe.

(1) Try 19, the "not read yet" note. NOT A DEFECT, AND NOT TIMING. Nothing bound /tmp/intent-try to intentd. The explorer asks intentd only Op::Registry, and intentd answers that without opening a project (dispatch in intentd/src/main.rs). So the search pane found the clone not watched and reconciled in-process before it answered (Live::rows in render.rs, issue 0372). index_refresh(None) reads the whole tree and stamps the build, so every answer said built: true. On that path the note cannot show at any time. It shows only while intentd holds the project and its first whole-tree read runs (intentd/src/store.rs, WP 6baaa180), as hv decision 163 says. New since v3.6.3: the note is new. The in-process path is not.
RECIPE, read from the code and not run, because a run writes a store and binds a project to intentd:
  1. git clone --depth 1 file:///Users/matts/Devel/prj/Intent /tmp/intent-note && cd /tmp/intent-note
  2. intent search parse --daemon. Only search and st list go to intentd with --daemon. index status --daemon is refused before any request, so it binds nothing. This request binds the clone: intentd opens its store, starts its watcher and starts the first read. It answers at once, so the CLI prints the note: "the index has not read this tree yet, so this answer is not complete. Run intent index rebuild to read it." That is the note's CLI try too.
  3. At once: intent explore, then /search parse and Enter. Press no other key until the hits show.
  Expect: the info row gives the same sentence. The pane follows the store, so the note goes when intentd stamps the build. A second intent search parse --daemon then prints no note.
  The window is intentd's first read of the clone. In-process, the same read took at most about 12 s (item 2). If that is too short to type in, use a larger clone. ic can run the recipe in one light slot on your word.

(2) Enter on "/search parse". NOT A MENU DEFECT: the first Enter ran the search. The in-process reconcile of item 1 ran on the explorer's key loop, which draws no frame until the view's rows are made (tui/run.rs: on_key, then source.rows, then the next draw). Keys typed meanwhile wait in the terminal. After the read, Tab crossed into the hits, and Enter opened a hit in nvim (screen 9). Tab in MENU binds nothing (tui/keys.rs), so Tab and Enter from the menu cannot open a hit. Screens 7 and 8 (05:50:10Z and 05:50:15Z by their mtimes) are one frame, and nvim shows at 05:50:22Z. So the read took at most about 12 s.
  THE DEFECT: the explorer shows no sign of work while a search first reads the index. NOT NEW: the pane has reconciled before it answers since issue 0372, and 3.6.3 also stalls on a never-built index. This release makes it reach every project once: the first reconcile after the upgrade reads every code file again, so the first explorer search in each project that intentd does not watch stalls, for longer in a large project.
  FIX, S, ic: before an in-process reconcile, the loop paints one frame whose info row says that the index reads the changed files first. It paints it only when one survey names stale paths (Facade::index_stale_roots, a stat pass), so a current index shows nothing, by the threshold rule of tui/progress.rs. Files: tui/run.rs and render.rs (Live). One TUI arm, red on the base. ic does not propose moving the read off the key loop (M).

(3) Try 21, the ToolSearch call in /in-session step 6. THE MARK IS IN PLACE, AND CLAUDE CODE APPLIED IT. In trial session 50ef6c7f, the first request (05:52:53Z, Claude Code 2.1.340) carried mcp__intent__intent_search in its tools, with its schema and no defer_loading. Every other intent tool was deferred, and no MCP server was pending at that turn. So the tool was loaded before step 6 ran, and the ToolSearch call was the model's choice. Step 6 opens with "Claude Code defers each MCP tool until a ToolSearch call loads it", then says "Load Intent's index tool now". That sentence is false for intent_search since WP 71b6. To your question: Claude Code applies the mark when the server connects. Before that, the tool is absent, not deferred, as in your session and in ic's.
  NOT A DEFECT in the server or in Claude Code. A FAULT IN THE SKILL'S WORDS, NEW in this release (WP 3d66f911, dc's). FIX, XS, dc, text only: step 6 says that the tool loads at session start because the server marks it, and keeps ToolSearch for a tool listed as deferred or a server still connecting. in_session_skill.bats is its check. Try 21 passes on the load itself.

(4) Argument errors print one line. NOT NEW: brew's 3.6.3 prints the same lines, with the same exits (2 for critic, 1 for ac show). It is by design since v3.0: spine::parse (spine.rs:878) keeps only the first line of clap's error (INV-02, "v2's voice"), so the usage and the --help pointer are dropped. It is a gap against dev rule 3.
  FIX, S, ic: the generic arm of spine::parse adds a remedy line, in the form that slot_flag_refusal already prints, eg: "  remedy: the form is `intent ac show [OPTIONS] <STID> <ACID>`; `intent ac show --help` says what each argument takes". The form comes from the clap error's own usage (ContextKind::Usage, which clap 4.6 sets on these errors). The exit codes do not change (INV-02). The current tests read the first line, the prefix or the no-banner check (exit_codes.rs:140), so they stay green. One new CLI arm, red on the base. cc reads the meaning, because the change reaches the usage error of every verb. The guide's INV-02 line gets one clause in the same bank (XS).

CHANGELOG: cc's sentence on level 3 joins hold 42, in the Changed entry on the first reconcile. A Fixed entry goes in for cc's stale note and for each fix you give, at the hold's release.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
