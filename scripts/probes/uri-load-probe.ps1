# <wtl> project: orca | file: scripts/probes/uri-load-probe.ps1 | author: watchthelight </wtl>
<#
Live check of what a player does when its registered URI scheme is opened, watched through GSMTC.

  powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/probes/uri-load-probe.ps1 -App TIDAL -Uri tidal://track/19754278
  ... -App Spotify -Uri spotify:track:<id> -WatchSeconds 8

It records the state before, opens the URI the way a browser link would (ShellExecute), then logs
every change of title, status and position it sees, plus which process owns the foreground window
before and after. It does not pause or restore anything; do that by hand afterwards.
#>
param(
    [Parameter(Mandatory = $true)][string]$App,
    [Parameter(Mandatory = $true)][string]$Uri,
    [double]$WatchSeconds = 8
)

Add-Type -AssemblyName System.Runtime.WindowsRuntime
Add-Type -Namespace Orca -Name Win -MemberDefinition @'
[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
'@
function Foreground {
    $h = [Orca.Win]::GetForegroundWindow()
    $procId = 0
    [void][Orca.Win]::GetWindowThreadProcessId($h, [ref]$procId)
    try { (Get-Process -Id $procId -ErrorAction Stop).ProcessName } catch { "pid $procId" }
}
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
function Find { foreach ($s in $mgr.GetSessions()) { if ($s.SourceAppUserModelId -like "*$App*") { return $s } }; $null }
function Snapshot {
    $s = Find
    if (-not $s) { return 'no session' }
    $mp = Await ($s.TryGetMediaPropertiesAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties])
    $tl = $s.GetTimelineProperties()
    $title = if ($mp) { "$($mp.Title) / $($mp.Artist)" } else { '(none)' }
    "$($s.GetPlaybackInfo().PlaybackStatus) | $title | end=$([Math]::Round($tl.EndTime.TotalMilliseconds)) | pos=$([Math]::Round($tl.Position.TotalMilliseconds / 500) * 500)"
}

"before: $(Snapshot)"
"foreground before: $(Foreground)"
$sw = [Diagnostics.Stopwatch]::StartNew()
Start-Process $Uri
"opened $Uri"
$last = ''
while ($sw.Elapsed.TotalSeconds -lt $WatchSeconds) {
    $now = Snapshot
    if ($now -ne $last) { "  +$([int]$sw.ElapsedMilliseconds) ms: $now"; $last = $now }
    Start-Sleep -Milliseconds 50
}
"foreground after: $(Foreground)"
"after: $(Snapshot)"
