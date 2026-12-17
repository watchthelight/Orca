# <wtl> project: orca | file: scripts/vm/install-test-guest.ps1 | author: watchthelight </wtl>
<#
.SYNOPSIS
  Runs one install case inside the test machine's signed-in session. Started by
  scripts/vm/vm-install-test.ps1 through a scheduled task; nothing here runs on the desktop of the
  computer that drives the machine.

.DESCRIPTION
  Windows PowerShell 5.1. Files it expects in -Dir: native.exe (the 2.6 program, run as
  Orca-Install.exe), nsis.exe (the NSIS setup of an old Orca) and old.exe (the released 2.5.6
  Orca.exe), whichever the case needs. It writes result.json (every check with pass or fail),
  log.txt and the pictures into -Dir\out.

  Cases:
    1   old NSIS install replaced through its own uninstaller
    2   2.5.6 replaced in place
    3   as 1, but uninstall.exe is moved out of the old folder first
    3b  as 1, but uninstall.exe is a program that ends with an error
    clean  only removes what a case leaves
#>
param(
    [Parameter(Mandatory = $true)][string]$Case,
    [Parameter(Mandatory = $true)][string]$Dir,
    [string]$Version = '2.6.0'
)
$ErrorActionPreference = 'Continue'
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Runtime.InteropServices;

public static class InstallWin
{
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }
    public delegate bool EnumProc(IntPtr hwnd, IntPtr lParam);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc callback, IntPtr lParam);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr hwnd, IntPtr hdc, uint flags);
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr hwnd, uint message, IntPtr w, IntPtr l);

    // Visible top level windows of a process that are at least 200 pixels each way.
    public static List<IntPtr> Big(int pid)
    {
        List<IntPtr> found = new List<IntPtr>();
        IntPtr before = SetThreadDpiAwarenessContext(new IntPtr(-4));
        EnumWindows(delegate(IntPtr hwnd, IntPtr unused)
        {
            uint owner;
            GetWindowThreadProcessId(hwnd, out owner);
            RECT r;
            if (owner == (uint)pid && IsWindowVisible(hwnd) && GetWindowRect(hwnd, out r)
                && r.Right - r.Left >= 200 && r.Bottom - r.Top >= 200) found.Add(hwnd);
            return true;
        }, IntPtr.Zero);
        SetThreadDpiAwarenessContext(before);
        return found;
    }

    public static void AskToClose(IntPtr hwnd) { PostMessage(hwnd, 0x0010, IntPtr.Zero, IntPtr.Zero); }

    // PNG of what the window drew, whole content included.
    public static void Save(IntPtr hwnd, string path)
    {
        IntPtr before = SetThreadDpiAwarenessContext(new IntPtr(-4));
        try
        {
            RECT r;
            if (!GetWindowRect(hwnd, out r)) return;
            int w = r.Right - r.Left, h = r.Bottom - r.Top;
            using (Bitmap bmp = new Bitmap(w, h, PixelFormat.Format32bppRgb))
            {
                using (Graphics g = Graphics.FromImage(bmp))
                {
                    IntPtr hdc = g.GetHdc();
                    try { PrintWindow(hwnd, hdc, 2); } finally { g.ReleaseHdc(hdc); }
                }
                bmp.Save(path, ImageFormat.Png);
            }
        }
        finally { SetThreadDpiAwarenessContext(before); }
    }
}
'@

$out = Join-Path $Dir 'out'
New-Item -ItemType Directory -Force $out | Out-Null
$logFile = Join-Path $out 'log.txt'
$checks = New-Object System.Collections.Generic.List[object]
$info = [ordered]@{}
function Log([string]$Text) { ('{0} {1}' -f (Get-Date -Format 'HH:mm:ss.fff'), $Text) | Add-Content -Path $logFile -Encoding ascii }
function Check([string]$Name, [bool]$Pass, [string]$Detail = '') {
    $checks.Add([ordered]@{ name = $Name; pass = $Pass; detail = $Detail })
    Log ('{0}: {1} {2}' -f $(if ($Pass) { 'PASS' } else { 'FAIL' }), $Name, $Detail)
}

