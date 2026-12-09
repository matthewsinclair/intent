---
description: "Multi-session coordination through `intent wb`: per-node boards and single-writer inboxes in the store, claim threads, work packages and issues, broadcast, heartbeat, release"
chains_to: []
---

# Whiteboard -- Multi-Session Coordination

Coordinates several Claude Code sessions, and the human, on one Intent project. Each participant is a **node** with its own board. **`intent wb` is the only door**: the files under `intent/whiteboard/<node>/` are rendered views of the store.

**This file carries what a verb cannot**: when a verb is the wrong thing to run, and what must be true first.

## Nodes

A node is a participant; its 2-letter moniker is the routing key and its directory's name. The roster is per-project: `intent wb status` shows who is registered, and **who the participants are is a human's declaration**, so an agent never registers a roster unasked.

### The hv (hypervisor) node

The human is a node, conventionally `hv`, never named in protocol language. It adjudicates scope, sequences work, owns releases, and receives escalations.

- **No session loop**: its `session_id` is conventionally `none`, and its heartbeat is advisory: a stale `hv` heartbeat marks nothing reclaimable, because the human is always authoritative.
- **Standing directives**: `intent wb add directive "<text>" --node hv`. They render on `hv`'s board alone, every node honours them, and no other node can write one.
- **On a board that declares a team, hv is reached through the mediator** (TERMS.md, "The mediator"; `intent wb profile terms` prints it). The tool refuses every other route, and its remedy names the mediator. An escalation is done when the mediator has it, not when the write returns.
- **On a board that declares no team, hv's inbox is the durable escalation surface**, required whenever a node cannot reach the human live (reachability belongs to a run, not a project). **A write surface with no named reader is a queue, not a channel**: there the README MUST name who reads `hv/inbox.*` and surfaces it to the human; if nobody is named, fix that first.

## The verbs

The help for `intent wb` lists every verb, and each verb's own help lists its flags.

## The files

`intent/whiteboard/<node>/` holds the node's `board.json`, its canon, and the views rendered from it: `wip.md` (a header block, then DOING, TODO, Holds, Watch-outs and Decisions, and on `hv`'s board its standing directives) and one `inbox.<sender>.md` per other registered node. **These files are generated views: never edit them.** A hand edit is skew that `intent doctor` reports and the next render drops. An inbox holds what one sender sent, rendered from the sender's `board.json` alone, so the sender is its one writer; `clear` marks messages handled in the recipient's own `board.json` and changes no inbox file.

### `## Holds` -- the condition is the required field, not the item

**A hold carries the condition that releases it, and the condition is the content.** _Holding 0162 until the shared daemon is free_ is a hold; _holding 0162_ is an item that left DOING and entered nothing, indistinguishable later from work quietly dropped. Name what must become true (checkable by you at every pickup), not who you wait on. A hold whose condition cannot be written down belongs in TODO with a reason, or off the board. Check every hold at pickup; move released ones back to TODO.

### The header block is NOT YAML

A board not yet migrated has a hand-authored `key: value` header. A quote inside a value is literal and **never escaped**: the header guard refuses `\"`.

### An inbox entry's heading

`## (YYYY-MM-DD HH:MMZ) [Re: <prior-anchor>] [FYI only -- no response needed.] [(edited)]`: the minute stamp is the anchor a reply threads against with `--re`. `Re:` marks a reply; `FYI only` marks no reply expected, and its absence means one is. Every `announce` is FYI.

## Every timestamp is READ FROM A CLOCK, never written from memory

**Every stamp `intent wb` writes is read by the service at the write**; no verb takes one. What you write by hand (a date in a message, a commit, a report, a hand-authored board) goes in only when this read is in front of you in this turn, verbatim:

```
date -u +'%Y-%m-%d %H:%MZ'
```

**A timestamp not read off a clock is fabricated, not approximate**: a node has no clock, a fake stamp is indistinguishable from a real one, and one destroys the board's only cross-node ordering.

- **Trailing `Z` is mandatory, and appending it is an assertion.** Read an unmarked stamp as local, its ordering unreliable. `git log`, `ls -la` and `stat` print local time; `git log --date=format:` ignores `TZ` (`--date=format-local:` with `TZ=UTC` honours it). Otherwise `date -u` or `date -u -r <epoch>`, or say nothing.
- **A stamp copied from the last one you read is fabricated too**: re-run `date -u` for each.
- **Never rewrite a peer's stamp** (flag it); **never repair your own fake with a better-looking one** (annotate it unverifiable).
- **The pre-commit whiteboard guards** refuse a future stamp, a missing `Z`, and an inbox going backwards, on what the commit adds, and print the right value rather than fix it. A green is not proof: a fake with a `Z`, in the past and increasing, passes.

