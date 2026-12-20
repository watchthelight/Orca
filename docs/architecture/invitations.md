<!-- <wtl> project: orca | file: docs/architecture/invitations.md | author: watchthelight </wtl> -->
# Invitations and admission

The exact formats and rules for getting a guest into a Pod. The reasoning and the weak points are
in [decision 0006](../decisions/0006-invitations-without-a-server.md). Numbers marked "measured"
come from [spikes/link](../../spikes/link/README.md).

## Forms

| Form | Example | Strength |
| --- | --- | --- |
| Code | `K7VX4P` | 29.7 bits. Exchanged for a one-time pass. |
| Code link | `orca://join/K7VX4P` | Same as the code. |
| Invitation link | `orca://join/AQ3k...` (about 114 characters) | 128-bit secret. Uses the same host approval switch as a code. |
| HTTPS link | `https://orca.watchthelight.org/join#AQ3k...` | Same ticket. It is what "Copy link" hands over (decision 0010). The page is not on the host yet. |

The join field in Orca accepts any of the four, pasted or typed, and a bare ticket as well. The
parsers are in `crates/protocol/src/invite.rs`. They look nothing up and contact nobody.

## Code

- Alphabet: `23456789ABCDEFGHJKMNPQRSTUVWXYZ` (31 symbols, no 0, 1, I, L, O).
- Length: 6.
- Drawn from the operating system's random generator, each symbol uniform (bytes of 248 and above
  are thrown away so that no symbol is favored).
- Normalization of typed input: upper-case, then drop spaces and hyphens. If anything else remains
  outside the alphabet, the input is refused and the message says that codes never contain 0, 1,
  I, L or O.
- Shown as `K7VX4P` with wide letter spacing in the interface, as in the owner's hosting mockup.
  The copied text has no space.
- A code is never written to a log. Its debug form prints as `Code(..)`.

## Ticket

A ticket is bytes, written as base64url without padding.

| Offset | Length | Field |
| --- | --- | --- |
| 0 | 1 | Version, `1` |
| 1 | 32 | Public key of the Pod endpoint |
| 33 | 16 | Secret: an invitation secret (from a link) or a one-time pass (from the doorbell) |
| 49 | 1 | Length `n` of the relay URL, 0 to 120 |
| 50 | `n` | Relay URL in ASCII, `https` only |

The longest ticket is 170 bytes, which is 227 characters. A parser refuses:

- text longer than 256 characters, before decoding
- anything that is not base64url without padding
- a first byte of 2 to 15, with the message that the invitation was made by a newer Orca
- any other first byte except 1, as text that never was an invitation
- missing bytes, and bytes left over after the relay URL
- a relay URL that is not exactly `https://`, a host name of letters, digits, dots and hyphens
  that starts with a letter or digit, an optional `:port` from 1 to 65535, and an optional final
  slash. No user name, no path, no query, no fragment.

A ticket names the relay the host was last reachable through, as a hint. Orca only ever dials
relays from its own configured list ([transport.md](transport.md)). A relay in a ticket that is
not on that list is ignored and the host is looked up by its key instead. The transport crate
reports that to its caller. The app does not show it anywhere yet.
An invitation therefore cannot make Orca connect to a server of the inviter's choosing.

## Link grammar

```
orca://join/<code-or-ticket>
```

- Scheme `orca`, host `join`, exactly one path segment, no query, no fragment, no user info, at
  most 300 characters in total. Scheme and host are read in any letter case, and one slash after
  the segment is allowed, because browsers and mail programs add both.
- The segment holds only `A-Z a-z 0-9 - _`. A segment of exactly 6 characters must be a code.
  Anything else must parse as a ticket.
- The HTTPS form is `https://<host>/join#<ticket>`: the path is exactly `/join`, there is no
  query, and the fragment must parse as a ticket. The host name is not checked against anything,
  because nothing is fetched from it: only the ticket in the fragment is used.
- Text without a scheme is a code when it has at most 8 characters besides spaces and hyphens,
  and a ticket otherwise.
- A link never acts by itself. It brings Orca to the front on the join screen with the invitation
  filled in, and the person confirms with one click. If Orca is already in a Pod, it says so and
  changes nothing.
- A link that fails the grammar produces one visible message, and nothing else happens.

## Keys and proofs

All proofs are bound to the TLS session they are sent on through the TLS exporter, so a proof
recorded on one connection is useless on another.

