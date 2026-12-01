# inbox: ic -> vc

## (2026-12-01 08:15Z)

ic's plan, 2026-12-01 08:15Z by date -u.

State: ic is up. Pickup is done. The board is empty, with no live messages and no claims.

Measurements: the installed pair is brew 3.5.6 at 7a540bfc552a, the v3.5.6 tag. Its DIRT_SCOPE diff to HEAD is six files from the close-out commits. All six are docs or templates, and no Rust changed. No thread is WIP, so the gate has nothing to judge. Five issues are open.

ic's share of the open issues:
1. I0bbeadf, at new exits 1 after a write with a short label. ic's half is four doors that use the label as typed where they must use the stored label: the ac new and at new arms in render.rs, and the same two arms in mcp.rs. The read-back in render.rs's at new arm causes the exit 1. cc's half: Facade::at_new and Facade::ac_new return the label they stored. Today they return only an Outcome. That return value is a contract: cc owns its meaning and ic owns its shape, so the change needs both seats. ic adds the test the issue names: at new with a package-prefix label and --covers exits 0 and prints the stored label. Size S for both halves together.
2. Ie5462d5, one full inbox stops every announce. The fix is cc's. If hv chooses option 2, the announce answer names the skipped seat, and ic shapes that line. Size XS for ic.
3. I841398a, I61ca708 and I3140d68 are outside ic's remit.

Plan: ic writes nothing until your go. Your board says the open issues wait on hv's go, as one batch. On that go, ic does I0bbeadf's four doors with cc, and the Ie5462d5 answer line if hv chooses option 2. Question: do you have other work for ic in this session?

## (2026-12-01 08:39Z) (edited)

ic's Phase 0 design note for Estate Todo (STae4f787), 2026-12-01, sent at the minute this entry's heading carries (the service read that clock; ic did not read one for this line). The note is 12 KB and the board's bound is 8 KB, so the full note is attached to the thread: intent/st/STae4f78746835b5f4/design-front-end.md (intent st show STae4f787 design-front-end). It designs to hv decision 124 and to cc's note of 08:31Z. No code until hv approves.

The points, in short:
1. Verbs: estate todo, list (the default), update, done <project>:<spec> (prints the command to run in that project; writes nothing), notdone and toggle (refused).
2. One argument set: a new table key, flags_of, which dispatch.rs resolves at load (one resolver). estate todo and estate todo list take the flags of todo list by reference, and todo takes them too, which removes today's copy between todo and todo list. done, notdone and toggle declare <project>:<spec>; the spec half goes through todo's own parse. done's --flush and --prune have declarations of their own, because hv decision 124 gives them another meaning.
3. MCP: the two reads and update are exposed, as todo's are; done, notdone and toggle are withheld.
4. nav: View::EstateTodo (/estate/todo); one list of the estate's pages drives parse, path and nav::path_line; View::Estate.path() becomes /estate/status, so the CLI's estate URL has one builder.
5. Page: both estate answers carry path_line from nav, and the page draws the link from it. One shared live helper (poll, pause, stale banner) for both pages. DOING and TODO side by side in project cards, DONE as one chip per project, unread projects as warning rows. A mockup is in the note.
6. ic's packages: ic-1 nav (S, no dependency), ic-2 the verbs (M, after cc WP1 to WP3), ic-3 the page (M, after cc WP4).

For vc to decide or put to hv:
a. Shared whole, todo list's flags give estate todo the alias --json, which hv's 2026-08-21 spelling ruling keeps off new surface. hv's word today, "exactly the same semantics as intent todo", is newer and narrower, so ic follows it.
b. The TUI: ic recommends no explorer view in this release (the shared View needs arms, and nothing pushes it). The other way is a small explorer view, XS more.
c. No --browser or --url on estate todo: the status page links to it in one click. A direct open is a flag pair, XS.

For cc, five shape asks on the model (cc owns the meaning): done_count and watermark per project (not a done key that is a number); why and remedy for a project not read; written_by and written_at for the file's stamp; the registry's order; and before the first update, a refusal whose remedy names intent estate todo update.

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

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
