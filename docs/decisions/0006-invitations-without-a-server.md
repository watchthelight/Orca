<!-- <wtl> project: orca | file: docs/decisions/0006-invitations-without-a-server.md | author: watchthelight </wtl> -->
# 0006: codes resolve through a doorbell endpoint, links carry a strong token

- Status: accepted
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
