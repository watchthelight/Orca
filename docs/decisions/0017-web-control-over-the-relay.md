<!-- <wtl> project: orca | file: docs/decisions/0017-web-control-over-the-relay.md | author: watchthelight </wtl>
# 0017 - Web Control over the relay (any network)

## Context

Decision 0016 built Web Control as a server on the home network, for a phone on the same Wi-Fi. The
owner asked for it to work from any network. That means the phone reaches the host when the two are
not on the same network, which the home-network server cannot do.

This was the alternative 0016 weighed and left for a later decision, because it puts a control
surface on the internet. The owner asked for it on 2026-12-14, so this records how it is built and
what it costs.

## Decision

Web Control gains an "any network" mode that reaches the host through Orca's report service (the
Cloudflare Worker at api.orca.watchthelight.org), alongside the home-network mode, which stays.

- A Durable Object, `ControlRoom`, is one pairing channel. The host opens a room and gets a room id,
  a host key, and a phone token. The host holds a long-poll to the room; the Worker hands it each
  request the phone makes and takes back the answer. No inbound listener is opened on the host.
- The phone opens `https://api.orca.watchthelight.org/control/<room>/#t=<token>`, served by the
  Worker over HTTPS. Its requests go to the room, which forwards them to the host and returns the
  host's answer. The QR carries this URL in the "any network" mode.
- The host key and the token are each 256 bits. The host key proves the host; the token lets the
  phone use the room. The room expires when the host stops holding its long-poll, and after a period
  of no use. One room serves one host at a time.
- The host runs the same engine commands over the relay as over the home-network server. The two
  share one set of functions (state, command, search); only the way the request arrives differs.

## What the relay sees, and does not

- The relay forwards control requests and their answers: play, pause, seek, the queue, and the text
  a search types. It can read that control metadata in transit. The home-network mode keeps all of
  it on the home network; the relay does not.
- No audio ever passes through Orca, over the relay or anywhere (the standing rule). The relay
  carries control messages and track metadata, not sound.
- The relay does not hold account tokens or player internals; the host reaches the provider, as it
  does for the home-network mode.

## Security

- The control surface is now reachable from the internet while the host has the "any network" mode
  on. If the token leaks (a shared QR or link), someone off the host's network could use the room
  until the host turns Web Control off. The token is fresh each time, the room is one host at a time,
  the host can turn it off at once, and the room expires on its own.
- HTTPS end to end, so the token is not exposed in transit as it can be on the plain-HTTP
  home-network mode.
- The room id, host key, and token are random and are checked on every request. The service limits
  how fast a room may be hit, as it does its other routes.
- Putting the Worker on the internet is the owner's decision each time it is deployed (CLAUDE.md and
  the Worker's wrangler file). This change is deployed only on the owner's word.

## Consequences

- The report service gains a Durable Object and the routes under `/v1/control/`. The network
  evidence (docs/evidence/network) gains the relay path; its record is updated when this ships.
- The home-network mode stays the private default; "any network" is a choice the host makes when the
  phone is not on the same network.

## Changes in 1.8.2

- The relay's page has the same policy as the home-network page (decision 0016), with
  `img-src https: data:` for covers. The nonce is made new for every response by the Worker.
- A call the host did not take within 10 seconds is answered 504 and is now taken out of the
  room. Before, it stayed queued, and a host that asked later still carried out a command the
  phone had been told got no answer.
- A call the host had already taken when the 10 seconds ran out is still carried out. The page
  does not claim otherwise: after a lost answer it says "No response. Check the queue before
  retrying." and never turns that into "Added" by itself.
- The host answers up to four of the phone's requests at once, so a slow search does not hold a
  pause behind it, and cuts the queue it sends to what fits in 60 KiB. The page then says how
  many tracks it shows of how many.
- The room takes a host reply of up to 512 KiB (a library page), where it took 64 KiB.

These reach phones only when the Worker is deployed, which is the owner's word each time.
