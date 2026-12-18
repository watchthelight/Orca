#!/usr/bin/env python3
# <wtl> project: orca | file: scripts/checks/protocol_fixtures.py | author: watchthelight </wtl>
"""Source of the protocol fixtures in crates/protocol/fixtures/v1.

  python scripts/checks/protocol_fixtures.py            check that the files match this script
  python scripts/checks/protocol_fixtures.py --write    write the files

The fixtures are the reference encoding of protocol version 1. They are written here as plain
data, by hand, from docs/architecture/protocol.md. Nothing in this script calls the Rust crate,
so the crate's tests against these files compare two things that were made separately. The queue
checks on the events come from scripts/checks/protocol_vectors.py, the second implementation of
that hash.

A fixture file is the payload of one frame followed by one line feed.

  guest/, host/       must parse, pass the rules and serialize back to the same JSON value
  reject/             must be refused; reject/reasons.json says why, as a piece of the error text
  tolerate/           from an imagined newer peer; must parse, unknown parts become Other/Unknown

vectors.json in the same folder is not written here. See protocol_vectors.py.

Needs only the standard library.
"""
import copy
import json
import sys
from pathlib import Path

# The second script sits next to this one. Name its folder outright, so that the import also
# works under `python -I`, which leaves the script's folder off the module path.
sys.path.insert(0, str(Path(__file__).resolve().parent))

from protocol_vectors import queue_check  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
BASE = ROOT / "crates" / "protocol" / "fixtures" / "v1"

MAX_SAFE = 2**53 - 1
DAY_MS = 86_400_000


def uid(n: int, kind: str = "0") -> str:
    return f"00000000-0000-4000-8000-{kind}{n:011x}"


POD = "7b0e6a52-9d1c-4f43-8a57-3c2d1e0f9a10"
I = {n: uid(n) for n in range(1, 10)}
OP = {n: uid(n, "a") for n in range(1, 20)}
# Operations of the host's own interface. The guest sees them on events and matches none.
HOST_OP = {n: uid(n, "b") for n in range(1, 4)}
PROOF = "00112233445566778899aabbccddeeff" * 2
# 2026-12-12 00:00:00 UTC.
CREATED_UNIX_MS = 1797033600000

# ---------------------------------------------------------------------------------------------
# Tracks. One is a real recording measured in G0 (docs/research/provider-capabilities.md). The
# others are made up, with ISRCs from the ZZ range that no registrant has.
# ---------------------------------------------------------------------------------------------

T_A = {
    "isrc": "ZZORC2600001", "title": "First Light", "artists": ["The Example Band"],
    "album": "Test Patterns", "version": None, "duration_ms": 181000, "explicit": False,
    "year": 2026, "refs": [{"provider": "simulated", "id": "sim:0001"}],
}
# Text that a JSON writer has to escape, and text outside ASCII.
T_B = {
    "isrc": None, "title": "Caf\u00e9 \"Tr\u00e8s\" Loin (\u30c6\u30b9\u30c8)",
    "artists": ["Bj\u00f6rn Example", "A Featured \\ Guest"], "album": None,
    "version": "Live at the Test Hall, 2025", "duration_ms": 4521, "explicit": True,
    "year": None, "refs": [],
}
T_C = {
    "isrc": "ZZORC2600003", "title": "Second Thoughts",
    "artists": ["The Example Band", "A. N. Other"], "album": "Test Patterns",
    "version": "2026 Remaster", "duration_ms": 245333, "explicit": None, "year": 2026,
    "refs": [{"provider": "spotify", "id": "FAKEspotifyid000000003"},
             {"provider": "tidal", "id": "9000003"}],
}
T_D = {
    "isrc": "ZZORC2600004", "title": "Third Wheel", "artists": ["Solo Sample"],
    "album": "Singles", "version": None, "duration_ms": 199999, "explicit": False,
    "year": 1999, "refs": [{"provider": "tidal", "id": "9000004"}],
}
T_E = {
    "isrc": "ZZORC2600005", "title": "Fourth Wall", "artists": ["Solo Sample"],
    "album": "Singles", "version": "Radio Edit", "duration_ms": 151250, "explicit": False,
    "year": 2001, "refs": [{"provider": "spotify", "id": "FAKEspotifyid000000005"}],
}
T_SUB = {
    "isrc": "TCAAW1157071", "title": "Subwoofer Lullaby", "artists": ["C418"],
    "album": "Minecraft - Volume Alpha", "version": None, "duration_ms": 208562,
    "explicit": False, "year": 2011,
    "refs": [{"provider": "tidal", "id": "488529245"},
             {"provider": "spotify", "id": "2hLRXbh7TwezpksciMibG1"}],
}


def av(state: str, confidence: int | None = None) -> dict:
    return {"state": state, "confidence": confidence}


def qi(n: int, track: dict, by: int, host: dict, guest: dict, ms: int) -> dict:
    return {"id": I[n], "added_by": by, "added_unix_ms": CREATED_UNIX_MS + ms,
            "track": copy.deepcopy(track), "availability": [host, guest] + [av("pending")] * 6}


# The last number is the time the host accepted the item, in ms after the Pod was created. Items
# 5 and 6 arrive with the event at host time 184 s.
Q1 = qi(1, T_A, 0, av("matched", 100), av("matched", 100), 20000)
Q2 = qi(2, T_C, 0, av("matched", 100), av("matched", 96), 21500)
Q3 = qi(3, T_D, 1, av("pending"), av("matched", 100), 61000)
Q4 = qi(4, T_E, 0, av("matched", 100), av("unavailable"), 62250)
Q5 = qi(5, T_SUB, 1, av("pending"), av("matched", 100), 184000)
Q6 = qi(6, T_B, 1, av("pending"), av("matched", 100), 184000)

