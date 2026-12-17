# <wtl> project: orca | file: scripts/vm/vm-reference.ps1 | author: watchthelight </wtl>
# Takes the 2.5.6 side of the A/B pictures (scripts/ab/reference.mjs) inside the test machine,
# so no window opens on this desktop. Copies Node, the program and the script in through
# PowerShell Direct, runs the script in the machine's signed-in session through a scheduled
# task, waits for it, and copies the pictures back.
#
#   powershell.exe -File scripts\vm\vm-reference.ps1 -Exe target\ref256\release\orca.exe `
#       -Out C:\caps\r3-150 -Scale 1.5 [-States home,join] [-Sky 30]
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [Parameter(Mandatory = $true)][string]$Out,
    [string]$Scale = '1',
    [string]$Sky = '30',
    [string]$States = '',
    # The window's inner size, WxH: 360x160 for the compact player.
    [string]$Size = '1100x740',
    # Minutes after midnight on the even day: holds the dial there and draws the night sky
    # (reference.mjs --night). The sky then comes from a fixed clock, and -Sky is not used.
    [string]$Night = '',
    # A folder on this computer with the finer sky maps (glow-8k.bin, glow-16k.bin), copied
    # into the machine once and given to the program, so that it does not fetch them. This
    # computer's own copy is %LOCALAPPDATA%\org.watchthelight.orca\sky.
    [string]$SkyMaps = '',
    # A folder of view files (scripts/ab/extra) other than this checkout's.
    [string]$Extra = '',
    [string]$Root = 'C:\OrcaVM',
    [string]$Name = 'orca-test',
    [int]$TimeoutMin = 40
)
$ErrorActionPreference = 'Stop'
$credential = Import-Clixml (Join-Path $Root 'guest.xml')
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$session = New-PSSession -VMName $Name -Credential $credential
try {
    $inside = 'C:\orca\ab'
    $runId = Get-Date -Format 'yyyyMMdd-HHmmss'
    $outInside = "$inside\out-$runId"
    Invoke-Command -Session $session -ScriptBlock { param($d, $o) New-Item -ItemType Directory -Force $d, $o | Out-Null } -ArgumentList $inside, $outInside
    $node = (Get-Command node).Source
    $have = Invoke-Command -Session $session -ScriptBlock { param($d) Test-Path "$d\node.exe" } -ArgumentList $inside
    if (-not $have) { Copy-Item -ToSession $session -Path $node -Destination "$inside\node.exe" -Force }
    Copy-Item -ToSession $session -Path (Resolve-Path $Exe) -Destination "$inside\orca.exe" -Force
    # The script, the views each part of the program adds (scripts/ab/extra, or -Extra for a
    # branch's own copy) and the made-up data they read (apps/desktop/fixtures) are laid out in
    # the machine as in the repository, so a view finds its data by the same relative path. An
    # old copy is cleared first.
    $extraFrom = if ($Extra -ne '') { $Extra } else { Join-Path $repo 'scripts\ab\extra' }
    $fixturesFrom = Join-Path (Split-Path -Parent (Split-Path -Parent (Split-Path -Parent $extraFrom))) 'apps\desktop\fixtures'
    Invoke-Command -Session $session -ScriptBlock {
        param($d)
        Remove-Item "$d\repo" -Recurse -Force -ErrorAction SilentlyContinue
        New-Item -ItemType Directory -Force "$d\repo\scripts\ab\extra", "$d\repo\apps\desktop\fixtures" | Out-Null
    } -ArgumentList $inside
    Copy-Item -ToSession $session -Path (Join-Path $repo 'scripts\ab\reference.mjs') -Destination "$inside\repo\scripts\ab\reference.mjs" -Force
    if (Test-Path $extraFrom) {
        Get-ChildItem $extraFrom -Filter *.mjs | ForEach-Object { Copy-Item -ToSession $session -Path $_.FullName -Destination "$inside\repo\scripts\ab\extra\$($_.Name)" -Force }
    }
    if (Test-Path $fixturesFrom) {
        Copy-Item -ToSession $session -Path "$fixturesFrom\*" -Destination "$inside\repo\apps\desktop\fixtures" -Recurse -Force
    }
    $arguments = "repo\scripts\ab\reference.mjs --exe orca.exe --out `"$outInside`" --sky $Sky --scale $Scale --size $Size"
    # Quoted: a state such as playing&ad=1 carries an ampersand, which cmd.exe would take as
    # the end of the command.
    if ($States -ne '') { $arguments += " --states `"$States`"" }
    if ($Night -ne '') { $arguments += " --night $Night" }
    if ($SkyMaps -ne '') {
        # Kept in the machine between runs: the two files are 78 MB.
        Invoke-Command -Session $session -ScriptBlock { param($d) New-Item -ItemType Directory -Force "$d\skymaps" | Out-Null } -ArgumentList $inside
        foreach ($map in Get-ChildItem (Resolve-Path $SkyMaps) -Filter 'glow-*.bin') {
            $same = Invoke-Command -Session $session -ScriptBlock {
                param($f, $n) (Test-Path $f) -and ((Get-Item $f).Length -eq $n)
            } -ArgumentList "$inside\skymaps\$($map.Name)", $map.Length
            if (-not $same) { Copy-Item -ToSession $session -Path $map.FullName -Destination "$inside\skymaps\$($map.Name)" -Force }
        }
        $arguments += " --sky-maps $inside\skymaps"
    }
    Invoke-Command -Session $session -ScriptBlock {
        param($dir, $arguments, $outInside)
        $cmd = "$dir\run.cmd"
        # The machine's own pointer is parked in the corner first: where Windows puts it, at
        # the middle of the screen, it lies over a control of the window and shows it hovered.
        $park = @'
Add-Type -Name P -Namespace W -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);'
[W.P]::SetCursorPos(0, 0) | Out-Null
'@
        Set-Content -Path "$dir\park.ps1" -Encoding ascii -Value $park
        Set-Content -Path $cmd -Encoding ascii -Value "@echo off`r`ncd /d $dir`r`npowershell.exe -NoProfile -ExecutionPolicy Bypass -File park.ps1`r`nnode.exe $arguments > `"$outInside\log.txt`" 2>&1`r`necho done> `"$outInside\done.txt`""
        $user = (Get-CimInstance Win32_ComputerSystem).UserName
        schtasks.exe /Create /F /TN OrcaReference /SC ONCE /ST 23:59 /RU $user /IT /TR "cmd.exe /c `"$cmd`"" | Out-Null
        schtasks.exe /Run /TN OrcaReference | Out-Null
    } -ArgumentList $inside, $arguments, $outInside
    $until = (Get-Date).AddMinutes($TimeoutMin)
    do {
        Start-Sleep -Seconds 10
        $done = Invoke-Command -Session $session -ScriptBlock { param($o) Test-Path "$o\done.txt" } -ArgumentList $outInside
    } while (-not $done -and (Get-Date) -lt $until)
    New-Item -ItemType Directory -Force $Out | Out-Null
    $files = Invoke-Command -Session $session -ScriptBlock { param($o) Get-ChildItem $o -File | ForEach-Object FullName } -ArgumentList $outInside
    foreach ($file in $files) { Copy-Item -FromSession $session -Path $file -Destination $Out -Force }
    if (-not $done) { throw "the run did not finish in $TimeoutMin minutes; what it had is in $Out" }
    Get-Content (Join-Path $Out 'log.txt') | Select-Object -Last 3
}
finally {
    Remove-PSSession $session
}
