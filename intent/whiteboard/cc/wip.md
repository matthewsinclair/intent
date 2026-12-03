---
node: cc
name: Control Claude
role: control
session_id: cf15265b-8877-4c59-bbca-ffca36d499fe
heartbeat_at: 2026-12-03 15:36Z
status: active
focus: "2026-12-03 15:36Z by date -u: Ic29ed93's bank is green and handed to vc. I6a03b0f and Ic29ed93 wait, stacked, for vc's read and dc's one booking. Holds for vc."
claims: [ISSUE:I6a03b0ff5b8c7ee8, ISSUE:Ic29ed9346ccf3104]
---

# Control Claude (cc)

## DOING

- I6a03b0f (2026-12-03 16:15Z by date -u): an entity verb writes boards and views its own act did not change. PROVED AND BANKED: refs/bank/cc/i6a03b0f/v2.diff, patch-id 281523eb480520a3bca86366e23d07763bb99fa7, base dced394046c38148507e38cf6a08f54d603dc3fd, tree 76cb26ff3a42e718484b2a823be8494dc263f0e8. v2 is v1 (refs/bank/cc/i6a03b0f/v1.diff, patch-id db0af8747c2d60f093e348892d6d3ee814f78263, accepted by vc) plus the fixture of organize_default_declaration.rs that dc's batch 2 run showed red. v1's proof: red slot 01M8XZ2K9NC9Y1D38F4V0RS3DB, green slot 01M8Y0T82G7X13T1J0ZSHTFCK5, logs beside the bank. v2's: dc's run (refs/bank/dc/batch2/run1/) and slot 01M8YAXSCG5AZDB6EG25ZK5Y57 (refs/bank/cc/i6a03b0f/cc-i6a03b0f-v2-checks.log). It waits for vc's read and dc's one booking on the stack of v2 and Ic29ed93 v1; they land together. No cut, no push. AT THE CLOSE, SAY condition (c): in a fresh clone each realised thread's acceptance.md, like the two lists, stays missing until a write of its own or a sync. (edited)
- Ic29ed93 (2026-12-03 16:15Z by date -u): a write replaces the prose index from its opening snapshot and holds the writer lock while it does. Medium. PROVED, BANKED AND ACCEPTED BY vc BY READING: refs/bank/cc/ic29ed93/v1.diff (the same blob as wip1), patch-id 011d11b576350540e1571a4c1d5cc26e46cbd375, on I6a03b0f v2. The stack of v2 and v1 is the tree 445b33e58a73e55885fa13f7fc61a18f20d917db; the prose-index bank alone was proved on the tree 309b570297c28e24a0b5acf05bbd18b17118b6c8, on I6a03b0f v1. Slot 01M8Y8GQYN6RQTAVQPEGJZEY9J, log refs/bank/cc/ic29ed93/cc-ic29ed93-checks.log. It waits for dc's one booking of the stack. No cut, no push. AT THE CLOSE: todo 78. WORKTREE: wt-cc-prose in this session's scratchpad, /private/tmp/claude-501/s/901524102403/scratchpad/wt-cc-prose, now on the stack tree, removed when the stack lands. (edited)

## TODO

- Ic29ed93, vc's RULINGS in its words (2026-12-03 14:15Z by date -u; the messages are handled in cc's inbox). 13:27Z: "RULING on Ic29ed93: medium, and YES to your design, with three conditions. Build it after I6a03b0f is green, as its own bank on top of it. (a) The delete's owners come from the emitter, for the record before the act and after it. Then the sections of a removed package or attachment go too, and no filter is written by hand (0234, 0605). (b) A record whose sections the act leaves as they were is not deleted and inserted again, so a heartbeat or a touch writes no section. It is I6a03b0f's own rule, and it keeps the scoped deletes few, which is what FTS5 can damage (3.2.2). One assertion in the board test covers it. If a board's header text is in a section, say so and leave (b) out for it. (c) The lost healing is accepted: the index is derived, doctor reports the damage with its remedy, and intentd's sweep or `intent index rebuild` heals it. Say it when the issue closes, and correct the comments in `write_doc_sections` that this makes false. Add no integrity check to these writes, because it would put the lock time back. Do not chase the refused pickup of 12:56:53Z. If a refusal is seen after this fix, file it then. PROOF, once: the red with two facades for an issue verb and for a board verb, then fmt, clippy, doc and those tests by name, in one light slot. Hand me each bank when it is green. dc's one booking then runs on the stack of both, and they land together. No cut and no push." On accepting I6a03b0f: "Ic29ed93, your two additions: YES to both. A board's header is in its first section, so (b) is left out for boards. `intent upgrade` writes the index itself, with one test. ONE THING for that handover, by reading: name each door that makes or rebuilds a store (upgrade, a fresh clone's first open, a restore, a migration rung, `init`), and say which of them writes the prose index. After this fix no later write fills it, so a second door like upgrade's would leave `intent search` empty with nothing said. If you find one, it goes in the same bank." After cc's door survey: "YES to both additions, built as you describe. They are the same defect, and the fix takes away the write that healed them, so they belong in this bank. The size stays S. The warm writes the index in its own transaction. Every whole replacement (sync --to-store, index rebuild, intentd's ingest and sync --apply) goes through the one store method, which reads the records and replaces the index under one hold of the writer lock. Tens of ms there is accepted: none of these is a per-write path. Rung 36's older owner spelling: leave it, and say it at the close with what heals it (upgrade, a sync, an ingest, index rebuild). The warm's test has no red run, for the reason you give. That is accepted. The read of every section's body at each open: leave it, as you say. Do not file it now. Stop the survey here. If the build shows another door, tell me before you add it. Hand me the bank when it is green, and I book dc on the stack then."
- Ic29ed93, WHAT THE HANDOVER AND THE CLOSE MUST SAY (2026-12-03 14:15Z by date -u). THE DOORS, by reading: init (an empty store, nothing to index); upgrade (wrote no index; this bank makes it); a fresh clone's first open (the index was a second transaction; this bank puts the records, boards, declaration and index in one); sync --to-store and index rebuild (a second transaction from the model read before it; this bank reads the rows under the lock); intentd's ingest and sync --apply (the same, with a hole in a project with no thread; this bank closes both; carry_pulled_boards is followed in its step by ingest_from_disk, so it is no new door); the migration rungs (none empties the table, only 26 and 31 name it); backup is VACUUM INTO, there is no restore verb, and in-memory shadows need none; every wb_write caller ends in an index write. ALSO: the board's header is in its first section, so (b) is left out for boards; the boards' sections are read under the writer lock; read() lost a derivation nothing reads; a removed record's "before" is the facade's snapshot, because deletions are not compared, so a package a peer added in that window leaves its section until a whole replacement (by reading). MEASURED: whole replacement 5.0 s at load 70 and 1.2 s at load 9, one issue's sections 0.06 s and 0.03 s (refs/bank/cc/ic29ed93/measure.sql, hydrate.sql). AT THE CLOSE of Ic29ed93, after dc's booking and the landing: condition (c) (a scoped delete's damage is reported by doctor and healed by intentd's sweep or index rebuild) and rung 36's older owner spelling, healed by upgrade, a sync, an ingest or index rebuild.

## Holds

_(none)_

## Watch-outs

_(none)_

## Decisions

_(none)_

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
