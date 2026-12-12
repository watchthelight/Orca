# <wtl> project: orca | file: scripts/probes/tray-menu.ps1 | author: watchthelight </wtl>
#
# Reads the menu of Orca's tray icon as Windows holds it, and can choose one of its entries.
#
# The icon belongs to a hidden window of the program (class tray_icon_app, from the tray-icon
# crate). This posts that window the message Windows sends it for a right click on the icon,
# so the program opens its menu the way it does for a person. The open menu is read with the
# menu calls of user32 and closed again. To choose an entry, this posts the command Windows
# posts when a person clicks that entry, so everything from the menu event on is the
# program's own path. An entry that is greyed out is never chosen: Windows would not let a
# person choose it either.
#
# The menu is on screen at the pointer for a moment, and the program takes the foreground to
# show it, as it does for a person. Only the process that is named is looked at. It is sent
# window messages and nothing else: no code is put into it.
#
#   powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/probes/tray-menu.ps1 -ProcessId 1234
#   powershell.exe ... -File scripts/probes/tray-menu.ps1 -ProcessId 1234 -Choose "Pause"
#
# Prints one JSON object in plain ASCII: whether the icon's window was found, whether the menu
# opened, the entries from top to bottom (text and enabled, or separator), and the text of the
# entry that was chosen. In a text, "&&" stands for one "&" on screen. The exit code is 0 when
# the menu was read and, with -Choose, the entry was there and enabled.
#
# Windows PowerShell 5.1.
param(
    [Parameter(Mandatory = $true)][int]$ProcessId,
    [string]$Choose = "",
    [int]$PatienceMs = 3000
)

$ErrorActionPreference = "Stop"

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
using System.Text;

public static class OrcaTrayMenu
{
    delegate bool EnumProc(IntPtr hwnd, IntPtr lparam);

    [DllImport("user32.dll")]
    static extern bool EnumWindows(EnumProc proc, IntPtr lparam);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern int GetClassNameW(IntPtr hwnd, StringBuilder name, int max);
    [DllImport("user32.dll")]
    static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")]
    static extern bool PostMessageW(IntPtr hwnd, uint message, IntPtr wparam, IntPtr lparam);
    [DllImport("user32.dll")]
    static extern IntPtr SendMessageTimeoutW(
        IntPtr hwnd, uint message, IntPtr wparam, IntPtr lparam, uint flags, uint ms, out IntPtr result);
    [DllImport("user32.dll")]
    static extern int GetMenuItemCount(IntPtr menu);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern int GetMenuStringW(IntPtr menu, uint item, StringBuilder text, int max, uint flags);
    [DllImport("user32.dll")]
    static extern uint GetMenuState(IntPtr menu, uint item, uint flags);
    [DllImport("user32.dll")]
    static extern uint GetMenuItemID(IntPtr menu, int position);

    const uint ByPosition = 0x400;

    /// The first top-level window of the process with that class, or zero.
    public static IntPtr Find(uint pid, string wanted)
    {
        IntPtr found = IntPtr.Zero;
        EnumWindows((hwnd, unused) =>
        {
            uint owner;
            GetWindowThreadProcessId(hwnd, out owner);
            if (owner != pid) return true;
            StringBuilder name = new StringBuilder(256);
            GetClassNameW(hwnd, name, name.Capacity);
            if (name.ToString() != wanted) return true;
            found = hwnd;
            return false;
        }, IntPtr.Zero);
        return found;
    }

    public static bool Post(IntPtr hwnd, uint message, long wparam, long lparam)
    {
        return PostMessageW(hwnd, message, new IntPtr(wparam), new IntPtr(lparam));
    }

    /// The menu an open menu window shows (MN_GETHMENU), or zero.
    public static IntPtr MenuOf(IntPtr popup)
    {
        IntPtr menu;
        IntPtr answered = SendMessageTimeoutW(popup, 0x01E1, IntPtr.Zero, IntPtr.Zero, 2, 2000, out menu);
        return answered == IntPtr.Zero ? IntPtr.Zero : menu;
    }