$local = $env:LOCALAPPDATA
$nsisDir = Join-Path $local 'Orca'
$ourDir = Join-Path $local 'Programs\Orca'
$ourExe = Join-Path $ourDir 'Orca.exe'
$dataDir = Join-Path $local 'org.watchthelight.orca'
$menu = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'
$entryKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Orca'

function Stop-Everything {
    # PickerHost and the Windows Security dialog block input and UI Automation: close them too.
    foreach ($name in 'Orca', 'orca-native', 'Orca-Install', 'PickerHost', 'CredentialUIBroker', 'msedgewebview2') {
        Get-Process -Name $name -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    }
    Start-Sleep -Milliseconds 800
}

function Reset-State {
    Stop-Everything
    foreach ($path in $nsisDir, $ourDir, $dataDir, (Join-Path $env:TEMP 'Orca')) {
        if (Test-Path $path) { Remove-Item $path -Recurse -Force -ErrorAction SilentlyContinue }
    }
    foreach ($key in $entryKey, 'HKCU:\Software\Classes\orca', 'HKCU:\Software\watchthelight\Orca') {
        if (Test-Path $key) { Remove-Item $key -Recurse -Force -ErrorAction SilentlyContinue }
    }
    foreach ($name in 'Orca.lnk', 'Orca (current user).lnk') {
        foreach ($folder in $menu, [Environment]::GetFolderPath('Desktop')) {
            $file = Join-Path $folder $name
            if (Test-Path $file) { Remove-Item $file -Force -ErrorAction SilentlyContinue }
        }
    }
    $left = @()
    foreach ($path in $nsisDir, $ourDir, $dataDir) { if (Test-Path $path) { $left += $path } }
    if (Test-Path $entryKey) { $left += $entryKey }
    Log ('reset done; left over: ' + ($left -join ', '))
    $left.Count -eq 0
}

function Get-Entry {
    $item = Get-ItemProperty -Path $entryKey -ErrorAction SilentlyContinue
    if ($null -eq $item) { return $null }
    $row = [ordered]@{}
    foreach ($property in $item.PSObject.Properties) {
        if ($property.Name -notlike 'PS*') { $row[$property.Name] = $property.Value }
    }
    $row
}

function Get-LinkTarget([string]$Path) {
    if (-not (Test-Path $Path)) { return $null }
    (New-Object -ComObject WScript.Shell).CreateShortcut($Path).TargetPath
}

function Get-MenuLinks {
    @(Get-ChildItem $menu -Filter 'Orca*.lnk' -ErrorAction SilentlyContinue | ForEach-Object {
        [ordered]@{ name = $_.Name; target = (Get-LinkTarget $_.FullName) }
    })
}

function Get-Names([IntPtr]$Hwnd) {
    $names = New-Object System.Collections.Generic.List[string]
    $deadline = [DateTime]::UtcNow.AddSeconds(6)
    do {
        $names.Clear()
        try {
            $root = [System.Windows.Automation.AutomationElement]::FromHandle($Hwnd)
            $all = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
            foreach ($element in $all) {
                try { $n = $element.Current.Name; if ($n) { $names.Add($n) } } catch { }
            }
        } catch { }
        if ($names.Count -eq 0) { Start-Sleep -Milliseconds 300 }
    } while ($names.Count -eq 0 -and [DateTime]::UtcNow -lt $deadline)
    $names.ToArray()
}

