# <wtl> project: orca | file: scripts/vm/vm-capture.ps1 | author: watchthelight </wtl>
# Takes design captures of Orca inside the test machine (scripts/vm/new-test-vm.ps1), so no window
# opens on this desktop. Copies the program and the probes in through PowerShell Direct, runs
# scripts/vm/capture-jobs.ps1 in the machine's signed-in session through a scheduled task, waits,
# and copies the pictures back to -Out.
#
#   powershell.exe -File scripts\vm\vm-capture.ps1 -Exe target\debug\orca.exe -Jobs jobs.txt -Out C:\caps
#
# The program wants the pages inside it: build it with the laboratory for this,
#   pnpm -C apps/desktop tauri build --debug --no-bundle --config src-tauri/tauri.lab.conf.json
# -Scale sets the machine's display to 100, 125, 150 or 200 percent first (a sign-out and back in).
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [Parameter(Mandatory = $true)][string]$Jobs,
    [Parameter(Mandatory = $true)][string]$Out,
    [string]$Root = 'C:\OrcaVM',
    [string]$Name = 'orca-test',
    [ValidateSet(0, 100, 125, 150, 200)][int]$Scale = 0,
    [string]$Extra = '',
    [int]$TimeoutMin = 30
)
$ErrorActionPreference = 'Stop'
$credential = Import-Clixml (Join-Path $Root 'guest.xml')
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$session = New-PSSession -VMName $Name -Credential $credential
try {
    $inside = 'C:\orca'
    $runId = Get-Date -Format 'yyyyMMdd-HHmmss'
    $outInside = "$inside\out-$runId"
    Invoke-Command -Session $session -ScriptBlock { param($d) New-Item -ItemType Directory -Force $d | Out-Null } -ArgumentList $inside
    Copy-Item -ToSession $session -Path (Resolve-Path $Exe) -Destination "$inside\orca.exe" -Force
    foreach ($file in @('scripts\probes\window-capture.ps1', 'scripts\probes\window-maximize.ps1', 'scripts\vm\capture-jobs.ps1')) {
        Copy-Item -ToSession $session -Path (Join-Path $repo $file) -Destination $inside -Force
    }
    Copy-Item -ToSession $session -Path (Resolve-Path $Jobs) -Destination "$inside\jobs.txt" -Force

    if ($Scale -ne 0) {
        $dpi = [int](96 * $Scale / 100)
        Invoke-Command -Session $session -ScriptBlock {
            param($dpi)
            $key = 'HKCU:\Control Panel\Desktop'
            Set-ItemProperty $key -Name LogPixels -Value $dpi -Type DWord
            Set-ItemProperty $key -Name Win8DpiScaling -Value 1 -Type DWord
            # The new scale takes effect at the next sign-in; the machine signs in by itself.
            shutdown.exe /r /t 0 | Out-Null
        } -ArgumentList $dpi
        Remove-PSSession $session
        # The machine takes a moment to go down. A session opened before it did breaks under
        # the next command, so wait until its uptime has started again from nothing.
        $down = (Get-Date).AddMinutes(3)
        do { Start-Sleep -Seconds 3 } while ((Get-VM -Name $Name).Uptime.TotalSeconds -gt 90 -and (Get-Date) -lt $down)
        Start-Sleep -Seconds 20
        $until = (Get-Date).AddMinutes(5)
        do {
            Start-Sleep -Seconds 5
            try { $session = New-PSSession -VMName $Name -Credential $credential -ErrorAction Stop } catch { $session = $null }
        } while ($null -eq $session -and (Get-Date) -lt $until)
        if ($null -eq $session) { throw 'the machine did not come back after the restart' }
        Start-Sleep -Seconds 25  # the desktop of the automatic sign-in
    }

    Invoke-Command -Session $session -ScriptBlock {
        param($inside, $outInside, $extra, $user)
        $arguments = "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$inside\capture-jobs.ps1`" -Exe `"$inside\orca.exe`" -Jobs `"$inside\jobs.txt`" -Out `"$outInside`""
        if ($extra -ne '') { $arguments += " -Extra `"$extra`"" }
        $action = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument $arguments
        $principal = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Limited
        Register-ScheduledTask -TaskName 'orca-capture' -Action $action -Principal $principal -Force | Out-Null
        Start-ScheduledTask -TaskName 'orca-capture'
    } -ArgumentList $inside, $outInside, $Extra, $credential.UserName

    $until = (Get-Date).AddMinutes($TimeoutMin)
    do {
        Start-Sleep -Seconds 10
        $done = Invoke-Command -Session $session -ScriptBlock { param($d) Test-Path "$d\done.txt" } -ArgumentList $outInside
    } while (-not $done -and (Get-Date) -lt $until)
    if (-not $done) { throw "the captures did not finish within $TimeoutMin minutes" }

    New-Item -ItemType Directory -Force $Out | Out-Null
    Copy-Item -FromSession $session -Path "$outInside\*" -Destination $Out -Force
    Get-Content (Join-Path $Out 'log.txt')
} finally {
    if ($session) { Remove-PSSession $session }
}
