# <wtl> project: orca | file: scripts/probes/session-watch.ps1 | author: watchthelight </wtl>
<#
Watch the audio sessions of one program and print every session that appears or goes and every
change of its volume, mute or state, with the time of day in UTC to the millisecond. It reads only: nothing is
set, nothing is played. Made to see what TIDAL 2.48 does to TIDALPlayer's sessions when a track
loads (the loud start, 2026-12-15).

  powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/probes/session-watch.ps1 -ProcessName TIDALPlayer -Seconds 600
#>
param(
    [Parameter(Mandatory = $true)][string]$ProcessName,
    [int]$Seconds = 60,
    [int]$EveryMs = 10
)

Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;

namespace OrcaAudio {
    [ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class MMDeviceEnumerator { }

    [Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IMMDeviceEnumerator {
        [PreserveSig] int EnumAudioEndpoints(int dataFlow, int stateMask, out IMMDeviceCollection devices);
        [PreserveSig] int GetDefaultAudioEndpoint(int dataFlow, int role, out IMMDevice device);
    }
    [Guid("0BD7A1BE-7A1A-44DB-8397-CC5392387B5E"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IMMDeviceCollection {
        [PreserveSig] int GetCount(out int count);
        [PreserveSig] int Item(int index, out IMMDevice device);
    }
    [Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IMMDevice {
        [PreserveSig] int Activate(ref Guid iid, int clsCtx, IntPtr activationParams, [MarshalAs(UnmanagedType.IUnknown)] out object iface);
        [PreserveSig] int OpenPropertyStore(int access, out IntPtr store);
        [PreserveSig] int GetId([MarshalAs(UnmanagedType.LPWStr)] out string id);
    }
    [Guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IAudioSessionManager2 {
        int GetAudioSessionControl();
        int GetSimpleAudioVolume();
        [PreserveSig] int GetSessionEnumerator(out IAudioSessionEnumerator sessions);
    }
    [Guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IAudioSessionEnumerator {
        [PreserveSig] int GetCount(out int count);
        [PreserveSig] int GetSession(int index, out IAudioSessionControl2 session);
    }
    [Guid("BFB7FF88-7239-4FC9-8FA2-07C950BE9C6D"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IAudioSessionControl2 {
        [PreserveSig] int GetState(out int state);
        [PreserveSig] int GetDisplayName([MarshalAs(UnmanagedType.LPWStr)] out string name);
        [PreserveSig] int SetDisplayName([MarshalAs(UnmanagedType.LPWStr)] string value, ref Guid context);
        [PreserveSig] int GetIconPath([MarshalAs(UnmanagedType.LPWStr)] out string path);
        [PreserveSig] int SetIconPath([MarshalAs(UnmanagedType.LPWStr)] string value, ref Guid context);
        [PreserveSig] int GetGroupingParam(out Guid param);
        [PreserveSig] int SetGroupingParam(ref Guid param, ref Guid context);
        [PreserveSig] int RegisterAudioSessionNotification(IntPtr notifications);
        [PreserveSig] int UnregisterAudioSessionNotification(IntPtr notifications);
        [PreserveSig] int GetSessionIdentifier([MarshalAs(UnmanagedType.LPWStr)] out string id);
        [PreserveSig] int GetSessionInstanceIdentifier([MarshalAs(UnmanagedType.LPWStr)] out string id);
        [PreserveSig] int GetProcessId(out uint pid);
        [PreserveSig] int IsSystemSoundsSession();
        [PreserveSig] int SetDuckingPreference(bool optOut);
    }
    [Guid("87CE5498-68D6-44E5-9215-6DA47EF883D8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface ISimpleAudioVolume {
        [PreserveSig] int SetMasterVolume(float level, ref Guid context);
        [PreserveSig] int GetMasterVolume(out float level);
        [PreserveSig] int SetMute(bool mute, ref Guid context);
        [PreserveSig] int GetMute(out bool mute);
    }

    public static class Watch {
        public static List<string> Look(string processName) {
            var rows = new List<string>();
            var enumerator = (IMMDeviceEnumerator)(new MMDeviceEnumerator());
            IMMDeviceCollection all; int n;
            if (enumerator.EnumAudioEndpoints(0, 1, out all) != 0 || all.GetCount(out n) != 0) return rows;
            for (int d = 0; d < n; d++) {
                IMMDevice device; if (all.Item(d, out device) != 0) continue;
                Guid iid = typeof(IAudioSessionManager2).GUID; object o;
                if (device.Activate(ref iid, 23, IntPtr.Zero, out o) != 0) continue;
                IAudioSessionEnumerator sessions;
                if (((IAudioSessionManager2)o).GetSessionEnumerator(out sessions) != 0) continue;
                int count; sessions.GetCount(out count);
                for (int i = 0; i < count; i++) {
                    IAudioSessionControl2 control;
                    if (sessions.GetSession(i, out control) != 0) continue;
                    uint pid; control.GetProcessId(out pid);
                    string name;
                    try { name = Process.GetProcessById((int)pid).ProcessName; } catch { continue; }
                    if (!name.Equals(processName, StringComparison.OrdinalIgnoreCase)) continue;
                    string instance; control.GetSessionInstanceIdentifier(out instance);
                    int state; control.GetState(out state);
                    var vol = (ISimpleAudioVolume)control;
                    float level; bool muted;
                    vol.GetMasterVolume(out level); vol.GetMute(out muted);
                    int tail = instance == null ? 0 : Math.Max(0, instance.Length - 8);
                    string key = "d" + d + " pid " + pid + " #" + (instance == null ? "?" : instance.Substring(tail));
                    rows.Add(key + "|" + (state == 1 ? "active" : (state == 0 ? "inactive" : "expired")) + string.Format(" volume={0:0.000} muted={1}", level, muted));
                }
            }
            return rows;
        }
    }
}
'@

$watch = [Diagnostics.Stopwatch]::StartNew()
$last = @{}
while ($watch.ElapsedMilliseconds -lt $Seconds * 1000) {
    $now = @{}
    foreach ($row in [OrcaAudio.Watch]::Look($ProcessName)) {
        $key, $value = $row.Split('|', 2)
        $now[$key] = $value
        if (-not $last.ContainsKey($key)) {
            "{0} new  {1} {2}" -f (Get-Date).ToUniversalTime().ToString('HH:mm:ss.fff'), $key, $value
        } elseif ($last[$key] -ne $value) {
            "{0} now  {1} {2}" -f (Get-Date).ToUniversalTime().ToString('HH:mm:ss.fff'), $key, $value
        }
    }
    foreach ($key in $last.Keys) {
        if (-not $now.ContainsKey($key)) { "{0} gone {1}" -f (Get-Date).ToUniversalTime().ToString('HH:mm:ss.fff'), $key }
    }
    $last = $now
    Start-Sleep -Milliseconds $EveryMs
}
"done after {0} ms" -f $watch.ElapsedMilliseconds
