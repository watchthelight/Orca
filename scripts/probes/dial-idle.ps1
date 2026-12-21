# <wtl> project: orca | file: scripts/probes/dial-idle.ps1 | author: watchthelight </wtl>
# Run in the signed-in orca-test guest beside debug executables and sky maps.
# Copy this file to a fresh directory with before.exe, after.exe and sky/.
# Run with Windows PowerShell in the interactive guest at 100 percent scale.
# Times in milliseconds. Draw ends at submission. Present measures the call.
# Gap measures consecutive Present returns when the first frame requested another.
# -WarmStep 15 requests the opening press after the star mesh draw.
# For a single local run, use dial-desktop.py. It creates a separate desktop.
param([ValidateRange(0, 3600)][int]$Idle = 65, [int]$WarmStep = -1,
      [string]$DesktopOut, [string]$DebugExe, [switch]$Reverse)
$ErrorActionPreference = 'Stop'
if (!$DesktopOut -and $env:COMPUTERNAME -ne 'ORCA-TEST') { throw 'Run only in orca-test' }
Add-Type -Namespace Dial -Name Input -ReferencedAssemblies System.Drawing -MemberDefinition @"
[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, int message, int key, int position);
[DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr window);
[DllImport("user32.dll")] static extern bool PrintWindow(IntPtr window, IntPtr dc, uint flags);
public static int Sky(IntPtr window) {
    using (var image = new System.Drawing.Bitmap(1100, 740)) {
        using (var graphics = System.Drawing.Graphics.FromImage(image)) {
            IntPtr dc = graphics.GetHdc();
            try {
                if (!PrintWindow(window, dc, 2)) throw new Exception("PrintWindow failed");
            } finally { graphics.ReleaseHdc(dc); }
        }
        int total = 0;
        for (int y = 80; y < 120; y++)
            for (int x = 80; x < 120; x++) total += image.GetPixel(x, y).G;
        return total / 1600;
    }
}
[DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
[DllImport("user32.dll")] static extern bool EnumWindows(Visit callback, IntPtr arg);
[DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
[DllImport("user32.dll")] static extern bool GetClientRect(IntPtr window, out Rect r);
struct Rect { public int left, top, right, bottom; }
delegate bool Visit(IntPtr window, IntPtr arg);
public static IntPtr FindWindow(uint pid) {
    IntPtr found = IntPtr.Zero;
    EnumWindows(delegate(IntPtr window, IntPtr unused) {
        uint owner;
        Rect r;
        GetWindowThreadProcessId(window, out owner);
        if (owner == pid && IsWindowVisible(window) && GetClientRect(window, out r)
                && r.right == 1100 && r.bottom == 740) {
            found = window;
            return false;
        }
        return true;
    }, IntPtr.Zero);
    return found;
}
[DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
[DllImport("user32.dll")] public static extern IntPtr GetThreadDesktop(uint id);
[DllImport("user32.dll", CharSet=CharSet.Unicode)]
public static extern bool GetUserObjectInformation(IntPtr obj, int type, System.Text.StringBuilder name, int size, out int length);
"@
if ($DesktopOut) {
    $desktop = [Dial.Input]::GetThreadDesktop([Dial.Input]::GetCurrentThreadId())
    $label = New-Object System.Text.StringBuilder 128
    $length = 0
    if (![Dial.Input]::GetUserObjectInformation($desktop, 2, $label, 256, [ref]$length) -or
        $label.ToString() -notmatch '^OrcaDial-[a-f0-9]{32}$') { throw 'Use dial-desktop.py' }
    Set-Location -LiteralPath $DesktopOut
} else {
    Set-Location $PSScriptRoot
}
function Get-DialTimes($path) {
    $press = 0
    $lastReturn = $null
    $hz = [Diagnostics.Stopwatch]::Frequency
    foreach ($line in Get-Content $path) {
        if ($line -match 'what=MouseInput') { $press++; $lastReturn = $null; continue }
        if (!$press -or $press -gt 4 -or !$line.StartsWith('frame ')) { continue }
        $f = @{}
        foreach ($item in $line.Split(' ')) {
            if ($item -match '^(\w+)=(\d+)$') { $f[$Matches[1]] = [long]$Matches[2] }
        }
        [pscustomobject]@{
            action = if ($press -le 2) { 'open' } else { 'night' }
            id = $f.id
            draw = [math]::Round(1000 * ($f.end - $f.start) / $hz, 2)
            paint = [math]::Round(1000 * ($f.paint - $f.laid) / $hz, 2)
            gap = $(if ($lastReturn) { [math]::Round(1000 * ($f.ret - $lastReturn) / $hz, 2) })
            present = [math]::Round(1000 * ($f.ret - $f.end) / $hz, 2)
        }
        $lastReturn = if ($f.more) { $f.ret } else { $null }
    }
    if ($press -ne (4 + 2 * [int]$Reverse.IsPresent)) { throw "Unexpected mouse input count $press" }
}
function Test-DialReversal($process) {
    $window = [Dial.Input]::FindWindow($process.Id)
    if (!$window) { throw 'Missing dial window' }
    $night = [Dial.Input]::Sky($window)
    $started = $false
    # Follow the open dial from midnight to 10:00 and back, holding the sun throughout.
    foreach ($step in 0..20 + 19..0) {
        $angle = [math]::PI * (1 + $step / 24)
        $x = [int](844 + 106 * [math]::Sin($angle))
        $y = [int](144 - 106 * [math]::Cos($angle))
        $point = $x + ($y -shl 16)
        if ($process.HasExited) { throw 'Orca closed during the drag' }
        if (!$step -and !$started) {
            # Move a pixel first in case winit remembers the previous midnight click.
            if (![Dial.Input]::PostMessage($window, 512, 0, ($point - 1)) -or
                ![Dial.Input]::PostMessage($window, 512, 0, $point) -or
                ![Dial.Input]::PostMessage($window, 513, 1, $point)) { throw 'Press failed' }
            $started = $true
        } elseif (![Dial.Input]::PostMessage($window, 512, 1, $point)) { throw 'Drag failed' }
        Start-Sleep -Milliseconds 17
        if ($step -eq 20) {
            Start-Sleep -Milliseconds 550
            $day = [Dial.Input]::Sky($window)
        }
    }
    Start-Sleep -Milliseconds 550
    if (![Dial.Input]::PostMessage($window, 512, 1, ($point - 1)) -or
        ![Dial.Input]::PostMessage($window, 512, 1, $point) -or
        ![Dial.Input]::PostMessage($window, 514, 0, $point)) { throw 'Release failed' }
    Start-Sleep -Milliseconds 800
    $back = [Dial.Input]::Sky($window)
    "sky green=$night,$day,$back" | Add-Content result.txt
    if ($day -lt ($night + 80) -or [math]::Abs($back - $night) -gt 10) {
        throw 'Expected night, day, night in the window'
    }
}
function Send-DialPress($process, $x, $y) {
    if ($process.HasExited) { throw "Orca exited before the press" }
    $window = [Dial.Input]::FindWindow($process.Id)
    if (!$window -or [Dial.Input]::GetDpiForWindow($window) -ne 96) { throw 'Expected a 96 DPI window' }
    $point = $x + ($y -shl 16)
    $sent = [Diagnostics.Stopwatch]::GetTimestamp()
    foreach ($message in 512,513,514) {
        if (![Dial.Input]::PostMessage($window, $message, [int]($message -eq 513), $point)) { throw 'Input failed' }
    }
    "$x $y sent=$sent" | Add-Content result.txt
}
$env:ORCA_DEV_PLAYER = 'sim'
$env:ORCA_DEV_ACCOUNTS = 'off'
$env:ORCA_DEV_MANY = '1'
$env:ORCA_DEV_SIZE = '1100x740'
$env:ORCA_DEV_AT = '40,40'
$names = @('before','after')
if ($DesktopOut) {
    $names = @('data')
} else {
    $env:ORCA_DEV_SKY_DIR = "$PSScriptRoot\sky"
}
try {
    foreach ($name in $names) {
        if ($DesktopOut) {
            $dir = "$DesktopOut\data"
            $exe = $DebugExe
        } else {
            $dir = "$PSScriptRoot\$name"
            $exe = "$PSScriptRoot\$name.exe"
            New-Item -ItemType Directory $dir | Out-Null
        }
        $env:ORCA_DEV_DATA_DIR = $dir
        $env:ORCA_DEV_FRIENDS_DIR = "$dir\friends"
        $env:ORCA_DEV_FRAME_LOG = "$dir\idle.frames"
        '{"orca.carried-over":"1","orca.intro-seen":"2.0.0","orca.name":"Test","orca.updateChecks":"0","sky.held":"397"}' | Set-Content "$dir\profile.json" -Encoding ascii
        # Inherit this desktop directly, without asking the shell to launch Orca.
        $start = New-Object Diagnostics.ProcessStartInfo $exe
        $start.UseShellExecute = $false
        $start.CreateNoWindow = $true
        $start.WorkingDirectory = $dir
        $p = [Diagnostics.Process]::Start($start)
        try {
            if ($WarmStep -ge 0) {
                $until = (Get-Date).AddSeconds(15)
                while (!(Test-Path $env:ORCA_DEV_FRAME_LOG) -or
                       !(Select-String -Path $env:ORCA_DEV_FRAME_LOG -Pattern "^warm step=$WarmStep " -Quiet)) {
                    if ((Get-Date) -gt $until) { throw 'Missing warm step' }
                    Start-Sleep -Milliseconds 5
                }
            } else {
                Start-Sleep -Seconds 10
                if (!(Test-Path $env:ORCA_DEV_FRAME_LOG)) { throw 'Missing debug trace' }
                Start-Sleep -Seconds $Idle
            }
            Send-DialPress $p 968 20
            Start-Sleep -Milliseconds 1400
            Send-DialPress $p 844 250
            Start-Sleep -Seconds 2
            $held = (Get-Content "$dir\profile.json" -Raw | ConvertFrom-Json).'sky.held'
            if ($held -notin '0','1440') { throw "$name failed to reach midnight" }
            "$name held=$held" | Add-Content result.txt
            if ($Reverse) { Test-DialReversal $p }
        } finally {
            if (!$p.HasExited) { $p.Kill(); $p.WaitForExit() }
        }
        $rows = @(Get-DialTimes $env:ORCA_DEV_FRAME_LOG)
        foreach ($action in 'open','night') {
            if (!($rows | Where-Object action -eq $action)) { throw "No frames for $action" }
        }
        $rows | Export-Csv "$dir\times.csv" -NoTypeInformation
    }
} catch {
    $_.Exception.Message | Add-Content result.txt
    throw
} finally {
    'done' | Add-Content result.txt
}
