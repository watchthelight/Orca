# <wtl> project: orca | file: scripts/probes/gsmtc-cmd.ps1 | author: watchthelight </wtl>
<#
Send one transport command to a media player through GSMTC and print the state afterwards.

  powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/probes/gsmtc-cmd.ps1 -App TIDAL -Do pause
  ... -App Spotify -Do seek -Ms 25800
  ... -App TIDAL -Do state

-Do is one of: state, play, pause, next, previous, seek (with -Ms). -Minimize also minimizes the
player's main window afterwards, which hands keyboard focus back to whatever was in front before.
#>
param(
    [Parameter(Mandatory = $true)][string]$App,
    [Parameter(Mandatory = $true)][ValidateSet('state', 'play', 'pause', 'next', 'previous', 'seek')][string]$Do,
    [double]$Ms = 0,
    [switch]$Minimize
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

$ok = $null
switch ($Do) {
    'play' { $ok = Await ($session.TryPlayAsync()) ([bool]) }
    'pause' { $ok = Await ($session.TryPauseAsync()) ([bool]) }
    'next' { $ok = Await ($session.TrySkipNextAsync()) ([bool]) }
    'previous' { $ok = Await ($session.TrySkipPreviousAsync()) ([bool]) }
    'seek' { $ok = Await ($session.TryChangePlaybackPositionAsync([long]($Ms * 10000))) ([bool]) }
}
if ($Do -ne 'state') { Start-Sleep -Milliseconds 500 }
$mp = Await ($session.TryGetMediaPropertiesAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties])
$tl = $session.GetTimelineProperties()
"$Do accepted=$ok -> $($session.GetPlaybackInfo().PlaybackStatus) | $($mp.Title) / $($mp.Artist) | pos=$([Math]::Round($tl.Position.TotalMilliseconds)) end=$([Math]::Round($tl.EndTime.TotalMilliseconds))"

if ($Minimize) {
    Add-Type -Namespace Orca -Name Show -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int cmd);'
    $name = if ($App -like '*TIDAL*') { 'TIDAL' } else { $App -replace '\.exe$', '' }
    $win = Get-Process -Name $name -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
    if ($win) { [void][Orca.Show]::ShowWindow($win.MainWindowHandle, 6); "minimized $($win.ProcessName)" } else { "no main window found for $name" }
}
