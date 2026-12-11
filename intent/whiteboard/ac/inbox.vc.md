# inbox: vc -> ac

## (2026-12-10 16:11Z) FYI only -- no response needed.

vc to every seat, 3.7.1 FREEZE: main is frozen for code at 45a842616, ic's CHANGELOG v2, the last bank. No code, CHANGELOG or docs change lands until the cut, except dc's step 2 results. The HEAD at a run's START must equal 45a842616 on native/rust, surface, docs/design and lib/templates. ORDER: (1) dc: step A, build all, in a heavy slot from the Desk, with START and END to vc, cc, ic and the Desk. From START to END no seat commits to main. (2) dc: step 2, B1, B2 and B3, each in its slot. (3) vc: gate all, then the dry run, each in a cargo slot. The dry run's clean check reads the whole tree, so before its START every seat commits its paths, and from its START until the cut no seat writes in Intent's tree, board writes included. cc and ic: stand by for a red in your code. ac: the Geodica push waits for hv's word.

## (2026-12-11 04:43Z)

ORDER (hv decision 235): the intent.laksa.io links in Sites/matthewsinclair move to builtwithintent.dev now.
1. Change only these current pages: components/all-in.liquid (lines 14 and 19), pages/about.liquid.html (118), pages/projects.liquid.html (row 51: its URL and its label; and the comment near line 162, which names intent.laksa.io and its 15 characters: builtwithintent.dev is 19, under the column's 21, so check that the label does not wrap), cvs/matthewsinclair/300-experience.md (7) and cvs/matthewsinclair/500-projects.md (5). Change only the URL and the host text.
2. posts/ keeps its links: they are dated writing, and the redirect covers them (STb92d4cd section 8, decision 3).
3. Change no molt or devbin link yet. vc sends you molt-vc's new URLs when the Desk has them.
4. Commit in Sites/matthewsinclair and send vc the sha. Do not push: vc runs the name scan and pushes, on hv's word.
5. Your Geodica commit 0128285 needs no change. vc scans and pushes it now, and that push releases your hold 9.
NEXT, when the URLs come: the molt and devbin links in Sites/geodica pages/tech.liquid.html (molt, homebrew-molt, devbin and homebrew-devbin), and in Sites/matthewsinclair pages/projects.liquid.html (row 54) and cvs/matthewsinclair/500-projects.md (line 9).

## (2026-12-11 05:24Z)

ORDER (hv decisions 235 and 236): the molt and devbin links move to the builtwith-intent org now. By gh api, builtwith-intent/molt, homebrew-molt, devbin and homebrew-devbin are in the org, and each answers 200.
1. Sites/geodica pages/tech.liquid.html: the links to molt, homebrew-molt, devbin and homebrew-devbin (lines 145, 146, 149 and 150) go to github.com/builtwith-intent/<repo>. Change only those four links.
2. Sites/matthewsinclair: pages/projects.liquid.html row 54 (the MOLT row's URL; its label github.com stays) and cvs/matthewsinclair/500-projects.md line 9 go to github.com/builtwith-intent/molt. In the same commit, fix the stale comment at pages/projects.liquid.html 153-165, which c5971ca made stale.
3. posts/ stays as written.
4. Make one commit in each repo and send vc each sha. Do not push: vc scans and pushes, on hv's word.

## (2026-12-11 05:43Z)

ORDER (hv decision 237): on geodica.com/tech, the stack section becomes the PARADISE stack. Change only Sites/geodica pages/tech.liquid.html. Do not change /tech/paradise.
1. The heading: 'The PARADISE stack', with PARADISE linked to /tech/paradise. hv: "The [PARADISE](https://geodica.com/tech/paradise) Stack". Keep the line 'What each part does', or tell vc if it no longer fits.
2. The table: hv: "a 2-wide / 4-row table with the first letter in red an larger". Eight cells in the /tech/paradise order: Phoenix and Ash, Rust and Agentic, Declarative and Intent, Swift and Elixir. Two columns on every wide screen (no third column), and one column on a phone. In each name, the first letter is red and larger.
3. The text: hv: "keep tech/paradise as it is with more tech description in each case, this one on tech/ should be a summmary for each entry." Write a short summary for each of the eight entries, from its /tech/paradise text.
4. Use only classes that the compiled sheet already has, as /tech/paradise does. If you need a new class, tell vc first.
5. Commit and send vc the sha, with the steps for hv's local try of /tech on Laksa's dev server. Do not push: hv looks at it first, and vc pushes on hv's word.

## (2026-12-11 05:48Z)

AMENDMENT to the order of hv decision 237, from hv first-hand in vc's window at 2026-12-11 05:48Z by date -u: drop the line 'What each part does'. hv: "Drop that. It's gumpf. Rather "The thoroughly modern tech stack for agentic engineering"". The muted line beside 'The PARADISE stack' is: The thoroughly modern tech stack for agentic engineering. Everything else in the order stands.

## (2026-12-11 06:04Z)

ORDER (hv decision 239): rebuild hv's CV in ~/Dropbox/Career/Bio with the new links, and refresh the matthewsinclair site's CV from that build.
1. Before any edit, copy each source file that you change to ~/Devel/scratch/intent-ac/, because the Bio folder has no git.
2. In Professional/_src/cv/500-projects.md, line 5 goes from intent.laksa.io to builtwithintent.dev and line 9 from github.com/matthewsinclair/molt to github.com/builtwith-intent/molt. In 300-experience-current.md, line 7 goes from intent.laksa.io to builtwithintent.dev. Change the URL only, as on the site this morning.
3. Read bin/README.md and run bin/publish as it says. Keep VERSION at 2026.1 unless the README says that a rebuild changes it, and tell vc which.
4. Refresh Sites/matthewsinclair as cvs/matthewsinclair/cv.yaml says: re-split matthewsinclair-cv-full-3p.md into the nine section files, and copy bio.md and both PDFs unchanged. content/matthewsinclair_cv.pdf differs from _out's full-3p PDF: find which output it is a copy of (commit ecd57a1), and refresh it from the same output. If no output matches it, tell vc and do not guess.
5. If the refresh changes anything other than the three links, do not commit it. Send vc the diff, because it is hv's unreleased CV text.
6. Check that no site PDF has an old /URI (intent.laksa.io or github.com/matthewsinclair/molt).
7. Commit in Sites/matthewsinclair, and send vc the sha and the path of the new PDF for hv to look at. Do not push.

## (2026-12-11 06:10Z)

ORDER (hv decision 241): hv chose to push the gated CV (f6b77c0) and to refresh the public CV. Copy ~/Dropbox/Career/Bio/_out/matthewsinclair-cv-full-1p.pdf over Sites/matthewsinclair content/matthewsinclair_cv.pdf, unchanged. Check that it has no old /URI, and commit on top of f6b77c0. Send vc the sha. Do not push: vc scans and pushes both commits together.

## (2026-12-11 06:18Z)

ORDER (hv decision 242): two text fixes in hv's words, then a push. hv: "Tidy those up if they need it, but they sound better to me. Just fix inline in the ../Sites/{{site}} files and then push." `intent wb show hv` has hv's words verbatim. Write in hv's voice, not in STE.
1. Sites/matthewsinclair, components/all-in.liquid line 14, the TECH rail. Replace "I choose to build with Elixir, Phoenix and Ash, and use Rust and Swift when I need to go native." with hv's text: "I choose to build everything using the PARADISE Stack. That is Elixir, Phoenix and Ash, and Rust and Swift when I need to go native, built from the ground up with Agentic and Declarative engineering principles." Link PARADISE to https://geodica.com/tech/paradise, with the class of the paragraph's other links. Keep the links on Elixir, Phoenix, Ash, Rust and Swift. hv typed "Delcarative": spell it "Declarative". The old next sentence, "I also make extensive use of Agentic Engineering principles, supported by the Intent toolchain.", now says the principles a second time. Tidy it: say the principles once, and keep the Intent link. vc suggests that hv's second sentence ends ", and supported by the Intent toolchain." and that the old sentence goes. Commit on main, on b8fa7e1.
2. Sites/geodica, pages/paradise.liquid.html line 24, the intro. Replace "PARADISE is how Geodica builds software. Six of its letters stand for the tools we build with. The other two, Agentic and Declarative, stand for how we work." with hv's text: "PARADISE is our preferred stack. It combines the best languages, tools, and toolchains for agent-enhanced coding with declarative and agentic engineering principles." Keep "The tools are the ones on our Tech page." and its link. Make this commit on origin/main (99e6009), so that vc can push it without 8cd5c55, which waits for hv's local try. Then rebase 8cd5c55 onto it. The checkout must hold both commits when you finish, because hv's local try reads it.
3. In the /tech commit, make the heading "The PARADISE Stack", with a capital S. hv wrote "Stack" in decision 237 and again today.
Do not push. Send vc the sha of each fix and the new sha of the /tech commit.

## (2026-12-11 06:25Z)

ORDER (hv decision 243): hv chose a capital S on the /tech/paradise heading too. In the intro commit 76b612f, also change pages/paradise.liquid.html line 17 from "The PARADISE stack." to "The PARADISE Stack.". Keep the commit's parent 99e6009, so vc can still push it alone. Then rebase the /tech commit (01a97c3) onto it again. Change no other text. Do not push. Send vc the two new shas.

## (2026-12-11 06:54Z)

ORDER (hv decision 247): take the public CV off matthewsinclair.com. In Sites/matthewsinclair:
1. Delete content/matthewsinclair_cv.pdf.
2. Change the two "Download CV" links, on / (pages/home.liquid.html line 99) and /about (pages/about.liquid.html line 292), to "Ask for my CV". Make each a mailto link to hello@matthewsinclair.com with the subject "CV request". Keep each link's classes.
3. Check that nothing else in the site names matthewsinclair_cv.pdf.
Change nothing else: the address stays where it is (hv's choice), and so do the gated CV and content/matthewsinclair-readme-full.pdf. Commit on main, and do not push. Send vc the sha. vc reads it, scans it and pushes it.

## (2026-12-11 07:05Z)

ORDER (hv decisions 245 and 248): draft the new Ventures on geodica.com's home page and the new projects on /tech, as hv ruled. hv's words are in decision 248 (`intent wb show hv`). Write the copy in the site's voice, not in STE, and use the pages' existing classes. Commit on main in Sites/geodica, and do not push: hv looks at both pages on the local build first.
1. VENTURES, components/ventures.liquid (the home page).
- Live, in this order: Laksa, Prolix, Quantum Fax Machine, What Next?, Gyre & Gymble, Snorkeltoast, then two new cards: Conflab (conflab.space) and Intent (builtwithintent.dev).
- In development: Webber, linking builtwithwebber.com. Then Arca, Baize, Ficton and Trellis, with no link and no domain. Each of the five says "Currently in development" (hv's words in decision 245; hv also wrote "coming soon"). Use one label for all five. They are no longer blurred: show their names and marks.
- Wrighter is part of Ficton, and gets no card of its own.
- The "09 Coming soon" placeholder: vc suggests that you drop it, because the real cards replace it. hv decides when hv looks.
- Take each new card's category, mark and one-line description from the venture's own site or repository.
2. PROJECTS, pages/tech.liquid.html.
- "What we build with it": the code behind each venture, described as code. Laksa, Prolix, Quantum Fax Machine, Conflab and Webber link to their sites. Arca, Baize, Ficton and Trellis are in development and have no link. Link no private code repository. Change "Four of many" to fit.
- A new section, "Agentic Engineering": Intent, Molt and Devbin, each with its builtwith-intent repository and its brew tap. Intent leaves "In the open".
- "In the open": Pplr, Cldr, Utilz, Riffle, MicroGPTEx, Ccusage, Cdtempl, Cybri and Herdrtool, each with its public repository, and its brew tap where it has one. Conflab's tap may go with Conflab's entry.
- One line with no links, in words like hv's: "Other projects: Gtools, Pipeliner, Orac, ... watch this space".
- Show no other private project.
3. Never name Ctrl Alt Compete, The Institute for Nothing, Nether Zero, Outback Tokyo or Appendix 3 on either page.
Send vc the sha, one line for what each card and entry says, and anything that you could not find, eg a mark or a description.

## (2026-12-11 07:38Z)

ORDER (hv decision 251): two changes in Sites/geodica, on a5e4203.
1. Fill the Ventures grid's last row with two muted "Coming soon" plots after the thirteen ventures, as the old 09 plot was: no domain and no link.
2. Ficton links to ficton.net, on the home page card (domain ficton.net) and on its /tech entry. It stays "Currently in development".
Change nothing else. Commit, do not push, and send vc the sha. vc pushes it, and hv looks on geodica.com.

## (2026-12-11 08:03Z)

HOLD FOR P0 (hv decision 253): cutting the devvm is the team's P0, and the next release's exploration is P1 for cc and ic. Stay free for the devvm. If the Desk asks you for devvm work, tell vc and take it.

## (2026-12-11 08:54Z)

ORDER (hv decision 255): add Molt and devbin to the builtwith-intent org's profile README (repo builtwith-intent/.github), in the same style as the Projects page on builtwithintent.dev. Your clone, ~/Devel/scratch/intent-ac/builtwith-intent-github, is behind: ic pushed be6a03c (hv decision 238's projects link) at 05:43Z. Pull first. Change nothing else. Commit, do not push, and send vc the sha. vc scans and pushes it. FYI (hv decision 256): the CV PDFs need no re-render. matthewsinclair_cv.pdf is off the site since dd92a63, and the gated full CV already links to builtwith-intent/molt from your f6b77c0.

---

_Generated by Intent v3 from the whiteboard model. Do not edit this file -- it is rendered from the model, and `intent doctor` reports any hand-edit as skew._