# Waits for a window of a process named Orca, lets it draw, takes a picture and reads what the
# window exposes. Returns $null when no window showed.
function Watch-Orca([string]$Label, [int]$WaitSeconds = 40) {
    $deadline = [DateTime]::UtcNow.AddSeconds($WaitSeconds)
    $found = $null
    do {
        foreach ($p in @(Get-Process -Name Orca -ErrorAction SilentlyContinue)) {
            $windows = [InstallWin]::Big($p.Id)
            if ($windows.Count -gt 0) { $found = [ordered]@{ process = $p; hwnd = $windows[0] }; break }
        }
        if ($null -eq $found) { Start-Sleep -Milliseconds 300 }
    } while ($null -eq $found -and [DateTime]::UtcNow -lt $deadline)
    if ($null -eq $found) { return $null }
    Start-Sleep -Seconds 5
    $png = Join-Path $out ($Label + '.png')
    [InstallWin]::Save($found.hwnd, $png)
    $names = Get-Names $found.hwnd
    $path = $null
    try { $path = $found.process.Path } catch { }
    [ordered]@{ pid = $found.process.Id; hwnd = $found.hwnd; path = $path; names = $names; png = $png }
}

function Close-Orca {
    foreach ($p in @(Get-Process -Name Orca -ErrorAction SilentlyContinue)) {
        foreach ($h in [InstallWin]::Big($p.Id)) { [InstallWin]::AskToClose($h) }
    }
    $until = [DateTime]::UtcNow.AddSeconds(10)
    while ((Get-Process -Name Orca -ErrorAction SilentlyContinue) -and [DateTime]::UtcNow -lt $until) { Start-Sleep -Milliseconds 300 }
    if (Get-Process -Name Orca -ErrorAction SilentlyContinue) {
        Log 'Orca did not end after a close request; stopped'
        Stop-Process -Name Orca -Force -ErrorAction SilentlyContinue
        Start-Sleep -Milliseconds 800
    }
}

# Runs a setup and waits for it. Returns the exit code, or -1 when it had to be stopped.
function Run-Setup([string]$File, [string[]]$Arguments = @(), [int]$Seconds = 120) {
    $p = if ($Arguments.Count -gt 0) { Start-Process -FilePath $File -ArgumentList $Arguments -PassThru } else { Start-Process -FilePath $File -PassThru }
    if (-not $p.WaitForExit($Seconds * 1000)) {
        Log ('setup did not end in ' + $Seconds + ' seconds: ' + $File)
        Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
        return -1
    }
    $p.ExitCode
}

function Get-Version([string]$File) { if (Test-Path $File) { (Get-Item $File).VersionInfo.ProductVersion } else { $null } }

function Has-Replaced($Names) { @($Names | Where-Object { $_ -like '*was replaced*' }) }

# An old NSIS install: runs the setup silently and puts a marker and a settings file in the data
# folder, the way a person's own data would be there.
function Install-Nsis {
    $code = Run-Setup (Join-Path $Dir 'nsis.exe') @('/S')
    $entry = Get-Entry
    $info.nsis_setup_exit = $code
    $info.nsis_entry = $entry
    $info.nsis_menu_links = Get-MenuLinks
    $ok = ($code -eq 0) -and ($null -ne $entry) -and (Test-Path (Join-Path $nsisDir 'uninstall.exe')) -and (Test-Path (Join-Path $nsisDir 'Orca.exe'))
    Check 'old NSIS install is in place before the test' $ok ('exit {0}; uninstall string {1}; version {2}' -f $code, $entry.UninstallString, $entry.DisplayVersion)
    Stop-Everything
    New-Item -ItemType Directory -Force $dataDir | Out-Null
    Set-Content -Path (Join-Path $dataDir 'marker.txt') -Value 'orca install test marker' -Encoding ascii
    Set-Content -Path (Join-Path $dataDir 'profile.json') -Value '{"orca.intro-seen":"2.0.0","orca.name":"Install"}' -Encoding ascii
    $ok
}

function Check-Data {
    $marker = Join-Path $dataDir 'marker.txt'
    $profile = Join-Path $dataDir 'profile.json'
    Check 'data folder and marker are intact' ((Test-Path $marker) -and ((Get-Content $marker -Raw).Trim() -eq 'orca install test marker')) $dataDir
    Check 'settings file is still there' (Test-Path $profile) ''
}