CAPS = ["observe_track", "artwork", "position", "play", "pause", "seek", "next", "previous",
        "load_track", "search"]
HOST = {"name": "Bash", "avatar": {"hue": 28}, "provider": "spotify", "caps": CAPS + ["events"]}
GUEST = {"name": "Sam", "avatar": {"hue": 212}, "provider": "tidal", "caps": CAPS}

# ---------------------------------------------------------------------------------------------
# The story the event fixtures tell. Each state is the queue after the event named beside it.
# ---------------------------------------------------------------------------------------------

STATES = {
    "snapshot": dict(history=[I[1]], current=I[2], upcoming=[I[3], I[4]], repeat="off"),
    "added": dict(history=[I[1]], current=I[2], upcoming=[I[5], I[6], I[3], I[4]], repeat="off"),
    "moved": dict(history=[I[1]], current=I[2], upcoming=[I[5], I[4], I[6], I[3]], repeat="off"),
    "removed": dict(history=[I[1]], current=I[2], upcoming=[I[5], I[4], I[3]], repeat="off"),
    "reordered": dict(history=[I[1]], current=I[2], upcoming=[I[3], I[5], I[4]], repeat="off"),
    "repeat": dict(history=[I[1]], current=I[2], upcoming=[I[3], I[5], I[4]], repeat="queue"),
    "transition": dict(history=[I[1], I[2]], current=I[3], upcoming=[I[5], I[4]], repeat="queue"),
    # Later: one more track change, as an imagined newer host would announce it.
    "later": dict(history=[I[1], I[2], I[3]], current=I[5], upcoming=[I[4]], repeat="queue"),
    # Much later: repeat is off again and everything has played.
    "played": dict(history=[I[1], I[2], I[3], I[5], I[4]], current=None, upcoming=[], repeat="off"),
}
CHECK = {name: queue_check(**state) for name, state in STATES.items()}


def intent(n: int, action: dict, base_rev: int = 41, generation: int = 7) -> dict:
    return {"t": "intent", "op": OP[n], "base_rev": base_rev, "generation": generation,
            "action": action}


def event(seq: int, at: int, by: int | None, op: int | None, rev: int, state: str, ev: dict) -> dict:
    """An event. `op` counts in the guest's operations when the guest caused the event and in
    the host's own when the host did."""
    ids = HOST_OP if by == 0 else OP
    return {"t": "event", "seq": seq, "at": at, "by": by, "op": None if op is None else ids[op],
            "rev": rev, "check": CHECK[state], "ev": ev}


def tl(generation: int, item: str | None, state: str, position_ms: int, at: int) -> dict:
    return {"generation": generation, "item": item, "state": state, "position_ms": position_ms,
            "at": at}


# The snapshot's timeline runs item 2 from 0 since host time 90 s. At the reading, at 183.25 s,
# the expected position is 93250 ms. The player reported 93226, which is 24 ms behind.
STATUS = {
    "t": "status", "seq": 412, "generation": 7, "follow": "following", "player": "playing",
    "position_ms": 93226, "position_at": 183250000, "error_ms": -24, "lock": "locked",
    "corrections": 3, "offset_us": 12345, "uncertainty_us": 850, "rtt_us": 38000,
    "drift_ppb": -1500,
}
STATUS_BLANK = {
    "t": "status", "seq": 0, "generation": 0, "follow": "independent", "player": "absent",
    "position_ms": None, "position_at": None, "error_ms": None, "lock": "idle", "corrections": 0,
    "offset_us": None, "uncertainty_us": None, "rtt_us": None, "drift_ppb": None,
}

# ---------------------------------------------------------------------------------------------
# Messages that must round-trip.
# ---------------------------------------------------------------------------------------------

