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

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
