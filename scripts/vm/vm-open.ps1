# <wtl> project: orca | file: scripts/vm/vm-open.ps1 | author: watchthelight </wtl>
# Opens the laboratory build of Orca inside the test machine with its debugging port reachable
# from this computer, so a script here can drive the page and record what the machine's
# WebView2 draws. No window opens on this desktop and no pointer moves here.
#
#   powershell.exe -File scripts\vm\vm-open.ps1 -Exe C:\path\orca.exe [-Lab "home&flow=900"]
#   powershell.exe -File scripts\vm\vm-open.ps1 -Stop
#
# Prints one line, `address:port`, to hand to the script that drives it
# (scripts/motion/flow-webview.mjs). The address is the machine's on the host-only switch and
# is not written anywhere. Inside the machine the debugging port listens on the loopback
# address only; a forward from port 9444 and one firewall rule let this computer reach it.
# -Stop ends the program and takes the forward and the rule away again.
#
# Every start gets a browser profile of its own, in a new folder, so nothing is left over from
# the run before and nothing has to be deleted. With -Lab "" the real program opens, not the
# laboratory.
#
# Debug builds only: a release build has no debugging port. The program wants the pages inside
# it: pnpm -C apps/desktop tauri build --debug --no-bundle --config src-tauri/tauri.lab.conf.json
param(
    [string]$Exe = '',
    [string]$Lab = 'home',
    [string]$Size = '1100x740',
    [switch]$Stop,
    [string]$Root = 'C:\OrcaVM',
    [string]$Name = 'orca-test'
)
$ErrorActionPreference = 'Stop'
$credential = Import-Clixml (Join-Path $Root 'guest.xml')
$session = New-PSSession -VMName $Name -Credential $credential
try {
    Invoke-Command -Session $session -ScriptBlock {
        Get-Process orca -ErrorAction SilentlyContinue | Stop-Process -Force
        Unregister-ScheduledTask -TaskName 'orca-open' -Confirm:$false -ErrorAction SilentlyContinue
        netsh interface portproxy delete v4tov4 listenport=9444 listenaddress=0.0.0.0 | Out-Null
        Get-NetFirewallRule -DisplayName 'orca-test-debug' -ErrorAction SilentlyContinue | Remove-NetFirewallRule
    }
    if ($Stop) { 'stopped'; return }
    if ($Exe -eq '') { throw 'give -Exe, or -Stop' }

    $inside = 'C:\orca'
    $run = Get-Date -Format 'yyyyMMdd-HHmmss'
    Invoke-Command -Session $session -ScriptBlock { param($d) New-Item -ItemType Directory -Force $d | Out-Null } -ArgumentList $inside
    Copy-Item -ToSession $session -Path (Resolve-Path $Exe) -Destination "$inside\orca.exe" -Force
    Invoke-Command -Session $session -ScriptBlock {
        param($inside, $lab, $size, $user, $run)
        netsh interface portproxy add v4tov4 listenport=9444 listenaddress=0.0.0.0 connectport=9333 connectaddress=127.0.0.1 | Out-Null
        New-NetFirewallRule -DisplayName 'orca-test-debug' -Direction Inbound -Protocol TCP -LocalPort 9444 -Action Allow | Out-Null
        $lines = @(
            '@echo off',
            'set ORCA_DEV_PLAYER=sim',
            'set ORCA_DEV_ACCOUNTS=off',
            'set ORCA_DEV_MANY=1',
            'set ORCA_DEV_DEBUG_PORT=9333',
            "set ORCA_DEV_SIZE=$size",
            'set ORCA_DEV_AT=20,20',
            "set WEBVIEW2_USER_DATA_FOLDER=$inside\webview-open-$run"
        )
        # A laboratory state with & in it has to be quoted for cmd. No state: the real program.
        if ($lab -ne '') { $lines += "set `"ORCA_DEV_LAB=$lab`"" }
        $lines += "start `"`" `"$inside\orca.exe`""
        Set-Content -Path "$inside\open.cmd" -Value $lines -Encoding Ascii
        $action = New-ScheduledTaskAction -Execute 'cmd.exe' -Argument "/c `"$inside\open.cmd`""
        $principal = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Limited
        Register-ScheduledTask -TaskName 'orca-open' -Action $action -Principal $principal -Force | Out-Null
        Start-ScheduledTask -TaskName 'orca-open'
    } -ArgumentList $inside, $Lab, $Size, $credential.UserName, $run

    $address = (Get-VMNetworkAdapter -VMName $Name).IPAddresses | Where-Object { $_ -notmatch ':' } | Select-Object -First 1
    if (-not $address) { throw 'the machine has no address on the switch' }
    "${address}:9444"
} finally {
    if ($session) { Remove-PSSession $session }
}
