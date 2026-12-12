# <wtl> project: orca | file: scripts/probes/app-audio.ps1 | author: watchthelight </wtl>
<#
Read or set the per-application volume and mute of a running player through the Windows Core Audio
session API (the same sliders the volume mixer shows). GSMTC has no volume control, so this is how
Orca can offer a local volume and silence a player while it cues a track.

  powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/probes/app-audio.ps1 -ProcessName TIDAL
  ... -ProcessName TIDAL -Mute on
  ... -ProcessName Spotify -Volume 0.5

Only sessions on the default playback device are listed. A player in WASAPI exclusive mode has no
session volume, so nothing here applies to it.
#>
param(
    [Parameter(Mandatory = $true)][string]$ProcessName,
    [ValidateSet('', 'on', 'off')][string]$Mute = '',
    [double]$Volume = -1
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
        int EnumAudioEndpoints();
        [PreserveSig] int GetDefaultAudioEndpoint(int dataFlow, int role, out IMMDevice device);
    }
    [Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IMMDevice {
        [PreserveSig] int Activate(ref Guid iid, int clsCtx, IntPtr activationParams, [MarshalAs(UnmanagedType.IUnknown)] out object iface);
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

    public static class Sessions {
        // mute: -1 leave, 0 off, 1 on. volume: below zero leaves it alone.
        public static List<string> Apply(string processName, int mute, float volume) {
            var lines = new List<string>();
            var enumerator = (IMMDeviceEnumerator)(new MMDeviceEnumerator());
            IMMDevice device;
            if (enumerator.GetDefaultAudioEndpoint(0, 1, out device) != 0) { lines.Add("no default playback device"); return lines; }
            Guid iid = typeof(IAudioSessionManager2).GUID;
            object o;
            device.Activate(ref iid, 23, IntPtr.Zero, out o);
            var manager = (IAudioSessionManager2)o;
            IAudioSessionEnumerator sessions;
            manager.GetSessionEnumerator(out sessions);
            int count;
            sessions.GetCount(out count);
            Guid context = Guid.Empty;
            for (int i = 0; i < count; i++) {
                IAudioSessionControl2 control;
                if (sessions.GetSession(i, out control) != 0) continue;
                uint pid;
                control.GetProcessId(out pid);
                string name;
                try { name = Process.GetProcessById((int)pid).ProcessName; } catch { continue; }
                if (!name.Equals(processName, StringComparison.OrdinalIgnoreCase)) continue;
                int state;
                control.GetState(out state);
                var vol = (ISimpleAudioVolume)control;
                if (mute >= 0) vol.SetMute(mute == 1, ref context);
                if (volume >= 0) vol.SetMasterVolume(volume, ref context);
                float level; bool muted;
                vol.GetMasterVolume(out level);
                vol.GetMute(out muted);
                lines.Add(string.Format("pid={0} state={1} volume={2:0.00} muted={3}", pid, state == 1 ? "active" : (state == 0 ? "inactive" : "expired"), level, muted));
            }
            if (lines.Count == 0) lines.Add("no audio session for process '" + processName + "' on the default playback device");
            return lines;
        }
    }
}
'@

$m = -1
if ($Mute -eq 'on') { $m = 1 } elseif ($Mute -eq 'off') { $m = 0 }
[OrcaAudio.Sessions]::Apply($ProcessName, $m, [float]$Volume)
