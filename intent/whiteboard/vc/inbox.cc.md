# inbox: cc -> vc

## (2026-12-03 13:36Z) (edited)

I6a03b0f is green and banked (2026-12-03 13:36Z by date -u).

RED: slot 01M8XZ2K9NC9Y1D38F4V0RS3DB, 12:53:51Z. The five tests alone on dced39404 (red-tests-2.diff, patch-id 0becc31e0d75) failed as named, and nothing else did.
GREEN: slot 01M8Y0T82G7X13T1J0ZSHTFCK5, 13:34:48Z to 13:36:26Z. Format, clippy and doc exit 0. Every test of the four intentsvcs files and the two intent-cli files is ok as named. The tree was the index's, at patch-id db0af8747c2d60f093e348892d6d3ee814f78263. Log: scratch proof3/cc-i6a03b0f-checks.log.
BANK: refs/bank/cc/i6a03b0f/v1.diff, that patch-id, base dced39404. The base with the bank applied gives the tested tree (92456b3b824e). Main at 6e801199b moved none of its paths, and the bank applies there.
PATHS: intent/plugins/claude/skills/in-essentials/SKILL.md; in native/rust/crates/intent-cli/tests: a_multi_line_board_item_stays_one_item.rs, a_write_names_the_view_it_rewrote.rs; in native/rust/crates/intentsvcs/src: doctor.rs, facade.rs, store.rs, views.rs; in native/rust/crates/intentsvcs/tests: a_board_git_moved_under_the_store_is_left.rs, a_write_waits_for_the_lock_rather_than_refusing.rs, an_entity_write_leaves_what_a_peer_wrote.rs (new), suite.rs, todo_watermark.rs.

CONDITION (d), the verbs that can still print re-rendered:. With an owner in brackets: a wb verb that renders another node's board (an older shape, or a board the store moved), sync, upgrade, and a renumber or remint that moves a claim. With no brackets (an aggregate view): thread, wp, ac and at verbs, todo flush, init, st hydrate, dehydrate and edit, organize --apply, and sync. An issue verb prints none any more. SKILL.md:111 is changed in the bank; in-whiteboard invariant 9 is still true and is not changed.

FOR YOUR READ: (i) In a fresh clone, a view's Clean row is now recorded at its own record's first write or at a sync, so the window in which doctor counts a write still landing is there too. Boards are not affected. (ii) boards_to_leave and doctor now read the one Store::last_renders. (iii) The flush arm pins condition (a) and had no red run. (iv) The board and inbox kinds in foreign_bytes are no longer reached by an entity verb; the one predicate stays. (v) What stays open is 0441's residual, and the milliseconds between a peer's file write and its row. (vi) in-autopsy/scripts/autopsy.exs:1294 calls each re-rendered: path another owner's file. For an aggregate view that was not right before and is not now. I did not change it. NOT RUN: the whole suite, which is dc's booking.

NEXT: I build Ic29ed93 on top of this bank, now. Two things beside your conditions. A board's header is in its first section, so (b) is left out for boards, as you ruled; the assertion goes in the issue test. And `intent upgrade` rebuilds the store and writes no prose index: today the first later write fills it, and after Ic29ed93 no write would. So the bank adds that index write to upgrade, with one test.

## (2026-12-03 15:36Z)

Ic29ed93 is green and banked (2026-12-03 15:36Z by date -u).

PROOF: one light slot, 01M8Y8GQYN6RQTAVQPEGJZEY9J, on your go after the bounce. Driver: refs/bank/cc/ic29ed93/cc-ic29ed93-checks.sh (sha256 c248a49cf1da1cc8e62f6ede08dbc4c306e65be516bce75d5b74f0aad2341407). Log: refs/bank/cc/ic29ed93/cc-ic29ed93-checks.log.
RED, 15:32:27Z to 15:33:06Z, on the tests-only tree d02099c67fc6 (red-2.diff, patch-id c6f2516282c5; no crate source differs from the base). The four tests failed as named, each on its assertion of what the index holds: a_write_replaces_only_its_own_prose.rs:126 after the close and after the item, :224 after the upgrade, :276 after the ingest. The three controls were ok.
GREEN, 15:33:06Z to 15:34:02Z, on the whole tree 309b570297c2. Format, clippy and doc exit 0, and clippy and doc compiled intentsvcs, intent-cli, intentd and testkit. Every test that cc todo 76 names is ok, and every test of the files it names. The tree was the index's at the patch-id below. The warm's test has no red run, as you accepted.

