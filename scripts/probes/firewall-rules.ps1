# <wtl> project: orca | file: scripts/probes/firewall-rules.ps1 | author: watchthelight </wtl>
# Says whether Windows Firewall holds a rule for a program, and what the firewall does with
# inbound traffic that no rule allows. It reads the active store, which is what is in force,
# needs no administrator rights and changes nothing.
#
#   powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/probes/firewall-rules.ps1
#       [-Name orca] [-Out docs/evidence/network/firewall.txt]
#
# A rule counts when the path of its program or its display name holds -Name. Microsoft's page
# on Windows Firewall rules says that Windows writes such rules when it has asked the person at
# the screen whether a program may accept connections: allow rules for a yes, block rules for a
# no or a closed dialog. If that holds, no rule means that nobody was asked, or that the rules
# were removed since. The probe does not check it.
param(
    [string]$Name = 'orca',
    [string]$Out = ''
)

$ErrorActionPreference = 'Stop'
$lines = New-Object System.Collections.Generic.List[string]
if ($Out -ne '') {
    $root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
    $full = [System.IO.Path]::GetFullPath((Join-Path (Get-Location).Path $Out))
    if (-not $full.StartsWith($root, [System.StringComparison]::OrdinalIgnoreCase)) {
        throw "-Out has to be inside the repository"
    }
    $shown = $full.Substring($root.Length).TrimStart('\').Replace('\', '/')
    $lines.Add("<wtl> project: orca | file: $shown | author: watchthelight </wtl>")
}
$lines.Add("taken: $((Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ'))")
$lines.Add("made by: scripts/probes/firewall-rules.ps1 -Name $Name")

$like = "*$Name*"
$programs = @(Get-NetFirewallApplicationFilter -PolicyStore ActiveStore |
        Where-Object { $_.Program -like $like })
$named = @(Get-NetFirewallRule -PolicyStore ActiveStore | Where-Object { $_.DisplayName -like $like })
$lines.Add("rules in force whose program path holds '$Name': $($programs.Count)")
$lines.Add("rules in force whose display name holds '$Name': $($named.Count)")
foreach ($profile in Get-NetFirewallProfile -PolicyStore ActiveStore) {
    $lines.Add(("profile {0}: on {1}, inbound without a rule {2}, outbound without a rule {3}" -f
            $profile.Name, $profile.Enabled, $profile.DefaultInboundAction,
            $profile.DefaultOutboundAction))
}

if ($Out -ne '') {
    [System.IO.File]::WriteAllText($full, (($lines -join "`n") + "`n"), (New-Object System.Text.UTF8Encoding($false)))
}
$lines