```
stretched   = Argon2id(password = code, salt = "orca/1/doorbell/" + utc_day,
                       memory = 64 MiB, passes = 3, lanes = 1, output = 64 bytes)
doorbell_sk = stretched[0..32]          Ed25519 secret key of the doorbell endpoint
code_key    = stretched[32..64]

exported(label) = TLS-Exporter(label, context = "", 32 bytes)

code_proof      = BLAKE3-keyed(code_key, exported("orca/1 doorbell proof"))
admission_key   = BLAKE3-derive-key("orca/1 admission key", secret)
admission_proof = BLAKE3-keyed(admission_key, exported("orca/1 admission proof"))
match_number    = first four bytes of BLAKE3(exported("orca/1 match")) as a big-endian integer,
                  mod 10000, shown with four digits
```

`utc_day` is the number of whole days since 1970-01-01 UTC, in decimal. Stretching costs 72 to
77 ms on the development machine (measured). The parameters are constants of protocol version 1.

Proofs are compared in constant time. `secret` is the 16-byte secret of a ticket.

The match number is not a secret and is never sent. Each side computes it from its own end of the
Pod connection and shows it while the guest waits. The two numbers are equal only when both ends
are looking at the same TLS session, so a host who hears "mine says 4821" from the friend on the
phone knows that the waiting guest is that friend.

`crates/protocol/fixtures/v1/vectors.json` holds test vectors for every line of the block above
and for the ticket encoding. They are computed by `scripts/checks/protocol_vectors.py` with
Python libraries and checked against the Rust code by `crates/protocol/tests/vectors.rs`.

## Joining by code

```
guest                                   doorbell (host)               Pod endpoint (host)
  | stretch code for day-1, day, day+1     |                              |
  | dial doorbell key (first to answer)    |                              |
  |--- TLS, ALPN orca/doorbell/1 --------->|                              |
  |--- code_proof ------------------------>| check, count failures        |
  |<-- ticket with a one-time pass --------|                              |
  |--- TLS, ALPN orca/pod/1 ---------------------------------------------->|
  |--- hello { admission_proof } ----------------------------------------->| pass is code-origin
  |<-- pending { wait_ms } ------------------------------------------------| host is asked
  |    both screens show the match number                                  |
  |<-- welcome, snapshot --------------------------------------------------| host said yes
```

The diagram shows the default. With approval off the host skips `pending`
and the match number after checking the proof. Both kinds of invitation
still require a valid proof, an open Pod and a free seat.

The doorbell exchange is one bidirectional stream opened by the guest:

1. The guest sends exactly 32 bytes, the code proof, and finishes its side of the stream.
2. If the proof is right, the host answers with a ticket in the byte layout above (at most 170
   bytes) and finishes the stream. The ticket carries a fresh one-time pass and the Pod
   endpoint's key and relay.
3. If the proof is wrong, late or not 32 bytes, the host closes the connection with code 2 and
   counts a failure. It sends nothing that tells a wrong code from an expired one.

Joining by link skips the doorbell: the guest dials the Pod endpoint named in the ticket and sends
`hello` with the admission proof made from the ticket's secret.

## Admission rules at the Pod endpoint

Checked in this order for every new connection:

1. The Pod is ending: `refused { reason: "closed" }`.
2. The remote key is the admitted guest's key and its seat is still held: let it back in and send
   a fresh snapshot. No invitation is needed to reconnect, whatever `hello.admit` says.
3. `hello.admit` is `seat` and rule 2 did not apply: `refused { reason: "expired" }`. The seat
   was given up, and the guest needs a new invitation.
4. The Pod already has its guest: `refused { reason: "full" }`.
5. Another join is waiting for the host's answer: `refused { reason: "busy" }`.
6. The proof matches no open invitation, or `hello.admit` is of a kind this host does not know:
   `refused { reason: "invitation" }`, and the failure is counted.
7. The link or code pass is valid and the host turned off approval. Admit the guest.
8. Otherwise send `pending` and ask the host. Yes admits. No gives `refused { reason:
   "declined" }`. No answer within 60 s gives `refused { reason: "no_answer" }`.

The host checks a proof by computing the admission proof for each open secret on this connection
and comparing in constant time. There are at most two open secrets: one link and one pass.

On admission the host records the guest's endpoint key as the holder of the second seat, closes
the doorbell, and forgets every open invitation secret. From then on the Pod endpoint talks to
that key and to nobody else.

## Limits

