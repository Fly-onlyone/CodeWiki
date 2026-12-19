# Install CodeLore for the current user. No administrator rights needed.
# install.cmd beside it runs this past Windows's default script policy.
#
# Copies the programs next to this script to %LOCALAPPDATA%\Programs\CodeLore,
# adds that folder to the user PATH (so agents can start `codelore-mcp`), and
# creates a Start Menu shortcut for the desktop app.
param(
    # Install folder.
    [string]$Target = (Join-Path $env:LOCALAPPDATA "Programs\CodeLore"),
    # Leave the user PATH alone.
    [switch]$NoPath,
    # Do not create the Start Menu shortcut.
    [switch]$NoShortcut
)
$ErrorActionPreference = "Stop"
$source = $PSScriptRoot

foreach ($exe in "codelore.exe", "codelore-mcp.exe", "codelore-app.exe") {
    if (-not (Test-Path (Join-Path $source $exe))) { throw "$exe is not next to install.ps1" }
}

# A running backend or app keeps its file locked. Stop-Process returns before
# Windows lets go of the file, so wait for each process to end. The app may
# be running with no window, in the tray: say that it was stopped.
$appWasRunning = $false
foreach ($process in "codelore-app", "codelore-mcp", "codelore") {
    $running = @(Get-Process $process -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -and $_.Path.StartsWith($Target, [StringComparison]::OrdinalIgnoreCase) })
    if ($running -and $process -eq "codelore-app") { $appWasRunning = $true }
    $running | Stop-Process -Force -PassThru |
        Wait-Process -Timeout 10 -ErrorAction SilentlyContinue
}
if ($appWasRunning) { "stopped the running CodeLore; start it again from the Start Menu" }

New-Item -ItemType Directory -Force $Target | Out-Null
foreach ($item in "codelore.exe", "codelore-mcp.exe", "codelore-app.exe", "LICENSE", "NOTICE", "uninstall.ps1", "uninstall.cmd") {
    Copy-Item (Join-Path $source $item) $Target -Force
}
if (Test-Path (Join-Path $source "plugins")) {
    Copy-Item -Recurse -Force (Join-Path $source "plugins") $Target
}

if (-not $NoPath) {
    $path = [Environment]::GetEnvironmentVariable("Path", "User")
    $parts = @($path -split ";" | Where-Object { $_ })
    if ($parts -notcontains $Target) {
        [Environment]::SetEnvironmentVariable("Path", (($parts + $Target) -join ";"), "User")
        "added $Target to the user PATH; open a new terminal to use it"
    }
}

if (-not $NoShortcut) {
    $menu = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
    $shell = New-Object -ComObject WScript.Shell
    $shortcut = $shell.CreateShortcut((Join-Path $menu "CodeLore.lnk"))
    $shortcut.TargetPath = Join-Path $Target "codelore-app.exe"
    # Not the profile: the app takes a working folder that is a repository as
    # the one to open, and the profile must never be indexed by accident.
    $shortcut.WorkingDirectory = $Target
    $shortcut.Description = "CodeLore desktop app"
    $shortcut.Save()
}

"installed CodeLore to $Target"
