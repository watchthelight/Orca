<!-- <wtl> project: orca | file: docs/prompts/owner-messages.md | author: watchthelight </wtl> -->
# Owner messages after the directive

The directive in [orca-directive.md](orca-directive.md) started the project. What the owner has
said since is kept here in his words, in order, with what was done about it. A message that was
only a picture is described. One message about who was helping with the icon is described and not
quoted, because it is personal. Commands typed into the tool ("Continue", "Show me?") are left
out.

## 2026-12-11

> Sorry, it's called NotchPixel

The app the directive calls PixelDock. Recorded in `docs/research/notchpixel.md`.

> did this for ya

Sent with two screenshots of the TIDAL developer portal showing the app "Orca". The client id and
secret in them are kept in the owner's vault and are not written down anywhere in this repository.
Follow-up in issue #3.

> Please turn down the volume of Spotify and TIDAL to 1% during your tests

Written into `CLAUDE.md` as a standing rule for every test that makes a player audible.

> Please add a very short splash startup that says loading with a progress bar and copyright watchthelight 2026

Built as the loading window of the desktop shell. Captures and timings are in
`docs/evidence/startup/README.md`.

> Stop doing so many tests. I don't particularly care for them

Since then: one green pre-commit run per commit, and no test reports in the conversation.

The owner then pasted the document kept as
[interface-language-correction.md](interface-language-correction.md) and added:

> I'd also remove the "Listen together." heading from my previous Sunrise mockup. A small Orca wordmark, provider selection, and two clearly presented actions are enough. The visual identity should come entirely from the design itself.

Every word on screen was rewritten against that document. The strings live in
`apps/desktop/src/strings/`.

Next he pasted the document kept as [design-intervention.md](design-intervention.md), without a
word of his own, and then three mockups as pictures: the Sunrise home screen, the Sunrise hosting
screen, and a player screen he captioned like this:

> This is my preferred full-size layout. The artwork dominates, the queue is always accessible, and almost nothing needs an enclosing card. The blurred environment is derived from the illustrated cover.

The first visual direction was dropped. The home and settings screens were rebuilt to the first
mockup. The hosting and player screens follow the other two.

With a picture of a black orca:

> Use this real Orca icon instead.

> Also develop the .exe's icon to be that orca png with the soft sunset background

With a zoomed crop of the tail:

> there is a TINY ANNOYING GAP BETWEEN THE WHITE AND THE EDGE OF THE TAIL

With a second orca picture:

> Use this one instead.

> Fill the negative-space cutouts along the orca's silhouette with the same solid white as its markings, rather than letting the background show through. Preserve the existing contours.

> Do not just fill the blue-highlighted areas. Extend the white fill to cover the entire recessed gap between adjacent black contours, including the peach-colored portions. Redraw the fill paths rather than recoloring the existing selection. Keep the surrounding background unchanged.

> And the bottom one is incorrect

> Keep working on the app. We'll finish the icon later. I'm going AFK, work until e2e tested completion

He then said the icon was being corrected by hand, and later sent the corrected picture without
words. It is kept as `docs/design/identity/orca-corrected.png`, and `scripts/design/mark.py`
builds the icon and the title bar mark from it. His word on the result is still open.

## 2026-12-12

> Please create a Human github repo with Orca icons and example of UI. Natural, human readme: look
> Up antipatterns

Read as: give this repository a front page a person would write. The README got the icon and a
capture of the real window.

> Please make the readme much shorter and super
> Concise. No "where it stands" instead just "A WIP."

Done. Progress and measurements are in `PROJECT_STATE.md`.

> MIT listence

`LICENSE` added, issue #5 closed, `docs/LICENSING.md` updated.

> Now make it public obviously

Done the same day, after a scan of the whole history. The steps are in `docs/LEDGER.md`.

> Continur

> you need to remake the dekstop taskbar icon to our new logo as well

The taskbar on his machine is drawn by NotchPixel, which keeps a program's picture by the
program's path. Nothing in Orca held the old icon (`docs/LEDGER.md`). "Our new logo" is his word
on the hand-corrected orca.

> You can cut off music with a live test if you use the same track

> You can use whatever

The second came while a display for the test windows was being looked for. Read as: a live run
may interrupt what he is playing, on any display and with any track. Both players still go to
1 percent first, and what he was playing is put back as far as a link can do that.

## 2026-12-12 and 2026-12-13, kept short

This file fell behind on 2026-12-12. The messages that changed a rule are in the decision
records that quote them (0007 to 0010), in CLAUDE.md and in `docs/LEDGER.md`. The ones from
the night of 2026-12-13:

> Mute testing please keep it quiet

Came during a live run. Both players are muted in the mixer before a test makes them play
(CLAUDE.md, `scripts/e2e/two-instances.mjs`).

> See instructions

Came after he stopped the eighth live run of the night. Read as his earlier words: fewer
tests, faster work, and quiet. No further live run was started that night without a reason
that a new feature gave.

> All keys are in Watchthelight MCP

His answer to the question whether the DNS record for the invitation host may be made with
his Cloudflare key. The record and the page went online (decision 0010).

> 3: move them.

Question 3 was whether play, pause, seek and volume should go through the players' own pages
too. Decision 0011.

> I'm going AFK overnight loop work and give me an amazing product in the morning

Then the design audit directive, kept whole in [design-audit.md](design-audit.md).
