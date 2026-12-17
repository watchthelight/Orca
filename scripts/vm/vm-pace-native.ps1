# <wtl> project: orca | file: scripts/vm/vm-pace-native.ps1 | author: watchthelight </wtl>
# Measures the frame pacing of the native program inside the test machine (with the laptop's GPU
# shared to it), so no window opens on this desktop. It is the native counterpart of
# scripts/vm/vm-node.ps1 running scripts/motion/pace.mjs: it copies the program in, runs
# scripts/probes/pace-drive.ps1 for each case and run in the machine's signed-in session through
# a scheduled task, and copies back each run's frame record (<case>-<run>.frames) and marks
# (<case>-<run>.marks.json) and the log. scripts/motion/pace-native.py reads those.
#
#   powershell.exe -File scripts\vm\vm-pace-native.ps1 -Exe <orca-native.exe> -Out <folder>
#       [-Runs 3] [-Cases drag,row-drag,next-track,screen,idle] [-Name orca-native.exe] [-Prep '<steps>'] [-Set 'NAME=VALUE','...']
#
# The cases drive a Pod with the simulated player, a 1100 by 740 window at 40,40, and a profile
# that has been through the intro: those switches are read by a build with debug assertions on
# (cargo build --release with CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true); a plain release
# build reads none of them, so only its idle case and the title bar can be run: pass -Set ''
# and -Cases drag,idle. One start first is not counted: the machine's first start of a build.
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [Parameter(Mandatory = $true)][string]$Out,
    [int]$Runs = 3,
    [string[]]$Cases = @('drag', 'row-drag', 'next-track', 'screen', 'idle'),
    [string]$Name = 'orca-native.exe',
    [string]$Prep = '',
    [string[]]$Set = @('ORCA_DEV_PLAYER=sim', 'ORCA_DEV_ACCOUNTS=off', 'ORCA_DEV_MANY=1', 'ORCA_DEV_SIZE=1100x740', 'ORCA_DEV_AT=40,40'),
    [string]$Root = 'C:\OrcaVM',
    [string]$Machine = 'orca-test',
    [int]$TimeoutMin = 20
)
$ErrorActionPreference = 'Stop'
# powershell.exe -File hands 'A=1','B=2' over as one text 'A=1,B=2'; a comma before NAME= splits it.
$Set = @($Set | ForEach-Object { $_ -split ',(?=[A-Za-z_0-9]+=)' } | Where-Object { $_ -ne '' })
$Cases = @($Cases | ForEach-Object { $_ -split ',' } | Where-Object { $_ -ne '' })
$credential = Import-Clixml (Join-Path $Root 'guest.xml')
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$session = New-PSSession -VMName $Machine -Credential $credential
try {
    $busy = Invoke-Command -Session $session -ScriptBlock { @(Get-Process -Name 'orca', 'Orca', 'orca-native' -ErrorAction SilentlyContinue).Count }
    if ($busy -gt 0) { throw "an Orca is running in $Machine; one job at a time" }
    # A system dialog left on the machine (PickerHost, 'Windows Security') dims the screen and takes
    # every mouse press and every UI Automation call away from the program: close it first.
    Invoke-Command -Session $session -ScriptBlock { Get-Process -Name PickerHost -ErrorAction SilentlyContinue | Stop-Process -Force }
    $runId = Get-Date -Format 'yyyyMMdd-HHmmss'
    $inside = "C:\orca\pace\$runId"
    Invoke-Command -Session $session -ScriptBlock { param($d) New-Item -ItemType Directory -Force $d, "$d\out", "$d\warm", "$d\data" | Out-Null } -ArgumentList $inside
    Copy-Item -ToSession $session -Path (Resolve-Path $Exe) -Destination "$inside\$Name" -Force
    Copy-Item -ToSession $session -Path (Join-Path $repo 'scripts\probes\pace-drive.ps1') -Destination $inside -Force
    $profile = '{"orca.intro-seen":"2.0.0","orca.name":"Pace"}'
    Invoke-Command -Session $session -ScriptBlock { param($d, $p) Set-Content -Path "$d\data\profile.json" -Value $p -Encoding ascii } -ArgumentList $inside, $profile
    $sets = ($Set | ForEach-Object { "'$_'" }) -join ','
    $sets = ($sets + $(if ($sets -ne '') { ',' } else { '' }) + "'ORCA_DEV_DATA_DIR=$inside\data'")
    $caseList = ($Cases | ForEach-Object { "'$_'" }) -join ','
    $script = @"
`$ErrorActionPreference = 'Continue'
Add-Type -Name P -Namespace W -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);'
[W.P]::SetCursorPos(0, 0) | Out-Null
`$log = '$inside\out\log.txt'
foreach (`$run in 0..$Runs) {
    foreach (`$case in @($caseList)) {
        [W.P]::SetCursorPos(0, 0) | Out-Null
        `$folder = if (`$run -eq 0) { '$inside\warm' } else { '$inside\out' }
        & '$inside\pace-drive.ps1' -Exe '$inside\$Name' -OutDir `$folder -Case `$case -Run `$run -Prep '$Prep' -Set @($sets) *>> `$log
        Start-Sleep -Seconds 2
    }
}
'done' | Set-Content '$inside\done.txt'
"@
    Invoke-Command -Session $session -ScriptBlock {
        param($dir, $script)
        Set-Content -Path "$dir\run.ps1" -Encoding ascii -Value $script
        $user = (Get-CimInstance Win32_ComputerSystem).UserName
        schtasks.exe /Create /F /TN OrcaPace /SC ONCE /ST 23:59 /RU $user /IT /TR "powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$dir\run.ps1`"" | Out-Null
        schtasks.exe /Run /TN OrcaPace | Out-Null
    } -ArgumentList $inside, $script
    $until = (Get-Date).AddMinutes($TimeoutMin)
    do {
        Start-Sleep -Seconds 5
        $done = Invoke-Command -Session $session -ScriptBlock { param($d) Test-Path "$d\done.txt" } -ArgumentList $inside
    } while (-not $done -and (Get-Date) -lt $until)
    New-Item -ItemType Directory -Force $Out | Out-Null
    $files = Invoke-Command -Session $session -ScriptBlock { param($d) Get-ChildItem "$d\out" -File | Where-Object { $_.Extension -in '.frames', '.json', '.txt' } } -ArgumentList $inside
    foreach ($file in $files) { Copy-Item -FromSession $session -Path $file.FullName -Destination $Out -Force }
    if (-not $done) { throw "the run did not finish in $TimeoutMin minutes; what it had is in $Out" }
    Get-Content (Join-Path $Out 'log.txt') | Select-Object -Last 30
}
finally {
    Remove-PSSession $session
}
