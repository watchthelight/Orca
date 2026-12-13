# <wtl> project: orca | file: scripts/vm/capture-jobs.ps1 | author: watchthelight </wtl>
# Runs inside the test machine, in the signed-in user's session (scripts/vm/vm-capture.ps1 starts
# it there). Each job opens the design laboratory of the program in one state at one size with
# the simulated player and no accounts, captures the window with scripts/probes/window-capture.ps1
# and keeps the last picture as <Out>\<name>.png. Jobs are lines of the form
#
#   name;lab state;WIDTHxHEIGHT;x,y;maximize (0 or 1)
#
# Writes <Out>\done.txt at the end, which the host waits for.
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [Parameter(Mandatory = $true)][string]$Jobs,
    [Parameter(Mandatory = $true)][string]$Out,
    [string]$Extra = ''
)
$probes = $PSScriptRoot
New-Item -ItemType Directory -Force $Out | Out-Null
$log = Join-Path $Out 'log.txt'
foreach ($line in Get-Content $Jobs) {
    if ($line.Trim() -eq '' -or $line.StartsWith('#')) { continue }
    $name, $lab, $size, $at, $max = $line.Split(';')
    $work = Join-Path $env:TEMP ('orca-cap-' + $name)
    if (Test-Path $work) { Remove-Item -Recurse -Force $work }
    $set = @('ORCA_DEV_PLAYER=sim', 'ORCA_DEV_ACCOUNTS=off', 'ORCA_DEV_MANY=1', "ORCA_DEV_LAB=$lab", "ORCA_DEV_SIZE=$size", "ORCA_DEV_AT=$at")
    if ($Extra -ne '') { $set += $Extra.Split('|') }
    if ($max -eq '1') {
        Start-Process powershell.exe -WindowStyle Hidden -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', (Join-Path $probes 'window-maximize.ps1'), '-Path', $Exe, '-WaitMs', '2600') | Out-Null
    }
    & (Join-Path $probes 'window-capture.ps1') -Exe $Exe -OutDir $work -DurationMs 5200 -IntervalMs 300 -Set $set | Out-Null
    $last = Get-ChildItem $work -Filter '*.png' | Sort-Object Name | Select-Object -Last 1
    if ($last) {
        Copy-Item $last.FullName (Join-Path $Out ($name + '.png'))
        Add-Content $log "$name $($last.Name)"
    } else {
        Add-Content $log "$name no picture"
    }
}
Set-Content (Join-Path $Out 'done.txt') 'done'
