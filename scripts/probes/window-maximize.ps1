# <wtl> project: orca | file: scripts/probes/window-maximize.ps1 | author: watchthelight </wtl>
<#
Maximize the main window of every running process started from one program file, the way the
title bar's maximize button does (ShowWindow with SW_MAXIMIZE). Used by the design captures to
see Orca maximized on the display its window is on.

  powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/probes/window-maximize.ps1 -Path target/debug/orca.exe

Only processes whose program file is exactly -Path are touched, so an installed or a portable
copy of Orca that runs from another place is left alone. Only visible top-level windows at
least 300 pixels wide are maximized: the splash and the runtime's helper windows are smaller.
#>
param(
    [Parameter(Mandatory = $true)][string]$Path,
    [int]$WaitMs = 0
)

Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;

public static class OrcaMaximize {
    delegate bool EnumProc(IntPtr hwnd, IntPtr lParam);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc proc, IntPtr lParam);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
    [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr hwnd, int command);
    [StructLayout(LayoutKind.Sequential)] struct RECT { public int Left, Top, Right, Bottom; }

    public static int Maximize(HashSet<uint> pids) {
        int done = 0;
        EnumWindows((hwnd, l) => {
            uint pid;
            GetWindowThreadProcessId(hwnd, out pid);
            if (!pids.Contains(pid) || !IsWindowVisible(hwnd)) return true;
            RECT r;
            if (!GetWindowRect(hwnd, out r) || r.Right - r.Left < 300) return true;
            ShowWindow(hwnd, 3);
            done++;
            return true;
        }, IntPtr.Zero);
        return done;
    }
}
'@

if ($WaitMs -gt 0) { Start-Sleep -Milliseconds $WaitMs }
$full = (Resolve-Path $Path).Path
$pids = New-Object 'System.Collections.Generic.HashSet[uint32]'
Get-Process | Where-Object { $_.Path -eq $full } | ForEach-Object { [void]$pids.Add([uint32]$_.Id) }
if ($pids.Count -eq 0) { "no process runs from $full"; exit 1 }
"maximized $([OrcaMaximize]::Maximize($pids)) window(s) of $($pids.Count) process(es)"
