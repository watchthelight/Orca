#!/usr/bin/env python3
# <wtl> project: orca | file: apps/native/tests/fixtures/make_local_storage.py | author: watchthelight </wtl>
"""Writes the folders in local-storage/ that carry.rs reads in its tests.

  python apps/native/tests/fixtures/make_local_storage.py

Each folder is shaped like the LevelDB folder Chromium keeps Local Storage in: CURRENT, a MANIFEST,
LOCK, LOG, a write-ahead log and a sorted table, with the keys Chromium writes for the origin
https://tauri.localhost (`_` + origin + NUL + a width byte + the name; values with a width byte
first). The files follow leveldb's documented formats (doc/log_format.md, doc/table_format.md),
written here by code that shares nothing with the Rust reader. They were not captured from a real
WebView: every value is made up, and no computer's profile was read.

  ok       all fourteen keys, split over a table (older) and a log (newer, with a deletion, a
           value in 16-bit characters and a batch cut across three log records); the table has a
           plain block and a Snappy block
  partial  two usable values and two that the store would not read
  corrupt  a table that is whole, a copy with a flipped byte in a block, and a log that stops
           in the middle of a record
"""
import struct
from pathlib import Path

HERE = Path(__file__).resolve().parent / "local-storage"
ORIGIN = b"https://tauri.localhost"
MAGIC = 0xDB4775248B80FB57


def crc32c(data: bytes) -> int:
    crc = 0xFFFFFFFF
    for byte in data:
        crc ^= byte
        for _ in range(8):
            crc = (crc >> 1) ^ (0x82F63B78 if crc & 1 else 0)
    return crc ^ 0xFFFFFFFF


def masked(data: bytes) -> int:
    crc = crc32c(data)
    return (((crc >> 15) | (crc << 17)) + 0xA282EAD8) & 0xFFFFFFFF


def varint(value: int) -> bytes:
    out = bytearray()
    while value >= 0x80:
        out.append((value & 0x7F) | 0x80)
        value >>= 7
    out.append(value)
    return bytes(out)


def key_of(name: str) -> bytes:
    return b"_" + ORIGIN + b"\x00\x01" + name.encode("latin-1")


def latin1(text: str) -> bytes:
    return b"\x01" + text.encode("latin-1")


def wide(text: str) -> bytes:
    return b"\x00" + text.encode("utf-16-le")


# The log.

def record(kind: int, data: bytes) -> bytes:
    return struct.pack("<IHB", masked(bytes([kind]) + data), len(data), kind) + data


def write_batch(first_seq: int, rows) -> bytes:
    out = struct.pack("<QI", first_seq, len(rows))
    for key, value in rows:
        if value is None:
            out += b"\x00" + varint(len(key)) + key
        else:
            out += b"\x01" + varint(len(key)) + key + varint(len(value)) + value
    return out


def log_file(batches, split=()):
    """A log of whole records, except that the batches at the places in `split` are cut in three."""
    out = b""
    for at, batch in enumerate(batches):
        if at in split:
            a, b = len(batch) // 3, 2 * len(batch) // 3
            out += record(2, batch[:a]) + record(3, batch[a:b]) + record(4, batch[b:])
        else:
            out += record(1, batch)
    return out


# The table.

def literal(piece: bytes) -> bytes:
    if len(piece) <= 60:
        return bytes([(len(piece) - 1) << 2]) + piece
    return bytes([60 << 2, len(piece) - 1]) + piece