    public static int Count(IntPtr menu) { return GetMenuItemCount(menu); }

    public static string Text(IntPtr menu, int position)
    {
        StringBuilder text = new StringBuilder(512);
        GetMenuStringW(menu, (uint)position, text, text.Capacity, ByPosition);
        return text.ToString();
    }

    public static uint State(IntPtr menu, int position) { return GetMenuState(menu, (uint)position, ByPosition); }

    public static uint Id(IntPtr menu, int position) { return GetMenuItemID(menu, position); }
}
"@

$WM_CANCELMODE = 0x001F
$WM_KEYDOWN = 0x0100
$WM_COMMAND = 0x0111
$WM_RBUTTONUP = 0x0205
$VK_ESCAPE = 0x1B
# What the tray-icon crate asks Windows to send its window for anything done to the icon.
$TRAY_MESSAGE = 6002
$GRAYED_OR_DISABLED = 0x3
$SEPARATOR = 0x800

function Wait-Until([scriptblock]$Probe) {
    $stop = (Get-Date).AddMilliseconds($PatienceMs)
    while ((Get-Date) -lt $stop) {
        if (& $Probe) { return $true }
        Start-Sleep -Milliseconds 40
    }
    return [bool](& $Probe)
}

$result = [ordered]@{ window = $false; opened = $false; entries = @(); chosen = $null }
$code = 1
$commands = @{}

$tray = [OrcaTrayMenu]::Find([uint32]$ProcessId, "tray_icon_app")
if ($tray -ne [IntPtr]::Zero) {
    $result.window = $true
    [void][OrcaTrayMenu]::Post($tray, $TRAY_MESSAGE, 0, $WM_RBUTTONUP)
    $script:popup = [IntPtr]::Zero
    $open = Wait-Until {
        $script:popup = [OrcaTrayMenu]::Find([uint32]$ProcessId, "#32768")
        $script:popup -ne [IntPtr]::Zero
    }
    if ($open) {
        $menu = [OrcaTrayMenu]::MenuOf($script:popup)
        if ($menu -ne [IntPtr]::Zero) {
            $result.opened = $true
            $entries = @()
            for ($at = 0; $at -lt [OrcaTrayMenu]::Count($menu); $at++) {
                $state = [OrcaTrayMenu]::State($menu, $at)
                if (($state -band $SEPARATOR) -ne 0) {
                    $entries += [ordered]@{ separator = $true }
                    continue
                }
                $text = [OrcaTrayMenu]::Text($menu, $at)
                $enabled = ($state -band $GRAYED_OR_DISABLED) -eq 0
                $entries += [ordered]@{ text = $text; enabled = $enabled }
                if ($enabled) { $commands[$text] = [OrcaTrayMenu]::Id($menu, $at) }
            }
            $result.entries = $entries
            $code = 0
        }
        # Close the menu the way a click somewhere else does, and the way Escape does if that
        # was not enough.
        [void][OrcaTrayMenu]::Post($tray, $WM_CANCELMODE, 0, 0)
        $gone = Wait-Until { [OrcaTrayMenu]::Find([uint32]$ProcessId, "#32768") -eq [IntPtr]::Zero }
        if (-not $gone) {
            [void][OrcaTrayMenu]::Post($script:popup, $WM_KEYDOWN, $VK_ESCAPE, 0)
            $gone = Wait-Until { [OrcaTrayMenu]::Find([uint32]$ProcessId, "#32768") -eq [IntPtr]::Zero }
        }
        if (-not $gone) { $code = 1 }
    }
}

if ($code -eq 0 -and $Choose -ne "") {
    if ($commands.ContainsKey($Choose)) {
        [void][OrcaTrayMenu]::Post($tray, $WM_COMMAND, [int64]$commands[$Choose], 0)
        $result.chosen = $Choose
    }
    else {
        $code = 1
    }
}

$json = $result | ConvertTo-Json -Compress -Depth 4
[regex]::Replace($json, "[^\x20-\x7E]", { param($found) "\u{0:x4}" -f [int][char]$found.Value })
exit $code