# What must hold after the 2.6 setup has put itself in place, whatever it replaced.
function Check-Ours([string]$NativeVersion) {
    Check 'program is at Programs\Orca\Orca.exe' (Test-Path $ourExe) $ourExe
    $same = (Test-Path $ourExe) -and ((Get-FileHash -Algorithm SHA256 $ourExe).Hash -eq (Get-FileHash -Algorithm SHA256 (Join-Path $Dir 'native.exe')).Hash)
    Check 'program file is the 2.6 build (same SHA-256 as the one copied in)' $same ''
    $entry = Get-Entry
    $info.entry_after = $entry
    $own = ($null -ne $entry) -and ($entry.UninstallString -eq ('"' + $ourExe + '" --uninstall'))
    Check 'Uninstall entry is ours' $own ([string]$entry.UninstallString)
    Check ('Uninstall entry version is ' + $NativeVersion) (($null -ne $entry) -and ($entry.DisplayVersion -eq $NativeVersion)) ([string]$entry.DisplayVersion)
    Check 'Uninstall entry publisher and icon' (($null -ne $entry) -and ($entry.Publisher -eq 'watchthelight') -and ($entry.DisplayIcon -like ('*' + $ourExe + '*'))) ([string]$entry.DisplayIcon)
    $links = Get-MenuLinks
    $info.menu_links_after = $links
    $good = @($links | Where-Object { $_.target -and ($_.target -ieq $ourExe) })
    Check 'Start menu link points at Programs\Orca\Orca.exe' ($good.Count -ge 1) (($links | ForEach-Object { $_.name + ' -> ' + $_.target }) -join '; ')
    $stale = @($links | Where-Object { $_.target -and ($_.target -like (Join-Path $nsisDir '*')) })
    Check 'no Start menu link still points into the old folder' ($stale.Count -eq 0) ''
}

function Run-Native-As-Installer {
    $setup = Join-Path $Dir 'Orca-Install.exe'
    Copy-Item (Join-Path $Dir 'native.exe') $setup -Force
    $code = Run-Setup $setup
    Check 'Orca-Install.exe ended with exit code 0' ($code -eq 0) ('exit ' + $code)
    $code
}

function Check-FirstStart([bool]$ExpectNotice, [string]$OldVersion) {
    $watch = Watch-Orca 'first-start'
    Check 'Orca started and showed a window' ($null -ne $watch) ''
    if ($null -eq $watch) { return }
    $info.first_start_path = $watch.path
    Check 'running program is the installed one' ($watch.path -ieq $ourExe) ([string]$watch.path)
    $said = Has-Replaced $watch.names
    $info.first_start_names = $watch.names
    if ($ExpectNotice) {
        $line = 'Orca ' + $OldVersion + ' was replaced. Your settings are kept.'
        Check 'Home showed the replaced line' (($said -contains $line) -or (($OldVersion -eq '') -and $said.Count -gt 0)) (($said -join ' | '))
        $entry = Get-Entry
        Check 'the replaced record was cleared by the first start' (-not ($entry.Contains('ReplacedVersion'))) ''
    } else {
        Check 'no replaced line on the first start' ($said.Count -eq 0) (($said -join ' | '))
        $entry = Get-Entry
        Check 'no replaced record was left' (-not ($entry.Contains('ReplacedVersion'))) ''
    }
    Close-Orca
    if ($ExpectNotice) {
        Start-Process -FilePath $ourExe -WorkingDirectory $ourDir | Out-Null
        $again = Watch-Orca 'second-start'
        Check 'second start showed a window' ($null -ne $again) ''
        if ($null -ne $again) {
            $info.second_start_names = $again.names
            Check 'second start does not show the replaced line' ((Has-Replaced $again.names).Count -eq 0) ''
        }
        Close-Orca
    }
}

