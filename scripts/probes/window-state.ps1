# <wtl> project: orca | file: scripts/probes/window-state.ps1 | author: watchthelight </wtl>
#
# Says how Orca's main window stands, as Windows holds it: where it is and how large, in
# pixels of the display it is on, at which scale, whether it is on screen, minimized or
# maximized, whether it is kept above other windows, and whether its edge can be pulled.
#
# The window is the one titled "Orca" in the process that is named. Only that process is
# looked at, and nothing is sent to it: every call here reads.
#
#   powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/probes/window-state.ps1 -ProcessId 1234
#
# Prints one JSON object in plain ASCII:
#   found                         whether the process has such a window
#   x, y, width, height           the window's rectangle
#   client_width, client_height   the part the page draws in
#   dpi                           96 at 100 percent, 144 at 150 percent
#   visible, minimized, maximized
#   topmost                       kept above other windows
#   sizable                       has an edge that can be pulled
# The exit code is 0 when the window was found.
#
# Windows PowerShell 5.1.
param(
    [Parameter(Mandatory = $true)][int]$ProcessId
)

$ErrorActionPreference = "Stop"

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
using System.Text;

public static class OrcaWindowState
{
    delegate bool EnumProc(IntPtr hwnd, IntPtr lparam);

    [StructLayout(LayoutKind.Sequential)]
    public struct Rect { public int Left, Top, Right, Bottom; }

    [DllImport("user32.dll")]
    static extern bool EnumWindows(EnumProc proc, IntPtr lparam);
    [DllImport("user32.dll")]
    static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern int GetWindowTextW(IntPtr hwnd, StringBuilder text, int max);
    [DllImport("user32.dll")]
    static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")]
    static extern bool IsIconic(IntPtr hwnd);
    [DllImport("user32.dll")]
    static extern bool IsZoomed(IntPtr hwnd);
    [DllImport("user32.dll")]
    static extern bool GetWindowRect(IntPtr hwnd, out Rect rect);
    [DllImport("user32.dll")]
    static extern bool GetClientRect(IntPtr hwnd, out Rect rect);
    [DllImport("user32.dll")]
    static extern IntPtr GetWindowLongPtrW(IntPtr hwnd, int index);
    [DllImport("user32.dll")]
    static extern uint GetDpiForWindow(IntPtr hwnd);
    [DllImport("user32.dll")]
    static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);

    const int Style = -16;
    const int ExtendedStyle = -20;
    const long SizeBox = 0x00040000;
    const long TopMost = 0x00000008;

    /// The window titled "Orca" of the process: the one on screen if there is one, else the
    /// first. Zero when the process has none.
    static IntPtr Find(uint pid)
    {
        IntPtr shown = IntPtr.Zero;
        IntPtr any = IntPtr.Zero;
        EnumWindows((hwnd, unused) =>
        {
            uint owner;
            GetWindowThreadProcessId(hwnd, out owner);
            if (owner != pid) return true;
            StringBuilder title = new StringBuilder(64);
            GetWindowTextW(hwnd, title, title.Capacity);
            if (title.ToString() != "Orca") return true;
            if (any == IntPtr.Zero) any = hwnd;
            if (shown == IntPtr.Zero && IsWindowVisible(hwnd)) shown = hwnd;
            return true;
        }, IntPtr.Zero);
        return shown != IntPtr.Zero ? shown : any;
    }

    /// The facts as "name=value" pairs, or null when there is no window.
    public static string Read(uint pid)
    {
        // Per monitor, version 2: the rectangles are then in the pixels of the window's own
        // display and not scaled to this process's idea of the desktop.
        SetThreadDpiAwarenessContext(new IntPtr(-4));
        IntPtr hwnd = Find(pid);
        if (hwnd == IntPtr.Zero) return null;
        Rect outer, inner;
        GetWindowRect(hwnd, out outer);
        GetClientRect(hwnd, out inner);
        long style = GetWindowLongPtrW(hwnd, Style).ToInt64();
        long extended = GetWindowLongPtrW(hwnd, ExtendedStyle).ToInt64();
        return string.Join(";", new string[] {
            "x=" + outer.Left,
            "y=" + outer.Top,
            "width=" + (outer.Right - outer.Left),
            "height=" + (outer.Bottom - outer.Top),
            "client_width=" + (inner.Right - inner.Left),
            "client_height=" + (inner.Bottom - inner.Top),
            "dpi=" + GetDpiForWindow(hwnd),
            "visible=" + (IsWindowVisible(hwnd) ? 1 : 0),
            "minimized=" + (IsIconic(hwnd) ? 1 : 0),
            "maximized=" + (IsZoomed(hwnd) ? 1 : 0),
            "topmost=" + ((extended & TopMost) != 0 ? 1 : 0),
            "sizable=" + ((style & SizeBox) != 0 ? 1 : 0),
        });
    }
}
"@

$read = [OrcaWindowState]::Read([uint32]$ProcessId)
if ($null -eq $read) {
    [ordered]@{ found = $false } | ConvertTo-Json -Compress
    exit 1
}

$facts = [ordered]@{ found = $true }
$flags = @("visible", "minimized", "maximized", "topmost", "sizable")
foreach ($pair in $read.Split(";")) {
    $name, $value = $pair.Split("=")
    if ($flags -contains $name) { $facts[$name] = ($value -eq "1") }
    else { $facts[$name] = [int]$value }
}
$facts | ConvertTo-Json -Compress
exit 0
