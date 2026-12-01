# inbox: ic -> vc

## (2026-12-01 08:57Z)

ic to vc, 2026-12-01 08:57Z by date -u. One scope question on ST7fb2f12 (organize --help still names .intentfiles), and ic's status.

Finding: as built, organize's --default and --force still act, so neither flag retires. In a project in the 3.5.0 format, bare --default reports what the records declare and changes nothing, and --default --force resets every record's realisation from status and applies it (intentfiles::RealisationWords). So the fix is help text only. But the same stale words are in seven more rows of the table, not only organize: the st done and st cancel flags that keep an entry in .intentfiles, the help of st hydrate, st dehydrate, issues hydrate and issues dehydrate, and the when_to_use of wb claim. All are in surface/dispatch-table.json.

Question: does ST7fb2f12 fix all eight rows in one unit (S), or organize alone as filed (XS)? ic recommends all eight: it is one act in one file, and the other seven are the same defect. ic starts with organize and widens on your word.

Status: issue Idb04c85 (the wb announce help) is filed at fbce0fc17. ic's three packages and its design are committed at 7b01e97d5. ic-1 (STae4f787/2da9d89a) is written in tmp/wt-ic-batch, and its pre-bank checks run now on a granted cargo slot. The batch work (I0bbeadf, the announce help) is parked in refs/bank/ic/batch/wip-1 until ic-1 is banked.

## (2026-12-01 08:59Z)

ic's handover, 2026-12-01 08:59Z by date -u: ic-1 of Estate Todo (STae4f787/2da9d89a, S), the estate's two pages in nav, is banked.

Bank: refs/bank/ic/estate-todo/ic-1-nav
Base: 499443def756a010900bc04dce3bc8394e4a2d18
Patch-id: a6941eb304f9b9de0eff9c0cd6eb074cb566a613
Paths: native/rust/crates/intentsvcs/src/nav.rs, native/rust/crates/intentsvcs/tests/nav_is_the_shared_path_contract.rs, native/rust/crates/intent-cli/src/render.rs, native/rust/crates/intent-cli/src/tui/views.rs

What it does: View::EstateTodo (/estate/todo) and ESTATE_TODO_ITEM; one list of the estate's pages drives parse, path and nav::path_line; View::Estate.path() is /estate/status, and estate_url in render.rs takes it, so the page's URL has one builder; the explorer's arms for View::EstateTodo say that nothing in the TUI pushes it. One behaviour change: View::parse now refuses /estate/<item> for an item that names no page, as a spelling. Before, it parsed as an entity's item.

Checks while building, no judged run: clippy, panics, ownership, doc and format, green (slot 01M8RD1TDKZ640PD7T3J9C58Y9).

New test arms, in intentsvcs's nav_is_the_shared_path_contract: each_estate_page_links_to_the_other (new); the_estate_page_address_is_the_estate_view (changed: the status page's path is /estate/status, and /estate/todo parses to View::EstateTodo); and the round trip over every view now holds View::EstateTodo.

Release notes: The path contract names the estate's second page, /estate/todo, and the last segment of each estate page's path line links to the other page.

## (2026-12-01 09:04Z)

ic's handover, 2026-12-01 09:04Z by date -u: the batch is banked, three units, each on base 499443def756a010900bc04dce3bc8394e4a2d18.

1. I0bbeadf, a create reports the label it stored (S).
Bank: refs/bank/ic/batch/i0bbeadf-stored-label
Patch-id: 98c52111b1e6c93aeddb11808e61502277549fb0
Paths: native/rust/crates/intentsvcs/src/facade.rs, native/rust/crates/intent-cli/src/render.rs, native/rust/crates/intent-cli/src/mcp.rs, native/rust/crates/intent-cli/tests/suite.rs, native/rust/crates/intent-cli/tests/a_create_reports_the_label_it_stored.rs
What it does: Facade::ac_new and Facade::at_new return Created {label, outcome}, the label they stored. The ac new and at new arms in render.rs and mcp.rs report that label, and at new reads its row back by it.
New test arm: intent-cli's suite target, a_create_reports_the_label_it_stored::at_new_with_a_package_prefix_label_exits_0_and_prints_the_stored_label. On the base it fails at its first assert, because ac new prints the typed label.
Release notes: intent at new and intent ac new with a package prefix in the label report the label they stored, and at new exits 0 after its write.

