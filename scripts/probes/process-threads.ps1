# <wtl> project: orca | file: scripts/probes/process-threads.ps1 | author: watchthelight </wtl>
<#
What the threads of a program and of the programs it started are doing: one line for each
process, with its kind, the processor time it has used so far and how many of its threads are
in which state. It is for a window that has stopped answering. A process whose threads are all
"Suspended" was stopped from outside; one whose threads wait as usual and that still uses no
processor time is waiting for something. Reads only, and changes nothing.

  powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/probes/process-threads.ps1 -Root <process id>

The WebView2 processes under Orca are told apart by their own command lines: browser,
gpu-process, renderer, utility and crashpad-handler.
#>
param([Parameter(Mandatory = $true)][int]$Root)

$all = @(Get-CimInstance Win32_Process)
$first = $all | Where-Object { [int]$_.ProcessId -eq $Root }
if ($null -eq $first) {
  "no process $Root"
  exit 1
}

# A process id is used again once its process has ended, so a child counts only when it was
# started after its parent.
$tree = New-Object System.Collections.Generic.List[object]
$tree.Add($first)
for ($at = 0; $at -lt $tree.Count; $at++) {
  $parent = $tree[$at]
  foreach ($one in $all) {
    if ([int]$one.ParentProcessId -ne [int]$parent.ProcessId) { continue }
    if ($one.CreationDate -lt $parent.CreationDate) { continue }
    if ($tree | Where-Object { $_.ProcessId -eq $one.ProcessId }) { continue }
    $tree.Add($one)
  }
}

foreach ($one in $tree) {
  $process = Get-Process -Id $one.ProcessId -ErrorAction SilentlyContinue
  if ($null -eq $process) { continue }
  $line = [string]$one.CommandLine
  $kind = [regex]::Match($line, '--type=([a-z-]+)').Groups[1].Value
  if ($kind -eq '') {
    $kind = if ($process.ProcessName -eq 'msedgewebview2') { 'browser' } else { $process.ProcessName }
  }
  $part = [regex]::Match($line, '--utility-sub-type=([A-Za-z0-9_.]+)').Groups[1].Value
  if ($part -ne '') { $kind = "$kind $part" }
  $states = $process.Threads |
    Group-Object { if ($_.ThreadState -eq 'Wait') { [string]$_.WaitReason } else { [string]$_.ThreadState } } |
    Sort-Object Name |
    ForEach-Object { '{0} {1}' -f $_.Count, $_.Name }
  $used = [Math]::Round($process.TotalProcessorTime.TotalSeconds, 2).ToString([Globalization.CultureInfo]::InvariantCulture)
  '{0} {1}: {2} s of processor time, threads: {3}' -f $one.ProcessId, $kind, $used, ($states -join ', ')
}
