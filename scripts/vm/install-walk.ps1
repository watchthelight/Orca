# <wtl> project: orca | file: scripts/vm/install-walk.ps1 | author: watchthelight </wtl>
# Runs inside the test machine, in the signed-in session (scripts/vm/vm-install-walk.ps1 puts it
# there). Starts a copy of the program named Orca-Install.exe from Downloads, which installs
# Orca for the account (crates/install), and writes down what it finds: the Installed apps
# entry, the program file, the Start menu link, the desktop link, and a picture of the screen
# at each step. Then it uninstalls with the entry's own command.
#
#   -Stage check      install, wait for the window, uninstall. No clicks.
#   -Stage all        also the first-start screen, Settings, Updates, "Desktop shortcut", the
#                     Start menu, Installed apps and a second run of the download. It clicks
#                     through the window by the names UI Automation gives.
#   -Stage shortcut   only the desktop shortcut, with the desktop before and after a refresh.
#   -Stage uninstall  only the uninstall.
#
# A release build only: a debug build does not install. The clicks want the window to fit the
# screen: at 1920 by 1080 that is a display scale of 125 percent or less.
param([string]$Out = 'C:\orca\pr40\out', [string]$Src = 'C:\orca\pr40\Orca-Install.exe', [string]$Stage = 'all')
$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force $Out | Out-Null
Add-Type -AssemblyName System.Drawing, System.Windows.Forms, UIAutomationClient, UIAutomationTypes
Add-Type @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class W {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int n);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc p, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  public static List<string> Visible() {
    var list = new List<string>();
    EnumWindows((h, l) => {
      if (!IsWindowVisible(h)) return true;
      RECT r; GetWindowRect(h, out r);
      if (r.R - r.L < 40 || r.B - r.T < 40) return true;
      uint pid; GetWindowThreadProcessId(h, out pid);
      var t = new StringBuilder(200); GetWindowText(h, t, 200);
      var c = new StringBuilder(200); GetClassName(h, c, 200);
      list.Add(h.ToInt64() + "|" + pid + "|" + c + "|" + t + "|" + r.L + "," + r.T + "," + (r.R - r.L) + "x" + (r.B - r.T) + (IsIconic(h) ? "|min" : ""));
      return true;
    }, IntPtr.Zero);
    return list;
  }
}
'@
[void][W]::SetProcessDPIAware()
$log = "$Out\log.txt"
function Say($text) { Add-Content -Path $log -Value ("{0:HH:mm:ss.fff} {1}" -f (Get-Date), $text) }
function Shot($name, [switch]$Jpeg) {
  $w = [W]::GetSystemMetrics(0); $h = [W]::GetSystemMetrics(1)
  $bmp = New-Object System.Drawing.Bitmap $w, $h
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen(0, 0, 0, 0, $bmp.Size); $g.Dispose()
  if ($Jpeg) { $bmp.Save("$Out\$name.jpg", [System.Drawing.Imaging.ImageFormat]::Jpeg) } else { $bmp.Save("$Out\$name.png", [System.Drawing.Imaging.ImageFormat]::Png) }
  $bmp.Dispose()
  if (-not $name.StartsWith('f-')) { Say ("shot $name :: " + (([W]::Visible() | Where-Object { $_ -notlike '*|Progman|*' -and $_ -notlike '*Shell_TrayWnd*' -and $_ -notlike '*|min' }) -join ' ## ')) }
}
function OrcaPids { @(Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -like 'Orca*' } | ForEach-Object Id) }
function OrcaWindows {
  $pids = OrcaPids
  @([W]::Visible() | Where-Object { $p = [int]($_.Split('|')[1]); $pids -contains $p })
}
function Elements {
  foreach ($line in OrcaWindows) {
    try { [System.Windows.Automation.AutomationElement]::FromHandle([IntPtr][long]($line.Split('|')[0])) } catch {}
  }
}
function Find($name, $seconds = 12, $roots = $null) {
  $cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, $name)
  $until = (Get-Date).AddSeconds($seconds)
  do {
    $from = if ($roots) { $roots } else { @(Elements) }
    foreach ($top in $from) {
      try {
        foreach ($e in $top.FindAll([System.Windows.Automation.TreeScope]::Descendants, $cond)) {
          $r = $e.Current.BoundingRectangle
          if (-not $r.IsEmpty -and $r.Width -gt 2 -and $r.Height -gt 2) { return $e }
        }
      } catch {}
    }
    Start-Sleep -Milliseconds 400
  } while ((Get-Date) -lt $until)
  $null
}
function Click($element, $what) {
  if ($null -eq $element) { Say "NOT FOUND: $what"; return $false }
  $r = $element.Current.BoundingRectangle
  $x = [int]($r.X + $r.Width / 2); $y = [int]($r.Y + $r.Height / 2)
  [void][W]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 150
  [W]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [W]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
  Say "clicked $what at $x,$y ($($element.Current.ControlType.ProgrammaticName))"
  $true
}
function Names($max = 70) {
  $out = @()
  foreach ($top in @(Elements)) {
    try {
      foreach ($e in $top.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)) {
        $n = $e.Current.Name; if ($n -and $n.Length -lt 60) { $out += "$($e.Current.ControlType.ProgrammaticName.Replace('ControlType.', '')):$n" }
        if ($out.Count -ge $max) { break }
      }
    } catch {}
  }
  Say ("names: " + ($out -join ' ; '))
}
function Key([byte]$vk) { [W]::keybd_event($vk, 0, 0, [UIntPtr]::Zero); [W]::keybd_event($vk, 0, 2, [UIntPtr]::Zero) }
function Park { [void][W]::SetCursorPos(([W]::GetSystemMetrics(0) - 30), 200) }
function Facts($label) {
  $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Orca'
  $entry = Get-ItemProperty $key -ErrorAction SilentlyContinue
  $program = "$env:LOCALAPPDATA\Programs\Orca\Orca.exe"
  $menu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs"
  $desktop = [Environment]::GetFolderPath('Desktop')
  Say "FACTS $label | entry=$($null -ne $entry) name=$($entry.DisplayName) version=$($entry.DisplayVersion) publisher=$($entry.Publisher) uninstall=$($entry.UninstallString) desktopValue=$($entry.DesktopShortcut)"
  Say "FACTS $label | program=$(Test-Path $program) startLinks=$((Get-ChildItem $menu -Filter 'Orca*.lnk' -ErrorAction SilentlyContinue | ForEach-Object Name) -join ',') desktopLinks=$((Get-ChildItem $desktop -Filter 'Orca*.lnk' -ErrorAction SilentlyContinue | ForEach-Object Name) -join ',') download=$(Test-Path "$env:USERPROFILE\Downloads\Orca-Install.exe") scheme=$((Get-ItemProperty 'HKCU:\Software\Classes\orca\shell\open\command' -ErrorAction SilentlyContinue).'(default)')"
}

