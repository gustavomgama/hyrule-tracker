param(
    [Parameter(Mandatory = $true)][string]$Dir,
    [string]$Exe = ""
)

$ErrorActionPreference = "Stop"

if (-not $Exe) { $Exe = Join-Path $PSScriptRoot "target\release\gamedata.exe" }

if (-not (Test-Path $Exe)) { Write-Output "parity=fail missing $Exe, build it first"; exit 1 }

$repo = Resolve-Path "$PSScriptRoot\..\.."
$tsx = Join-Path $repo "node_modules\.bin\tsx.cmd"
if (-not (Test-Path $tsx)) { Write-Output "parity=fail missing $tsx"; exit 1 }

$files = @(Get-ChildItem -Recurse -File -Path $Dir -Filter *.sav | Sort-Object FullName)
if ($files.Count -eq 0) { Write-Output "parity=fail no .sav under $Dir"; exit 1 }

$failed = 0
$totalLines = 0
$digest = [System.Security.Cryptography.SHA256]::Create()

foreach ($file in $files) {
    $name = $file.FullName.Substring((Resolve-Path $Dir).Path.Length).TrimStart('\', '/')
    $ts = @(& $tsx (Join-Path $PSScriptRoot "dump.ts") $file.FullName)
    $rs = @(& $Exe $file.FullName)

    $same = $ts.Count -eq $rs.Count
    $first = -1
    if ($same) {
        for ($i = 0; $i -lt $ts.Count; $i++) {
            if ($ts[$i] -ne $rs[$i]) { $same = $false; $first = $i; break }
        }
    }

    $verdict = "pass"
    if (-not $same) {
        $verdict = "fail"
        $failed++
        $tsLine = if ($first -ge 0 -and $first -lt $ts.Count) { $ts[$first] } else { "<none>" }
        $rsLine = if ($first -ge 0 -and $first -lt $rs.Count) { $rs[$first] } else { "<none>" }
        Write-Output "file $name lines ts=$($ts.Count) rust=$($rs.Count) first=$first"
        Write-Output "  ts   $tsLine"
        Write-Output "  rust $rsLine"
    } else {
        $totalLines += $ts.Count
        [void]$digest.TransformBlock([System.Text.Encoding]::UTF8.GetBytes(($ts -join "`n")), 0, [System.Text.Encoding]::UTF8.GetByteCount(($ts -join "`n")), $null, 0)
    }
    Write-Output "file $name lines=$($ts.Count) parity=$verdict"
}

[void]$digest.TransformFinalBlock([byte[]]::new(0), 0, 0)
$sha = ([System.BitConverter]::ToString($digest.Hash) -replace '-', '').ToLowerInvariant()
Write-Output "files=$($files.Count) lines=$totalLines digest=$sha"

if ($failed -gt 0) { Write-Output "parity=fail $failed of $($files.Count)"; exit 1 }
Write-Output "parity=pass"
exit 0
