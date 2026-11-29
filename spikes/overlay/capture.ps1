param(
    [string]$Exe = "$PSScriptRoot\target\release\overlay.exe",
    [string]$Out = "$PSScriptRoot\..\..\docs\evidence\S2-overlay.png",
    [string]$Title = "Hyrule Tracker overlay"
)

$ErrorActionPreference = "Stop"

if ([System.Threading.Thread]::CurrentThread.ApartmentState -ne "STA") {
    & powershell.exe -NoProfile -STA -ExecutionPolicy Bypass -File $PSCommandPath -Exe $Exe -Out $Out -Title $Title
    exit $LASTEXITCODE
}

Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System;
using System.Runtime.InteropServices;
public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }
public class Native {
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hwnd);
}
"@

[void][Native]::SetProcessDPIAware()

$backdrop = New-Object System.Windows.Forms.Form
$backdrop.FormBorderStyle = [System.Windows.Forms.FormBorderStyle]::None
$backdrop.StartPosition = [System.Windows.Forms.FormStartPosition]::Manual
$backdrop.Bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$backdrop.BackColor = [System.Drawing.Color]::Magenta
$backdrop.TopMost = $true
$backdrop.ShowInTaskbar = $false
$backdrop.Show()
[System.Windows.Forms.Application]::DoEvents()

$process = Start-Process -FilePath $Exe -PassThru
$handle = [IntPtr]::Zero
for ($i = 0; $i -lt 120; $i++) {
    Start-Sleep -Milliseconds 250
    [System.Windows.Forms.Application]::DoEvents()
    $process.Refresh()
    if ($process.HasExited) { $backdrop.Close(); throw "overlay exited with code $($process.ExitCode)" }
    if ($process.MainWindowHandle -ne [IntPtr]::Zero -and $process.MainWindowTitle -eq $Title) {
        $handle = $process.MainWindowHandle
        break
    }
}
if ($handle -eq [IntPtr]::Zero) {
    $backdrop.Close()
    Stop-Process -Id $process.Id -Force
    throw "window '$Title' not found"
}

Start-Sleep -Milliseconds 2000
[System.Windows.Forms.Application]::DoEvents()

$rect = New-Object RECT
[void][Native]::GetWindowRect($handle, [ref]$rect)
$width = $rect.Right - $rect.Left
$height = $rect.Bottom - $rect.Top

$outDir = Split-Path -Parent $Out
if (-not (Test-Path $outDir)) { New-Item -ItemType Directory -Path $outDir -Force | Out-Null }

$bitmap = New-Object System.Drawing.Bitmap $width, $height
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, (New-Object System.Drawing.Size $width, $height))
$graphics.Dispose()
$bitmap.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)

$failures = New-Object System.Collections.Generic.List[string]
$tolerance = 12

function Get-Rgb($image, $x, $y) {
    $pixel = $image.GetPixel($x, $y)
    return @($pixel.R, $pixel.G, $pixel.B)
}

function Test-Near($name, $actual, $expected) {
    $delta = 0
    for ($channel = 0; $channel -lt 3; $channel++) {
        $delta = [Math]::Max($delta, [Math]::Abs($actual[$channel] - $expected[$channel]))
    }
    $verdict = "fail"
    if ($delta -le $tolerance) { $verdict = "pass" } else { $script:failures.Add($name) | Out-Null }
    Write-Output ("check {0}={1} rgb=({2},{3},{4}) delta={5}" -f $name, $verdict, $actual[0], $actual[1], $actual[2], $delta)
}

$magenta = @(255, 0, 255)
$blend = @(41, 12, 48)

Test-Near "corner_tl" (Get-Rgb $bitmap 2 2) $magenta
Test-Near "corner_tr" (Get-Rgb $bitmap ($width - 3) 2) $magenta
Test-Near "corner_bl" (Get-Rgb $bitmap 2 ($height - 3)) $magenta
Test-Near "corner_br" (Get-Rgb $bitmap ($width - 3) ($height - 3)) $magenta
Test-Near "panel_blend" (Get-Rgb $bitmap ([int]($width / 2)) ($height - 22)) $blend

$bitmap.Dispose()
Stop-Process -Id $process.Id -Force
$backdrop.Close()
$backdrop.Dispose()

Write-Output "$Out ${width}x${height}"
if ($failures.Count -gt 0) {
    Write-Output ("capture=fail " + ($failures -join ","))
    exit 1
}
Write-Output "capture=pass"
exit 0
