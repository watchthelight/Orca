# <wtl> project: orca | file: scripts/vm/new-test-vm.ps1 | author: watchthelight </wtl>
# Makes the Hyper-V machine Orca's window tests and captures run in, so they never take the
# pointer or the focus on the owner's desktop (his word of 2026-12-13). Windows 11 Enterprise
# evaluation from Microsoft's own ISO, installed without questions (scripts/vm/autounattend.xml),
# Generation 2 with Secure Boot and a virtual TPM, on the Default Switch.
#
#   powershell.exe -File scripts\vm\new-test-vm.ps1 -Iso C:\OrcaVM\win11-eval.iso
#
# Needs an elevated Windows PowerShell 5.1 with the Hyper-V module. The machine's local password
# is made here and kept next to the machine, encrypted for this Windows user (DPAPI), as
# <Root>\guest.xml. Nothing about the machine goes into the repository. It ends when Windows in
# the machine answers through PowerShell Direct, which takes about 20 to 40 minutes.
param(
    [Parameter(Mandatory = $true)][string]$Iso,
    [string]$Root = 'C:\OrcaVM',
    [string]$Name = 'orca-test',
    [int]$MemoryGB = 6,
    [int]$Cpus = 4,
    [int]$DiskGB = 64,
    [int]$TimeoutMin = 75
)
$ErrorActionPreference = 'Stop'
if (-not (Get-CimInstance Win32_ComputerSystem).HypervisorPresent) {
    throw 'the hypervisor is not running: turn on Intel Virtual Technology (VT-x) in the firmware settings'
}
New-Item -ItemType Directory -Force $Root | Out-Null
$answerIso = Join-Path $Root 'answer.iso'
$existing = Get-VM -Name $Name -ErrorAction SilentlyContinue
if ($existing) {
    # Made by an earlier run that could not start it: start it now with the password and the
    # answer disc that run made.
    if ($existing.State -ne 'Off') { throw "a machine named $Name exists already and is running" }
    $credential = Import-Clixml (Join-Path $Root 'guest.xml')
    $answerDir = Join-Path $Root 'answer'
} else {

# A password for this machine only.
$alphabet = [char[]]'ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789'
$bytes = New-Object byte[] 20
[Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($bytes)
$plain = -join ($bytes | ForEach-Object { $alphabet[$_ % $alphabet.Length] })
$user = 'tester'
$credential = New-Object Management.Automation.PSCredential ($user, (ConvertTo-SecureString $plain -AsPlainText -Force))
$credential | Export-Clixml (Join-Path $Root 'guest.xml')

# The answer file on a small disc of its own: Windows Setup looks for it at the root of every
# removable drive.
$answerDir = Join-Path $Root 'answer'
New-Item -ItemType Directory -Force $answerDir | Out-Null
$template = Get-Content -Raw (Join-Path $PSScriptRoot 'autounattend.xml')
$filled = $template.Replace('__USER__', $user).Replace('__PASSWORD__', [Security.SecurityElement]::Escape($plain))
[IO.File]::WriteAllText((Join-Path $answerDir 'autounattend.xml'), $filled, (New-Object Text.UTF8Encoding $false))

Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Runtime.InteropServices.ComTypes;
public static class IsoWriter {
    public static void Write(string path, object image, int blockSize, int blocks) {
        IStream stream = (IStream)image;
        byte[] buffer = new byte[blockSize];
        using (FileStream file = File.Create(path)) {
            for (int i = 0; i < blocks; i++) {
                stream.Read(buffer, blockSize, IntPtr.Zero);
                file.Write(buffer, 0, blockSize);
            }
        }
    }
}
'@
$fs = New-Object -ComObject IMAPI2FS.MsftFileSystemImage
$fs.FileSystemsToCreate = 3  # ISO 9660 and Joliet
$fs.VolumeName = 'ANSWER'
$fs.Root.AddTree($answerDir, $false)
$result = $fs.CreateResultImage()
[IsoWriter]::Write($answerIso, $result.ImageStream, $result.BlockSize, $result.TotalBlocks)
# The disc holds the password in plain text: it is removed once Windows is installed.

$vhd = Join-Path $Root "$Name.vhdx"
New-VM -Name $Name -Generation 2 -MemoryStartupBytes ($MemoryGB * 1GB) -NewVHDPath $vhd `
    -NewVHDSizeBytes ($DiskGB * 1GB) -SwitchName 'Default Switch' -Path $Root | Out-Null
Set-VM -Name $Name -StaticMemory -ProcessorCount $Cpus -AutomaticCheckpointsEnabled $false `
    -AutomaticStartAction Nothing -AutomaticStopAction ShutDown
Set-VMFirmware -VMName $Name -EnableSecureBoot On -SecureBootTemplate MicrosoftWindows
Set-VMKeyProtector -VMName $Name -NewLocalKeyProtector
Enable-VMTPM -VMName $Name
Enable-VMIntegrationService -VMName $Name -Name 'Guest Service Interface'
Set-VMVideo -VMName $Name -HorizontalResolution 1920 -VerticalResolution 1080 -ResolutionType Single
$setup = Add-VMDvdDrive -VMName $Name -Path $Iso -Passthru
Add-VMDvdDrive -VMName $Name -Path $answerIso
Set-VMFirmware -VMName $Name -FirstBootDevice $setup
}

Start-VM -Name $Name
# "Press any key to boot from CD or DVD": Enter, a few times, through the machine's keyboard.
$keyboard = Get-CimInstance -Namespace root\virtualization\v2 -ClassName Msvm_Keyboard |
    Where-Object { $_.SystemName -eq (Get-VM -Name $Name).Id.Guid.ToUpper() }
for ($i = 0; $i -lt 20; $i++) {
    Start-Sleep -Milliseconds 700
    if ($keyboard) { Invoke-CimMethod -InputObject $keyboard -MethodName TypeKey -Arguments @{ keyCode = [uint32]13 } | Out-Null }
}

$until = (Get-Date).AddMinutes($TimeoutMin)
while ((Get-Date) -lt $until) {
    Start-Sleep -Seconds 30
    try {
        $answer = Invoke-Command -VMName $Name -Credential $credential -ScriptBlock { $env:COMPUTERNAME } -ErrorAction Stop
        if ($answer) {
            Get-VMDvdDrive -VMName $Name | Where-Object { $_.Path -eq $answerIso } | Remove-VMDvdDrive
            Remove-Item -Force $answerIso
            if (Test-Path $answerDir) { Remove-Item -Recurse -Force $answerDir }
            "ready: $Name answers as $answer"
            return
        }
    } catch { }
}
throw "the machine did not answer within $TimeoutMin minutes"
