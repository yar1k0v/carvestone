# Builds the release binary and copies it into a folder that is on PATH.
# Usage: scripts/install.ps1 [-Dir <folder>] [-Force]
# Dir defaults to ~/.local/bin. A stone.exe that is already there is replaced only with -Force.
param(
    [string]$Dir = (Join-Path $HOME ".local/bin"),
    [switch]$Force
)
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
$target = Join-Path $Dir "stone.exe"

# Checked before the build, so a refusal costs no build time.
if ((Test-Path $target) -and -not $Force) {
    $version = try { & $target --version 2>$null } catch { $null }
    if (-not $version) { $version = "version unknown" }
    [Console]::Error.WriteLine("$target exists ($version). Pass -Force to replace it.")
    exit 1
}

Push-Location $root
try {
    cargo build --release --locked --bin stone
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "target" }
    New-Item -ItemType Directory -Force -Path $Dir | Out-Null
    Copy-Item (Join-Path $targetDir "release/stone.exe") $target -Force
}
finally {
    Pop-Location
}

Write-Output "installed $(& $target --version) in $Dir"
$onPath = ($env:PATH -split ';') | Where-Object { $_.TrimEnd('\', '/') -eq (Resolve-Path $Dir).Path.TrimEnd('\', '/') }
if (-not $onPath) { Write-Output "$Dir is not on PATH; add it, or call $target" }