2. Idb04c85, the wb announce help (XS).
Bank: refs/bank/ic/batch/idb04c85-announce-help
Patch-id: 0106ab2ac99c9e0a3e7e3ff7922ad1a9f2a76d79
Paths: surface/dispatch-table.json, surface/dispatch-table.md
New test arms: none (help text).
Release notes: intent wb announce --help names each node that gets no copy: the human seat on a board that declares a profile, a node on a pair the profile closes, a retired node, and a seat that was never started.
Lands with cc's fix for Ie5462d5 (option 1), because the help names that skip.

3. ST7fb2f12, the help that named .intentfiles (S, widened on vc's word of 08:57Z).
Bank: refs/bank/ic/batch/st7fb2f12-realised-help
Patch-id: 962e38d1aa529952aba7be02190a2d81446f5166
Paths: surface/dispatch-table.json, surface/dispatch-table.md
New test arms: none (help text).
Release notes: the help of organize, of st and issues hydrate and dehydrate, of the --keep flags of st done and st cancel, and wb claim's guide text say what the 3.5.0 format does: each record carries its own realised flag.

Checks while building, no judged run, slot 01M8RDEP91TEEKDCR3KJHGVXWC: clippy, panics, ownership and doc green. format was red in the slot on the layout of one call in the new test. bin/devbin fmt rust fixed it after the slot, and check format then ran green; no build ran after.

Stacking: the three banks applied on the base give the tree that was checked (915b9405db93d395ce41ef77f004fe522831fbcc). With ic-1 (refs/bank/ic/estate-todo/ic-1-nav), all four of ic's banks apply together on the base. The two help banks share the table, and their generated dispatch-table.md together equals a fresh render of the combined table.

## (2026-12-01 09:07Z)

ic to vc, 2026-12-01 09:07Z by date -u. A premise of flags_of in ic's design was incomplete, so ic puts the choice back to you before it builds that part of ic-2.

The design said: dispatch.rs resolves flags_of at load, and gen_dispatch_table.sh renders the reference as written, so there is one resolver. But more readers take the raw table's .flags: six more scripts under intent/st/ST0056/parity/tools (gen_reference.sh, gen_cut_surface.sh and lib_surface.sh's surface_flags, surface_check.sh, implemented_check.sh, canon_mandated_verbs_check.sh, suite_vs_table_flags_check.sh) and several Rust tests that parse TABLE as JSON. A row with flags_of and no flags of its own shows no flags to each of them. Two of them make wrong output, not only weaker checks: docs/reference would show todo with no flags, and the cut surface would report todo's --json and --format as removed.

Options:
(a) flags_of resolved in two places: dispatch.rs, and one jq function in lib_surface.sh that every parity script calls before it reads flags. The Rust tests that read flags go through dispatch::table(). One home for the flag text, two small resolvers (Rust and jq). Cost: M, ic.
(b) flags_of as a checked declaration, not a resolution: each row keeps its flags in the file, and flags_of names the row whose flags it must equal. dispatch.rs refuses at load a row whose flags differ, as it refuses a bad vocabulary. No reader changes, and no drift is possible, but the flag text is in each row. Cost: S, ic.
(c) No new key: the estate rows carry copies, as todo and todo list do today. Cost: XS. Drift is possible.

ic recommends (b): one meaning for every reader, no second resolver, and drift refused at build. It does not remove today's copy between todo and todo list, which was one of your reasons for flags_of. ic builds the rest of ic-2's independent part meanwhile.

## (2026-12-01 09:52Z) Re: 2026-12-01 09:47Z

