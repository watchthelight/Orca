# <wtl> project: orca | file: scripts/probes/dial-idle.ps1 | author: watchthelight </wtl>
# Run in the signed-in orca-test guest beside debug executables and sky maps.
# Copy this file to a fresh directory with before.exe, after.exe and sky/.
# Run with Windows PowerShell in the interactive guest at 100 percent scale.
# Times in milliseconds. Draw ends at submission. Present measures the call.
# Gap measures consecutive Present returns within a gesture, not display time.
# -WarmStep 15 posts the opening press as the first Milky Way draw starts.
param([ValidateRange(0, 3600)][int]$Idle = 65, [int]$WarmStep = -1)
$ErrorActionPreference = 'Stop'
if ($env:COMPUTERNAME -ne 'ORCA-TEST') { throw 'Run only in orca-test' }
Set-Location $PSScriptRoot
Add-Type -Namespace Dial -Name Input -MemberDefinition @"
[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, int message, int key, int position);
[DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr window);
"@
function Get-DialTimes($path) {
    $press = 0
    $lastReturn = $null
    $hz = [Diagnostics.Stopwatch]::Frequency
    foreach ($line in Get-Content $path) {
        if ($line -match 'what=MouseInput') { $press++; $lastReturn = $null; continue }
        if (!$press -or !$line.StartsWith('frame ')) { continue }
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
        $lastReturn = $f.ret
    }
    if ($press -ne 4) { throw "Unexpected mouse input count $press" }
}
function Send-DialPress($process, $x, $y) {
    $process.Refresh()
    $window = $process.MainWindowHandle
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
$env:ORCA_DEV_SKY_DIR = "$PSScriptRoot\sky"
try {
    foreach ($name in 'before','after') {
        $dir = "$PSScriptRoot\$name"
        New-Item -ItemType Directory $dir | Out-Null
        $env:ORCA_DEV_DATA_DIR = $dir
        $env:ORCA_DEV_FRIENDS_DIR = "$dir\friends"
        $env:ORCA_DEV_FRAME_LOG = "$dir\idle.frames"
        '{"orca.carried-over":"1","orca.intro-seen":"2.0.0","orca.name":"Test","sky.held":"397"}' | Set-Content "$dir\profile.json" -Encoding ascii
        $p = Start-Process "$PSScriptRoot\$name.exe" -PassThru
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
