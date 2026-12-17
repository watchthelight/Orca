# <wtl> project: orca | file: scripts/vm/vm-shots.ps1 | author: watchthelight </wtl>
# Takes pictures of a build of Orca inside the test machine (with the laptop's GPU shared to it),
# so no window opens on this desktop. It is scripts/vm/vm-perf.ps1 with the pictures kept: it
# runs scripts/probes/window-capture.ps1 once in the machine's signed-in session through a
# scheduled task and copies back capture.json, log.txt and every PNG the run made.
#
#   powershell.exe -File scripts\vm\vm-shots.ps1 -Exe <Orca.exe> -Out <folder>
#       [-Name Orca.exe] [-Set 'NAME=VALUE','...'] [-Press 'accessible name'] [-Inspect]
#       [-DurationMs 3000] [-Steps 'Skip;Create a Pod'] [-ProfileFile <profile.json>]
#       [-SecondStart 'orca://join/K7VX4P']
#
# -Steps (separated by semicolons) presses those controls one after another and keeps a picture after each (step-01.png
# and on). -ProfileFile copies that file as profile.json into a data folder of its own inside the
# machine (the native program's small settings file) and points ORCA_DEV_DATA_DIR at it, so a
# run starts as a person who has been through the intro and gave a name.
#
# -SecondStart starts the program again with those arguments once the window shows, and takes a
# picture of the first copy (second.png): leave ORCA_DEV_MANY out of -Set for that, because the
# hand-over is what it looks at.
#
# -Press presses the control that has that accessible name once the window shows (what
# `-Inspect` lists), then the run goes on, so a picture shows the screen that follows. The
# machine is shared: one job at a time.
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [Parameter(Mandatory = $true)][string]$Out,
    [int]$DurationMs = 3000,
    [string]$Name = 'Orca.exe',
    [string[]]$Set = @(),
    [string]$Press = '',
    [string[]]$Steps = @(),
    [string]$ProfileFile = '',
    [string]$SecondStart = '',
    [switch]$Inspect,
    [string]$Root = 'C:\OrcaVM',
    [string]$Machine = 'orca-test',
    [int]$TimeoutMin = 10
)
$ErrorActionPreference = 'Stop'
# powershell.exe -File hands 'A=1','B=2' over as one text 'A=1,B=2'; a comma before NAME= splits it.
$Steps = @($Steps | ForEach-Object { $_ -split ';' } | Where-Object { $_ -ne '' })
$Set = @($Set | ForEach-Object { $_ -split ',(?=[A-Za-z_0-9]+=)' } | Where-Object { $_ -ne '' })
$credential = Import-Clixml (Join-Path $Root 'guest.xml')
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$session = New-PSSession -VMName $Machine -Credential $credential
try {
    $runId = Get-Date -Format 'yyyyMMdd-HHmmss'
    $inside = "C:\orca\shots\$runId"
    Invoke-Command -Session $session -ScriptBlock { param($d) New-Item -ItemType Directory -Force $d, "$d\out" | Out-Null } -ArgumentList $inside
    Copy-Item -ToSession $session -Path (Resolve-Path $Exe) -Destination "$inside\$Name" -Force
    Copy-Item -ToSession $session -Path (Join-Path $repo 'scripts\probes\window-capture.ps1') -Destination $inside -Force
    $sets = ($Set | ForEach-Object { "'$_'" }) -join ','
    if ($sets -eq '') { $sets = '@()' } else { $sets = "@($sets)" }
    $more = ''
    if ($Steps.Count -gt 0) { $more += ' -Steps ' + (($Steps | ForEach-Object { "'" + $_.Replace("'", "''") + "'" }) -join ',') }
    if ($ProfileFile -ne '') {
        Invoke-Command -Session $session -ScriptBlock { param($d) New-Item -ItemType Directory -Force "$d\data" | Out-Null } -ArgumentList $inside
        Copy-Item -ToSession $session -Path (Resolve-Path $ProfileFile) -Destination "$inside\data\profile.json" -Force
        $sets = $sets.TrimEnd(')') + $(if ($Set.Count -gt 0) { ',' } else { '' }) + "'ORCA_DEV_DATA_DIR=$inside\data')"
    }
    if ($Press -ne '') { $more += " -Press '" + $Press.Replace("'", "''") + "'" }
    if ($SecondStart -ne '') { $more += " -SecondStart '" + $SecondStart.Replace("'", "''") + "'" }
    if ($Inspect) { $more += ' -Inspect' }
    $script = @"
`$ErrorActionPreference = 'Continue'
Add-Type -Name P -Namespace W -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);'
[W.P]::SetCursorPos(0, 0) | Out-Null
& '$inside\window-capture.ps1' -Exe '$inside\$Name' -OutDir '$inside\out' -DurationMs $DurationMs -Set $sets$more *> '$inside\out\log.txt'
'done' | Set-Content '$inside\done.txt'
"@
    Invoke-Command -Session $session -ScriptBlock {
        param($dir, $script)
        Set-Content -Path "$dir\run.ps1" -Encoding ascii -Value $script
        $user = (Get-CimInstance Win32_ComputerSystem).UserName
        schtasks.exe /Create /F /TN OrcaShots /SC ONCE /ST 23:59 /RU $user /IT /TR "powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$dir\run.ps1`"" | Out-Null
        schtasks.exe /Run /TN OrcaShots | Out-Null
    } -ArgumentList $inside, $script
    $until = (Get-Date).AddMinutes($TimeoutMin)
    do {
        Start-Sleep -Seconds 3
        $done = Invoke-Command -Session $session -ScriptBlock { param($d) Test-Path "$d\done.txt" } -ArgumentList $inside
    } while (-not $done -and (Get-Date) -lt $until)
    New-Item -ItemType Directory -Force $Out | Out-Null
    $files = Invoke-Command -Session $session -ScriptBlock { param($d) Get-ChildItem "$d\out" -File | Where-Object { $_.Extension -in '.json', '.txt', '.png' } } -ArgumentList $inside
    foreach ($file in $files) { Copy-Item -FromSession $session -Path $file.FullName -Destination $Out -Force }
    if (-not $done) { throw "the run did not finish in $TimeoutMin minutes; what it had is in $Out" }
    Get-Content (Join-Path $Out 'log.txt') | Select-Object -Last 40
}
finally {
    Remove-PSSession $session
}
