# Remove a CodeLore installation made by install.ps1. uninstall.cmd beside it
# runs this past Windows's default script policy.
#
# Removes the programs and the shims of the old names (codewiki, codewiki-mcp,
# codewiki-app), the PATH entry, the Start Menu shortcuts (CodeLore.lnk, and
# CodeWiki.lnk of CodeWiki 0.10.x), the start with Windows (the Run values
# CodeLore and CodeWiki) and the name and icon Windows shows the app's
# notifications under (CodeLore.App and CodeWiki.App). Each of those goes only
# when it belongs to this installation. Wikis live inside each repository and
# are not touched. The index cache, the installed logs in
# %LOCALAPPDATA%\CodeLore (or CODELORE_DATA_DIR, or the old CODEWIKI_DATA_DIR),
# the embedding models an older version downloaded there (its folder models)
# and the settings in %APPDATA%\CodeLore are kept unless -PurgeData is given;
# -PurgeData also deletes the folders %LOCALAPPDATA%\CodeWiki and
# %APPDATA%\CodeWiki that CodeWiki 0.10.x used. The folder cuda an older
# version put beside the programs is removed with them. The folders
# CodeLore-Dev and CodeWiki-Dev, which debug builds from the sources use, and
# CodeWiki-release, which holds the release keys, are never touched.
param(
    [string]$Target = $PSScriptRoot,
    # Also delete the index cache, the models an older version downloaded, the
    # logs and the settings.
    [switch]$PurgeData
)
$ErrorActionPreference = "Stop"
$Target = (Resolve-Path $Target).Path

# uninstall.ps1 alone: an earlier run stopped after deleting the programs.
# Each step below removes only what is there, so a second run finishes it.
if (-not (Test-Path (Join-Path $Target "codelore-app.exe")) -and
    -not (Test-Path (Join-Path $Target "uninstall.ps1"))) {
    throw "$Target does not look like a CodeLore installation"
}

# Delete a file or folder, trying again for a few seconds: Windows can hold a
# program file a moment after its process has ended.
function Remove-Patiently([string]$Path) {
    for ($attempt = 1; ; $attempt++) {
        try {
            Remove-Item -Recurse -Force $Path -ErrorAction Stop
            return
        } catch {
            if ($attempt -ge 20) { throw }
            Start-Sleep -Milliseconds 250
        }
    }
}

# Stop-Process returns before Windows lets go of the program file, so wait for
# each process to end before deleting anything. codelore-embed-cuda (and
# codewiki-embed-cuda) is the worker of an older version.
$names = "codelore-app", "codelore-mcp", "codelore", "codelore-embed-cuda",
    "codewiki-app", "codewiki-mcp", "codewiki", "codewiki-embed-cuda"
foreach ($process in $names) {
    Get-Process $process -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -and $_.Path.StartsWith($Target, [StringComparison]::OrdinalIgnoreCase) } |
        Stop-Process -Force -PassThru |
        Wait-Process -Timeout 10 -ErrorAction SilentlyContinue
}

# The programs go first. If one cannot be deleted, the script stops here and
# the PATH entry and the shortcut still lead to a working installation.
foreach ($item in "codelore-app.exe", "codelore-mcp.exe", "codelore.exe", "codewiki-app.exe", "codewiki-mcp.exe", "codewiki.exe", "cuda", "plugins", "LICENSE", "NOTICE") {
    $file = Join-Path $Target $item
    if (Test-Path $file) { Remove-Patiently $file }
}
# What an update by the app leaves until its next start: the files it
# replaced (`codelore.exe.old`, `plugins.old2`) and its download folder.
Get-ChildItem -Force $Target |
    Where-Object { $_.Name -match '\.old\d*$' -or $_.Name -eq ".update" } |
    ForEach-Object { Remove-Patiently $_.FullName }

# The user PATH names the install folder. Besides this one, the two standard
# folders (Programs\CodeLore, and Programs\CodeWiki of CodeWiki 0.10.x) lose
# their entry when they hold no installation of their own.
$standard = foreach ($name in "CodeLore", "CodeWiki") { Join-Path $env:LOCALAPPDATA "Programs\$name" }
$gone = @($Target) + @($standard | Where-Object {
        $_ -ne $Target -and -not (Test-Path (Join-Path $_ "uninstall.ps1"))
    })
