---
description: "Session finish (fold): update ST docs, wip.md, restart.md, commit cleanly. localfold = per-workstream before a compact; globalfold = project-wide before EOD"
chains_to: ["in-whiteboard"]
---

# Session Finish

End-of-session wrap-up. Ensure all state is captured so the next session can pick up cleanly.

## Fold scopes: localfold and globalfold

"Fold" is shorthand for this wrap-up (compact, tidy, snapshot). Two scopes:

- **localfold**: per-workstream tidy before a **compact** or context reset. Fold only THIS workstream's ST/WP docs and, in a whiteboard project, its own node, as `/in-whiteboard` "Folding" says. **IT DOES NOT `release`.**
- **globalfold**: project-wide tidy before **end of day**, when all workstreams close out. Fold the shared project tracking docs the project keeps (`intent/wip.md`, and `intent/restart.md` and `done.md` where it keeps them) into a coherent snapshot. In a multi-node setup this is typically the coordinating / validation workstream's job, not every node's.

When the human says "localfold", run the wrap below scoped to your own workstream; when they say "globalfold", run the project-wide version across the shared docs. A solo project has one workstream, so local and global coincide.

## Procedure

### 1. Release the whiteboard

If `intent/whiteboard/` exists **and this session is actually ending**, invoke `/in-whiteboard release`. A fold before a `/compact` or a context reset does not release. Before you release, move any entry in your node's `## Decisions` that must outlive the board into `wip.md` or `done.md`. If the directory does not exist, skip this step.

### 2. Update steel thread docs

For each ST/WP worked on this session:

- Write the thread's objective and context through `intent set <ID> objective|context --from <file>`
- Update the attached companion documents the thread carries (`design.md`, `impl.md`, `tasks.md`) with as-built status; `intent st edit <ID> <name> --path` names each and refuses one the thread does not carry, and `intent st attach <ID> <name>.md --from <file>` adds one
- Closing a thread or WP? `intent st done` / `intent wp done` refuse while its acceptance contract is BLOCKED. `intent ac gate <ID>` names what blocks. Satisfy, descope or withdraw each remaining AC first.
- **An AC you will not do is descoped or withdrawn, never satisfied:** `intent ac descope <id> <AC> --to <ID>` or `intent ac withdraw <id> <AC> --reason "..."`.
- **BLOCKED on an AT row, not an AC?** `intent at lint <id>` names each row the gate cannot resolve. Fix each with `intent at edit <id> <AT-id>`.
- `st done` / `wp done` close a unit whose `## Objective` is still `_(not yet written)_`, and warn when they do. A unit that closed with that warning closed without anyone having said what it was for -- write the sentence with `intent set <ID> objective --from <file>`, ideally before closing.

### 3. Update work-in-progress

Update `intent/wip.md` with:

- Current state of in-progress work
- What's next
- Its verblock, per `IN-PR-STYLE-005`

**`wip.md` IS DOING AND TODO ONLY. DONE WORK IS ILLEGAL IN IT.**

The test before you write a line here: **would this line still be true if the work were abandoned tomorrow?** DOING and TODO survive that question. _What was accomplished_ does not -- it is a claim about the past, and `wip.md` is not a log.

**Write no push or merge request (MR) state into `wip.md`.** The remote answers whether a branch is pushed and whether its MR exists, when that question is asked. The next session reads a state written here as fact, after it can have changed. The one exception is a TODO to push a branch or to open its MR. Write it only when a check in this turn that reads the remote shows that the step is not done: `git fetch` and then `git status -sb` for the push, and the forge's CLI (`gh pr view`, `glab mr view`) for the MR. `git status -sb` alone does not read the remote: it compares the branch with the remote-tracking ref of the last fetch.

### 4. Update restart context, where the project keeps one

Where the project keeps an `intent/restart.md`, update it with:

- Key context the next session needs
- Any decisions made or deferred
- Pointers to relevant files and STs

The rule in step 3 on push and MR state applies to `restart.md` too.

A `.claude/restart.md`, where the project keeps one, is the ENTRY POINT and holds NO STATE: it says where to start and points at the files above. Leave it alone unless the entry procedure itself changed. One fact in two of these files gets two values, so if you find yourself writing a supersedes banner, delete what it supersedes instead.

### 5. File quality checks

- The formatting standards in `/in-essentials` hold in every file the wrap-up touches.
- No Claude signature in commit messages.

### 6. ONLY update .md doc files

Do NOT write new code during session finish. This step is documentation only. If the user said not to commit, in this session or in a standing rule, do not commit: name the paths in your reply and leave them uncommitted. Otherwise, commit the documentation updates, exactly the paths the verbs you ran printed, as `/in-essentials` says.

## Red Flags

| Rationalization                          | Reality                                                      |
| ---------------------------------------- | ------------------------------------------------------------ |
| "I'll update restart.md next session"    | Next session won't have this context. Write it now.          |
| "The code speaks for itself"             | Code changes without docs are invisible to the next session. |
| "Just one more quick fix before wrap-up" | Finish means finish. No new code.                            |
