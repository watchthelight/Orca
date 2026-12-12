# <wtl> project: orca | file: scripts/probes/gsmtc-control-probe.ps1 | author: watchthelight </wtl>
<#
Live check of what a media player accepts and reports through Windows Global System Media Transport
Controls (GSMTC), the same interface the keyboard media keys and the volume flyout use.

  powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/probes/gsmtc-control-probe.ps1 -App Spotify
  ... -App TIDAL -PlaySeconds 4 -TestSkip
  ... -App Spotify -ObserveOnly -PlaySeconds 20

Runs under Windows PowerShell 5.1 (it needs the built-in WinRT projection). If the player is paused
it seeks, plays for a few seconds, seeks again, pauses, then puts the position back and leaves the
player paused. If the player is already playing it only watches, unless -Force is given. With
-TestSkip it also presses next and previous once. Timings come from polling, so read them as
accurate to about 20 ms.
#>
param(
    [Parameter(Mandatory = $true)][string]$App,
    [double]$PlaySeconds = 4,
    [switch]$ObserveOnly,
    [switch]$TestSkip,
    [switch]$Force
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
foreach ($s in $mgr.GetSessions()) { if ($s.SourceAppUserModelId -like "*$App*") { $session = $s; break } }
if (-not $session) { "no GSMTC session matching '$App'"; exit 2 }

$clock = [Diagnostics.Stopwatch]::StartNew()
function Status { "$($session.GetPlaybackInfo().PlaybackStatus)" }
function Timeline {
    $tl = $session.GetTimelineProperties()
    [pscustomobject]@{ Pos = $tl.Position.TotalMilliseconds; End = $tl.EndTime.TotalMilliseconds; Updated = $tl.LastUpdatedTime }
}
function NowPos {
    # Position extrapolated to this instant when playing, as reported otherwise.
    $tl = Timeline
    if ((Status) -eq 'Playing' -and $tl.Updated.Year -gt 1601) { $tl.Pos + ([DateTimeOffset]::UtcNow - $tl.Updated).TotalMilliseconds } else { $tl.Pos }
}
function Title {
    $mp = Await ($session.TryGetMediaPropertiesAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties])
    if ($mp) { "$($mp.Title) / $($mp.Artist)" } else { '(no media properties)' }
}
function WaitUntil([scriptblock]$cond, [int]$timeoutMs = 4000, [int]$stepMs = 10) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt $timeoutMs) {
        if (& $cond) { return [int]$sw.ElapsedMilliseconds }
        Start-Sleep -Milliseconds $stepMs
    }
    return -1
}
function Stats($xs) {
    $a = @($xs | Sort-Object)
    if ($a.Count -eq 0) { return 'n=0' }
    $med = $a[[int][Math]::Floor(($a.Count - 1) / 2)]
    "n=$($a.Count) min=$([Math]::Round($a[0])) med=$([Math]::Round($med)) max=$([Math]::Round($a[-1]))"
}
function Watch([double]$seconds) {
    # Poll the timeline and report how often the player republishes it and how well the reported
    # positions agree with wall-clock time between two publications.
    $updates = New-Object System.Collections.ArrayList
    $last = $null
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.Elapsed.TotalSeconds -lt $seconds) {
        $tl = Timeline
        if ($null -eq $last -or $tl.Updated -ne $last.Updated -or $tl.Pos -ne $last.Pos) {
            [void]$updates.Add([pscustomobject]@{ Seen = [DateTimeOffset]::UtcNow; Pos = $tl.Pos; Updated = $tl.Updated })
            $last = $tl
        }
        Start-Sleep -Milliseconds 10
    }
    $gaps = @(); $resid = @(); $lag = @()
    for ($i = 1; $i -lt $updates.Count; $i++) {
        $dt = ($updates[$i].Updated - $updates[$i - 1].Updated).TotalMilliseconds
        $gaps += $dt
        $resid += (($updates[$i].Pos - $updates[$i - 1].Pos) - $dt)
        $lag += ($updates[$i].Seen - $updates[$i].Updated).TotalMilliseconds
    }
    "  watched $seconds s: $($updates.Count) timeline publications"
    "  gap between publications ms: $(Stats $gaps)"
    "  position advance minus wall-clock advance ms: $(Stats $resid)"
    "  publication seen after its own timestamp ms: $(Stats $lag)"
}
function Seek([double]$targetMs, [string]$label) {
    $ok = Await ($session.TryChangePlaybackPositionAsync([long]($targetMs * 10000))) ([bool])
    $ms = WaitUntil { [Math]::Abs((NowPos) - $targetMs) -lt 400 } 4000
    $got = NowPos
    "  seek ($label) to $([Math]::Round($targetMs)) ms: accepted=$ok reflected_after=$ms ms reported=$([Math]::Round($got)) ms error=$([Math]::Round($got - $targetMs)) ms"
}