GUEST_OK = {
    "hello-invitation": {"t": "hello", "minor": 0, "app": "0.1.0", **GUEST,
                         "admit": {"via": "invitation", "proof": PROOF}},
    "hello-seat": {"t": "hello", "minor": 0, "app": "0.1.0", **GUEST, "caps": [],
                   "admit": {"via": "seat"}},
    "intent-add": intent(1, {"do": "add",
                             "items": [{"id": I[5], "track": T_SUB}, {"id": I[6], "track": T_B}],
                             "place": {"at": "next"}}),
    "intent-add-end": intent(9, {"do": "add", "items": [{"id": I[7], "track": T_A}],
                                 "place": {"at": "end"}}, base_rev=46, generation=8),
    "intent-move-after": intent(2, {"do": "move", "item": I[4],
                                    "place": {"at": "after", "item": I[5]}}, base_rev=42),
    "intent-move-before": intent(10, {"do": "move", "item": I[4],
                                      "place": {"at": "before", "item": I[3]}}, base_rev=42),
    "intent-move-between": intent(11, {"do": "move", "item": I[3],
                                       "place": {"at": "between", "after": I[5], "before": I[6]}},
                                  base_rev=42),
    "intent-remove": intent(3, {"do": "remove", "item": I[6]}, base_rev=43),
    "intent-clear": intent(12, {"do": "clear"}, base_rev=46, generation=8),
    "intent-shuffle": intent(4, {"do": "shuffle"}, base_rev=44),
    "intent-balance": intent(19, {"do": "balance"}, base_rev=44),
    "intent-repeat": intent(5, {"do": "repeat", "mode": "queue"}, base_rev=45),
    "intent-play": intent(13, {"do": "play"}, base_rev=46, generation=8),
    "intent-pause": intent(8, {"do": "pause"}, base_rev=46, generation=8),
    "intent-seek": intent(14, {"do": "seek", "position_ms": 93500}, base_rev=46, generation=8),
    "intent-skip": intent(7, {"do": "skip", "item": I[2]}, base_rev=46),
    "intent-previous": intent(15, {"do": "previous", "item": I[3]}, base_rev=46, generation=8),
    "intent-jump": intent(16, {"do": "jump", "item": I[4]}, base_rev=46, generation=8),
    "intent-availability": intent(6, {"do": "availability", "item": I[3],
                                      "availability": av("alternative", 72)}, base_rev=46),
    "intent-availability-none": intent(17, {"do": "availability", "item": I[4],
                                            "availability": av("unavailable")}, base_rev=46),
    "intent-profile": intent(18, {"do": "profile", "profile": {
        "name": "Sam W.", "avatar": {"hue": 300}, "provider": "spotify",
        "caps": ["observe_track", "play", "pause"]}}, base_rev=46, generation=8),
    "ready": {"t": "ready", "generation": 8, "outcome": "ready", "reason": None, "load_ms": 1251},
    "ready-failed": {"t": "ready", "generation": 8, "outcome": "failed", "reason": "timeout",
                     "load_ms": None},
    "status": STATUS,
    "status-blank": STATUS_BLANK,
    "resync": {"t": "resync"},
    "leave": {"t": "leave"},
}

SNAPSHOT = {
    "t": "snapshot", "seq": 411,
    "participants": [{"id": 0, **HOST, "presence": "here"}, {"id": 1, **GUEST, "presence": "here"}],
    "queue": {"rev": 41, "repeat": "off", "history": [Q1], "current": Q2, "upcoming": [Q3, Q4]},
    "timeline": tl(7, I[2], "playing", 0, 90000000),
    # One value per seat, eight seats since minor 3 (docs/decisions/0019-eight-person-pods.md).
    "readiness": ["ready", "ready"] + ["waiting"] * 6,
    "permissions": {"queue": True, "playback": True},
}
SNAPSHOT_IDLE = {
    "t": "snapshot", "seq": 0,
    "participants": [{"id": 0, **HOST, "presence": "here"}],
    "queue": {"rev": 0, "repeat": "off", "history": [], "current": None, "upcoming": []},
    "timeline": tl(0, None, "idle", 0, 0),
    "readiness": ["waiting"] * 8,
    "permissions": {"queue": True, "playback": True},
}

HOST_OK = {
    "welcome": {"t": "welcome", "minor": 0, "pod": POD, "you": 1, "host": HOST,
                "created_unix_ms": CREATED_UNIX_MS, "grace_ms": 120000,
                "permissions": {"queue": True, "playback": True}},
    "pending": {"t": "pending", "wait_ms": 60000},
    "refused": {"t": "refused", "reason": "full"},
    "refused-declined": {"t": "refused", "reason": "declined"},
    "snapshot": SNAPSHOT,
    "snapshot-idle": SNAPSHOT_IDLE,
    "event-added": event(412, 184000000, 1, 1, 42, "added",
                         {"e": "added", "items": [Q5, Q6], "after": None}),
    "event-moved": event(413, 185000000, 1, 2, 43, "moved",
                         {"e": "moved", "item": I[4], "after": I[5]}),
    "event-removed": event(414, 186000000, 1, 3, 44, "removed", {"e": "removed", "items": [I[6]]}),
    "event-reordered": event(415, 187000000, 1, 4, 45, "reordered",
                             {"e": "reordered", "order": [I[3], I[5], I[4]]}),
    "event-repeat": event(416, 188000000, 1, 5, 46, "repeat", {"e": "repeat", "mode": "queue"}),
    "event-availability": event(417, 189000000, 1, 6, 46, "repeat",
                                {"e": "availability", "item": I[3], "who": 1,
                                 "availability": av("alternative", 72)}),
    "event-transition": event(418, 190000000, 1, 7, 46, "transition",
                              {"e": "transition",
                               "timeline": tl(8, I[3], "preparing", 0, 190000000),
                               "reason": "skip"}),
    "event-readiness": event(419, 190900000, 1, None, 46, "transition",
                             {"e": "readiness", "generation": 8, "who": 1, "state": "ready",
                              "reason": None}),
    "event-readiness-failed": event(420, 191100000, 0, None, 46, "transition",
                                    {"e": "readiness", "generation": 8, "who": 0,
                                     "state": "failed", "reason": "player"}),
    # The start lies 300 ms after the event: that is how a start is scheduled.
    "event-timeline": event(421, 191200000, None, None, 46, "transition",
                            {"e": "timeline", "timeline": tl(8, I[3], "playing", 0, 191500000),
                             "cause": "start"}),
    # 42 s after that start, the host pauses from its own interface.
    "event-timeline-pause": event(422, 233500000, 0, 1, 46, "transition",
                                  {"e": "timeline",
                                   "timeline": tl(8, I[3], "paused", 42000, 233500000),
                                   "cause": "pause"}),
    "event-participant": event(423, 240000000, None, None, 46, "transition",
                               {"e": "participant",
                                "participant": {"id": 1, **GUEST, "presence": "reconnecting"},
                                "change": "dropped"}),
    "event-permissions": event(424, 250000000, 0, None, 46, "transition",
                               {"e": "permissions",
                                "permissions": {"queue": False, "playback": True}}),
    "event-transition-idle": event(500, 900000000, None, None, 47, "played",
                                   {"e": "transition",
                                    "timeline": tl(11, None, "idle", 0, 900000000),
                                    "reason": "ended"}),
    # The answer to intent-add: its event is number 412.
    "ack-applied": {"t": "ack", "op": OP[1], "outcome": "applied", "reason": None, "seq": 412},
    # The answer to intent-move-before, which was sent at revision 42 and handled after event
    # 414: by then item 4 already stands directly before item 3, so nothing moves.
    "ack-noop": {"t": "ack", "op": OP[10], "outcome": "noop", "reason": None, "seq": 414},
    # The answer to intent-clear, sent after the guest came back (event 425, not among these
    # files) and after event 424 took the guest's right to edit the queue.
    "ack-rejected": {"t": "ack", "op": OP[12], "outcome": "rejected", "reason": "not_allowed",
                     "seq": 425},
    # The host's own report after event 424. Item 3 was paused at 42000 ms; the host's player
    # stopped 6 ms later, read 120 ms after the pause. The host is the reference clock, so it has
    # no clock estimate to report.
    "status": {**STATUS, "seq": 424, "generation": 8, "player": "paused", "position_ms": 42006,
               "position_at": 233620000, "error_ms": 6, "lock": "idle", "offset_us": None,
               "uncertainty_us": None, "rtt_us": None, "drift_ppb": None},
    "ended": {"t": "ended", "reason": "host_ended"},
}

