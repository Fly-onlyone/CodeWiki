# Runs inside the test guest, elevated, under Windows PowerShell 5.1. Turns
# Windows' own protection up as far as its settings go, then prints one JSON
# document that says what is in force and which step failed.
# scripts\vm\test-release.ps1 -Hardened copies it in and runs it before
# anything is installed.
#
# It only turns protection up. It adds no exclusion and allows no program:
# what Windows then stops is the finding.
#
# With -Audit it does one other thing instead: it sets the named attack
# surface reduction rules from "block" to "audit". The run uses that after it
# has recorded that those rules stop CodeLore's programs, so that the cases
# after it can still be judged. Defender goes on writing down what each such
# rule would have stopped.
param(
    # Rule GUIDs, as one text with commas between them.
    [string]$Audit,
    # The offline definitions package of Microsoft (mpam-fe.exe) that the run
    # copied into the guest. It is the last source of the definitions, used
    # when the other three did not bring any.
    [string]$Offline
)
$ErrorActionPreference = "Stop"
$failed = New-Object System.Collections.Generic.List[string]
$offlineResult = $null

function Invoke-Step {
    param([string]$Name, [scriptblock]$Body)
    try { & $Body } catch { $failed.Add("${Name}: $($_.Exception.Message)") }
}

# The highest value of the enumeration a Set-MpPreference parameter takes.
# Asked of the cmdlet, so that a new level in a later Windows is used too.
function Get-Strictest {
    param([string]$Parameter)
    $type = (Get-Command Set-MpPreference).Parameters[$Parameter].ParameterType
    [enum]::GetValues($type) | Sort-Object { [int]$_ } | Select-Object -Last 1
}

# Every attack surface reduction rule, by the GUID Microsoft gives it
# (learn.microsoft.com/defender-endpoint/attack-surface-reduction-rules-reference).
$rules = [ordered]@{
    "56a863a9-875e-4185-98a7-b882c64b5ce5" = "abuse of exploited vulnerable signed drivers"
    "9e6c4e1f-7d60-472f-ba1a-a39ef669e4b2" = "credential stealing from lsass"
    "e6db77e5-3df2-4cf1-b95a-636979351e5b" = "persistence through WMI event subscription"
    "7674ba52-37eb-4a4f-a9a1-f0f9a1619a2c" = "Adobe Reader creating child processes"
    "d4f940ab-401b-4efc-aadc-ad5f3c50688a" = "Office applications creating child processes"
    "be9ba2d9-53ea-4cdc-84e5-9b1eeee46550" = "executable content from email client and webmail"
    "01443614-cd74-433a-b99e-2ecdc07bfc25" = "executable files that do not meet a prevalence, age or trusted list criterion"
    "5beb7efe-fd9a-4556-801d-275e5ffc04cc" = "potentially obfuscated scripts"
    "d3e037e1-3eb8-44c8-a917-57927947596d" = "JavaScript or VBScript launching downloaded executable content"
    "3b576869-a4ec-4529-8536-b80a7769e899" = "Office applications creating executable content"
    "75668c1f-73b5-4cf0-bb93-3ecf5cb7cc84" = "Office applications injecting code into other processes"
    "26190899-1602-49e8-8b27-eb1d0a1ce869" = "Office communication application creating child processes"
    "d1e49aac-8f56-4280-b9ba-993a6d77406c" = "process creations from PSExec and WMI commands"
    "33ddedf1-c6e0-47cb-833e-de6133960387" = "rebooting the machine in Safe Mode"
    "b2b3f03d-6a65-4f7b-a9c7-1c7ef74a9ba4" = "untrusted and unsigned processes that run from USB"
    "c0033c00-d16d-4114-a5a0-dc9b3a7d2ceb" = "copied or impersonated system tools"
    "a8f5898e-1dc8-49a9-9878-85004b8a61e6" = "Webshell creation for servers"
    "92e97fa1-2edf-4476-bdd6-9dd0b4dddc7b" = "Win32 API calls from Office macros"
    "c1db55ab-c21a-4637-bb3f-a12568109d35" = "ransomware (advanced protection)"
}

