# <wtl> project: orca | file: scripts/vm/vm-presentmon.ps1 | author: watchthelight </wtl>
# Starts or stops a PresentMon record inside the test machine, so the frames a program hands
# to the display are timed the same way whatever draws them (WebView2 in 2.5.6, the native
# window in 2.6). PresentMon is an event-tracing session: it runs as SYSTEM with no window.
# Times are written as performance counter values (--qpc_time), the clock the pacing scripts
# mark their scenes with.
#
#   powershell.exe -File scripts\vm\vm-presentmon.ps1 -Start -PresentMon <PresentMon.exe>
#   (run the pacing script)
#   powershell.exe -File scripts\vm\vm-presentmon.ps1 -Stop -Out <folder>
#
# PresentMon (MIT, Intel) is not part of the repository; pass the console build from
# https://github.com/GameTechDev/PresentMon/releases.
param(
    [switch]$Start,
    [switch]$Stop,
    [string]$PresentMon = '',
    [string]$Out = '',
    [string]$Root = 'C:\OrcaVM',
    [string]$Machine = 'orca-test'
)
$ErrorActionPreference = 'Stop'
$credential = Import-Clixml (Join-Path $Root 'guest.xml')
$session = New-PSSession -VMName $Machine -Credential $credential
$inside = 'C:\orca\pm'
try {
    if ($Start) {
        Invoke-Command -Session $session -ScriptBlock { param($d) New-Item -ItemType Directory -Force $d | Out-Null; Remove-Item "$d\frames.csv" -ErrorAction SilentlyContinue } -ArgumentList $inside
        Copy-Item -ToSession $session -Path $PresentMon -Destination "$inside\PresentMon.exe" -Force
        Invoke-Command -Session $session -ScriptBlock {
            param($d)
            # In a machine that shares the graphics card through GPU-P (orca-test), the kernel's
            # display and GPU events never reach the record and PresentMon then writes no frame
            # at all, so only the program's own Present calls are tracked: the same for both
            # programs, measured 2026-12-17.
            $run = "`"$d\PresentMon.exe`" --session_name orcapm --stop_existing_session --no_console_stats --qpc_time --no_track_display --no_track_gpu --no_track_input --output_file `"$d\frames.csv`""
            schtasks.exe /Create /F /TN OrcaPresentMon /SC ONCE /ST 23:59 /RU SYSTEM /RL HIGHEST /TR $run | Out-Null
            schtasks.exe /Run /TN OrcaPresentMon | Out-Null
        } -ArgumentList $inside
        Start-Sleep -Seconds 3
        $up = Invoke-Command -Session $session -ScriptBlock { [bool](Get-Process PresentMon -ErrorAction SilentlyContinue) }
        if (-not $up) { throw 'PresentMon did not start in the test machine' }
        'PresentMon recording'
    }
    if ($Stop) {
        Invoke-Command -Session $session -ScriptBlock {
            param($d)
            # It warns on stderr that the other options are ignored; that is expected.
            # Through cmd, so the warning never reaches PowerShell's error stream.
            cmd.exe /c "`"$d\PresentMon.exe`" --session_name orcapm --terminate_existing_session >nul 2>&1"
            $until = (Get-Date).AddSeconds(20)
            while ((Get-Process PresentMon -ErrorAction SilentlyContinue) -and (Get-Date) -lt $until) { Start-Sleep -Milliseconds 500 }
            Get-Process PresentMon -ErrorAction SilentlyContinue | Stop-Process -Force
            cmd.exe /c "schtasks.exe /Delete /F /TN OrcaPresentMon >nul 2>&1"
        } -ArgumentList $inside
        New-Item -ItemType Directory -Force $Out | Out-Null
        Copy-Item -FromSession $session -Path "$inside\frames.csv" -Destination $Out -Force
        "PresentMon record in $Out\frames.csv"
    }
}
finally {
    Remove-PSSession $session
}