# ---------------------------------------------------------------------------------------------
# Messages that must be refused. Each differs from an accepted one in one place.
# ---------------------------------------------------------------------------------------------

DROP = object()


def change(obj: dict, path: list, value) -> dict:
    """A copy of obj with the value at path replaced, or removed when value is DROP."""
    out = copy.deepcopy(obj)
    node = out
    for key in path[:-1]:
        node = node[key]
    if value is DROP:
        del node[path[-1]]
    else:
        node[path[-1]] = value
    return out


HELLO = GUEST_OK["hello-invitation"]
ADD = GUEST_OK["intent-add"]
TRACK = ["action", "items", 0, "track"]
TOO_LARGE = "larger than 2^53 - 1"

GUEST_BAD = {
    # name: (message, a piece of the reason)
    "hello-name-empty": (change(HELLO, ["name"], ""), "name: empty"),
    "hello-name-too-long": (change(HELLO, ["name"], "x" * 41), "name: too many characters"),
    "hello-name-too-many-bytes": (change(HELLO, ["name"], "\U0001f3b5" * 31), "name: too long"),
    "hello-name-control": (change(HELLO, ["name"], "Sam\u0007"),
                           "name: contains a control character"),
    "hello-name-line-break": (change(HELLO, ["name"], "Sam\u2028Eve"),
                              "name: contains a line break"),
    "hello-name-direction-mark": (change(HELLO, ["name"], "Sam\u202etxt"),
                                  "name: contains a text direction mark"),
    "hello-name-arabic-letter-mark": (change(HELLO, ["name"], "Sam\u061ctxt"),
                                      "name: contains a text direction mark"),
    "hello-name-padded": (change(HELLO, ["name"], " Sam"),
                          "name: starts or ends with white space"),
    "hello-hue": (change(HELLO, ["avatar", "hue"], 360), "avatar.hue: not below 360"),
    "hello-too-many-caps": (change(HELLO, ["caps"], ["play"] * 33), "caps: too many"),
    "hello-proof-short": (change(HELLO, ["admit", "proof"], "0011"),
                          "a proof is 64 lower-case hex characters"),
    "hello-proof-upper": (change(HELLO, ["admit", "proof"], PROOF.upper()),
                          "a proof is 64 lower-case hex characters"),
    "hello-proof-missing": (change(HELLO, ["admit", "proof"], DROP), "missing field `proof`"),
    "hello-minor-negative": (change(HELLO, ["minor"], -1), "expected u16"),
    "hello-app-missing": (change(HELLO, ["app"], DROP), "missing field `app`"),
    "hello-app-empty": (change(HELLO, ["app"], ""), "app: empty"),
    "hello-app-too-long": (change(HELLO, ["app"], "x" * 33), "app: too long"),
    "intent-op-missing": (change(ADD, ["op"], DROP), "missing field `op`"),
    "intent-op-not-uuid": (change(ADD, ["op"], "not-a-uuid"), "UUID parsing failed"),
    "intent-action-missing": (change(ADD, ["action"], DROP), "missing field `action`"),
    "intent-base-rev-too-large": (change(ADD, ["base_rev"], MAX_SAFE + 1),
                                  "base_rev: " + TOO_LARGE),
    "intent-generation-too-large": (change(ADD, ["generation"], MAX_SAFE + 1),
                                    "generation: " + TOO_LARGE),
    "intent-add-empty": (change(ADD, ["action", "items"], []), "action.items: empty"),
    "intent-add-too-many": (
        change(ADD, ["action", "items"], [{"id": uid(100 + n), "track": T_A} for n in range(51)]),
        "action.items: too many"),
    "intent-add-same-id-twice": (change(ADD, ["action", "items", 1, "id"], I[5]),
                                 "action.items: the same id twice"),
    "intent-add-next-to-itself": (change(ADD, ["action", "place"], {"at": "after", "item": I[5]}),
                                  "action.place: names a new item"),
    "intent-add-title-empty": (change(ADD, TRACK + ["title"], ""), "track.title: empty"),
    "intent-add-title-too-long": (change(ADD, TRACK + ["title"], "x" * 301),
                                  "track.title: too long"),
    "intent-add-title-control": (change(ADD, TRACK + ["title"], "a\u0000b"),
                                 "track.title: contains a control character"),
    "intent-add-title-line-break": (change(ADD, TRACK + ["title"], "a\u2029b"),
                                    "track.title: contains a line break"),
    "intent-add-no-artist": (change(ADD, TRACK + ["artists"], []), "track.artists: empty"),
    "intent-add-artist-empty": (change(ADD, TRACK + ["artists"], [""]), "track.artists: empty"),
    "intent-add-nine-artists": (change(ADD, TRACK + ["artists"], ["A"] * 9),
                                "track.artists: too many"),
    "intent-add-album-empty": (change(ADD, TRACK + ["album"], ""), "track.album: empty"),
    "intent-add-album-too-long": (change(ADD, TRACK + ["album"], "x" * 301),
                                  "track.album: too long"),
    "intent-add-version-too-long": (change(ADD, TRACK + ["version"], "x" * 101),
                                    "track.version: too long"),
    "intent-add-isrc-lower": (change(ADD, TRACK + ["isrc"], "tcaaw1157071"),
                              "track.isrc: not an ISRC in upper case"),
    "intent-add-isrc-hyphens": (change(ADD, TRACK + ["isrc"], "TC-AAW-11-57071"),
                                "track.isrc: not 12 characters"),
    "intent-add-duration-zero": (change(ADD, TRACK + ["duration_ms"], 0),
                                 "track.duration_ms: zero"),
    "intent-add-duration-negative": (change(ADD, TRACK + ["duration_ms"], -5), "expected u32"),
    "intent-add-duration-fraction": (change(ADD, TRACK + ["duration_ms"], 208562.5),
                                     "expected u32"),
    "intent-add-duration-too-long": (change(ADD, TRACK + ["duration_ms"], DAY_MS + 1),
                                     "track.duration_ms: longer than a day"),
    "intent-add-year-zero": (change(ADD, TRACK + ["year"], 0), "track.year: not a year"),
    "intent-add-ref-slash": (change(ADD, TRACK + ["refs", 0, "id"], "../../etc"),
                             "track.refs.id: contains a character outside"),
    "intent-add-ref-empty": (change(ADD, TRACK + ["refs", 0, "id"], ""), "track.refs.id: empty"),
    "intent-add-ref-too-long": (change(ADD, TRACK + ["refs", 0, "id"], "a" * 65),
                                "track.refs.id: too long"),
    "intent-add-ref-without-provider": (change(ADD, TRACK + ["refs", 0, "provider"], "none"),
                                        "track.refs: no provider"),
    "intent-add-five-refs": (
        change(ADD, TRACK + ["refs"], [{"provider": "simulated", "id": f"sim:{n}"} for n in range(5)]),
        "track.refs: too many"),
    "intent-move-onto-itself": (
        change(GUEST_OK["intent-move-after"], ["action", "place", "item"], I[4]),
        "action.place: names the moved item"),
    "intent-move-between-same": (
        change(GUEST_OK["intent-move-between"], ["action", "place", "before"], I[5]),
        "action.place: both neighbors are the same item"),
    "intent-move-item-not-uuid": (change(GUEST_OK["intent-move-after"], ["action", "item"], "7"),
                                  "UUID parsing failed"),
    "intent-seek-too-far": (change(GUEST_OK["intent-seek"], ["action", "position_ms"], DAY_MS + 1),
                            "action.position_ms: past the longest track"),
    "intent-repeat-unknown-mode": (change(GUEST_OK["intent-repeat"], ["action", "mode"], "sometimes"),
                                   "unknown variant `sometimes`"),
    "intent-availability-over-100": (
        change(GUEST_OK["intent-availability"], ["action", "availability", "confidence"], 101),
        "availability.confidence: over 100"),
    "intent-availability-match-without-confidence": (
        change(GUEST_OK["intent-availability"], ["action", "availability", "confidence"], None),
        "availability.confidence: missing for a found recording"),
    "intent-profile-name-empty": (
        change(GUEST_OK["intent-profile"], ["action", "profile", "name"], ""), "name: empty"),
    "ready-failure-without-reason": (change(GUEST_OK["ready-failed"], ["reason"], None),
                                     "reason: a failure needs a reason"),
    "ready-success-with-reason": (change(GUEST_OK["ready"], ["reason"], "timeout"),
                                  "reason: a failure needs a reason"),
    "ready-unknown-outcome": (change(GUEST_OK["ready"], ["outcome"], "maybe"),
                              "unknown variant `maybe`"),
    "ready-generation-missing": (change(GUEST_OK["ready"], ["generation"], DROP),
                                 "missing field `generation`"),
    "status-position-without-time": (change(STATUS, ["position_at"], None),
                                     "position_at: a position needs the time of its reading"),
    "status-position-too-far": (change(STATUS, ["position_ms"], DAY_MS + 1),
                                "position_ms: past the longest track"),
    "status-seq-too-large": (change(STATUS, ["seq"], MAX_SAFE + 1), "seq: " + TOO_LARGE),
    "status-offset-too-large": (change(STATUS, ["offset_us"], -(MAX_SAFE + 1)),
                                "offset_us: " + TOO_LARGE),
    "status-error-fraction": (change(STATUS, ["error_ms"], 1.5), "expected i32"),
    "no-type": ({"minor": 0}, "missing field `t`"),
    "type-is-a-number": ({"t": 0}, "expected variant identifier"),
}