if ($Audit) {
    Invoke-Step "Rules to audit" {
        $wanted = @($Audit -split "," | ForEach-Object { $_.Trim().ToLowerInvariant() } | Where-Object { $_ })
        $names = @{ 0 = "Disabled"; 1 = "Enabled"; 2 = "AuditMode"; 6 = "Warn" }
        $now = Get-MpPreference
        $ids = @($now.AttackSurfaceReductionRules_Ids)
        $actions = @($now.AttackSurfaceReductionRules_Actions)
        $unknown = @($wanted | Where-Object { $ids -notcontains $_ })
        if ($unknown) { throw "not among the rules that are set: $($unknown -join ', ')" }
        $new = for ($i = 0; $i -lt $ids.Count; $i++) {
            if ($wanted -contains "$($ids[$i])".ToLowerInvariant()) { "AuditMode" } else { $names[[int]$actions[$i]] }
        }
        Set-MpPreference -AttackSurfaceReductionRules_Ids $ids -AttackSurfaceReductionRules_Actions $new
    }
} else {
# Right after the desktop comes up Defender can still be starting, and in one
# run (2026-12-17) it was not running at all for the whole script ("Provider
# load failure", 0x800106ba). Give it up to two minutes, and when it is still
# down write down what the guest knows about why, so that the run's result
# says what was wrong and not only that every step failed.
$defenderAtStart = New-Object System.Collections.Generic.List[string]
function Test-DefenderUp {
    try {
        if ((Get-Service WinDefend -ErrorAction Stop).Status -ne "Running") { return $false }
        return [bool](Get-MpComputerStatus -ErrorAction Stop).AMServiceEnabled
    } catch { return $false }
}
$waitUntil = (Get-Date).AddSeconds(120)
while (-not (Test-DefenderUp) -and (Get-Date) -lt $waitUntil) { Start-Sleep -Seconds 5 }
if (-not (Test-DefenderUp)) {
    $defenderAtStart.Add("Defender not running at start")
    [Console]::Error.WriteLine("Defender not running at start")
    foreach ($name in "WinDefend", "WdNisSvc") {
        $service = Get-Service $name -ErrorAction SilentlyContinue
        $defenderAtStart.Add("service ${name}: $(if ($service) { "$($service.Status), start type $($service.StartType)" } else { 'not found' })")
    }
    try {
        $engine = Get-MpComputerStatus -ErrorAction Stop
        $defenderAtStart.Add("AMEngineVersion $($engine.AMEngineVersion), AMServiceVersion $($engine.AMServiceVersion)")
    } catch { $defenderAtStart.Add("Get-MpComputerStatus: $($_.Exception.Message)") }
    $logs = @(
        @{ LogName = "Microsoft-Windows-Windows Defender/Operational"; Id = 5008, 5000, 5001, 2001, 2003 },
        @{ LogName = "System"; Id = 7034, 7036; ProviderName = "Service Control Manager" }
    )
    foreach ($filter in $logs) {
        $events = @(Get-WinEvent -FilterHashtable $filter -MaxEvents 200 -ErrorAction SilentlyContinue)
        if ($filter.LogName -eq "System") { $events = @($events | Where-Object { $_.Message -match "WinDefend|Defender" }) }
        foreach ($entry in $events | Select-Object -First 6) {
            $defenderAtStart.Add("$($filter.LogName) $($entry.Id) $($entry.TimeCreated.ToString('s')): $((($entry.Message -split "`r?`n")[0]).Trim())")
        }
    }
}
# Protection is only as good as what it knows: fetch today's definitions.
Invoke-Step "Defender definitions" {
    # The usual source can answer "completed with errors" for a guest whose
    # definitions are weeks old (the checkpoint "Clean" on 2026-11-30, twice;
    # on 2026-12-17 its definitions were those of 11/26): then Microsoft
    # Update, then Microsoft's own download centre, and all of that up to three
    # times with a pause, since the network of a guest that has just started can
    # take a while. With the offline package at hand one round is enough.
    $problem = $null
    foreach ($round in 1..$(if ($Offline) { 1 } else { 3 })) {
        foreach ($source in $null, "MicrosoftUpdateServer", "MMPC") {
            try {
                if ($source) { Update-MpSignature -UpdateSource $source -ErrorAction Stop } else { Update-MpSignature -ErrorAction Stop }
                $problem = $null
                break
            } catch { $problem = $_ }
        }
        if (-not $problem) { break }
        if ($round -lt 3 -and -not $Offline) { Start-Sleep -Seconds 20 }
    }
    # Every source can say "completed with errors" and still have brought the
    # definitions (seen on 2026-11-30: all three said so, and the definitions
    # were those of the same day). What the step is for decides: definitions
    # no older than a day. The age is in whole days.
    $age = try { (Get-MpComputerStatus -ErrorAction Stop).AntivirusSignatureAge } catch { $null }
    # The fourth source: the offline package, which the run downloaded on the
    # host. It runs silently with no arguments; its exit code and the age after
    # it are written down.
    if ($problem -and ($null -eq $age -or $age -gt 1) -and $Offline -and (Test-Path $Offline)) {
        $package = Start-Process -FilePath $Offline -Wait -PassThru -WindowStyle Hidden
        $age = try { (Get-MpComputerStatus -ErrorAction Stop).AntivirusSignatureAge } catch { $null }
        $script:offlineResult = "mpam-fe.exe exit $($package.ExitCode), signature age after it: $(if ($null -eq $age) { 'unknown' } else { "$age days" })"
        if ($null -ne $age -and $age -le 1) { $problem = $null }
    }
    if ($problem -and ($null -eq $age -or $age -gt 1)) { throw $problem }
}
Invoke-Step "Defender scanning" {
    Set-MpPreference -DisableRealtimeMonitoring $false -DisableBehaviorMonitoring $false -DisableIOAVProtection $false `
        -DisableScriptScanning $false -DisableBlockAtFirstSeen $false -DisableArchiveScanning $false
}
Invoke-Step "Defender cloud protection" {
    Set-MpPreference -MAPSReporting (Get-Strictest "MAPSReporting") -SubmitSamplesConsent SendAllSamples `
        -CloudBlockLevel (Get-Strictest "CloudBlockLevel") -CloudExtendedTimeout 50
}
Invoke-Step "Unwanted applications" { Set-MpPreference -PUAProtection Enabled }
Invoke-Step "Network protection" { Set-MpPreference -EnableNetworkProtection Enabled }
Invoke-Step "Controlled folder access" { Set-MpPreference -EnableControlledFolderAccess Enabled }
Invoke-Step "Attack surface reduction" {
    $ids = @($rules.Keys)
    Set-MpPreference -AttackSurfaceReductionRules_Ids $ids -AttackSurfaceReductionRules_Actions @($ids | ForEach-Object { "Enabled" })
}
# User Account Control on "Always notify", on the secure desktop.
Invoke-Step "User Account Control" {
    $key = "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System"
    Set-ItemProperty $key -Name EnableLUA -Value 1 -Type DWord
    Set-ItemProperty $key -Name ConsentPromptBehaviorAdmin -Value 2 -Type DWord
    Set-ItemProperty $key -Name PromptOnSecureDesktop -Value 1 -Type DWord
}
# SmartScreen for programs: block what it does not know, with no "Run anyway"
# (the policy "Configure Windows Defender SmartScreen").
Invoke-Step "SmartScreen" {
    $key = "HKLM:\SOFTWARE\Policies\Microsoft\Windows\System"
    New-Item $key -Force | Out-Null
    Set-ItemProperty $key -Name EnableSmartScreen -Value 1 -Type DWord
    Set-ItemProperty $key -Name ShellSmartScreenLevel -Value "Block" -Type String
}
Invoke-Step "Firewall" { Set-NetFirewallProfile -All -Enabled True -DefaultInboundAction Block }
# 1 and 2 both mean "on" (2: without a UEFI lock); Windows 11 ships with 2.
# Turned on here it is in force after the next restart of Windows.
Invoke-Step "LSA protection" {
    $key = "HKLM:\SYSTEM\CurrentControlSet\Control\Lsa"
    if ((Get-ItemProperty $key).RunAsPPL -notin 1, 2) { Set-ItemProperty $key -Name RunAsPPL -Value 2 -Type DWord }
}
}