def snappy(data: bytes) -> bytes:
    """Snappy of `data`: literals of at most 200 bytes, and where the bytes just after the first
    literal repeat its start, a copy of four bytes in their place. Enough to exercise both."""
    out = bytearray(varint(len(data)))
    first = max(1, len(data) // 2)
    out += literal(data[:first])
    rest = data[first:]
    if len(rest) >= 4 and rest[:4] == data[:4] and first < 2048:
        out += bytes([1 | (0 << 2) | ((first >> 8) << 5), first & 0xFF])
        rest = rest[4:]
    while rest:
        piece, rest = rest[:200], rest[200:]
        out += literal(piece)
    return bytes(out)


def block(rows, every=2) -> bytes:
    """A block of (key, value) rows with a restart every `every` rows."""
    out = bytearray()
    restarts = []
    last = b""
    for at, (key, value) in enumerate(rows):
        shared = 0
        if at % every == 0:
            restarts.append(len(out))
        else:
            while shared < min(len(last), len(key)) and last[shared] == key[shared]:
                shared += 1
        out += varint(shared) + varint(len(key) - shared) + varint(len(value)) + key[shared:] + value
        last = key
    if not restarts:
        restarts.append(0)
    for place in restarts:
        out += struct.pack("<I", place)
    out += struct.pack("<I", len(restarts))
    return bytes(out)


def stored(contents: bytes, compress: bool):
    """The block as written: its contents (packed or not), the kind byte and the checksum.
    Returns the bytes and the size of the contents as written."""
    if compress:
        contents = snappy(contents)
    kind = 1 if compress else 0
    return contents + bytes([kind]) + struct.pack("<I", masked(contents + bytes([kind]))), len(contents)


def table_file(entries) -> bytes:
    """A table from (user key, sequence, value) entries: two data blocks, the second Snappy."""
    internal = sorted(
        ((key + struct.pack("<Q", (seq << 8) | 1), value) for key, seq, value in entries),
        key=lambda row: (row[0][:-8], -(struct.unpack("<Q", row[0][-8:])[0] >> 8)),
    )
    cut = len(internal) // 2
    out = b""
    index = []
    for part, compress in ((internal[:cut], False), (internal[cut:], True)):
        body, size = stored(block(part), compress)
        index.append((part[-1][0], varint(len(out)) + varint(size)))
        out += body
    meta, meta_size = stored(block([]), False)
    meta_handle = varint(len(out)) + varint(meta_size)
    out += meta
    index_block = block(index, every=1)
    index_body, index_size = stored(index_block, False)
    index_handle = varint(len(out)) + varint(index_size)
    out += index_body
    footer = (meta_handle + index_handle).ljust(40, b"\x00") + struct.pack("<Q", MAGIC)
    return out + footer


def folder(name: str, files: dict) -> Path:
    path = HERE / name
    path.mkdir(parents=True, exist_ok=True)
    for old in path.iterdir():
        old.unlink()
    base = {
        "CURRENT": b"MANIFEST-000001\n",
        "MANIFEST-000001": b"",
        "LOCK": b"",
        "LOG": b"made up\n",
    }
    for file, data in {**base, **files}.items():
        (path / file).write_bytes(data)
    return path


def ok_entries():
    table = [
        (b"META:" + ORIGIN, 1, b"\x08\x01"),
        (b"METAACCESS:" + ORIGIN, 2, b"\x08\x01"),
        (key_of("orca.name"), 3, latin1("Mira Old")),
        (key_of("orca.player"), 4, latin1("spotify")),
        (key_of("orca.hue"), 5, latin1("212")),
        (key_of("orca.intro-seen"), 6, latin1("2.5.6")),
        (key_of("orca.updateChecks"), 7, latin1("0")),
        (key_of("sky.lat"), 8, latin1("52.52")),
        (key_of("sky.lon"), 9, latin1("13.405")),
        (key_of("sky.live"), 10, latin1("0")),
        (b"_https://example.test\x00\x01orca.name", 11, latin1("Somebody Else")),
        (key_of("orca.temp"), 12, latin1("x")),
    ]
    log = [
        write_batch(
            20,
            [
                (key_of("orca.name"), wide("Mira ☃")),
                (key_of("orca.player"), latin1("youtube_music")),
                (key_of("sky.live"), latin1("1")),
                (key_of("orca.temp"), None),
            ],
        ),
        write_batch(
            24,
            [
                (key_of("sky.held"), latin1("725.5")),
                (key_of("cover.light"), latin1("0")),
                (key_of("discord.presence"), latin1("1")),
                (key_of("orca.queue-hidden"), latin1("1")),
                (key_of("orca.compact-on-top"), latin1("1")),
                (key_of("orca.tray-told"), latin1("1")),
            ],
        ),
    ]
    return table, log


def main() -> None:
    HERE.mkdir(parents=True, exist_ok=True)
    table, log = ok_entries()
    folder("ok", {"000005.ldb": table_file(table), "000003.log": log_file(log, split=(1,))})

    partial = [
        write_batch(
            1,
            [
                (key_of("orca.name"), latin1("  Jo ")),
                (key_of("orca.player"), latin1("napster")),
                (key_of("sky.lat"), latin1("91")),
                (key_of("orca.tray-told"), latin1("1")),
            ],
        )
    ]
    folder("partial", {"000003.log": log_file(partial)})

    whole = table_file([(key_of("orca.name"), 3, wide("Mira ☃")), *table[3:6]])
    flipped = bytearray(whole)
    flipped[10] ^= 0xFF
    cut = log_file(
        [write_batch(30, [(key_of("orca.hue"), latin1("99"))]), write_batch(31, [(key_of("sky.live"), latin1("1"))])]
    )[:-9]
    folder("corrupt", {"000005.ldb": whole, "000007.ldb": bytes(flipped), "000003.log": cut})


if __name__ == "__main__":
    main()