# A firewall question about another program (TIDAL starts with the machine) covers the screen.
# Answer it with Cancel, which changes nothing.
function Dismiss {
  $root = [System.Windows.Automation.AutomationElement]::RootElement
  foreach ($w in $root.FindAll([System.Windows.Automation.TreeScope]::Children, [System.Windows.Automation.Condition]::TrueCondition)) {
    try {
      if ($w.Current.ClassName -ne 'ApplicationFrameWindow' -or $w.Current.Name -eq 'Settings') { continue }
      $title = $w.FindFirst([System.Windows.Automation.TreeScope]::Descendants, (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, 'Windows Security')))
      $cancel = $w.FindFirst([System.Windows.Automation.TreeScope]::Descendants, (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, 'Cancel')))
      Say "frame window '$($w.Current.Name)': security title=$($null -ne $title) cancel=$($null -ne $cancel)"
      if ($cancel) { [void](Click $cancel 'Cancel on a Windows Security question'); Start-Sleep -Seconds 3 }
    } catch { Say "dismiss: $_" }
  }
}
$download = "$env:USERPROFILE\Downloads\Orca-Install.exe"
Say "start, stage $Stage, screen $([W]::GetSystemMetrics(0))x$([W]::GetSystemMetrics(1))"
# The window of this script's own terminal stays out of the pictures.
foreach ($line in [W]::Visible()) { if ($line -like '*CASCADIA_HOSTING_WINDOW_CLASS*' -or $line -like '*ConsoleWindowClass*') { [void][W]::ShowWindow([IntPtr][long]($line.Split('|')[0]), 6) } }
Start-Sleep -Milliseconds 800

