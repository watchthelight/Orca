# <wtl> project: orca | file: scripts/probes/keyboard.ps1 | author: watchthelight </wtl>
# Called on the isolated desktop by keyboard.py.
param([int64]$Window, [int]$Owner, [string]$Scene)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class WindowKeys {
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr key, IntPtr data);
    [DllImport("user32.dll")] public static extern uint MapVirtualKey(uint key, uint mode);
}
'@
function Confirm-Window {
    [uint32]$actual = 0
    [void][WindowKeys]::GetWindowThreadProcessId([IntPtr]$Window, [ref]$actual)
    if (!$Owner -or $actual -ne $Owner -or $env:ORCA_DEV_PLAYER -ne "sim" -or $env:ORCA_DEV_ACCOUNTS -ne "off") {
        throw "Lost the isolated test window"
    }
}
function Send-WindowKey([int]$code) {
    $data = 1 + ([WindowKeys]::MapVirtualKey($code, 0) -shl 16)
    foreach ($message in @(256,257)) {
        Confirm-Window
        if ($message -eq 257) { $data = [long]$data + 3221225472 }
        if (![WindowKeys]::PostMessage([IntPtr]$Window, $message, [IntPtr]$code, [IntPtr]([long]$data))) {
            throw "Key delivery failed"
        }
    }
    Start-Sleep -Milliseconds 120
}
function Get-Controls {
    Confirm-Window
    $root = [System.Windows.Automation.AutomationElement]::FromHandle([IntPtr]$Window)
    $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
}
function Get-CurrentControl {
    foreach ($control in Get-Controls) {
        if ($control.Current.HasKeyboardFocus) { return $control.Current.Name }
    }
    return "<none>"
}
function Show-Names {
    foreach ($item in Get-Controls) {
        $type = $item.Current.ControlType.ProgrammaticName
        if ($item.Current.IsKeyboardFocusable -and [string]::IsNullOrWhiteSpace($item.Current.Name)) {
            throw "Unnamed keyboard control $type"
        }
        Write-Output ($type + " " + $item.Current.Name)
    }
}
function Confirm-Focus([string]$name) {
    $actual = Get-CurrentControl
    Write-Output ("focus " + $actual)
    if ($name -ne $actual) { throw "Expected $name, got $actual" }
}
[void](Get-Controls)
Start-Sleep -Milliseconds 800
Show-Names
function Find-ByTab([string]$name) {
    foreach ($i in 1..60) {
        Send-WindowKey 9
        $focused = Get-CurrentControl
        Write-Output ("tab " + $focused)
        if ($focused -eq $name) { return }
    }
    throw "Could not reach $name"
}
if ($Scene -in "home","host") {
    Find-ByTab "Settings"
    Send-WindowKey 13
    Start-Sleep -Milliseconds 800
    Show-Names
    Find-ByTab "Profile"
    Send-WindowKey 40
    Start-Sleep -Milliseconds 400
    Confirm-Focus "Music player"
    Find-ByTab "Back"
    Send-WindowKey 13
    Start-Sleep -Milliseconds 800
    Confirm-Focus "Settings"
    if ($Scene -eq "host") {
        Find-ByTab "Create a Pod"
        Send-WindowKey 13
        foreach ($i in 1..40) {
            Start-Sleep -Milliseconds 250
            if ((Get-Controls).Current.Name -contains "End Pod") { break }
        }
        Show-Names
        Find-ByTab "Add tracks"
        Find-ByTab "Pod chat"
        Find-ByTab "Settings"
        Send-WindowKey 13
        Start-Sleep -Milliseconds 800
        Find-ByTab "Back"
        Send-WindowKey 13
        Start-Sleep -Milliseconds 800
        Confirm-Focus "Settings"
        Find-ByTab "End Pod"
        Send-WindowKey 13
        Start-Sleep -Seconds 2
        Find-ByTab "Create a Pod"
    }
} elseif ($Scene -eq "playing") {
    Find-ByTab "Add tracks"
    Find-ByTab "Blue hour"
    Send-WindowKey 40
    Confirm-Focus "Weightless"
    Find-ByTab "Next"
    Find-ByTab "Volume"
    Find-ByTab "Pod chat"
}
