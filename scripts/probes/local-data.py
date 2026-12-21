# <wtl> project: orca | file: scripts/probes/local-data.py | author: watchthelight </wtl>
"""Count possible leaks in Orca files without printing paths or contents.

Run after sign-out. Pass the Orca data directory to check an isolated copy.
Only read Orca's own named files. Leave browser storage and the credential
manager alone. A clean run cannot rule out unlabelled private text.
"""

import argparse
import os
from pathlib import Path
import re


RULES = {
    "credential": re.compile(
        r"""(?ix)
        (?: \b(?:bearer|basic)\s+
          | \b(?:(?:access|refresh|id)[_-]?token|token|client[_-]?secret|password
                | code[_-]?verifier|api[_-]?key|x-api-key|cookie|authorization)
            ["']?\s*[:=]\s*["']?
          | [?&]code=
        ) (?!\[removed\]) [a-z0-9_./+-]
        """
    ),
    "invitation": re.compile(
        r"(?i)orca://join/|https://[^\s/#]+/(?:j|join)/?#(?!\[removed\])[a-z0-9_-]+"
    ),
    "member": re.compile(
        r'(?i)"(?:members|fronting|nicknames|member_id|currently_fronting)"\s*:'
        r'|\b(?:Member|Fronter|Signed)\s*\{\s*(?:id|member|members):'
    ),
}


def files(root):
    for base in (root, root / "dev"):
        for name in ("profile.json", "profile.json.tmp"):
            yield "profile", base / name
        for name in ("snapshot.json", "snapshot.part"):
            yield "snapshot", base / "liminal" / name
        for name in ("orca.log", "orca.1.log"):
            yield "log", base / "logs" / name
        for note in (base / "crashes").glob("crash-*.txt"):
            yield "crash", note


def check(root):
    counts = dict.fromkeys(("profile", "snapshot", "log", "crash"), 0)
    hits = dict.fromkeys(RULES, 0)
    unreadable = 0
    for kind, path in files(root):
        if not path.is_file():
            continue
        counts[kind] += 1
        try:
            text = path.read_text(encoding="utf-8")
        except (OSError, UnicodeError):
            unreadable += 1
            continue
        for label, rule in RULES.items():
            if kind == "snapshot" and label == "member":
                # A public snapshot carries members by design. A window snapshot must never persist.
                hits[label] += bool(re.search(r'"from_window"\s*:\s*true', text))
            else:
                hits[label] += bool(rule.search(text))
    print("files", counts, "unreadable", unreadable)
    print("files with possible matches", hits)
    return int(bool(unreadable or any(hits.values()) or not any(counts.values())))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path, nargs="?")
    args = parser.parse_args()
    raise SystemExit(check(args.folder or Path(os.environ["LOCALAPPDATA"]) / "org.watchthelight.orca"))
