#!/usr/bin/env python3
# <wtl> project: orca | file: scripts/precommit.py | author: watchthelight </wtl>
"""Pre-commit gate. Exit 1 stops the commit.

  python scripts/precommit.py            (run by .githooks/pre-commit)
  ORCA_PRECOMMIT_FULL=1                    also run the doc tests and the tests marked #[ignore] (network, players)
  ORCA_PRECOMMIT_SKIP_TESTS=1              skip the test suites (lint and scans still run; for WIP commits only)

Steps: on main, git identity must be watchthelight <admin@watchthelight.org> (other people
commit on branches and come in by pull request: the main ruleset on GitHub requires it); staged paths are checked against a
denylist (nothing from .claude/, no transcripts, keys, env files, backups or credentials); the secret scan,
header check and slop lint run on the staged files; then the test suites the staged files touch: cargo fmt,
clippy and cargo test for Rust, the desktop app's type check and tests for apps/, compileall for Python, and the
protocol fixture check when the protocol crate or the check scripts are staged.
"""
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PY = sys.executable
IDENTITY = ("watchthelight", "admin@watchthelight.org")
DENY_DIRS = {".claude"}
DENY_NAMES = {"settings.local.json"}


ENV = dict(os.environ)


def scrub_env():
    """cc-rs skips its own MSVC environment setup when CC is set, so outside a developer prompt every C
    dependency fails to compile. Drop CC for the child processes of this run and say so."""
    cc = ENV.get("CC", "")
    if os.name == "nt" and cc.lower().endswith("cl.exe") and not ENV.get("INCLUDE"):
        print("note: CC points at cl.exe without a developer-prompt environment; ignoring CC for this run")
        ENV.pop("CC", None)


def run(cmd, **kw):
    print("+ " + " ".join(str(c) for c in cmd), flush=True)
    return subprocess.run(cmd, cwd=ROOT, env=ENV, **kw).returncode


def git(*args) -> str:
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, check=False).stdout


def staged_paths():
    out = subprocess.run(["git", "diff", "--cached", "--name-only", "--diff-filter=ACMR", "-z"], cwd=ROOT,
                         capture_output=True, text=True, check=False).stdout
    return [p for p in out.split("\0") if p]


def denied(rel: str):
    p = Path(rel)
    parts = set(p.parts)
    name = p.name.lower()
    if parts & DENY_DIRS:
        return "paths under .claude/ are never committed"
    if name in DENY_NAMES or name.startswith("credentials"):
        return "local settings and credential files are never committed"
    if name.startswith(".env"):
        return "env files are never committed"
    if ".bak" in name:
        return "backup files are never committed"
    if p.suffix == ".jsonl" and p.parts[:1] != ("fixtures",):
        return "JSONL outside fixtures/ looks like a transcript or ledger"
    if p.suffix in {".pem", ".pfx", ".p12", ".crt", ".key"} and not rel.startswith("fixtures/home/sessions/"):
        return "key and certificate files are never committed"
    return None


def find_cargo():
    c = shutil.which("cargo")
    if c:
        return c
    home = Path.home() / ".cargo" / "bin" / ("cargo.exe" if os.name == "nt" else "cargo")
    return str(home) if home.exists() else None


def find_pnpm():
    if os.name == "nt":
        for name in ("pnpm.cmd", "pnpm.exe"):
            p = shutil.which(name)
            if p:
                return p
    return shutil.which("pnpm")


def main():
    scrub_env()
    name = git("config", "user.name").strip()
    email = git("config", "user.email").strip()
    branch = git("rev-parse", "--abbrev-ref", "HEAD").strip()
    # Only the owner commits on main. Anyone else works on a branch and opens a pull request,
    # which GitHub's ruleset on main requires (Bash, 2026-12-15), so the identity rule is main's.
    if branch == "main" and (name, email) != IDENTITY:
        print(
            f"git identity is {name} <{email}>; on main only {IDENTITY[0]} <{IDENTITY[1]}> commits."
            " Make a branch (git switch -c <name>) and open a pull request."
        )
        return 1
    staged = staged_paths()
    if not staged:
        print("nothing staged")
        return 0
    bad = [(p, denied(p)) for p in staged if denied(p)]
    for p, why in bad:
        print(f"refused: {p}: {why}")
    if bad:
        return 1
    existing = [p for p in staged if (ROOT / p).is_file()]
    for script in ("scan.py", "check_headers.py", "slop_lint.py"):
        if run([PY, "-I", str(ROOT / "scripts" / script), *existing]) != 0:
            return 1
    skip_tests = os.environ.get("ORCA_PRECOMMIT_SKIP_TESTS") == "1"
    rust = [p for p in staged if p.endswith((".rs", "Cargo.toml", "Cargo.lock", "rust-toolchain.toml"))]
    py = [p for p in staged if p.endswith(".py")]
    front = [p for p in staged if p.startswith(("apps/", "packages/"))]
    if py and run([PY, "-m", "compileall", "-q", *py]) != 0:
        return 1
    lint_changed = any(p in ("scripts/slop_lint.py", "scripts/test_slop_lint.py") for p in staged)
    if lint_changed and run([PY, "-I", str(ROOT / "scripts" / "test_slop_lint.py")]) != 0:
        return 1
    # The fixture files are the reference encoding of the protocol. A fixture edited by hand, or a
    # source script changed without writing the files again, stops here.
    protocol = [p for p in staged if p.startswith(("crates/protocol/", "scripts/checks/"))]
    if protocol and run([PY, "-I", str(ROOT / "scripts" / "checks" / "protocol_fixtures.py")]) != 0:
        return 1
    if rust:
        cargo = find_cargo()
        if not cargo:
            print("cargo not found; install the Rust toolchain before committing Rust changes")
            return 1
        if run([cargo, "fmt", "--all", "--check"]) != 0:
            return 1
        if not skip_tests:
            if run([cargo, "clippy", "--workspace", "--all-targets", "--quiet", "--", "-D", "warnings"]) != 0:
                return 1
            # Tests that need the network or a running player are marked #[ignore] and stay out of the
            # default run, so this step is quick and works offline.
            if run([cargo, "test", "--workspace", "--all-targets", "--quiet"]) != 0:
                return 1
            if os.environ.get("ORCA_PRECOMMIT_FULL") == "1":
                if run([cargo, "test", "--workspace", "--doc", "--quiet"]) != 0:
                    return 1
                if run([cargo, "test", "--workspace", "--all-targets", "--quiet", "--", "--ignored"]) != 0:
                    return 1
    if front and not skip_tests and (ROOT / "apps" / "desktop" / "package.json").is_file():
        pnpm = find_pnpm()
        if not pnpm:
            print("pnpm not found; install it before committing frontend changes")
            return 1
        if not (ROOT / "apps" / "desktop" / "node_modules").is_dir():
            print("apps/desktop/node_modules missing; run pnpm install first")
            return 1
        # Types first: a page that does not type-check has no business running its tests.
        if run([pnpm, "-C", "apps/desktop", "check"]) != 0:
            return 1
        if run([pnpm, "-C", "apps/desktop", "test"]) != 0:
            return 1
    print("pre-commit: ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
