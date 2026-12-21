# Builds complete Antibits v0.1.0 Public Release Packages:
#   1. Standalone release antibits.exe + Windows MSI (Antibits_0.1.0_x64_en-US.msi)
#   2. Wide Native Obsidian Graphical Installer (Antibits_0.1.0_x64-setup.exe)
#   3. SHA-256 checksums manifest (CHECKSUMS.sha256)
param([switch]$SkipMainBuild)
$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
Set-Location $RepoRoot

if (-not $SkipMainBuild) {
    Write-Host "=== [1/3] Building Antibits Release Binary & Windows MSI ==="
    npx.cmd tauri build --bundles msi
    if ($LASTEXITCODE -ne 0) { throw "tauri build --bundles msi failed" }
}

$ExePath = Join-Path $RepoRoot "src-tauri\target\release\antibits.exe"
$MsiPath = Join-Path $RepoRoot "src-tauri\target\release\bundle\msi\Antibits_0.1.0_x64_en-US.msi"
if (-not (Test-Path $ExePath)) { throw "Missing release executable: $ExePath" }

Write-Host "=== [2/3] Compressing Verified Payload for Native Obsidian Installer ==="
$PayloadDir = Join-Path $RepoRoot "installer\src-tauri\payload"
New-Item -ItemType Directory -Path $PayloadDir -Force | Out-Null
$GzPath  = Join-Path $PayloadDir "antibits.exe.gz"
$ShaPath = Join-Path $PayloadDir "antibits.sha256"

python -c @"
import gzip, hashlib, pathlib
exe = pathlib.Path(r'$ExePath')
gz_out = pathlib.Path(r'$GzPath')
data = exe.read_bytes()
sha = hashlib.sha256(data).hexdigest()
pathlib.Path(r'$ShaPath').write_text(sha, encoding='ascii')
with gzip.open(gz_out, 'wb', compresslevel=9) as f:
    f.write(data)
print(f'Compressed {len(data):,} B -> {gz_out.stat().st_size:,} B (SHA-256: {sha})')
"@
if ($LASTEXITCODE -ne 0) { throw "Payload compression failed" }

Write-Host "=== [3/3] Building Wide Obsidian Graphical Setup Installer (860x550) ==="
Push-Location (Join-Path $RepoRoot "installer\src-tauri")
try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "Installer cargo build --release failed" }
} finally {
    Pop-Location
}

$ReleaseOutDir = Join-Path $RepoRoot "src-tauri\target\release\bundle\public"
New-Item -ItemType Directory -Path $ReleaseOutDir -Force | Out-Null

$BuiltSetupExe = Join-Path $RepoRoot "installer\src-tauri\target\release\antibits-setup.exe"
$FinalSetupExe = Join-Path $ReleaseOutDir "Antibits_0.1.0_x64-setup.exe"
$FinalMsi      = Join-Path $ReleaseOutDir "Antibits_0.1.0_x64_en-US.msi"
$FinalManual   = Join-Path $ReleaseOutDir "Antibits_v0.1.0_Manual.pdf"

Copy-Item -Path $BuiltSetupExe -Destination $FinalSetupExe -Force
Copy-Item -Path $MsiPath       -Destination $FinalMsi      -Force
Copy-Item -Path (Join-Path $RepoRoot "docs\Antibits_v0.1.0_Manual.pdf") -Destination $FinalManual -Force

$checksums = @()
foreach ($f in @($FinalSetupExe, $FinalMsi, $ExePath, $FinalManual)) {
    $item = Get-Item $f
    $hash = (Get-FileHash -Path $f -Algorithm SHA256).Hash.ToLower()
    $checksums += "$hash  $($item.Name)"
    Write-Host ("  [PKG] {0} | {1:N2} MiB | SHA-256={2}" -f $item.Name, ($item.Length / 1MB), $hash)
}
$ChecksumFile = Join-Path $ReleaseOutDir "CHECKSUMS.sha256"
Set-Content -Path $ChecksumFile -Value ($checksums -join "`r`n") -Encoding ASCII
Write-Host "Public release bundle ready at: $ReleaseOutDir"