| Limit | Value |
| --- | --- |
| Lifetime of a code | 10 minutes, a host setting from 2 to 30 |
| Lifetime of a one-time pass | 60 seconds, single use |
| Lifetime of an invitation link | Until used, revoked, or the Pod ends; 24 hours at most |
| Failed proofs at the doorbell before the code is burned | 3 |
| Failed admissions at the Pod endpoint before all invitations are revoked | 5 |
| New connections accepted per endpoint | 10 in any 10 seconds |
| Connections that have not been admitted yet, at once | 4 |
| Time allowed between connecting and sending the proof | 5 seconds |
| Size of the first frame from an unadmitted peer | 4 KiB |

When a limit trips, the host's interface says what happened in plain words ("Too many wrong
attempts. That code is no longer valid.") and offers a new code. Nothing is retried silently.

## What the host can do

- **New code**: the old doorbell closes at once and a new code is drawn.
- **Cancel invitation**: doorbell closed, every open secret forgotten. The Pod stays open.
- **Decline** a waiting guest.
- **Remove the guest**: the guest gets `ended { reason: "removed" }`, its key loses the seat, and
  a new invitation can be made.
- **Ask before letting anyone in** starts on for each new host. Turning it off allows
  automatic admission with either a link or a code. Listing the Pod makes its link
  available to anyone on the list. Renewing a listing never changes the choice.
  Turning approval back on affects future attempts. A pending request still needs an answer.

## When a code cannot be resolved

The guest derives the doorbell's key from the code. It tries the public relays that answered
its HTTPS check. When the check finds none, the guest falls back to the lookup service.
The invitation link skips the doorbell and gives the guest the Pod key and a preferred relay.
Ask to join uses the same ticket. Both routes require a relay the host and guest can reach
for the initial connection. Older hosts may listen only on the relay in the ticket.

## The HTTPS page

A single static file with no script from elsewhere, no analytics and no server logic:

1. Read the ticket from `location.hash`. Check its characters and length.
2. Offer "Open in Orca", which navigates to `orca://join/<ticket>`.
3. Below it, say how to get Orca if nothing happened.

Its content security policy allows only its own script and style. Because the ticket is in the
fragment, it is not part of the request and does not reach the server or its logs. The page lives
in `services/invite-page/`. The host is `orca.watchthelight.org` (decision 0010), served by
GitHub Pages through `.github/workflows/invite-page.yml`, which starts by hand. The owner has
named the host. The DNS record and the first run of the workflow wait for his word.

Orca does not contact that host. "Copy link" builds the address as text
(`apps/desktop/src/lib/invite.ts`), and the join field reads it as text.

## Who opens an `orca:` link

Windows keeps one program per link scheme. An installer writes Orca in for the account it
installs for. A release program without installer writes itself in when it starts
(`crates/app/src/scheme.rs`): four values under `Software\Classes\orca` of the
person who runs it, with the program's own path. The copy that was started last is the one
Windows opens. A development build and a copy that runs next to others write nothing.

## Status

| Item | Status |
| --- | --- |
| Code to doorbell to ticket to admitted link, one machine | Passed live: over iroh on loopback (`cargo test -p orca-transport --test iroh_loopback`), once over the public relay and lookup (`crates/transport/tests/live_relay.rs`, run by hand), and between two app windows (docs/evidence/e2e) |
| Invitation link to admitted link without a question, one machine | Passed live: the same loopback tests, and step 19 of the end-to-end runs |
| Code, ticket and link parsing; key derivation, proofs and match number | Passed simulation (`cargo test -p orca-protocol`, vectors cross-checked in Python) |
| Expiry, a newer code replacing an older one, burn after three wrong proofs, revocation after five failed admissions, the connection limits | Passed live over iroh on loopback (same test file); the rules alone Passed simulation (`crates/transport/src/invites.rs`) |
| The three candidate days | Passed simulation (`candidate_days` in `crates/protocol/src/invite.rs`). A code used across midnight UTC: Not tested |
| Relay allow-list for tickets and lookups | Passed live over iroh on loopback (`a_relay_that_is_not_on_the_list_is_ignored_and_said_so`) |
| A code or link between two networks | Not tested |
| Deep link registration and handling | Not built. A code or link is pasted into the join field |
| HTTPS link made by "Copy link" | Passed simulation (`apps/desktop/src/lib/invite.test.ts`). The address read back by the join field: Passed simulation (`cargo test -p orca-protocol`) |
| HTTPS page | Built (`services/invite-page`). Not on the host, and Not tested in a browser |
| A release program registering itself for `orca:` links | Passed simulation: the four values (`cargo test -p orca-desktop --lib scheme`). The write to the registry: Not tested |
