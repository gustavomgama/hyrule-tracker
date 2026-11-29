param([int[]]$TargetPid)
$root = $PSScriptRoot
$repo = Split-Path (Split-Path $root)
$exe = Join-Path $root 'target\release\live.exe'
if (-not (Test-Path $exe)) { Write-Output "build first: cargo build --release in $root"; exit 2 }
$targets = if ($TargetPid) { $TargetPid } else { @(Get-Process longshot -ErrorAction SilentlyContinue | ForEach-Object { $_.Id }) }
if (-not $targets.Count) { Write-Output 'no Longshot running'; exit 2 }
$pids = @($targets | ForEach-Object { '--pid'; $_ })
$tsx = Join-Path $repo 'node_modules\.bin\tsx.cmd'
$oracleArgs = @((Join-Path $root 'oracle.ts')) + $pids

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Freeze {
  [DllImport("ntdll.dll")] public static extern int NtSuspendProcess(IntPtr h);
  [DllImport("ntdll.dll")] public static extern int NtResumeProcess(IntPtr h);
  [DllImport("kernel32.dll", SetLastError = true)] public static extern IntPtr OpenProcess(int access, bool inherit, int pid);
  [DllImport("kernel32.dll", SetLastError = true)] public static extern bool CloseHandle(IntPtr h);
}
"@

$handles = @()
foreach ($t in $targets) {
  $h = [Freeze]::OpenProcess(0x0800, $false, $t)
  if ($h -ne [IntPtr]::Zero) { [void][Freeze]::NtSuspendProcess($h); $handles += $h }
}
try {
  $oracle = & $tsx $oracleArgs 2>&1
  $rust = & $exe $pids 2>&1
} finally {
  foreach ($h in $handles) { [void][Freeze]::NtResumeProcess($h); [void][Freeze]::CloseHandle($h) }
}

function Picked($lines, $name) { @($lines | Where-Object { $_ -like "$name *" })[-1] }
$oraclePos = Picked $oracle 'pos'
$rustPos = Picked $rust 'pos'
$oracleScene = Picked $oracle 'scene'
$rustScene = Picked $rust 'scene'
Write-Output "oracle $oraclePos $oracleScene"
Write-Output "rust   $rustPos $rustScene"
if (-not $oraclePos -or -not $rustPos) { Write-Output 'parity=fail no position read'; exit 1 }
if ($oraclePos -ne $rustPos -or $oracleScene -ne $rustScene) { Write-Output 'parity=fail'; exit 1 }
Write-Output 'parity=pass'
exit 0