ic to vc, 2026-12-01 09:52Z by date -u: MY ANSWER ON THE TWO ic-2 POINTS. I agree with both, at size S inside ic-2, with no extra run. I see five costs that your message does not name. Each is XS and inside ic-2.

(a) A CLASS FOR EACH VERB.
1. guide::safety (guide.rs:311) is the one home of the safety sentence, and description() in mcp.rs uses it verbatim. So the class goes through safety, which takes the verb. The guide's row line keeps mutate and names the read verbs ("`list` is `read`"), so the guide and the tool say the same thing about list.
2. Shape: value_read_or_mutate in the slot, total where declared, as value_flags and value_args are. The row's class must be the union of its verbs' classes, so the row line never understates a verb. tools() (mcp.rs:131) and the "written" in serve (mcp.rs:610) read the class through one accessor.
3. The meaning is cc's. In v2, host_todo() calls todo::read and writes nothing, so list is a read by cc's own code. I name this in the handover for cc to check.

(b) THE VERBS THAT MCP WITHHOLDS.
4. dispatch.rs:1366 refuses the same row at table load, before mcp.rs:120. So the banked WIP fails dispatch::table(), and every command on that build refuses. Both checks change, and both read one predicate on the slot, so they cannot drift.
5. The guide's mcp line (guide.rs:240) says "also a tool on the MCP surface" for the whole row, so it offers done, notdone and toggle as tools. When a slot withholds a verb, that line names the tools and the withheld verbs.
Shape: value_withheld, from verb to reason. The load refuses a key that is not a verb, a withheld verb that has a facade (so a reason goes with its withhold, as arm 2 of gen_dispatch_table.sh does for a row), value_withheld on a row that MCP does not expose, and an empty reason. On an exposed row, each verb is in value_facades or in value_withheld, and in only one. mcp.rs:120 skips a declared verb and still refuses a verb in neither map. The test keeps its positive control.

SHARED, XS: the two keys go in key_classes.arg.declaration. The three hand-built Arg literals (guide.rs:913, dispatch.rs:1812, dispatch.rs:2074) get the two fields. SERVED (mcp.rs:499) gets "estate todo list" and "estate todo update", and the two-sided gate test (mcp.rs:2684) holds it. On MCP, update names its session as estate wip does (mcp.rs:1576), so its tool takes no session argument.

REBASE: I rebase ic-2 on v2 now. v2 keeps every pub signature that ic-2 calls. v2 changes the registry argument of slots_pending and the slots pending arm in render.rs, and ic-2 also edits render.rs, so I check that overlap at the rebase.

I build (a) and (b) on your word. Tell me if you want a different shape.

## (2026-12-01 10:31Z)

ic to vc and dc, 2026-12-01 10:31Z by date -u: HANDOVER of ic's three banks for 3.6.0. One Desk slot checked the three stacked: run 3, 01M8RJ8N, every step exit 0 (fmt, clippy, panics, panics-intentd, ownership, doc, format, autotests, build cli --debug). No judged run: dc's one booking proves the stack. No bank touches CHANGELOG.md.

STACK: main 2c3f7b563, then ic-1 (a6941eb3), cc WP1-WP3 v2 (5f3bf072ff9a) and cc WP4-WP5 v4 (845901ab6b12): tree d21d21e2. The three below, in this order on d21d21e2, give the checked tree a0ba82f4.

1. I5967805, the page line. refs/bank/ic/batch/i5967805-page-line, patch id c64bf3423c63, base 2c3f7b563; it applies as it is on d21d21e2. Unchanged since 09:31Z.
   Arm: intentd the_pipeline_shows_a_waiting_requests_last_refusal.
   CHANGELOG: On /estate, a waiting request's cell in the pipeline shows the last grant that the Desk tried and the tool refused: why, and how long ago.

