# <wtl> project: orca | file: scripts/probes/tidal-load-probe.ps1 | author: watchthelight </wtl>
<#
Live check of one way to make the TIDAL desktop app load an exact track with nothing but its
registered link scheme and the system media controls.

  powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/probes/tidal-load-probe.ps1 -TrackId 488529245 -Index 3 -Expect "Subwoofer Lullaby"

Finding this builds on: tidal://track/<id>?play=true starts the album that holds the track from its
first item. So the probe opens that link, waits for playback, presses "next" (Index - 1) times and
checks the title. Index is the track's 1-based place in its album (the catalog API gives the order).
It pauses at the end, minimizes the TIDAL window and prints how long each step took.
#>
param(
    [Parameter(Mandatory = $true)][string]$TrackId,
    [Parameter(Mandatory = $true)][int]$Index,
    [Parameter(Mandatory = $true)][string]$Expect,
    [double]$SeekMs = -1
)

Add-Type -AssemblyName System.Runtime.WindowsRuntime
$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
        $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
function Await($op, [Type]$t) {
    $task = $asTaskGeneric.MakeGenericMethod($t).Invoke($null, @($op))
    $task.Wait(5000) | Out-Null
    $task.Result
}
[void][Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager, Windows.Media.Control, ContentType = WindowsRuntime]
$mgrType = [Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]
$mgr = Await ($mgrType::RequestAsync()) $mgrType
$session = $null
foreach ($s in $mgr.GetSessions()) { if ($s.SourceAppUserModelId -like '*TIDAL*') { $session = $s; break } }
if (-not $session) { 'no TIDAL session'; exit 2 }
function Title {
    $mp = Await ($session.TryGetMediaPropertiesAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties])
    if ($mp) { "$($mp.Title)" } else { '' }
}
function Status { "$($session.GetPlaybackInfo().PlaybackStatus)" }
function WaitUntil([scriptblock]$cond, [int]$timeoutMs = 5000) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt $timeoutMs) { if (& $cond) { return [int]$sw.ElapsedMilliseconds }; Start-Sleep -Milliseconds 15 }
    -1
}

$total = [Diagnostics.Stopwatch]::StartNew()
"before: $(Status) | $(Title)"
# Pause first so "playing" below can only mean the link took effect.
if ((Status) -eq 'Playing') { [void](Await ($session.TryPauseAsync()) ([bool])); [void](WaitUntil { (Status) -eq 'Paused' } 2000) }
$stamp = $session.GetTimelineProperties().LastUpdatedTime
Start-Process "tidal://track/$TrackId`?play=true"
$ms = WaitUntil { (Status) -eq 'Playing' -and $session.GetTimelineProperties().LastUpdatedTime -ne $stamp } 8000
"link: playing after $ms ms -> $(Title)"
for ($i = 1; $i -lt $Index; $i++) {
    $was = Title
    $ok = Await ($session.TrySkipNextAsync()) ([bool])
    $ms = WaitUntil { $t = Title; $t -ne '' -and $t -ne $was } 4000
    "next $i of $($Index - 1): accepted=$ok new title after $ms ms -> $(Title)"
}
$landed = Title
"landed on: $landed (expected $Expect) match=$($landed -eq $Expect) total=$([int]$total.ElapsedMilliseconds) ms"
if ($SeekMs -ge 0) {
    # A seek sent right after the title changes is accepted and then lost, because the new track has
    # not started yet. Retry until the reported position has moved to the target.
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $tries = 0
    $reported = -1
    while ($sw.ElapsedMilliseconds -lt 4000) {
        $tries++
        $ok = Await ($session.TryChangePlaybackPositionAsync([long]($SeekMs * 10000))) ([bool])
        $hit = WaitUntil { $session.GetTimelineProperties().Position.TotalMilliseconds -ge ($SeekMs - 50) } 250
        $reported = [Math]::Round($session.GetTimelineProperties().Position.TotalMilliseconds)
        if ($hit -ge 0) { break }
    }
    "seek to $SeekMs ms: accepted=$ok tries=$tries took=$([int]$sw.ElapsedMilliseconds) ms -> reported $reported ms; total=$([int]$total.ElapsedMilliseconds) ms"
}
[void](Await ($session.TryPauseAsync()) ([bool]))
[void](WaitUntil { (Status) -eq 'Paused' } 2000)
Add-Type -Namespace Orca -Name Show -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int cmd);'
$win = Get-Process -Name TIDAL -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if ($win) { [void][Orca.Show]::ShowWindow($win.MainWindowHandle, 6) }
"after: $(Status) | $(Title)"
