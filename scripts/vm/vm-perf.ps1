# <wtl> project: orca | file: scripts/vm/vm-perf.ps1 | author: watchthelight </wtl>
# Measures a build of Orca inside the test machine (with the laptop's GPU shared to it), so no
# window opens on this desktop: how long until its window shows content, and what its process
# tree costs in memory and processor time once it sits idle, over several starts. Runs
# scripts/probes/window-capture.ps1 in the machine's signed-in session through a scheduled task
# and copies its capture.json back.
#
#   powershell.exe -File scripts\vm\vm-perf.ps1 -Exe <Orca.exe> -Out <folder> [-Runs 5]
#       [-IdleSeconds 15] [-Name Orca.exe] [-Set 'NAME=VALUE','...']
#
# One start first is not counted: it is the machine's first start of that build (caches,
# first-start downloads). The build is copied in under -Name, so a release build keeps the name
# it ships with.
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [Parameter(Mandatory = $true)][string]$Out,
    [int]$Runs = 5,
    [int]$IdleSeconds = 15,
    [int]$DurationMs = 6000,
    [string]$Name = 'Orca.exe',
    [string[]]$Set = @(),
    [string]$Root = 'C:\OrcaVM',
    [string]$Machine = 'orca-test',
    [int]$TimeoutMin = 30
)
$ErrorActionPreference = 'Stop'
# powershell.exe -File hands 'A=1','B=2' over as one text 'A=1,B=2'; a comma before NAME= splits it.
$Set = @($Set | ForEach-Object { $_ -split ',(?=[A-Za-z_0-9]+=)' } | Where-Object { $_ -ne '' })
$credential = Import-Clixml (Join-Path $Root 'guest.xml')
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$session = New-PSSession -VMName $Machine -Credential $credential
try {
    $runId = Get-Date -Format 'yyyyMMdd-HHmmss'
    $inside = "C:\orca\perf\$runId"
    Invoke-Command -Session $session -ScriptBlock { param($d) New-Item -ItemType Directory -Force $d, "$d\warm", "$d\out" | Out-Null } -ArgumentList $inside
    Copy-Item -ToSession $session -Path (Resolve-Path $Exe) -Destination "$inside\$Name" -Force
    Copy-Item -ToSession $session -Path (Join-Path $repo 'scripts\probes\window-capture.ps1') -Destination $inside -Force
    $sets = ($Set | ForEach-Object { "'$_'" }) -join ','
    if ($sets -eq '') { $sets = '@()' } else { $sets = "@($sets)" }
    $script = @"
`$ErrorActionPreference = 'Continue'
Add-Type -Name P -Namespace W -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);'
[W.P]::SetCursorPos(0, 0) | Out-Null
& '$inside\window-capture.ps1' -Exe '$inside\$Name' -OutDir '$inside\warm' -DurationMs $DurationMs -Set $sets | Out-Null
& '$inside\window-capture.ps1' -Exe '$inside\$Name' -OutDir '$inside\out' -DurationMs $DurationMs -IdleSeconds $IdleSeconds -Runs $Runs -Set $sets *> '$inside\out\log.txt'
'done' | Set-Content '$inside\done.txt'
"@
    Invoke-Command -Session $session -ScriptBlock {
        param($dir, $script)
        Set-Content -Path "$dir\run.ps1" -Encoding ascii -Value $script
        $user = (Get-CimInstance Win32_ComputerSystem).UserName
        schtasks.exe /Create /F /TN OrcaPerf /SC ONCE /ST 23:59 /RU $user /IT /TR "powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$dir\run.ps1`"" | Out-Null
        schtasks.exe /Run /TN OrcaPerf | Out-Null
    } -ArgumentList $inside, $script
    $until = (Get-Date).AddMinutes($TimeoutMin)
    do {
        Start-Sleep -Seconds 10
        $done = Invoke-Command -Session $session -ScriptBlock { param($d) Test-Path "$d\done.txt" } -ArgumentList $inside
    } while (-not $done -and (Get-Date) -lt $until)
    New-Item -ItemType Directory -Force $Out | Out-Null
    $files = Invoke-Command -Session $session -ScriptBlock { param($d) Get-ChildItem "$d\out" -File -Filter '*.json'; Get-ChildItem "$d\out" -File -Filter '*.txt' } -ArgumentList $inside
    foreach ($file in $files) { Copy-Item -FromSession $session -Path $file.FullName -Destination $Out -Force }
    if (-not $done) { throw "the run did not finish in $TimeoutMin minutes; what it had is in $Out" }
    Get-Content (Join-Path $Out 'log.txt') | Select-Object -Last 12
}
finally {
    Remove-PSSession $session
}
