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
