<!-- <wtl> project: orca | file: docs/decisions/0016-web-control-from-a-phone.md | author: watchthelight </wtl>
# 0016 - Web Control from a phone

## Context

People in a Pod want to control playback from their phone: play, pause, skip, seek, see the queue,
jump to a track. The desktop app already exposes every control through one entry (`pod_command`
with `orca_engine::Command`) and the Pod state through `pod_view`. The phone needs a way to reach
those, opened by scanning a QR code.

Two ways for the phone to reach the host were weighed.

- A local server on the host, bound to the home network, that the phone on the same Wi-Fi opens
  directly. No internet, no relay.
- A relay through the report Worker, so the phone reaches the host from anywhere. This puts control
  traffic on the internet through a service we run, adds an internet-reachable surface, and makes
  the host hold an outbound control channel open. It is a larger change and a bigger security
  question.

## Decision

Web Control is a local server on the host, on the home network only, for this release.

- The host turns Web Control on for the Pod. It is off by default. While it is on, and only then, the
  app listens on the host's local network address on an ephemeral port. Turning it off, closing the
  Pod, or quitting stops the listener.
- Turning it on makes a QR code. The QR encodes `http://<lan-ip>:<port>/#t=<token>`, where the token
  is 256 bits of randomness made fresh each time Web Control is turned on. The token is in the URL
  fragment, so it is not sent to the server in the request line and does not land in a log or a
  referrer. The phone keeps it and sends it back as a header on each request.
- The server serves one page (embedded in the app) and a small API: read the Pod state, and send one
  of a fixed list of commands. Every request must carry the current token or it is refused. The
  command list is a whitelist of the player and queue controls (play, pause, next, previous, seek,
  repeat, shuffle, clear, jump, remove); it never serves files, runs no other command, and reads no
  account or player internals.
- Only the host runs the server. The phone is the host's remote; it can do what the host can do in
  the Pod, nothing more.

## Why local, not relay

A Pod is usually people in one room. Same-Wi-Fi control fits that, keeps every byte off the internet,
needs no service of ours in the path, and adds no internet-reachable surface. The repository rule is
to stop and ask before deploying anything reachable from the internet; a relay would cross that line,
so it is left for a later decision if people ask for control from outside the home network.

## Consequences and limits (stated plainly)

- The phone and the host must be on the same network. Control from outside it is not in this release.
- The page is served over plain HTTP, not HTTPS. On a home network this is the normal trade for not
  shipping a certificate a phone will trust. A hostile device on the same network could read the
  token in flight. The token is short-lived (new each time Web Control is turned on) and the listener
  is bound to the local network address, not to every interface, to narrow this. A later release can
  move to a relay or a trusted certificate if this is not enough.
- Windows may show a firewall prompt the first time the listener binds. This is expected; the app
  says so.
- Web Control is a control surface. The server refuses any request without the token, accepts only
  the whitelisted commands, serves only the one embedded page, and is up only while the host has it
  on. Published-interfaces discipline (decision 0002) still holds: the phone drives the same engine
  commands the desktop does, nothing new reaches a provider.
- The network evidence (docs/evidence/network) gains a new local listener; its record is updated when
  this ships.

## The page's policy, since 1.8.2

A review of 1.8.0 found that a track title with a quotation mark in it cut a button's name
short. The cause was wider than the name: the page put titles into markup it wrote as text, and
its policy let any inline script and handler run, so a crafted title could have carried one.

- The page builds its rows with DOM calls. A title is text and an attribute value, never markup.
- The page has one script, and it runs by a nonce that is made new for every response
  (`script-src 'nonce-...'`, `page_policy` in `apps/desktop/src-tauri/src/webcontrol.rs`).
  A script or a handler that reached the page any other way does not run. There are no handler
  attributes in the page; a test holds that.
- Data answers carry `default-src 'none'; frame-ancestors 'none'`.
- On Same Wi-Fi the page asks for no covers. The policy has no `img-src`, and the privacy
  policy says of this mode that nothing goes over the internet. Covers there would be a change
  to that sentence, which is the owner's to make.

Checked in a headless browser under the policy as sent (`scripts/probes/webcontrol-page.js`): a
handler written into markup did not run, a hostile title was shown as text, and nothing of the
page's own was refused. Passed simulation.

## Guests, since 1.8.3

Until 1.8.2 only the host saw the phone button. On the owner's word of 2026-12-14 ("Let guests
control the pod from their phone too, routed through the host ... Keep it opt-in and consistent
with the existing host flow") a guest can turn Web Control on too.

- The guest's own copy of Orca serves the page, on the guest's network or through the relay,
  exactly as a host's copy does. Nothing new listens on the host's computer, and the host's
  server is not opened to anybody else.
- The phone is the remote of whoever turned it on. Its commands go where that person's own
  presses go: a guest's go to the host as the guest's requests, and the host decides. The
  phone can do what that guest may do in the Pod, nothing more, and it reaches the Pod only
  through the guest's Orca.
- The state the page reads says what this side may do (`may.queue`, `may.playback`: all of it
  for a host, what the host's two locks leave for a guest). A locked control is dimmed, a press
  on it sends nothing and says which lock it is, and a refusal by the host reads "The host
  didn't allow that."
- Off until turned on, per person and per Pod. It stops when that person leaves the Pod.
- The library the phone shows is the library of the player on that guest's computer.

The shell needed no new command for this: `Pods::command` was already the same call for a host
and a guest. What was host-only was the button.

docs/legal/privacy.md said of Web Control "when you, as host, turn it on". On the owner's word
of 2026-12-14 ("Correct the three lines") it reads "as host or guest" since 1.8.3.

## The open panel, since 2.0

On the owner's word of 2026-12-14 the panel shows, once Web Control runs, only the code, the
address beside it for a phone that cannot scan, and Stop. The lines that explained the code,
named the way of connecting and warned that anyone who scans it can control the Pod are gone:
the code explains itself. What each way sends is still said before it starts, under the two
buttons, so the consent comes before anything is sent. The address stays, with no words
round it, because it is the one way in for a phone without a camera or a QR reader; a screen
reader hears it as "Address for the phone's browser".
