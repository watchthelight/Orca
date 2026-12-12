# <wtl> project: orca | file: scripts/probes/seek-lag-probe.ps1 | author: watchthelight </wtl>
<#
How long a playing player takes to act on a seek, as its own reports show it.

A seek to X sent at t0 would, if it took no time, put the player at X + (t - t0) at any later
time t. The player reports a position P together with the time U at which it was at P, so it
says it is at P + (t - U). The difference is the time the seek took:

    took = (U - t0) - (P - X)

That is the number Orca aims ahead by when it moves a running player (crates/sync/src/drift.rs).
The probe sends seeks through the Windows media controls, the way Orca does, and prints every
report that follows each one for a second and a half. It reads reports, never sound: nothing
here says when the audio itself moved.

  powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/probes/seek-lag-probe.ps1 -App Spotify
  ... -App TIDAL -Seeks 6 -LowMs 5000 -HighMs 15000

The player must have a track loaded. The probe starts it, seeks back and forth between -LowMs
and -HighMs (each target a little later than the one before, so no two are the same), pauses it
and puts the position back. The player is audible while this runs: turn it down first with
scripts/probes/app-audio.ps1.
#>
param(
    [Parameter(Mandatory = $true)][string]$App,
    [int]$Seeks = 12,
    [int]$LowMs = 20000,
    [int]$HighMs = 60000,
    [int]$GapMs = 1800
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

$status = { $session.GetPlaybackInfo().PlaybackStatus.ToString() }
$before = $session.GetTimelineProperties()
$wasPlaying = (& $status) -eq 'Playing'
$backTo = [Math]::Round($before.Position.TotalMilliseconds)
$endMs = [Math]::Round($before.EndTime.TotalMilliseconds)
if ($HighMs + 200 * $Seeks + 5000 -gt $endMs) { "the track is too short for -HighMs $HighMs (it ends at $endMs ms)"; exit 2 }

if (-not $wasPlaying) {
    [void](Await ($session.TryPlayAsync()) ([bool]))
    $waited = 0
    while ((& $status) -ne 'Playing' -and $waited -lt 3000) { Start-Sleep -Milliseconds 50; $waited += 50 }
    if ((& $status) -ne 'Playing') { "the player did not start"; exit 3 }
    Start-Sleep -Milliseconds 1500
}

$took = New-Object System.Collections.Generic.List[double]
$first = New-Object System.Collections.Generic.List[double]
for ($i = 0; $i -lt $Seeks; $i++) {
    $forward = ($i % 2) -eq 0
    $target = $(if ($forward) { $HighMs } else { $LowMs }) + 200 * $i
    $t0 = [DateTimeOffset]::UtcNow
    $op = $session.TryChangePlaybackPositionAsync([long]$target * 10000)
    $answer = $asTaskGeneric.MakeGenericMethod([bool]).Invoke($null, @($op))
    $seen = @{}
    $reports = @()
    $watch = [System.Diagnostics.Stopwatch]::StartNew()
    $accepted = $null
    while ($watch.ElapsedMilliseconds -lt 1500) {
        if ($null -eq $accepted -and $answer.IsCompleted) { $accepted = $watch.ElapsedMilliseconds }
        $tl = $session.GetTimelineProperties()
        $key = "$($tl.Position.Ticks)|$($tl.LastUpdatedTime.UtcTicks)"
        if (-not $seen.ContainsKey($key) -and $tl.LastUpdatedTime -gt $t0) {
            $seen[$key] = $true
            $afterMs = ($tl.LastUpdatedTime - $t0).TotalMilliseconds
            $offMs = $tl.Position.TotalMilliseconds - $target
            $reports += [pscustomobject]@{ After = $afterMs; Off = $offMs; Took = $afterMs - $offMs; SeenAt = $watch.ElapsedMilliseconds }
        }
        Start-Sleep -Milliseconds 10
    }
    $way = $(if ($forward) { 'forward' } else { 'back' })
    if ($reports.Count -eq 0) { "seek $($i + 1) $way to $target ms: no report in 1500 ms"; continue }
    $line = ($reports | ForEach-Object { "[U-t0={0:N0} P-X={1:N0} took={2:N0} seen@{3}]" -f $_.After, $_.Off, $_.Took, $_.SeenAt }) -join ' '
    "seek $($i + 1) $way to $target ms, answered within $accepted ms: $line"
    $first.Add($reports[0].Took)
    $took.Add($reports[$reports.Count - 1].Took)
    $rest = $GapMs - 1500
    if ($rest -gt 0) { Start-Sleep -Milliseconds $rest }
}

function Summary($name, $values) {
    if ($values.Count -eq 0) { "${name}: nothing measured"; return }
    $sorted = @($values | Sort-Object)
    $middle = [int][Math]::Floor($sorted.Count / 2)
    $median = $(if ($sorted.Count % 2 -eq 1) { $sorted[$middle] } else { ($sorted[$middle - 1] + $sorted[$middle]) / 2 })
    "{0}: n={1} min={2:N0} median={3:N0} max={4:N0} ms" -f $name, $sorted.Count, $sorted[0], $median, $sorted[$sorted.Count - 1]
}
Summary 'took, by the first report after each seek' $first
Summary 'took, by the last report within 1500 ms' $took

if (-not $wasPlaying) { [void](Await ($session.TryPauseAsync()) ([bool])); Start-Sleep -Milliseconds 400 }
[void](Await ($session.TryChangePlaybackPositionAsync([long]$backTo * 10000)) ([bool]))
Start-Sleep -Milliseconds 500
$tl = $session.GetTimelineProperties()
"left $(& $status) at $([Math]::Round($tl.Position.TotalMilliseconds)) ms (was at $backTo ms)"
