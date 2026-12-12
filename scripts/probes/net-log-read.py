# <wtl> project: orca | file: scripts/probes/net-log-read.py | author: watchthelight </wtl>
"""Says what a WebView's browser asked the network for, from its own net log.

A debug build of Orca writes that log when it is started with ORCA_DEV_NET_LOG=<file>
(apps/desktop/src-tauri/src/lib.rs). The log is Chromium's: every request the browser makes,
the pages' and its own, and every socket it opens.

    python scripts/probes/net-log-read.py <net log> [--paths] [--skip <host:port>]

Three lists come out:

- requests: time of the first one in seconds, how many, how many of them were written to a
  connection, method, address, and the errors they ended with. A request that was not sent
  either failed before that or was answered from the browser's cache.
- names the browser resolved, with the time of the first lookup
- sockets by far end: how many, the bytes that went each way, how many of the sent bytes were
  the content of a TLS connection (a request can only be among those), and the errors. TCP and
  UDP sockets are both listed. A browser also talks https over UDP (QUIC), so the UDP ones
  count just as much.
- one last line with the bytes that went to far ends other than this computer

A UDP socket with no bytes is not traffic. Connecting one sends nothing. The browser does it to
ask the system whether it has a route to an address, for IPv6 before most name lookups.

The log covers the browser's network stack and nothing else. A connection that a browser process
makes without that stack is not in it. The WebView2 runtime makes one such
(docs/evidence/network/README.md), and scripts/probes/net-surface.ps1 is the probe that sees it.

A request is listed when the browser's network stack started on it. What a WebView hands to its
program without a socket, like Orca's pages and the page's questions to the shell, is not.

What is left out on purpose: query strings, headers and bodies, which the log holds in part, and
socket addresses, which are put into a class (loopback, private, other). A path is cut at 60
characters unless --paths is given. --skip leaves one host out of the requests, for the server a
debug build loads its pages from.

The log itself can name every address the browser of that profile asked for. It is not for the
repository.
"""

import ipaddress
import json
import sys
from collections import OrderedDict
from urllib.parse import urlsplit


def load(path):
    text = open(path, encoding="utf-8", errors="replace").read()
    try:
        return json.loads(text)
    except json.JSONDecodeError:
        # A browser that was stopped leaves the list of events open.
        return json.loads(text.rstrip().rstrip(",") + "]}")


# The events that count the bytes of a TCP and of a UDP socket.
BYTES = ("SOCKET_BYTES_SENT", "SOCKET_BYTES_RECEIVED", "UDP_BYTES_SENT", "UDP_BYTES_RECEIVED")


def far_end(text):
    """'[::1]:80' or '192.0.2.1:443' as (class, port)."""
    host, _, port = text.rpartition(":")
    try:
        address = ipaddress.ip_address(host.strip("[]"))
    except ValueError:
        return "unreadable", port
    if address.is_loopback:
        return "loopback", port
    if address.is_private or address.is_link_local:
        return "private", port
    return "other", port


