<!-- <wtl> project: orca | file: README.md | author: watchthelight </wtl> -->
# ORCA

Different platforms. Same moment.

ORCA is a Windows 11 app for two people who want to listen to the same music together when one of
them is on Spotify and the other is on TIDAL. Each person keeps their own service, their own
subscription and their own player. ORCA keeps the two players on the same recording at the same
position and gives the pair one queue to share.

A session is called a Pod. One person creates it and becomes the Pod host: their copy of ORCA holds
the session. The other joins with a six-character code or a link. There are no accounts and no
ORCA server in the middle. No audio ever passes through ORCA.

## Status

Private, in development, nothing to install yet. PROJECT_STATE.md has the current gate, what is
done, what was measured and what is blocked. In short:

- Research is done: how a comparable project works, what Spotify and TIDAL allow, and what the real
  players do when driven from outside.
- Both desktop players can be watched and controlled through the Windows media controls. Spotify
  loads an exact track from a link. TIDAL needs a link and a few `next` presses.
- The developer terms of both services have clauses about combining services. That is a decision for
  the owner and is written up in docs/research/provider-interfaces.md.
- The app itself (engine, interface, installer) is not built yet.

## How it works

```
 person A                                                    person B
 Spotify desktop app                                         TIDAL desktop app
        ^  Windows media controls, link scheme                      ^
        |                                                           |
   ORCA (Pod host) <----- encrypted, peer to peer ------> ORCA (guest)
   owns the Pod:            track identity (ISRC, text),
   timeline, queue,         playhead, queue changes,
   clock                    clock exchange
```

The host's ORCA decides what plays and when. The guest's ORCA proposes changes, the host commits
them. Each side looks the track up in its own catalog, loads it into its own player and nudges the
playhead when it drifts.

## Repository

| Path | What is there |
| --- | --- |
| `PROJECT_STATE.md` | where the project stands |
| `ARCHITECTURE.md` | the shape of the system and its fixed rules |
| `docs/prompts/orca-directive.md` | the requirements, verbatim |
| `docs/research/` | what was studied and measured before building |
| `docs/decisions/` | decision records, numbered |
| `docs/LEDGER.md` | dated log of work and evidence |
| `docs/LICENSING.md` | third-party constraints and attribution |
| `scripts/` | the lint gate and the probes that drive the real players |
| `SECURITY.md`, `CONTRIBUTING.md`, `CHANGELOG.md` | what the names say |

## Checks

```sh
python scripts/scan.py            # secrets and personal data
python scripts/check_headers.py   # file headers
python scripts/slop_lint.py       # prose and plain-ASCII rules
```

The pre-commit hook runs the same three on staged files. Enable it with
`git config core.hooksPath .githooks`.

## License

No license has been chosen. Until one is, all rights are reserved by the owner.
