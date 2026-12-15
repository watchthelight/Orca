# <wtl> project: orca | file: scripts/probes/player-windows.ps1 | author: watchthelight </wtl>
#
# How the windows of a player stand, and every change of them over some seconds: hidden,
# minimized or up, and whether one has the focus. For seeing what a track load does to the
# player's window (docs/evidence/e2e/player-window.md). It reads only: no message is sent to
# any window.
#
#   powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/probes/player-windows.ps1 -Program Spotify
#   ... -Program Spotify -Seconds 20 -EveryMs 5
#
# Without -Seconds it prints the windows once: handle, state, title. With it, one line for
# every change, with the milliseconds since the start. The top-level windows with a title and
# without an owner are looked at, as Orca looks at them (crates/players/src/win/raw.rs).
param([string]$Program = "Spotify", [double]$Seconds = 0, [int]$EveryMs = 15)
Add-Type -TypeDefinition @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class W {
  public delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr h, uint c);
  [DllImport("user32.dll")] public static extern int GetWindowTextLength(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  public static List<IntPtr> All() { var l = new List<IntPtr>(); EnumWindows((h, p) => { l.Add(h); return true; }, IntPtr.Zero); return l; }
  public static string Title(IntPtr h) { var s = new StringBuilder(256); GetWindowText(h, s, 256); return s.ToString(); }
}
'@
$pids = @{}; Get-Process -Name $Program -ErrorAction SilentlyContinue | ForEach-Object { $pids[[uint32]$_.Id] = $true }
function Snap {
  $out = @()
  foreach ($h in [W]::All()) {
    $p = 0; [void][W]::GetWindowThreadProcessId($h, [ref]$p)
    if (-not $pids.ContainsKey([uint32]$p)) { continue }
    if ([W]::GetWindow($h, 4) -ne [IntPtr]::Zero) { continue }
    if ([W]::GetWindowTextLength($h) -eq 0) { continue }
    $t = [W]::Title($h)
    if ($t -match 'IME|MSCTF|GDI\+|Broadcast') { continue }
    $state = if (-not [W]::IsWindowVisible($h)) { 'hidden' } elseif ([W]::IsIconic($h)) { 'minimized' } else { 'up' }
    $fg = if ([W]::GetForegroundWindow() -eq $h) { '+focus' } else { '' }
    $out += ("{0:x}:{1}{2}:{3}" -f [int64]$h, $state, $fg, $t.Substring(0, [Math]::Min(24, $t.Length)))
  }
  ($out | Sort-Object) -join ' | '
}
if ($Seconds -le 0) { Snap; exit 0 }
$watch = [Diagnostics.Stopwatch]::StartNew(); $last = ''
while ($watch.Elapsed.TotalSeconds -lt $Seconds) {
  $n += 1; if ($n % 40 -eq 0) { $pids = @{}; Get-Process -Name $Program -ErrorAction SilentlyContinue | ForEach-Object { $pids[[uint32]$_.Id] = $true } }
  $now = Snap
  if ($now -ne $last) { "{0,6} ms  {1}" -f [int]$watch.Elapsed.TotalMilliseconds, $now; $last = $now }
  Start-Sleep -Milliseconds $EveryMs
}
