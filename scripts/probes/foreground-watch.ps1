# <wtl> project: orca | file: scripts/probes/foreground-watch.ps1 | author: watchthelight </wtl>
# Writes down which window has the keyboard focus, every 15 ms, for a number of seconds: one
# line for every change, with the time since the start, the program the window belongs to and
# whether the window is minimized. At the end it lists the windows on show from the front to the
# back, for the programs named with -Order.
#
# It is how "a player Orca starts opens behind Orca" is measured: start it, press Open in Orca,
# and read whether the focus ever left Orca and where the player's window ended up.
#
#   powershell -NoProfile -File scripts/probes/foreground-watch.ps1 -Seconds 12 -Order orca,Spotify
#
# It reads only: window handles, the ids of the processes that own them and those processes'
# names. No window is moved, and no title or content of a window is read. Windows PowerShell 5.1.
param(
    [int]$Seconds = 12,
    [string[]]$Order = @()
)

Add-Type @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public static class OrcaFront {
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr window);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] public static extern int GetWindowTextLength(IntPtr window);
    [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr window, uint which);
    [DllImport("user32.dll")] public static extern IntPtr GetTopWindow(IntPtr parent);
    public static uint Pid(IntPtr window) { uint pid; GetWindowThreadProcessId(window, out pid); return pid; }
    // The top-level windows on show with a title and no owner, from the front to the back.
    public static List<IntPtr> FrontToBack() {
        var list = new List<IntPtr>();
        for (IntPtr at = GetTopWindow(IntPtr.Zero); at != IntPtr.Zero; at = GetWindow(at, 2)) {
            if (IsWindowVisible(at) && GetWindowTextLength(at) > 0 && GetWindow(at, 4) == IntPtr.Zero) list.Add(at);
        }
        return list;
    }
}
'@

$names = @{}
function Get-Name([uint32]$id) {
    if (-not $names.ContainsKey($id)) {
        $found = Get-Process -Id $id -ErrorAction SilentlyContinue
        $names[$id] = if ($found) { $found.ProcessName } else { "gone" }
    }
    $names[$id]
}

$clock = [System.Diagnostics.Stopwatch]::StartNew()
$last = [IntPtr]::Zero
$lastSmall = $null
while ($clock.Elapsed.TotalSeconds -lt $Seconds) {
    $now = [OrcaFront]::GetForegroundWindow()
    $small = [OrcaFront]::IsIconic($now)
    if ($now -ne $last -or $small -ne $lastSmall) {
        $name = if ($now -eq [IntPtr]::Zero) { "none" } else { Get-Name ([OrcaFront]::Pid($now)) }
        "{0,6} ms  focus {1} (window {2}{3})" -f [int]$clock.Elapsed.TotalMilliseconds, $name, $now, $(if ($small) { ", minimized" } else { "" })
        $last = $now
        $lastSmall = $small
    }
    Start-Sleep -Milliseconds 15
}

# Started with -File, a list arrives as one text with commas in it.
$Order = @($Order | ForEach-Object { $_ -split ',' } | Where-Object { $_ -ne '' })
if ($Order.Count -gt 0) {
    $place = 0
    foreach ($window in [OrcaFront]::FrontToBack()) {
        $place += 1
        $name = Get-Name ([OrcaFront]::Pid($window))
        if ($Order | Where-Object { $name -like "$_*" }) {
            "order {0,3}: {1} (window {2}{3})" -f $place, $name, $window, $(if ([OrcaFront]::IsIconic($window)) { ", minimized" } else { "" })
        }
    }
}
