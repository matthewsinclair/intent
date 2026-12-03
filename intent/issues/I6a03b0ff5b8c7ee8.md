---
issue: I6a03b0f
title: An entity verb writes every board and view from the snapshot it opened with, so it can put an older file over a peer's newer one and warns of an edit nobody made
status: CLOSED
severity: medium
created: 2026-12-03
closed: 2026-12-03
reporter: Matthew Sinclair
---

## What is broken

An entity verb changes a thread, a work package or an issue, eg `intent issues close`. After its store transaction it renders every board, every index view and every realised record's views from the snapshot that its facade opened with. It then writes each render that differs from disk. So it writes files that its own act did not change.

When another process writes after that open, and its files land before the verb writes its own, two things go wrong:

- **An older render goes over a newer file.** Each file that the verb renders whole is open to this: a board's `board.json`, its `wip.md` and its inbox views, another record's views, and `intent/steel_threads.md` and `intent/todo.md`.
- **The verb warns of an edit that nobody made**: `overwrote bytes that were not the store's render`. It gives this warning for a view. It gives no warning for a `board.json`.

The same door has a second form, which needs no second writer. When git moves a board's files under the store (a pull, a checkout or a reset with no hook), a board write leaves that board and names it (0614, 0635), or refuses to write it (0554). An entity verb does neither. It writes the store's older `board.json` over the newer file, and it records that file as the store's own. A later board write then sees nothing to refuse.

## What it costs

- The store stays right, and the disk does not. Until the next board write or sync, the files hold an older board, and a commit records it.
- It crosses subjects. One seat's issue close can put another seat's older board on disk, and that seat's next commit takes it. Several seats write in the same seconds in a whiteboard project.
- The false warning makes a seat look for a lost edit.
- The window is as old as the verb's snapshot. On the command line it is one command. In the explorer it is as long as an edit is open, because nothing catches up under an open edit (0520). For a write through intentd it is the time since that project's last ingest pass.

## Where it was seen

In this estate on 2026-12-03, with 3.6.1 (brew, 3676cce9ba02). The stamps are event stamps, and the mint times are read from the event ids.

- dc's `wb.archive` is stamped 11:49:15.148Z. ic's pickup heartbeat is stamped 11:49:15.202Z.
- cc's `issues.close` of I3301c05 is minted at 11:49:16.137Z and stamped 11:49:16.501Z. It warned of dc's and ic's `wip.md`, and it re-rendered dc's and ic's `board.json` and `wip.md`.
- cc's `issues.close` of Ib2cecb7 is minted at 11:49:22.367Z and stamped 11:49:23.355Z. It warned of dc's `wip.md`.

Nobody had edited those files. At 11:49:52Z each file held the store's render, and doctor exited 0. The record cannot tell which of the two faults each warning was.

## The cause, by reading dced39404

- `Facade::land_envelopes` commits its transaction, and then calls `projection(&next, ...)`. `next` is the opening snapshot with this verb's change in it.
- `projection` narrows the thread files and the issue files to the changed records. It puts every board's files and every rendered view in the write set.
- `land_envelopes` takes no board lock, does not read the boards again, and does not ask `leave_boards`. `land_board_write` does all three (0662, 0614, 0635).
- `foreign_bytes` judges the disk against a render of the opening snapshot, so a peer's newer view reads as a hand edit. It holds no `board.json` to compare with, so it is silent there.

Issue 0441 named a residual, with no issue unless it was ever observed: two command-line writers that cross their file writes on one subject. This is wider than that residual, because the two writers need not share a subject.

## The fix, size S, proposed

An entity verb writes only the files that its own act changed:

- the changed records' canon files, as today;
- every view that a changed record owns;
- each index view whose render this act changed;
- the act's event files.

It writes no board, no declaration and no other record's view. It takes no lock, so 0441's ruling 3 stands: no lock is held across the render and the file commit.

What stays open is 0441's own residual: two writers that both change one file.

## In the same issue, size XS

`Store::forget_file_entries` opens a write transaction when it has nothing to forget. Each board write calls it twice with nothing, so it takes the writer lock twice for nothing. When the lock is not free in time, the verb warns that its board's views did not land, although they did. The fix: an empty removal opens no transaction.

## The tests that go red on the code as it is

In `intentsvcs/tests`, with two facades on one store:

1. An issue close, on a facade that opened before a peer's board item, message and thread hold, changes only the issue's files and warns of nothing.
2. The same for a thread verb, on another thread than the peer's.
3. An entity verb leaves a board whose file moved under the store, its index row does not move, and a board write is still refused.
4. An empty removal succeeds while another connection holds the writer lock.

## Where it came from

cc found it on 2026-12-03 in two closes of the batch's clean-up. ic's report of a locked store in the same minute led to the second part.

Resolution: Fixed by bb82e2f28402 (bank refs/bank/cc/i6a03b0f/v2.diff, patch-id 281523eb4805). A thread, package or issue verb writes only the files that its own act changed, and it writes no board and no declaration. The index views it changes come from the store after the commit. An empty removal opens no transaction. Proved in cc's slots 01M8Y0T82G7X13T1J0ZSHTFCK5 and 01M8YAXSCG5AZDB6EG25ZK5Y57 and in dc's batch 2 re-run, slot 01M8YB4YRVTMB3G48AWDZNKT3D. CONDITION (c): in a fresh clone each realised thread's acceptance.md, like the two lists, stays missing until a write of its own or a sync. What stays open is 0441's residual, two writers that both change one file, and the milliseconds between a peer's file write and its row.

---

_Generated by Intent v3 from the issue canon. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
