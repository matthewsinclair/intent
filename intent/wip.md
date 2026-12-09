---
verblock: "09 Dec 2026:v5.10: vc - DOING and TODO only"
intent_version: 3.7.0
---

# Work In Progress

## DOING

- The team holds on hv's word (hv decision 196), and the estate folds at 19:00Z (hv decision 206). Each seat waits for vc's go.
- vc keeps the 3.7.1 index list (vc todo 121, hv decision 201), and runs `intent index resolve --lang rust` in its queued heavy slot if the slot comes before the fold (vc hold 16, hv decision 203).

## TODO

- Tomorrow, first: if the fold came before the resolve ran, vc asks for a heavy lane again and runs `intent index resolve --lang rust` (vc hold 16).
- Tomorrow, second: on hv's push word, vc runs the name scan and pushes Intent main's record commits since e685a36e7.
- Tomorrow, third: vc drafts the 3.7.1 plan for hv's review: the index list (vc todo 121) by seat, then every other open issue.
- The site's Tell me more buttons become mailto: links, with no form (hv decision 205). hv tries them on a local Laksa server, then the site push, on hv's word with Resync Config, carries Laksa ac's link script and Sites/intent 9b69e43.
- Fleet: each team's vc pushes its 3.7.0 upgrade commit at its next start (hv decision 197): Laksa, Molt, Molt-matts, Prodinfra, agentic-engineering, Devbin and Cybri.
- Next release, 3.7.1 (one cut, hv directive 1): the 3.7.1 index list (vc todo 121), every other open issue (`intent outstanding`), ic hold 50 (the refusing index hook, hv decision 179), dc todo 112 (Plan A), the trope catalog's density unit and upstream, ic's CLI owner decisions.
- Parked for hv: STb92d4cd (the repo moves to the builtwith-intent org, hv decisions 151 and 164), ST9f245bf and the older Not Started threads (`intent st list --status tbc`).