SNAP = HOST_OK["snapshot"]
ADDED = HOST_OK["event-added"]
WELCOME = HOST_OK["welcome"]
IDLE_WITH_ITEM = "timeline.item: idle with an item, or an item without a state"

HOST_BAD = {
    "welcome-pod-missing": (change(WELCOME, ["pod"], DROP), "missing field `pod`"),
    "welcome-seat-8": (change(WELCOME, ["you"], 8), "a Pod has seats 0 to 7, not 8"),
    "welcome-created-too-large": (change(WELCOME, ["created_unix_ms"], MAX_SAFE + 1),
                                  "created_unix_ms: " + TOO_LARGE),
    "welcome-host-name-empty": (change(WELCOME, ["host", "name"], ""), "name: empty"),
    "snapshot-queue-missing": (change(SNAP, ["queue"], DROP), "missing field `queue`"),
    "snapshot-no-participants": (change(SNAP, ["participants"], []), "participants: empty"),
    # Nine people where a Pod holds eight (docs/decisions/0019-eight-person-pods.md).
    "snapshot-nine-participants": (
        change(SNAP, ["participants"], SNAP["participants"]
               + [dict(SNAP["participants"][1], id=seat) for seat in range(2, 8)]
               + [SNAP["participants"][1]]),
        "participants: more than a Pod holds"),
    "snapshot-same-seat-twice": (change(SNAP, ["participants", 1, "id"], 0),
                                 "participants: the same seat twice"),
    "snapshot-no-host": (change(SNAP, ["participants"], [SNAP["participants"][1]]),
                         "participants: no host"),
    "snapshot-same-item-twice": (change(SNAP, ["queue", "upcoming", 1, "id"], I[1]),
                                 "queue: the same item id twice"),
    "snapshot-queue-too-long": (
        change(SNAP, ["queue", "upcoming"], [dict(Q3, id=uid(1000 + n)) for n in range(499)]),
        "queue: too many items"),
    "snapshot-rev-too-large": (change(SNAP, ["queue", "rev"], MAX_SAFE + 1),
                               "queue.rev: " + TOO_LARGE),
    "snapshot-timeline-not-current": (change(SNAP, ["timeline", "item"], I[3]),
                                      "timeline.item: not the current item of the queue"),
    "snapshot-timeline-position-too-far": (
        change(SNAP, ["timeline", "position_ms"], DAY_MS + 1),
        "timeline.position_ms: past the longest track"),
    "snapshot-idle-with-item": (change(SNAP, ["timeline", "state"], "idle"), IDLE_WITH_ITEM),
    "snapshot-unknown-play-state": (change(SNAP, ["timeline", "state"], "rewinding"),
                                    "unknown variant `rewinding`"),
    "snapshot-unknown-repeat": (change(SNAP, ["queue", "repeat"], "forever"),
                                "unknown variant `forever`"),
    "snapshot-unknown-presence": (change(SNAP, ["participants", 1, "presence"], "asleep"),
                                  "unknown variant `asleep`"),
    "snapshot-unknown-readiness": (change(SNAP, ["readiness", 1], "almost"),
                                   "unknown variant `almost`"),
    "snapshot-item-artist-too-long": (
        change(SNAP, ["queue", "history", 0, "track", "artists"], ["x" * 151]),
        "track.artists: too long"),
    "snapshot-added-by-seat-8": (change(SNAP, ["queue", "history", 0, "added_by"], 8),
                                 "a Pod has seats 0 to 7, not 8"),
    "event-seq-missing": (change(ADDED, ["seq"], DROP), "missing field `seq`"),
    "event-seq-too-large": (change(ADDED, ["seq"], MAX_SAFE + 1), "seq: " + TOO_LARGE),
    "event-at-too-large": (change(ADDED, ["at"], MAX_SAFE + 1), "at: " + TOO_LARGE),
    "event-rev-too-large": (change(ADDED, ["rev"], MAX_SAFE + 1), "rev: " + TOO_LARGE),
    "event-by-seat-8": (change(ADDED, ["by"], 8), "a Pod has seats 0 to 7, not 8"),
    "event-check-upper": (change(ADDED, ["check"], "ABCDEF0123456789"),
                          "a check is 16 lower-case hex characters"),
    "event-check-short": (change(ADDED, ["check"], "9f3c"),
                          "a check is 16 lower-case hex characters"),
    "event-added-empty": (change(ADDED, ["ev", "items"], []), "ev.items: empty"),
    "event-added-too-many": (
        change(ADDED, ["ev", "items"], [dict(Q5, id=uid(2000 + n)) for n in range(51)]),
        "ev.items: too many"),
    "event-added-twice": (change(ADDED, ["ev", "items"], [Q5, Q5]),
                          "ev.items: the same item id twice"),
    "event-added-after-itself": (change(ADDED, ["ev", "after"], I[5]),
                                 "ev.after: names a new item"),
    "event-moved-after-itself": (change(HOST_OK["event-moved"], ["ev", "after"], I[4]),
                                 "ev.after: names the moved item"),
    "event-removed-empty": (change(HOST_OK["event-removed"], ["ev", "items"], []),
                            "ev.items: empty"),
    "event-removed-twice": (change(HOST_OK["event-removed"], ["ev", "items"], [I[6], I[6]]),
                            "ev.items: the same item id twice"),
    "event-reordered-twice": (change(HOST_OK["event-reordered"], ["ev", "order"], [I[3], I[3]]),
                              "ev.order: the same item id twice"),
    "event-availability-over-100": (
        change(HOST_OK["event-availability"], ["ev", "availability", "confidence"], 101),
        "availability.confidence: over 100"),
    "event-transition-idle-with-item": (
        change(HOST_OK["event-transition"], ["ev", "timeline", "state"], "idle"), IDLE_WITH_ITEM),
    "event-transition-item-missing": (
        change(HOST_OK["event-transition"], ["ev", "timeline", "item"], None), IDLE_WITH_ITEM),
    "event-readiness-reason-without-failure": (
        change(HOST_OK["event-readiness"], ["ev", "reason"], "timeout"),
        "ev.reason: a reason without a failure"),
    "event-participant-name-empty": (
        change(HOST_OK["event-participant"], ["ev", "participant", "name"], ""), "name: empty"),
    "ack-rejected-without-reason": (change(HOST_OK["ack-rejected"], ["reason"], None),
                                    "reason: a rejection needs a reason"),
    "ack-applied-with-reason": (change(HOST_OK["ack-applied"], ["reason"], "gone"),
                                "reason: a rejection needs a reason"),
    "ack-unknown-outcome": (change(HOST_OK["ack-applied"], ["outcome"], "perhaps"),
                            "unknown variant `perhaps`"),
    "ack-seq-too-large": (change(HOST_OK["ack-applied"], ["seq"], MAX_SAFE + 1),
                          "seq: " + TOO_LARGE),
    "pending-wait-missing": ({"t": "pending"}, "missing field `wait_ms`"),
    "refused-reason-missing": ({"t": "refused"}, "missing field `reason`"),
    "ended-reason-missing": ({"t": "ended"}, "missing field `reason`"),
}

