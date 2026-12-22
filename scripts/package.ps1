# Build release binaries and assemble a Windows package:
#   dist\CodeLore-<version>-windows-x64.zip           (+ .sha256)
#   dist\CodeWiki-<version>-windows-x64.zip           (+ .sha256)
#   dist\CodeLore-<version>-windows-x64-setup.exe     (+ .sha256)
#
# The zip holds the three programs (codelore, codelore-mcp, codelore-app), the
# three shims of the old names (codewiki, codewiki-mcp, codewiki-app, from the
# crate legacy-names, which forward to the new programs), the agent plugins,
# the licence files, install.ps1 / uninstall.ps1 and the install.cmd /
# uninstall.cmd launchers that run them past Windows's default script policy.
# The setup program (scripts\setup\codelore.iss) carries the same files and
# runs install.ps1; it is built when the Inno Setup 6 compiler, ISCC.exe, is
# found.
#
# The CodeWiki-named zip is a byte-identical copy of the CodeLore one, kept for
# the updater of CodeWiki 0.10.x, which looks for exactly that file name in the
# release (and its .sha256) and starts codewiki-app.exe afterwards. Users
# download the CodeLore names.
# Run from the repository root:
#   pwsh scripts\package.ps1
#
# Error reports: a build made while CODELORE_SENTRY_DSN (or the old name,
# CODEWIKI_SENTRY_DSN) is set carries that DSN, and sends reports once the
# user turns them on (crates/cl-telemetry). The value is never printed. The
# debug files of all six programs go to dist\symbols-<version>\, never into
# the zip; the release workflow uploads them to Sentry, which needs them to
# name the functions of a release build's stack trace.
param(
    # Skip `cargo build` and package what is already in target\release.
    [switch]$NoBuild,
    # Build only the zip, not the setup program.
    [switch]$NoSetup
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

# Line tables and a PDB file beside each program. `strip = true` in the
# release profile would link with /DEBUG:NONE and write none. The Docker
# image, built by the same profile on Linux, keeps it as it is.
$env:CARGO_PROFILE_RELEASE_DEBUG = "line-tables-only"
$env:CARGO_PROFILE_RELEASE_STRIP = "none"

if (-not $NoBuild) {
    cargo build --release --locked -p codelore -p codelore-mcp -p codelore-app -p legacy-names
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
}

$manifest = Get-Content (Join-Path $root "Cargo.toml") -Raw
if ($manifest -notmatch '(?m)^version\s*=\s*"([^"]+)"') { throw "no workspace version in Cargo.toml" }
$version = $Matches[1]

$name = "CodeLore-$version-windows-x64"
$dist = Join-Path $root "dist"
$stage = Join-Path $dist $name
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force $stage | Out-Null

# The programs, then the shims that keep the old names working.
$programs = @("codelore", "codelore-mcp", "codelore-app", "codewiki", "codewiki-mcp", "codewiki-app")
foreach ($program in $programs) {
    $exe = "$program.exe"
    $source = Join-Path $root "target\release\$exe"
    if (-not (Test-Path $source)) { throw "missing $source; build first" }
    Copy-Item $source $stage
}

# Each of the six programs and its PDB, for Sentry. Kept out of the zip: the
# PDBs are large and of no use on the user's machine.
$symbols = Join-Path $dist "symbols-$version"
if (Test-Path $symbols) { Remove-Item -Recurse -Force $symbols }
New-Item -ItemType Directory -Force $symbols | Out-Null
foreach ($program in $programs) {
    $pdb = Join-Path $root "target\release\$($program.Replace('-', '_')).pdb"
    if (-not (Test-Path $pdb)) { throw "missing $pdb; the release build wrote no debug file" }
    Copy-Item $pdb $symbols
    Copy-Item (Join-Path $root "target\release\$program.exe") $symbols
}
$hasDsn = $env:CODELORE_SENTRY_DSN -or $env:CODEWIKI_SENTRY_DSN
$reports = if ($hasDsn) { "carries a DSN" } else { "carries no DSN" }
"error reports: this build $reports; debug files in $symbols"

foreach ($file in "LICENSE", "NOTICE") { Copy-Item (Join-Path $root $file) $stage }
Copy-Item -Recurse (Join-Path $root "plugins") (Join-Path $stage "plugins")
foreach ($script in "install.ps1", "uninstall.ps1", "install.cmd", "uninstall.cmd") {
    Copy-Item (Join-Path $PSScriptRoot $script) $stage
}

# The checksum file beside a package, in the form `sha256sum -c` reads: LF line
# end, since a carriage return would be read as part of the name.
function Write-Checksum([string]$File) {
    $hash = (Get-FileHash -Algorithm SHA256 $File).Hash.ToLowerInvariant()
    "$hash  $(Split-Path -Leaf $File)`n" | Set-Content -NoNewline -Encoding ascii "$File.sha256"
}

$zip = Join-Path $dist "$name.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zip
Write-Checksum $zip
$size = [math]::Round((Get-Item $zip).Length / 1MB, 1)
"packaged $zip ($size MB)"

# The same bytes under the old name, for the updater of CodeWiki 0.10.x.
$legacyZip = Join-Path $dist "CodeWiki-$version-windows-x64.zip"
Copy-Item -Force $zip $legacyZip
Write-Checksum $legacyZip
"packaged $legacyZip (a copy of the zip above)"

# The setup program, from the same stage folder as the zip. Without the
# compiler the zip is still built: say so and go on.
if (-not $NoSetup) {
    $iscc = (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source
    if (-not $iscc) {
        $iscc = @("${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe") |
            Where-Object { Test-Path $_ } | Select-Object -First 1
    }
    if ($iscc) {
        $setupName = "$name-setup"
        $setup = Join-Path $dist "$setupName.exe"
        if (Test-Path $setup) { Remove-Item -Force $setup }
        # The file version takes numbers only: 0.3.1 for 0.3.1-rc.1.
        $fileVersion = $version -replace '-.*$', ''
        $icon = Join-Path $root "crates\codelore-app\resources\codelore.ico"
        & $iscc /Q "/DAppVersion=$version" "/DFileVersion=$fileVersion" "/DStage=$stage" "/DIcon=$icon" `
            "/O$dist" "/F$setupName" (Join-Path $PSScriptRoot "setup\codelore.iss")
        if ($LASTEXITCODE -ne 0) { throw "ISCC failed (exit code $LASTEXITCODE)" }
        Write-Checksum $setup
        $size = [math]::Round((Get-Item $setup).Length / 1MB, 1)
        "packaged $setup ($size MB)"
    } else {
        "no Inno Setup compiler (ISCC.exe) found; the setup program was not built"
    }
}
