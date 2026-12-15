# <wtl> project: orca | file: scripts/vm/vm-pod.ps1 | author: watchthelight </wtl>
# Opens several copies of the real program inside the test machine, each with simulated players,
# its own browser profile and its own debugging port reachable from this computer, for a Pod of
# up to eight (scripts/e2e/many-in-vm.mjs drives them). No window opens on this desktop and no
# pointer moves here.
#
#   powershell.exe -File scripts\vm\vm-pod.ps1 -Exe C:\path\orca.exe [-Count 8] [-Apart 1500] [-Seed <folder>]
#   powershell.exe -File scripts\vm\vm-pod.ps1 -Stop
#
# -RealHost gives the first copy the machine's real players instead of simulated ones, for a
# Pod with YouTube Music in the machine (its sound goes to the machine's virtual cable). The
# program then wants the real attach scripts built in.
#
# Prints one line, the `address:port` of every copy separated by commas, host first. Inside the
# machine copy n listens on loopback port 9350+n; a forward from 9460+n and one firewall rule
# let this computer reach it. The copies are started -Apart milliseconds after one another.
#
# The copies run from a folder of their own, C:\orca\pod, and -Stop ends only programs started
# from it: a window opened by scripts/vm/vm-open.ps1 or by hand stays open, with its ports.
# They share one data folder of their own (LOCALAPPDATA points into C:\orca\pod\data-<run>), as
# copies on one computer share the person's, and its logs\orca.log has every copy's lines. The
# person's own Orca data in the machine is not touched. -Seed names a folder in the machine
# that holds an `org.watchthelight.orca` data folder: a copy of it is what the copies start
# with, for a run against data an older Orca left behind.
#
# Debug builds only, with the pages inside:
#   pnpm -C apps/desktop tauri build --debug --no-bundle --config src-tauri/tauri.lab.conf.json
param(
    [string]$Exe = '',
    [int]$Count = 8,
    [int]$Apart = 1500,
    [string]$Seed = '',
    [string]$Size = '760x520',
    [switch]$Stop,
    [switch]$RealHost,
    [string]$Root = 'C:\OrcaVM',
    [string]$Name = 'orca-test'
)
$ErrorActionPreference = 'Stop'
$credential = Import-Clixml (Join-Path $Root 'guest.xml')
$session = New-PSSession -VMName $Name -Credential $credential
try {
    Invoke-Command -Session $session -ScriptBlock {
        Get-Process orca -ErrorAction SilentlyContinue |
            Where-Object { $_.Path -like 'C:\orca\pod\*' } | Stop-Process -Force
        Get-ScheduledTask -TaskName 'orca-pod-*' -ErrorAction SilentlyContinue |
            Unregister-ScheduledTask -Confirm:$false
        foreach ($n in 0..7) {
            netsh interface portproxy delete v4tov4 listenport=$(9460 + $n) listenaddress=0.0.0.0 | Out-Null
        }
        Get-NetFirewallRule -DisplayName 'orca-test-pod' -ErrorAction SilentlyContinue | Remove-NetFirewallRule
    }
    if ($Stop) { 'stopped'; return }
    if ($Exe -eq '') { throw 'give -Exe, or -Stop' }
    if ($Count -lt 2 -or $Count -gt 8) { throw 'a Pod is 2 to 8 copies' }
    $inside = 'C:\orca\pod'
    $run = Get-Date -Format 'yyyyMMdd-HHmmss'
    Invoke-Command -Session $session -ScriptBlock { param($d) New-Item -ItemType Directory -Force $d | Out-Null } -ArgumentList $inside
    Copy-Item -ToSession $session -Path (Resolve-Path $Exe) -Destination "$inside\orca.exe" -Force
    Invoke-Command -Session $session -ScriptBlock {
        param($inside, $count, $apart, $size, $user, $run, $seed, $realHost)
        New-NetFirewallRule -DisplayName 'orca-test-pod' -Direction Inbound -Protocol TCP `
            -LocalPort (9460..(9460 + $count - 1)) -Action Allow | Out-Null
        $data = "$inside\data-$run"
        New-Item -ItemType Directory -Force $data | Out-Null
        if ($seed -ne '') { Copy-Item -Recurse (Join-Path $seed 'org.watchthelight.orca') $data }
        foreach ($n in 0..($count - 1)) {
            netsh interface portproxy add v4tov4 listenport=$(9460 + $n) listenaddress=0.0.0.0 connectport=$(9350 + $n) connectaddress=127.0.0.1 | Out-Null
            # Four across, two down, each a little to the right and below the one before.
            $x = 10 + 60 * ($n % 4)
            $y = 10 + 60 * [math]::Floor($n / 4)
            $lines = @(
                '@echo off',
                $(if ($realHost -and $n -eq 0) { 'rem the real players' } else { 'set ORCA_DEV_PLAYER=sim' }),
                'set ORCA_DEV_ACCOUNTS=off',
                'set ORCA_DEV_MANY=1',
                "set ORCA_DEV_DEBUG_PORT=$(9350 + $n)",
                "set ORCA_DEV_SIZE=$size",
                "set ORCA_DEV_AT=$x,$y",
                "set LOCALAPPDATA=$data",
                "set WEBVIEW2_USER_DATA_FOLDER=$inside\webview-$run-$n",
                "start `"`" `"$inside\orca.exe`""
            )
            Set-Content -Path "$inside\pod-$n.cmd" -Value $lines -Encoding Ascii
            $action = New-ScheduledTaskAction -Execute 'cmd.exe' -Argument "/c `"$inside\pod-$n.cmd`""
            $principal = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Limited
            Register-ScheduledTask -TaskName "orca-pod-$n" -Action $action -Principal $principal -Force | Out-Null
            Start-ScheduledTask -TaskName "orca-pod-$n"
            Start-Sleep -Milliseconds $apart
        }
    } -ArgumentList $inside, $Count, $Apart, $Size, $credential.UserName, $run, $Seed, $RealHost.IsPresent
    $address = (Get-VMNetworkAdapter -VMName $Name).IPAddresses | Where-Object { $_ -notmatch ':' } | Select-Object -First 1
    if (-not $address) { throw 'the machine has no address on the switch' }
    (0..($Count - 1) | ForEach-Object { "${address}:$(9460 + $_)" }) -join ','
} finally {
    if ($session) { Remove-PSSession $session }
}