# Payloads that a JSON writer would not produce from a table, written out as text.
HELLO_TEXT = ('{"t":"hello","minor":0,"app":"0.1.0","name":"Sam","avatar":{"hue":212},'
              '"provider":"tidal","caps":[],"admit":{"via":"seat"}}')
NOT_AN_OBJECT = "frame is not a JSON object"


def swap(old: str, new: str) -> str:
    assert HELLO_TEXT.count(old) == 1, old
    return HELLO_TEXT.replace(old, new)


def nested(levels: int) -> str:
    """An unknown message that is `levels` deep, counting the object itself."""
    return '{"t":"wave","x":' + "[" * (levels - 1) + "]" * (levels - 1) + "}"


GUEST_BAD_TEXT = {
    "text-type-twice": (swap('{"t":"hello",', '{"t":"hello","t":"leave",'), "duplicate field `t`"),
    "text-field-twice": (swap('"minor":0,', '"minor":0,"minor":1,'), "duplicate field `minor`"),
    "text-name-twice": (swap('"name":"Sam",', '"name":"Sam","name":"Eve",'),
                        "duplicate field `name`"),
    "text-inner-field-twice": (swap('{"hue":212}', '{"hue":212,"hue":1}'), "duplicate field `hue`"),
    "text-integer-with-fraction": (swap('"minor":0,', '"minor":0.0,'), "expected u16"),
    "text-integer-with-exponent": (swap('"minor":0,', '"minor":0e0,'), "expected u16"),
    "text-integer-negative-zero": (swap('"minor":0,', '"minor":-0,'), "expected u16"),
    "text-integer-as-string": (swap('"minor":0,', '"minor":"0",'), "expected u16"),
    "text-name-null": (swap('"name":"Sam",', '"name":null,'), "expected a string"),
    "text-half-surrogate": (swap('"name":"Sam",', '"name":"S\\ud83dm",'), "escape"),
    "text-string-not-closed": ('{"t":"hello","name":"Sam}', "EOF while parsing a string"),
    "text-two-objects": (HELLO_TEXT + HELLO_TEXT, "trailing characters"),
    "text-comma-at-the-end": ('{"t":"leave",}', "trailing comma"),
    "text-space-before": (" " + HELLO_TEXT, NOT_AN_OBJECT),
    "text-space-after": (HELLO_TEXT + " ", NOT_AN_OBJECT),
    "text-array": ("[" + HELLO_TEXT + "]", NOT_AN_OBJECT),
    "text-string": ('"leave"', NOT_AN_OBJECT),
    "text-empty-object": ("{}", "missing field `t`"),
    "text-type-null": ('{"t":null}', "expected variant identifier"),
    "text-number-out-of-range": ('{"t":"wave","n":1e999}', "number out of range"),
    "text-128-levels": (nested(128), "recursion limit exceeded"),
}

