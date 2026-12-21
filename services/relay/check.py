# <wtl> project: orca | file: services/relay/check.py | author: watchthelight </wtl>
"""Run two isolated WSS relay servers for Orca's transport tests. No system CA changes."""
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def run(*args, **kwargs):
    subprocess.run(args, check=True, cwd=ROOT, **kwargs)


def certificate(folder):
    openssl = shutil.which("openssl") or r"C:\Program Files\Git\usr\bin\openssl.exe"
    def issue(*args):
        run(openssl, *args, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)

    issue("req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256",
          "-nodes", "-days", "1", "-subj", "/CN=Orca local test CA",
          "-addext", "basicConstraints=critical,CA:TRUE", "-keyout", folder/"ca.key", "-out", folder/"ca.pem")
    issue("x509", "-in", folder/"ca.pem", "-outform", "DER", "-out", folder/"ca.der")
    issue("req", "-new", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256",
          "-nodes", "-subj", "/CN=127.0.0.1", "-keyout", folder/"privkey.pem", "-out", folder/"req")
    (folder/"ext").write_text("subjectAltName=IP:127.0.0.1\nbasicConstraints=CA:FALSE\nextendedKeyUsage=serverAuth\n")
    issue("x509", "-req", "-in", folder/"req", "-CA", folder/"ca.pem", "-CAkey", folder/"ca.key",
          "-CAcreateserial", "-days", "1", "-extfile", folder/"ext", "-out", folder/"fullchain.pem")


def configure(folder, port):
    config = (HERE/"relay.toml").read_text()
    config = config.replace("use1.relay.watchthelight.org", f"127.0.0.1:{port}")
    config = config.replace("0.0.0.0:443", f"127.0.0.1:{port}").replace("0.0.0.0:7842", "127.0.0.1:0")
    config = config.replace("127.0.0.1:3340", "127.0.0.1:0").replace("127.0.0.1:9090", "127.0.0.1:0")
    config = config.replace("/etc/orca-relay/", "")
    parsed = tomllib.loads(config)
    for section in (parsed, parsed["tls"]):
        for key, address in section.items():
            if key.endswith("_bind_addr") and not address.startswith("127.0.0.1:"):
                raise ValueError("test server must use loopback")
    (folder/f"{port}.toml").write_text(config)


def main():
    os.environ.pop("CC", None)
    suffix = ".exe" if os.name == "nt" else ""
    server = ROOT/"target"/"relay-server"/"debug"/("iroh-relay" + suffix)
    if len(sys.argv) > 1:
        server = Path(sys.argv[1]).resolve(strict=True)
    if not server.is_file():
        raise SystemExit("Build iroh-relay 1.7.0 first. See services/relay/README.md")
    with tempfile.TemporaryDirectory(prefix="orca-relay-") as tmp:
        folder = Path(tmp)
        certificate(folder)
        with socket.socket() as first, socket.socket() as second:
            ports = []
            for sock in (first, second):
                sock.bind(("127.0.0.1", 0))
                port = sock.getsockname()[1]
                ports.append(str(port))
                configure(folder, port)
        env = dict(os.environ, ORCA_TEST_RELAY_DIR=tmp, ORCA_TEST_RELAY_BIN=str(server),
                   ORCA_TEST_RELAY_PORTS=",".join(ports))
        run("cargo", "test", "--locked", "-p", "orca-transport", "--features", "relay-tests",
            "--lib", "private_relay::",
            "--", "--ignored", "--test-threads=1", "--nocapture", env=env)


if __name__ == "__main__":
    main()
