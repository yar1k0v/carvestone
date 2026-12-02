# Builds the release binary and copies it into a folder that is on PATH.
# Usage: scripts/install.ps1 [-Dir <folder>] [-Force] [-ReplaceOld]
# Dir defaults to ~/.local/bin.
# A stone.exe 0.7 or newer that is already there is replaced only with -Force.
# A stone.exe older than 0.7 is replaced only with -ReplaceOld; -Force is not enough. The old stone has
# commands this one does not have, and agent rules and hooks on the machine may still call them.
param(
    [string]$Dir = (Join-Path $HOME ".local/bin"),
    [switch]$Force,
    [switch]$ReplaceOld
)
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
$target = Join-Path $Dir "stone.exe"

# Checked before the build, so a refusal costs no build time.
if (Test-Path $target) {
    $version = try { & $target --version 2>$null } catch { $null }
    # 0.0 to 0.6, and a file that does not answer --version, count as the old stone.
    $old = (-not $version) -or ($version -notmatch '^stone \d') -or ($version -match '^stone 0\.[0-6](\D|$)')
    if ($old) {
        if (-not $version) { $version = "version unknown" }
        [Console]::Error.WriteLine(@"
$target is an old stone ($version), from before 0.7.
stone 0.7 does not have these commands of the old one:
  recall, forget, brief, get, list, code outline, history, arch, new, edit, link, task, config, delete,
  hook, skills, self, instructions, project, mcp, serve, and remember --kind.
  context, find, check, init and remember are still there, with other arguments and other output.
Agent rules, skills and harness hooks on this machine that call them fail once the old stone is replaced.
The two can live side by side: install 0.7 into another folder (scripts/install.ps1 -Dir <folder>) and call
it by its path, or put that folder before this one on PATH only where the new stone is wanted.
"@)
        if (-not $ReplaceOld) {
            [Console]::Error.WriteLine("Nothing was installed. Pass -ReplaceOld to replace the old stone anyway; -Force is not enough.")
            exit 1
        }
        [Console]::Error.WriteLine("-ReplaceOld was given: replacing it.")
    }
    elseif (-not $Force -and -not $ReplaceOld) {
        [Console]::Error.WriteLine("$target exists ($version). Pass -Force to replace it.")
        exit 1
    }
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
$installed = (Resolve-Path $target).Path
$onPath = ($env:PATH -split ';') | Where-Object { $_ -and ($_.TrimEnd('\', '/') -eq (Resolve-Path $Dir).Path.TrimEnd('\', '/')) }
if (-not $onPath) {
    Write-Output "$Dir is not on PATH; add it, or call $target"
}
else {
    $first = Get-Command stone -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($first -and ($first.Source -ne $installed)) {
        $firstVersion = try { & $first.Source --version 2>$null } catch { "version unknown" }
        Write-Output "another stone comes first on PATH and is the one that runs: $($first.Source) ($firstVersion)"
    }
}
