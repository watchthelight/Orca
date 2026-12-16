# <wtl> project: orca | file: scripts/vm/vm-install-walk.ps1 | author: watchthelight </wtl>
# Tries the per-user installation (crates/install) inside the test machine
# (scripts/vm/new-test-vm.ps1), so nothing is installed on this computer. Copies a release
# build in under the name Orca-Install.exe, runs scripts/vm/install-walk.ps1 in the machine's
# signed-in session through a scheduled task, waits, and copies the log and the pictures back
# to -Out.
#
#   pwsh -File scripts\vm\vm-install-walk.ps1 -Exe target\release\orca.exe -Out C:\caps -Stage check
#
# The machine has to be running and signed in. TIDAL starts with it, and Windows then asks a
# firewall question that covers the screen and takes every click; the script closes that
# question's host (PickerHost) without answering it. Take a checkpoint first
# (Checkpoint-VM) and restore it afterwards to leave the machine as it was.
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [Parameter(Mandatory = $true)][string]$Out,
    [ValidateSet('check', 'all', 'shortcut', 'uninstall')][string]$Stage = 'check',
    [string]$Root = 'C:\OrcaVM',
    [string]$Name = 'orca-test',
    [int]$TimeoutMin = 8
)
$ErrorActionPreference = 'Stop'
$credential = Import-Clixml (Join-Path $Root 'guest.xml')
$session = New-PSSession -VMName $Name -Credential $credential
try {
    $inside = 'C:\orca\install-walk'
    Invoke-Command -Session $session -ArgumentList $inside -ScriptBlock {
        param($inside)
        New-Item -ItemType Directory -Force $inside | Out-Null
        if (Test-Path "$inside\out") { Get-ChildItem "$inside\out" -File | Remove-Item -Force }
        Get-Process PickerHost -ErrorAction SilentlyContinue | Stop-Process -Force
    }
    Copy-Item -ToSession $session -Path (Resolve-Path $Exe) -Destination "$inside\Orca-Install.exe" -Force
    Copy-Item -ToSession $session -Path (Join-Path $PSScriptRoot 'install-walk.ps1') -Destination "$inside\install-walk.ps1" -Force
    Invoke-Command -Session $session -ArgumentList $credential.UserName, $Stage, $inside -ScriptBlock {
        param($user, $stage, $inside)
        $arguments = "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File $inside\install-walk.ps1 -Stage $stage -Out $inside\out -Src $inside\Orca-Install.exe"
        $action = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument $arguments
        $principal = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Limited
        Register-ScheduledTask -TaskName 'orca-install-walk' -Action $action -Principal $principal -Force | Out-Null
        Start-ScheduledTask -TaskName 'orca-install-walk'
    }
    $until = (Get-Date).AddMinutes($TimeoutMin)
    do {
        Start-Sleep -Seconds 10
        $done = Invoke-Command -Session $session -ArgumentList $inside -ScriptBlock { param($inside) Test-Path "$inside\out\done.txt" }
    } while (-not $done -and (Get-Date) -lt $until)
    New-Item -ItemType Directory -Force $Out | Out-Null
    Copy-Item -FromSession $session -Path "$inside\out\*" -Destination $Out -Recurse -Force
    Invoke-Command -Session $session -ScriptBlock { Unregister-ScheduledTask -TaskName 'orca-install-walk' -Confirm:$false -ErrorAction SilentlyContinue }
    if (-not $done) { throw "the walk did not finish in $TimeoutMin minutes; what it wrote is in $Out" }
    "done; $((Get-ChildItem $Out | Measure-Object).Count) files in $Out"
} finally {
    Remove-PSSession $session
}