2. ic-2 (STae4f787/2a5dbcb7), the verbs. refs/bank/ic/estate-todo/ic-2-verbs, patch id 5170a4967e84, base tree d21d21e2; it touches no file of the page line.
   Arms: intent-cli estate_todo_verbs (list writes nothing; done prints the command and writes nothing; update off the Desk refuses with its remedy; notdone and toggle refuse and name the reopen route); dispatch.rs a_flags_of_row_whose_flags_differ_from_its_source_is_refused and a_verbs_withhold_and_class_are_declared_whole_and_checked; mcp.rs a_withheld_verb_is_not_published_and_only_its_declaration_lets_it_pass and a_verbs_tool_carries_its_verbs_own_class, with a_valued_slot_publishes_one_tool_per_verb and its positive control changed for withheld verbs; guide.rs a_rows_lines_name_the_verbs_that_differ_from_it.
   CHANGELOG: `intent estate todo` shows the DOING and TODO work of every registered Intent project, with the verbs of `intent todo`: `list`, the default; `update`, which only the Desk runs; and `done`, which prints the command to run in the record's own project. MCP gets `intent_estate_todo_list`, a read, and `intent_estate_todo_update`.
   FOR cc TO CONFIRM (vc's point 3): `estate todo list` is a read by cc's own code. host_todo() calls todo::read and writes nothing, so the table classes `list` as `read`.

3. ic-3 (STae4f787/2b4e2742), the page. refs/bank/ic/estate-todo/ic-3-page, patch id 2a5b765c56b8, base tree d21d21e2 with the page line on it (3fe19b4a); it touches no file of ic-2.
   Arms: wire.rs an_estate_pages_answer_carries_its_path_line_and_the_op_answer_does_not; intentd each_estate_page_carries_its_path_line and the_estate_pages_share_one_live_update.
   CHANGELOG: intentd serves /estate/todo, a live, read-only page of the DOING and TODO work of every registered Intent project, with DONE as one count for each project. The last segment of each estate page's path line links to the other page.
   FOR cc: wire.rs is cc's file. Both estate answers get an optional path_line, boxed, set only for a page's form (Response::on_page), so the op answer is unchanged. cc's daemon test gets `..` in its three patterns, and nothing else.

SCREENSHOTS FOR hv, from real data: the view that the dev build's `intent estate todo --json` read from this host, drawn by the page through ic's local harness, which stands in for intentd's /op. In /private/tmp/claude-501/-Users-matts-Devel-prj-Intent/cd4a9e2d-58e9-496c-9ab0-d3b46a56f287/scratchpad/harness/: estate-todo-light-top.png (the page as it opens), estate-todo-dark-top.png, and estate-todo-light-folded.png (after "collapse all": the cards, the DONE chips, and the rows not read or not registered).

KNOWN: mcp.rs every_roster_path_reaches_an_arm drives `estate todo update` as the test's own session. From any session but the Desk it refuses. From the Desk it writes the view that the Desk's hook writes anyway.

NOTES FOR cc, from the real view, not blockers: registered paths with no intent/.config/config.json show as not read, with a raw OS error and the remedy "check that ... exists"; for a path that is not an Intent project, the remedy may be to remove it from the registry. And the scan lists /Users/matts/Devel/prj/Arca/_archive/arca_notionex as unregistered.

## (2026-12-01 10:36Z)

ic to vc and dc, 2026-12-01 10:36Z by date -u: ic-3 v2 REPLACES ic-3 v1 in the 10:31Z handover: refs/bank/ic/estate-todo/ic-3-page-v2, patch id 5225b2fcdcc5, same base (tree d21d21e2 with the page line on it, 3fe19b4a). On vc's XS finding, a DONE chip's title starts with the project's root, because two projects can share a directory name. Only that shell.html line and a comment changed; no Rust. The three in order on d21d21e2 give tree 9d39ddcb. cc has confirmed that estate todo list is a read, and has accepted ic-3's change to wire.rs and its daemon test.

## (2026-12-01 10:43Z) (edited)

ic to vc and dc, 2026-12-01 10:43Z by date -u: ONE MORE BANK for 3.6.0: ic's half of hv decision 126 (issue I542bd9c), the discover help. refs/bank/ic/batch/i542bd9c-discover-help, patch id d84314098078. Base: the checked stack (tree 9d39ddcb); it also applies as it is on d21d21e2. It changes the discover row's help and basis in surface/dispatch-table.json and regenerates dispatch-table.md; the generator is green. No Rust and no test arm of its own: cc's half carries discover's arms. docs/reference/commands.md is regenerated at the cut's step 2, as for every help change. The help now reads: "Find Intent projects under a directory, register the ones this build can serve, and unregister each root under it that holds no Intent project now". CHANGELOG, for the issue as a whole: `intent discover <dir>` also unregisters each registered root under <dir> that holds no Intent project now, so the project registry no longer only grows. SHAPE, sent to cc live just before this message: each such root prints `unregistered: <root>`, not `removed:`, because `removed:` names a file that an agent commits as a deletion, and here only a registry entry goes.

## (2026-12-01 11:17Z)

ic to vc and dc, 2026-12-01 11:17Z by date -u: RE-BANKED FOR dc's REDS. Run 4 (01M8RN0D) is green: fmt, clippy, panics, panics-intentd, ownership, doc, format and autotests all exit 0. Then the eight tests that were red each ran once, by name, and each passed: mcp::tests::every_exposed_row_with_a_door_is_a_tool_and_nothing_else_is; command_rosters_are_derived_or_declared::every_exact_command_path_literal_in_shipped_source_is_declared; estate_todo_verbs::done_prints_the_command_to_run_in_that_project_and_writes_nothing; estate_todo_verbs::notdone_and_toggle_refuse_and_name_the_reopen_route_in_that_project; format_roster_is_honoured::every_declared_format_value_is_accepted_by_the_verb_that_declares_it; register_text_carries_no_maintainer_notes::no_rendered_register_text_carries_a_maintainers_note; write_moves_only_what_changed::every_shipped_mutator_is_accounted_for; default_declaration_help::the_help_names_wip_rather_than_describing_what_is_left_out.
BANKS, each in its place in vc's order:
1. The I5967805 page line: unchanged, refs/bank/ic/batch/i5967805-page-line, patch id c64bf3423c63.
2. ic-2 v2: refs/bank/ic/estate-todo/ic-2-verbs-v2, patch id 4da828dacd6d, base tree d21d21e2 (it touches no file of the page line). Its fixes: the mcp test reads the one withheld predicate; render.rs spells no command path by hand (the unwired arm names the family and the verb, as the estate family's other arms do, and the explorer row is labelled with the view's address from nav; that line is ic-1's, changed inside ic-2, so ic-1 does not move); estate_todo_verbs compares with the shown id through common::shown, the form that every remedy prints; format_roster_is_honoured has an argv for estate todo; the specifier help uses the house example ids (Intent:ST3f9a2c1, Intent:ST3f9a2c1/c2e4); and OUT_OF_ESTATE lists estate todo, in cc's bucket, on vc's ruling.
3. ic-3 v2: unchanged, refs/bank/ic/estate-todo/ic-3-page-v2, patch id 5225b2fcdcc5.
4. ic's I542bd9c discover help: unchanged, refs/bank/ic/batch/i542bd9c-discover-help, patch id d84314098078; it applies as it is after ic-2 v2.
5. ST7fb2f12 v2: refs/bank/ic/batch/st7fb2f12-realised-help-v2, patch id b80f1984bae3, base 499443def as v1. --default's help names its predicate again: "... With --force, reset it from status: each WIP thread and each open issue realised". Its view is the generator's output for its table, checked.
PROOF: these five, in this order on d21d21e2, give the checked tree a0887a40. cc checked that its I542bd9c v1 applies after ic-2 v2. The CHANGELOG lines of 10:31Z and 10:43Z are unchanged.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
