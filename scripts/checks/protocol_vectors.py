#!/usr/bin/env python3
# <wtl> project: orca | file: scripts/checks/protocol_vectors.py | author: watchthelight </wtl>
"""Second implementation of the derivations in docs/architecture/invitations.md and protocol.md.

  python scripts/checks/protocol_vectors.py            check crates/protocol/fixtures/v1/vectors.json
  python scripts/checks/protocol_vectors.py --write    recompute every derived value in that file

The Rust crate has its own test against the same file (crates/protocol/tests/vectors.rs). When this
script and that test both pass, two programs written from the documents agree on every vector: the
Argon2id stretch of a code, the BLAKE3 proofs and match number, the ticket encoding and the queue
check.

Needs two packages that the rest of the repo does not use, so it is not part of the pre-commit run:

  python -m pip install argon2-cffi blake3
"""
import base64
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
VECTORS = ROOT / "crates" / "protocol" / "fixtures" / "v1" / "vectors.json"

CODE_ALPHABET = "23456789ABCDEFGHJKMNPQRSTUVWXYZ"
SALT_PREFIX = "orca/1/doorbell/"
KDF_MEMORY_KIB = 64 * 1024
KDF_PASSES = 3
KDF_LANES = 1
ADMISSION_KEY_CONTEXT = "orca/1 admission key"
REPEAT = {"off": 0, "track": 1, "queue": 2}


def stretch(code: str, utc_day: int) -> tuple[bytes, bytes]:
    """Code and day to the doorbell secret key and the code key."""
    from argon2.low_level import Type, hash_secret_raw

    assert len(code) == 6 and all(c in CODE_ALPHABET for c in code), code
    out = hash_secret_raw(
        secret=code.encode("ascii"),
        salt=f"{SALT_PREFIX}{utc_day}".encode("ascii"),
        time_cost=KDF_PASSES,
        memory_cost=KDF_MEMORY_KIB,
        parallelism=KDF_LANES,
        hash_len=64,
        type=Type.ID,
        version=19,
    )
    return out[:32], out[32:]


def keyed(key: bytes, data: bytes) -> bytes:
    from blake3 import blake3

    return blake3(data, key=key).digest()


def admission_key(invitation_secret: bytes) -> bytes:
    from blake3 import blake3

    return blake3(invitation_secret, derive_key_context=ADMISSION_KEY_CONTEXT).digest()


def match_number(exported: bytes) -> int:
    from blake3 import blake3

    return int.from_bytes(blake3(exported).digest()[:4], "big") % 10000


def ticket_text(host: bytes, invitation_secret: bytes, relay: str | None) -> str:
    relay_bytes = (relay or "").encode("ascii")
    assert len(host) == 32 and len(invitation_secret) == 16 and len(relay_bytes) <= 120
    raw = bytes([1]) + host + invitation_secret + bytes([len(relay_bytes)]) + relay_bytes
    return base64.urlsafe_b64encode(raw).decode("ascii").rstrip("=")


def uuid_bytes(text: str) -> bytes:
    raw = bytes.fromhex(text.replace("-", ""))
    assert len(raw) == 16, text
    return raw


def queue_check(history: list[str], current: str | None, upcoming: list[str], repeat: str) -> str:
    """64-bit FNV-1a over the queue order, as 16 hex characters."""
    data = len(history).to_bytes(4, "big")
    data += b"".join(uuid_bytes(i) for i in history)
    data += b"\x00" if current is None else b"\x01" + uuid_bytes(current)
    data += len(upcoming).to_bytes(4, "big")
    data += b"".join(uuid_bytes(i) for i in upcoming)
    data += bytes([REPEAT[repeat]])
    value = 0xCBF29CE484222325
    for byte in data:
        value ^= byte
        value = (value * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return f"{value:016x}"


def derive(vectors: dict) -> dict:
    """The same document with every derived field computed from its inputs."""
    out = json.loads(json.dumps(vectors))
    for entry in out["stretch"]:
        doorbell, code_key = stretch(entry["code"], entry["utc_day"])
        entry["salt"] = f"{SALT_PREFIX}{entry['utc_day']}"
        entry["doorbell_secret"] = doorbell.hex()
        entry["code_key"] = code_key.hex()
    for entry in out["proofs"]:
        exported = bytes.fromhex(entry["exported"])
        entry["code_proof"] = keyed(bytes.fromhex(entry["code_key"]), exported).hex()
        key = admission_key(bytes.fromhex(entry["invitation_secret"]))
        entry["admission_key"] = key.hex()
        entry["admission_proof"] = keyed(key, exported).hex()
        entry["match_number"] = match_number(exported)
    for entry in out["tickets"]:
        entry["text"] = ticket_text(
            bytes.fromhex(entry["host"]), bytes.fromhex(entry["invitation_secret"]), entry["relay"]
        )
    for entry in out["checks"]:
        entry["check"] = queue_check(
            entry["history"], entry["current"], entry["upcoming"], entry["repeat"]
        )
    return out


def main() -> int:
    vectors = json.loads(VECTORS.read_text(encoding="ascii"))
    derived = derive(vectors)
    if "--write" in sys.argv[1:]:
        VECTORS.write_text(json.dumps(derived, indent=2) + "\n", encoding="ascii", newline="\n")
        print(f"wrote {VECTORS.relative_to(ROOT)}")
        return 0
    bad = 0
    for group in ("stretch", "proofs", "tickets", "checks"):
        for index, (have, want) in enumerate(zip(vectors[group], derived[group])):
            for key in want:
                if have.get(key) != want[key]:
                    bad += 1
                    print(f"{group}[{index}].{key}: file has {have.get(key)!r}, computed {want[key]!r}")
        print(f"{group}: {len(derived[group])} vector(s) checked")
    print("vectors agree" if bad == 0 else f"{bad} mismatch(es)")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