# ---------------------------------------------------------------------------------------------
# Messages from an imagined newer peer. An older build must read them.
# ---------------------------------------------------------------------------------------------

GUEST_NEWER = {
    "unknown-type": {"t": "wave", "fingers": 5, "nested": {"deep": [1, 2, 3]}},
    "hello-extra-fields": {**HELLO, "theme": "dark", "avatar": {"hue": 212, "shape": "hexagon"}},
    "hello-unknown-provider": {**HELLO, "provider": "gramophone"},
    "hello-unknown-capability": {**HELLO, "caps": ["play", "teleport"]},
    "hello-unknown-admit": {**HELLO, "admit": {"via": "handshake", "grip": 3}},
    "hello-without-caps": change(HELLO, ["caps"], DROP),
    "intent-unknown-action": intent(1, {"do": "dance", "style": "waltz"}),
    "intent-unknown-place": intent(1, {"do": "move", "item": I[4],
                                       "place": {"at": "somewhere", "over": "the rainbow"}}),
    "intent-add-optional-fields-missing": intent(1, {
        "do": "add",
        "items": [{"id": I[5], "track": {"title": "Bare", "artists": ["Minimal"],
                                         "duration_ms": 1000, "refs": []}}],
        "place": {"at": "end"}}),
    "status-unknown-labels": {**STATUS, "follow": "wandering", "player": "rewinding",
                              "lock": "dreaming"},
    "ready-unknown-failure": {"t": "ready", "generation": 8, "outcome": "failed",
                              "reason": "gremlins", "load_ms": None},
}
GUEST_NEWER_TEXT = {
    "text-type-last": HELLO_TEXT.replace('{"t":"hello",', "{")[:-1] + ',"t":"hello"}',
    "text-white-space-inside": '{\n\t"t" : "resync" ,\n\t"why" : "because"\n}',
    "text-surrogate-pair": swap('"name":"Sam",', '"name":"S\\ud83c\\udfb5m",'),
    "text-huge-integer-in-unknown": '{"t":"wave","n":123456789012345678901234567890123}',
    "text-127-levels": nested(127),
}
HOST_NEWER = {
    "unknown-type": {"t": "fanfare", "loud": True},
    "event-unknown": event(430, 260000000, None, None, 46, "transition",
                           {"e": "confetti", "pieces": 400}),
    "event-unknown-reason": event(431, 261000000, None, None, 46, "later",
                                  {"e": "transition",
                                   "timeline": tl(9, I[5], "preparing", 0, 261000000),
                                   "reason": "whim"}),
    "event-unknown-cause": event(432, 262000000, None, None, 46, "later",
                                 {"e": "timeline", "timeline": tl(9, I[5], "paused", 0, 262000000),
                                  "cause": "hiccup"}),
    "event-unknown-change": event(433, 263000000, None, None, 46, "later",
                                  {"e": "participant",
                                   "participant": {"id": 1, **GUEST, "presence": "here"},
                                   "change": "promoted"}),
    "event-without-by-and-op": {k: v for k, v in HOST_OK["event-timeline"].items()
                                if k not in ("by", "op")},
    "refused-unknown-reason": {"t": "refused", "reason": "mercury_in_retrograde"},
    "ended-unknown-reason": {"t": "ended", "reason": "power_cut"},
    "ack-unknown-reason": {"t": "ack", "op": OP[1], "outcome": "rejected", "reason": "vibes",
                           "seq": 412},
    "welcome-extra-fields": {**WELCOME, "motd": "hello", "limits": {"queue": 500}},
    "snapshot-unknown-availability": change(
        SNAP, ["queue", "upcoming", 0, "availability", 0],
        {"state": "region_locked", "confidence": None}),
}