## Node-identity discovery

A node session is started with `intent claude start <node>`, which binds it to its workstream, and `intent estate status` shows every Claude session on the machine, node or not. The tool cannot work out `--node <moniker>`: use the moniker the invocation carries; else infer it (the session's name, the working directory, the user's framing, which board names this session); else ask before writing. **A write under the wrong moniker is a write on somebody else's board**: the single-writer rule is enforced against the moniker passed. Later sessions of the node inherit it.

## Each verb, and the judgement it cannot carry

- **`pickup`** cannot read your inboxes FOR you: surface what came in to the user. An entry nobody mentions is an entry nobody handles.
- **`ask`** returns when the message is stored, not when a reader has acted on it. **Durable things go in the inbox; things that must be ACTED ON get said twice**: in the inbox and again on a live channel.
- **`announce`** is one FYI to every other node, for a 1-to-all signal (a shared layer you are about to touch, a protocol change). A thing that needs an answer is an `ask`.
- **`claim` / `unclaim`** take a thread as `ST0000` or `ST3f9a2c1d4e5f6a7b`, a work package as `ST0000/01` or `ST3f9a2c1d4e5f6a7b/c2e41a0b`, or an issue as `ISSUE:0000` or `ISSUE:I3f9a2c1d4e5f6a7b`, a git-style id copied whole from the `created:` line that made it. **Check who holds it first** (`intent wb status --json`); if an active peer does, surface the overlap to the mediator, or to `hv` on a board with no team, rather than claiming alongside.
- **`clear <sender>`** marks that sender's live messages handled. **Clear an entry only if it was answered, actioned, or re-stated live on your board. Reading is not handling.** A cleared-but-unactioned entry makes the board affirmatively WRONG, and no guard can catch it: actioned-ness is judgement. Re-count live messages right before clearing, or a message that landed after your read is swept too.
- **`archive <kind> <id>`** retires your own item (ids are numbered per kind); the answer says what moved. Whether the item IS finished with is your judgement (see Folding).
- **`release`** is for session end only: never for a localfold, a compact or a context reset.

### Folding

`/in-finish` defines localfold and globalfold. On a board, a localfold archives what is finished with, clears what you have handled, and archives what you sent that its recipients have handled (`wb archive message --handled`). **It does NOT `release`.**

- **An unexecuted ruling is live state, not history.** A fold archives the NARRATIVE of a ruling, never the ruling while it is unexecuted. Execution is the test, not the date; verify it against the ARTEFACT, not the board that records it.
- **A hold is not archived while its condition stands unmet**; a released one goes back to TODO (`wb archive hold <id>`, then `wb add todo`).
- **A fold never archives a directive**; it leaves `hv`'s board when `hv` says it is spent.
- **A landed unit's worktree is removed by its author** at its next fold. Run every check from outside the worktree: nothing in it is unstaged, untracked or stashed, and its base is an ancestor of main. Then run `git worktree remove <path>`, never with `--force`: a refusal is a finding.

## Node roles

Per project. `intent wb brief <moniker>` prints a seat's role and remit, and TERMS.md (`intent wb profile terms`) defines the mediator.

## Protocol invariants

1. **One writer per file**: a board's `board.json` and `wip.md` are its node's, and `<recipient>/inbox.<sender>.md` is its sender's; only the recipient clears, by marking in its own `board.json`. Enforced against the moniker you pass, not who you are.
2. **Live channel, not snapshot**: `<node>/wip.md` is live; `intent/wip.md` is the snapshot.
3. **Claims by ST ID**, never glob paths.
4. **Broadcast via `announce`**, never a shared file; announce before touching a shared platform layer.
5. **A long-stale heartbeat marks a claim reclaimable only with `hv`'s explicit acknowledgement**; never `hv`'s own.
6. **`/compact` does NOT end a session**: status stays `active`; the next `pickup` touches the heartbeat.
7. **You archive your own items only**; old `.history/YYYYMMDD/` trees are append-only, never reloaded.
8. **The human is `hv`**, never named.
9. **You commit what your verbs printed, as `/in-essentials` says**: on a board that is your own `board.json` and `wip.md`, every `<peer>/inbox.<you>.md`, and your own event files. The one exception is the re-render a new board shape forces on every board at once, which is one mechanical commit by the coordinating node or `hv`, outside this rule. `wb register` and `wb migrate` are roster acts: each prints everything it rendered on `wrote:` lines, and whoever runs it commits all of it.
10. **Commits are serialised by git, not by messages**: each seat commits its own paths with `git commit --only <paths>`, and git's index lock orders them.
