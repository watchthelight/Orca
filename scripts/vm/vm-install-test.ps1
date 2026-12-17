# <wtl> project: orca | file: scripts/vm/vm-install-test.ps1 | author: watchthelight </wtl>
# Runs the real install cases of the native program inside the test machine (scripts/vm/
# new-test-vm.ps1), so no window opens on this desktop. Each case starts from a cleaned machine
# (the machine cannot take checkpoints with the GPU shared to it): it copies the files in through
# PowerShell Direct, runs scripts/vm/install-test-guest.ps1 in the signed-in session through a
# scheduled task, and copies back result.json, log.txt and the pictures.
#
#   powershell.exe -File scripts\vm\vm-install-test.ps1 -Native <orca-native.exe> -Out <folder>
#       [-Nsis <setup.exe>] [-Cases 1,2,3,3b] [-Old256 <Orca.exe>] [-Version 2.6.0]
#
# Cases: 1 an older NSIS install replaced through its own uninstaller; 2 the released 2.5.6
# replaced in place; 3 as 1 with uninstall.exe renamed away; 3b as 1 with an uninstall.exe that
# ends with an error. -Nsis is a setup of an old Orca built with
#   $env:CARGO_TARGET_DIR = 'target\nsis010'
#   pnpm -C apps/desktop tauri build --bundles nsis --config '{"version":"0.1.0"}'
# (do not commit the version). Without -Old256 the 2.5.6 release is downloaded with gh and its
# SHA-256 checked against Orca-v2.5.6-SHA256SUMS.txt. One job at a time on the machine. The
# machine is cleaned of Orca again at the end.
param(
    [Parameter(Mandatory = $true)][string]$Native,
    [Parameter(Mandatory = $true)][string]$Out,
    [string]$Nsis = '',
    [string[]]$Cases = @('1', '2', '3', '3b'),
    [string]$Old256 = '',
    [string]$Version = '2.6.0',
    [string]$Root = 'C:\OrcaVM',
    [string]$Machine = 'orca-test',
    [int]$TimeoutMin = 8
)
$ErrorActionPreference = 'Stop'
$Cases = @($Cases | ForEach-Object { $_ -split ',' } | Where-Object { $_ -ne '' })
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
New-Item -ItemType Directory -Force $Out | Out-Null
$needOld = $Cases -contains '2'
$needNsis = @($Cases | Where-Object { $_ -in '1', '3', '3b' }).Count -gt 0
if ($needNsis -and $Nsis -eq '') { throw 'cases 1, 3 and 3b need -Nsis' }
if ($needOld -and $Old256 -eq '') {
    $download = Join-Path $Out 'download'
    New-Item -ItemType Directory -Force $download | Out-Null
    gh release download v2.5.6 --repo watchthelight/Orca -p Orca.exe -p Orca-v2.5.6-SHA256SUMS.txt --dir $download --clobber
    if ($LASTEXITCODE -ne 0) { throw 'could not download the 2.5.6 release' }
    $Old256 = Join-Path $download 'Orca.exe'
}
if ($needOld) {
    $sums = Get-Content (Join-Path (Split-Path -Parent $Old256) 'Orca-v2.5.6-SHA256SUMS.txt')
    $line = $sums | Where-Object { $_ -match '\sOrca\.exe$' } | Select-Object -First 1
    $want = ($line -split '\s+')[0].ToLowerInvariant()
    $have = (Get-FileHash -Algorithm SHA256 $Old256).Hash.ToLowerInvariant()
    if ($want -ne $have) { throw "SHA-256 of $Old256 is $have, the release says $want" }
    Write-Host "2.5.6 Orca.exe SHA-256 matches the release sums: $have"
}
$credential = Import-Clixml (Join-Path $Root 'guest.xml')
$session = New-PSSession -VMName $Machine -Credential $credential
$failed = 0

