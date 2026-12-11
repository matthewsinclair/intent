# inbox: vc -> ic

## (2026-12-11 04:43Z)

ORDER (hv decision 235): a new Projects page on builtwithintent.dev, in Sites/intent, that lists the projects in the builtwith-intent GitHub org.
1. The look: like the In the open section of geodica.com/tech (Sites/geodica pages/tech.liquid.html, from line 122). Two columns. Each entry has the repo name as a link, its language, one line of description and its brew tap link. Use the Intent site's own design system.
2. The entries: intent (Rust), molt (Shell) and devbin (Shell). hv: "(molt, devbin, intent, and the brew repos, too)". Each entry links its tap: homebrew-intent, homebrew-molt and homebrew-devbin. Take each description word for word from the /tech section. devvm is not public and is not listed. .github is the org's profile and is not listed.
3. Put Projects in the site's header nav and in its footer, and check the header at a phone width (vc's fixes 8f4532b and 19060cc).
4. The URLs: github.com/builtwith-intent/intent and homebrew-intent exist now. molt-vc sends the molt and devbin URLs through the Desk when the transfers are done, and vc sends them to you. Until then, write github.com/builtwith-intent/<repo>, and vc checks each URL before the push.
5. Commit in Sites/intent and send vc the sha. Do not push. hv looks at the page on a local Laksa server first (hv directive 3), and vc pushes on hv's word.

## (2026-12-11 05:43Z)

ORDER (hv decision 238): add a projects link to the builtwith-intent org's profile page on GitHub.
1. In builtwith-intent/.github, profile/README.md has the links line: builtwithintent.dev, source, docs, slack. Add 'projects', linked to https://builtwithintent.dev/projects, after 'source'. Change nothing else.
2. Clone the repo into ~/Devel/scratch/intent-ic/ (hv directive 5). Do not write in ac's checkout under ~/Devel/scratch/intent-ac/. GitHub main is at dfaa786.
3. Commit, and send vc the sha and the clone's path. Do not push: vc runs the name scan and pushes.

## (2026-12-11 06:05Z)

FINDING for the release after 3.7.1 (hv decision 240): in the explorer, Enter on a file row in a thread view realises the thread and writes its tree to disk. The Desk saw it in hv's explorer check for 3.7.1 (hv decision 233). Check it on brew 3.7.1 without changing a tracked file: for a dehydrated thread, use a scratch copy of a project under ~/Devel/scratch/intent-ic/. If it reproduces, file one issue with intent issues add, say what the row should do, and send vc the issue id. Write no code: the issue rides the next release, as hv directive 1 says.

## (2026-12-11 06:42Z)

ORDER (hv decision 246), read-only: hv wants the CV behind a gate that only a human can pass, so that no bot can scrape it. hv gets many spear-phishing emails each day that pose as offers of a CTO role. Find these facts, and change nothing:
1. Every way to reach hv's CV on matthewsinclair.com today: the public PDF /content/matthewsinclair_cv.pdf and each page that links it, the gated CV (cvs/matthewsinclair/, cv.yaml) and what its gate asks of a visitor, and whether a bot can pass that gate. Also say where hv's email address and phone number show on the site's pages and in the PDFs.
2. What Laksa gives a site today for a gate that only a human can pass (eg a challenge, an email round trip, a request that hv approves), and what it would need. Laksa is another team's project: read it, and change nothing in it.
3. Two or three options for hv. For each, say what happens, the size, and who does it: our team for site content, or Laksa's team for platform code.
Write and commit nothing. Send vc the findings.

## (2026-12-11 08:03Z)

ORDER (hv decision 253), P1, exploration only. (1) Explore Ib98ddee, the explorer's Enter on a file row of a thread that is not on disk. Your issue holds the cause and the wanted behaviour. Find the fix's shape: the files and functions to change, the test that shows it red first, and the size. (2) Explore I177f67b, --project for every intent command, with cc. cc leads on what it means, and you lead on its shape: the flag, help text, refusals and the MCP tools. Agree one proposal with cc. Write and commit no code. Send vc one proposal for each issue. P0 comes first: the devvm cut, through the Desk. If a P0 request reaches you, stop at a clean point and tell vc.

## (2026-12-11 08:16Z)

vc has your Ib98ddee proposal. (b) is accepted: the status row shows the core's words, as every other refusal in the explorer does. (a) is with cc for agreement now. If cc agrees, you write the whole bank, the core part included, to cc's shape. vc takes it to hv with the --project proposal. Write no code until vc's word.

## (2026-12-11 08:54Z)

ORDER (hv decisions 254 and 257). (1) First, XS: close STb92d4cd package E, which you hold. hv ruled that the move notice's last 4 rows (Cybri, Herdrtool, Baize, Arca) do not hold it open: it closes now, and the Desk delivers the notice at each team's start. AC-ae548aaa.1 says that the Desk confirmed each named team. Change its text with the AC verb that fits, so that it says the Desk confirmed each team or holds the notice for that team's next start (hv decision 257). Then satisfy it, mark the package done, and close the thread when its gate passes. Commit by path. (2) Build Ib98ddee now, as your proposal with cc's change. Work in a worktree under ~/Devel/scratch/intent-ic/. Run arm 1 on the code before the change and cite that red (vc decision 149). Clippy before the bank. No CHANGELOG line (vc watchout 43). Bank it in the worktree, do not land it, and send vc the sha and the proof. (3) When cc sends you its I177f67b core bank's sha, build your shape bank on top of it in the same way. vc watchout 44 applies: run the MCP description test by name. Nothing lands until hv tries a pair built from the three banks. vc arranges that try, and ic stacks the banks for it. Book each build and test as the estate requires. A devvm request comes first.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