$c = $session.GetPlaybackInfo().Controls
$t0 = Timeline
$status0 = Status
"app: $($session.SourceAppUserModelId)"
"track: $(Title)"
"status: $status0  position: $([Math]::Round($t0.Pos)) ms of $([Math]::Round($t0.End)) ms"
"controls: play=$($c.IsPlayEnabled) pause=$($c.IsPauseEnabled) seek=$($c.IsPlaybackPositionEnabled) next=$($c.IsNextEnabled) prev=$($c.IsPreviousEnabled) shuffle=$($c.IsShuffleEnabled) repeat=$($c.IsRepeatEnabled) rate=$($c.IsPlaybackRateEnabled)"

if ($ObserveOnly -or ($status0 -eq 'Playing' -and -not $Force)) {
    if ($status0 -eq 'Playing') { "player is in use; watching only"; Watch $PlaySeconds } else { "observe only; player is $status0" }
    exit 0
}

$title0 = Title
$started = $false
try {
    "paused-state seek:"
    Seek ([Math]::Min($t0.Pos + 5000, [Math]::Max(0, $t0.End - 15000))) 'paused'

    "play:"
    $ok = Await ($session.TryPlayAsync()) ([bool]); $started = $true
    $ms = WaitUntil { (Status) -eq 'Playing' }
    "  play: accepted=$ok status_playing_after=$ms ms"
    Watch $PlaySeconds

    "playing-state seek:"
    Seek ([Math]::Min((NowPos) + 10000, [Math]::Max(0, $t0.End - 8000))) 'playing'
    Start-Sleep -Milliseconds 700

    if ($TestSkip) {
        "skip:"
        $ok = Await ($session.TrySkipNextAsync()) ([bool])
        $ms = WaitUntil { (Title) -ne $title0 } 6000 25
        "  next: accepted=$ok new_title_after=$ms ms -> $(Title)"
        Start-Sleep -Milliseconds 600
        $ok = Await ($session.TrySkipPreviousAsync()) ([bool])
        $ms = WaitUntil { (Title) -eq $title0 } 6000 25
        "  previous: accepted=$ok original_title_after=$ms ms -> $(Title)"
        Start-Sleep -Milliseconds 400
    }

    "pause:"
    $ok = Await ($session.TryPauseAsync()) ([bool])
    $ms = WaitUntil { (Status) -eq 'Paused' }
    $started = $false
    "  pause: accepted=$ok status_paused_after=$ms ms"
}
finally {
    if ($started) { [void](Await ($session.TryPauseAsync()) ([bool])) }
    if ((Title) -eq $title0) {
        "restore:"
        Seek $t0.Pos 'restore'
    } else {
        "restore: a different track is loaded now ($(Title)); position left alone"
    }
    "final: status=$(Status) position=$([Math]::Round((Timeline).Pos)) ms track=$(Title) elapsed=$([int]$clock.Elapsed.TotalSeconds) s"
}
