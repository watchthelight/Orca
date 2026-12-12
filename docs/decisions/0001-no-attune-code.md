<!-- <wtl> project: orca | file: docs/decisions/0001-no-attune-code.md | author: watchthelight </wtl> -->
# 0001: ORCA reuses no Attune code

- Status: accepted
- Date: 2026-12-11
- Gate: G0

## Context

Attune (https://github.com/curlily/Attune, commit `021aa7c0cdd87f92ff14d7da34c7584098fd9222`) solves
a problem close to ORCA's. The directive says: "Verify its license before incorporating any source
code. If reuse is not authorized, use the architectural findings to develop an independent
implementation."

The repository has no LICENSE file and no license field that grants anything. Without a license,
copyright law reserves all rights to the author.

## Decision

ORCA copies no code, text, tests, assets or configuration from Attune. The study in
[docs/research/attune.md](../research/attune.md) describes how Attune works and what it teaches.
ORCA's implementation is written from the directive and from that description.

## Consequences

- The clone under `.research/attune` stays out of git and is never a build input.
- Ideas that are not protectable (a duration gate in track matching, the minimum round trip as the
  best clock sample, version words that must never match) are used with ORCA's own code and its own
  constants, which get tuned from ORCA's own tests.
- If Attune gains a license later, this record gets a follow-up. Nothing changes until then.