$native = Join-Path $Dir 'native.exe'
try {
    Log ('case ' + $Case + ' begins')
    $clean = Reset-State
    if ($Case -eq 'clean') { Check 'machine is clean' $clean ''; return }
    Check 'machine was cleaned before the case' $clean ''
    $nativeVersion = $Version
    $info.native_version = $nativeVersion

    switch ($Case) {
        { $_ -in '1', '3', '3b' } {
            if (-not (Install-Nsis)) { break }
            $oldVersion = (Get-Entry).DisplayVersion
            if ($Case -eq '3') {
                Move-Item (Join-Path $nsisDir 'uninstall.exe') (Join-Path $Dir 'uninstall.exe.away')
                Check 'uninstall.exe is moved away' (-not (Test-Path (Join-Path $nsisDir 'uninstall.exe'))) ''
            }
            if ($Case -eq '3b') {
                Copy-Item (Join-Path $env:SystemRoot 'System32\find.exe') (Join-Path $nsisDir 'uninstall.exe') -Force
                Check 'uninstall.exe is swapped for a program that fails' $true 'find.exe ends with an error for /S'
            }
            Run-Native-As-Installer | Out-Null
            if ($Case -eq '1') {
                Check 'NSIS folder is gone (its uninstaller ran)' (-not (Test-Path $nsisDir)) ('exists: ' + (Test-Path $nsisDir))
            } else {
                $info.nsis_folder_left = @(Get-ChildItem $nsisDir -ErrorAction SilentlyContinue | ForEach-Object { $_.Name })
                Log ('old folder after: ' + ($info.nsis_folder_left -join ', '))
                Check 'the leftover old program was removed and the empty old folder with it' (-not (Test-Path $nsisDir)) ('left: ' + ($info.nsis_folder_left -join ', '))
            }
            Check-Ours $nativeVersion
            Check-Data
            Check-FirstStart $true $oldVersion
        }
        '2' {
            $setup = Join-Path $Dir 'Orca-Install.exe'
            Copy-Item (Join-Path $Dir 'old.exe') $setup -Force
            $oldVersion = Get-Version $setup
            $info.old_version = $oldVersion
            $code = Run-Setup $setup
            Check '2.5.6 installed as Orca-Install.exe' (($code -eq 0) -and (Test-Path $ourExe)) ('exit ' + $code + '; version ' + (Get-Version $ourExe))
            $first = Watch-Orca 'start-256' 60
            Check '2.5.6 started once' ($null -ne $first) ''
            Close-Orca
            Stop-Everything
            $before = Get-Entry
            $info.entry_before = $before
            Check '2.5.6 entry is in place' (($null -ne $before) -and ($before.DisplayVersion -eq $oldVersion)) ([string]$before.DisplayVersion)
            New-Item -ItemType Directory -Force $dataDir | Out-Null
            Set-Content -Path (Join-Path $dataDir 'marker.txt') -Value 'orca install test marker' -Encoding ascii
            Set-Content -Path (Join-Path $dataDir 'profile.json') -Value '{"orca.intro-seen":"2.0.0","orca.name":"Install"}' -Encoding ascii
            Run-Native-As-Installer | Out-Null
            Check-Ours $nativeVersion
            Check-Data
            Check-FirstStart $false ''
        }
        default { throw "unknown case $Case" }
    }
}
catch {
    Check 'the case ran without an unexpected error' $false ($_ | Out-String)
}
finally {
    Stop-Everything
    $result = [ordered]@{
        case = $Case
        passed = @($checks | Where-Object { $_.pass }).Count
        failed = @($checks | Where-Object { -not $_.pass }).Count
        checks = $checks.ToArray()
        info = $info
    }
    $result | ConvertTo-Json -Depth 6 | Set-Content -Path (Join-Path $out 'result.json') -Encoding ascii
    'done' | Set-Content -Path (Join-Path $Dir 'done.txt')
}