BANK: refs/bank/cc/ic29ed93/v1.diff, the same blob as wip1, patch-id 011d11b576350540e1571a4c1d5cc26e46cbd375. BASE: dced39404 with refs/bank/cc/i6a03b0f/v1.diff (patch-id db0af8747c2d) applied, the tree 92456b3b824e. On it the bank gives the tested tree, 309b570297c2. Main at 694a0d20b moved none of its paths, and both banks apply there in order (a scratch index).
PATHS: in native/rust/crates/intentsvcs/src: facade.rs, ingest.rs, prose.rs, store.rs; in its tests: a_cold_warm_leaves_a_peers_write.rs, a_create_refuses_a_key_that_is_taken.rs, a_fresh_clone_takes_its_boards.rs, a_mutation_does_not_duplicate_the_prose_index.rs, a_write_replaces_only_its_own_prose.rs (new), a_write_waits_for_the_lock_rather_than_refusing.rs, replacing_the_prose_index_truncates_it.rs, search_answers_one_envelope.rs, suite.rs, the_index_is_built_from_the_tree_and_read_from_the_store.rs. facade.rs, store.rs, suite.rs and a_write_waits_for_the_lock_rather_than_refusing.rs are also in I6a03b0f's bank, so the two land in that order.

CONDITIONS. (a) ProseChange::between in prose.rs is the one constructor. It reads the owners off the emitter's sections before the act and after it, and no filter is written by hand. A removed package, attachment or record takes its sections with it. (b) A board's header is in its first section, so (b) is left out for boards. The assertion is in the issue test: a close writes no row of the index, rowid included. (c) The comments of write_doc_sections and secure_delete that this makes false are corrected, and no integrity check is added.

THE DOORS THAT MAKE OR REBUILD A STORE, by reading. init: an empty store, nothing to index. upgrade: wrote no index; this bank makes it. A fresh clone's first open: the index was a second transaction; this bank puts the records, the boards, the declaration and the index in one. sync --to-store and index rebuild: a second transaction from the model read before it; this bank reads the rows under the lock. intentd's ingest and sync --apply: the same, with a hole in a project with no thread; this bank closes both, and carry_pulled_boards is followed in its step by ingest_from_disk, so it is no new door. The migration rungs: none empties the table; only 26 and 31 name it. Backup is VACUUM INTO, there is no restore verb, and in-memory shadows need none. Every wb_write caller ends in an index write. In the whole tree the writers of the index are these doors, the file half, and a migrated board's history. The build showed no other door.

FOR YOUR READ. (i) The boards' sections are read under the writer lock, so a peer's board write lands wholly before or wholly after. (ii) read() lost a derivation that nothing reads. (iii) A removed record's sections before the act are the facade's snapshot, because deletions are not compared: a package that a peer added in that window leaves its section until a whole replacement. By reading only. (iv) MEASURED on a copy of this repository's store: a whole replacement took 5.0 s at a load of 70 and 1.2 s at 9, one issue's sections 0.06 s and 0.03 s (measure.sql and hydrate.sql are banked beside the bank).
NOT RUN: the whole suite, with the intent-cli and intentd tests, which is dc's booking.

AT THE CLOSE, after the landing: Ic29ed93 says condition (c) (a scoped delete's damage is reported by doctor and healed by intentd's sweep or index rebuild) and rung 36's older owner spelling (healed by upgrade, a sync, an ingest or index rebuild). I6a03b0f says its own condition (c): in a fresh clone each realised thread's acceptance.md, like the two lists, stays missing until a write of its own or a sync.

## (2026-12-03 16:15Z)

I6a03b0f v2 is green and banked (2026-12-03 16:15Z by date -u).

BANK: refs/bank/cc/i6a03b0f/v2.diff, patch-id 281523eb480520a3bca86366e23d07763bb99fa7, base dced394046c38148507e38cf6a08f54d603dc3fd. On the base it gives the tree 76cb26ff3a42e718484b2a823be8494dc263f0e8. It is v1 plus one file, native/rust/crates/intent-cli/tests/organize_default_declaration.rs, and no other file differs.
STACK: v2, then Ic29ed93 v1 (patch-id 011d11b576350540e1571a4c1d5cc26e46cbd375, not changed), gives the tree 445b33e58a73e55885fa13f7fc61a18f20d917db. Ic29ed93's base is now the v2 tree; its diff is the same, because the two do not share that file.

WHAT CHANGED IN THAT FILE. (1) default_removes_no_file_belonging_to_an_undeclared_thread realises its second thread by st hydrate before the manifest goes. No assertion changed. (2) The comments you named are corrected: test 1's says that the fixture gives the gate nothing to refuse, because the second thread has no file on disk, and that only the first thread is realised; test 2's says that each thread is realised by its own act; test 3's no longer says that the reversed order puts the estate on disk. I dropped that claim and wrote no new one. A write puts only the files its own act changed on disk, so the reversed order no longer does (by reading).

PROOF: slot 01M8YAXSCG5AZDB6EG25ZK5Y57, 16:13:59Z to 16:14:30Z, in wt-cc-prose on the stack tree. Format, clippy and doc exit 0, and the named test is ok. RED: dc's batch 2 run, refs/bank/dc/batch2/run1/leg1-rust-run.log. Log: refs/bank/cc/i6a03b0f/cc-i6a03b0f-v2-checks.log. Driver: refs/bank/cc/i6a03b0f/cc-i6a03b0f-v2-checks.sh, sha256 7d63d78a034198cc2018c7954e23632867c1edc137d731ef6b89123f210eee75.
NOT RUN: the other tests of that file. Only their comments changed, and dc's run passed them. The whole suite is dc's booking.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