if ($Stage -eq 'all') {
  Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -like 'Orca*' -or $_.ProcessName -like 'TIDAL*' -or $_.ProcessName -like 'Spotify*' -or $_.ProcessName -eq 'SystemSettings' } | Stop-Process -Force
  (New-Object -ComObject Shell.Application).Windows() | ForEach-Object { try { $_.Quit() } catch {} }
  Start-Sleep -Seconds 3
  Dismiss
  Park; Shot '01-desktop-before'
  Facts 'before'
  Copy-Item $Src $download -Force
  # The Downloads folder with the file in it, as someone would see it.
  Start-Process explorer.exe "$env:USERPROFILE\Downloads"; Start-Sleep -Seconds 4
  Shot '02-downloads-folder'
  (New-Object -ComObject Shell.Application).Windows() | ForEach-Object { try { $_.Quit() } catch {} }
  Start-Sleep -Seconds 1

  # Run it, and take frames fast enough to catch the loading window.
  $started = Get-Date
  Start-Process $download
  for ($i = 0; $i -lt 70; $i++) {
    $name = 'f-{0:000}' -f $i
    Shot $name
    Say ("frame $name +{0:0}ms :: {1}" -f ((Get-Date) - $started).TotalMilliseconds, ((OrcaWindows) -join ' ## '))
    Start-Sleep -Milliseconds 20
  }
  Start-Sleep -Seconds 6
  Park; Shot '03-after-install-first-window'
  Facts 'after install'
  Say ("windows: " + ((OrcaWindows) -join ' ## '))
  Names

  Dismiss
  # The first-start screens, if this profile still shows them.
  $skip = Find 'Skip' 4
  if ($skip) { [void](Click $skip 'Skip'); Start-Sleep -Seconds 4; Park; Shot '04-home' } else { Say 'no first-start screen' ; Shot '04-home' }
  Names 60

  # Settings, Updates, Desktop shortcut.
  if (Click (Find 'Settings' 10) 'Settings') {
    Start-Sleep -Seconds 3; Names 90
    if (Click (Find 'Updates' 10) 'Updates') {
      Start-Sleep -Seconds 4; Park; Shot '05-settings-updates-shortcut-off'
      Names 120
      if (Click (Find 'Desktop shortcut' 8) 'Desktop shortcut') {
        Start-Sleep -Seconds 3; Park; Shot '06-settings-updates-shortcut-on'
        Facts 'shortcut on'
        foreach ($line in OrcaWindows) { [void][W]::ShowWindow([IntPtr][long]($line.Split('|')[0]), 6) }
        Start-Sleep -Seconds 2; Shot '07-desktop-with-shortcut'
        Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -like 'Orca*' -and $_.MainWindowHandle -ne 0 } | ForEach-Object { [void][W]::ShowWindow($_.MainWindowHandle, 9); [void][W]::SetForegroundWindow($_.MainWindowHandle) }
        Start-Sleep -Seconds 2
      }
    }
  }

  # The Start menu, and a search for the name.
  foreach ($line in OrcaWindows) { [void][W]::ShowWindow([IntPtr][long]($line.Split('|')[0]), 6) }
  Start-Sleep -Seconds 1
  Key 0x5B; Start-Sleep -Seconds 3; Shot '08-start-menu'
  [System.Windows.Forms.SendKeys]::SendWait('Orca'); Start-Sleep -Seconds 4; Shot '09-start-search'
  Key 0x1B; Start-Sleep -Milliseconds 600; Key 0x1B; Start-Sleep -Seconds 1

  # Installed apps.
  Start-Process 'ms-settings:appsfeatures'; Start-Sleep -Seconds 8
  $root = [System.Windows.Automation.AutomationElement]::RootElement
  $settings = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, 'Settings')))
  if ($settings) {
    $edits = $settings.FindAll([System.Windows.Automation.TreeScope]::Descendants, (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Edit)))
    Say ("settings edits: " + (($edits | ForEach-Object { $_.Current.Name }) -join ' ; '))
    $box = $edits | Where-Object { $_.Current.Name -eq 'Search' -or $_.Current.Name -like '*apps*' } | Select-Object -First 1
    if ($box) { [void](Click $box 'Search apps'); Start-Sleep -Milliseconds 600; [System.Windows.Forms.SendKeys]::SendWait('Orca'); Start-Sleep -Seconds 4 }
  } else { Say 'no Settings window' }
  Park; Shot '10-installed-apps'
  # The entry's menu, where Uninstall is.
  if ($settings) {
    $more = $settings.FindAll([System.Windows.Automation.TreeScope]::Descendants, (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button))) | Where-Object { $_.Current.Name -like '*More*' -or $_.Current.Name -like '*options*' } | Select-Object -First 1
    if ($more) { [void](Click $more "menu '$($more.Current.Name)'"); Start-Sleep -Seconds 2; Shot '11-installed-apps-menu'; Key 0x1B; Start-Sleep -Seconds 1 } else { Say 'no menu button in Installed apps' }
  }
  Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force
  Start-Sleep -Seconds 2

  # A second run of the download while Orca is installed.
  Copy-Item $Src $download -Force
  Start-Process $download; Start-Sleep -Seconds 5
  Park; Shot '12-second-run'
  Say ("second run windows: " + (([W]::Visible() | Where-Object { $_ -like '*#32770*' -or $_ -like '*Orca*' }) -join ' ## '))
  Get-Process -Name 'Orca-Install' -ErrorAction SilentlyContinue | Stop-Process -Force
  Remove-Item $download -Force -ErrorAction SilentlyContinue
  Facts 'after second run'
}

