# <wtl> project: orca | file: scripts/vm/vm-node.ps1 | author: watchthelight </wtl>
# Runs one of the repository's Node scripts inside the test machine, in its signed-in session,
# so whatever window the script opens opens there and not on this desktop. The script and the
# program are copied in at the same places relative to a copy of the repository's root, so a
# script that finds the program by a relative path finds it. What the script prints comes back
# in <Out>\log.txt, and any files it writes under -Collect come back too.
#
#   powershell.exe -File scripts\vm\vm-node.ps1 -Script scripts\motion\pace.mjs `
#       -Exe target\ref256\release\orca.exe -ExeAt target\debug\orca.exe -Out C:\caps\pace `
#       -Arguments 'v256','0,0'
param(
    [Parameter(Mandatory = $true)][string]$Script,
    [Parameter(Mandatory = $true)][string]$Out,
    [string]$Exe = '',
    [string]$ExeAt = '',
    [string[]]$Arguments = @(),
    [string]$Collect = '',
    [string]$Root = 'C:\OrcaVM',
    [string]$Machine = 'orca-test',
    [int]$TimeoutMin = 30
)
$ErrorActionPreference = 'Stop'
$credential = Import-Clixml (Join-Path $Root 'guest.xml')
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$session = New-PSSession -VMName $Machine -Credential $credential
try {
    $runId = Get-Date -Format 'yyyyMMdd-HHmmss'
    $inside = "C:\orca\node\$runId"
    $scriptAt = Join-Path $inside $Script
    Invoke-Command -Session $session -ScriptBlock { param($d, $s) New-Item -ItemType Directory -Force $d, (Split-Path $s) | Out-Null } -ArgumentList $inside, $scriptAt
    $node = (Get-Command node).Source
    Copy-Item -ToSession $session -Path $node -Destination "$inside\node.exe" -Force
    Copy-Item -ToSession $session -Path (Join-Path $repo $Script) -Destination $scriptAt -Force
    if ($Exe -ne '') {
        $exeAt = Join-Path $inside $ExeAt
        Invoke-Command -Session $session -ScriptBlock { param($p) New-Item -ItemType Directory -Force (Split-Path $p) | Out-Null } -ArgumentList $exeAt
        Copy-Item -ToSession $session -Path (Resolve-Path $Exe) -Destination $exeAt -Force
    }
    $quoted = ($Arguments | ForEach-Object { "`"$_`"" }) -join ' '
    Invoke-Command -Session $session -ScriptBlock {
        param($dir, $scriptAt, $quoted)
        $park = @'
Add-Type -Name P -Namespace W -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);'
[W.P]::SetCursorPos(0, 0) | Out-Null
'@
        Set-Content -Path "$dir\park.ps1" -Encoding ascii -Value $park
        $cmd = "@echo off`r`ncd /d $dir`r`npowershell.exe -NoProfile -ExecutionPolicy Bypass -File park.ps1`r`nnode.exe `"$scriptAt`" $quoted > `"$dir\log.txt`" 2>&1`r`necho done> `"$dir\done.txt`""
        Set-Content -Path "$dir\run.cmd" -Encoding ascii -Value $cmd
        $user = (Get-CimInstance Win32_ComputerSystem).UserName
        schtasks.exe /Create /F /TN OrcaNode /SC ONCE /ST 23:59 /RU $user /IT /TR "cmd.exe /c `"$dir\run.cmd`"" | Out-Null
        schtasks.exe /Run /TN OrcaNode | Out-Null
    } -ArgumentList $inside, $scriptAt, $quoted
    $until = (Get-Date).AddMinutes($TimeoutMin)
    do {
        Start-Sleep -Seconds 10
        $done = Invoke-Command -Session $session -ScriptBlock { param($d) Test-Path "$d\done.txt" } -ArgumentList $inside
    } while (-not $done -and (Get-Date) -lt $until)
    New-Item -ItemType Directory -Force $Out | Out-Null
    Copy-Item -FromSession $session -Path "$inside\log.txt" -Destination $Out -Force -ErrorAction SilentlyContinue
    if ($Collect -ne '') {
        Copy-Item -FromSession $session -Path (Join-Path $inside $Collect) -Destination $Out -Recurse -Force -ErrorAction SilentlyContinue
    }
    if (-not $done) { throw "the run did not finish in $TimeoutMin minutes; what it had is in $Out" }
    Get-Content (Join-Path $Out 'log.txt') | Select-Object -Last 20
}
finally {
    Remove-PSSession $session
}
