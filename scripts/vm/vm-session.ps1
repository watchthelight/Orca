# <wtl> project: orca | file: scripts/vm/vm-session.ps1 | author: watchthelight </wtl>
# Opens one copy of the laboratory build in the test machine next to whatever else runs there,
# with its debugging port reachable from this computer. Unlike scripts/vm/vm-open.ps1 it ends
# only the copies it started itself (the ones run from its own folder) and its own forward,
# so another session's test copy in the same machine is left alone.
#
#   powershell.exe -File scripts\vm\vm-session.ps1 -Exe C:\path\orca.exe [-Lab "settings"] [-Profile keep]
#   powershell.exe -File scripts\vm\vm-session.ps1 -Restart -Profile keep   (same build, same profile)
#   powershell.exe -File scripts\vm\vm-session.ps1 -Stop
#
# Prints `address:port` for the driving script. -Profile <name> keeps the browser profile in a
# folder of that name, so what the page stored survives a restart: that is how a setting is
# checked through save and restart. Without it every start gets a new, empty profile.
# Debug builds only. Players are simulated and accounts are off: nothing here plays or signs in.
param(
    [string]$Exe = '',
    [string]$Lab = 'settings',
    [string]$Size = '880x600',
    [string]$Profile = '',
    [switch]$Restart,
    [switch]$Stop,
    [string]$Folder = 'C:\orca-ab',
    [int]$Inner = 9335,
    [int]$Outer = 9445,
    [string]$Task = 'orca-ab-open',
    [string]$Root = 'C:\OrcaVM',
    [string]$Name = 'orca-test'
)
$ErrorActionPreference = 'Stop'
$credential = Import-Clixml (Join-Path $Root 'guest.xml')
$session = New-PSSession -VMName $Name -Credential $credential
try {
    Invoke-Command -Session $session -ScriptBlock {
        param($folder, $outer, $task)
        # Only the copies started from this script's folder.
        Get-Process orca -ErrorAction SilentlyContinue |
            Where-Object { $_.Path -like "$folder\*" } |
            Stop-Process -Force
        Unregister-ScheduledTask -TaskName $task -Confirm:$false -ErrorAction SilentlyContinue
        netsh interface portproxy delete v4tov4 listenport=$outer listenaddress=0.0.0.0 | Out-Null
        Get-NetFirewallRule -DisplayName "orca-ab-debug-$outer" -ErrorAction SilentlyContinue | Remove-NetFirewallRule
    } -ArgumentList $Folder, $Outer, $Task
    if ($Stop) { 'stopped'; return }

    Invoke-Command -Session $session -ScriptBlock { param($d) New-Item -ItemType Directory -Force $d | Out-Null } -ArgumentList $Folder
    if (-not $Restart) {
        if ($Exe -eq '') { throw 'give -Exe, -Restart or -Stop' }
        Copy-Item -ToSession $session -Path (Resolve-Path $Exe) -Destination "$Folder\orca.exe" -Force
    }
    $profileName = if ($Profile -ne '') { "webview-$Profile" } else { 'webview-' + (Get-Date -Format 'yyyyMMdd-HHmmss') }
    Invoke-Command -Session $session -ScriptBlock {
        param($folder, $lab, $size, $user, $profileName, $inner, $outer, $task)
        netsh interface portproxy add v4tov4 listenport=$outer listenaddress=0.0.0.0 connectport=$inner connectaddress=127.0.0.1 | Out-Null
        New-NetFirewallRule -DisplayName "orca-ab-debug-$outer" -Direction Inbound -Protocol TCP -LocalPort $outer -Action Allow | Out-Null
        $lines = @(
            '@echo off',
            'set ORCA_DEV_PLAYER=sim',
            'set ORCA_DEV_ACCOUNTS=off',
            'set ORCA_DEV_MANY=1',
            "set ORCA_DEV_DEBUG_PORT=$inner",
            "set ORCA_DEV_SIZE=$size",
            'set ORCA_DEV_AT=20,20',
            "set WEBVIEW2_USER_DATA_FOLDER=$folder\$profileName"
        )
        if ($lab -ne '') { $lines += "set `"ORCA_DEV_LAB=$lab`"" }
        $lines += "start `"`" `"$folder\orca.exe`""
        Set-Content -Path "$folder\open.cmd" -Value $lines -Encoding Ascii
        $action = New-ScheduledTaskAction -Execute 'cmd.exe' -Argument "/c `"$folder\open.cmd`""
        $principal = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Limited
        Register-ScheduledTask -TaskName $task -Action $action -Principal $principal -Force | Out-Null
        Start-ScheduledTask -TaskName $task
    } -ArgumentList $Folder, $Lab, $Size, $credential.UserName, $profileName, $Inner, $Outer, $Task

    $address = (Get-VMNetworkAdapter -VMName $Name).IPAddresses | Where-Object { $_ -notmatch ':' } | Select-Object -First 1
    if (-not $address) { throw 'the machine has no address on the switch' }
    "${address}:$Outer"
} finally {
    if ($session) { Remove-PSSession $session }
}
