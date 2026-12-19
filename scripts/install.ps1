# Install CodeLore for the current user. No administrator rights needed.
# install.cmd beside it runs this past Windows's default script policy.
#
# Copies the programs next to this script to %LOCALAPPDATA%\Programs\CodeLore,
# adds that folder to the user PATH (so agents can start `codelore-mcp`), and
# creates a Start Menu shortcut for the desktop app. The three shims of the
# old names (codewiki, codewiki-mcp, codewiki-app, which forward to the
# programs above) are copied with them, so an agent or a shortcut that still
# starts CodeWiki keeps working.
#
# An installation of CodeWiki 0.10.x lives in %LOCALAPPDATA%\Programs\CodeWiki.
# When that folder holds one (uninstall.ps1 is there) and Programs\CodeLore
# does not exist, CodeLore goes into the old folder, as the setup program's
# previous-folder rule does. The same run replaces CodeWiki's own traces: the
# shortcut CodeWiki.lnk becomes CodeLore.lnk, a "start with Windows" value
# CodeWiki becomes CodeLore, and the notification identity CodeWiki.App goes.
param(
    # Install folder. Without it: the old CodeWiki folder if it holds an
    # installation and Programs\CodeLore does not exist, else Programs\CodeLore.
    [string]$Target,
    # Leave the user PATH alone.
    [switch]$NoPath,
    # Do not create the Start Menu shortcut.
    [switch]$NoShortcut
)
$ErrorActionPreference = "Stop"
$source = $PSScriptRoot

if (-not $Target) {
    $new = Join-Path $env:LOCALAPPDATA "Programs\CodeLore"
    $old = Join-Path $env:LOCALAPPDATA "Programs\CodeWiki"
    $Target = if ((Test-Path (Join-Path $old "uninstall.ps1")) -and -not (Test-Path $new)) { $old } else { $new }
}

$programs = "codelore.exe", "codelore-mcp.exe", "codelore-app.exe"
$shims = "codewiki.exe", "codewiki-mcp.exe", "codewiki-app.exe"
foreach ($exe in $programs + $shims) {
    if (-not (Test-Path (Join-Path $source $exe))) { throw "$exe is not next to install.ps1" }
}

# A running backend or app keeps its file locked. Stop-Process returns before
# Windows lets go of the file, so wait for each process to end. The app may
# be running with no window, in the tray: say that it was stopped.
$appWasRunning = $false
foreach ($process in "codelore-app", "codelore-mcp", "codelore", "codewiki-app", "codewiki-mcp", "codewiki") {
    $running = @(Get-Process $process -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -and $_.Path.StartsWith($Target, [StringComparison]::OrdinalIgnoreCase) })
    if ($running -and $process -eq "codelore-app") { $appWasRunning = $true }
    $running | Stop-Process -Force -PassThru |
        Wait-Process -Timeout 10 -ErrorAction SilentlyContinue
}
if ($appWasRunning) { "stopped the running CodeLore; start it again from the Start Menu" }

New-Item -ItemType Directory -Force $Target | Out-Null
foreach ($item in $programs + $shims + "LICENSE", "NOTICE", "uninstall.ps1", "uninstall.cmd") {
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
    # The shortcut of CodeWiki 0.10.x; CodeLore.lnk replaces it.
    $oldShortcut = Join-Path $menu "CodeWiki.lnk"
    if (Test-Path $oldShortcut) { Remove-Item -Force $oldShortcut }
}

# "Start with Windows": a value CodeWiki under the user's Run key (written by
# CodeWiki 0.10.x) becomes the value CodeLore, which starts this installation.
# The app writes the same value (crates/codelore-app/src/autostart.rs).
$run = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
# Only a value that starts a program in the folder this install replaces is
# moved (the comparison uninstall.ps1 makes); another copy's value stays.
$oldRun = (Get-ItemProperty -Path $run -Name "CodeWiki" -ErrorAction SilentlyContinue).CodeWiki
$commands = "codelore-app.exe", "codewiki-app.exe" | ForEach-Object { '"{0}" --tray' -f (Join-Path $Target $_) }
if ($oldRun -and ($commands -contains $oldRun.Trim())) {
    Set-ItemProperty -Path $run -Name "CodeLore" -Value ('"{0}" --tray' -f (Join-Path $Target "codelore-app.exe"))
    Remove-ItemProperty -Path $run -Name "CodeWiki"
}

# The name and icon Windows showed above CodeWiki's notifications. The app
# registers CodeLore.App itself; its icon copy lives in the data folder and
# harms nothing when left.
$identity = "HKCU:\Software\Classes\AppUserModelId\CodeWiki.App"
if (Test-Path $identity) { Remove-Item -Recurse -Force $identity }

"installed CodeLore to $Target"