$path = [Environment]::GetEnvironmentVariable("Path", "User")
$parts = @($path -split ";" | Where-Object { $_ })
$kept = @($parts | Where-Object { $gone -notcontains $_ })
if ($kept.Count -ne $parts.Count) {
    [Environment]::SetEnvironmentVariable("Path", ($kept -join ";"), "User")
}

# The Start Menu shortcuts: CodeLore.lnk, and CodeWiki.lnk of CodeWiki 0.10.x,
# which may point at either app program. Only a shortcut that points at this
# installation is removed.
$menu = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
$apps = "codelore-app.exe", "codewiki-app.exe" | ForEach-Object { Join-Path $Target $_ }
$shell = New-Object -ComObject WScript.Shell
foreach ($name in "CodeLore.lnk", "CodeWiki.lnk") {
    $shortcut = Join-Path $menu $name
    if ((Test-Path $shortcut) -and ($apps -contains $shell.CreateShortcut($shortcut).TargetPath)) {
        Remove-Item -Force $shortcut
    }
}

# "Start with Windows" in the app's settings is one value under the user's Run
# key (crates/codelore-app/src/autostart.rs); CodeWiki 0.10.x wrote it as
# CodeWiki. Only a value that starts this installation is removed.
$run = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
$commands = $apps | ForEach-Object { '"{0}" --tray' -f $_ }
foreach ($name in "CodeLore", "CodeWiki") {
    $started = (Get-ItemProperty -Path $run -Name $name -ErrorAction SilentlyContinue).$name
    if ($started -and ($commands -contains $started.Trim())) {
        Remove-ItemProperty -Path $run -Name $name
    }
}

# The name and the icon Windows shows above the app's notifications
# (APP_IDENTITY in crates/codelore-app/src/main.rs, and identity.rs beside
# it); CodeWiki 0.10.x registered CodeWiki.App. The icon is a copy of the
# app's logo in the data folder that the key names, so it goes with the key,
# and only by its own file name. A copy left behind harms nothing.
foreach ($name in "CodeLore.App", "CodeWiki.App") {
    $identity = "HKCU:\Software\Classes\AppUserModelId\$name"
    if (Test-Path $identity) {
        $icon = (Get-ItemProperty -Path $identity -Name "IconUri" -ErrorAction SilentlyContinue).IconUri
        if ($icon -and (Split-Path -Leaf $icon) -ieq "notification-icon.png" -and (Test-Path -LiteralPath $icon -PathType Leaf)) {
            Remove-Item -Force -LiteralPath $icon -ErrorAction SilentlyContinue
        }
        Remove-Item -Recurse -Force $identity
    }
}

if ($PurgeData) {
    # The same folders the programs use: cw_core::paths::data_dir() for the
    # index, the backend's state and the logs (CODELORE_DATA_DIR, else the old
    # CODEWIKI_DATA_DIR, else %LOCALAPPDATA%\CodeLore), and the app's settings.
    # The folders CodeWiki 0.10.x used go too. CodeWiki-release is not one of
    # them: it holds the release keys, and no version of the app writes it.
    $data = if ($env:CODELORE_DATA_DIR) { $env:CODELORE_DATA_DIR }
        elseif ($env:CODEWIKI_DATA_DIR) { $env:CODEWIKI_DATA_DIR }
        else { Join-Path $env:LOCALAPPDATA "CodeLore" }
    $settings = Join-Path $env:APPDATA "CodeLore"
    $old = (Join-Path $env:LOCALAPPDATA "CodeWiki"), (Join-Path $env:APPDATA "CodeWiki")
    foreach ($folder in @($data, $settings) + $old) {
        if (Test-Path $folder) { Remove-Patiently $folder }
    }
}

# cmd.exe reads uninstall.cmd while it runs, so neither script can delete itself.
"removed CodeLore from $Target (uninstall.ps1, uninstall.cmd and the folder remain; delete them by hand)"
