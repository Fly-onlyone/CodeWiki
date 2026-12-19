# Runs inside the test guest under Windows PowerShell 5.1 and prints one JSON
# document that says what the machine has and what CodeLore left on it. It looks for both
# names: CodeLore (Programs\CodeLore, CodeLore.lnk, the Run value CodeLore, CodeLore.App, the CodeLore
# data folders) and the older CodeWiki (the same under the old names). What belongs to CodeWiki has a
# key ending in "Old": shortcutOld, registry.autostartOld, registry.appIdentityOld, dataDirOld,
# prefsDirOld. -Target is the install folder to describe: Programs\CodeLore by default,
# Programs\CodeWiki for an install over CodeWiki 0.10.x.
# scripts\vm\test-release.ps1 copies it in and calls it between test cases.
param(
    [string]$Target = (Join-Path $env:LOCALAPPDATA "Programs\CodeLore"),
    # Leave out what is slow to ask Windows for (system facts, Defender, the
    # event log). For use while the app is running and the guest is busy.
    [switch]$Quick
)
$ErrorActionPreference = "SilentlyContinue"

function Get-Tree {
    param([string]$Path, [int]$Depth = 3)
    if (-not (Test-Path $Path)) { return $null }
    $root = (Resolve-Path $Path).Path
    @(Get-ChildItem -LiteralPath $root -Recurse -Depth $Depth -Force | ForEach-Object {
            [pscustomobject]@{
                path   = $_.FullName.Substring($root.Length).TrimStart("\")
                folder = $_.PSIsContainer
                bytes  = if ($_.PSIsContainer) { $null } else { $_.Length }
            }
        })
}

$os = if ($Quick) { $null } else { Get-CimInstance Win32_OperatingSystem }
$current = Get-ItemProperty "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion"
$system32 = Join-Path $env:WINDIR "System32"

$runtime = foreach ($dll in "vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll", "ucrtbase.dll", "d3d11.dll", "dcomp.dll") {
    $file = Join-Path $system32 $dll
    [pscustomobject]@{
        name    = $dll
        present = Test-Path $file
        version = if (Test-Path $file) { (Get-Item $file).VersionInfo.FileVersion } else { $null }
    }
}

$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
$pathEntries = @($userPath -split ";" | Where-Object { $_ })

function Get-Shortcut {
    param([string]$Name)
    $link = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\$Name.lnk"
    if (-not (Test-Path $link)) { return $null }
    $lnk = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
    [pscustomobject]@{
        target           = $lnk.TargetPath
        arguments        = $lnk.Arguments
        workingDirectory = $lnk.WorkingDirectory
        icon             = $lnk.IconLocation
    }
}
$shortcut = Get-Shortcut "CodeLore"
$shortcutOld = Get-Shortcut "CodeWiki"

$processes = @(Get-Process | Where-Object { $_.ProcessName -like "codelore*" -or $_.ProcessName -like "codewiki*" } | ForEach-Object {
        [pscustomobject]@{
            name       = $_.ProcessName
            id         = $_.Id
            session    = $_.SessionId
            path       = $_.Path
            title      = $_.MainWindowTitle
            hasWindow  = $_.MainWindowHandle -ne 0
            started    = $_.StartTime.ToString("o")
            cpuSeconds = [math]::Round($_.TotalProcessorTime.TotalSeconds, 2)
            memoryMb   = [math]::Round($_.WorkingSet64 / 1MB, 1)
        }
    })
$ids = @($processes | ForEach-Object { $_.id })
# A console host whose parent is a CodeLore or CodeWiki program means that program owns a console.
$consoles = @(Get-CimInstance Win32_Process -Filter "Name = 'conhost.exe' OR Name = 'OpenConsole.exe'" |
        Where-Object { $ids -contains $_.ParentProcessId } |
        ForEach-Object { [pscustomobject]@{ name = $_.Name; id = $_.ProcessId; parent = $_.ParentProcessId } })

$dataDir = Join-Path $env:LOCALAPPDATA "CodeLore"
$prefsDir = Join-Path $env:APPDATA "CodeLore"
$dataDirOld = Join-Path $env:LOCALAPPDATA "CodeWiki"
$prefsDirOld = Join-Path $env:APPDATA "CodeWiki"
$backend = $null
$backendFile = Join-Path $dataDir "backend.json"
# An old CodeWiki that has not been started as CodeLore yet keeps its backend.json in its own folder.
if (-not (Test-Path $backendFile) -and (Test-Path (Join-Path $dataDirOld "backend.json"))) { $backendFile = Join-Path $dataDirOld "backend.json" }
if (Test-Path $backendFile) {
    $json = Get-Content $backendFile -Raw | ConvertFrom-Json
    $backend = [ordered]@{
        url         = $json.url
        pid         = $json.pid
        pidAlive    = [bool](Get-Process -Id $json.pid)
        tokenLength = "$($json.token)".Length
    }
    try {
        $health = Invoke-WebRequest -UseBasicParsing -TimeoutSec 5 "$($json.url)/v1/health"
        $backend.health = [int]$health.StatusCode
        $backend.healthBody = $health.Content
    } catch {
        $backend.health = "$($_.Exception.Message)"
    }
    try {
        Invoke-WebRequest -UseBasicParsing -TimeoutSec 5 "$($json.url)/v1/repos" | Out-Null
        $backend.reposWithoutToken = 200
    } catch {
        $backend.reposWithoutToken = [int]$_.Exception.Response.StatusCode
    }
    try {
        $repos = Invoke-WebRequest -UseBasicParsing -TimeoutSec 5 "$($json.url)/v1/repos" -Headers @{ Authorization = "Bearer $($json.token)" }
        $backend.repos = $repos.Content
    } catch {
        $backend.repos = "$($_.Exception.Message)"
    }
}

# What the app keeps outside its folders: the value that starts it with
# Windows, the name and icon Windows shows its notifications under (written
# with the first Windows notification), the icon file, and whether it has
# told the user that it stays in the tray. The "Old" keys are the same under the names of
# CodeWiki 0.10.x (the Run value CodeWiki, the identity CodeWiki.App).
$identityKey = "HKCU:\Software\Classes\AppUserModelId\CodeLore.App"
$identity = Get-ItemProperty $identityKey
$identityKeyOld = "HKCU:\Software\Classes\AppUserModelId\CodeWiki.App"
$runKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
$registry = [ordered]@{
    autostart        = (Get-ItemProperty $runKey -Name "CodeLore").CodeLore
    autostartOld     = (Get-ItemProperty $runKey -Name "CodeWiki").CodeWiki
    appIdentity      = Test-Path $identityKey
    appIdentityOld   = Test-Path $identityKeyOld
    appIdentityName  = $identity.DisplayName
    appIdentityIcon  = $identity.IconUri
    notificationIcon = Test-Path (Join-Path $dataDir "notification-icon.png")
    trayHint         = Test-Path (Join-Path $prefsDir "tray_hint.txt")
}

$events = @()
if (-not $Quick) {
    $crashLogs = @{
        LogName      = "Application"
        ProviderName = "Application Error", "Application Hang", "Windows Error Reporting"
        StartTime    = (Get-Date).AddHours(-12)
    }
    $events = @(Get-WinEvent -FilterHashtable $crashLogs |
            Where-Object { $_.Message -match "codelore|codewiki" } |
            Select-Object -First 20 | ForEach-Object {
                [pscustomobject]@{
                    time     = $_.TimeCreated.ToString("o")
                    provider = $_.ProviderName
                    id       = $_.Id
                    level    = $_.LevelDisplayName
                    message  = if ($_.Message.Length -gt 900) { $_.Message.Substring(0, 900) } else { $_.Message }
                }
            })
}

if ($Quick) {
    [ordered]@{
        install   = [ordered]@{ target = $Target; exists = Test-Path $Target; files = Get-Tree $Target 1 }
        userPath  = [ordered]@{
            entries     = $pathEntries
            targetCount = @($pathEntries | Where-Object { $_ -eq $Target }).Count
            processSees = @($env:Path -split ";" | Where-Object { $_ -eq $Target }).Count
        }
        shortcut  = $shortcut
        shortcutOld = $shortcutOld
        processes = $processes
        consoles  = $consoles
        backend   = $backend
        registry  = $registry
        dataDir   = [ordered]@{ path = $dataDir; files = Get-Tree $dataDir 2 }
        prefsDir  = [ordered]@{ path = $prefsDir; files = Get-Tree $prefsDir 2 }
        dataDirOld  = [ordered]@{ path = $dataDirOld; files = Get-Tree $dataDirOld 2 }
        prefsDirOld = [ordered]@{ path = $prefsDirOld; files = Get-Tree $prefsDirOld 2 }
        events    = $events
    } | ConvertTo-Json -Depth 6
    return
}

[ordered]@{
    os          = [ordered]@{
        caption = $os.Caption
        version = $os.Version
        build   = "$($current.CurrentBuild).$($current.UBR)"
        display = $current.DisplayVersion
        edition = $current.EditionID
    }
    powershell  = [ordered]@{
        version = $PSVersionTable.PSVersion.ToString()
        pwsh    = (Get-Command pwsh).Source
        policy  = @(Get-ExecutionPolicy -List | ForEach-Object { [pscustomobject]@{ scope = "$($_.Scope)"; policy = "$($_.ExecutionPolicy)" } })
    }
    session     = [ordered]@{
        id          = (Get-Process -Id $PID).SessionId
        interactive = [Environment]::UserInteractive
        user        = "$env:USERDOMAIN\$env:USERNAME"
        elevated    = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    }
    runtime     = @($runtime)
    git         = (Get-Command git).Source
    adapters    = @(Get-CimInstance Win32_VideoController | ForEach-Object {
            [pscustomobject]@{ name = $_.Name; driver = $_.DriverVersion; vendor = $_.AdapterCompatibility; mode = $_.VideoModeDescription }
        })
    defender    = (Get-MpComputerStatus | Select-Object AntivirusEnabled, RealTimeProtectionEnabled)
    install     = [ordered]@{
        target = $Target
        exists = Test-Path $Target
        files  = Get-Tree $Target 1
    }
    userPath    = [ordered]@{
        entries      = $pathEntries
        targetCount  = @($pathEntries | Where-Object { $_ -eq $Target }).Count
        processSees  = @($env:Path -split ";" | Where-Object { $_ -eq $Target }).Count
    }
    shortcut    = $shortcut
    shortcutOld = $shortcutOld
    processes   = $processes
    consoles    = $consoles
    backend     = $backend
    registry    = $registry
    dataDir     = [ordered]@{ path = $dataDir; files = Get-Tree $dataDir 2 }
    prefsDir    = [ordered]@{ path = $prefsDir; files = Get-Tree $prefsDir 2 }
    dataDirOld  = [ordered]@{ path = $dataDirOld; files = Get-Tree $dataDirOld 2 }
    prefsDirOld = [ordered]@{ path = $prefsDirOld; files = Get-Tree $prefsDirOld 2 }
    events      = $events
} | ConvertTo-Json -Depth 6
