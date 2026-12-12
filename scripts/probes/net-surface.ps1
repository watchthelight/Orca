# <wtl> project: orca | file: scripts/probes/net-surface.ps1 | author: watchthelight </wtl>
<#
Lists the sockets a program and its child processes hold while they run: the TCP ports they listen
on, the UDP ports they have bound, and the remote ends of their TCP connections. It reads the
system's socket tables (GetExtendedTcpTable, GetExtendedUdpTable) many times a second. That needs
no administrator rights and captures no traffic. A connection on a port the process listens on
counts as accepted, every other one as made.

  powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/probes/net-surface.ps1 `
      -Root orca -Seconds 60 -Names dns.iroh.link,openapi.tidal.com -Out target/net/home.json

Start the program yourself, before or during the watch. Every process named <Root>.exe counts,
with everything it started. Copies of the program are numbered in the order they appear.

What this cannot see: where UDP packets go, because a UDP socket has no remote end in these
tables, and a TCP connection that opens and closes between two readings. UDP sockets that live
for less than -BriefMs are counted for each process and not listed one by one.

No address is written to -Out. The far end of a connection gets a name in one of two ways, and
"named_by" says which. "the names given": a host in -Names resolved to that address before the
watch. "the name cache": the system's name cache held the address when the connection was first
seen, and the name is the one that was asked for there. Such a name belongs to the address, not
to the program: when another program asked for a different name at the same address, both are
listed. A program that resolves names itself, as Orca's own networking does, leaves nothing in
that cache, which is what -Names is for. An address without a name is put into a class: loopback,
private, or "other" with a number. With -Addresses <file> the addresses behind the "other"
entries go into that file, for looking them up by hand. That file is not for the repository.
#>
param(
    [string]$Root = 'orca',
    [int]$Seconds = 60,
    [int]$IntervalMs = 20,
    [string[]]$Names = @(),
    [int]$BriefMs = 1000,
    [string]$Out = '',
    [string]$Addresses = ''
)

Add-Type -ReferencedAssemblies System.Management -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Management;
using System.Net;
using System.Runtime.InteropServices;
using System.Threading;

namespace OrcaNet {
    public class Seen {
        public string Process;
        public string Kind;
        public string Family;
        public string Local;
        public int LocalPort;
        public string Remote;
        public int RemotePort;
        public long FirstMs;
        public long LastMs;
        public int Readings;
        public bool Established;
    }

    public static class Tables {
        public static int Readings;
        public static int ReadingsWithRoot;

        [DllImport("iphlpapi.dll")]
        static extern uint GetExtendedTcpTable(IntPtr table, ref int size, bool order, int family, int kind, uint reserved);

        [DllImport("iphlpapi.dll")]
        static extern uint GetExtendedUdpTable(IntPtr table, ref int size, bool order, int family, int kind, uint reserved);

        [DllImport("kernel32.dll")]
        static extern IntPtr CreateToolhelp32Snapshot(uint flags, uint pid);

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
        static extern bool Process32FirstW(IntPtr snapshot, ref Entry entry);

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
        static extern bool Process32NextW(IntPtr snapshot, ref Entry entry);

        [DllImport("kernel32.dll")]
        static extern bool CloseHandle(IntPtr handle);

        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
        struct Entry {
            public uint size;
            public uint usage;
            public uint pid;
            public IntPtr heap;
            public uint module;
            public uint threads;
            public uint parent;
            public int priority;
            public uint flags;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)] public string exe;
        }

        // The names of the far ends, by address, read from the system's name cache.
        static readonly Dictionary<string, string> Named = new Dictionary<string, string>();
        static int Pending;

        public static string NameOf(string address) {
            lock (Named) {
                string name;
                return Named.TryGetValue(address, out name) ? name : "";
            }
        }

        // Asks the name cache once for each address, at the moment the address is first seen:
        // an entry there can be gone after a few seconds. Runs beside the watch, so that the
        // readings go on. The whole cache is read and only the rows for this address are kept.
        static void Ask(string address) {
            lock (Named) {
                if (Named.ContainsKey(address)) return;
                Named[address] = "";
            }
            Interlocked.Increment(ref Pending);
            ThreadPool.QueueUserWorkItem(delegate {
                try {
                    var rows = new List<string[]>();
                    using (var search = new ManagementObjectSearcher(
                        "root\\StandardCimv2", "SELECT Name, Data FROM MSFT_DNSClientCache")) {
                        foreach (ManagementObject row in search.Get()) {
                            rows.Add(new[] { Convert.ToString(row["Name"]), Convert.ToString(row["Data"]) });
                        }
                    }
                    var names = new SortedSet<string>(StringComparer.Ordinal);
                    foreach (var row in rows) {
                        if (row[1] != address) continue;
                        // An answer can be a chain of names. The one that was asked for is on top.
                        string at = row[0];
                        for (int step = 0; step < 8; step++) {
                            string above = null;
                            foreach (var other in rows) {
                                if (string.Equals(other[1], at, StringComparison.OrdinalIgnoreCase)
                                    && !string.Equals(other[0], at, StringComparison.OrdinalIgnoreCase)) {
                                    above = other[0];
                                    break;
                                }
                            }
                            if (above == null) break;
                            at = above;
                        }
                        names.Add(at.ToLowerInvariant());
                    }
                    lock (Named) Named[address] = string.Join(", ", names);
                } catch (Exception) {
                    // No name is not an error: the address keeps its class.
                } finally {
                    Interlocked.Decrement(ref Pending);
                }
            });
        }

        // The number each copy of the root program got, by process id, in order of appearance.
        static readonly Dictionary<uint, int> Copies = new Dictionary<uint, int>();

        // Every process of the tree under a root program, as "name [copy]".
        static Dictionary<uint, string> Tree(string root) {
            var parent = new Dictionary<uint, uint>();
            var name = new Dictionary<uint, string>();
            IntPtr snapshot = CreateToolhelp32Snapshot(2, 0);
            var entry = new Entry();
            entry.size = (uint)Marshal.SizeOf(typeof(Entry));
            if (Process32FirstW(snapshot, ref entry)) {
                do {
                    parent[entry.pid] = entry.parent;
                    name[entry.pid] = entry.exe;
                } while (Process32NextW(snapshot, ref entry));
            }
            CloseHandle(snapshot);

            var copy = new Dictionary<uint, int>();
            foreach (var process in name) {
                if (!string.Equals(process.Value, root + ".exe", StringComparison.OrdinalIgnoreCase)) continue;
                // A program that starts a copy of itself is one tree, not two.
                uint above;
                if (parent.TryGetValue(process.Key, out above) && name.ContainsKey(above)
                    && string.Equals(name[above], root + ".exe", StringComparison.OrdinalIgnoreCase)) continue;
                if (!Copies.ContainsKey(process.Key)) Copies[process.Key] = Copies.Count + 1;
                copy[process.Key] = Copies[process.Key];
            }
            bool grew = true;
            while (grew) {
                grew = false;
                foreach (var link in parent) {
                    if (copy.ContainsKey(link.Key) || !copy.ContainsKey(link.Value)) continue;
                    copy[link.Key] = copy[link.Value];
                    grew = true;
                    break;
                }
            }
            var tree = new Dictionary<uint, string>();
            foreach (var member in copy) tree[member.Key] = name[member.Key] + " [" + member.Value + "]";
            return tree;
        }

        static byte[] Table(bool tcp, int family) {
            int size = 0;
            int kind = tcp ? 5 : 1; // TCP_TABLE_OWNER_PID_ALL, UDP_TABLE_OWNER_PID
            if (tcp) GetExtendedTcpTable(IntPtr.Zero, ref size, false, family, kind, 0);
            else GetExtendedUdpTable(IntPtr.Zero, ref size, false, family, kind, 0);
            for (int attempt = 0; attempt < 4; attempt++) {
                size += 4096;
                int room = size;
                IntPtr buffer = Marshal.AllocHGlobal(room);
                try {
                    uint result = tcp
                        ? GetExtendedTcpTable(buffer, ref size, false, family, kind, 0)
                        : GetExtendedUdpTable(buffer, ref size, false, family, kind, 0);
                    if (result == 0) {
                        var bytes = new byte[room];
                        Marshal.Copy(buffer, bytes, 0, room);
                        return bytes;
                    }
                    if (result != 122) break; // anything but "buffer too small"
                } finally {
                    Marshal.FreeHGlobal(buffer);
                }
            }
            return new byte[4];
        }

        static int Port(byte[] bytes, int at) {
            return (bytes[at] << 8) | bytes[at + 1];
        }

        static string Address(byte[] bytes, int at, int length) {
            var part = new byte[length];
            Array.Copy(bytes, at, part, 0, length);
            return new IPAddress(part).ToString();
        }

        static Seen Note(Dictionary<string, Seen> seen, long now, string process, string kind, string family,
                         string local, int localPort, string remote, int remotePort) {
            // A connection the program makes has a port of its own each time, and so has the
            // other side of one it accepts. What counts is the far end, or the port it came in on.
            string key = process + "|" + kind + "|" + local + "|" + localPort;
            if (kind == "made") key = process + "|" + kind + "|" + remote + "|" + remotePort;
            if (kind == "accepted") key = process + "|" + kind + "|" + remote + "|" + localPort;
            Seen entry;
            if (!seen.TryGetValue(key, out entry)) {
                entry = new Seen();
                entry.Process = process;
                entry.Kind = kind;
                entry.Family = family;
                entry.Local = local;
                entry.LocalPort = localPort;
                entry.Remote = remote;
                entry.RemotePort = remotePort;
                entry.FirstMs = now;
                seen[key] = entry;
            }
            entry.LastMs = now;
            entry.Readings++;
            return entry;
        }

        static void Tcp(Dictionary<uint, string> tree, Dictionary<string, Seen> seen, long now, bool six) {
            byte[] table = Table(true, six ? 23 : 2);
            int rows = BitConverter.ToInt32(table, 0);
            int width = six ? 56 : 24;
            // The ports each process listens on in this reading: a connection on one of them
            // came in from outside the process.
            var open = new HashSet<string>();
            for (int row = 0; row < rows; row++) {
                int at = 4 + row * width;
                if (at + width > table.Length) break;
                if (BitConverter.ToInt32(table, at + (six ? 48 : 0)) != 2) continue;
                open.Add(BitConverter.ToUInt32(table, at + (six ? 52 : 20)) + ":" + Port(table, at + (six ? 20 : 8)));
            }
            for (int row = 0; row < rows; row++) {
                int at = 4 + row * width;
                if (at + width > table.Length) break;
                uint pid = BitConverter.ToUInt32(table, at + (six ? 52 : 20));
                string process;
                if (!tree.TryGetValue(pid, out process)) continue;
                int state = BitConverter.ToInt32(table, at + (six ? 48 : 0));
                string local = six ? Address(table, at, 16) : Address(table, at + 4, 4);
                int localPort = Port(table, at + (six ? 20 : 8));
                string remote = six ? Address(table, at + 24, 16) : Address(table, at + 12, 4);
                int remotePort = Port(table, at + (six ? 44 : 16));
                string family = six ? "v6" : "v4";
                if (state == 2) {
                    Note(seen, now, process, "listening", family, local, localPort, "", 0);
                } else if (remotePort != 0) {
                    string kind = open.Contains(pid + ":" + localPort) ? "accepted" : "made";
                    Seen entry = Note(seen, now, process, kind, family, local, localPort, remote, remotePort);
                    if (state == 5) entry.Established = true;
                    if (entry.Readings == 1 && !IPAddress.IsLoopback(IPAddress.Parse(remote))) Ask(remote);
                }
            }
        }

        static void Udp(Dictionary<uint, string> tree, Dictionary<string, Seen> seen, long now, bool six) {
            byte[] table = Table(false, six ? 23 : 2);
            int rows = BitConverter.ToInt32(table, 0);
            int width = six ? 28 : 12;
            for (int row = 0; row < rows; row++) {
                int at = 4 + row * width;
                if (at + width > table.Length) break;
                uint pid = BitConverter.ToUInt32(table, at + (six ? 24 : 8));
                string process;
                if (!tree.TryGetValue(pid, out process)) continue;
                string local = six ? Address(table, at, 16) : Address(table, at, 4);
                int localPort = Port(table, at + (six ? 20 : 4));
                Note(seen, now, process, "udp", six ? "v6" : "v4", local, localPort, "", 0);
            }
        }

        public static List<Seen> Watch(string root, int seconds, int intervalMs) {
            var seen = new Dictionary<string, Seen>();
            var clock = Stopwatch.StartNew();
            Readings = 0;
            ReadingsWithRoot = 0;
            while (clock.ElapsedMilliseconds < seconds * 1000L) {
                var tree = Tree(root);
                long now = clock.ElapsedMilliseconds;
                if (tree.Count > 0) {
                    ReadingsWithRoot++;
                    Tcp(tree, seen, now, false);
                    Tcp(tree, seen, now, true);
                    Udp(tree, seen, now, false);
                    Udp(tree, seen, now, true);
                }
                Readings++;
                Thread.Sleep(intervalMs);
            }
            for (int wait = 0; wait < 100 && Pending > 0; wait++) Thread.Sleep(50);
            return new List<Seen>(seen.Values);
        }
    }
}
'@

function Get-AddressClass([string]$Text) {
    $address = [System.Net.IPAddress]::Parse($Text)
    if ($address.Equals([System.Net.IPAddress]::Any) -or $address.Equals([System.Net.IPAddress]::IPv6Any)) {
        return 'any'
    }
    if ([System.Net.IPAddress]::IsLoopback($address)) { return 'loopback' }
    $bytes = $address.GetAddressBytes()
    if ($bytes.Length -eq 4) {
        $ten = $bytes[0] -eq 10
        $home172 = $bytes[0] -eq 172 -and $bytes[1] -ge 16 -and $bytes[1] -le 31
        $home192 = $bytes[0] -eq 192 -and $bytes[1] -eq 168
        $link = $bytes[0] -eq 169 -and $bytes[1] -eq 254
        if ($ten -or $home172 -or $home192 -or $link) { return 'private' }
    } elseif ($address.IsIPv6LinkLocal -or $address.IsIPv6SiteLocal -or (($bytes[0] -band 0xfe) -eq 0xfc)) {
        return 'private'
    }
    return 'other'
}

# With -File a list arrives as one text with commas in it.
$Names = @($Names | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() } | Where-Object { $_ })

# Which host each address belongs to, asked of the system's resolver before the watch.
$hostOf = @{}
$resolved = @()
foreach ($name in $Names) {
    $count = 0
    try {
        foreach ($address in [System.Net.Dns]::GetHostAddresses($name)) {
            $hostOf[$address.ToString()] = $name
            $count++
        }
    } catch {
        $count = 0
    }
    $resolved += [ordered]@{ name = $name; addresses = $count }
}

$taken = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
$seen = [OrcaNet.Tables]::Watch($Root, $Seconds, $IntervalMs)

$others = @{}
$listening = @()
$udp = @()
$brief = [ordered]@{}
$made = @()
$accepted = @()
foreach ($entry in ($seen | Sort-Object FirstMs, Process, LocalPort, RemotePort)) {
    if ($entry.Kind -eq 'made' -or $entry.Kind -eq 'accepted') {
        $far = $hostOf[$entry.Remote]
        $by = ''
        if ($far) {
            $by = 'the names given'
        } else {
            $far = [OrcaNet.Tables]::NameOf($entry.Remote)
            if ($far) { $by = 'the name cache' }
        }
        if (-not $far) {
            $far = Get-AddressClass $entry.Remote
            if ($far -eq 'other') {
                if (-not $others.ContainsKey($entry.Remote)) { $others[$entry.Remote] = "other $($others.Count + 1)" }
                $far = $others[$entry.Remote]
            }
        }
        if ($entry.Kind -eq 'made') {
            $made += [ordered]@{
                process = $entry.Process; to = $far; named_by = $by; port = $entry.RemotePort
                family = $entry.Family; established = $entry.Established
                first_ms = $entry.FirstMs; last_ms = $entry.LastMs; readings = $entry.Readings
            }
        } else {
            $accepted += [ordered]@{
                process = $entry.Process; from = $far; named_by = $by; on_port = $entry.LocalPort
                family = $entry.Family
                first_ms = $entry.FirstMs; last_ms = $entry.LastMs; readings = $entry.Readings
            }
        }
        continue
    }
    $bind = Get-AddressClass $entry.Local
    if ($bind -eq 'private' -or $bind -eq 'other') { $bind = 'one interface' }
    $row = [ordered]@{
        process = $entry.Process; bind = $bind; family = $entry.Family; port = $entry.LocalPort
        first_ms = $entry.FirstMs; last_ms = $entry.LastMs
    }
    if ($entry.Kind -eq 'listening') {
        $listening += $row
    } elseif (($entry.LastMs - $entry.FirstMs) -ge $BriefMs) {
        $udp += $row
    } else {
        # A socket that lives for a moment, as one name lookup does. Counted, not listed.
        $key = "$($entry.Process)|$bind|$($entry.Family)"
        if (-not $brief.Contains($key)) {
            $brief[$key] = [ordered]@{
                process = $entry.Process; bind = $bind; family = $entry.Family; sockets = 0; longest_ms = 0
            }
        }
        $brief[$key].sockets++
        $brief[$key].longest_ms = [Math]::Max($brief[$key].longest_ms, $entry.LastMs - $entry.FirstMs)
    }
}

$record = [ordered]@{
    taken = $taken
    root = "$Root.exe"
    watched_s = $Seconds
    interval_ms = $IntervalMs
    readings = [OrcaNet.Tables]::Readings
    readings_with_root = [OrcaNet.Tables]::ReadingsWithRoot
    names = $resolved
    listening = $listening
    accepted = $accepted
    made = $made
    udp = $udp
    udp_brief_under_ms = $BriefMs
    udp_brief = @($brief.Values)
}
$json = ($record | ConvertTo-Json -Depth 6) -replace "`r`n", "`n"
$plain = New-Object System.Text.UTF8Encoding($false)
if ($Out) {
    $folder = Split-Path -Parent $Out
    if ($folder -and -not (Test-Path $folder)) { New-Item -ItemType Directory -Force $folder | Out-Null }
    [System.IO.File]::WriteAllText((Join-Path (Get-Location) $Out), $json + "`n", $plain)
} else {
    $json
}
if ($Addresses -and $others.Count -gt 0) {
    $lines = $others.GetEnumerator() | Sort-Object Value | ForEach-Object { "$($_.Value)`t$($_.Key)" }
    [System.IO.File]::WriteAllLines($Addresses, [string[]]$lines, $plain)
}
