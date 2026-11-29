param(
    [string]$Exe = "$PSScriptRoot\target\release\iced-shell.exe",
    [string]$Out = "$PSScriptRoot\..\..\docs\evidence\S1-iced-shell.png",
    [string]$Title = "Hyrule Tracker shell"
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public struct RECT { public int Left; public int Top; public int Right; public int Bottom; }
public class Native {
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hwnd, IntPtr hdc, uint flags);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
"@

[void][Native]::SetProcessDPIAware()

$process = Start-Process -FilePath $Exe -PassThru
$handle = [IntPtr]::Zero
for ($i = 0; $i -lt 120; $i++) {
    Start-Sleep -Milliseconds 250
    $process.Refresh()
    if ($process.HasExited) { throw "iced-shell exited with code $($process.ExitCode)" }
    if ($process.MainWindowHandle -ne [IntPtr]::Zero -and $process.MainWindowTitle -eq $Title) {
        $handle = $process.MainWindowHandle
        break
    }
}
if ($handle -eq [IntPtr]::Zero) { Stop-Process -Id $process.Id -Force; throw "window '$Title' not found" }

Start-Sleep -Milliseconds 1500

$rect = New-Object RECT
[void][Native]::GetWindowRect($handle, [ref]$rect)
$width = $rect.Right - $rect.Left
$height = $rect.Bottom - $rect.Top

$outDir = Split-Path -Parent $Out
if (-not (Test-Path $outDir)) { New-Item -ItemType Directory -Path $outDir -Force | Out-Null }

$bitmap = New-Object System.Drawing.Bitmap $width, $height
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$hdc = $graphics.GetHdc()
[void][Native]::PrintWindow($handle, $hdc, 2)
$graphics.ReleaseHdc($hdc)
$graphics.Dispose()
$bitmap.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)

function Get-DistinctSamples($image) {
    $seen = @{}
    for ($x = 0; $x -lt $image.Width; $x += 17) {
        for ($y = 0; $y -lt $image.Height; $y += 17) {
            $seen[$image.GetPixel($x, $y).ToArgb()] = 1
        }
    }
    return $seen.Count
}

$distinct = Get-DistinctSamples $bitmap
if ($distinct -lt 12) {
    [void][Native]::SetForegroundWindow($handle)
    Start-Sleep -Milliseconds 600
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, (New-Object System.Drawing.Size $width, $height))
    $graphics.Dispose()
    $bitmap.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
    $distinct = Get-DistinctSamples $bitmap
}

$bitmap.Dispose()
Stop-Process -Id $process.Id -Force
Write-Output "$Out ${width}x${height} distinct=$distinct"
if ($distinct -lt 12) { throw "capture looks blank" }
