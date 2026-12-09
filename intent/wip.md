---
verblock: "09 Dec 2026:v5.06: vc - DOING and TODO only"
intent_version: 3.7.0
---

# Work In Progress

## DOING

- hv decision 196: finish 3.7.0 now, then hold. dc runs the fleet update, cc checks the records, ic checks the site, and ac updates the buyer deck.
- ST79fa610, the sales work: the Tell me more form waits for hv's answer (after the hold, or now). The buyer deck waits for hv to call it final.

## TODO

- Next release (one cut, hv directive 1): issue I379750f, ic hold 50 (the refusing index hook, hv decision 179), dc todos 112 (Plan A) and 113 (the estate host name), the trope catalog's density unit and upstream, ic's CLI owner decisions.
- If the form goes ahead: hv sets the Fly secret `LAKSA_ALTCHA_HMAC_KEY` before its deploy.
- Parked for hv: STb92d4cd (the repo moves to the builtwith-intent org, hv decisions 151 and 164), ST9f245bf and the older Not Started threads (`intent st list --status tbc`).