$ErrorActionPreference = "SilentlyContinue"
$status = Get-MpComputerStatus
$preference = Get-MpPreference
$actions = @($preference.AttackSurfaceReductionRules_Actions)
$uac = Get-ItemProperty "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System"
$smartScreen = Get-ItemProperty "HKLM:\SOFTWARE\Policies\Microsoft\Windows\System"
$running = [bool]($status -and $status.AMServiceEnabled -and "$($status.AMRunningMode)" -notmatch "Not running")
[pscustomobject]@{
    failed                 = @($failed)
    defenderRunning        = $running
    # What the guest knew when Defender was not running at the start; empty when it was.
    defenderAtStart        = @($defenderAtStart)
    offlineDefinitions     = $offlineResult
    providerFailure        = [bool](@($failed) -match "Provider load failure|0x800106ba|800106ba")
    defenderMode           = $status.AMRunningMode
    realTimeProtection     = $status.RealTimeProtectionEnabled
    behaviorMonitor        = $status.BehaviorMonitorEnabled
    tamperProtection       = $status.IsTamperProtected
    signatures             = "$($status.AntivirusSignatureVersion) of $($status.AntivirusSignatureLastUpdated)"
    cloudReporting         = [int]$preference.MAPSReporting
    sampleSubmission       = [int]$preference.SubmitSamplesConsent
    cloudBlockLevel        = [int]$preference.CloudBlockLevel
    cloudTimeout           = [int]$preference.CloudExtendedTimeout
    unwantedApplications   = [int]$preference.PUAProtection
    networkProtection      = [int]$preference.EnableNetworkProtection
    controlledFolderAccess = [int]$preference.EnableControlledFolderAccess
    reductionRules         = @($preference.AttackSurfaceReductionRules_Ids).Count
    reductionRulesBlocking = @($actions | Where-Object { [int]$_ -eq 1 }).Count
    reductionRulesAuditing = @(for ($i = 0; $i -lt $actions.Count; $i++) { if ([int]$actions[$i] -eq 2) { "$(@($preference.AttackSurfaceReductionRules_Ids)[$i])" } })
    exclusions             = @(@($preference.ExclusionPath) + @($preference.ExclusionProcess) | Where-Object { $_ })
    uacPrompt              = $uac.ConsentPromptBehaviorAdmin
    uacSecureDesktop       = $uac.PromptOnSecureDesktop
    smartScreen            = "$($smartScreen.EnableSmartScreen) $($smartScreen.ShellSmartScreenLevel)"
    firewall               = @(Get-NetFirewallProfile | ForEach-Object { "$($_.Name)=$($_.Enabled)/$($_.DefaultInboundAction)" })
    lsaProtection          = (Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Control\Lsa").RunAsPPL
    # Without the process scope: that one is how this script was started.
    executionPolicy        = @(Get-ExecutionPolicy -List | Where-Object { $_.Scope -ne "Process" } | ForEach-Object { "$($_.Scope)=$($_.ExecutionPolicy)" })
} | ConvertTo-Json -Depth 4
