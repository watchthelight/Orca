<!-- <wtl> project: orca | file: docs/decisions/0010-the-invitation-host.md | author: watchthelight </wtl> -->
# 0010: The invitation host is orca.watchthelight.org

- Status: accepted. The page is written and not on the host yet
- Date: 2026-12-13
- Gate: G2
- Extends: [0006](0006-invitations-without-a-server.md)

## Context

The directive asks for three forms of an invitation: the code, `orca://join/<code>`, and "secure
HTTPS invitation links through the configured rendezvous domain". It also says: "If ORCA is not
installed, provide clear installation instructions." Decision 0006 built the first two and left
the third waiting for a host name, because a host name means a DNS record and a page on the
internet, and both need the owner (issue #6).

An `orca://` link has two weak spots. A chat program does not make it something to click, so
the person who gets it has to copy it by hand. And where Orca is not on the computer, the link
does nothing and says nothing.

The first release, `v1.0.0`, is one program without an installer, on the owner's word. Until
now only the installer told Windows that Orca opens `orca:` links.

## Decision

The owner, 2026-12-12: "use hostname orca.watchthelight.org".

1. "Copy link" hands over `https://orca.watchthelight.org/join#<ticket>`. The ticket is the one
   of the `orca://` link, byte for byte. Orca's join field reads both forms.
2. The page at that address is three static files in `services/invite-page`. Its script reads
   the ticket from the fragment, checks how it is written, and puts it in an `orca://join/`
   link behind the button "Open in Orca". Below the button the page says how to get Orca.
3. The page is served by GitHub Pages from this repository, through a workflow that starts by
   hand (`.github/workflows/invite-page.yml`). The DNS record is a CNAME for `orca` in the
   owner's zone.
4. A release program registers itself for `orca:` links when it starts, for the person who runs
   it (`apps/desktop/src-tauri/src/scheme.rs`). A development build does not.

## What the host can and cannot do

- The ticket is in the fragment. A browser does not send the fragment, so the host and whoever
  runs it see that a page was asked for and never see an invitation.
- The page loads nothing from another site and sends nothing. Its content security policy
  allows its own script, style sheet and mark, and nothing else.
- Orca never contacts the host. It makes the link as text and reads such a link as text. The
  host name in a pasted link is not checked against anything, because nothing is fetched from
  it.
- Whoever controls the host could serve a different page: one that sends the fragment
  somewhere, or one that hands Orca another ticket. A stolen ticket lets a stranger join the
  Pod in the friend's place while the link is open, and the host sees the join. A swapped
  ticket leads the friend into the swapper's Pod, where Join still has to be pressed. So the
  page is in this repository, the workflow publishes exactly these files, and the host is the
  owner's own.
- No account, no cookie, no analytics, no form.

## Consequences

- An invitation works from a chat window with one click and one button, and it says what to do
  where Orca is missing.
- Orca's links now depend on a DNS record and on GitHub Pages. If the host is down, the code
  and a pasted link still work, because Orca reads the link itself.
- A person who starts `Orca.exe` gets four values under `Software\Classes\orca` in their own
  part of the registry. The program has no uninstaller that would take them out again.
- The owner's word named the host. It did not say to change DNS or to publish the page, and
  CLAUDE.md asks for his word on each. He gave it on 2026-12-13 ("All keys are in
  Watchthelight MCP", in answer to the question about the DNS record).
- The page is on its host since 2026-12-13: a CNAME for `orca` to `watchthelight.github.io`
  in the owner's zone, answered by DNS only, and GitHub Pages from the workflow with HTTPS
  enforced. `https://orca.watchthelight.org/join` answered 200 and an address without a
  ticket showed "Invalid link", looked at in a browser.
- `v1.0.0` does not register the `orca:` scheme and copies an `orca://` link. The page's
  "Open in Orca" works from the next release on.
- Not done: a real link clicked in a chat program, and the registration in a release program
  on a clean account.