def as_text(obj) -> str:
    return json.dumps(obj, indent=2, ensure_ascii=True)


def expected_files() -> dict[Path, str]:
    """Every fixture file this script owns, with its content."""
    files: dict[Path, str] = {}

    def put(group: str, name: str, payload: str) -> None:
        path = BASE / group / f"{name}.json"
        assert path not in files, path
        assert payload.isascii() and "\r" not in payload, path
        files[path] = payload + "\n"

    for group, table in (("guest", GUEST_OK), ("host", HOST_OK),
                         ("tolerate/guest", GUEST_NEWER), ("tolerate/host", HOST_NEWER)):
        for name, obj in table.items():
            put(group, name, as_text(obj))
    for name, payload in GUEST_NEWER_TEXT.items():
        put("tolerate/guest", name, payload)

    reasons: dict[str, dict[str, str]] = {"guest": {}, "host": {}}
    for side, table in (("guest", GUEST_BAD), ("host", HOST_BAD)):
        for name, (obj, reason) in table.items():
            put(f"reject/{side}", name, as_text(obj))
            reasons[side][name] = reason
    for name, (payload, reason) in GUEST_BAD_TEXT.items():
        put("reject/guest", name, payload)
        reasons["guest"][name] = reason
    files[BASE / "reject" / "reasons.json"] = json.dumps(reasons, indent=2, sort_keys=True) + "\n"
    return files


def main() -> int:
    files = expected_files()
    folders = sorted({path.parent for path in files})
    on_disk = {path for folder in folders if folder.is_dir() for path in folder.glob("*.json")}

    if "--write" in sys.argv[1:]:
        for path in sorted(on_disk - set(files)):
            path.unlink()
            print(f"removed {path.relative_to(ROOT).as_posix()}")
        for path, content in files.items():
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(content, encoding="ascii", newline="\n")
        print(f"wrote {len(files)} files under {BASE.relative_to(ROOT).as_posix()}")
        return 0

    bad = 0
    for path, content in sorted(files.items()):
        name = path.relative_to(ROOT).as_posix()
        if not path.is_file():
            bad += 1
            print(f"missing: {name}")
        elif path.read_bytes() != content.encode("ascii"):
            bad += 1
            print(f"differs from this script: {name}")
    for path in sorted(on_disk - set(files)):
        bad += 1
        print(f"not from this script: {path.relative_to(ROOT).as_posix()}")
    print(f"{len(files)} fixture files checked, {bad} problem(s)")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