def main():
    arguments = sys.argv[1:]
    skip = set()
    while "--skip" in arguments:
        at = arguments.index("--skip")
        skip.add(arguments[at + 1])
        del arguments[at : at + 2]
    full_paths = "--paths" in arguments
    files = [argument for argument in arguments if not argument.startswith("--")]
    if len(files) != 1:
        sys.exit(__doc__)

    log = load(files[0])
    types = {number: name for name, number in log["constants"]["logEventTypes"].items()}
    events = log["events"]
    if not events:
        print("no events")
        return
    first = min(int(event["time"]) for event in events)
    last = max(int(event["time"]) for event in events)

    errors = {number: name for name, number in log["constants"].get("netError", {}).items()}
    requests = OrderedDict()
    asked = {}
    resolved = OrderedDict()
    sockets = {}
    for event in events:
        name = types.get(event["type"], "?")
        params = event.get("params") or {}
        at = (int(event["time"]) - first) / 1000
        source = event["source"]["id"]
        failure = params.get("net_error")
        failure = errors.get(failure, str(failure)) if isinstance(failure, int) and failure else None
        if name == "URL_REQUEST_START_JOB" and "url" in params:
            url = urlsplit(params["url"])
            if url.netloc in skip:
                continue
            key = (params.get("method", "?"), url.scheme, url.netloc, url.path)
            requests.setdefault(key, {"times": [], "errors": {}, "sent": set()})["times"].append(at)
            asked[source] = key
        elif name.startswith("HTTP_TRANSACTION_") and "SEND_REQUEST" in name and source in asked:
            requests[asked[source]]["sent"].add(source)
        elif name.startswith("HOST_RESOLVER") and "host" in params:
            resolved.setdefault(str(params["host"]), at)
        elif name in ("TCP_CONNECT_ATTEMPT", "UDP_CONNECT") and "address" in params:
            sockets.setdefault(
                source, {"end": None, "at": at, "sent": 0, "received": 0, "tls": 0, "errors": {}}
            )
            over = "UDP" if name == "UDP_CONNECT" else "TCP"
            sockets[source]["end"] = (*far_end(params["address"]), over)
        elif name in BYTES and source in sockets:
            way = "sent" if name.endswith("SENT") else "received"
            sockets[source][way] += int(params.get("byte_count", 0))
        elif name == "SSL_SOCKET_BYTES_SENT" and source in sockets:
            sockets[source]["tls"] += int(params.get("byte_count", 0))
        if failure is not None:
            if source in asked:
                seen = requests[asked[source]]["errors"]
                seen[failure] = seen.get(failure, 0) + 1
            elif source in sockets:
                seen = sockets[source]["errors"]
                seen[failure] = seen.get(failure, 0) + 1

    def told(seen):
        return "; ".join(f"{name} x{count}" for name, count in seen.items())

    print(f"events: {len(events)} | span: {(last - first) / 1000:.1f} s")
    print("requests (first at s, count, of them sent, method, address without query, errors)")
    for (method, scheme, host, path), request in requests.items():
        shown = path if full_paths or len(path) <= 60 else path[:60] + "..."
        times = request["times"]
        sent = f"sent {len(request['sent'])}"
        ended = f"  [{told(request['errors'])}]" if request["errors"] else ""
        print(f"  {times[0]:7.1f}  x{len(times):<3} {sent:8} {method:5} {scheme}://{host}{shown}{ended}")
    if not requests:
        print("  none")
    print("names resolved (first at s)")
    for host, at in resolved.items():
        print(f"  {at:7.1f}  {host}")
    if not resolved:
        print("  none")
    print("sockets by far end (first at s, count, bytes sent, of them inside TLS, received, errors)")
    by_end = OrderedDict()
    for socket in sorted(sockets.values(), key=lambda one: one["at"]):
        if socket["end"] is None:
            continue
        entry = by_end.setdefault(
            socket["end"],
            {"at": socket["at"], "count": 0, "sent": 0, "received": 0, "tls": 0, "errors": {}},
        )
        entry["count"] += 1
        for way in ("sent", "received", "tls"):
            entry[way] += socket[way]
        for name, count in socket["errors"].items():
            entry["errors"][name] = entry["errors"].get(name, 0) + count
    beyond = 0
    for (kind, port, over), entry in by_end.items():
        ended = f"  [{told(entry['errors'])}]" if entry["errors"] else ""
        if over == "UDP":
            counted = f"{entry['sent']} sent, {entry['received']} received"
        else:
            counted = f"{entry['sent']} sent, {entry['tls']} inside TLS, {entry['received']} received"
        where = f"{kind} port {port}" + (" over UDP" if over == "UDP" else "")
        print(f"  {entry['at']:7.1f}  x{entry['count']:<3} {where}: {counted}{ended}")
        if kind != "loopback":
            beyond += entry["sent"]
    if not by_end:
        print("  none")
    print(f"sent to far ends other than this computer: {beyond} bytes")


if __name__ == "__main__":
    main()