if ($Stage -eq 'check') {
  Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -like 'Orca*' } | Stop-Process -Force
  Start-Sleep -Seconds 2
  Facts 'before'
  Copy-Item $Src $download -Force
  Start-Process $download; Start-Sleep -Seconds 20
  Park; Shot '03-after-install-first-window'
  Facts 'after install'
  $running = @(Get-Process -Name 'Orca' -ErrorAction SilentlyContinue)
  Say "running copies=$($running.Count) responding=$(($running | ForEach-Object Responding) -join ',') version=$(($running | Select-Object -First 1).MainModule.FileVersionInfo.ProductVersion) path=$(($running | Select-Object -First 1).Path)"
  Say ("windows: " + ((OrcaWindows) -join ' ## '))
  $Stage = 'uninstall'
}

if ($Stage -eq 'shortcut') {
  # Only the desktop shortcut: does the icon show on the desktop, and when.
  Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -like 'Orca*' -or $_.ProcessName -like 'TIDAL*' } | Stop-Process -Force
  Start-Sleep -Seconds 2
  Copy-Item $Src $download -Force
  Start-Process $download; Start-Sleep -Seconds 14
  $skip = Find 'Skip' 6
  if ($skip) { [void](Click $skip 'Skip'); Start-Sleep -Seconds 4 }
  function Hide { foreach ($line in OrcaWindows) { [void][W]::ShowWindow([IntPtr][long]($line.Split('|')[0]), 6) } }
  function Back { Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -like 'Orca*' -and $_.MainWindowHandle -ne 0 } | ForEach-Object { [void][W]::ShowWindow($_.MainWindowHandle, 9); [void][W]::SetForegroundWindow($_.MainWindowHandle) } }
  $ok = Click (Find 'Settings' 10) 'Settings'
  Start-Sleep -Seconds 3
  if ($ok) { $ok = Click (Find 'Updates' 10) 'Updates' }
  if ($ok) {
    Start-Sleep -Seconds 3
    [void](Click (Find 'Desktop shortcut' 8) 'Desktop shortcut on'); Start-Sleep -Seconds 2
    Facts 'shortcut on'
    Hide; Start-Sleep -Seconds 2; Park; Shot '20-desktop-2s-after-on'
    Start-Sleep -Seconds 10; Shot '21-desktop-12s-after-on'
    [void][W]::SetCursorPos(900, 150); [W]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [W]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 500
    Key 0x74; Start-Sleep -Seconds 4; Park; Shot '22-desktop-after-refresh'
    Back; Start-Sleep -Seconds 3
    [void](Click (Find 'Desktop shortcut' 8) 'Desktop shortcut off'); Start-Sleep -Seconds 3; Park; Shot '23-settings-shortcut-off-again'
    Facts 'shortcut off'
    Hide; Start-Sleep -Seconds 6; Park; Shot '24-desktop-after-off'
  }
  $Stage = 'uninstall'
}

if ($Stage -eq 'all' -or $Stage -eq 'uninstall') {
  # Uninstall the way Installed apps does it: the entry's own command.
  $entry = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Orca' -ErrorAction SilentlyContinue
  if ($entry) {
    Get-Process -Name 'Orca' -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep -Seconds 3
    $program = "$env:LOCALAPPDATA\Programs\Orca\Orca.exe"
    $p = Start-Process $program -ArgumentList '--uninstall' -PassThru
    Start-Sleep -Seconds 6
    Say "uninstall process exited=$($p.HasExited) code=$(if ($p.HasExited) { $p.ExitCode })"
    Park; Shot '13-after-uninstall'
    Say ("after uninstall windows: " + (([W]::Visible() | Where-Object { $_ -like '*#32770*' -or $_ -like '*|Orca|*' }) -join ' ## '))
    Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -like 'Orca*' } | Stop-Process -Force
    Start-Sleep -Seconds 2
    Facts 'after uninstall'
    Key 0x5B; Start-Sleep -Seconds 3; [System.Windows.Forms.SendKeys]::SendWait('Orca'); Start-Sleep -Seconds 4; Shot '14-start-search-after-uninstall'
    Key 0x1B; Start-Sleep -Milliseconds 600; Key 0x1B
  } else { Say 'no entry to uninstall' }
}
Say 'done'
Set-Content -Path "$Out\done.txt" -Value 'done'
