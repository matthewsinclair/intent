ic's Phase 0 design note for Estate Todo (STae4f787), 2026-12-01 08:37Z by date -u, to vc and cc. It designs to hv decision 124 and to cc's note of 08:31Z. It is not attached to the thread. No code until hv approves.

What ic builds: the intent estate todo verbs and their help, the /estate/todo page with its live update, and the link in the path line. cc builds the model, update, the commands that done prints, intentd's answer from estate/todo.json, and the Desk's duty.

1. THE VERBS

The estate family gets the verbs of intent todo, under estate todo:

- estate todo, and estate todo list (the default): print the estate's view, read live from every registered project, as text (the default) or JSON. They write nothing.
- estate todo update: write the view to $XDG_STATE_HOME/intent/estate/todo.json. Only the Desk runs it (cc's controller check). It prints "ok: <path> regenerated".
- estate todo done <project>:<spec>: writes nothing. It checks the spec in that project and prints the command to run there, eg:
  ok: STae4f787 is Intent's to close, in its own project; this verb writes nothing
  next: `cd /Users/matts/Devel/prj/Intent && intent todo done STae4f787`
  With --flush or --prune it prints one next: line for each project whose DONE count is not zero.
- estate todo notdone and estate todo toggle: refused, as intent todo refuses them. The remedy names the reopen command and the project's root.

ONE ARGUMENT SET, NOT A COPY. The table gets one new key, flags_of. A row with flags_of: "<path>" takes that row's flags whole and declares none of its own.

- dispatch.rs resolves the key when it loads the table. At load it refuses, as a build defect, a row that names an absent row, a row that also declares flags, and a chain (the named row has flags_of too). There is one resolver.
- The key goes in key_classes.entry.declaration, because code reads it.
- gen_dispatch_table.sh renders the reference as written ("Flags: as `todo list`"). It does not resolve the key a second time.
- Three rows use it. estate todo and estate todo list take the flags of todo list (--json, and --format terminal|md|json). todo takes them too, which removes the copy that todo and todo list carry today.
- The positionals stay on each row. estate todo has the subcommand slot (default list), as todo has. done, notdone and toggle take <project>:<spec>, a new type: a project from the registry, a colon, and a thread or work package id. The CLI splits it at the last colon. projects::resolve reads the project half (cc). todo's own parse (thread_spec, then target_of) reads the spec half. There is no second parser.
- done's --flush and --prune keep the spellings of todo done, with declarations of their own, because hv decision 124 gives them another meaning: they print a command and write nothing. Their help says so.
- notdone and toggle share todo's refusal. One function builds the text for both families, with the project's root when there is one.

ONE COLLISION, FOR vc. Shared whole, the flags give estate todo the alias --json. hv's spelling ruling of 2026-08-21 keeps --json off new surface, so estate status has --format only. hv's word today, "exactly the same semantics as intent todo", is newer and narrower, so ic follows it. vc can put this to hv.

HELP AND THE GUIDE. Each row has its own help, and the two reads have a when_to_use for the agent guide. The estate family's help adds the projects: "Every Claude session on this host, and the DOING and TODO work of every Intent project on it". intent llm guide and surface/dispatch-table.md are generated from the table, so they follow it.

THE MCP TOOL LIST. estate todo and estate todo list are exposed as reads (intent_estate_todo and intent_estate_todo_list), as todo and todo list are. They answer cc's model whole, the same JSON that --format json prints. estate todo update is exposed, as todo update is (idempotent), because the Desk keeps the view current and an agent wears the Desk. Its answer names the path it wrote. Its written list, the files an agent commits, stays empty, because git never carries that file. done, notdone and toggle are withheld: the answer of done is a command for another project's shell, and that project's seats keep the close (hv decision 124). mcp.rs gets an arm for each exposed path, in its served list. The probe exclusion list gets estate todo update, because it writes when it runs bare.

2. THE PATH CONTRACT (intentsvcs::nav)

- View::EstateTodo, with the path /estate/todo. Its segment is the estate's second item, ESTATE_TODO_ITEM = "todo".
- nav holds the estate's pages in one list: status, then todo. That list drives parse, path and the path line. A third page is one more entry.
- View::Estate.path() becomes /estate/status, the address hv named for the page. /estate still parses to the estate. Today the CLI builds the page's URL by hand from two constants (estate_url in render.rs). It then takes View::Estate.path(), so the URL has one builder. The nav test that pins /estate changes, for this reason.
- nav::path_line(view) gives, for an estate page, its own item and the page that its last segment links to: the next page in the list, and the first page after the last. With two pages, status links to todo, and todo links to status. nav holds which page the segment names and where it links. The rendering stays in each face, as nav.rs says of a breadcrumb.
- The TUI. View is shared, so the explorer must give the new view an arm. ic recommends no explorer view in this release: nothing in the TUI pushes it, and its arms say so. The other way is a small explorer view and /estate todo in the omnibox, XS more. vc decides.

3. THE PAGE (/estate/todo)

THE WIRE (the shape is ic's, the meaning is cc's):

- intentd answers the form of /estate/todo unbound, as it answers /estate/status: {"result": "estate_todo", "todo": <estate/todo.json whole>, "taken_at": <the time intentd read it>, "path_line": {...}}.
- Both estate answers carry path_line, eg {"item": "status", "next": {"item": "todo", "path": "/estate/todo"}}. nav::path_line builds it, in the daemon's estate branch. Op::EstateStatus is not a page, so it answers without path_line.
- The page draws the last segment from path_line: its item, linked to next.path. The page learns no address grammar and holds no href written by hand.

ONE PAGE SHELL, ONE LIVE UPDATE. shell.html stays the one page (D56). Both pages share the estate frame: the path line, pause, collapse all, the stale banner and the foot. The live update that /estate/status uses today becomes one helper: the timer at ESTATE_EVERY, the pause flag, the last answer, and the stale banner when a later read fails. Each page gives the helper its result tag and its render function, so both pages pause, resume and go stale the same way. The result tag decides which body shows, as landed() decides today.

THE LAYOUT. Read only, and "visually pleasing":

- The type, palette and panels of /estate/status: monospace, cards with the rule border, caps captions, the accent for links, and light and dark from the same tokens.
- A summary band: the count of projects, doing, to do and done, and the stamp, eg "written by devbin-vc, 4m old". The age is taken_at less written_at, on the host's one clock (hv, 2026-10-24).
- DOING and TODO side by side on a wide window, and one above the other on a narrow one. Each project is a card. The card is a <details>, so it folds, with the project's name in its caption and its root on hover.
- Each item shows the model's glyph in a small pill, coloured by status: WIP amber, not started muted, done green, cancelled muted and struck through, triage in the accent, hold red. The status word is the pill's title, and a screen reader reads it. A thread's packages are nested under it. A thread with packages gets a thin bar for its done packages of all its packages, drawn as the plan-usage bars are.
- DONE is one strip of chips, one chip for each project, with its count (hv decision 124). A chip's title names the project's DONE cutoff and says that intent todo in that project lists the items.
- A project that could not be read is a warning row with its reason and its remedy, as the status page shows a file it could not read.
- A filter box (project, id, title), as the sessions table has.
- The path line's last segment is bold, in the accent, with a swap mark after it. Its title says where it goes, eg "Open the estate's status page".

THE MOCKUP. _todo_ is the link to /estate/status.

```
intentd / estate / *todo*                                  [pause] [collapse all]
+------------------------------------------------------------------------------+
| 9 projects   3 doing   14 to do   61 done      written by devbin-vc, 4m old  |
+------------------------------------------------------------------------------+
[ filter: project, id, title           ]

DOING  3                                TODO  14
+- Intent -----------------------+      +- Intent ---------------------------+
| [-] STae4f787  Estate Todo     |      | [ ] ST7fb2f12  organize --help ... |
|     ######------  2 of 5 done  |      | [ ] ST3024059  AGENTS.md line ...  |
|     [x] c2e4  front-end design |      +------------------------------------+
|     [x] 5e6f  back-end design  |      +- Laksa ----------------------------+
|     [-] 1a2b  the page         |      | [!] ST0123     Payments            |
|     [ ] 3c4d  the verbs        |      | [?] ST0131     New intake          |
|     [ ] 7a8b  the duty         |      +------------------------------------+
+--------------------------------+
+- Molt -------------------------+
| [-] ST0042     Sleeve rebuild  |
+--------------------------------+

DONE   Intent 18   Laksa 9   Molt 25   Cybri 4   Devbin 5   Conflab 0
       (each project's count since its cutoff; intent todo there lists them)

NOT READ  Acme  /Users/.../acme  the store needs a migration
          remedy: run `intent upgrade` in that project

Read again every 5s while this page is open. The Desk writes this view
with `intent estate todo update`.
```

4. WHAT ic ASKS OF cc's MODEL (cc owns the meaning)

a. Name the DONE count done_count, and carry the project's DONE cutoff as watermark, the word that todo --json uses. A done key that is a list in todo --json and a number here would mislead a script.
b. Name the reason of a project that was not read why, the word the estate's payloads use (estate-status@1 has unreadable rows {path, why}), beside remedy.
c. Name the file's stamp written_by and written_at.
d. Keep the registry's order. The page shows the answer's order.
e. Before the Desk's first update, intentd answers with a refusal whose remedy names intent estate todo update. The page shows it as it shows any refusal.

5. WORK PACKAGES (ic)

- ic-1, the estate's pages in nav: View::EstateTodo, the one list of pages, path_line, View::Estate.path(), estate_url, the TUI's arms and nav's tests. S. It needs nothing from cc.
- ic-2, the verbs: flags_of with its load checks, the register and the generator; the six rows with help and when_to_use; todo's flags by reference; the MCP arms and the probe list; the render arm; the shared refusal; tests for list, update refused off the Desk, the commands that done prints, notdone and toggle refused, and the MCP tool list. M. It needs cc's WP1, WP2 and WP3.
- ic-3, the page: the wire variant, and path_line on both estate answers; the shared live helper; the path line; the todo body and its styles; a daemon test that /estate/todo is answered unbound with path_line; a screenshot of the page for hv. M. It needs cc's WP4.

ic's total is S + M + M. ic-1 can start when hv approves. ic-2 and ic-3 follow cc's packages.

6. NOT IN THIS DESIGN

- No --browser or --url on estate todo. todo has neither, and the status page links to the todo page in one click. If hv wants the todo page opened directly, that is a flag pair on estate todo list (XS).
- No change to Intent.app. It opens /estate/status, and the path line reaches the todo page.