function Start-Guest($Session, [string]$Inside, [string]$Case, [string]$Version) {
    Invoke-Command -Session $Session -ScriptBlock {
        param($dir, $case, $version)
        $user = (Get-CimInstance Win32_ComputerSystem).UserName
        schtasks.exe /Create /F /TN OrcaInstallTest /SC ONCE /ST 23:59 /RU $user /IT /TR "powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$dir\install-test-guest.ps1`" -Case $case -Dir `"$dir`" -Version $version" | Out-Null
        schtasks.exe /Run /TN OrcaInstallTest | Out-Null
    } -ArgumentList $Inside, $Case, $Version
}

try {
    foreach ($case in $Cases) {
        $runId = Get-Date -Format 'yyyyMMdd-HHmmss'
        $inside = "C:\orca\installtest\case$case-$runId"
        Write-Host "case $case ..."
        Invoke-Command -Session $session -ScriptBlock {
            param($d)
            New-Item -ItemType Directory -Force $d | Out-Null
            Get-Process -Name PickerHost -ErrorAction SilentlyContinue | Stop-Process -Force
        } -ArgumentList $inside
        Copy-Item -ToSession $session -Path (Resolve-Path $Native) -Destination "$inside\native.exe" -Force
        if ($case -in '1', '3', '3b') { Copy-Item -ToSession $session -Path (Resolve-Path $Nsis) -Destination "$inside\nsis.exe" -Force }
        if ($case -eq '2') { Copy-Item -ToSession $session -Path (Resolve-Path $Old256) -Destination "$inside\old.exe" -Force }
        Copy-Item -ToSession $session -Path (Join-Path $repo 'scripts\vm\install-test-guest.ps1') -Destination $inside -Force
        Start-Guest $session $inside $case $Version
        $until = (Get-Date).AddMinutes($TimeoutMin)
        do {
            Start-Sleep -Seconds 4
            $done = Invoke-Command -Session $session -ScriptBlock { param($d) Test-Path "$d\done.txt" } -ArgumentList $inside
        } while (-not $done -and (Get-Date) -lt $until)
        $dest = Join-Path $Out "case$case"
        New-Item -ItemType Directory -Force $dest | Out-Null
        Copy-Item -FromSession $session -Path "$inside\out\*" -Destination $dest -Force -ErrorAction Continue
        if (-not $done) { Write-Host "case $case did not finish in $TimeoutMin minutes"; $failed++; continue }
        $result = Get-Content (Join-Path $dest 'result.json') -Raw | ConvertFrom-Json
        Write-Host ('case {0}: {1} passed, {2} failed' -f $case, $result.passed, $result.failed)
        foreach ($check in $result.checks) {
            Write-Host ('  {0}  {1}  {2}' -f $(if ($check.pass) { 'PASS' } else { 'FAIL' }), $check.name, $check.detail)
        }
        $failed += [int]$result.failed
    }
    # Leave the machine as it was found: nothing of Orca installed.
    $inside = "C:\orca\installtest\clean-$(Get-Date -Format 'yyyyMMdd-HHmmss')"
    Invoke-Command -Session $session -ScriptBlock { param($d) New-Item -ItemType Directory -Force $d | Out-Null } -ArgumentList $inside
    Copy-Item -ToSession $session -Path (Join-Path $repo 'scripts\vm\install-test-guest.ps1') -Destination $inside -Force
    Start-Guest $session $inside 'clean' $Version
    $until = (Get-Date).AddMinutes(2)
    do {
        Start-Sleep -Seconds 3
        $done = Invoke-Command -Session $session -ScriptBlock { param($d) Test-Path "$d\done.txt" } -ArgumentList $inside
    } while (-not $done -and (Get-Date) -lt $until)
    Invoke-Command -Session $session -ScriptBlock { schtasks.exe /Delete /F /TN OrcaInstallTest | Out-Null }
}
finally {
    Remove-PSSession $session
}
if ($failed -gt 0) { Write-Host "$failed check(s) failed"; exit 1 }
