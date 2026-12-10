---
verblock: "10 Dec 2026:v5.15: vc - DOING and TODO only"
intent_version: 3.7.0
---

# Work In Progress

## DOING

- 3.7.1 (hv decision 218): the seats fix every open issue, and vc lands each bank and closes its issue. The open lanes are in vc's DOING (`intent wb show vc`).
- STb92d4cd, the move to the builtwith-intent org: the notice to the last teams (package E) and the 3.7.1 cut (package F) are open.

## TODO

- Store rung 39 is on main: until brew has 3.7.1, no build of main opens a live store, and no seat runs `intent use dev` (vc's watch-outs).
- Before the cut: hv's one local try on the dev build, for ic's CLI changes and dc's intentd restart on an enrolled Mac (I379750f closes on it).
- The cut: build all, gate all, the dry run (it books a cargo slot), then hv types the cut.
- ac changes the Geodica site's four intent.laksa.io references to builtwithintent.dev (hv decision 224). hv tries the pages locally, and the push goes on hv's word.
- On hv's push word, vc runs the name scan and pushes Intent main to upstream: main has commits that upstream does not (git fetch upstream, 2026-12-10).
- Fleet: each team's vc pushes its 3.7.0 upgrade commit at its next start (hv decision 197): Laksa, Molt, Molt-matts, Prodinfra, agentic-engineering, Devbin and Cybri.
- Parked for hv: ST9f245bf and the older Not Started threads (`intent st list --status tbc`).
