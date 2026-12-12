<!-- <wtl> project: orca | file: spikes/link/README.md | author: watchthelight </wtl> -->
# Spike: peer link and short-code doorbell

Gate G1, issues #11 and #12. This is throwaway code that answers two questions with measurements.
It stays in the repository as evidence. The product code is written separately.

## Questions

1. Can two Orca instances get an encrypted, mutually authenticated link with no server of Orca's
   own, tell a direct link from a relayed one, and carry both reliable frames and unreliable timing
   packets?
2. Can a six-character code lead a guest to the host with no server of Orca's own?

## What it does

- Each side binds an [iroh](https://github.com/n0-computer/iroh) 1.7.0 endpoint: QUIC, TLS 1.3
  with the endpoint's Ed25519 key as its identity, a relay as the first path, hole punching to a
  direct path after that. Port mapping (UPnP, NAT-PMP, PCP) is compiled out.
- The host's ticket holds the Pod endpoint id, the relay it sits on and a 256-bit secret. The
  guest dials the id, so TLS proves it reached that host. The guest then proves it holds the
  secret with a keyed hash over the TLS exporter of this session. It speaks first.
- For a code, the host stretches the code with Argon2id into 64 bytes: half becomes the key of a
  second endpoint (the doorbell), half becomes a proof key. The guest derives the same, dials the
  doorbell by id alone, proves the code the same way and receives the ticket.
- Timing packets are QUIC datagrams with the four NTP timestamps. In one-process mode the host
  clock is offset by exactly 250 s, so the estimate can be checked against the truth.

## How to run

```
env -u CC cargo build --release -p orca-spike-link
target/release/orca-spike-link kdf
target/release/orca-spike-link selftest
target/release/orca-spike-link selftest --relay-only
target/release/orca-spike-link selftest --code
target/release/orca-spike-link host --code          # machine A, prints a ticket and a code
target/release/orca-spike-link join <code-or-ticket>   # machine B
```

## Results

Measured on 2026-12-11 on the development machine (Windows 11, 24 logical cores), one run each
unless stated. The relay was the public one iroh picked, in the eastern United States.

### Link

| Measurement | All transports | Relay only |
| --- | --- | --- |
| Endpoint bound | 7 to 35 ms | 7 to 18 ms |
| Endpoint has a home relay | 3.1 s | 1.4 s |
| Dial to connected | 60.7 ms | 61.8 ms |
| Path at connect | relayed | relayed |
| Guest verified the host's id | yes | yes |
| Admission proof accepted | 64.5 ms | 67.1 ms |
| Direct path selected | 152 to 175 ms after dialing | never, by construction |
| Largest datagram | 1288 bytes | 1288 bytes |
| Timing packets answered | 100 of 100 | 99 of 100 |
| Round trip, min / median / p95 / max | 0.17 / 0.23 / 0.35 / 0.46 ms | 50.8 / 60.0 / 77.2 / 86.3 ms |
| Clock offset error, lowest round trip sample | +0.029 ms | +0.452 ms |
| Clock offset error, worst single sample | 0.148 ms | 9.265 ms |

Two separate processes on the same machine (`host --code`, then `join <code>`) gave the same
picture: connected in 66.9 ms over the relay, direct path afterwards, 60 of 60 timing packets
answered.

### Short code

| Measurement | Value |
| --- | --- |
| Code space | 31^6 = 887,503,681 (29.7 bits) |
| Distinct codes in 10,000 draws | 10,000 |
| Stretching one code, Argon2id 64 MiB, 3 passes, 1 lane | 72 to 77 ms |
| Doorbell reachable by id alone, right after it came up | 306 ms and 374 ms, first attempt both times |
| Code typed to ticket in hand | 456 ms and 525 ms |

Stretching cost for other parameter sets (median of 5, one core):

| Memory | Passes | Time |
| --- | --- | --- |
| 19 MiB | 2 | 14.6 ms |
| 64 MiB | 3 | 77.4 ms |
| 128 MiB | 3 | 163.3 ms |
| 256 MiB | 2 | 248.7 ms |
| 256 MiB | 4 | 448.7 ms |

## What this shows

- The link works with no Orca server: identity, encryption, relay fallback and the upgrade to a
  direct path all come from the library and the public relay.
- The path type is observable, so the interface can say direct, relayed or local network from
  real state.
- Datagrams work on both path types, which is what the clock exchange wants: a lost packet is
  lost, it is never delivered late.
- Picking the sample with the lowest round trip gives a far better clock offset than any single
  sample: 0.45 ms against 9.3 ms over the relay.
- A code can be resolved with no Orca server in about half a second.

## What this does not show

- Both ends were on one machine. A link between two homes, through two different routers, has
  not been tried. Status: Not tested. `host` and `join` exist for exactly that test.
- The relay and the lookup service belong to the iroh project. They are free, public and come
  with no promise of availability. Nothing here measures how they behave under load or outage.
- No wrong-code, expiry, revocation or rate-limit behavior was exercised beyond a three-strikes
  counter. Those belong to the product code and its tests.
- 3.1 s to pick a home relay is the cost of opening a Pod cold. The product should bind its
  endpoint before the user asks for a code.
