<!-- <wtl> project: orca | file: docs/decisions/0006-invitations-without-a-server.md | author: watchthelight </wtl> -->
# 0006: codes resolve through a doorbell endpoint, links carry a strong token

- Status: accepted, amended on 2026-12-13 by "Short links" below
- Date: 2026-12-11
- Gate: G1
- Issue: #12

## Context

The directive wants three ways into a Pod: a six-character code such as `K7VX4P`, an app link
`orca://join/K7VX4P`, and an HTTPS link on a rendezvous domain. It adds: "The production invitation
link should contain a sufficiently high-entropy invitation token" and "Short codes are convenience
identifiers, not substitutes for strong authentication." It also forbids deploying public
infrastructure or changing DNS without approval, and no approval exists yet (issue #6).

A code has to turn into the host's network address somehow. The usual answer is a small server
that stores "code, address" pairs. Orca has no server.

A six-character code from 31 symbols has 887,503,681 values, 29.7 bits. That is enough to make a
lucky guess unlikely, and nowhere near enough to be a key.

## Decision

### Three forms, two strengths

| Form | Example | What it proves |
| --- | --- | --- |
| Code | `K7VX4P` | That the holder was probably told the code. The host is asked before the guest gets in. |
| Code link | `orca://join/K7VX4P` | Same as the code. |
| Invitation link | `orca://join/<ticket>` | The ticket holds a 128-bit secret. Holding it is strong proof, and the guest gets in without a prompt unless the host has asked to confirm everyone. |

The HTTPS form is the invitation link behind a static page:
`https://<invite host>/join#<ticket>`. The ticket sits after the `#`, which browsers do not send
to the server, so the page's host never sees it. The page hands the ticket to the installed app
or explains how to get Orca. It is built so that only the host name has to be configured, and it
is not deployed until the owner approves a host name.

### The alphabet

`23456789ABCDEFGHJKMNPQRSTUVWXYZ`: digits and capitals without 0, 1, I, L and O. Input is
upper-cased, spaces and hyphens are dropped, and anything outside the alphabet is refused with a
message that names the five characters a code never contains.

### How a code finds the host

1. The host stretches the code with Argon2id (64 MiB, 3 passes, salt made of a fixed label and the
   UTC day number) into 64 bytes.
2. The first 32 bytes become the secret key of a second endpoint, the doorbell. It is up only
   while the invitation is open. The last 32 bytes are the proof key.
3. The guest stretches the typed code the same way, for yesterday, today and tomorrow in case one
   of the two clocks is off, and dials the doorbell's public key. The lookup service turns the key
   into a relay address, as it does for every endpoint.
4. The guest speaks first: a keyed hash, under the proof key, of a value both ends export from
   this TLS session. The doorbell checks it and answers with a one-time pass for the Pod endpoint.
5. The guest dials the Pod endpoint with the pass. The host's interface asks: let this person in?

The Pod endpoint keeps its own random key. The code-derived key only ever answers the door.

Measured in the spike: stretching 72 to 77 ms, doorbell reachable 306 and 374 ms after it came up,
code to ticket in about half a second.

### Limits

- A code lives for 10 minutes or until its guest is in, whichever comes first. The host can end it
  at any moment and draw a new one. An invitation link lives until the Pod has its guest, the host
  revokes it, or the Pod ends.
- Three failed proofs at the doorbell burn the code. The Pod endpoint refuses after five failed
  admissions and accepts new connections at a bounded rate.
- A Pod has two seats. Once the guest is in, the doorbell is gone and the Pod endpoint accepts only
  the admitted guest's own key (for reconnecting).

## Why this is acceptable, and where it is weak

- Nobody can reach the doorbell without deriving its key from the code, except those who saw the
  key in transit: the relay it sits on and the lookup service. They cannot pass the proof, which
  needs the other half of the stretched output.
- Whoever sees the doorbell's public key can try codes offline until one produces that key. Each
  try costs one Argon2id run: about 75 ms and 64 MiB on a desktop core (measured). Half the code
  space is 444 million tries, which is about one year of one core, or about 55,000 cores to do it
  inside the ten minutes a code lives. The day number in the salt means a table built for one day
  is useless the next.
- If that happens anyway, the attacker holds a code, which gets a request in front of the host and
  nothing more. The host still has to click yes for a stranger.
- Whoever knows a code can also answer the door in the host's place. The doorbell's key comes
  from the code alone, so a second holder of the code can publish that key too and hand a guest
  who rings a ticket to a Pod of their own. The guest would sit in the wrong Pod, with the right
  code. The match number shows it when the two compare it over the channel they are talking on,
  because the real host sees no request at all. A link does not have this weakness: it carries
  the Pod endpoint's own key. Noticed on 2026-12-12 while the threat model was written. It is
  reasoned from the design and was not tried.
- A server that hands out addresses could rate-limit guesses outright. That would be stronger, and
  it stays available as a later change behind the same interface, should the owner want to host
  one.

## Consequences

- Joining by code depends on the public lookup service being reachable. Joining by link does not:
  the ticket names the relay.
- Custom link schemes are not clickable in most chat apps. Until the HTTPS page exists, a link is
  pasted into Orca's join field, which accepts every form.
- Guests who join by code wait for the host's click. The waiting screen shows a four-digit match
  number that both screens derive from the TLS session, for hosts who want to check that the
  request is from the person they are talking to.

## Short links (amendment, 2026-12-13)

A link that carries its ticket is about 150 characters, which reads as a mess in a chat. The
owner asked for short ones (2026-12-13: "I'd like the invite links to be a lot shorter"), chose
keeping the invitation on Orca's report service over a tighter offline format, asked for
"even shorter than 60 chars", and approved this design: "Yes, build the short invite links
into 1.3.0 the way you described".

**What changes.** "Copy link" hands over `https://orca.watchthelight.org/j#<token>`, 45
characters. The token is 12 letters and digits drawn from the operating system's random
generator, about 71 bits. From it Orca derives, with BLAKE3:

- a lookup id (`orca/1 short link id`), 64 hexadecimal digits;
- a cipher key and a separate authentication key (`orca/1 short link cipher`, `... mac`).

The ticket is sealed under those keys (BLAKE3's keyed output as the cipher, BLAKE3 keyed over
nonce and ciphertext as the tag) and left with the report service at
`PUT /v1/links/<lookup id>`. A guest who joins with the link takes it back with
`POST /v1/links/<lookup id>/take`, which hands it over once and deletes it in the same
statement, and opens it with the token. The service deletes anything not taken a day after it
was made. Code: `crates/protocol/src/invite.rs` (`ShortToken`), `apps/desktop/src-tauri/src/
short_link.rs`, `services/reports/src/index.js`.

**What the service learns.** A lookup id it cannot turn back into the token, the sealed bytes it
cannot open, when they were left and when they were taken, and the network addresses of the
two requests, which serve as the key of a rate limit and are not stored. It does not see the
token, the ticket, the Pod's key or its secret: the part of the link after `#` never leaves the
two people's computers and browsers. Finding the token from a stored id means trying about
2^71 BLAKE3 hashes, within the link's one day.

**What stays as it was.** The principle of this record holds for the paths that need no server:
the six-letter code still finds the host through the doorbell, and long links
(`https://orca.watchthelight.org/join#<ticket>` and `orca://join/<ticket>`) are still read.
When the service cannot be reached, "Copy link" hands over the long link instead. A short link
is the one form that needs the service: when it is down, the link cannot be opened, and the
code is the way in.

**Costs.** A short link works once. A guest whose join fails after taking it needs a new link
or the code. Orca 1.2 and older read a short link as no invitation at all.

## Host approval update (2026-12-20)

The [Pod admission change](../../TODO.md#pod-admission) replaces the
earlier approval rules. Each host starts with approval on. The host can
turn it off for new joins by code or link, including a listed Pod's link.
See [invitations](../architecture/invitations.md).
