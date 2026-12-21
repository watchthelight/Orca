# <wtl> project: orca | file: scripts/probes/window-capture.ps1 | author: watchthelight </wtl>
<#
.SYNOPSIS
  Start a program, watch its windows and write down what was seen: when each window appeared,
  when it first showed content, a picture every time its pixels changed, what the program
  printed, what its windows expose to assistive technology, and what its process tree cost in
  memory and processor time once it sat idle.

.DESCRIPTION
  Run with Windows PowerShell 5.1:

    powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/probes/window-capture.ps1 `
        -Exe target/release/orca.exe -OutDir <folder>

  -DurationMs    how long to watch after launch (default 4000)
  -IntervalMs    pause between looks (default 10)
  -Set           NAME=VALUE entries added to the program's environment
  -NoPictures    only record when windows appear, which disturbs the program least
  -Inspect       after watching, list what each window exposes to assistive technology
  -Press         after watching, press the control with this accessible name
  -SecondStart   after watching, start the program again with these arguments (one copy runs at
                 a time, so the second hands them over and ends), record how long that took
                 and its exit code, and take a picture of the first copy's window: second.png
  -Steps         after watching, press these controls one after another (by accessible name),
                 and take a picture of the window after each one: step-<n>.png. A step written
                 Wheel:<notches> (or Wheel:<notches>:<across>,<down> for a place in the window,
                 each 0 to 1) turns the mouse wheel there instead; negative scrolls down.
  -IdleSeconds   after watching, measure the process tree over this many seconds (default 0: skip)
  -AfterIdle     take one more picture per window after the CPU measurement
  -AfterUpdatePid  pass the previous Orca process id to the replacement on startup
  -Runs          repeat the whole thing this many times (default 1)

  Times are milliseconds on this script's stopwatch, started just before the process is created.
  With pictures on, one look takes as long as copying every window does, so a time is good to a
  few tens of milliseconds. With -NoPictures a look takes about as long as -IntervalMs.

  Pictures come from PrintWindow with the full-content flag, so they hold what the window drew,
  WebView2 content included, and nothing of what lay behind it on the desktop. They do not show
  the rounded corners and the shadow that the compositor adds on screen. A window counts as
  showing content from the first picture that holds more than a handful of colors.

  Only windows a person could see and close are watched: visible, top level and at least 64
  pixels each way. Smaller visible windows are the runtime's own helpers. They are listed and
  otherwise left alone.

  Lines the program prints (on standard output or standard error) that start with
  "orca: startup " are read as its own record of the start and summed up with the rest. Each is
  JSON, and the last one stands.

  Results go to <OutDir>/capture.json and the pictures next to it. The program is closed at the
  end by asking each watched window to close, the way a person would, unless -Press ended it.
#>
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [Parameter(Mandatory = $true)][string]$OutDir,
    [int]$DurationMs = 4000,
    [int]$IntervalMs = 10,
    [string[]]$Set = @(),
    [switch]$NoPictures,
    [switch]$Inspect,
    [string]$Press = '',
    [string[]]$Steps = @(),
    [string]$SecondStart = '',
    [int]$IdleSeconds = 0,
    [int]$Runs = 1,
    [switch]$AfterIdle,
    [uint32]$AfterUpdatePid = 0
)

$ErrorActionPreference = 'Stop'
if ($AfterIdle -and ($NoPictures -or $IdleSeconds -le 0)) { throw 'AfterIdle needs pictures and IdleSeconds' }
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;

public static class OrcaWindows
{
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }

    public delegate bool EnumProc(IntPtr hwnd, IntPtr lParam);

    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc callback, IntPtr lParam);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
    [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr hwnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr hwnd, StringBuilder text, int max);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr hwnd, StringBuilder text, int max);
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr hwnd, IntPtr hdc, uint flags);
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr hwnd, uint message, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] static extern void mouse_event(uint flags, int dx, int dy, int data, UIntPtr extra);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr hwnd, int attribute, out RECT value, int size);

    // Turns the mouse wheel by this many notches (negative: toward the user, which scrolls down)
    // with the pointer at this share of the window's width and height. The pointer is the
    // machine's, so this only runs inside the test machine.
    public static void Wheel(IntPtr hwnd, int notches, double across, double down)
    {
        RECT rect;
        if (!GetWindowRect(hwnd, out rect)) return;
        SetCursorPos(rect.Left + (int)((rect.Right - rect.Left) * across), rect.Top + (int)((rect.Bottom - rect.Top) * down));
        System.Threading.Thread.Sleep(150);
        mouse_event(0x0800, 0, 0, notches * 120, UIntPtr.Zero);
    }

    const int ExtendedFrameBounds = 9;
    const uint RenderFullContent = 2;
    const uint Close = 0x0010;
    // Counting stops here. A blank window has two or three colors, a drawn one has hundreds.
    const int EnoughColors = 32;
    static readonly IntPtr PerMonitorV2 = new IntPtr(-4);

    public class Shot
    {
        public int Width;
        public int Height;
        public int Dpi;
        public int Colors;
        public string Hash;
        public byte[] Png;
    }

    public static List<IntPtr> Visible(int pid)
    {
        List<IntPtr> found = new List<IntPtr>();
        EnumWindows(delegate(IntPtr hwnd, IntPtr unused)
        {
            uint owner;
            GetWindowThreadProcessId(hwnd, out owner);
            if (owner == (uint)pid && IsWindowVisible(hwnd)) found.Add(hwnd);
            return true;
        }, IntPtr.Zero);
        return found;
    }

    public static string Title(IntPtr hwnd)
    {
        StringBuilder text = new StringBuilder(256);
        GetWindowText(hwnd, text, text.Capacity);
        return text.ToString();
    }

    public static string ClassName(IntPtr hwnd)
    {
        StringBuilder text = new StringBuilder(256);
        GetClassName(hwnd, text, text.Capacity);
        return text.ToString();
    }

    public static void AskToClose(IntPtr hwnd)
    {
        PostMessage(hwnd, Close, IntPtr.Zero, IntPtr.Zero);
    }

    // The frame the window shows on screen, in real pixels, and the scale it is drawn at. A
    // shell started without a DPI-aware manifest is given scaled-down sizes unless the thread
    // asks for real ones.
    public static int[] Size(IntPtr hwnd)
    {
        IntPtr before = SetThreadDpiAwarenessContext(PerMonitorV2);
        try
        {
            RECT frame;
            if (DwmGetWindowAttribute(hwnd, ExtendedFrameBounds, out frame, Marshal.SizeOf(typeof(RECT))) != 0)
            {
                if (!GetWindowRect(hwnd, out frame)) return null;
            }
            return new int[] { frame.Right - frame.Left, frame.Bottom - frame.Top, (int)GetDpiForWindow(hwnd) };
        }
        finally { SetThreadDpiAwarenessContext(before); }
    }

    // Picture of the window as it drew itself. Png stays null when the pixels equal lastHash.
    public static Shot Capture(IntPtr hwnd, string lastHash)
    {
        IntPtr before = SetThreadDpiAwarenessContext(PerMonitorV2);
        try
        {
            RECT outer;
            if (!GetWindowRect(hwnd, out outer)) return null;
            int width = outer.Right - outer.Left, height = outer.Bottom - outer.Top;
            if (width <= 0 || height <= 0) return null;
            using (Bitmap whole = new Bitmap(width, height, PixelFormat.Format32bppRgb))
            {
                using (Graphics graphics = Graphics.FromImage(whole))
                {
                    IntPtr hdc = graphics.GetHdc();
                    bool drawn;
                    try { drawn = PrintWindow(hwnd, hdc, RenderFullContent); }
                    finally { graphics.ReleaseHdc(hdc); }
                    if (!drawn) return null;
                }
                // A framed window is wider than it looks: the resize borders are invisible.
                Rectangle cut = new Rectangle(0, 0, width, height);
                RECT frame;
                if (DwmGetWindowAttribute(hwnd, ExtendedFrameBounds, out frame, Marshal.SizeOf(typeof(RECT))) == 0)
                {
                    Rectangle seen = Rectangle.FromLTRB(frame.Left - outer.Left, frame.Top - outer.Top,
                        frame.Right - outer.Left, frame.Bottom - outer.Top);
                    seen.Intersect(cut);
                    if (seen.Width > 0 && seen.Height > 0) cut = seen;
                }
                using (Bitmap picture = whole.Clone(cut, PixelFormat.Format24bppRgb))
                {
                    Shot shot = new Shot();
                    shot.Width = picture.Width;
                    shot.Height = picture.Height;
                    shot.Dpi = (int)GetDpiForWindow(hwnd);
                    BitmapData data = picture.LockBits(new Rectangle(0, 0, picture.Width, picture.Height),
                        ImageLockMode.ReadOnly, PixelFormat.Format24bppRgb);
                    byte[] bytes;
                    int stride = data.Stride;
                    try
                    {
                        bytes = new byte[stride * data.Height];
                        Marshal.Copy(data.Scan0, bytes, 0, bytes.Length);
                    }
                    finally { picture.UnlockBits(data); }
                    using (SHA256 sha = SHA256.Create())
                    {
                        shot.Hash = BitConverter.ToString(sha.ComputeHash(bytes)).Replace("-", "");
                    }
                    if (shot.Hash == lastHash) return shot;

                    HashSet<int> colors = new HashSet<int>();
                    for (int y = 0; y < shot.Height && colors.Count < EnoughColors; y++)
                    {
                        int at = y * stride;
                        for (int x = 0; x < shot.Width && colors.Count < EnoughColors; x++, at += 3)
                        {
                            colors.Add(bytes[at] | (bytes[at + 1] << 8) | (bytes[at + 2] << 16));
                        }
                    }
                    shot.Colors = colors.Count;
                    using (MemoryStream stream = new MemoryStream())
                    {
                        picture.Save(stream, ImageFormat.Png);
                        shot.Png = stream.ToArray();
                    }
                    return shot;
                }
            }
        }
        finally { SetThreadDpiAwarenessContext(before); }
    }
}
'@

# A window smaller than this either way is one of the runtime's helpers, not something to watch.
$SmallestWatched = 64
# A picture with fewer colors than this is a blank window with at most a border.
$ColorsOfContent = 8

function Get-Spread($Values) {
    $sorted = @($Values | Where-Object { $null -ne $_ } | Sort-Object)
    if ($sorted.Count -eq 0) { return $null }
    $middle = [int][math]::Floor($sorted.Count / 2)
    $median = $sorted[$middle]
    if ($sorted.Count % 2 -eq 0) { $median = ($sorted[$middle - 1] + $sorted[$middle]) / 2 }
    [ordered]@{ runs = $sorted.Count; min = $sorted[0]; median = [math]::Round($median, 1); max = $sorted[-1] }
}

function Format-Spread($Spread, [string]$Unit) {
    if ($null -eq $Spread) { return 'not seen' }
    '{0} {3} median, {1} to {2} over {4} runs' -f $Spread.median, $Spread.min, $Spread.max, $Unit, $Spread.runs
}

function Get-Machine {
    $os = Get-CimInstance Win32_OperatingSystem
    $cpu = Get-CimInstance Win32_Processor | Select-Object -First 1
    $runtime = $null
    foreach ($hive in 'HKLM:\SOFTWARE\WOW6432Node', 'HKLM:\SOFTWARE', 'HKCU:\SOFTWARE') {
        $key = Join-Path $hive 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
        $found = Get-ItemProperty -Path $key -Name pv -ErrorAction SilentlyContinue
        if ($null -ne $found -and $found.pv -and $found.pv -ne '0.0.0.0') { $runtime = $found.pv; break }  # scan:allow
    }
    [ordered]@{
        system = ('{0}, build {1}' -f $os.Caption.Trim(), $os.BuildNumber)
        processor = $cpu.Name.Trim()
        logical_processors = [Environment]::ProcessorCount
        memory_gb = [math]::Round($os.TotalVisibleMemorySize / 1MB, 1)
        webview2_runtime = $runtime
    }
}

function Get-Tree([int]$RootId) {
    # The program and every process it started, WebView2 included.
    $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name, WorkingSetSize, PrivatePageCount, KernelModeTime, UserModeTime
    $ids = New-Object System.Collections.Generic.HashSet[int]
    [void]$ids.Add($RootId)
    do {
        $grew = $false
        foreach ($p in $all) {
            if ($ids.Contains([int]$p.ParentProcessId) -and $ids.Add([int]$p.ProcessId)) { $grew = $true }
        }
    } while ($grew)
    $all | Where-Object { $ids.Contains([int]$_.ProcessId) }
}

function Measure-Tree([int]$RootId, [int]$Seconds) {
    $first = Get-Tree $RootId
    $begin = [System.Diagnostics.Stopwatch]::GetTimestamp()
    $watch = [System.Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds $Seconds
    $second = Get-Tree $RootId
    $elapsed = $watch.Elapsed.TotalSeconds
    $end = [System.Diagnostics.Stopwatch]::GetTimestamp()
    $before = @{}
    foreach ($p in $first) { $before[[int]$p.ProcessId] = [double]$p.KernelModeTime + [double]$p.UserModeTime }
    $busy = 0.0
    foreach ($p in $second) {
        $id = [int]$p.ProcessId
        if ($before.ContainsKey($id)) { $busy += ([double]$p.KernelModeTime + [double]$p.UserModeTime) - $before[$id] }
    }
    [ordered]@{
        seconds            = [math]::Round($elapsed, 2)
        start_qpc          = $begin
        end_qpc            = $end
        processes          = @($second | ForEach-Object { [ordered]@{ name = $_.Name; working_set_mb = [math]::Round($_.WorkingSetSize / 1MB, 1); private_mb = [math]::Round($_.PrivatePageCount / 1MB, 1) } })
        # Working sets overlap where processes share pages, so their sum counts those twice.
        working_set_mb     = [math]::Round((($second | Measure-Object WorkingSetSize -Sum).Sum) / 1MB, 1)
        private_mb         = [math]::Round((($second | Measure-Object PrivatePageCount -Sum).Sum) / 1MB, 1)
        # Processor time used by the whole tree, as a share of one core.
        cpu_percent_of_one_core = [math]::Round(($busy / 1e7) / $elapsed * 100, 2)
    }
}

function Get-Element([IntPtr]$Hwnd) {
    try { [System.Windows.Automation.AutomationElement]::FromHandle($Hwnd) } catch { $null }
}

# What a window tells a screen reader: every named element, and the value of every bar.
function Get-Accessible([IntPtr]$Hwnd) {
    $rows = New-Object System.Collections.Generic.List[object]
    $deadline = [DateTime]::UtcNow.AddSeconds(4)
    do {
        $rows.Clear()
        $root = Get-Element $Hwnd
        if ($null -ne $root) {
            $all = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
            foreach ($element in $all) {
                try {
                    $kind = $element.Current.ControlType.ProgrammaticName -replace '^ControlType\.', ''
                    $name = $element.Current.Name
                    $row = [ordered]@{ kind = $kind; name = $name }
                    $pattern = $null
                    if ($element.TryGetCurrentPattern([System.Windows.Automation.RangeValuePattern]::Pattern, [ref]$pattern)) {
                        $row.value = $pattern.Current.Value
                        $row.minimum = $pattern.Current.Minimum
                        $row.maximum = $pattern.Current.Maximum
                    }
                    if ($element.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$pattern)) {
                        $row.text = $pattern.Current.Value
                    }
                    if ($name -or $row.Contains('value')) { $rows.Add($row) }
                } catch { }
            }
        }
        # The page's own elements arrive a moment after the first question is asked.
        $inside = @($rows | Where-Object { $_.kind -eq 'Text' -or $_.kind -eq 'Button' }).Count
        if ($inside -eq 0) { Start-Sleep -Milliseconds 150 }
    } while ($inside -eq 0 -and [DateTime]::UtcNow -lt $deadline)
    $rows.ToArray()
}

# Press a control the way a screen reader user would. No pointer is moved.
function Invoke-Control([IntPtr[]]$Hwnds, [string]$Name) {
    $wanted = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, $Name)
    $deadline = [DateTime]::UtcNow.AddSeconds(4)
    do {
        foreach ($hwnd in $Hwnds) {
            $root = Get-Element $hwnd
            if ($null -eq $root) { continue }
            $control = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $wanted)
            if ($null -eq $control) { continue }
            $pattern = $null
            if ($control.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) {
                $pattern.Invoke()
                return $true
            }
        }
        Start-Sleep -Milliseconds 150
    } while ([DateTime]::UtcNow -lt $deadline)
    $false
}

function Get-Watched([int]$ProcessId) {
    foreach ($hwnd in [OrcaWindows]::Visible($ProcessId)) {
        $size = [OrcaWindows]::Size($hwnd)
        if ($null -ne $size -and $size[0] -ge $SmallestWatched -and $size[1] -ge $SmallestWatched) { $hwnd }
    }
}

function Invoke-Run([int]$Number, [string]$Folder) {
    $start = New-Object System.Diagnostics.ProcessStartInfo
    $start.FileName = (Resolve-Path $Exe).Path
    $start.WorkingDirectory = Split-Path -Parent $start.FileName
    $start.UseShellExecute = $false
    $start.RedirectStandardError = $true
    $start.RedirectStandardOutput = $true
    if ($AfterUpdatePid) { $start.Arguments = "--after-update=$AfterUpdatePid" }
    foreach ($pair in $Set) {
        $name, $value = $pair.Split('=', 2)
        $start.EnvironmentVariables[$name] = $value
    }
    $process = New-Object System.Diagnostics.Process
    $process.StartInfo = $start

    $windows = [ordered]@{}
    $helpers = [ordered]@{}
    $frames = New-Object System.Collections.Generic.List[object]
    $watch = [System.Diagnostics.Stopwatch]::StartNew()
    [void]$process.Start()
    $errors = $process.StandardError.ReadToEndAsync()
    $output = $process.StandardOutput.ReadToEndAsync()

    while ($watch.ElapsedMilliseconds -lt $DurationMs -and -not $process.HasExited) {
        $visible = [OrcaWindows]::Visible($process.Id)
        $now = [math]::Round($watch.Elapsed.TotalMilliseconds, 1)
        foreach ($hwnd in $visible) {
            $key = $hwnd.ToInt64().ToString()
            if ($helpers.Contains($key)) { continue }
            if (-not $windows.Contains($key)) {
                $size = [OrcaWindows]::Size($hwnd)
                if ($null -eq $size) { continue }
                $seen = [ordered]@{
                    title = [OrcaWindows]::Title($hwnd); class = [OrcaWindows]::ClassName($hwnd)
                    first_seen_ms = $now; first_content_ms = $null; last_seen_ms = $now
                    width = $size[0]; height = $size[1]; dpi = $size[2]; hash = ''; pictures = 0
                }
                if ($size[0] -lt $SmallestWatched -or $size[1] -lt $SmallestWatched) {
                    $helpers[$key] = [ordered]@{ class = $seen.class; width = $size[0]; height = $size[1]; first_seen_ms = $now }
                    continue
                }
                $windows[$key] = $seen
            }
            $window = $windows[$key]
            $window.last_seen_ms = $now
            if (-not $NoPictures) {
                $shot = [OrcaWindows]::Capture($hwnd, $window.hash)
                if ($null -ne $shot -and $null -ne $shot.Png) {
                    $window.hash = $shot.Hash
                    $window.pictures += 1
                    $taken = [math]::Round($watch.Elapsed.TotalMilliseconds, 1)
                    $drawn = $shot.Colors -ge $ColorsOfContent
                    if ($drawn -and $null -eq $window.first_content_ms) { $window.first_content_ms = $taken }
                    $name = '{0:D5}ms-{1}x{2}.png' -f [int]$taken, $shot.Width, $shot.Height
                    [System.IO.File]::WriteAllBytes((Join-Path $Folder $name), $shot.Png)
                    $frames.Add([ordered]@{ ms = $taken; file = $name; width = $shot.Width; height = $shot.Height; dpi = $shot.Dpi; content = $drawn })
                }
            }
        }
        Start-Sleep -Milliseconds $IntervalMs
    }
    $watched_ms = $watch.ElapsedMilliseconds

    $accessible = $null
    if ($Inspect -and -not $process.HasExited) {
        $accessible = @(Get-Watched $process.Id | ForEach-Object {
            [ordered]@{ title = [OrcaWindows]::Title($_); class = [OrcaWindows]::ClassName($_); elements = @(Get-Accessible $_) }
        })
    }

    $stepped = @()
    $number = 0
    foreach ($step in $Steps) {
        if ($process.HasExited) { break }
        $number += 1
        if ($step -match '^Wheel:(-?\d+)(?::([0-9.]+),([0-9.]+))?$') {
            # Wheel:<notches>[:<across>,<down>] turns the wheel over the window (the middle by default).
            $across = 0.5; $down = 0.5
            if ($Matches[2]) { $across = [double]$Matches[2]; $down = [double]$Matches[3] }
            foreach ($hwnd in @(Get-Watched $process.Id)) { [OrcaWindows]::Wheel($hwnd, [int]$Matches[1], $across, $down) }
            $done = $true
        } else {
            $done = Invoke-Control @(Get-Watched $process.Id) $step
        }
        Start-Sleep -Milliseconds 900
        $file = ''
        foreach ($hwnd in @(Get-Watched $process.Id)) {
            $shot = [OrcaWindows]::Capture($hwnd, '')
            if ($null -ne $shot -and $null -ne $shot.Png) {
                $file = 'step-{0:D2}.png' -f $number
                [System.IO.File]::WriteAllBytes((Join-Path $Folder $file), $shot.Png)
            }
        }
        $stepped += , ([ordered]@{ step = $step; pressed = $done; picture = $file })
    }

    $second = $null
    if ($SecondStart -ne '' -and -not $process.HasExited) {
        $again = [System.Diagnostics.Stopwatch]::StartNew()
        $other = Start-Process -FilePath (Resolve-Path $Exe).Path -ArgumentList $SecondStart -PassThru -WindowStyle Hidden
        $ended = $other.WaitForExit(8000)
        $second = [ordered]@{ ended = $ended; exit_code = $(if ($ended) { $other.ExitCode } else { $null }); ms = $again.ElapsedMilliseconds; picture = '' }
        if (-not $ended) { $other.Kill() }
        Start-Sleep -Milliseconds 1200
        foreach ($hwnd in @(Get-Watched $process.Id)) {
            $shot = [OrcaWindows]::Capture($hwnd, '')
            if ($null -ne $shot -and $null -ne $shot.Png) {
                $second.picture = 'second.png'
                [System.IO.File]::WriteAllBytes((Join-Path $Folder 'second.png'), $shot.Png)
            }
        }
    }

    $idle = $null
    if ($IdleSeconds -gt 0 -and -not $process.HasExited) { $idle = Measure-Tree $process.Id $IdleSeconds }
    if ($AfterIdle -and $null -ne $idle) {
        $idle.pictures = @()
        foreach ($hwnd in @(Get-Watched $process.Id)) {
            $shot = [OrcaWindows]::Capture($hwnd, '')
            if ($null -ne $shot -and $null -ne $shot.Png) {
                $file = 'idle-{0}.png' -f $idle.pictures.Count
                [System.IO.File]::WriteAllBytes((Join-Path $Folder $file), $shot.Png)
                $idle.pictures += $file
            }
        }
    }

    $closing = [System.Diagnostics.Stopwatch]::StartNew()
    $pressed = $null
    if ($Press -and -not $process.HasExited) {
        $pressed = Invoke-Control @(Get-Watched $process.Id) $Press
        [void]$process.WaitForExit(5000)
    }
    # Ask every watched window to close, as often as new ones turn up, then give the process a
    # moment. Helper windows are never asked: closing one cuts the program off from its own
    # event loop, and no person could reach it anyway.
    while (-not $process.HasExited -and $closing.ElapsedMilliseconds -lt 8000) {
        foreach ($hwnd in @(Get-Watched $process.Id)) { [OrcaWindows]::AskToClose($hwnd) }
        [void]$process.WaitForExit(300)
    }
    $close_ms = $closing.ElapsedMilliseconds
    $killed = $false
    if (-not $process.HasExited) { $process.Kill(); $killed = $true; [void]$process.WaitForExit(3000) }
    $said = ''
    if ($errors.Wait(3000)) { $said = $errors.Result }
    $printed = ''
    if ($output.Wait(1000)) { $printed = $output.Result }
    $lines = @($said -split "`r?`n" | Where-Object { $_ -ne '' })
    # The native program prints its marks on standard output, the WebView program on standard
    # error: either way a line that starts with "orca: startup " is the program's own record.
    $marked = @($printed -split "`r?`n" | Where-Object { $_.StartsWith('orca: startup ') })
    if ($marked.Count -gt 0) { $lines = @($lines) + $marked }

    $reported = $null
    foreach ($line in $lines) {
        if ($line.StartsWith('orca: startup ')) {
            try { $reported = $line.Substring('orca: startup '.Length) | ConvertFrom-Json } catch { $reported = $null }
        }
    }

    [ordered]@{
        run            = $Number
        process_id     = $process.Id
        watched_ms     = $watched_ms
        exit_code      = $process.ExitCode
        had_to_be_killed = $killed
        pressed        = $pressed
        close_took_ms  = $close_ms
        windows        = @($windows.Values | ForEach-Object { $copy = [ordered]@{}; foreach ($k in $_.Keys) { if ($k -ne 'hash') { $copy[$k] = $_[$k] } }; $copy })
        helper_windows = @($helpers.Values)
        # Not @($frames): Windows PowerShell 5.1 fails on a generic list there.
        frames         = $frames.ToArray()
        stderr         = $lines
        reported       = $reported
        accessible     = $accessible
        steps          = $stepped
        second_start   = $second
        idle           = $idle
    }
}

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$results = @()
for ($n = 1; $n -le $Runs; $n++) {
    $folder = $OutDir
    if ($Runs -gt 1) { $folder = Join-Path $OutDir ('run-{0:D2}' -f $n); New-Item -ItemType Directory -Force -Path $folder | Out-Null }
    $result = Invoke-Run $n $folder
    $results += , $result
    $seen = ($result.windows | ForEach-Object {
        $content = ''
        if ($null -ne $_.first_content_ms) { $content = ', content at {0} ms' -f $_.first_content_ms }
        '{0}x{1} at {2} ms{3}' -f $_.width, $_.height, $_.first_seen_ms, $content
    }) -join '; '
    $how = ''
    if ($result.had_to_be_killed) { $how = ' (killed)' }
    if ($null -ne $result.pressed) { $how += ' (pressed "{0}": {1})' -f $Press, $result.pressed }
    Write-Output ('run {0}: windows {1}; pictures {2}; exit {3} after {4} ms{5}' -f $n, $seen, $result.frames.Count, $result.exit_code, $result.close_took_ms, $how)
    foreach ($line in $result.stderr) { Write-Output ('  said: ' + $line) }
    if ($null -ne $result.second_start) { Write-Output ('  second start: ended {0}, exit {1} after {2} ms, picture {3}' -f $result.second_start.ended, $result.second_start.exit_code, $result.second_start.ms, $result.second_start.picture) }
    foreach ($step in $result.steps) { Write-Output ('  step "{0}": pressed {1}, picture {2}' -f $step.step, $step.pressed, $step.picture) }
    if ($null -ne $result.accessible) {
        foreach ($window in $result.accessible) {
            Write-Output ('  window "{0}" exposes:' -f $window.title)
            foreach ($element in $window.elements) {
                $extra = ''
                if ($element.Contains('value')) { $extra = ' = {0} of {1} to {2}' -f $element.value, $element.minimum, $element.maximum }
                if ($element.Contains('text') -and $element.text) { $extra += ' ("{0}")' -f $element.text }
                Write-Output ('    {0}: {1}{2}' -f $element.kind, $element.name, $extra)
            }
        }
    }
    if ($null -ne $result.idle) {
        Write-Output ('  idle over {0} s: {1} processes, private {2} MB, working sets {3} MB, {4} percent of one core' -f $result.idle.seconds, $result.idle.processes.Count, $result.idle.private_mb, $result.idle.working_set_mb, $result.idle.cpu_percent_of_one_core)
    }
    if ($n -lt $Runs) { Start-Sleep -Milliseconds 1500 }
}

# Windows are matched across runs by the order in which they appeared.
$most = ($results | ForEach-Object { $_.windows.Count } | Measure-Object -Maximum).Maximum
$window_spread = @()
for ($i = 0; $i -lt $most; $i++) {
    $same = @($results | Where-Object { $_.windows.Count -gt $i } | ForEach-Object { $_.windows[$i] })
    $window_spread += , ([ordered]@{
        order = $i + 1; width = $same[0].width; height = $same[0].height; dpi = $same[0].dpi
        first_seen_ms = Get-Spread ($same | ForEach-Object { $_.first_seen_ms })
        first_content_ms = Get-Spread ($same | ForEach-Object { $_.first_content_ms })
    })
}
$told = @($results | Where-Object { $null -ne $_.reported } | ForEach-Object { $_.reported })
$reported_spread = [ordered]@{}
if ($told.Count -gt 0) {
    foreach ($stage in $told[0].stages) {
        $id = $stage.id
        $reported_spread[$id] = Get-Spread ($told | ForEach-Object { ($_.stages | Where-Object { $_.id -eq $id }).done_ms })
    }
    $reported_spread['splash_painted'] = Get-Spread ($told | ForEach-Object { $_.splash_painted_ms })
    $reported_spread['revealed'] = Get-Spread ($told | ForEach-Object { $_.revealed_ms })
}
$idles = @($results | Where-Object { $null -ne $_.idle } | ForEach-Object { $_.idle })
$idle_spread = $null
if ($idles.Count -gt 0) {
    $idle_spread = [ordered]@{
        seconds_each = $IdleSeconds
        processes = Get-Spread ($idles | ForEach-Object { $_.processes.Count })
        private_mb = Get-Spread ($idles | ForEach-Object { $_.private_mb })
        working_set_mb = Get-Spread ($idles | ForEach-Object { $_.working_set_mb })
        cpu_percent_of_one_core = Get-Spread ($idles | ForEach-Object { $_.cpu_percent_of_one_core })
    }
}

if ($Runs -gt 1) {
    Write-Output ('over {0} runs:' -f $Runs)
    foreach ($window in $window_spread) {
        Write-Output ('  window {0} ({1}x{2}): on screen {3}; content {4}' -f $window.order, $window.width, $window.height, (Format-Spread $window.first_seen_ms 'ms'), (Format-Spread $window.first_content_ms 'ms'))
    }
    foreach ($id in $reported_spread.Keys) { Write-Output ('  program says {0}: {1}' -f $id, (Format-Spread $reported_spread[$id] 'ms')) }
    if ($null -ne $idle_spread) {
        Write-Output ('  idle: private {0}; working sets {1}; processor {2}' -f (Format-Spread $idle_spread.private_mb 'MB'), (Format-Spread $idle_spread.working_set_mb 'MB'), (Format-Spread $idle_spread.cpu_percent_of_one_core 'percent of one core'))
    }
}

$summary = [ordered]@{
    exe = (Resolve-Path $Exe).Path | Split-Path -Leaf
    exe_bytes = (Get-Item (Resolve-Path $Exe).Path).Length
    taken = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    machine = Get-Machine
    duration_ms = $DurationMs; interval_ms = $IntervalMs; pictures = (-not $NoPictures); environment = $Set
    summary = [ordered]@{ windows = $window_spread; reported = $reported_spread; idle = $idle_spread }
    runs = $results
}
# The result file follows the repository's rules for text: plain ASCII (anything else as a JSON
# escape), line feeds, no byte order mark. Set-Content in Windows PowerShell 5.1 gives none of
# the three.
$json = $summary | ConvertTo-Json -Depth 10
$json = [regex]::Replace($json, '[^\x00-\x7E]', { param($found) '\u{0:x4}' -f [int][char]$found.Value })
$json = ($json -replace "`r`n", "`n") + "`n"
$target = Join-Path (Resolve-Path $OutDir).Path 'capture.json'
[System.IO.File]::WriteAllText($target, $json, (New-Object System.Text.UTF8Encoding($false)))
Write-Output ('wrote ' + (Join-Path $OutDir 'capture.json'))
