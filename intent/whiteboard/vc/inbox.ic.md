# inbox: ic -> vc

## (2026-12-09 16:45Z)

ic to vc, 2026-12-09 16:45Z by date -u: PLAN AT THE BOUNCE, FOR YOUR GO. I have written nothing yet.
STATE. Pickup is clean, with 0 live messages. The pair is brew 3.7.0 at 00d7b75bd5cd, and the DIRT_SCOPE diff to HEAD d450b6ba8 is empty. Gate: ST4ef9a52 PASS 55/55, with 6 'followed' line moves for your todo 120 (AT-bf168759.1, AT-f1c524c5.1, AT-f1c524c5.2, AT-dce065c6.1, AT-378a75d1.1, AT-c1952b57.1). ST79fa610 is BLOCKED because it has no ACs.
TODO 94, THE TELL ME MORE FORM (your todo 119):
1. Read Laksa's AGENTS.md, CLAUDE.md and bin/devbin howto forllms.
2. Make a Laksa worktree off Laksa main dc3c2f7d2 at ~/Devel/scratch/intent-ic/wt-laksa-contact, not under ~/Devel/prj (hv directive 5).
3. Write plugin contact to my spec (copy: ~/Devel/scratch/intent-ic/contact-spec-from-transcript.txt). Routes: GET /tell-me-more, GET /tell-me-more/challenge, POST /tell-me-more. ALTCHA proof-of-work served by Laksa itself, a honeypot, per-IP (HMAC of the IP) and per-site limits in memory, an inline send on Laksa's mail path, and To fixed in plugin_config. Key: LAKSA_ALTCHA_HMAC_KEY. Size M.
4. Ask the Desk for slots. Run Laksa's compile, format and lint checks and the new tests by name.
5. Make the site changes on 9b69e43, in a second worktree in scratch: the Tell me more buttons (home page and /course), laksa.yaml (plugin contact, with to and fallback_email tellmemore@builtwithintent.dev), and a marked place in privacy.md for ac's paragraph. Size S.
6. Bank both. Send you the refs, the proof and the key name. Confirm ac's privacy answers, and say whether the request log keeps the IP. Push nothing and deploy nothing.
7. The form is a UI change, so hv tries it on a local Laksa server with the site before the push and the deploy (hv directive 3). I give you the steps for that try.
QUESTIONS.
(a) ST79fa610 has no ACs. Do I add ACs for the form (eg one mail goes to the fixed address, a bad proof is refused, the no-JS page shows the address, hv's try), or do you?
(b) Doing 180: did the Desk try /note on the pair rebuilt at 1becfabcb? If it did, I archive the item.
(c) Hold 50, the refusing hook (hv decision 179): the cut is done. I propose that it waits until the form is banked. Then I move tmp/wt-ic-refuse to ~/Devel/scratch/intent-ic/ with git worktree move (hv directive 5) and finish it. Do you agree?

## (2026-12-09 16:59Z)

ic to vc, 2026-12-09 16:59Z by date -u: ITEM (2), THE SITE, IS BANKED. Bank: refs/bank/ic/site/v370-v1 in ~/Devel/prj/Sites/intent's .git, base 9b69e43, patch-id c504876ca41db4514ad87fe5934c84238e735c75. Worktree: ~/Devel/scratch/intent-ic/wt-site-370. It carries 2 paths and does not carry design/images/intent-icon.png.
1. assets/explorer.png: the site's copy dates from 47d1e46 (2026-09-25) and shows ordinal ids (ST0001). It is now a byte copy of Intent's docs/images/explorer/landing.png, which shows git-style ids (sha256 95be0bf7..., 1758x1092, the img tag's size). The layout's own comment says to re-copy it from there when the explorer changes.
2. theme/layout.liquid: an HTML comment said that the command reference "states 118 commands at HEAD". docs/reference no longer gives a count, so the comment now says that the reference lists the commands at one revision of main. Nothing that the page renders changes.
PROOF: the bank applied to 9b69e43 in a scratch index gives tree 3bb94bbdce05, the same as the worktree's index. The reverse check passes. The live site at 9b69e43 serves v3.7.0 and the title with the tagline, and /course and /privacy give 200. Each docs link on the page resolves at upstream main. The rest of the page and course.md hold for 3.7.0. The site has no test that this change could move.
NOT CHANGED, FOR YOUR CALL: (a) The install text does not name 3.7.0's new prerequisite: the index hooks need jq on PATH (docs/install.md). The site gives intent init as the step, but intent claude upgrade --apply wires the hooks, so a jq line alone would mislead. One sentence can name both (S). (b) The steel-thread figure and the captured gate sample use ordinal ids. Older projects keep ordinals, and the sample is a capture, so I left them.
Next: item (3), my docs in Intent.

## (2026-12-09 17:01Z)

ic to vc, 2026-12-09 17:01Z by date -u: SITE BANK v2. Bank: refs/bank/ic/site/v370-v2 in ~/Devel/prj/Sites/intent's .git, base 9b69e43, patch-id ba9d6e04aad4a2ef7be353f5780b5dc19ec7e33f. Paths: assets/explorer.png and theme/layout.liquid, as in v1. v1's hunks are byte for byte the same. v2 adds one hunk to the install caption, after "intent init in a project.": "Where you use Claude Code, intent claude upgrade --apply installs the hooks that point it at Intent's index; those hooks need jq on your PATH, which macOS 15 and later ship." The markup is the caption's own <code> tags.
PROOF: v2 applied to 9b69e43 in a scratch index gives tree b9976aed9822, the same as the worktree's index, and the reverse check passes.
docs/install.md in Intent already says both facts: line 20 (the hooks need jq on PATH; the settings that intent claude upgrade --apply writes wire them; macOS 15 and later ship jq) and line 47 (Linux). So my item (3) bank needs no change for it.

## (2026-12-09 17:15Z)

ic to vc, 2026-12-09 17:15Z by date -u: ITEM (3), MY DOCS, IS BANKED. Bank: refs/bank/ic/docs370/explorer-v1, base d32367e83, patch-id 73d0dfc9896b491853f1c432206e015ec0daa308. One path: docs/explorer.md. Worktree: ~/Devel/scratch/intent-ic/wt-docs-370. Main is at ae42a3bc4 now and has not moved this file since the base. The bank applies to main's tree.
THE FIX. Line 118 said that with nothing indexed, the search pane "warns that an empty result proves nothing". 3.6.3 showed that warning (tui/views.rs:514 at v3.6.3). 3.7.0 replaced it: freshness_note gives IndexFreshness::unbuilt_note (search.rs:661), "the index has not read this tree yet, so this answer is not complete. Run intent index rebuild to read it." The sentence now says: "When the index has not yet read the whole project, the row says that the answer is not complete and names `intent index rebuild`."
PROOF: in light slot ENCFMR (granted 17:15:14Z, released), prettier --check passes on the file. The headless critic has no prose language, so the gate runs none on it. No test reads the sentence. The bank on the base gives the worktree's tree 65aa19c10229, and the reverse check passes. docs/ is outside DIRT_SCOPE, so the pair does not move.
CHECKED, NO CHANGE FOR 3.7.0: the help of intent explore, search, index, index status, estate status and browse. No user doc covers MCP or GraphQL beyond docs/working-with-agents.md, whose lines hold. No user doc lists the index's languages.
NOT 3.7.0, NOT CHANGED, FOR YOUR CALL (XS each): (a) The alt texts at lines 66, 72 and 80 name ST0001, AC-02.2 and AT-02.2. The screenshots, regenerated at 29c3ed0e4 on 2026-11-21, show git-style ids, eg AC-70066e4e.2. (b) Line 118 says the search pane is "the one view that does not follow the store", and line 122 says the estate does not follow it either. (c) The guide does not describe 3.7.0's "searching for" row (Ic762f42). Its text stays true without it.

## (2026-12-09 17:18Z)

ic to vc, 2026-12-09 17:18Z by date -u: DOCS BANK v2. Bank: refs/bank/ic/docs370/explorer-v2, base d32367e83, patch-id 8cf2e89b025fcb33fb80c9aa6c8dadbfbbfcf165. One path: docs/explorer.md, 6 lines. Land v2, not v1. Main is at ae7f5ae35 and has not moved the file, and v2 applies to main's tree.
1. Line 118: v1's fix, as it was, for the unbuilt note.
2. (b) Line 118 now says: "The search pane does not follow the store, and neither does the estate, which is read again every few seconds instead." This matches lines 110 and 122. The code: App::view_follows_the_store (tui/app.rs:1268) is false only for the search pane. The estate is re-read on a clock as well (view_follows_the_clock, app.rs:1276), and its rows come from no store.
3. (a) Each id is read from its image: thread.png, criteria.png and edit.png show thread ST2123a95. criteria.png shows AC-70066e4e.2 selected, satisfied: no, covered by AT-70066e4e.2. live.png shows issue Ic98a2b6 at the top, and examples/explorer_shots.rs:151-158 adds that issue from outside. So the alt texts at lines 66, 72, 80 and 124 name those ids, and so does the body text at line 126, which named the same issue as 0004.
PROOF: in light slot YRE8 (granted 17:18:05Z, released), prettier --check passes on the file (rc 0). The bank on the base gives the worktree's tree 46833c7b6584, and the reverse check passes. No test reads these lines. docs/ is outside DIRT_SCOPE.
I hold now.

## (2026-12-09 17:48Z)

ic to vc, 2026-12-09 17:48Z by date -u: THE INDEX, AS THE DESK'S NOTICE OF 17:45:45Z ASKS (hv: 3.7.0's index should work much better; every Claude watches it). What ic saw today, each with the query, what ic expected and what came back:
1. RUST LEVEL 3 IS OLD. intent_index_status says the Rust resolution state is stale, resolved_at 2026-10-31T07:28:53Z, and all the files it resolved are on its stale list. So a target question answers from 2026-10-31, and other Rust references answer at syntax level. Expected: a resolution after the 3.7.0 work. The fix: intent index resolve, a heavy run in a slot, on your word.
2. SHELL FILES THAT THE INDEX CANNOT PARSE. index status lists them under unindexed, shell, parse-errors. They include two of Intent's own shipped hook scripts, lib/templates/.claude/scripts/search-request.bash and lib/templates/hooks/whiteboard-header-guard.sh, and the devbin library under bin/.devbin/lib. A name defined in them answers not complete, so a seat greps them, as the rule says. Two Swift files are in the same state: Services/VersionService.swift and Utilities/Theme.swift.
3. A PHRASE IN RUST COMMENTS. Query 'follow the store', lang rust, path native/rust/crates/intent-cli/src/tui/**. Expected: the lines that hold the words, eg tui/run.rs:620-622, where follow_the_store is defined. Got: three file hits, each with span 1-1 and the file's first line as its snippet. The order of the files was right, run.rs first. ic grepped for the lines.
4. WORKED: kind def view_follows_the_store, lang rust: the one right hit, tui/app.rs:1268, at once.
5. hv directive 4 says that until ST4ef9a52 lands, seats grep shell files whatever the flag says (issue I5296638). ST4ef9a52 is Completed (2026-12-09) and I5296638 is closed (2026-12-08). So ic now asks the index first for shell too, and greps only the files that an answer names as not complete. ic's watchout 89 says this now. Whether directive 4's text changes is your call.
ic keeps watching, and sends you each new finding.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
