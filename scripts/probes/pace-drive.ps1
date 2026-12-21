# <wtl> project: orca | file: scripts/probes/pace-drive.ps1 | author: watchthelight </wtl>
<#
.SYNOPSIS
  Drives one frame-pacing case of the native program with input of its own, and writes down
  when the case began and ended on the performance counter, for scripts/motion/pace-native.py.

.DESCRIPTION
  Run with Windows PowerShell 5.1, inside the test machine (the pointer is the machine's):

    powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/probes/pace-drive.ps1 `
        -Exe orca-native.exe -OutDir <folder> -Case drag -Run 1 -Set 'ORCA_DEV_PLAYER=sim'

  The program is started with ORCA_DEV_FRAME_LOG=<OutDir>\<case>-<run>.frames, so it writes its
  own record of every frame it presents. This script writes <case>-<run>.marks.json next to it:
  the counter's reading just before the case's input began and after its tail ended, and the
  counter's frequency. Both are readings of the same clock (QueryPerformanceCounter).

  The cases are the ones scripts/motion/pace.mjs measures in the WebView program, each as near
  to it as this program allows:

    drag        the pointer goes down on the title bar and moves along a line in -Moves steps,
                -StepMs apart, then lets go; 900 ms after that the case ends. This moves the
                window; pace.mjs's drag carries a queue row, which is the next case.
    row-drag    in a Pod made with the simulated player and eight tracks queued, the pointer
                goes down on the grip of the sixth row to come, moves in -Moves steps (60),
                -StepMs apart (16), to the grip of the second, and lets go; 900 ms after that
                the case ends. It is pace.mjs's drag: the grips are found by their name,
                "Drag to reorder", and ordered by their height on screen.
    next-track  in a Pod made with the simulated player: Next, 150 ms, Next, then 900 ms.
    screen      from Home: Settings, 500 ms, Back, then 900 ms.
    idle        nothing at all for -IdleMs, begun once the window has presented nothing for a
                second (the first readings of the players arrive about two seconds in).

  -Prep is what is done before the case begins, steps separated by semicolons: a control's
  accessible name (pressed), Hover:<name> (the pointer to its middle), Wait:<ms>, Focus:<name>, Key:<virtual key number>, Type:<text> (typed with the keyboard), Dump (writes the
  names of what the window exposes to <case>-<run>.names.txt). For next-track it defaults to
  making a Pod and adding four tracks of the simulated catalog through the Add tracks panel
  (the queue starts empty, and a Pod with nothing queued has no next track). For row-drag it
  defaults to the same with eight tracks: the six of the catalog, then two of them again.

  Before a case the program has been up for 1500 ms with a frame on screen, and the case starts
  300 ms after that, as in pace.mjs. -Set adds NAME=VALUE entries to the program's environment.
#>
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [Parameter(Mandatory = $true)][string]$OutDir,
    [Parameter(Mandatory = $true)][ValidateSet('drag', 'row-drag', 'next-track', 'screen', 'idle')][string]$Case,
    [int]$Run = 1,
    [string[]]$Set = @(),
    [int]$Moves = 60,
    [int]$StepMs = -1,
    [int]$Distance = 200,
    [int]$IdleMs = 5000,
    [string]$Prep = ''
)

$ErrorActionPreference = 'Stop'
if ($StepMs -lt 0) { $StepMs = $(if ($Case -eq 'row-drag') { 16 } else { 50 }) }
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

public static class PaceInput
{
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)]
    struct MOUSEINPUT { public int dx, dy; public uint mouseData, dwFlags, time; public IntPtr dwExtraInfo; }
    [StructLayout(LayoutKind.Sequential)]
    struct INPUT { public uint type; public MOUSEINPUT mi; }
    [StructLayout(LayoutKind.Sequential)]
    struct KEYBDINPUT { public ushort vk, scan; public uint flags, time; public IntPtr extra; }
    [StructLayout(LayoutKind.Sequential)]
    struct KEYINPUT { public uint type; public KEYBDINPUT ki; public long pad; }
    delegate bool EnumProc(IntPtr hwnd, IntPtr lParam);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc callback, IntPtr lParam);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
    [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr hwnd);
    [DllImport("user32.dll")] static extern int GetSystemMetrics(int index);
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr hwnd, uint message, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll", SetLastError = true)] static extern uint SendInput(uint count, INPUT[] inputs, int size);

    const uint Move = 0x0001, Down = 0x0002, Up = 0x0004, Absolute = 0x8000;

    public static void Aware() { SetThreadDpiAwarenessContext(new IntPtr(-4)); }

    public static List<IntPtr> Windows(int pid)
    {
        List<IntPtr> found = new List<IntPtr>();
        EnumWindows(delegate(IntPtr hwnd, IntPtr unused)
        {
            uint owner;
            GetWindowThreadProcessId(hwnd, out owner);
            RECT r;
            if (owner == (uint)pid && IsWindowVisible(hwnd) && GetWindowRect(hwnd, out r) && r.Right - r.Left >= 64 && r.Bottom - r.Top >= 64) found.Add(hwnd);
            return true;
        }, IntPtr.Zero);
        return found;
    }

    public static int[] Rect(IntPtr hwnd)
    {
        RECT r;
        GetWindowRect(hwnd, out r);
        return new int[] { r.Left, r.Top, r.Right, r.Bottom, (int)GetDpiForWindow(hwnd) };
    }

    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr hwnd, StringBuilder text, int count);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr hwnd, StringBuilder text, int count);
    [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr hwnd, int index);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();

    // A window in words: handle, class, title, extended style and place; and which one has the keyboard.
    public static string Describe(IntPtr hwnd)
    {
        StringBuilder cls = new StringBuilder(128), title = new StringBuilder(128);
        GetClassName(hwnd, cls, 128);
        GetWindowText(hwnd, title, 128);
        RECT r;
        GetWindowRect(hwnd, out r);
        return string.Format("{0:x} {1} '{2}' ex={3:x} [{4},{5},{6},{7}]{8}", hwnd.ToInt64(), cls, title, GetWindowLong(hwnd, -20), r.Left, r.Top, r.Right, r.Bottom, GetForegroundWindow() == hwnd ? " FOREGROUND" : "");
    }

    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(int x, int y);
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr hwnd, uint flags);

    // The top-level window the system finds under a place, and the one with the keyboard.
    public static string Under(int x, int y)
    {
        IntPtr hit = WindowFromPoint(x, y);
        return "under=" + (hit == IntPtr.Zero ? "none" : Describe(GetAncestor(hit, 2))) + " | foreground=" + Describe(GetForegroundWindow());
    }

    public static void Foreground(IntPtr hwnd) { SetForegroundWindow(hwnd); }
    public static void AskToClose(IntPtr hwnd) { PostMessage(hwnd, 0x0010, IntPtr.Zero, IntPtr.Zero); }
    public static void Park(int x, int y) { SetCursorPos(x, y); }

    static void Send(uint flags, int x, int y)
    {
        INPUT[] input = new INPUT[1];
        input[0].type = 0;
        input[0].mi.dx = x;
        input[0].mi.dy = y;
        input[0].mi.dwFlags = flags;
        SendInput(1, input, Marshal.SizeOf(typeof(INPUT)));
    }

    [DllImport("user32.dll", EntryPoint = "SendInput", SetLastError = true)] static extern uint SendKeys(uint count, KEYINPUT[] inputs, int size);

    // One press of a virtual key.
    public static void Key(int vk)
    {
        KEYINPUT[] input = new KEYINPUT[2];
        input[0].type = 1; input[0].ki.vk = (ushort)vk;
        input[1].type = 1; input[1].ki.vk = (ushort)vk; input[1].ki.flags = 0x0002;
        SendKeys(2, input, Marshal.SizeOf(typeof(KEYINPUT)));
        System.Threading.Thread.Sleep(40);
    }

    // Types text as Unicode characters, a key down and up for each.
    public static void Type(string text)
    {
        foreach (char c in text)
        {
            KEYINPUT[] input = new KEYINPUT[2];
            for (int i = 0; i < 2; i++)
            {
                input[i].type = 1;
                input[i].ki.scan = c;
                input[i].ki.flags = 0x0004 | (i == 1 ? 0x0002u : 0u);
            }
            SendKeys(2, input, Marshal.SizeOf(typeof(KEYINPUT)));
            System.Threading.Thread.Sleep(40);
        }
    }

    // The pointer to a place on the primary display, in its pixels, as SendInput wants it.
    public static void To(int x, int y)
    {
        int w = GetSystemMetrics(0), h = GetSystemMetrics(1);
        Send(Absolute | Move, (int)Math.Round(x * 65535.0 / (w - 1)), (int)Math.Round(y * 65535.0 / (h - 1)));
    }
    // Waits this many milliseconds on the clock, not on the scheduler's tick, which is 15.6.
    public static void Wait(int ms)
    {
        System.Diagnostics.Stopwatch watch = System.Diagnostics.Stopwatch.StartNew();
        while (watch.ElapsedMilliseconds < ms)
        {
            if (ms - watch.ElapsedMilliseconds > 3) System.Threading.Thread.Sleep(1);
        }
    }
    public static void Press() { Send(Down, 0, 0); }
    public static void Release() { Send(Up, 0, 0); }
}
'@

[PaceInput]::Aware()
New-Item -ItemType Directory -Force $OutDir | Out-Null
$stem = Join-Path $OutDir ("{0}-{1}" -f $Case, $Run)
$framesFile = "$stem.frames"
Remove-Item $framesFile, "$stem.marks.json" -ErrorAction SilentlyContinue

$start = New-Object System.Diagnostics.ProcessStartInfo
$start.FileName = (Resolve-Path $Exe).Path
$start.WorkingDirectory = Split-Path -Parent $start.FileName
$start.UseShellExecute = $false
$start.RedirectStandardError = $true
$start.RedirectStandardOutput = $true
$start.EnvironmentVariables['ORCA_DEV_FRAME_LOG'] = $framesFile
foreach ($pair in $Set) {
    $name, $value = $pair.Split('=', 2)
    $start.EnvironmentVariables[$name] = $value
}
$process = New-Object System.Diagnostics.Process
$process.StartInfo = $start
[void]$process.Start()
$errors = $process.StandardError.ReadToEndAsync()
$output = $process.StandardOutput.ReadToEndAsync()

function Get-Window {
    foreach ($hwnd in [PaceInput]::Windows($process.Id)) { return $hwnd }
    return [IntPtr]::Zero
}

function Find-Control([IntPtr]$Hwnd, [string]$Name, [int]$WaitMs = 6000) {
    $wanted = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, $Name)
    $until = [DateTime]::UtcNow.AddMilliseconds($WaitMs)
    do {
        try {
            $root = [System.Windows.Automation.AutomationElement]::FromHandle($Hwnd)
            $found = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $wanted)
            if ($null -ne $found) { return $found }
        } catch { }
        Start-Sleep -Milliseconds 100
    } while ([DateTime]::UtcNow -lt $until)
    return $null
}

# The names of the rows in the window, top to bottom.
function Get-Rows([IntPtr]$Hwnd) {
    $list = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::ListItem)
    $found = [System.Windows.Automation.AutomationElement]::FromHandle($Hwnd).FindAll([System.Windows.Automation.TreeScope]::Descendants, $list)
    return @($found | Sort-Object { $_.Current.BoundingRectangle.Top } | ForEach-Object { $_.Current.Name })
}

function Invoke-Found($Element) {
    $pattern = $null
    if ($null -ne $Element -and $Element.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) {
        $pattern.Invoke()
        return $true
    }
    return $false
}

$problem = ''
$simulatedPod = $false
$marks = $null
try {
    # The window, and a frame in the record: the program has drawn.
    $hwnd = [IntPtr]::Zero
    $until = [DateTime]::UtcNow.AddSeconds(30)
    while ([DateTime]::UtcNow -lt $until -and -not $process.HasExited) {
        $hwnd = Get-Window
        if ($hwnd -ne [IntPtr]::Zero -and (Test-Path $framesFile) -and (Select-String -Path $framesFile -Pattern '^frame ' -Quiet)) { break }
        Start-Sleep -Milliseconds 100
    }
    if ($hwnd -eq [IntPtr]::Zero) { throw 'no window' }
    [PaceInput]::Foreground($hwnd)
    Start-Sleep -Milliseconds 1500

    # What a case needs in place before it begins.
    $first = $null
    $second = $null
    if ($Prep -eq '' -and ($Case -eq 'next-track' -or $Case -eq 'row-drag')) {
        $simulatedPod = $start.EnvironmentVariables['ORCA_DEV_PLAYER'] -eq 'sim'
        # Tracks of the simulated catalog, each found by one whole word of its title: four, or
        # for the row drag the six there are and two of them again.
        $Prep = 'Create a Pod;Wait:1500'
        $tracks = @(@('horizon', 'A distant horizon'), @('blue', 'Blue hour'), @('weightless', 'Weightless'), @('night', 'Night drive'))
        if ($Case -eq 'row-drag') { $tracks += @(@('tide', 'Low tide'), @('lanterns', 'Paper lanterns'), @('horizon', 'A distant horizon'), @('blue', 'Blue hour')) }
        foreach ($pair in $tracks) {
            $Prep += ';Add tracks;Wait:800;Focus:Search or paste a track link;Wait:300;Type:' + $pair[0] + ';Wait:2000;Hover:' + $pair[1] + ';Wait:500;Add;Wait:800;Close;Wait:800'
        }
        $Prep += ';Wait:1500'
    }
    foreach ($step in @($Prep -split ';' | Where-Object { $_ -ne '' })) {
        if ($step -match '^Wait:(\d+)$') { Start-Sleep -Milliseconds ([int]$Matches[1]) }
        elseif ($step -match '^Focus:(.*)$') { (Find-Control $hwnd $Matches[1]).SetFocus() }
        elseif ($step -match '^Hover:(.*)$') {
            # The pointer over a control, which is what shows a result's buttons.
            $box = (Find-Control $hwnd $Matches[1]).Current.BoundingRectangle
            [PaceInput]::To([int](($box.Left + $box.Right) / 2), [int](($box.Top + $box.Bottom) / 2))
        }
        elseif ($step -match '^Key:(\d+)$') { [PaceInput]::Key([int]$Matches[1]) }
        elseif ($step -match '^Type:(.*)$') { [PaceInput]::Type($Matches[1]) }
        elseif ($step -eq 'Dump') {
            $all = [System.Windows.Automation.AutomationElement]::FromHandle($hwnd).FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
            $names = @($all | ForEach-Object { try { '{0} | {1} | enabled={2}' -f $_.Current.ControlType.ProgrammaticName, $_.Current.Name, $_.Current.IsEnabled } catch { } })
            $names | Set-Content -Path "$stem.names.txt" -Encoding ascii
        }
        else {
            $found = Find-Control $hwnd $step
            if (-not (Invoke-Found $found)) {
                # Say what the window shows: every element with its name, kind and whether it can
                # be pressed, so a missing name and a name that cannot be invoked tell apart.
                $all = [System.Windows.Automation.AutomationElement]::FromHandle($hwnd).FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
                @($all | ForEach-Object { try { '{0} | {1} | enabled={2} | offscreen={3}' -f $_.Current.ControlType.ProgrammaticName, $_.Current.Name, $_.Current.IsEnabled, $_.Current.IsOffscreen } catch { } }) | Set-Content -Path "$stem.names.txt" -Encoding ascii
                throw $(if ($null -eq $found) { "no control named $step" } else { "the control named $step cannot be invoked" })
            }
        }
    }
    if ($Case -eq 'next-track') {
        $first = Find-Control $hwnd 'Next' 15000
        if ($null -eq $first) { throw 'no Next control in the Pod' }
    }
    if ($Case -eq 'row-drag') {
        # The grips, top to bottom: the sixth to come is dragged to the place of the second.
        $until = [DateTime]::UtcNow.AddSeconds(15)
        $grips = @()
        do {
            Start-Sleep -Milliseconds 200
            $all = [System.Windows.Automation.AutomationElement]::FromHandle($hwnd).FindAll([System.Windows.Automation.TreeScope]::Descendants, (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, 'Drag to reorder')))
            $grips = @($all | ForEach-Object { $_.Current.BoundingRectangle } | Sort-Object { $_.Top })
        } while ($grips.Count -lt 6 -and [DateTime]::UtcNow -lt $until)
        if ($grips.Count -lt 6) {
            $every = [System.Windows.Automation.AutomationElement]::FromHandle($hwnd).FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
            @($every | ForEach-Object { try { '{0} | {1}' -f $_.Current.ControlType.ProgrammaticName, $_.Current.Name } catch { } }) | Set-Content -Path "$stem.names.txt" -Encoding ascii
            throw "only $($grips.Count) grips in the queue, six are needed"
        }
        $first = $grips[5]
        $second = $grips[1]
        $rowsBefore = Get-Rows $hwnd
    }
    if ($Case -eq 'screen') {
        $first = Find-Control $hwnd 'Settings'
        if ($null -eq $first) { throw 'no Settings control' }
    }
    $rect = [PaceInput]::Rect($hwnd)
    $scale = $rect[4] / 96.0
    Start-Sleep -Milliseconds 300

    if ($Case -eq 'idle') {
        # Whatever the program is still doing from its start is over when it has presented
        # nothing for a second (at most ten).
        $quiet = [System.Diagnostics.Stopwatch]::StartNew()
        $seen = @(Get-Content $framesFile).Count
        $until = [DateTime]::UtcNow.AddSeconds(10)
        while ($quiet.ElapsedMilliseconds -lt 1000 -and [DateTime]::UtcNow -lt $until) {
            Start-Sleep -Milliseconds 100
            $now = @(Get-Content $framesFile).Count
            if ($now -ne $seen) { $seen = $now; $quiet.Restart() }
        }
    }
    $hz = [System.Diagnostics.Stopwatch]::Frequency
    $began = [System.Diagnostics.Stopwatch]::GetTimestamp()
    switch ($Case) {
        'drag' {
            # The title bar's empty part: two fifths across, half of the bar down.
            $x = [int]($rect[0] + ($rect[2] - $rect[0]) * 0.4)
            $y = [int]($rect[1] + 16 * $scale)
            [PaceInput]::To($x, $y)
            Start-Sleep -Milliseconds 300
            # What the window says stands under the pointer, so a press that does not move the
            # window can be told from a window that is not where it was thought.
            Add-Type -AssemblyName WindowsBase
            $under = ''
            try {
                $element = [System.Windows.Automation.AutomationElement]::FromPoint((New-Object System.Windows.Point($x, $y)))
                $under = '{0} | {1} | {2}' -f $element.Current.ControlType.ProgrammaticName, $element.Current.Name, $element.Current.BoundingRectangle
            } catch { $under = "error: $($_.Exception.Message)" }
            $windows = @([PaceInput]::Windows($process.Id) | ForEach-Object { [PaceInput]::Describe($_) })
            $began = [System.Diagnostics.Stopwatch]::GetTimestamp()
            $marks_before = [PaceInput]::Under($x, $y)
            [PaceInput]::Press()
            Start-Sleep -Milliseconds 60
            $marks_after = [PaceInput]::Under($x, $y)
            for ($i = 1; $i -le $Moves; $i += 1) {
                [PaceInput]::To($x, [int]($y + ($Distance * $scale * $i) / $Moves))
                Start-Sleep -Milliseconds $StepMs
            }
            [PaceInput]::Release()
            Start-Sleep -Milliseconds 900
        }
        'row-drag' {
            $x = [int](($first.Left + $first.Right) / 2)
            $y = [int](($first.Top + $first.Bottom) / 2)
            $toY = [int](($second.Top + $second.Bottom) / 2)
            [PaceInput]::To($x, $y)
            Start-Sleep -Milliseconds 50
            $began = [System.Diagnostics.Stopwatch]::GetTimestamp()
            [PaceInput]::Press()
            for ($i = 1; $i -le $Moves; $i += 1) {
                [PaceInput]::To($x, [int]($y + (($toY - $y) * $i) / $Moves))
                [PaceInput]::Wait($StepMs)
            }
            [PaceInput]::Release()
            Start-Sleep -Milliseconds 900
            $rowsAfter = Get-Rows $hwnd
        }
        'next-track' {
            for ($i = 0; $i -lt 2; $i += 1) {
                [void](Invoke-Found $first)
                Start-Sleep -Milliseconds 150
            }
            Start-Sleep -Milliseconds 900
        }
        'screen' {
            [void](Invoke-Found $first)
            Start-Sleep -Milliseconds 500
            [void](Invoke-Found (Find-Control $hwnd 'Back' 1000))
            Start-Sleep -Milliseconds 900
        }
        'idle' { Start-Sleep -Milliseconds $IdleMs }
    }
    $ended = [System.Diagnostics.Stopwatch]::GetTimestamp()
    $marks = [ordered]@{ case = $Case; run = $Run; hz = $hz; start = $began; end = $ended; moves = $Moves; step_ms = $StepMs; scale = $scale; top_before = $rect[1]; top_after = [PaceInput]::Rect($hwnd)[1] }
    if ($Case -eq 'drag') { $marks['under'] = $under; $marks['system_before'] = $marks_before; $marks['system_after'] = $marks_after; $marks['windows'] = $windows; $marks['chosen'] = [PaceInput]::Describe($hwnd); $marks['at'] = @($x, $y); $marks['window'] = $rect }
    if ($Case -eq 'row-drag') { $marks['from'] = @($first.Left, $first.Top, $first.Right, $first.Bottom); $marks['to'] = @($second.Left, $second.Top, $second.Right, $second.Bottom); $marks['window'] = $rect; $marks['rows_before'] = $rowsBefore; $marks['rows_after'] = $rowsAfter }
    Start-Sleep -Milliseconds 400
}
catch { $problem = $_.Exception.Message }

# Closing a live Pod hides it in the tray. End only the simulated Pod this
# probe created, after the measurement, so the process can exit normally.
if ($simulatedPod -and -not $process.HasExited) {
    try {
        if (Invoke-Found (Find-Control $hwnd 'End Pod' 1500)) {
            $leaving = [System.Diagnostics.Stopwatch]::StartNew()
            while ($leaving.ElapsedMilliseconds -lt 3000 -and (Find-Control $hwnd 'End Pod' 100)) {
                Start-Sleep -Milliseconds 100
            }
        }
    } catch { Write-Warning 'Could not end the simulated Pod' }
}
$closing = [System.Diagnostics.Stopwatch]::StartNew()
while (-not $process.HasExited -and $closing.ElapsedMilliseconds -lt 6000) {
    foreach ($w in @([PaceInput]::Windows($process.Id))) { [PaceInput]::AskToClose($w) }
    [void]$process.WaitForExit(300)
}
$killed = $false
if (-not $process.HasExited) { $process.Kill(); $killed = $true; [void]$process.WaitForExit(3000) }
if ($problem -eq '' -and $killed) { $problem = 'the program had to be stopped after the measurement' }
$said = ''
if ($errors.Wait(3000)) { $said = $errors.Result }
if ($null -ne $marks) {
    $marks['exit_code'] = $process.ExitCode
    $marks['killed'] = $killed
    $marks | ConvertTo-Json | Set-Content -Path "$stem.marks.json" -Encoding ascii
}
$says = ($said -split "`n" | Select-Object -First 3) -join ' | '
"{0} run {1}: {2} {3}" -f $Case, $Run, $(if ($problem -eq '') { 'ok' } else { "failed: $problem" }), $says
