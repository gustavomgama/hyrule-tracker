param([switch]$Keep)

$root = $PSScriptRoot
$repo = 'gustavomgama/hyrule-tracker'
$tag = 's5-scratch-' + (Get-Date -Format 'yyyyMMddHHmmss')
$next = '0.2.0'
$current = '0.1.0'
$asset = "update-spike-$next.exe"
$assetUrl = "https://github.com/$repo/releases/download/$tag/$asset"
$manifestUrl = "https://github.com/$repo/releases/download/$tag/latest.json"
$run = Join-Path $root 'run'
$target = Join-Path $root 'target\release\update-spike.exe'
$env:PATH = "C:\msys64\mingw64\bin;$env:PATH"
New-Item -ItemType Directory -Force -Path $run | Out-Null

function Build([string]$version) {
    $env:SPIKE_VERSION = $version
    & cargo +stable-x86_64-pc-windows-gnu build --release --manifest-path (Join-Path $root 'Cargo.toml') 2>&1 | Out-Null
    if (-not (Test-Path $target)) { throw "build $version produced no binary" }
}

function DropRelease {
    & gh release view $tag --repo $repo 2>&1 | Out-Null
    if ($LASTEXITCODE -eq 0) { & gh release delete $tag --repo $repo --yes --cleanup-tag 2>&1 | Out-Null }
}

Build $next
Copy-Item $target (Join-Path $run $asset) -Force
$sha = (Get-FileHash -Algorithm SHA256 (Join-Path $run $asset)).Hash.ToLower()
@{ version = $next; url = $assetUrl; sha256 = $sha } | ConvertTo-Json -Compress | Set-Content (Join-Path $run 'latest.json') -Encoding ascii
@{ version = $next; url = $assetUrl; sha256 = ('0' * 64) } | ConvertTo-Json -Compress | Set-Content (Join-Path $run 'latest-bad.json') -Encoding ascii
$manifestBadUrl = "https://github.com/$repo/releases/download/$tag/latest-bad.json"

Build $current
Copy-Item $target (Join-Path $run 'update-spike.exe') -Force
$currentSha = (Get-FileHash -Algorithm SHA256 (Join-Path $run 'update-spike.exe')).Hash.ToLower()

DropRelease
& gh release create $tag (Join-Path $run $asset) (Join-Path $run 'latest.json') (Join-Path $run 'latest-bad.json') --repo $repo --title 'S5 scratch' --notes 'throwaway artifact for the S5 self replace proof' --prerelease 2>&1 | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'gh release create failed' }

$served = $false
foreach ($try in 1..15) {
    try {
        $head = Invoke-WebRequest -Uri $assetUrl -Method Head -UseBasicParsing -ErrorAction Stop
        if ($head.StatusCode -eq 200) { $served = $true; break }
    } catch { Start-Sleep -Seconds 2 }
}

Write-Output "release $tag asset sha256 $sha served $served"
$report = Join-Path $run 'report.txt'
$bad = & (Join-Path $run 'update-spike.exe') --manifest $manifestBadUrl 2>&1
$badCode = $LASTEXITCODE
$bad | ForEach-Object { Write-Output "tampered $_" }
$untouched = (Get-FileHash -Algorithm SHA256 (Join-Path $run 'update-spike.exe')).Hash.ToLower() -eq $currentSha
$refused = $badCode -ne 0 -and @($bad | Where-Object { $_ -like '*sha256 mismatch*' }).Count -eq 1 -and $untouched
Write-Output "tampered exit $badCode untouched $untouched"

Remove-Item $report -ErrorAction SilentlyContinue
$lines = & (Join-Path $run 'update-spike.exe') --manifest $manifestUrl --report $report 2>&1
$code = $LASTEXITCODE
$lines | ForEach-Object { Write-Output $_ }

$replacedSha = (Get-FileHash -Algorithm SHA256 (Join-Path $run 'update-spike.exe')).Hash.ToLower()
$relaunch = @($lines | Where-Object { $_ -like 'relaunch version *' })[-1]
$ok = $served -and $refused -and $code -eq 0 -and $replacedSha -eq $sha -and $relaunch -eq "relaunch version $next"
if (-not $Keep) { DropRelease }
Write-Output "replaced sha256 $replacedSha exit $code"
if ($ok) { Write-Output 'update=pass'; exit 0 }
Write-Output 'update=fail'; exit 1
