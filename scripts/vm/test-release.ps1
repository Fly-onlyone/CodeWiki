# Install the packaged release into a clean Windows guest, use it the way a
# user would, uninstall it, and keep the evidence. Run after
# scripts\package.ps1 and (once) scripts\vm\provision.ps1:
#   pwsh scripts\vm\test-release.ps1
#
# Every run starts from the VM's "clean" checkpoint. Results go to
# report\vm-test-<date>\: screenshots\, recording\session.mp4 and
# logs\results.json. The script decides only what a program can decide (exit
# codes, files, processes); whether a page was drawn correctly is for whoever
# reads the screenshots.
#
# CodeLore and the old CodeWiki. The package under test (-Zip) is
# CodeLore-<version>-windows-x64.zip: it installs to %LOCALAPPDATA%\Programs\CodeLore
# with the programs codelore, codelore-mcp and codelore-app, the shims codewiki,
# codewiki-mcp and codewiki-app that forward to them, the Start menu entry
# CodeLore.lnk, the Run value and the notification identity CodeLore(.App), and
# its data in the folders CodeLore under %LOCALAPPDATA% and %APPDATA%. Every case
# finds, starts and stops the app by those names. What a case does with an older
# CodeWiki (0.10.x, -OldZip and -OldSetup: cases U2, U3, RB1, RB2, RB4) names it by
# its old names: Programs\CodeWiki, codewiki*.exe, CodeWiki.lnk, the Run value
# CodeWiki, CodeWiki.App and the CodeWiki data folders. After an update over that
# install the app stays in Programs\CodeWiki ($guestOldTarget, which those cases put
# in $guestTarget for their length) and runs as CodeLore, with its entries moved.
# The rename cases are RB1 to RB5 (old install updated by its own updater, by the
# new setup, a fresh install, an old wiki, CODEWIKI_LOG) and BK1 to BK3 (a backend
# that hangs, one that hangs for good, Quit); each says what it expects.
# CodeLore over CodeLore: U4 installs the previous release under the new names
# (-PreviousZip, CodeLore-<version>-windows-x64.zip) and has its own updater bring
# it to the package under test. MW1 (32 note writers at once, GitHub issue 36;
# guest\writer-load.ps1) and WK2 (a git worktree inside the repository is no
# second copy) are the cases for what 0.11.0 shipped wrong.
# Besides -Zip the run looks for CodeWiki-<version>-windows-x64.zip beside it, the
# byte-identical copy that the old in-app updater asks for (package.ps1 writes
# it); the stand-in update server of U2 and RB1 serves that copy.
#
# -PreviousPackage is the other way round: -Zip is the previous release, and the run
# makes only the few cases that must FAIL on it and pass on the candidate. A
# CodeWiki 0.10.x package (CodeWiki-0.10.0-windows-x64.zip) is driven by its old names
# from the start (Use-OldNames): SC4, BK1 and BK2. A CodeLore package
# (CodeLore-0.11.0-windows-x64.zip) is driven by CodeLore's names: MW1 and WK2.
# See the parameter.
param(
    [string]$VmName = "Software Tester",
    # Package to test. Default: the newest CodeLore-*-windows-x64.zip in dist\
    # (never the CodeWiki-named copy of it).
    [string]$Zip,
    # Folder for the evidence. Default: report\vm-test-<yyyy-MM-dd>.
    [string]$Report,
    [string]$User = "tester",
    [string]$Password = "codewiki",
    [string]$Snapshot = "clean",
    # Give the guest a share of the host's graphics card. Needs the checkpoint
    # "clean-gpu" from provision-gpu.ps1, which is then the default.
    [switch]$Gpu,
    # With -Gpu, when the checkpoint holds an older graphics driver than the
    # host now has: copy the host's driver into the guest for this run (about
    # 2 GB) instead of stopping. The checkpoint itself is left as it is;
    # provision-gpu.ps1 -Force is what retakes it.
    [switch]$RefreshGpuDriver,
    # Leave the VM running at the end, for a look by hand.
    [switch]$KeepRunning,
    # A package of an older version (CodeWiki-0.10.0-windows-x64.zip, which installs
    # under the old names). With it, case U2 installs that version and has it
    # update itself to the package under test, which a stand-in for GitHub serves
    # inside the guest (guest\update-server.ps1) under the name the old updater
    # asks for, CodeWiki-<version>-windows-x64.zip; U3 and RB1 build on it.
    [string]$OldZip,
    # The package of the previous release under the new names
    # (CodeLore-0.11.0-windows-x64.zip). With it, case U4 installs that version as
    # README says and has its own updater bring it to the package under test, which
    # the same stand-in serves under CodeLore-<version>-windows-x64.zip (and, as a
    # published release does, under the CodeWiki name beside it). The package under
    # test must be a later version. Without it U4 is skipped with a note.
    [string]$PreviousZip,
    # The setup program of the older version (CodeWiki-<previous>-windows-x64-setup.exe)
    # that case RB2 installs before it runs the new setup over it. Default: the one
    # beside -OldZip, named for the same version, else the newest
    # CodeWiki-*-windows-x64-setup.exe in dist\old. Without one RB2 is skipped
    # with a note.
    [string]$OldSetup,
    # The setup program (CodeLore-<version>-windows-x64-setup.exe) to test in
    # cases IS1 to IS8 and RB2. Default: the one beside the package, named for the
    # same version, else the newest in that folder. Without one, those cases
    # do not run; a release run always gives it.
    [string]$Setup,
    # With -OldZip or -PreviousZip: let the older version (U2, U4) ask the real
    # GitHub instead of the stand-in. For the run after a release, with the
    # published package as -Zip.
    [switch]$RealRelease,
    # The package under test (-Zip, required) is the PREVIOUS release, not the candidate:
    # for checking that the cases written for its bugs fail on it. Its file name says which
    # kind it is. CodeWiki-<version>-windows-x64.zip has the old names (codewiki*.exe,
    # Programs\CodeWiki, the CodeWiki data folders), which every helper then uses; SC4, BK1
    # and BK2 are EXPECTED to fail, and BK1 and BK2 record the evidence of the bug (a second
    # backend started, two alive at once, the first not stopped) as a line of their own.
    # CodeLore-<version>-windows-x64.zip is the previous release under the new names; MW1
    # and WK2 are EXPECTED to fail. Needs an -Only list of cases from $PreviousCases (the
    # install cases and those of its kind); no bridge zip, -OldZip or -PreviousZip is used,
    # and the error reports of the guest stay off. Run:
    #   -PreviousPackage -Zip dist\old\CodeWiki-0.10.0-windows-x64.zip -Only C1,C5,E1,SC4,BK1,BK2
    #   -PreviousPackage -Zip dist\old\CodeLore-0.11.0-windows-x64.zip -Only C1,C5,MW1,WK2
    # (the cases they need are added).
    [switch]$PreviousPackage,
    # A published release's tag (v0.1.0). With it, case R1 downloads that
    # release's package inside the guest and checks it against its .sha256
    # file and against -Zip, which must be the same package.
    [string]$ReleaseTag,
    # Memory for the guest in this run, in megabytes. Default: what the
    # checkpoint holds. Lower it on a host that has little free; a restored
    # checkpoint brings its own figure back, so it is set after each restore.
    [int]$MemoryMb,
    # Turn Windows' own protection in the guest up as far as its settings go
    # (guest\harden.ps1) before anything is installed, and make the whole run
    # under it. Case S1 records what is in force, case S2 what it stopped.
    [switch]$Hardened,
    # With -Hardened: exempt CodeLore's own files from the attack surface
    # reduction rules, as an administrator does for an app those rules do not
    # know yet (a new, unsigned release: its prevalence and age are nil): the
    # programs and the shims in Programs\CodeLore, and in Programs\CodeWiki where
    # the cases over an older install put them, and the setup programs of both
    # names. The antivirus still scans them; every other rule stays as harden.ps1
    # set it. Case SX records the exceptions. Once called -ExceptCodeWiki.
    [Alias('ExceptCodeWiki')]
    [switch]$ExceptCodeLore,
    # Also test the Claude Code plugin (cases CC0 to CC8): install Git for
    # Windows and Claude Code in the guest as their docs say, sign Claude Code
    # in with the access token of the host's own Claude login, install the
    # plugin as README says and have Claude call one of its tools. It makes
    # two short requests on the account's cheapest model. The token is taken
    # from the guest again before the run ends; see Copy-ClaudeLogin for what
    # is and is not handed over.
    [switch]$Plugin,
    # With -Plugin, on a host whose own Claude Code signs in through a gateway
    # and so keeps no Claude login in .credentials.json: the saved Claude login
    # of CLIProxyAPI to take the access token from (claude-*.json in its auth
    # folder). Only access_token and expired are read from it.
    [string]$ClaudeLoginFile,
    # Run only these cases (their IDs), after the usual setup of the guest.
    # For one case that can stand alone, such as U2; most cases build on the
    # ones before them.
    [string[]]$Only,
    # Leave these cases out (their IDs; wildcards allowed, as "OL*"): for the
    # main pass of a release, whose real embedding servers run alone.
    [string[]]$Skip,
    # Multiplies every wait; raise it on a slow host.
    [double]$Pace = 1.0,
    # The report folder of an earlier run: logs\timing.md then compares this
    # run's total, setup and cases with it.
    [string]$Previous,
    # Run every guest script the old way, as a scheduled task of its own, and
    # not through the helper in the guest (guest\agent.ps1). For telling a
    # fault of the helper from a fault of the app, and as the baseline when
    # timing the helper.
    [switch]$NoGuestAgent,
    # The pass on a guest without a graphics card (checkpoint "Clean"): sets
    # -Only to the cases that draw or move, the cases for the window's newer
    # parts, and the setup they stand on (the list is $NoGpuCases below;
    # -Only given too adds to it). A case outside the list is not run.
    [switch]$NoGpuSubset,
    # Also photograph the app for the user guide (cases GS1 to GS14, GS11 to GS13 among them, off by
    # default so that an ordinary pass is no longer): window client area
    # 1536x820, cropped to the window, as PNG under screenshots\guide\. The
    # cases need what the ones they stand on make; run them with
    # -Only "<those>,GS*". Pictures that are taken inside another case
    # (RV1, RC1, RC2, TT1, DV1, AV1, RV2) are taken only when this is set.
    [switch]$GuideShots,
    # Case SC1: how many source files its TypeScript repository has (a quarter as many test files
    # and one barrel are added), and the seconds `codelore update` may take on it. A budget of 0
    # only records the time; set it from the time measured on the fixed build.
    [int]$ScanFiles = 2000,
    [int]$ScanBudgetSeconds = 0,
    # Case SC4: the same repository at this size, and the megabytes `codelore update` may take on
    # it (0.10.0 took 1.6 GB at 8,000 files, the fixed build 114 MB). A budget of 0 only records.
    [int]$ScanMemoryFiles = 8000,
    [int]$ScanMemoryBudgetMb = 600
)
$ErrorActionPreference = "Stop"
# The pass without a graphics card runs these. Each id has been run outside
# the full order with the setup below it: A1 (host check), S1/SX/S3 (only with
# -Hardened), C1 and C5 (unpack, install), D2 (the wiki of cl-core), E1, P1
# and E3 (start from the Start menu, idle load, a repository opened); NG0
# ends that app; then the title bar's buttons and unsaved edits (W0 to W7),
# F2 (start and leave alone), the look (BG1, HV1, TB1, CH1, PL1, WT1, LK1, TT1,
# PN1, Z1), editing (G3), the 0.6.0 window cases (HS1 to HS3, OU1), the
# 0.7.0 buttons of Home's rows (HM3, HM4), what 0.8.0 draws anew (BG2, TH1)
# and ER1, so that this pass too has its two events in Sentry. 0.9.0 added what the window
# draws or moves anew: the coverage page (CV1, CV2), the proposal review (PV1 to PV3), the
# agents' switches (SW1), the motion of the page, the panes, the rows, the glide and the toast
# (MT1 to MT5), the find card (FB1) and the sidebar's filter (SF1), each with the setup of the
# ids above it. The cases of 0.9.0 that
# draw nothing (NV1, PV4 to PV6, MC1, EH1 to EH7, DT1), the tray menu (TR8) and the diagram
# dialog's motion (MT6, inside DV1) are for the full pass.
# 0.9.1 adds what it draws: the settings rows (SS1), the notes about tests and CI (TN1, CN1), the diagram
# after a zoom or a theme change (PF1), the search by title (PF2), To explain, the Tests page and a code
# block (PF3), the keys (KY1) and the find card in a narrow pane (FC1). VM1, SK1 and SC1 draw nothing.
# 0.10.0 adds the app's efficiency mode, which changes its motion (EF1 to EF3: the app idles when it is
# minimized, in the tray or without the focus, and its animations stand still); SC2, SY1 and SY2 (a
# file deleted during a sync, a sync that someone else starts) draw no differently and are for the full pass.
# 0.11.0 adds the banner of a busy backend (BK1, whose picture is the one thing in it that draws); the rename
# cases RB1 to RB5 and BK2, BK3 draw nothing new and are for the full pass. The cases of the 0.11.0 bug hunt:
# HS4 (the palette opens after a click on a recent project) is in the list; BK4, BK5, SG2 and RB4's path check
# need the held backend or the old package and draw nothing that differs without a card, and WS1 restarts the
# guest twice to change its display scaling: all for the full pass. U4 (CodeLore updates itself), MW1 (many
# note writers at once) and WK2 (command line only) draw nothing new and are for the full pass.
$NoGpuCases = @(
    "A1", "S1", "SX", "C1", "C5", "S3", "D2", "E1", "P1", "E3", "NG0",
    "W0", "W1", "W2", "W3", "W4", "W5", "W6", "W7",
    "F2-reduced", "F2-system", "BG1", "BG2", "HV1", "TB1", "CH1", "PL1", "WT1", "LK1", "TT1", "PN1", "Z1", "G3", "TH1",
    "HM3", "HM4", "HS1", "HS2", "HS3", "HS4", "OU1", "ER1",
    "CV1", "CV2", "PV1", "PV2", "PV3", "SW1", "MT1", "MT2", "MT3", "MT4", "MT5", "FB1", "SF1",
    "SS1", "TN1", "CN1", "PF1", "PF2", "PF3", "KY1", "FC1",
    "EF1", "EF2", "EF3",
    "BK1"
)
# What a case builds on, for an -Only list: the cases that make the state it needs come with it (an
# installed package, the wiki of cl-core, an app that has opened cl-core), as the smoke set keeps them.
# RB1 to RB4 install what they need themselves and need none.
$CaseNeeds = @{
    "RB5" = @("C1", "C5", "D2")
    "MW1" = @("C1", "C5")
    "WK2" = @("C1", "C5")
    "BK1" = @("C1", "C5", "D2", "E1", "E3")
    "BK2" = @("C1", "C5", "D2", "E1", "E3")
    "BK3" = @("C1", "C5", "D2", "E1", "E3")
    "BK4" = @("C1", "C5", "D2", "E1", "E3")
    "BK5" = @("C1", "C5", "D2", "E1", "E3")
    "PL1" = @("C1", "C5", "D2", "E1", "E3")
    "SG2" = @("C1", "C5", "D2", "E1", "E3")
    "HS4" = @("C1", "C5", "D2", "E1", "E3")
    "WS1" = @("C1", "C5", "D2")
    # W0 opens the window and records the size that W2 and W4 compare with (0.11.0: W2 and W4 failed
    # in a list without it); W2 restores what W1 minimized, W4 unmaximizes what W3 maximized.
    "W1" = @("C1", "C5", "D2", "E1", "E3", "W0")
    "W2" = @("C1", "C5", "D2", "E1", "E3", "W0", "W1")
    "W3" = @("C1", "C5", "D2", "E1", "E3", "W0")
    "W4" = @("C1", "C5", "D2", "E1", "E3", "W0", "W3")
    "W5" = @("C1", "C5", "D2", "E1", "E3", "W0")
    "W6" = @("C1", "C5", "D2", "E1", "E3", "W0")
}
# "pwsh -File ... -Only A1,C1" hands the list over as one text.
if ($Only) { $Only = @($Only | ForEach-Object { $_ -split "," } | ForEach-Object { $_.Trim() } | Where-Object { $_ }) }
# -PreviousPackage: the cases that can run against the previous release's package, and what each
# needs besides $CaseNeeds. Which cases depends on the package's kind, which its name says: a
# CodeWiki- package (the old names; every other case names CodeLore's programs, folders or pages),
# or a CodeLore- package (the previous release under the new names).
$previousOldNames = [bool]$PreviousPackage -and -not ($Zip -and (Split-Path -Leaf $Zip) -match '^CodeLore-')
$previousExpected = if ($previousOldNames) { "SC4, BK1 and BK2" } else { "MW1 and WK2" }
$PreviousCases = @("C1", "C5", "D2", "E1", "E3") + $(if ($previousOldNames) { "SC4", "BK1", "BK2" } else { "MW1", "WK2" })
$PreviousNeeds = @{
    "D2"  = @("C1", "C5")
    "E1"  = @("C1", "C5")
    "E3"  = @("C1", "C5", "E1")
    "SC4" = @("C1", "C5")
    "MW1" = @("C1", "C5")
    "WK2" = @("C1", "C5")
}
if ($PreviousPackage) {
    if (-not $Zip) { throw "-PreviousPackage needs -Zip: the previous release's package, e.g. dist\old\CodeLore-0.11.0-windows-x64.zip or dist\old\CodeWiki-0.10.0-windows-x64.zip (the default is the newest CodeLore package, which is the candidate)" }
    if (-not $Only) { throw "-PreviousPackage needs an -Only list: it runs only the cases written for the previous release's bugs and the install cases they need ($($PreviousCases -join ', ')), e.g. -Only C1,C5,$($previousExpected -replace ' and ', ',' -replace ', ', ',')" }
    $notWith = @(
        @{ Name = "-NoGpuSubset"; Set = [bool]$NoGpuSubset }, @{ Name = "-Hardened"; Set = [bool]$Hardened }, @{ Name = "-Plugin"; Set = [bool]$Plugin },
        @{ Name = "-GuideShots"; Set = [bool]$GuideShots }, @{ Name = "-OldZip"; Set = [bool]$OldZip }, @{ Name = "-OldSetup"; Set = [bool]$OldSetup }, @{ Name = "-PreviousZip"; Set = [bool]$PreviousZip },
        @{ Name = "-Setup"; Set = [bool]$Setup }, @{ Name = "-RealRelease"; Set = [bool]$RealRelease }, @{ Name = "-ReleaseTag"; Set = [bool]$ReleaseTag }
    ) | Where-Object { $_.Set } | ForEach-Object { $_.Name }
    if ($notWith) { throw "-PreviousPackage cannot be combined with $($notWith -join ', '): the run installs the previous package and runs only $($PreviousCases -join ', ')" }
    $outside = @($Only | Where-Object { $PreviousCases -notcontains $_ })
    if ($outside) { throw "-PreviousPackage with a $(if ($previousOldNames) { 'CodeWiki-' } else { 'CodeLore-' }) package runs only these cases: $($PreviousCases -join ', ') (the install cases, and $previousExpected, which are written for that release's bugs); not $($outside -join ', ')" }
}
if ($NoGpuSubset) { $Only = @(@($NoGpuCases) + @($Only) | Where-Object { $_ } | Select-Object -Unique) }
# A new case brings the cases it needs, whichever way the list was made.
if ($Only) {
    $withNeeds = @($Only)
    foreach ($id in $Only) {
        if ($CaseNeeds.ContainsKey($id)) { $withNeeds += $CaseNeeds[$id] }
        if ($PreviousPackage -and $PreviousNeeds.ContainsKey($id)) { $withNeeds += $PreviousNeeds[$id] }
    }
    $Only = @($withNeeds | Select-Object -Unique)
}
# ER9 judges the Error lines of whatever ran, so it belongs to every selection. Not with the previous
# package: its guest reports nothing (Sync-GuestErrorReporting), and PP0 says what the package is.
if ($Only) { $Only = @(@($Only) + $(if ($PreviousPackage) { "PP0" } else { "ER9" }) | Select-Object -Unique) }
# -Hardened means S1 hardens the guest, and -ExceptCodeLore that SX exempts CodeLore's files from the
# attack surface reduction rules: a selection without SX had every CodeLore program refused (a new,
# unsigned build has no prevalence) and judged nothing after S3 (2026-12-20).
if ($Only -and $Hardened -and -not $PreviousPackage) { $Only = @(@($Only) + "S1" + $(if ($ExceptCodeLore) { "SX" }) | Select-Object -Unique) }
if ($Skip) { $Skip = @($Skip | ForEach-Object { $_ -split "," } | ForEach-Object { $_.Trim() } | Where-Object { $_ }) }
. (Join-Path $PSScriptRoot "Vm.ps1")
Initialize-Vm -Name $VmName -User $User -Password $Password -NoAgent:$NoGuestAgent
$script:Vm.Gpu = [bool]$Gpu
# The host must not fall asleep under a run nobody is watching.
Start-KeepAwake

$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
if (-not $Zip) {
    $newest = Get-ChildItem (Join-Path $root "dist") -Filter "CodeLore-*-windows-x64.zip" -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if (-not $newest) { throw "no package in dist\; run scripts\package.ps1 first" }
    $Zip = $newest.FullName
}
$Zip = (Resolve-Path $Zip).Path
if ($OldZip) { $OldZip = (Resolve-Path $OldZip).Path }
if ($PreviousZip) {
    $PreviousZip = (Resolve-Path $PreviousZip).Path
    if ((Split-Path -Leaf $PreviousZip) -notmatch '^CodeLore-(\d+\.\d+\.\d+).*-windows-x64\.zip$') { throw "-PreviousZip is the previous release under the new names, CodeLore-<version>-windows-x64.zip, not $(Split-Path -Leaf $PreviousZip) (an older CodeWiki package is -OldZip)" }
    $previousVersion = [version]$Matches[1]
    # An updater offers only a later version: found out here, not after the run has come to U4.
    if ((Split-Path -Leaf $Zip) -match '^CodeLore-(\d+\.\d+\.\d+).*-windows-x64\.zip$' -and [version]$Matches[1] -le $previousVersion) { throw "-PreviousZip ($(Split-Path -Leaf $PreviousZip)) is not older than the package under test ($(Split-Path -Leaf $Zip)): its updater would offer nothing and U4 could not run" }
}
# The setup program of the older version: beside -OldZip, named for it, else the newest in dist\old.
if ($OldSetup) {
    $OldSetup = (Resolve-Path $OldSetup).Path
} elseif (-not $PreviousPackage) {
    $oldFolder = if ($OldZip) { Split-Path -Parent $OldZip } else { Join-Path $root "dist\old" }
    $oldSameVersion = if ($OldZip) { Join-Path $oldFolder (((Split-Path -Leaf $OldZip) -replace '\.zip$', '') + "-setup.exe") } else { $null }
    if ($oldSameVersion -and (Test-Path -LiteralPath $oldSameVersion)) {
        $OldSetup = $oldSameVersion
    } elseif (Test-Path -LiteralPath $oldFolder) {
        $newestOldSetup = Get-ChildItem $oldFolder -Filter "CodeWiki-*-windows-x64-setup.exe" -ErrorAction SilentlyContinue |
            Sort-Object LastWriteTime -Descending | Select-Object -First 1
        if ($newestOldSetup) { $OldSetup = $newestOldSetup.FullName }
    }
}
if ($Setup) {
    $Setup = (Resolve-Path $Setup).Path
} elseif (-not $PreviousPackage) {
    $beside = Split-Path -Parent $Zip
    $sameVersion = Join-Path $beside (((Split-Path -Leaf $Zip) -replace '\.zip$', '') + "-setup.exe")
    if (Test-Path -LiteralPath $sameVersion) {
        $Setup = $sameVersion
    } else {
        $newestSetup = Get-ChildItem $beside -Filter "CodeLore-*-windows-x64-setup.exe" -ErrorAction SilentlyContinue |
            Sort-Object LastWriteTime -Descending | Select-Object -First 1
        if ($newestSetup) { $Setup = $newestSetup.FullName }
    }
}
# The version a package's name carries.
function Get-ZipVersion {
    param([string]$Path)
    # CodeLore-<v>-windows-x64.zip, or the CodeWiki-named copy and the old packages.
    if ((Split-Path -Leaf $Path) -match '^Code(?:Lore|Wiki)-(.+)-windows-x64\.zip$') { $Matches[1] } else { throw "cannot read a version from $Path" }
}
# The CodeWiki-named copy of the package under test, the file the old in-app updater of CodeWiki
# 0.10.x asks for (package.ps1 writes it beside the CodeLore zip, with the same bytes); null when
# there is none. The stand-in update server of U2 and RB1 serves it.
function Get-BridgeZip {
    $bridge = Join-Path (Split-Path -Parent $Zip) ("CodeWiki-" + (Get-ZipVersion $Zip) + "-windows-x64.zip")
    if (Test-Path -LiteralPath $bridge) { (Resolve-Path $bridge).Path } else { $null }
}
# The stand-in for GitHub inside the guest (guest\update-server.ps1), for the old in-app updater: it
# serves the CodeWiki-named copy of the package under test, which is the file name that updater asks for,
# on port 8765, and the old app is pointed at it with CODEWIKI_UPDATE_URL (the only name it reads).
# Returns the folder it serves from; its requests.log says what was asked.
function Start-UpdateStandIn {
    # -OfferVersion serves the package under a later version's name, so that the
    # package under test is offered an update (the guide's update-notice.png);
    # nothing installs it. -NewName is for CodeLore's own updater (U4): the
    # release then holds the CodeLore-named package too, and the app is pointed
    # here with CODELORE_UPDATE_URL.
    param([string]$OfferVersion, [switch]$NewName)
    $serve = "$($script:Vm.GuestDir)\update"
    $bridge = Get-BridgeZip
    if (-not $bridge -and -not $NewName) { throw "no CodeWiki-$(Get-ZipVersion $Zip)-windows-x64.zip beside ${Zip}: the old updater asks for that name; package.ps1 writes it" }
    $variable = if ($NewName) { "CODELORE_UPDATE_URL" } else { "CODEWIKI_UPDATE_URL" }
    New-GuestDirectory $serve
    Invoke-GuestScript -Script "Remove-Item '$serve\*' -Force -ErrorAction SilentlyContinue" | Out-Null
    if ($bridge) { Copy-ToGuest -Path $bridge -GuestDirectory $serve }
    if ($NewName) { Copy-ToGuest -Path $Zip -GuestDirectory $serve }
    if ($OfferVersion) {
        Invoke-GuestScript -Script "Rename-Item '$serve\$(Split-Path -Leaf $bridge)' 'CodeWiki-$OfferVersion-windows-x64.zip'" | Out-Null
    }
    Copy-ToGuest -Path (Join-Path $PSScriptRoot "guest\update-server.ps1") -GuestDirectory $script:Vm.GuestDir
    Invoke-GuestScript -Script @"
foreach (`$zip in Get-ChildItem '$serve' -Filter '*-windows-x64.zip') {
    `$hash = (Get-FileHash -Algorithm SHA256 `$zip.FullName).Hash.ToLowerInvariant()
    [System.IO.File]::WriteAllText(`$zip.FullName + '.sha256', `$hash + '  ' + `$zip.Name + [char]10)
}
[Environment]::SetEnvironmentVariable('$variable', 'http://localhost:8765', 'User')
"@ | Out-Null
    Start-GuestExe -Exe "C:\Windows\System32\conhost.exe" -Arguments "--headless", $powershell, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "$($script:Vm.GuestDir)\update-server.ps1", "-Folder", $serve
    [void](Wait-GuestPort -Port 8765 -TimeoutSec 6 -What "the stand-in update server listens")
    $serve
}

# End the stand-in and take the variables away.
function Stop-UpdateStandIn {
    Invoke-GuestScript -Script "[Environment]::SetEnvironmentVariable('CODEWIKI_UPDATE_URL', `$null, 'User'); [Environment]::SetEnvironmentVariable('CODELORE_UPDATE_URL', `$null, 'User'); try { Invoke-WebRequest -UseBasicParsing 'http://localhost:8765/stop' | Out-Null } catch { }" | Out-Null
}
# Whether the package's programs carry a Sentry DSN (a build made with
# CODELORE_SENTRY_DSN set): only such a package sends error reports. Read
# from codelore.exe in the zip. The DSN itself is never printed.
function Test-ZipCarriesDsn {
    # -Program: codelore.exe, or codewiki.exe in the previous release's package, which has no other.
    param([string]$Path, [string]$Program = "codelore.exe")
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [System.IO.Compression.ZipFile]::OpenRead($Path)
    try {
        $entry = $archive.Entries | Where-Object { $_.Name -eq $Program } | Select-Object -First 1
        if (-not $entry) { return $false }
        $memory = [System.IO.MemoryStream]::new()
        $stream = $entry.Open()
        try { $stream.CopyTo($memory) } finally { $stream.Dispose() }
        $text = [System.Text.Encoding]::Latin1.GetString($memory.ToArray())
        [regex]::IsMatch($text, 'https://[0-9a-f]{32}@[A-Za-z0-9.\-]+/\d+')
    } finally {
        $archive.Dispose()
    }
}
# -PreviousPackage: -Zip must hold the programs of the kind its name says, or the install and the cases
# would look for programs and folders that it does not have.
if ($PreviousPackage) {
    if ((Split-Path -Leaf $Zip) -notmatch '^Code(Wiki|Lore)-.+-windows-x64\.zip$') { throw "-PreviousPackage: -Zip must be the previous release's CodeLore-<version>-windows-x64.zip or CodeWiki-<version>-windows-x64.zip, not $(Split-Path -Leaf $Zip)" }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $previousArchive = [System.IO.Compression.ZipFile]::OpenRead($Zip)
    try { $previousEntries = @($previousArchive.Entries | ForEach-Object { $_.FullName -replace "\\", "/" }) } finally { $previousArchive.Dispose() }
    $previousStem = if ($previousOldNames) { "codewiki" } else { "codelore" }
    $previousMissing = @("$previousStem.exe", "$previousStem-mcp.exe", "$previousStem-app.exe", "install.cmd" | Where-Object { $previousEntries -notcontains $_ })
    if ($previousMissing -or ($previousOldNames -and $previousEntries -contains "codelore.exe")) { throw "-PreviousPackage: $(Split-Path -Leaf $Zip) is not a package of the names its file name says (missing: $(if ($previousMissing) { $previousMissing -join ', ' } else { 'none' }); has codelore.exe: $($previousEntries -contains 'codelore.exe'))" }
    "-PreviousPackage: $(Split-Path -Leaf $Zip) is the PREVIOUS release, driven by $(if ($previousOldNames) { 'its old names' } else { "CodeLore's names" }); running $($Only -join ', '). $previousExpected are EXPECTED to fail on it"
}
if (-not $Report) { $Report = Join-Path $root ("report\vm-test-" + (Get-Date -Format "yyyy-MM-dd")) }
$shots = Join-Path $Report "screenshots"
if ($NoGpuSubset) { "-NoGpuSubset: running $($Only -join ', ')" }
$logs = Join-Path $Report "logs"
New-Item -ItemType Directory -Force $shots, $logs, (Join-Path $Report "recording") | Out-Null
$Report = (Resolve-Path $Report).Path
# Full paths: .NET (a screenshot's Save, a file read) resolves a relative path
# against the process's directory, not PowerShell's location, and a scheduled
# task without a working directory starts in System32.
$shots = Join-Path $Report "screenshots"
$logs = Join-Path $Report "logs"
# Evidence of an earlier run into the same folder would mix with this one's.
Get-ChildItem $shots -Filter "*.png" | Remove-Item -Force
Get-ChildItem $shots -Directory | Remove-Item -Recurse -Force
Get-ChildItem $logs -Filter "probe-*.json" | Remove-Item -Force
# What takes the time, event by event (Write-Timing in Vm.ps1); summarized at the end.
Initialize-Timing -Path (Join-Path $logs "timing.jsonl") -Pace $Pace

# The guest's folders. They are set once the guest is up, from what the guest
# says its profile folder is: that is not always C:\Users\<account name>.
$guestHome = $null
$guestUnpacked = $null
$guestTarget = $null
$guestRepo = $null
$powershell = "C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"

$results = [System.Collections.Generic.List[object]]::new()
$shotCount = 0

# There is no fixed sleep in this script. A case waits for what it needs (Wait-AppPage,
# Wait-AppLog, Wait-Until, Wait-ScreenStill, Wait-ScreenSettled, Wait-GuestProcessGone,
# Wait-GuestPort), with the time a sleep used to have as its deadline, or holds on
# purpose (Hold-For, with the reason). Vm.ps1 has them; logs\timing.md says where the
# time went.

# Take a screenshot named after the case and return its file name.
function Shot {
    param([string]$Name)
    $script:shotCount += 1
    $file = "{0:d2}-{1}.png" -f $script:shotCount, $Name
    $path = Join-Path $shots $file
    Save-Screenshot $path | Out-Null
    # An all-black frame is a screen that is asleep or has not been redrawn (02-after-install and
    # 03-cli of the 0.9.1 pass were byte-identical black frames). Wake it with a harmless key press
    # (Shift), then a pointer move by one pixel if that was not enough, and take it again.
    if (Test-BlackFrame $path) {
        foreach ($nudge in "a Shift key press", "a pointer move by one pixel") {
            Write-Host "Shot ${file}: the frame is all black; nudging the guest with $nudge and taking it again"
            try {
                if ($nudge -like "*Shift*") { Send-Keys "shift" -DelayMs 50 | Out-Null } else {
                    $size = Get-GuestScreenSize
                    Move-Pointer -X ([int]($size.Width / 2) + 1) -Y ([int]($size.Height / 2)) | Out-Null
                }
            } catch { Write-Host "Shot ${file}: the nudge failed: $($_.Exception.Message)" }
            Hold-For 1 -Exact -Reason "Shot: a black frame, the guest's screen is given a second to wake"
            Save-Screenshot $path | Out-Null
            if (-not (Test-BlackFrame $path)) { break }
        }
    }
    $file
}

# Whether a screenshot file is black everywhere: the pixels on a grid of 12 by 8 points are all
# near black. A file that cannot be read is not called black.
function Test-BlackFrame {
    param([Parameter(Mandatory)][string]$Path)
    try {
        Add-Type -AssemblyName System.Drawing
        $bitmap = New-Object System.Drawing.Bitmap $Path
        try {
            foreach ($row in 0..7) {
                foreach ($column in 0..11) {
                    $x = [int](($column + 0.5) * $bitmap.Width / 12)
                    $y = [int](($row + 0.5) * $bitmap.Height / 8)
                    $pixel = $bitmap.GetPixel($x, $y)
                    if ($pixel.R + $pixel.G + $pixel.B -gt 6) { return $false }
                }
            }
            return $true
        } finally { $bitmap.Dispose() }
    } catch { return $false }
}


# ---------------------------------------------------------------- pictures for the user guide (-GuideShots)
# The guide's screenshots are the app's window alone, 1536x820 (the client area,
# title bar included), in the default theme "GitHub Dark Dimmed" (dark), saved as
# PNG under screenshots\guide\. They are cropped from a screenshot of the
# guest's screen: the rig has System.Drawing on the host, which is all a crop
# needs. The cases that photograph a state another case makes take the picture
# inside that case when -GuideShots is set (Save-GuideShot with that case's
# screenshot as -Frame); GS1 to GS4 are the ones that stand alone.
$guideDir = Join-Path $shots "guide"
$guideLog = [System.Collections.Generic.List[string]]::new()

# Crop the app's window out of a full-screen screenshot (-Frame, else one taken now) and save it as
# screenshots\guide\<Name>. -Info is the window as Get-GuestWindowInfo reports it (else read now).
# Never fails a case: what could not be taken is in the guide log, with why.
function Save-GuideShot {
    param([Parameter(Mandatory)][string]$Name, [string]$Frame, $Info, [int[]]$Rect)
    try {
        New-Item -ItemType Directory -Force $guideDir | Out-Null
        $temporary = $false
        if (-not $Frame) {
            $Frame = Join-Path $guideDir "_frame.png"
            Save-Screenshot $Frame | Out-Null
            $temporary = $true
        }
        if (-not $Info -and -not $Rect) { $Info = Get-GuestWindowInfo "codelore-app" }
        Add-Type -AssemblyName System.Drawing
        $source = New-Object System.Drawing.Bitmap $Frame
        try {
            if ($Rect) {
                # A part of the screen that is not the app's window (the tray menu): left, top, width, height.
                $box = New-Object System.Drawing.Rectangle ([math]::Max(0, $Rect[0])), ([math]::Max(0, $Rect[1])), ([math]::Min($Rect[2], $source.Width - [math]::Max(0, $Rect[0]))), ([math]::Min($Rect[3], $source.Height - [math]::Max(0, $Rect[1])))
            } elseif ($Info -and -not $Info.Minimized) {
                $left = [math]::Max(0, $Info.Left); $top = [math]::Max(0, $Info.Top)
                $box = New-Object System.Drawing.Rectangle $left, $top, ([math]::Min($Info.Width, $source.Width - $left)), ([math]::Min($Info.Height, $source.Height - $top))
            } else {
                $box = New-Object System.Drawing.Rectangle 0, 0, $source.Width, $source.Height
            }
            $crop = $source.Clone($box, $source.PixelFormat)
            try { $crop.Save((Join-Path $guideDir $Name), [System.Drawing.Imaging.ImageFormat]::Png) } finally { $crop.Dispose() }
        } finally { $source.Dispose() }
        if ($temporary) { Remove-Item $Frame -Force -ErrorAction SilentlyContinue }
        $guideLog.Add("taken: $Name ($($box.Width)x$($box.Height)$(if ($box.Width -ne 1536 -or $box.Height -ne 820) { ', NOT 1536x820' }))")
    } catch {
        $guideLog.Add("not taken: $Name ($($_.Exception.Message))")
    }
}

# A frame of the last Save-ShotBurst as a guide picture: the one taken when the burst's event
# was first seen, moved by -Offset frames (the banner is up before it, the toast after).
function Save-GuideBurstFrame {
    param([Parameter(Mandatory)][string]$Name, [int]$Offset = 0)
    $frames = @($script:BurstFrames)
    if ($script:BurstHit -lt 0 -or $frames.Count -eq 0) { $guideLog.Add("not taken: $Name (the event the burst waited for was not seen)"); return }
    $at = [math]::Min([math]::Max($script:BurstHit + $Offset, 0), $frames.Count - 1)
    Save-GuideShot -Name $Name -Frame $frames[$at]
}

# Start the app on a page for a guide picture: the default theme, 100% zoom, the window at
# 1536x820 (client area) near the top left of the screen. Returns the window.
function Start-GuidePage {
    param([Parameter(Mandatory)][string[]]$Arguments)
    Stop-GuestApp
    Invoke-GuestScript -Script 'Remove-Item "$env:APPDATA\CodeLore\theme.txt", "$env:APPDATA\CodeLore\zoom.txt" -ErrorAction SilentlyContinue' | Out-Null
    Start-GuestApp -Arguments $Arguments
    Wait-AppPage -TimeoutSec 15
    Hold-For 1.5 -Reason "the page's entrance animation"
    $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 8 -Width 1536 -Height 820
    if (-not $info) { throw "the app has no window" }
    Wait-ScreenSettled -TimeoutSec 3
    $info
}

function Add-Result {
    param(
        [string]$Id, [string]$Title, [string]$Expect,
        [ValidateSet("pass", "fail", "note", "error")][string]$Status,
        [string]$Observed, [string[]]$Shots = @(), [string]$Output = ""
    )
    $results.Add([pscustomobject]@{
            id = $Id; title = $Title; expect = $Expect; status = $Status
            observed = $Observed; screenshots = $Shots; output = $Output
        })
    "{0,-5} {1,-4} {2}" -f $Status, $Id, $Observed
    Save-Results
}

# Written to a file beside it first and moved over, so that a reader who
# follows the run through results.json never sees half of it.
function Save-Results {
    $file = Join-Path $logs "results.json"
    $results | ConvertTo-Json -Depth 5 | Set-Content "$file.tmp"
    Move-Item "$file.tmp" $file -Force
}

# Whether a case is run in this pass: -Only (ids and patterns) and -Skip.
function Test-Selected {
    param([string]$Id)
    if ($Only -and -not ($Only | Where-Object { $Id -like $_ })) { return $false }
    if ($Skip | Where-Object { $Id -like $_ }) { return $false }
    $true
}

# Run one case; a thrown error becomes an "error" result and the run goes on.
# The results the case added get started, ended and seconds, which are new
# fields: nothing that was there changes.
function Test-Case {
    param([string]$Id, [string]$Title, [string]$Expect, [scriptblock]$Body)
    if ($Only -and -not ($Only | Where-Object { $Id -like $_ })) { return }
    if ($Skip | Where-Object { $Id -like $_ }) { return }
    $first = $results.Count
    $began = Get-Date
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $script:Timing.Case = $Id
    try {
        & $Body
    } catch {
        Add-Result -Id $Id -Title $Title -Expect $Expect -Status error `
            -Observed "the harness failed: $($_.Exception.Message) (at $(($_.ScriptStackTrace -split "`n" | Select-Object -First 2) -join '; '))" -Shots @(Shot "$Id-error")
    } finally {
        $seconds = [math]::Round($clock.Elapsed.TotalSeconds, 1)
        # After the case's own time is read: the Error lines it left, and the switch.
        Sync-GuestErrorReporting -Case $Id
        for ($i = $first; $i -lt $results.Count; $i++) {
            $results[$i] | Add-Member -NotePropertyName started -NotePropertyValue $began.ToString("s") -Force
            $results[$i] | Add-Member -NotePropertyName ended -NotePropertyValue (Get-Date).ToString("s") -Force
            $results[$i] | Add-Member -NotePropertyName seconds -NotePropertyValue $seconds -Force
        }
        if ($results.Count -gt $first) { Save-Results }
        Write-Timing -Kind case -What $Id -Sec $seconds
        $script:Timing.Case = ""
    }
}

# Run probe.ps1 in the guest; keep its JSON under logs\ and return it parsed.
# -Quick leaves out the slow parts; use it while the app is running.
function Get-Probe {
    param([string]$Name, [switch]$Quick)
    $arguments = "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
        "-File", "$($script:Vm.GuestDir)\probe.ps1", "-Target", $guestTarget
    if ($Quick) { $arguments += "-Quick" }
    $run = Invoke-GuestExe -Exe $powershell -TimeoutSec 300 -Arguments $arguments
    Set-Content (Join-Path $logs "probe-$Name.json") $run.Stdout
    # A probe cut off by its timeout prints nothing, and nothing must not be
    # read as "no processes, no files".
    if (-not $run.Stdout.Trim()) { throw "probe '$Name' printed nothing: $($run.Stderr.Trim())" }
    try { $run.Stdout | ConvertFrom-Json } catch { throw "probe '$Name' printed no JSON: $($run.Stderr.Trim())" }
}

# Seconds of processor time the app uses in ten seconds.
function Get-AppCpu {
    $run = Invoke-GuestScript -TimeoutSec 300 -Script @'
$p = Get-Process codelore-app | Select-Object -First 1
$before = $p.TotalProcessorTime.TotalSeconds
Start-Sleep 10
$p.Refresh()
"cpu=$([math]::Round($p.TotalProcessorTime.TotalSeconds - $before, 2))"
'@
    if ($run.Output -match "cpu=([\d\.]+)") { [double]$Matches[1] } else { throw "could not measure the app's CPU use: $($run.Output)" }
}

# Set the app's motion setting ("system", "reduced" or "full") before it starts.
function Set-GuestMotion {
    param([string]$Value)
    Invoke-GuestScript -Script "New-Item -ItemType Directory -Force `"`$env:APPDATA\$($script:DataFolder)`" | Out-Null; Set-Content `"`$env:APPDATA\$($script:DataFolder)\motion.txt`" '$Value' -NoNewline" | Out-Null
}

# The app's log in the guest. The line count of it before a start is the mark
# that Wait-AppPage and Wait-AppLog read from.
function Get-AppLogPath { "$guestHome\AppData\Local\$($script:DataFolder)\logs\app.log" }

# The names the helpers use for the app and for its data folders. They are CodeLore's. The cases that
# drive an older CodeWiki before it updates (U2, RB1, RB4) call Use-OldNames, which also points
# $guestTarget at Programs\CodeWiki, and Use-NewNames when the update has made the app CodeLore (the new
# app's first start moves the data folders and the entries). Use-NewNames -Fresh is for the install of
# the package under test, in Programs\CodeLore.
# The same names for the command-line program and the MCP bridge ($script:CliProgram, $script:McpProgram: the
# helpers that run or find the backend, `<cli> serve`, and the CLI cases use them) and the product's name
# (Start menu entry and palette text). -PreviousPackage with a CodeWiki- package calls Use-OldNames once the guest is up and stays on them.
$script:AppProgram = "codelore-app"
$script:CliProgram = "codelore"
$script:McpProgram = "codelore-mcp"
$script:ProductName = "CodeLore"
$script:DataFolder = "CodeLore"
function Use-OldNames {
    $script:AppProgram = "codewiki-app"
    $script:CliProgram = "codewiki"
    $script:McpProgram = "codewiki-mcp"
    $script:ProductName = "CodeWiki"
    $script:DataFolder = "CodeWiki"
    $script:guestTarget = $guestOldTarget
}
function Use-NewNames {
    param([switch]$Fresh)
    $script:AppProgram = "codelore-app"
    $script:CliProgram = "codelore"
    $script:McpProgram = "codelore-mcp"
    $script:ProductName = "CodeLore"
    $script:DataFolder = "CodeLore"
    if ($Fresh) { $script:guestTarget = $guestNewTarget }
}

# The number of lines in the app's log, as a mark. A direct call: it needs no
# desktop, and the file is read with sharing so that the running app is not in
# the way.
function Get-AppLogMark {
    $run = Invoke-InGuest -Reuse -TimeoutSec 60 -ArgumentList (Get-AppLogPath) -ScriptBlock {
        param($path)
        $text = ''
        try {
            $stream = [System.IO.File]::Open($path, 'Open', 'Read', 'ReadWrite,Delete')
            $reader = New-Object System.IO.StreamReader($stream)
            $text = $reader.ReadToEnd()
            $reader.Dispose()
        } catch { }
        if ($text -eq '') { 'mark=0' } else { 'mark=' + @($text.TrimEnd([char]13, [char]10) -split "\r?\n").Count }
    }
    # Output is a list when the guest said more than one line, and -match on a list sets no $Matches.
    if ((@($run.Output) -join "`n") -match 'mark=(\d+)') { [int]$Matches[1] } else { 0 }
}

# ---------------------------------------------------------------- error reports, the whole pass
# The guest reports as a user who turned "Send error reports" on: the switch
# file says on from the first install, and SENTRY_ENVIRONMENT (set once the
# guest is up) keeps the pass's events apart from real users' in the Sentry
# project. An Error record of the app, the backend or the MCP bridge is a
# report (crates/cl-telemetry), so the rig also keeps every Error line of the
# guest's logs, case by case: that list is what ER9 judges, whether or not the
# package carries a DSN, and what the events in Sentry are held against
# afterwards (logs\error-reports.json says where to look).
$ReportsEnvironment = "vm-test"
$carriesDsn = Test-ZipCarriesDsn $Zip $(if ($previousOldNames) { "codewiki.exe" } else { "codelore.exe" })
"error reports: the package $(if ($carriesDsn) { "carries a DSN; the pass reports to Sentry as environment '$ReportsEnvironment'" } else { 'carries no DSN; nothing is sent, the Error lines of the logs are still judged' })"
$reportsStarted = [DateTime]::UtcNow
$script:ErrorMarks = @{}
$script:ErrorSeen = [System.Collections.Generic.HashSet[string]]::new()
$script:ErrorLines = [System.Collections.Generic.List[object]]::new()
$script:ErrorMisses = 0
$errorLinesFile = Join-Path $logs "error-lines.jsonl"
Set-Content $errorLinesFile "" -NoNewline

# An Error line that a case causes on purpose. Case and Program are patterns
# (-like; the program is the log's name: app, backend, mcp, sentry-test),
# Message is a regular expression over "<target>: <message>". Everything
# else fails ER9. Add an entry only for an Error the test itself makes; one
# that a user would send in normal use is a defect of the program.
$ExpectedReports = @(
    @{ Case = "ER1"; Program = "sentry-test"; Message = "test report from .*, sent on request"; Reason = "ER1 sends the test report" }
    @{ Case = "ER1"; Program = "sentry-test"; Message = "^panic: .*test panic, sent on request"; Reason = "ER1 sends the test panic" }
    @{ Case = "RC2"; Program = "app"; Message = "backend program \(codelore\.exe\) is missing"; Reason = "RC2 starts the app with codelore.exe held away" }
    # Still an Error line of gpui in app.log, and no report: cl_telemetry sends
    # it as trail only (is_pointer_on_another_desktop). An event in Sentry
    # with this text is a defect.
    @{ Case = "*"; Program = "app"; Message = "^: unable to get cursor position: Access is denied"; Reason = "gpui asks where the pointer is while Windows shows another desktop (sign-in, lock, UAC)" }
)

# Called at the end of every case, in one call to the guest: put the switch
# back where a case removed it (ER1's "off" step, ER2's picture of the default,
# an uninstall that purges the settings), and take the Error lines the logs
# gained. The switch is written only beside an installation, so a case that
# ends with no CodeLore on the machine leaves nothing behind. A log that was
# moved aside since the last call is read from the mark in its .old.log, then
# whole. It never fails a case: a guest that does not answer is counted and
# ER9 says so.
function Sync-GuestErrorReporting {
    param([string]$Case = "")
    if (-not $guestHome) { return }
    # The previous package (-PreviousPackage) reports nothing: no switch is written for it, so a
    # release of the past sends no event to Sentry from a test of today, and its Error lines
    # (the cases written for its bugs make them) are not judged against this release's list.
    if ($PreviousPackage) { return }
    try {
        $marks = @($script:ErrorMarks.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" }) -join ";"
        $run = Invoke-InGuest -Reuse -TimeoutSec 45 -ArgumentList "$guestHome\AppData\Local\CodeLore\logs", "$guestHome\AppData\Roaming\CodeLore\error_reports.txt", "$guestTarget\codelore.exe", $marks -ScriptBlock {
            param($logs, $consent, $program, $marks)
            $known = @{}
            foreach ($pair in ($marks -split ';')) { if ($pair -match '^(.+)=(\d+)$') { $known[$Matches[1]] = [int]$Matches[2] } }
            function Read-Shared($path) {
                try {
                    $stream = [System.IO.File]::Open($path, 'Open', 'Read', 'ReadWrite,Delete')
                    $reader = New-Object System.IO.StreamReader($stream)
                    $text = $reader.ReadToEnd()
                    $reader.Dispose()
                    if ($text -eq '') { return @() }
                    return @($text.TrimEnd([char]13, [char]10) -split "\r?\n")
                } catch { return @() }
            }
            # "line <log>|<version>|<the Error line>". The version is that of
            # the last start the log names before the line: U2 runs an older
            # CodeLore, whose Errors are not this package's.
            function Find-ErrorLine($name, $lines, $from) {
                $version = ''
                for ($i = 0; $i -lt $lines.Count; $i++) {
                    if ($lines[$i] -match '^\S+Z INFO\s+\S*: \S+ (\d+\.\d+\.\d+\S*) started with') { $version = $Matches[1]; continue }
                    if ($i -lt $from -or $lines[$i] -notmatch '^\S+Z ERROR ') { continue }
                    $text = $lines[$i]
                    # A panic's message is on the lines after its first.
                    for ($j = $i + 1; $j -lt $lines.Count -and $j -le $i + 3 -and $lines[$j] -notmatch '^\d{4}-\d\d-\d\dT\S+Z [A-Z]+ '; $j++) { $text += ' | ' + $lines[$j].Trim() }
                    if ($text.Length -gt 700) { $text = $text.Substring(0, 700) }
                    "line $name|$version|$text"
                }
            }
            foreach ($file in @(Get-ChildItem $logs -Filter '*.log' -ErrorAction SilentlyContinue | Where-Object { $_.Name -notlike '*.old.log' })) {
                $name = $file.BaseName
                $lines = @(Read-Shared $file.FullName)
                $from = 0
                if ($known.ContainsKey($name)) { $from = $known[$name] }
                if ($lines.Count -lt $from) {
                    Find-ErrorLine $name @(Read-Shared ($file.FullName -replace '\.log$', '.old.log')) $from
                    $from = 0
                }
                Find-ErrorLine $name $lines $from
                "mark $name=$($lines.Count)"
            }
            if (-not (Test-Path -LiteralPath $program)) { 'switch none' }
            elseif (Test-Path -LiteralPath $consent) { 'switch on' }
            else {
                New-Item -ItemType Directory -Force (Split-Path $consent) | Out-Null
                [System.IO.File]::WriteAllText($consent, 'on')
                'switch written'
            }
        }
        $answer = @($run.Output | ForEach-Object { "$_" })
        if (-not ($answer | Where-Object { $_ -like 'switch *' })) { throw "no answer" }
        $marks = @{}
        foreach ($text in $answer) {
            if ($text -match '^mark (.+)=(\d+)$') { $marks[$Matches[1]] = [int]$Matches[2]; continue }
            if ($text -notmatch '^line ([^|]+)\|([^|]*)\|(.*)$') { continue }
            $program, $version, $line = $Matches[1], $Matches[2], $Matches[3]
            if (-not $script:ErrorSeen.Add("$program|$line")) { continue }
            $time, $what = if ($line -match '^(\S+) ERROR (.*)$') { $Matches[1], $Matches[2] } else { "", $line }
            $record = [pscustomobject]@{ case = $Case; program = $program; version = $version; time = $time; text = $what }
            $script:ErrorLines.Add($record)
            Add-Content $errorLinesFile ($record | ConvertTo-Json -Compress)
        }
        $script:ErrorMarks = $marks
    } catch {
        $script:ErrorMisses += 1
    }
}

# Wait for a line of the app's log after a mark that matches a regular
# expression, in one loop inside the guest (every 200 ms). Returns the line, or
# null at the deadline. When the log was rotated since the mark (it is shorter
# than the mark), the mark counts in app.old.log and the new file is read whole.
function Wait-AppLog {
    param(
        [Parameter(Mandatory)][string]$Pattern,
        [Parameter(Mandatory)][double]$TimeoutSec,
        [int]$Since = $script:appMark,
        [string]$What = "line in the app's log"
    )
    $limit = $TimeoutSec * $Pace
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $log = Get-AppLogPath
    $line = $null
    try {
        # The argument list is one array in parentheses: written bare, the cast
        # "[int]($limit * 1000)" is not an expression in argument mode but the text
        # "[int]" plus one more positional argument, which bound to -Attempts. The
        # guest then got no number for its deadline and ended after one read. The
        # host's own backstop is the deadline plus 30 s, not plus 60.
        $guestArguments = @($log, ($log -replace 'app\.log$', 'app.old.log'), $Since, $Pattern, [int]($limit * 1000))
        $run = Invoke-InGuest -Reuse -TimeoutSec ([int][math]::Ceiling($limit) + 30) -ArgumentList $guestArguments -ScriptBlock {
            param($log, $old, [int]$mark, $pattern, [int]$timeoutMs)
            function Read-Lines($path) {
                try {
                    $stream = [System.IO.File]::Open($path, 'Open', 'Read', 'ReadWrite,Delete')
                    $reader = New-Object System.IO.StreamReader($stream)
                    $text = $reader.ReadToEnd()
                    $reader.Dispose()
                } catch { return @() }
                if ($text -eq '') { return @() }
                @($text.TrimEnd([char]13, [char]10) -split "\r?\n")
            }
            $guestClock = [System.Diagnostics.Stopwatch]::StartNew()
            do {
                $now = @(Read-Lines $log)
                $lines = if ($now.Count -lt $mark) { @(@(Read-Lines $old) | Select-Object -Skip $mark) + $now } else { @($now | Select-Object -Skip $mark) }
                $hit = $lines | Where-Object { $_ -match $pattern } | Select-Object -First 1
                if ($hit) { 'hit=' + $hit; return }
                Start-Sleep -Milliseconds 200
            } while ($guestClock.ElapsedMilliseconds -lt $timeoutMs)
            'timeout'
        }
        $found = @($run.Output | Where-Object { "$_" -like 'hit=*' })
        if ($found) { $line = "$($found[0])".Substring(4) }
    } catch {
        # The guest did not answer; sleep out what is left, as the fixed sleep did.
        $left = $limit - $clock.Elapsed.TotalSeconds
        if ($left -gt 0) { Start-Sleep -Milliseconds ([int]($left * 1000)) }
    }
    Write-Timing -Kind wait -What $What -Sec $clock.Elapsed.TotalSeconds -Deadline $limit -Met ([bool]$line)
    $line
}

# The label the app puts after "asked" in its ready line for a start's
# arguments (ready.rs, label): the view argument as given, "palette:" and
# "file:" without what follows, "default" when only the repository is named.
function Get-AppAsked {
    param([string[]]$Arguments = @())
    $views = @($Arguments | Where-Object { $_ -and $_ -notmatch '^[A-Za-z]:\\' })
    if (-not $views) { return "default" }
    $view = $views[-1]
    foreach ($form in "palette:", "file:") { if ($view.StartsWith($form)) { return $form } }
    $view
}

# Wait until the app has drawn a page with its data, after the mark that
# Start-GuestApp took: the line "page drawn: <kind> (asked <label>)" in its log.
# -Asked names the label (default: what the last start asked), -Kind the page
# ("note", "settings:search"), -Filled waits for what arrives after a page
# ("diagrams", "models"). -Legacy is for the old package, which has no such
# line: the screen standing still. At the deadline it returns null and the
# case goes on, as it did after the fixed sleep; the timing log lists it.
function Wait-AppPage {
    param(
        [string]$Asked,
        [string]$Kind,
        [ValidateSet("", "diagrams", "models")][string]$Filled = "",
        # Wait for the page and then for what fills it, within the one time
        # that -TimeoutSec gives for both.
        [ValidateSet("", "diagrams", "models")][string]$AndFilled = "",
        [switch]$Legacy,
        # The page is the answer to a click or a key in the running app, not to
        # a start: its line carries no "asked". Take the mark with
        # Get-AppLogMark before the input and pass it as -Since.
        [switch]$Navigated,
        [int]$Since = $script:appMark,
        [Parameter(Mandatory)][double]$TimeoutSec,
        [switch]$PassThru
    )
    if ($Legacy) {
        Wait-ScreenStill -TimeoutSec $TimeoutSec -QuietMs 1500 -MinSec 3 -What "page of the old package" -PassThru:$PassThru
        return
    }
    if ($Filled) {
        $pattern = "page filled: $Filled"
        $what = "page filled: $Filled"
    } else {
        $label = if ($Navigated) { "" } elseif ($Asked) { $Asked } else { $script:appAsked }
        $pattern = "page drawn: " + $(if ($Kind) { [regex]::Escape($Kind) } else { "" })
        if ($label) { $pattern += ".*\(asked " + [regex]::Escape($label) + "\)" }
        $what = "page drawn" + $(if ($Kind) { ": $Kind" } else { "" }) + $(if ($label) { " (asked $label)" } else { "" })
    }
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $line = Wait-AppLog -Pattern $pattern -Since $Since -TimeoutSec $TimeoutSec -What $what
    if ($AndFilled) {
        $left = [math]::Max(1, $TimeoutSec - $clock.Elapsed.TotalSeconds / $Pace)
        $arrived = Wait-AppLog -Pattern "page filled: $AndFilled" -Since $Since -TimeoutSec $left -What "page filled: $AndFilled"
        if (-not $arrived) { $line = $null }
    }
    if ($PassThru) { $line }
}

$script:appMark = 0
$script:appAsked = ""

# Start the desktop app with arguments in the logged-in user's desktop.
function Start-GuestApp {
    param([string[]]$Arguments = @())
    # The mark comes first: the page's line may be written before this
    # returns, and Wait-AppPage then finds it at once.
    $script:appAsked = Get-AppAsked $Arguments
    $script:appMark = Get-AppLogMark
    Start-GuestExe -Exe "$guestTarget\$($script:AppProgram).exe" -Arguments $Arguments | Out-Null
    # Gives the window the keyboard focus and remembers where it is.
    $script:appWindow = Show-GuestWindow -ProcessName $script:AppProgram
}


# End the app by force (not Quit: its backend stays) and wait until it is gone. The app of either name.
function Stop-GuestApp {
    Invoke-GuestScript -InProcess -Script '$running = @(Get-Process codelore-app, codewiki-app -ErrorAction SilentlyContinue); $running | Stop-Process -Force -ErrorAction SilentlyContinue; foreach ($process in $running) { [void]$process.WaitForExit(5000) }' | Out-Null
}

# How many processes of these names run in the guest; $null when the guest did
# not answer (empty output is a failed probe, never "none").
function Get-GuestProcessCount {
    param([Parameter(Mandatory)][string[]]$Name)
    $names = ($Name | ForEach-Object { "'$_'" }) -join ", "
    $run = Invoke-GuestScript -InProcess -TimeoutSec 60 -Script "`"count=`$(@(Get-Process -Name $names -ErrorAction SilentlyContinue).Count)`""
    if ($run.Output -match 'count=(\d+)') { [int]$Matches[1] } else { $null }
}

# Wait until something listens on a port of the guest, in one call with a loop
# of 200 ms inside it. True once it does, false at the deadline.
function Wait-GuestPort {
    param([Parameter(Mandatory)][int]$Port, [Parameter(Mandatory)][double]$TimeoutSec, [string]$What = "")
    if (-not $What) { $What = "port $Port answers" }
    $limit = $TimeoutSec * $Pace
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $run = Invoke-GuestScript -InProcess -TimeoutSec ([int]$limit + 30) -Script @"
`$deadline = (Get-Date).AddSeconds($limit)
`$open = 0
do {
    `$client = New-Object System.Net.Sockets.TcpClient
    try { if (`$client.ConnectAsync('127.0.0.1', $Port).Wait(300) -and `$client.Connected) { `$open = 1 } } catch { } finally { `$client.Close() }
    if (-not `$open) { Start-Sleep -Milliseconds 200 }
} while (-not `$open -and (Get-Date) -lt `$deadline)
"open=`$open"
"@
    $open = $run.Output -match 'open=1'
    Write-Timing -Kind wait -What $What -Sec $clock.Elapsed.TotalSeconds -Deadline $limit -Met $open
    $open
}

# Number of entries in a probe's file list; the list is null when the folder is gone.
function Get-FileCount { param($Files) @($Files | Where-Object { $_ }).Count }
function Get-App { param($Probe) @($Probe.processes | Where-Object { $_.name -eq $script:AppProgram }) }
function Get-Backend { param($Probe) @($Probe.processes | Where-Object { $_.name -eq $(if ($script:AppProgram -eq "codewiki-app") { "codewiki" } else { "codelore" }) }) }

# Open the Start menu, type the app's name and press Enter, as a user does.
# -Running: an app is already running (hidden), so the start hands over to it
# and no page is drawn: the screen standing still is what ends the wait.
function Start-FromStartMenu {
    param([switch]$Running)
    $mark = Get-AppLogMark
    # Right after the sign-in the shell can drop the Windows key: the menu
    # stays shut and "CodeLore" is typed into nothing (seen 2026-12-14). Press
    # it again when the screen did not change, up to three times.
    # A second press closes a menu that opened late: on a slow guest the first wait ended without
    # seeing it, the next press shut it, and "CodeLore" was typed into nothing (0.10.0 run, twice:
    # no app, and every later case failed). So the frame from before the first press is kept, and
    # after a wait that saw nothing the screen is looked at once more before the key is pressed again.
    $before = Get-ScreenFrame
    foreach ($try in 1..3) {
        Send-Keys "win"
        if (Wait-ScreenChange -Since $before -TimeoutSec 4 -What "the Start menu opens (press $try)" -PassThru) { break }
        if (Wait-ScreenChange -Since $before -TimeoutSec 3 -What "the Start menu opened late (after press $try)" -PassThru) { break }
    }
    Wait-ScreenSettled -TimeoutSec 4 -MinSec 1 -What "the Start menu stands still"
    Send-Text $script:ProductName
    Wait-ScreenSettled -TimeoutSec 6 -MinSec 2 -QuietMs 800 -What "the Start menu lists $($script:ProductName)"
    $found = Shot "start-menu-search"
    Send-Keys "enter"
    if ($Running) {
        Wait-ScreenStill -TimeoutSec 20 -MinSec 2 -QuietMs 1500 -What "the running app is shown again"
    } else {
        # The shortcut names no view and no folder.
        Wait-AppPage -Asked default -Since $mark -TimeoutSec 20
    }
    Hold-For 1.5 -Reason "the page's entrance animation"
    $found
}

# ---------------------------------------------------------------- A1, host
Test-Case "A1" "Package contents" "three programs and the three shims of the old names, each with CodeLore's icon and version information, licence files, the scripts and their launchers, and the plugins; the CodeWiki-named copy is the same file" {
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [System.IO.Compression.ZipFile]::OpenRead($Zip)
    try { $entries = @($archive.Entries | ForEach-Object { $_.FullName -replace "\\", "/" }) } finally { $archive.Dispose() }
    # codewiki.exe, codewiki-mcp.exe and codewiki-app.exe are the shims: the old updater requires
    # them in a package and starts codewiki-app.exe after the swap, and plugins installed before the
    # rename start codewiki and codewiki-mcp.
    $needed = "codelore.exe", "codelore-mcp.exe", "codelore-app.exe", "codewiki.exe", "codewiki-mcp.exe", "codewiki-app.exe", "LICENSE", "NOTICE", "install.ps1", "uninstall.ps1", "install.cmd", "uninstall.cmd"
    $missing = @($needed | Where-Object { $entries -notcontains $_ })
    # The copy the old in-app updater asks for: the same bytes under the old name.
    $bridge = Get-BridgeZip
    $bridgeText = if (-not $bridge) {
        if ($OldZip) { $missing += "the CodeWiki-named copy of the package beside it (U2 and RB1 serve it)" }
        "no CodeWiki-named copy beside the package"
    } elseif ((Get-FileHash -Algorithm SHA256 $bridge).Hash -eq (Get-FileHash -Algorithm SHA256 $Zip).Hash) {
        "$(Split-Path -Leaf $bridge) is byte-identical"
    } else {
        $missing += "$(Split-Path -Leaf $bridge) differs from the package"
        "$(Split-Path -Leaf $bridge) differs"
    }
    $plugins = @($entries | Where-Object { $_ -like "plugins/*" }).Count
    # Without it the plugins folder cannot be added to Claude Code as a marketplace.
    if ($entries -notcontains "plugins/.claude-plugin/marketplace.json") { $missing += "plugins/.claude-plugin/marketplace.json" }
    # The same for Codex.
    if ($entries -notcontains "plugins/.agents/plugins/marketplace.json") { $missing += "plugins/.agents/plugins/marketplace.json" }
    # The agent that the session-start hook has explain waiting notes.
    if ($entries -notcontains "plugins/claude-code/agents/note-writer.md") { $missing += "plugins/claude-code/agents/note-writer.md" }
    $unpacked = Join-Path ([System.IO.Path]::GetTempPath()) "clvm-zip-$PID"
    Expand-Archive -Path $Zip -DestinationPath $unpacked -Force
    # Names of the DLLs each program asks Windows for, read from the file itself.
    $imports = foreach ($exe in "codelore.exe", "codelore-mcp.exe", "codelore-app.exe", "codewiki.exe", "codewiki-mcp.exe", "codewiki-app.exe") {
        $text = [System.Text.Encoding]::ASCII.GetString([System.IO.File]::ReadAllBytes((Join-Path $unpacked $exe)))
        $dlls = [regex]::Matches($text, '(?i)\b[a-z0-9_\-\.]{2,40}\.dll\b') | ForEach-Object { $_.Value.ToLowerInvariant() } | Sort-Object -Unique
        "$exe`: " + ($dlls -join ", ")
    }
    # Each program carries CodeLore's icon (icon group 1, the same picture as the app's) and version
    # information naming CodeLore and the package's version: Explorer, the Start search and a taskbar
    # pin read them, and a pin or shortcut that CodeWiki 0.10 left starts a shim.
    if (-not ("ClvmResources" -as [type])) {
        Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class ClvmResources {
    [DllImport("kernel32", SetLastError = true, CharSet = CharSet.Unicode)] static extern IntPtr LoadLibraryExW(string file, IntPtr reserved, uint flags);
    [DllImport("kernel32", SetLastError = true)] static extern IntPtr FindResourceW(IntPtr module, IntPtr name, IntPtr type);
    [DllImport("kernel32")] static extern bool FreeLibrary(IntPtr module);
    // LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE; RT_GROUP_ICON is 14.
    public static bool HasIconGroup(string path) {
        IntPtr module = LoadLibraryExW(path, IntPtr.Zero, 0x2 | 0x20);
        if (module == IntPtr.Zero) return false;
        try { return FindResourceW(module, (IntPtr)1, (IntPtr)14) != IntPtr.Zero; } finally { FreeLibrary(module); }
    }
}
"@
    }
    Add-Type -AssemblyName System.Drawing
    $iconHash = {
        param([string]$Path)
        $icon = [System.Drawing.Icon]::ExtractAssociatedIcon($Path)
        $stream = [System.IO.MemoryStream]::new()
        try {
            $icon.ToBitmap().Save($stream, [System.Drawing.Imaging.ImageFormat]::Png)
            [Convert]::ToBase64String([System.Security.Cryptography.SHA256]::Create().ComputeHash($stream.ToArray()))
        } finally { $stream.Dispose(); $icon.Dispose() }
    }
    $packageVersion = Get-ZipVersion $Zip
    $appIcon = & $iconHash (Join-Path $unpacked "codelore-app.exe")
    $resources = foreach ($exe in "codelore.exe", "codelore-mcp.exe", "codelore-app.exe", "codewiki.exe", "codewiki-mcp.exe", "codewiki-app.exe") {
        $path = Join-Path $unpacked $exe
        $info = (Get-Item $path).VersionInfo
        $hasIcon = [ClvmResources]::HasIconGroup($path)
        $sameIcon = $hasIcon -and ((& $iconHash $path) -eq $appIcon)
        if ($info.ProductName -ne "CodeLore" -or $info.ProductVersion -ne $packageVersion -or -not $sameIcon) {
            $missing += "$exe`: icon and version information (product '$($info.ProductName)', version '$($info.ProductVersion)', icon group 1: $hasIcon, the app's icon: $sameIcon)"
        }
        "$exe '$($info.FileDescription)' $($info.ProductVersion), the app's icon: $sameIcon"
    }
    Remove-Item -Recurse -Force $unpacked
    $size = [math]::Round((Get-Item $Zip).Length / 1MB, 1)
    $status = if ($missing.Count -eq 0 -and $plugins -gt 0) { "pass" } else { "fail" }
    Add-Result -Id "A1" -Title "Package contents" -Expect "three programs and the three shims of the old names, each with CodeLore's icon and version information, licence files, the scripts and their launchers, and the plugins; the CodeWiki-named copy is the same file" -Status $status `
        -Observed "$(Split-Path -Leaf $Zip), $size MB, $($entries.Count) entries, $plugins under plugins/, missing: $(if ($missing) { $missing -join ', ' } else { 'none' }); $bridgeText; resources: $($resources -join '; ')" `
        -Output ($imports -join "`n")
}

# ---------------------------------------------------------------- PP0, the previous package (-PreviousPackage)
# What a reader of this run must know first: the package is not the candidate. SC4, BK1 and BK2 are
# the cases written for the bugs that release shipped; they must fail here and pass on the candidate.
if ($PreviousPackage) {
    Test-Case "PP0" "The package under test is the previous release" "recorded: this run is not a test of the candidate" {
        # Literal: the helpers take the old names (Use-OldNames) only once the guest's folders are known.
        if ($previousOldNames) {
            $kind = "a CodeWiki- package, the previous release under the old names"
            $driven = "its old names (codewiki-app, codewiki, codewiki-mcp, Programs\CodeWiki, the data folder CodeWiki)"
            $why = "SC4, BK1 and BK2 are EXPECTED TO FAIL on it: each was written for a bug this release shipped (SC4: the test map's memory grew with tests times files; BK1 and BK2: a busy backend was answered with a second backend, and the first was never stopped), so a PASS there means the case does not catch the bug. BK1 and BK2 add a line of their own, BK1-backends and BK2-backends, with what the sampler saw. The other cases (C1, C5, D2, E1, E3) only show that the rig drives the old names"
        } else {
            $kind = "a CodeLore- package, the previous release under the new names"
            $driven = "CodeLore's names (codelore-app, codelore, codelore-mcp, Programs\CodeLore, the data folder CodeLore)"
            $why = "MW1 and WK2 are EXPECTED TO FAIL on it: each was written for a bug this release shipped (MW1: the project lookup before every tool call waited behind every submitted note, GitHub issue 36; WK2: a git worktree inside the repository was indexed as a second copy), so a PASS there means the case does not catch the bug. The other cases only show that the rig installs and drives the package"
        }
        Add-Result -Id "PP0" -Title "The package under test is the previous release" -Expect "recorded: this run is not a test of the candidate" -Status note `
            -Observed "THE PACKAGE UNDER TEST IS THE PREVIOUS RELEASE, $(Split-Path -Leaf $Zip) (version $(Get-ZipVersion $Zip)), $kind, not the candidate. It is installed and driven by $driven. Cases run: $(($Only | Where-Object { $_ -ne 'PP0' }) -join ', '). $why. The guest reports nothing to Sentry and ER9 is not run"
    }
}

# ---------------------------------------------------------------- guest up
if ($Gpu -and -not $PSBoundParameters.ContainsKey("Snapshot")) { $Snapshot = "clean-gpu" }
"restoring checkpoint '$Snapshot'"
Measure-Step "restore checkpoint" { Restore-Guest -Snapshot $Snapshot }
if ($MemoryMb) {
    # Startup and ceiling alike: a guest that grows later takes what the
    # host does not have.
    Set-VMMemory -VMName $VmName -StartupBytes ($MemoryMb * 1MB) -MaximumBytes ($MemoryMb * 1MB)
    "guest memory set to $MemoryMb MB for this run"
}
# A checkpoint does not keep the card, so it is attached after every restore.
if ($Gpu) { Enable-GuestGpu }
Measure-Step "start guest and wait for the desktop" {
    Start-Guest
    Wait-Guest -TimeoutSec 900
}
if ($Gpu) {
    $driver = Measure-Step "check the graphics driver" { Test-GuestGpuDriver }
    if (-not $driver.Match -and $RefreshGpuDriver) {
        # For this run only: the checkpoint keeps the driver it was taken
        # with, and the next restore brings that one back.
        "the guest holds the graphics driver '$($driver.GuestDrivers -join ', ')' and the host now has '$($driver.HostDriver)'; copying the host's into the guest for this run"
        Measure-Step "copy the graphics driver and restart" {
            Copy-GpuDriverToGuest | Out-Null
            Restart-Guest
            Wait-Guest -TimeoutSec 900
        }
        $driver = Test-GuestGpuDriver
    }
    if (-not $driver.Match) {
        throw "the guest holds the graphics driver '$($driver.GuestDrivers -join ', ')' and the host now has '$($driver.HostDriver)'; run scripts\vm\provision-gpu.ps1 -Force, or pass -RefreshGpuDriver to copy the host's driver in for this run alone"
    }
    # Without a screen nothing is drawn, and every measurement would be of nothing.
    if (-not (Measure-Step "check the guest's display" { Test-GuestDisplay })) { throw "the guest's desktop has no screen with the graphics card attached; see Test-GuestDisplay in Vm.ps1" }
}
# Right after the sign-in Windows is busy by itself for a while. The first
# guest script starts the helper, which must take its request within seconds:
# on a busy guest it did not, and the film and the first measurements should
# not start in the middle of it either.
Measure-Step "wait for the guest to be quiet" {
    $quiet = Wait-GuestIdle -BelowPercent 20 -TimeoutSec (30 * $Pace)
    Write-Timing -Kind wait -What "the guest's processors are quiet before the first script" -Sec 0 -Deadline (30 * $Pace) -Met ($quiet -lt 20)
}
$guestHome = (Measure-Step "read the guest's profile folder" { Invoke-GuestScript -Script '$env:USERPROFILE' }).Output.Trim()
if ($guestHome -notmatch '^[A-Za-z]:\\') { throw "could not read the guest's profile folder: '$guestHome'" }
$guestUnpacked = "$guestHome\Downloads\$(if ($previousOldNames) { 'CodeWiki' } else { 'CodeLore' })"
$guestTarget = "$guestHome\AppData\Local\Programs\CodeLore"
# Where an install over CodeWiki 0.10.x lives: the old folder, which an update or the new setup
# keeps. U2, U3, RB1, RB2 and RB4 put it in $guestTarget for their length (Use-InstallFolder).
$guestOldTarget = "$guestHome\AppData\Local\Programs\CodeWiki"
$guestNewTarget = $guestTarget
$guestRepo = "$guestHome\repos\cl-core"
# -PreviousPackage with a CodeWiki- package: the package under test installs under the old names, and every
# helper from here on, the install folder, the app, the CLI and the data folders, follows them.
if ($previousOldNames) { Use-OldNames }
# A user variable: every program the pass starts, the app's backend and an
# agent's bridge included, then names its reports' environment (cl_telemetry).
# A guest whose screen turns itself off shows black frames (02-after-install and 03-cli of the
# 0.9.1 pass): the monitor and the sleep timeouts are set to never for this run.
Measure-Step "keep the guest's screen on" {
    Invoke-GuestScript -Script 'powercfg /change monitor-timeout-ac 0; powercfg /change monitor-timeout-dc 0; powercfg /change standby-timeout-ac 0; powercfg /change standby-timeout-dc 0' | Out-Null
}
Measure-Step "name the environment of the error reports" {
    Invoke-GuestScript -Script "[Environment]::SetEnvironmentVariable('SENTRY_ENVIRONMENT', '$ReportsEnvironment', 'User')" | Out-Null
}
# Right after the sign-in Windows is busy by itself for a while; the film and
# the first measurements should not start in the middle of it.
Measure-Step "wait for the guest to be quiet" {
    $quiet = Wait-GuestIdle -BelowPercent 20 -TimeoutSec (30 * $Pace)
    Write-Timing -Kind wait -What "the guest's processors are quiet before the film" -Sec 0 -Deadline (30 * $Pace) -Met ($quiet -lt 20)
}
Start-Recording -Path (Join-Path $Report "recording\session.mp4") | Out-Null

Measure-Step "make the guest folders" {
    New-GuestDirectory $script:Vm.GuestDir
    New-GuestDirectory "$guestHome\repos"
}
Measure-Step "copy probe.ps1" { Copy-ToGuest -Path (Join-Path $PSScriptRoot "guest\probe.ps1") -GuestDirectory $script:Vm.GuestDir }
Measure-Step "copy the package" { Copy-ToGuest -Path $Zip -GuestDirectory "$guestHome\Downloads" }
Measure-Step "copy cl-core" { Copy-ToGuest -Path (Join-Path $root "crates\cl-core") -GuestDirectory "$guestHome\repos" }
$guestZip = "$guestHome\Downloads\$(Split-Path -Leaf $Zip)"
$guestSetup = $null
if ($Setup) {
    Measure-Step "copy the setup program" { Copy-ToGuest -Path $Setup -GuestDirectory "$guestHome\Downloads" }
    $guestSetup = "$guestHome\Downloads\$(Split-Path -Leaf $Setup)"
}

# ---------------------------------------------------------------- S1, protection
# Before anything of CodeLore is in the guest, so that the unpacking, the
# install and every start happen under it. Nothing is excluded or allowed.

# What S1 found wrong that makes the cases after it unable to judge a rule that
# is meant to block: Defender not running, or no attack surface reduction rule
# in force. Null when nothing is wrong. S2, S3 and SX report a pass as a note
# with "inconclusive: S1 found ..." while it is set.
$script:HardeningProblem = $null

# Why Defender is down according to harden.ps1's answer, or null: it is not
# running, or a step failed with "Provider load failure" (0x800106ba).
function Get-DefenderTrouble {
    param($State)
    if (-not $State) { return $null }
    if ($State.defenderRunning -eq $false) { return "Defender not running (AMRunningMode '$($State.defenderMode)')" }
    if (@($State.failed) -match "Provider load failure|0x800106ba|800106ba") { return "a step that failed with 'Provider load failure' (0x800106ba)" }
    $null
}

# Microsoft's offline definitions package, downloaded on the host and copied into the
# guest folder for harden.ps1's fourth source. Returns its path in the guest, or $null
# (with the reason in the log) when it could not be had. Done once per run.
$script:OfflineInGuest = $null
function Send-OfflineDefinitions {
    if ($script:OfflineInGuest) { return $script:OfflineInGuest }
    $folder = Join-Path ([System.IO.Path]::GetTempPath()) "vmtest-mpam-$PID"
    try {
        New-Item -ItemType Directory -Force $folder | Out-Null
        $file = Join-Path $folder "mpam-fe.exe"
        $ProgressPreference = "SilentlyContinue"
        Invoke-WebRequest -UseBasicParsing -Uri "https://go.microsoft.com/fwlink/?LinkID=121721&arch=x64" -OutFile $file -TimeoutSec 900
        if ((Get-Item $file).Length -lt 20MB) { throw "the download is only $((Get-Item $file).Length) bytes" }
        Copy-ToGuest -Path $file -GuestDirectory $script:Vm.GuestDir
        $script:OfflineInGuest = "$($script:Vm.GuestDir)\mpam-fe.exe"
    } catch {
        Write-Host "S1: the offline definitions package could not be put in the guest: $($_.Exception.Message)"
    } finally {
        Remove-Item $folder -Recurse -Force -ErrorAction SilentlyContinue
    }
    $script:OfflineInGuest
}

# Run harden.ps1 once in the guest (-Offline: the package's path in the guest). Returns
# the process result and the state it printed (null when it printed nothing).
function Invoke-Harden {
    param([string]$Offline)
    $arguments = @("-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", "$($script:Vm.GuestDir)\harden.ps1")
    if ($Offline) { $arguments += @("-Offline", $Offline) }
    $run = Invoke-GuestExe -Background -TimeoutSec 900 -Exe $powershell -Arguments $arguments
    $state = if ($run.Stdout.Trim()) { $run.Stdout | ConvertFrom-Json } else { $null }
    [pscustomobject]@{ Run = $run; State = $state }
}

# Turn a result of S2, S3 or SX that would pass into a note when S1 found that the
# protection it judges was not in force.
function Resolve-HardenedResult {
    param([string]$Status, [string]$Observed)
    if ($Status -eq "pass" -and $script:HardeningProblem) {
        return [pscustomobject]@{ Status = "note"; Observed = "inconclusive: S1 found $($script:HardeningProblem); $Observed" }
    }
    [pscustomobject]@{ Status = $Status; Observed = $Observed }
}

if ($Hardened) {
    Test-Case "S1" "Windows protection turned up" "every step of guest\harden.ps1 succeeds" {
        Copy-ToGuest -Path (Join-Path $PSScriptRoot "guest\harden.ps1") -GuestDirectory $script:Vm.GuestDir
        $first = Invoke-Harden
        Set-Content (Join-Path $logs "hardening.json") $first.Run.Stdout
        if (-not $first.State) { throw "harden.ps1 printed nothing: $($first.Run.Stderr.Trim())" }
        $final = $first
        $again = $null
        $trouble = Get-DefenderTrouble $first.State
        $needsDefinitions = @($first.State.failed) -match "^Defender definitions"
        # Defender that is down (it was, for the whole of one run: 0x800106ba) or
        # definitions it could not fetch get one more try: after a restart of the
        # guest when Defender was down, and with the offline package for the definitions.
        if ($trouble -or $needsDefinitions) {
            Set-Content (Join-Path $logs "hardening-first.json") $first.Run.Stdout
            $offline = if ($needsDefinitions) { Send-OfflineDefinitions } else { $null }
            if ($trouble) {
                "S1: $trouble; restarting the guest and running harden.ps1 once more"
                Restart-Guest
                Wait-Guest -TimeoutSec 900
            } else {
                "S1: the definitions did not come from the three sources; running harden.ps1 once more with the offline package"
            }
            $second = Invoke-Harden -Offline $offline
            Set-Content (Join-Path $logs "hardening.json") $second.Run.Stdout
            if (-not $second.State) { throw "harden.ps1 printed nothing the second time: $($second.Run.Stderr.Trim())" }
            $final = $second
            $again = if ($trouble) { "the first run found $trouble; the guest was restarted and harden.ps1 run a second time (this result is the second run's)" } else { "the definitions did not come from the three sources in the first run; harden.ps1 ran a second time with the offline package (this result is the second run's)" }
        }
        $run = $final.Run
        $state = $final.State
        $failed = @($state.failed)
        $remaining = Get-DefenderTrouble $state
        $script:HardeningProblem = if ($remaining) { $remaining } elseif ($failed -and $state.reductionRulesBlocking -lt 1) { "no attack surface reduction rule in force" } else { $null }
        $started = @($state.defenderAtStart)
        Add-Result -Id "S1" -Title "Windows protection turned up" -Expect "every step succeeds" `
            -Status $(if ($failed -or $remaining) { "fail" } else { "pass" }) -Output "$($run.Stdout)$(if ($run.Stderr.Trim()) { "`n--- stderr:`n$($run.Stderr.Trim())" })" `
            -Observed "$(if ($again) { "$again. " })Defender $($state.defenderMode), real-time $($state.realTimeProtection), tamper protection $($state.tamperProtection), signatures $($state.signatures); cloud block level $($state.cloudBlockLevel) (6 is zero tolerance), all samples sent; unwanted applications $($state.unwantedApplications), network protection $($state.networkProtection), controlled folder access $($state.controlledFolderAccess) (1 is on); attack surface reduction rules blocking: $($state.reductionRulesBlocking) of $($state.reductionRules); exclusions: $(@($state.exclusions).Count); UAC prompt $($state.uacPrompt) (2 is always notify); SmartScreen '$($state.smartScreen)'; firewall $($state.firewall -join ', '); LSA protection $($state.lsaProtection); offline definitions: $(if ($state.offlineDefinitions) { $state.offlineDefinitions } else { 'not used' }); $(if ($started) { "at the start of the last run: $($started -join ' | '); " })steps that failed: $(if ($failed) { $failed -join '; ' } else { 'none' })"
    }
}

if ($Hardened -and $ExceptCodeLore) {
    # Exceptions to the attack surface reduction rules only (not antivirus
    # exclusions), by path with wildcards: the install folder under its long
    # and its 8.3 name (programs, the shims of the old names, plugins and the update's .update
    # folder), the same under the old folder name (Programs\CodeWiki, where an install over
    # CodeWiki 0.10.x stays), the setup programs of both names in Downloads, the older package's
    # unpacked copy (Downloads\old, which RB4 runs the old codewiki from), and the temporary copies
    # Inno Setup runs (is-*.tmp for setup, _iu*.tmp for the uninstaller).
    Test-Case "SX" "Exceptions for CodeLore" "CodeLore's own files and those of the older CodeWiki it replaces are exempt from the attack surface reduction rules; nothing else is" {
        $paths = @(
            "C:\Users\*\AppData\Local\Programs\CodeLore\*",
            "C:\Users\*\AppData\Local\Programs\CodeWiki\*",
            "C:\Users\*\Downloads\CodeLore-*-windows-x64-setup.exe",
            "C:\Users\*\Downloads\CodeWiki-*-windows-x64-setup.exe",
            "C:\Users\*\Downloads\old\*",
            "C:\Users\*\AppData\Local\Temp\is-*.tmp\*",
            "C:\Users\*\AppData\Local\Temp\_iu*.tmp"
        )
        $run = Invoke-InGuest -ArgumentList (, $paths) -ScriptBlock {
            param($paths)
            foreach ($path in $paths) { Add-MpPreference -AttackSurfaceReductionOnlyExclusions $path }
            $preference = Get-MpPreference
            "asr exceptions: " + (@($preference.AttackSurfaceReductionOnlyExclusions) -join " | ")
            "antivirus exclusions: " + (@(@($preference.ExclusionPath) + @($preference.ExclusionProcess) | Where-Object { $_ }).Count)
        }
        $listed = "$($run.Output | Where-Object { $_ -like 'asr exceptions:*' })"
        $missing = @($paths | Where-Object { $listed -notlike "*$_*" })
        $judged = Resolve-HardenedResult -Status $(if (-not $missing -and ($run.Output -match 'antivirus exclusions: 0')) { "pass" } else { "fail" }) `
            -Observed "$listed; $(($run.Output | Where-Object { $_ -like 'antivirus exclusions:*' }) -join '')$(if ($missing) { "; not taken: $($missing -join ', ')" })"
        Add-Result -Id "SX" -Title "Exceptions for CodeLore" -Expect "the seven paths listed as attack surface reduction exceptions; no antivirus exclusion" `
            -Status $judged.Status -Output (($run.Output + $run.Errors) -join "`n") -Observed $judged.Observed
    }
}

Test-Case "B1" "Guest before install" "recorded only" {
    $probe = Get-Probe "before"
    $missing = @($probe.runtime | Where-Object { -not $_.present } | ForEach-Object { $_.name })
    $policy = ($probe.powershell.policy | ForEach-Object { "$($_.scope)=$($_.policy)" }) -join ", "
    Add-Result -Id "B1" -Title "Guest before install" -Expect "recorded only" -Status note -Shots @(Shot "desktop") `
        -Observed "$($probe.os.caption) $($probe.os.display) build $($probe.os.build); PowerShell $($probe.powershell.version), pwsh $(if ($probe.powershell.pwsh) { 'present' } else { 'absent' }); policy $policy; git $(if ($probe.git) { 'present' } else { 'absent' }); adapters: $(($probe.adapters | ForEach-Object { $_.name }) -join ', '); graphics card attached by the host: $([bool]$Gpu); runtime DLLs missing: $(if ($missing) { $missing -join ', ' } else { 'none' }); commands run in session $($probe.session.id), elevated $($probe.session.elevated)"
}

# ---------------------------------------------------------------- R1, published
if ($ReleaseTag) {
    # The release holds the CodeLore zip and, byte for byte the same, the CodeWiki-named copy that the
    # old in-app updater asks for: both are downloaded, each with its .sha256 file.
    Test-Case "R1" "Download the published package in the guest" "the zip and its .sha256 file come from GitHub and agree, the zip is the one under test, and the CodeWiki-named copy is the same file" {
        $name = Split-Path -Leaf $Zip
        $bridgeName = "CodeWiki-" + (Get-ZipVersion $Zip) + "-windows-x64.zip"
        $base = "https://github.com/Fly-onlyone/CodeWiki/releases/download/$ReleaseTag"
        $run = Invoke-GuestScript -TimeoutSec 900 -Script @"
`$ProgressPreference = 'SilentlyContinue'
`$dir = '$guestHome\Downloads\published'
New-Item -ItemType Directory -Force `$dir | Out-Null
Invoke-WebRequest -UseBasicParsing '$base/$name' -OutFile (Join-Path `$dir '$name')
Invoke-WebRequest -UseBasicParsing '$base/$name.sha256' -OutFile (Join-Path `$dir '$name.sha256')
"published: `$(((Get-Content (Join-Path `$dir '$name.sha256') -Raw) -split '\s+')[0])"
"downloaded: `$((Get-FileHash -Algorithm SHA256 (Join-Path `$dir '$name')).Hash.ToLowerInvariant())"
"bytes: `$((Get-Item (Join-Path `$dir '$name')).Length)"
Invoke-WebRequest -UseBasicParsing '$base/$bridgeName' -OutFile (Join-Path `$dir '$bridgeName')
Invoke-WebRequest -UseBasicParsing '$base/$bridgeName.sha256' -OutFile (Join-Path `$dir '$bridgeName.sha256')
"bridge published: `$(((Get-Content (Join-Path `$dir '$bridgeName.sha256') -Raw) -split '\s+')[0])"
"bridge downloaded: `$((Get-FileHash -Algorithm SHA256 (Join-Path `$dir '$bridgeName')).Hash.ToLowerInvariant())"
"@
        $published = if ($run.Output -match "(?m)^published: ([0-9a-f]{64})") { $Matches[1] } else { "" }
        $downloaded = if ($run.Output -match "(?m)^downloaded: ([0-9a-f]{64})") { $Matches[1] } else { "" }
        $bridgePublished = if ($run.Output -match "(?m)^bridge published: ([0-9a-f]{64})") { $Matches[1] } else { "" }
        $bridgeDownloaded = if ($run.Output -match "(?m)^bridge downloaded: ([0-9a-f]{64})") { $Matches[1] } else { "" }
        $tested = (Get-FileHash -Algorithm SHA256 $Zip).Hash.ToLowerInvariant()
        $ok = $published -and $published -eq $downloaded -and $downloaded -eq $tested -and $bridgePublished -and $bridgePublished -eq $bridgeDownloaded -and $bridgeDownloaded -eq $tested
        Add-Result -Id "R1" -Title "Download the published package in the guest" -Expect "five equal SHA-256 values: the CodeLore zip's .sha256 file, its download and the zip under test; the CodeWiki-named copy's .sha256 file and download" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Output $run.Output `
            -Observed "from $base; the .sha256 file says $published; the zip downloaded in the guest has $downloaded; the zip this run installs has $tested; $bridgeName says $bridgePublished and has $bridgeDownloaded"
    }
}

# ---------------------------------------------------------------- C, install
# The programs a package holds: the three of CodeLore and the three shims of the old names, or with
# -PreviousPackage and a CodeWiki- package the three of the old names, which are all that 0.10.x has.
function Get-PackagePrograms {
    if ($previousOldNames) { @("$($script:CliProgram).exe", "$($script:McpProgram).exe", "$($script:AppProgram).exe") }
    else { @("codelore.exe", "codelore-mcp.exe", "codelore-app.exe", "codewiki.exe", "codewiki-mcp.exe", "codewiki-app.exe") }
}
Test-Case "C1" "Unpack the zip" "Expand-Archive in Windows PowerShell 5.1 gives every entry of the package" {
    $run = Invoke-GuestScript -Script @"
Expand-Archive -Path '$guestZip' -DestinationPath '$guestUnpacked' -Force
Get-ChildItem '$guestUnpacked' | ForEach-Object { `$_.Name }
"@
    $names = @($run.Output -split "`n" | ForEach-Object { $_.Trim() } | Where-Object { $_ })
    $needed = @(Get-PackagePrograms) + @("LICENSE", "NOTICE", "install.ps1", "uninstall.ps1", "install.cmd", "uninstall.cmd", "plugins")
    $missing = @($needed | Where-Object { $names -notcontains $_ })
    Add-Result -Id "C1" -Title "Unpack the zip" -Expect "every entry of the package" -Status $(if ($missing) { "fail" } else { "pass" }) `
        -Observed "unpacked: $($names -join ', ')" -Output $run.Output
}

function Test-Installed {
    param($Probe)
    $files = @($Probe.install.files | ForEach-Object { $_.path })
    $problems = @()
    foreach ($exe in @(Get-PackagePrograms) + @("uninstall.ps1", "uninstall.cmd", "LICENSE", "NOTICE", "plugins")) {
        if ($files -notcontains $exe) { $problems += "missing $exe" }
    }
    if ($Probe.userPath.targetCount -ne 1) { $problems += "user PATH holds the folder $($Probe.userPath.targetCount) times" }
    # The package of the old names makes CodeWiki.lnk (the probe's shortcutOld), the candidate CodeLore.lnk.
    $shortcut = if ($previousOldNames) { $Probe.shortcutOld } else { $Probe.shortcut }
    if (-not $shortcut) { $problems += "no Start menu shortcut $($script:ProductName).lnk" }
    elseif ($shortcut.target -ne "$guestTarget\$($script:AppProgram).exe") { $problems += "shortcut points at $($shortcut.target)" }
    # Started in the profile, the app once took the profile as its repository.
    elseif ($shortcut.workingDirectory -ne $guestTarget) { $problems += "shortcut starts in $($shortcut.workingDirectory)" }
    $problems
}

# Windows refuses a plain install.ps1; that is its policy, and why install.cmd
# exists. Recorded, not judged.
Test-Case "C2" "install.ps1 started plainly" "refused by the execution policy Windows ships with" {
    $run = Invoke-GuestExe -Exe $powershell -TimeoutSec 120 -Arguments "-NoProfile", "-NonInteractive", "-File", "$guestUnpacked\install.ps1"
    $probe = Get-Probe "after-default-policy"
    $text = ($run.Stdout + "`n" + $run.Stderr).Trim()
    Add-Result -Id "C2" -Title "install.ps1 started plainly" -Expect "refused by the default execution policy; recorded" -Status note `
        -Observed $(if ($probe.install.exists) { "installed without any policy switch" } else { "refused: nothing was installed" }) -Output $text
}

# What a double-click on install.cmd runs: cmd.exe /c with the file.
Test-Case "C5" "install.cmd, as README says" "installs under the policy Windows ships with" {
    $run = Invoke-GuestExe -Exe "C:\Windows\System32\cmd.exe" -TimeoutSec 120 -Arguments "/c", "$guestUnpacked\install.cmd"
    $probe = Get-Probe "after-install-cmd"
    $problems = Test-Installed $probe
    Add-Result -Id "C5" -Title "install.cmd, as README says" -Expect "programs, PATH entry and shortcut in place" `
        -Status $(if ($problems -or $run.ExitCode -ne 0) { "fail" } else { "pass" }) -Output ($run.Stdout + "`n" + $run.Stderr).Trim() `
        -Observed "exit $($run.ExitCode); $(if ($problems) { $problems -join '; ' } else { 'all in place' }); shortcut working directory $(if ($previousOldNames) { $probe.shortcutOld.workingDirectory } else { $probe.shortcut.workingDirectory })"
}

Test-Case "C2b" "install.ps1 by right-click, Run with PowerShell" "installs" {
    # The command Explorer runs for that menu entry.
    $command = "if((Get-ExecutionPolicy ) -ne 'AllSigned') { Set-ExecutionPolicy -Scope Process Bypass }; & '$guestUnpacked\install.ps1'"
    $run = Invoke-GuestExe -Exe $powershell -TimeoutSec 120 -Arguments "-NoProfile", "-NonInteractive", "-Command", $command
    $probe = Get-Probe "after-run-with-powershell"
    $problems = Test-Installed $probe
    Add-Result -Id "C2b" -Title "install.ps1 by right-click, Run with PowerShell" -Expect "installs" `
        -Status $(if ($problems -or $run.ExitCode -ne 0) { "fail" } else { "pass" }) `
        -Observed "exit $($run.ExitCode), over the installation C5 made; $(if ($problems) { $problems -join '; ' } else { 'all in place' })" -Output ($run.Stdout + "`n" + $run.Stderr).Trim()
}

Test-Case "C3" "install.ps1 with -ExecutionPolicy Bypass" "programs, PATH entry and shortcut in place, no elevation prompt" {
    $run = Invoke-GuestScript -Script "& '$powershell' -NoProfile -ExecutionPolicy Bypass -File '$guestUnpacked\install.ps1'"
    $shot = Shot "after-install"
    $probe = Get-Probe "installed"
    $problems = Test-Installed $probe
    Add-Result -Id "C3" -Title "install.ps1 with -ExecutionPolicy Bypass" -Expect "programs, PATH entry and shortcut in place" `
        -Status $(if ($problems -or $run.ExitCode -ne 0) { "fail" } else { "pass" }) -Shots @($shot) -Output $run.Output `
        -Observed "exit $($run.ExitCode); $(if ($problems) { $problems -join '; ' } else { 'all in place' }); shortcut working directory $($probe.shortcut.workingDirectory), arguments '$($probe.shortcut.arguments)'; read the screenshot: the guest's desktop right after the install, which shows only that no elevation prompt (UAC), error window or console is open over it; the files, PATH entry and shortcut are judged from the probe, not from the picture"
}

Test-Case "C4" "Install a second time" "nothing duplicated" {
    $run = Invoke-GuestScript -Script "& '$powershell' -NoProfile -ExecutionPolicy Bypass -File '$guestUnpacked\install.ps1'"
    $probe = Get-Probe "installed-twice"
    $problems = Test-Installed $probe
    Add-Result -Id "C4" -Title "Install a second time" -Expect "nothing duplicated" `
        -Status $(if ($problems -or $run.ExitCode -ne 0) { "fail" } else { "pass" }) -Output $run.Output `
        -Observed "exit $($run.ExitCode); $(if ($problems) { $problems -join '; ' } else { 'PATH entry once, files in place' })"
}

# ---------------------------------------------------------------- D, command line
# Under the protection S1 set, Windows may refuse to start the programs at
# all: two of the attack surface reduction rules judge a program by how many
# machines have seen it and for how long, and a new unsigned build has no
# such history. Whether it does is the first thing to know, so it is recorded
# here. The rules that refuse the programs are then set to audit, or no case
# after this one could be judged; nothing else is loosened.
$auditedRules = @()
$ruleNames = @{
    "01443614-cd74-433a-b99e-2ecdc07bfc25" = "Block executable files from running unless they meet a prevalence, age, or trusted list criterion"
    "c1db55ab-c21a-4637-bb3f-a12568109d35" = "Use advanced protection against ransomware"
}

# Try to start the installed programs, and when Windows refuses them, set the
# rules that Defender names to audit and try again. Returns Status ("started",
# "audited" when they start only with the rules in audit, "refused"), the
# programs that were refused at first (Programs), the rules now in audit by
# name (Rules), and what was tried (Log). It is asked after each install of a
# build: Defender judges each file by itself, so the build an update starts
# from can be refused where the one under test is not.
function Resolve-GuestRefusal {
    # -Name is the program to try: "codelore" for the package under test, "codewiki" for the older one
    # (and for the shims, which are named so too).
    param([string]$Name = "codelore")
    # The command-line program, then the MCP bridge with its input closed,
    # which makes it end at once. Not the app: it would open a window and
    # start a backend. One rule can let one program through and stop
    # another, so "started" needs both.
    $start = (@'
$refused = 0
try { $version = & "{{TARGET}}\{{NAME}}.exe" --version 2>&1; "{{NAME}}.exe: exit $LASTEXITCODE, $version" } catch { $refused += 1; "{{NAME}}.exe: refused, $($_.Exception.Message)" }
try { $null | & "{{TARGET}}\{{NAME}}-mcp.exe" 2>&1 | Out-Null; "{{NAME}}-mcp.exe: exit $LASTEXITCODE" } catch { $refused += 1; "{{NAME}}-mcp.exe: refused, $($_.Exception.Message)" }
if ($refused) { "start: refused, $refused of 2 programs" } else { "start: exit 0" }
$global:LASTEXITCODE = 0
'@).Replace("{{TARGET}}", $guestTarget).Replace("{{NAME}}", $Name)
    $blocks = @'
$events = @(Get-WinEvent -FilterHashtable @{ LogName = "Microsoft-Windows-Windows Defender/Operational"; Id = 1121 } -ErrorAction SilentlyContinue | Where-Object { $_.Message -match "codelore|codewiki" })
$rules = @($events | ForEach-Object { if ($_.Message -match "(?m)^\s*ID:\s*([0-9A-Fa-f-]{36})") { $Matches[1].ToLowerInvariant() } } | Sort-Object -Unique)
"rules: $($rules -join ',')"
"blocks: $($events.Count)"
'@
    $first = (Invoke-GuestScript -TimeoutSec 120 -Script $start).Output
    $last = $first
    $log = "first start:`n$first"
    foreach ($round in 1..3) {
        if ($last -match "start: exit 0") { break }
        $found = (Invoke-GuestScript -Background -TimeoutSec 180 -Script $blocks).Output
        $rules = if ($found -match "(?m)^rules: (\S+)") { @($Matches[1] -split ",") } else { @() }
        $log += "`n--- Defender, round ${round}:`n$found"
        if (-not $rules) { break }
        # The two rules that judge a program by its history go together:
        # which of them speaks first differs from start to start, and the
        # app, which is not started here, meets both.
        $rules = @(@($rules) + @($ruleNames.Keys) | Sort-Object -Unique)
        $script:auditedRules = @(@($auditedRules) + @($rules) | Sort-Object -Unique)
        $relaxed = Invoke-GuestExe -Background -TimeoutSec 300 -Exe $powershell -Arguments "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
            "-File", "$($script:Vm.GuestDir)\harden.ps1", "-Audit", ($auditedRules -join ",")
        Set-Content (Join-Path $logs "hardening-after-audit.json") $relaxed.Stdout
        Hold-For 5 -Reason "S3: Defender takes the rules that were just set to audit into force"
        $last = (Invoke-GuestScript -TimeoutSec 120 -Script $start).Output
        $log += "`n--- start after setting to audit: $($rules -join ', ')`n$last"
    }
    [pscustomobject]@{
        Status   = if ($first -match "start: exit 0") { "started" } elseif ($last -match "start: exit 0") { "audited" } else { "refused" }
        Programs = @(($first -split "`n") | Where-Object { $_ -match '^code(lore|wiki)\S*: refused,' } | ForEach-Object { ($_ -split ':')[0] })
        Rules    = @($auditedRules | ForEach-Object { if ($ruleNames[$_]) { "'$($ruleNames[$_])' ($_)" } else { $_ } })
        Log      = $log
    }
}

if ($Hardened) {
    Test-Case "S3" "The programs start under the protection" "recorded: whether Windows lets the programs start" {
        $tried = Resolve-GuestRefusal
        $status = @{ started = "pass"; audited = "note"; refused = "fail" }[$tried.Status]
        $observed = switch ($tried.Status) {
            "started" { "codelore.exe and codelore-mcp.exe started with every rule on block" }
            "audited" { "Windows refused to start CodeLore's programs ($($tried.Programs -join ', ')): 'Access is denied'. Set to audit so that the run can go on: $($tried.Rules -join '; '). With that the programs start. These rules are off unless an administrator turns them on; where they are on, a build that Microsoft's cloud has not known for a while does not run" }
            default { "Windows refuses to start CodeLore's programs, and setting the rules that Defender names to audit did not change it; the cases after this cannot be judged. See the output" }
        }
        $judged = Resolve-HardenedResult -Status $status -Observed $observed
        Add-Result -Id "S3" -Title "The programs start under the protection" -Expect "recorded" -Status $judged.Status -Output $tried.Log -Observed $judged.Observed
    }
}

Test-Case "D1" "codelore through PATH" "a new process finds codelore and it runs, and so does the shim codewiki, which answers with the version" {
    $run = Invoke-GuestScript -TimeoutSec 90 -Script @'
"where: " + ((& where.exe codelore 2>&1) -join " | ")
& cmd.exe /c "codelore --version"
"version exit: $LASTEXITCODE"
& cmd.exe /c "codelore --help" | Select-Object -First 12
# The shim of the old name, for a plugin or a script installed before the rename.
"shim where: " + ((& where.exe codewiki 2>&1) -join " | ")
$shim = & cmd.exe /c "codewiki --version" 2>&1
"shim says: $shim"
"shim exit: $LASTEXITCODE"
'@
    # No picture: the commands run in a hidden guest process and print nowhere on the desktop, so a
    # screenshot (the bare desktop in the pre-pass) showed nothing of what the case is about.
    $ok = $run.Completed -and $run.Output -match "version exit: 0" -and $run.Output -match "shim exit: 0" -and $run.Output -match "shim says: codewiki \d"
    Add-Result -Id "D1" -Title "codelore through PATH" -Expect "codelore and the shim codewiki found on PATH, exit 0; the shim says 'codewiki <version>'" -Status $(if ($ok) { "pass" } else { "fail" }) `
        -Output $run.Output -Observed $(if ($ok) { "codelore found on PATH and ran; the shim codewiki answered" } else { "did not run, or the shim did not answer with its version; see the output" })
}

$noteName = $null
Test-Case "D2" "Generate a wiki without git" "init and update succeed; a second update changes no note" {
    $cli = $script:CliProgram
    $run = Invoke-GuestScript -TimeoutSec 600 -Script @"
Set-Location '$guestRepo'
& $cli init 2>&1
"init exit: `$LASTEXITCODE"
& $cli update 2>&1
"update exit: `$LASTEXITCODE"
`$before = Get-ChildItem obsidian -Recurse -File -Filter *.md | Get-FileHash
& $cli update 2>&1
"second update exit: `$LASTEXITCODE"
`$after = Get-ChildItem obsidian -Recurse -File -Filter *.md | Get-FileHash
"notes: `$(@(`$after).Count)"
"changed by second update: `$(@(Compare-Object @(`$before) @(`$after) -Property Path, Hash).Count)"
# The largest note that does not name the old product: the cases that open it take
# pictures, one of them the guide's agent-view.png, and the module of the old names'
# fallbacks (Paths Module, 0.11.0) quotes CODEWIKI_DATA_DIR.
"first note: `$((Get-ChildItem obsidian -Recurse -File -Filter *.md | Where-Object { -not (Select-String -LiteralPath `$_.FullName -Pattern 'codewiki' -SimpleMatch -Quiet) } | Sort-Object Length -Descending | Select-Object -First 1).BaseName)"
`$global:LASTEXITCODE = 0
"@
    if ($run.Output -match "first note: (.+)") { $script:noteName = $Matches[1].Trim() }
    $notes = if ($run.Output -match "notes: (\d+)") { [int]$Matches[1] } else { 0 }
    $ok = $run.Output -match "init exit: 0" -and $run.Output -match "(?m)^update exit: 0" -and
        $run.Output -match "second update exit: 0" -and $run.Output -match "changed by second update: 0" -and $notes -gt 0
    Add-Result -Id "D2" -Title "Generate a wiki without git" -Expect "init and update succeed; second update changes nothing" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Output $run.Output -Observed "$notes notes written; see output for exit codes"
}

# ---------------------------------------------------------------- E, first launch
# Ask the guest for a quick probe and wait up to the given time for an answer.
# Returns null without one: while the app draws its moving backdrop on the
# processor, the guest can be too busy to open a command session.
function Get-ProbeWhenAble {
    param([string]$Name, [int]$TimeoutSec = 120)
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    while ((Get-Date) -lt $deadline) {
        try { return Get-Probe $Name -Quick } catch { Start-Sleep -Seconds 5 }
    }
    $null
}

# The repositories the backend has registered, from a probe.
function Get-Registered {
    param($Probe)
    $text = "$($Probe.backend.repos)".Trim()
    if ($text.StartsWith("[")) { @($text | ConvertFrom-Json) } else { @() }
}

# The repository the app shows, from what its log says since it last started.
# The window's own title is always "CodeLore"; the name is drawn in the app.
function Get-OpenedRepo {
    $run = Invoke-GuestScript -InProcess -Script "Get-Content `"`$env:LOCALAPPDATA\$($script:DataFolder)\logs\app.log`" -ErrorAction SilentlyContinue | Select-String 'started with|repository: ' | ForEach-Object { `$_.Line }"
    $lines = @($run.Output -split "`n" | Where-Object { $_.Trim() })
    $start = -1
    for ($i = 0; $i -lt $lines.Count; $i++) { if ($lines[$i] -match "started with") { $start = $i } }
    $opened = @($lines | Select-Object -Skip ([math]::Max($start, 0)) | Where-Object { $_ -match "repository: (\S+)" } | ForEach-Object { $Matches[1] })
    if ($start -ge 0 -and $opened) { $opened[-1] } else { "" }
}

$idleLoad = $null
# True once P1 finds the idle app keeping the guest's processors busy.
$starved = $false
$firstBackendPid = $null
$firstProbe = $null
$closedProbe = $null
$secondProbe = $null
# Nothing is registered yet and the shortcut starts in the install folder, so
# the app must show Home, not take a folder as the repository.
Test-Case "E1" "Start the app from the Start menu" "a CodeLore window opens on Home; no folder is registered" {
    $script:idleLoad = Wait-GuestIdle
    $search = Start-FromStartMenu
    $shot = Shot "first-launch"
    $probe = Get-ProbeWhenAble "first-launch"
    $script:firstProbe = $probe
    if (-not $probe) {
        Add-Result -Id "E1" -Title "Start the app from the Start menu" -Expect "a CodeLore window opens" -Status note -Shots @($search, $shot) `
            -Observed "the guest answered no command for two minutes while the app was open (see P1); whether a window opened is read from the screenshot"
        return
    }
    $app = Get-App $probe
    $window = @($app | Where-Object { $_.hasWindow })
    $backend = Get-Backend $probe
    $script:firstBackendPid = $probe.backend.pid
    $registered = @(Get-Registered $probe)
    Add-Result -Id "E1" -Title "Start the app from the Start menu" -Expect "a window on Home; no folder registered" `
        -Status $(if ($window -and $registered.Count -eq 0) { "pass" } else { "fail" }) -Shots @($search, $shot) `
        -Observed "$($script:AppProgram) processes: $($app.Count), with a window: $($window.Count), title '$($window.title -join ',')'; backend processes: $($backend.Count), backend has its own window: $(@($backend | Where-Object { $_.hasWindow }).Count -gt 0), console hosts under CodeLore programs: $($probe.consoles.Count); repositories registered: $($probe.backend.repos)"
}

Test-Case "P1" "Idle processor use, motion as installed" "an idle window leaves the processors idle" {
    # Measured by the host: the guest may be too busy to measure itself.
    $load = Get-GuestProcessorLoad -Seconds 20
    $script:starved = $load -ge 90
    $shot = Shot "idle-default-motion"
    # Which Direct3D driver the app loaded: d3d10warp.dll draws on the
    # processor, a vendor's DLL (nv*, ati*, ig*) on a graphics card.
    $modules = "not asked, the guest is too busy"
    if (-not $starved) {
        $modules = (Invoke-GuestScript -TimeoutSec 60 -Script '((Get-Process codelore-app).Modules | Where-Object { $_.ModuleName -match "^(d3d10warp|nv|ati|amd|ig)" } | ForEach-Object ModuleName) -join ", "').Output
    }
    Add-Result -Id "P1" -Title "Idle processor use, motion as installed" -Expect "an idle window leaves the processors idle" `
        -Status $(if ($load -le $idleLoad + 15) { "pass" } else { "fail" }) -Shots @($shot) `
        -Observed "the guest's processors were $load percent busy over 20 s with the app's window open and nothing happening; $idleLoad percent just before the app started; graphics drivers loaded by the app: $modules"
}

# The window from the Start menu has the keyboard focus. The palette's command
# opens Windows's folder dialog, which takes a typed path.
Test-Case "E3" "Open a folder from Home" "Open folder… asks for a folder, registers it and opens it" {
    if ($starved) { throw "the guest is too busy to be driven (P1)" }
    Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
    Send-Text "open folder"; Wait-ScreenSettled -TimeoutSec 2
    $a = Shot "palette-open-folder"
    Send-Keys "enter"; Wait-ScreenSettled -TimeoutSec 5 -MinSec 2
    $b = Shot "folder-dialog"
    Send-Text $guestRepo; Wait-ScreenSettled -TimeoutSec 1
    $mark = Get-AppLogMark
    Send-Keys "enter"
    # The app opens the repository it was given: its log says so.
    [void](Wait-AppLog -Pattern "repository: cl-core" -Since $mark -TimeoutSec 10 -What "the app opens the folder that was chosen")
    Wait-ScreenStill -TimeoutSec 3 -MinSec 1.5 -QuietMs 800 -What "the opened repository is drawn"
    # Named for the key, not the outcome: the first Enter usually only goes into the folder.
    $c = Shot "folder-first-enter"
    $taken = @($a, $b, $c)
    $probe = Get-Probe "folder-opened" -Quick
    # The dialog usually goes into the folder at the first Enter; a plain Enter then picks it. On a busy
    # guest the dialog can also lose the path's first keys before its field is ready (seen: ':\Users\...'):
    # then the path is typed again over the field, Enter goes into the folder, and one more Enter picks it.
    # Typing the path again over a dialog that is already inside the folder does not pick it (seen in the
    # 0.9.1 full pass), so the plain Enter comes first.
    $tries = @(
        @{ Retype = $false; Name = "folder-chosen-again" },
        @{ Retype = $true; Name = "folder-typed-again" },
        @{ Retype = $false; Name = "folder-chosen-at-last" }
    )
    foreach ($try in $tries) {
        if (Get-Registered $probe | Where-Object { $_.name -eq "cl-core" }) { break }
        if ($try.Retype) { Send-Keys "ctrl+a"; Send-Text $guestRepo; Wait-ScreenSettled -TimeoutSec 1 }
        $mark = Get-AppLogMark
        Send-Keys "enter"
        [void](Wait-AppLog -Pattern "repository: cl-core" -Since $mark -TimeoutSec 10 -What "the app opens the folder that was chosen")
        Wait-ScreenStill -TimeoutSec 3 -MinSec 1.5 -QuietMs 800 -What "the opened repository is drawn"
        $taken += Shot $try.Name
        $probe = Get-Probe $try.Name -Quick
    }
    $registered = @(Get-Registered $probe)
    $opened = Get-OpenedRepo
    $ok = [bool]($registered | Where-Object { $_.name -eq "cl-core" }) -and $opened -eq "cl-core"
    # A folder dialog left open takes the next case's keys: in the 0.9.1 full pass H1's Alt+F4 closed
    # it, not the app. Cancel it, so a failed E3 fails alone.
    if (-not $ok) { Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 2 }
    Add-Result -Id "E3" -Title "Open a folder from Home" -Expect "cl-core registered and shown" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Shots $taken `
        -Observed "palette: 'open folder', Enter; typed $guestRepo, Enter; registered: $(($registered | ForEach-Object { $_.name }) -join ', '); the app's log says it opened '$opened'"
}

# The pass without a graphics card (-NoGpuSubset, or -Only with NG0) skips the tray cases, which
# end by closing the app they were left with. E3 leaves its app running, and a
# later start would hand over to it: this ends it, so that the window cases
# start their own.
if ($Only -contains "NG0") {
    Test-Case "NG0" "End the app the setup started" "the app E3 left open is ended, so that each window case starts its own" {
        Stop-GuestApp
        Add-Result -Id "NG0" -Title "End the app the setup started" -Expect "no app is left" -Status note `
            -Observed "-NoGpuSubset runs no tray case, so the app E3 left open was ended by force (the backend stays)"
    }
}

# ---------------------------------------------------------------- TR, the tray
# Closing the window hides it: the app stays in the tray, with its backend,
# until Quit. The first time, Windows shows the app's one notification. No
# app has been ended by force yet, so there is one tray icon and no leftover
# of a dead one, which Windows keeps until the pointer passes over it.
$windowBeforeHide = $null
$hiddenApp = $null
Test-Case "H1" "Close the window" "Alt+F4 hides it; the app and its backend stay; a notification says so, once" {
    $script:windowBeforeHide = Get-GuestWindowInfo "codelore-app"
    Send-Keys "alt+f4"
    # The notification is on screen for a few seconds only.
    Wait-ScreenSettled -TimeoutSec 3
    $closed = Shot "after-alt-f4"
    $probe = Get-ProbeWhenAble "window-hidden" -TimeoutSec 240
    if (-not $probe) { throw "the guest answered no command for four minutes after Alt+F4" }
    $script:closedProbe = $probe
    $app = @(Get-App $probe)
    $script:hiddenApp = $app | Select-Object -First 1
    $windows = @($app | Where-Object { $_.hasWindow }).Count
    $sameBackend = [bool]($probe.backend -and $probe.backend.pidAlive -and $probe.backend.pid -eq $firstBackendPid)
    $ok = $app.Count -eq 1 -and $windows -eq 0 -and $sameBackend -and $probe.registry.trayHint
    Add-Result -Id "H1" -Title "Close the window" -Expect "one app process with no window; the same backend; tray_hint.txt written" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($closed) `
        -Observed "after Alt+F4: app processes $($app.Count), with a window $windows; backend pid $($probe.backend.pid) alive $($probe.backend.pidAlive) (it was $firstBackendPid before); tray_hint.txt written: $($probe.registry.trayHint); Windows has the app's name for notifications: $($probe.registry.appIdentity); the screenshot must show the notification 'CodeLore is still running'"
}

# The app gives Windows its name and logo with its first Windows notification,
# H1's: the values under its AppUserModelId key and the picture they name.
Test-Case "NI1" "Windows knows the app's notification name and icon" "after the first Windows notification: DisplayName 'CodeLore' and an IconUri naming notification-icon.png in the data folder, which exists" {
    $probe = if ($closedProbe) { $closedProbe } else { Get-Probe "notification-identity" -Quick }
    $name = "$($probe.registry.appIdentityName)"
    $icon = "$($probe.registry.appIdentityIcon)"
    $expected = "$guestHome\AppData\Local\CodeLore\notification-icon.png"
    $ok = $probe.registry.appIdentity -and $name -eq "CodeLore" -and $icon -ieq $expected -and $probe.registry.notificationIcon
    Add-Result -Id "NI1" -Title "Windows knows the app's notification name and icon" -Expect "DisplayName 'CodeLore'; IconUri '$expected'; the file exists" `
        -Status $(if ($ok) { "pass" } else { "fail" }) `
        -Observed "key present: $($probe.registry.appIdentity); DisplayName '$name'; IconUri '$icon'; notification-icon.png in the data folder: $($probe.registry.notificationIcon); H1's screenshot shows the notification with this name and logo"
}

Test-Case "TR1" "The tray icon says what the app is doing" "its tooltip names the repository, the state and the MCP status" {
    $icons = @(Get-GuestTrayIcons)
    $name = "$(($icons | Select-Object -First 1).Name)"
    $ok = $icons.Count -eq 1 -and $name -like "*CodeLore - cl-core - Idle - MCP: no calls yet*"
    Add-Result -Id "TR1" -Title "The tray icon says what the app is doing" -Expect "one icon; tooltip 'CodeLore - cl-core - Idle - MCP: no calls yet'" `
        -Status $(if ($ok) { "pass" } else { "fail" }) `
        -Observed "tray icons named CodeLore: $($icons.Count); tooltip: '$name'; held by: $(($icons | ForEach-Object { $_.Class }) -join ', ') (Shell_TrayWnd is the taskbar, the other the flyout of hidden icons)"
}

# A tool call through the bridge, as an agent makes it. The bridge names
# itself to the backend; the app asks the backend every five seconds.
Test-Case "TR2" "The tray icon shows an agent's call" "after a tool call through the MCP bridge the tooltip says 'MCP: active'" {
    $run = Invoke-GuestScript -TimeoutSec 180 -Script @"
`$start = New-Object System.Diagnostics.ProcessStartInfo '$guestTarget\codelore-mcp.exe'
`$start.RedirectStandardInput = `$true; `$start.RedirectStandardOutput = `$true; `$start.RedirectStandardError = `$true
`$start.UseShellExecute = `$false; `$start.CreateNoWindow = `$true; `$start.WorkingDirectory = '$guestRepo'
`$bridge = [System.Diagnostics.Process]::Start(`$start)
foreach (`$request in @(
    '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"vm-test","version":"0"}}}'
    '{"jsonrpc":"2.0","method":"notifications/initialized"}'
    '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"get_overview","arguments":{}}}'
)) { `$bridge.StandardInput.WriteLine(`$request) }
`$bridge.StandardInput.Flush()
# The bridge ends when its input does, so the input stays open until it answers.
`$answered = 'no answer'
`$deadline = (Get-Date).AddSeconds(90)
while ((Get-Date) -lt `$deadline) {
    `$reading = `$bridge.StandardOutput.ReadLineAsync()
    if (-not `$reading.Wait(90000) -or `$null -eq `$reading.Result) { break }
    try { `$message = `$reading.Result | ConvertFrom-Json } catch { continue }
    if (`$message.id -eq 2) { `$answered = "answered; an error: `$([bool]`$message.error -or [bool]`$message.result.isError)"; break }
}
`$bridge.StandardInput.Close()
if (-not `$bridge.WaitForExit(10000)) { `$bridge.Kill() }
"bridge: `$answered"
`$global:LASTEXITCODE = 0
"@
    # The app asks the backend every five seconds, so the tooltip follows the call.
    [void](Wait-Until -What "the tray tooltip says MCP: active" -TimeoutSec 8 -IntervalMs 500 { "$((Get-GuestTrayIcons | Select-Object -First 1).Name)" -like "*MCP: active*" })
    $name = "$((Get-GuestTrayIcons | Select-Object -First 1).Name)"
    $answered = $run.Output -match "bridge: answered; an error: False"
    Add-Result -Id "TR2" -Title "The tray icon shows an agent's call" -Expect "the bridge's get_overview is answered; the tooltip then ends in 'MCP: active'" `
        -Status $(if ($answered -and $name -like "*MCP: active*") { "pass" } else { "fail" }) -Output $run.Output `
        -Observed "$(($run.Output -split "`n" | Where-Object { $_ -match 'bridge:' }) -join '; '); tooltip 8 s later: '$name'"
}

Test-Case "TR3" "A click on the tray icon shows the window" "the hidden window is back, in front, where and as large as it was" {
    $icon = Send-GuestTrayClick -Button left
    Wait-ScreenSettled -TimeoutSec 4
    $info = Get-GuestWindowInfo "codelore-app"
    $shot = Shot "tray-click-window-back"
    $probe = Get-Probe "tray-click" -Quick
    $app = @(Get-App $probe)
    $sameApp = $hiddenApp -and $app.Count -eq 1 -and $app[0].id -eq $hiddenApp.id
    $sameWindow = $info -and $windowBeforeHide -and $info.Left -eq $windowBeforeHide.Left -and $info.Top -eq $windowBeforeHide.Top -and
        $info.Width -eq $windowBeforeHide.Width -and $info.Height -eq $windowBeforeHide.Height
    $ok = $sameApp -and $sameWindow -and -not $info.Minimized -and $info.Foreground
    Add-Result -Id "TR3" -Title "A click on the tray icon shows the window" -Expect "the same app; its window as before, in front" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($shot) `
        -Observed "clicked '$($icon.Name)' at ($($icon.X),$($icon.Y)) in $($icon.Class); app processes $($app.Count), the one that was hidden: $([bool]$sameApp); window: $(if ($info) { "client area $($info.Width)x$($info.Height) at ($($info.Left),$($info.Top)), in front $($info.Foreground)" } else { 'none' }); before it was hidden: $(if ($windowBeforeHide) { "$($windowBeforeHide.Width)x$($windowBeforeHide.Height) at ($($windowBeforeHide.Left),$($windowBeforeHide.Top))" } else { 'not read' })"
}

# The menu is the app's own pop-up. It cannot be asked for its rows: it closes
# when another program starts, and every question to the guest starts one. So
# it is photographed (the host does that alone) and judged from the picture.
Test-Case "TR4" "The tray menu" "a right click opens it: what the app is doing, then the commands, Quit last" {
    $icon = Send-GuestTrayClick -Button right
    Wait-ScreenSettled -TimeoutSec 2
    $shot = Shot "tray-menu"
    if ($GuideShots) {
        # The menu is Windows', above the taskbar at the screen's bottom right: 215 by 258 px from
        # 215 px left of the screen's right edge and 347 px above its bottom (measured on 0.9.1's
        # 1600x900 pictures, where the menu is 200 px wide and 253 high), so that the picture
        # shows the menu and little else. The menu cannot be asked for its rectangle (it closes
        # when the guest starts a program), so the rectangle is the menu's own, measured on 0.9.1's
        # pictures: 9 px in from the left and top of the 215x258 box, 206x249 (pass 4).
        $screen = Get-GuestScreenSize
        Save-GuideShot -Name "tray-menu.png" -Frame (Join-Path $shots $shot) -Rect @(($screen.Width - 206), ($screen.Height - 338), 206, 249)
    }
    Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 1
    Add-Result -Id "TR4" -Title "The tray menu" -Expect "ten rows in order; the first four greyed" -Status note -Shots @($shot) `
        -Observed "right-clicked the icon at ($($icon.X),$($icon.Y)); read the screenshot: the menu must show, greyed, the repository (cl-core), the state (Idle), the MCP line and the version, then 'Open CodeLore', 'Update wiki now', 'Recent repositories', 'Settings', 'Check for updates' and, last, 'Quit'"
}

# 0.9.0 (Dependabot's tray-icon 0.27, the menu's dark mode): the tray menu is drawn in the mode of
# the app's THEME, not in the apps' mode of Windows: themes.rs calls win32::prefer_menu_mode with
# the theme's mode at the start and after each change of theme, and the next menu opened takes it.
# The case opens the menu in a dark theme (GitHub Dark Dimmed, the default), changes the theme to a
# light one through the palette (as H2 does, with the theme's name), opens the menu again, and
# puts the theme back. Each menu is told from the screen by a picture of the corner without it and
# one with it: the pixels that differ are the menu's, and their brightness is compared (the app's
# window may reach into the corner, and it changes with the theme too).
# Builds on TR4's state, as TR4 and TR7 do: the app runs with its icon and its window shown
# (E3 and TR1 to TR3 give that), so -Only lists that name TR8 name those first.
Test-Case "TR8" "The tray menu follows the app's theme" "in a dark theme the menu is dark; after the palette chooses a light theme the next menu is light" {
    $themeFile = "if (Test-Path `$env:APPDATA\CodeLore\theme.txt) { (Get-Content `$env:APPDATA\CodeLore\theme.txt -Raw).Trim() } else { '(no file)' }"
    $was = (Invoke-GuestScript -InProcess -Script $themeFile).Output.Trim()
    $screen = Get-GuestScreenSize
    $rect = @(($screen.Width - 440), ($screen.Height - 460), 440, 460)
    # The guide's picture is the menu alone (see TR4).
    $guideRect = @(($screen.Width - 206), ($screen.Height - 338), 206, 249)
    # The menu's pixels: those of the corner (above the taskbar) that differ clearly between the
    # picture without the menu and the one with it; their mean brightness (0 to 255) and how many.
    $menuBrightness = {
        param($without, $with)
        Add-Type -AssemblyName System.Drawing
        $plain = New-Object System.Drawing.Bitmap (Join-Path $shots $without)
        $menu = New-Object System.Drawing.Bitmap (Join-Path $shots $with)
        try {
            $sum = 0.0; $count = 0
            for ($y = $rect[1]; $y -lt [math]::Min($menu.Height, $rect[1] + $rect[3] - 60); $y += 3) {
                for ($x = $rect[0]; $x -lt [math]::Min($menu.Width, $rect[0] + $rect[2]); $x += 3) {
                    $a = $plain.GetPixel($x, $y); $b = $menu.GetPixel($x, $y)
                    $level = ($b.R + $b.G + $b.B) / 3.0
                    if ([math]::Abs((($a.R + $a.G + $a.B) / 3.0) - $level) -gt 24) { $sum += $level; $count += 1 }
                }
            }
            [pscustomobject]@{ Mean = $(if ($count) { [math]::Round($sum / $count, 1) } else { -1 }); Count = $count }
        } finally { $plain.Dispose(); $menu.Dispose() }
    }
    # The palette takes a theme by its name, as in H2; the window takes the keyboard back first,
    # since the tray menu leaves it with the icon's own window (TR7).
    $chooseTheme = {
        param($name)
        [void](Show-GuestWindow -ProcessName "codelore-app")
        Wait-ScreenSettled -TimeoutSec 2
        Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
        Send-Text $name; Wait-ScreenSettled -TimeoutSec 2
        Send-Keys "enter"
        $chosen = Wait-Until -What "theme.txt names $name after the palette's Enter" -TimeoutSec 6 -IntervalMs 500 {
            $now = (Invoke-GuestScript -InProcess -Script $themeFile).Output.Trim()
            if ($now -eq $name) { $now }
        }
        Wait-ScreenSettled -TimeoutSec 4
        [bool]$chosen
    }
    $taken = @(); $menu = @{}; $set = @{}
    try {
        foreach ($mode in @(@("dark", "GitHub Dark Dimmed"), @("light", "GitHub Light"))) {
            $set[$mode[0]] = & $chooseTheme $mode[1]
            # The pointer away from the corner, for the picture without the menu.
            Move-Pointer -X ([int]($screen.Width / 2)) -Y ([int]($screen.Height / 2))
            Wait-ScreenSettled -TimeoutSec 2
            $plain = Shot "tray-corner-$($mode[0])"
            [void](Send-GuestTrayClick -Button right)
            Wait-ScreenSettled -TimeoutSec 2
            $open = Shot "tray-menu-$($mode[0])"
            $taken += @($plain, $open)
            $menu[$mode[0]] = & $menuBrightness $plain $open
            # TR4 has the picture in the dark theme (tray-menu.png); this is the light one.
            if ($GuideShots -and $mode[0] -eq "light") { Save-GuideShot -Name "tray-menu-light.png" -Frame (Join-Path $shots $open) -Rect $guideRect }
            Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 1
        }
    } finally {
        # Back to the theme there was; with no file before, the default's file is taken away again.
        $back = if ($was -and $was -ne "(no file)") { $was } else { "GitHub Dark Dimmed" }
        [void](& $chooseTheme $back)
        if ($was -eq "(no file)") {
            Invoke-GuestScript -Script "Remove-Item `"`$env:APPDATA\CodeLore\theme.txt`" -ErrorAction SilentlyContinue" | Out-Null
        }
    }
    $found = $menu["dark"].Count -ge 100 -and $menu["light"].Count -ge 100
    $differs = $found -and ($menu["light"].Mean - $menu["dark"].Mean) -ge 60
    $ok = $set["dark"] -and $set["light"] -and $differs
    Add-Result -Id "TR8" -Title "The tray menu follows the app's theme" -Expect "the theme changes from GitHub Dark Dimmed to GitHub Light; the menu opened after it is much brighter than the one before" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Shots $taken `
        -Observed "palette by name: GitHub Dark Dimmed set $($set['dark']), GitHub Light set $($set['light']); the menu's pixels (where the corner differs from the picture without the menu): dark theme mean $($menu['dark'].Mean) over $($menu['dark'].Count) samples, light theme mean $($menu['light'].Mean) over $($menu['light'].Count) samples; theme.txt was '$was' and is put back; read the screenshots: the second (the menu in the dark theme) dark grey rows with light text, the fourth (in the light theme) light rows with dark text$(if (-not $found) { '; a menu was not found in a pair of pictures' })"
}


# Opening the icon's menu gives the keyboard to the icon's own window, which
# never shows, and it keeps it after the menu closes. Alt+F4 then went to
# that window, Windows destroyed it, and the icon was gone while the app ran
# on. The icon must outlive that. A dead icon stays drawn until the pointer
# moves over it, so the pointer is put on it before the icons are counted.
Test-Case "TR7" "Alt+F4 after the tray menu leaves the icon" "the menu is opened and closed with Escape, then Alt+F4: the icon is still there and the app runs" {
    $icon = Send-GuestTrayClick -Button right
    Wait-ScreenSettled -TimeoutSec 2
    Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 1
    Send-Keys "alt+f4"; Wait-ScreenSettled -TimeoutSec 3
    $again = Get-GuestTrayIcon
    if ($again) { Move-Pointer -X $again.X -Y $again.Y; Wait-ScreenSettled -TimeoutSec 2 }
    $left = @(Get-GuestTrayIcons).Count
    $shot = Shot "tray-after-menu-alt-f4"
    $probe = Get-Probe "tray-alt-f4" -Quick
    $apps = (Get-App $probe).Count
    Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 1
    Add-Result -Id "TR7" -Title "Alt+F4 after the tray menu leaves the icon" -Expect "one tray icon, one app" `
        -Status $(if ($left -eq 1 -and $apps -eq 1) { "pass" } else { "fail" }) -Shots @($shot) `
        -Observed "right-clicked the icon at ($($icon.X),$($icon.Y)), Escape, Alt+F4, pointer on the icon; tray icons named CodeLore: $left; app processes: $apps"
}

Test-Case "SI1" "Starting the app again shows the running one" "with the window hidden, the Start menu brings the same app back; no second app, no second backend" {
    # The keyboard may be with the tray or its flyout: the window takes it
    # back first, as a click on it would.
    [void](Show-GuestWindow -ProcessName "codelore-app")
    Send-Keys "alt+f4"
    Wait-ScreenSettled -TimeoutSec 4
    $hidden = Get-GuestWindowInfo "codelore-app"
    $search = Start-FromStartMenu -Running
    $shot = Shot "second-start-same-app"
    $probe = Get-Probe "second-start" -Quick
    $app = @(Get-App $probe)
    $info = Get-GuestWindowInfo "codelore-app"
    $sameApp = $hiddenApp -and $app.Count -eq 1 -and $app[0].id -eq $hiddenApp.id
    $sameBackend = [bool]($probe.backend -and $probe.backend.pid -eq $firstBackendPid) -and (Get-Backend $probe).Count -eq 1
    $ok = -not $hidden -and $sameApp -and $sameBackend -and $info -and -not $info.Minimized -and $info.Foreground
    Add-Result -Id "SI1" -Title "Starting the app again shows the running one" -Expect "one app, the same process; one backend, the same; its window on screen and in front" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($search, $shot) `
        -Observed "Alt+F4 left a window: $([bool]$hidden); after the Start menu: app processes $($app.Count), the same process: $([bool]$sameApp); backend processes $((Get-Backend $probe).Count), pid $($probe.backend.pid) (it was $firstBackendPid); window on screen: $([bool]$info), in front: $($info.Foreground)"
}

Test-Case "TR5" "Quit from the tray menu" "the app and its backend end, and the icon goes" {
    $icon = Send-GuestTrayClick -Button right
    Wait-ScreenSettled -TimeoutSec 2
    $menu = Shot "tray-menu-before-quit"
    # Up from a menu that has just opened is its last row, and that is Quit.
    Send-Keys "up", "enter"
    [void](Wait-GuestProcessGone -Name "codelore-app", "codelore" -TimeoutSec 40 -What "the app and its backend end after Quit from the tray")
    $deadline = (Get-Date).AddSeconds(40)
    do {
        $probe = Get-Probe "tray-quit" -Quick
        $apps = (Get-App $probe).Count
        $backends = (Get-Backend $probe).Count
        if ($apps + $backends -gt 0) { Start-Sleep -Seconds 3 }
    } while ($apps + $backends -gt 0 -and (Get-Date) -lt $deadline)
    # The overflow flyout the icon was in stays open after Quit (0.9.1: it is in 22-after-tray-quit):
    # Esc, and the arrow's click when it is still open, so that the picture shows the taskbar as a
    # user finds it.
    Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 2
    Close-GuestTrayFlyout
    $shot = Shot "after-tray-quit"
    $icons = @(Get-GuestTrayIcons).Count
    $ok = $apps -eq 0 -and $backends -eq 0 -and -not $probe.backend -and $icons -eq 0
    Add-Result -Id "TR5" -Title "Quit from the tray menu" -Expect "no codelore-app, no codelore process, no backend.json, no tray icon" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($menu, $shot) `
        -Observed "right-clicked the icon at ($($icon.X),$($icon.Y)), pressed Up and Enter for the menu's last row, Quit; left running: $apps app, $backends backend; backend.json left: $([bool]$probe.backend); tray icons named CodeLore left: $icons"
    if ($apps) { Stop-GuestApp }
}

# After a real Quit the next start brings up a new backend. The Start menu gives
# no folder, and "Open the last repository" is off by default (ROADMAP M11): the
# app starts on Home with cl-core, the one opened in E3, open ("Open now" on its
# recent row). Its log names cl-core as the repository since the start.
Test-Case "E4" "The last repository opens again" "started from the Start menu after Quit: a new backend, and the app starts on Home with cl-core open" {
    # Without a graphics processor the moving backdrop takes every core (case
    # P1), and the guest then answers too slowly to be driven. In that case
    # the app runs with motion reduced from here on; otherwise as installed.
    if ($starved) { Set-GuestMotion "reduced" }
    $search = Start-FromStartMenu
    $again = Shot "second-launch"
    $probe2 = Get-Probe "second-launch" -Quick
    $script:secondProbe = $probe2
    $new = [bool]($probe2.backend -and $probe2.backend.pidAlive -and $probe2.backend.pid -ne $firstBackendPid)
    $opened = Get-OpenedRepo
    $ok = $new -and (Get-App $probe2).Count -eq 1 -and $opened -eq "cl-core"
    Add-Result -Id "E4" -Title "The last repository opens again" -Expect "a new backend; one app; on Home with cl-core the open repository" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($search, $again) `
        -Observed "backend pid $($probe2.backend.pid) alive $($probe2.backend.pidAlive) (the one that ended was $firstBackendPid); app processes $((Get-App $probe2).Count); the app's log names '$(if ($opened) { $opened } else { 'nothing' })' as the open repository since it started; read the second screenshot: Home, with cl-core's recent row marked 'Open now'"
}

Test-Case "E2" "Backend after first launch" "backend.json written, health answers, token required" {
    $source = if ($firstProbe) { "while the app was open" } else { "after the app was started again" }
    $backend = if ($firstProbe) { $firstProbe.backend } else { $secondProbe.backend }
    if (-not $backend) { throw "no probe has backend facts" }
    $ok = $backend.health -eq 200 -and $backend.reposWithoutToken -eq 401 -and $backend.pidAlive
    Add-Result -Id "E2" -Title "Backend after first launch" -Expect "health 200, 401 without token" -Status $(if ($ok) { "pass" } else { "fail" }) `
        -Observed "read ${source}: url $($backend.url), pid $($backend.pid) alive $($backend.pidAlive), health $($backend.health), /v1/repos without token $($backend.reposWithoutToken), repositories registered: $($backend.repos)"
}

Test-Case "P2" "Idle processor use after a restart of the app" "recorded, to compare with P1" {
    $load = Get-GuestProcessorLoad -Seconds 10
    $used = Get-AppCpu
    $motion = if ($starved) { "set to reduced" } else { "as installed" }
    Add-Result -Id "P2" -Title "Idle processor use after a restart of the app" -Expect "recorded, to compare with P1" -Status note `
        -Observed "with motion $motion the guest's processors were $load percent busy over 10 s, and the app used $used s of processor time in 10 s"
    Stop-GuestApp
}
# ---------------------------------------------------------------- W, the window
# The title bar is the app's own. Where its three buttons are, measured from
# the top right corner of the client area at 100% scaling: the bar is 34
# pixels high and each button 34 wide, close outermost (gpui-component's
# title_bar.rs).
function Get-TitleBarPoint {
    param($Info, [ValidateSet("close", "maximize", "minimize", "caption")][string]$What)
    $y = $Info.Top + [int](17 * $Info.Scale)
    if ($What -eq "caption") { return @(($Info.Left + [int]($Info.Width / 2)), $y) }
    $fromRight = @{ close = 17; maximize = 51; minimize = 85 }[$What]
    @(($Info.Right - [int]($fromRight * $Info.Scale)), $y)
}

function Format-Window {
    param($Info)
    if (-not $Info) { return "no window" }
    "client area $($Info.Width)x$($Info.Height) at ($($Info.Left),$($Info.Top)), minimized $($Info.Minimized), maximized $($Info.Maximized)"
}

# Press a part of the title bar after the pointer has rested on it, and say
# where. A button that answers only right after the pointer moved fails here.
function Send-TitleBarClick {
    param([string]$What, [switch]$Double)
    $info = Get-GuestWindowInfo "codelore-app"
    if (-not $info -or $info.Minimized) { throw "the app has no window on screen to click in: $(Format-Window $info)" }
    $x, $y = Get-TitleBarPoint $info $What
    Send-RestedClick -X $x -Y $y -Double:$Double
    Wait-ScreenSettled -TimeoutSec 3
    "($x,$y)"
}

# A click into the editor's text, which takes the keyboard from the page. The editor is the
# column right of the sidebar (client x 296 to 521 in a window 992 wide, wider in a wider one),
# and a window keeps the size it was left at: a click 520 px from the window's left edge, as
# these cases once made, hit the preview in a window of 992 (the 0.6.0 pass without a card:
# the editor was open and the text went nowhere). 420 px from the client area's left edge, in
# the line of "# <title>", is inside the editor at every width.
function Send-EditorClick {
    $info = Get-GuestWindowInfo "codelore-app"
    if (-not $info) { throw "the app has no window" }
    Send-Click -X ($info.Left + [int](420 * $info.Scale)) -Y ($info.Top + [int](265 * $info.Scale))
}

$windowAtStart = $null
Test-Case "W0" "The window opens clear of the taskbar" "the whole window is inside the part of the screen the taskbar leaves free" {
    if ($starved) { throw "the guest is too busy to be driven (P1)" }
    Start-GuestApp -Arguments $guestRepo, "_HOME"
    Wait-AppPage -TimeoutSec 12
    Hold-For 1.5 -Reason "the page's entrance animation"
    $info = Get-GuestWindowInfo "codelore-app"
    if (-not $info) { throw "the app has no window" }
    $script:windowAtStart = $info
    # A window's unseen border may reach a few pixels past an edge.
    $slack = [int](8 * $info.Scale)
    $inside = $info.Outer.Top -ge $info.Free.Top - $slack -and $info.Outer.Bottom -le $info.Free.Bottom + $slack -and
        $info.Outer.Left -ge $info.Free.Left - $slack -and $info.Outer.Right -le $info.Free.Right + $slack
    Add-Result -Id "W0" -Title "The window opens clear of the taskbar" -Expect "the whole window is inside the free part of the screen" `
        -Status $(if ($inside -and -not $info.Maximized) { "pass" } else { "fail" }) -Shots @(Shot "window-at-start") `
        -Observed "screen $($info.Screen.Width)x$($info.Screen.Height) at $([int]($info.Scale * 100)) percent; free of the taskbar: ($($info.Free.Left),$($info.Free.Top)) to ($($info.Free.Right),$($info.Free.Bottom)); the window: ($($info.Outer.Left),$($info.Outer.Top)) to ($($info.Outer.Right),$($info.Outer.Bottom)); $(Format-Window $info)"
}

# The pointer rests on the title bar's button after a click on it, and the button then stays lit
# in the picture (0.9.1: 27-window-restored and 28-window-maximized). A move to the middle of the
# window, and a wait until the screen is quiet, put the light out. Windows' own tooltip ("Minimize")
# can stay all the same: the rig's pointer jumps from the button to the page, and the title bar does
# not see a pointer leave that way (ROADMAP, known issues). So the pointer moves across the page body,
# rests, moves by a pixel, and the picture waits for the tooltip to go (W3's picture 27 in 0.11.0,
# W2's picture 10 of the pass without a card).
function Move-PointerToPage {
    param($Info)
    if (-not $Info -or $Info.Minimized) { return }
    Move-Pointer -X ($Info.Left + [int]($Info.Width / 2)) -Y ($Info.Top + [int]($Info.Height * 0.6))
    Hold-For 0.5 -Exact -Reason "the pointer leaves the caption buttons"
    Move-Pointer -X ($Info.Left + [int]($Info.Width / 2) + 1) -Y ($Info.Top + [int]($Info.Height * 0.6))
    Wait-ScreenSettled -TimeoutSec 3 -MinSec 1.5 -QuietMs 800 -What "the caption button's tooltip is gone"
}

Test-Case "W1" "Minimize button" "a click on it, after the pointer has rested there, minimizes the window" {
    $at = Send-TitleBarClick "minimize"
    $info = Get-GuestWindowInfo "codelore-app"
    Add-Result -Id "W1" -Title "Minimize button" -Expect "the window is minimized" `
        -Status $(if ($info -and $info.Minimized) { "pass" } else { "fail" }) -Shots @(Shot "window-minimized") `
        -Observed "pointer rested 1.5 s at $at, then one click; after it: $(Format-Window $info)"
}

Test-Case "W2" "Back from minimized" "Alt+Tab brings the window back at its old size, with its page drawn" {
    Send-Keys "alt+tab"; Wait-ScreenSettled -TimeoutSec 4
    $info = Get-GuestWindowInfo "codelore-app"
    if ($info -and $info.Minimized) {
        Send-Keys "alt+tab"; Wait-ScreenSettled -TimeoutSec 4
        $info = Get-GuestWindowInfo "codelore-app"
    }
    $same = $info -and -not $info.Minimized -and $windowAtStart -and $info.Width -eq $windowAtStart.Width -and $info.Height -eq $windowAtStart.Height
    Move-PointerToPage $info
    Add-Result -Id "W2" -Title "Back from minimized" -Expect "the window is back at its old size; read the screenshot for the page" `
        -Status $(if ($same) { "pass" } else { "fail" }) -Shots @(Shot "window-restored") `
        -Observed "after Alt+Tab: $(Format-Window $info); at the start: $(Format-Window $windowAtStart)"
}

Test-Case "W3" "Maximize button" "a click on it fills the free part of the screen and leaves the taskbar in view" {
    $at = Send-TitleBarClick "maximize"
    $info = Get-GuestWindowInfo "codelore-app"
    $fills = $info -and $info.Maximized -and $info.Width -eq ($info.Free.Right - $info.Free.Left) -and $info.Bottom -le $info.Free.Bottom
    Move-PointerToPage $info
    Add-Result -Id "W3" -Title "Maximize button" -Expect "maximized, as wide as the screen, not over the taskbar" `
        -Status $(if ($fills) { "pass" } else { "fail" }) -Shots @(Shot "window-maximized") `
        -Observed "pointer rested 1.5 s at $at, then one click; after it: $(Format-Window $info); free of the taskbar: ($($info.Free.Left),$($info.Free.Top)) to ($($info.Free.Right),$($info.Free.Bottom))"
}

Test-Case "W4" "Restore button" "a click on the same button puts the window back at its old size" {
    $at = Send-TitleBarClick "maximize"
    $info = Get-GuestWindowInfo "codelore-app"
    $back = $info -and -not $info.Maximized -and $windowAtStart -and $info.Width -eq $windowAtStart.Width -and $info.Height -eq $windowAtStart.Height
    Add-Result -Id "W4" -Title "Restore button" -Expect "not maximized, old size" `
        -Status $(if ($back) { "pass" } else { "fail" }) -Shots @(Shot "window-unmaximized") `
        -Observed "pointer rested 1.5 s at $at, then one click; after it: $(Format-Window $info)"
}

Test-Case "W5" "Double-click on the title bar" "it maximizes the window, and a second one restores it" {
    $at = Send-TitleBarClick "caption" -Double
    $first = Get-GuestWindowInfo "codelore-app"
    $shot = Shot "window-double-click"
    $at2 = Send-TitleBarClick "caption" -Double
    $second = Get-GuestWindowInfo "codelore-app"
    $ok = $first -and $first.Maximized -and $second -and -not $second.Maximized
    Add-Result -Id "W5" -Title "Double-click on the title bar" -Expect "maximized, then restored" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($shot) `
        -Observed "double-click at $at, after a rest: $(Format-Window $first); again at ${at2}: $(Format-Window $second)"
}

Test-Case "W6" "Close button" "a click on it hides the window; the app and its backend stay" {
    $at = Send-TitleBarClick "close"
    $shot = Shot "window-closed"
    $probe = Get-Probe "window-closed" -Quick
    $app = @(Get-App $probe)
    $windows = @($app | Where-Object { $_.hasWindow }).Count
    $backendAlive = [bool]($probe.backend -and $probe.backend.pidAlive)
    Add-Result -Id "W6" -Title "Close button" -Expect "one codelore-app process with no window; its backend alive" `
        -Status $(if ($app.Count -eq 1 -and $windows -eq 0 -and $backendAlive) { "pass" } else { "fail" }) -Shots @($shot) `
        -Observed "pointer rested 1.5 s at $at, then one click; app processes $($app.Count), with a window $windows; backend pid $($probe.backend.pid) alive $backendAlive"
    Stop-GuestApp
}

# Hiding loses nothing, so the X no longer asks about unsaved edits. Quit
# would lose them, and is refused.
Test-Case "W7" "Unsaved edits, the close button and Quit" "the X hides the window with the edits in it; a second start shows them again; Quit says to save or discard" {
    if (-not $noteName) { throw "D2 produced no note to edit" }
    Start-GuestApp -Arguments $guestRepo, "edit:$noteName"
    Wait-AppPage -TimeoutSec 15
    Hold-For 1.5 -Reason "the page's entrance animation"
    Send-EditorClick
    Send-Text "unsavedmarker "; Wait-ScreenSettled -TimeoutSec 3
    $typed = Shot "unsaved-edits-typed"
    $at = Send-TitleBarClick "close"
    $hidden = Get-GuestWindowInfo "codelore-app"
    # A second start, with nothing to open, hands over to the hidden app,
    # which shows its window as it was.
    Start-GuestApp
    # The hidden app draws no new page, so there is no line to wait for: the
    # window comes back as it was, and the screen then stands still.
    Wait-ScreenStill -TimeoutSec 4 -QuietMs 800 -MinSec 1.5 -What "window shown again by the second start"
    $back = Shot "unsaved-edits-back"
    Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
    Send-Text "quit codelore"; Wait-ScreenSettled -TimeoutSec 2
    Send-Keys "enter"; Wait-ScreenSettled -TimeoutSec 4
    $refused = Shot "quit-with-unsaved-edits"
    $info = Get-GuestWindowInfo "codelore-app"
    $probe = Get-Probe "quit-refused" -Quick
    $apps = (Get-App $probe).Count
    $run = Invoke-GuestScript -Script "(Get-ChildItem '$guestRepo\obsidian' -Recurse -Filter *.md | Select-String -Pattern 'unsavedmarker' -List | ForEach-Object { `$_.Path }) -join ', '"
    $ok = -not $hidden -and $info -and $apps -eq 1 -and -not $run.Output.Trim()
    Add-Result -Id "W7" -Title "Unsaved edits, the close button and Quit" -Expect "hidden by the X; shown again by a second start; still running after Quit; nothing written" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($typed, $back, $refused) `
        -Observed "typed into the editor, then clicked close at ${at}: a window was left $([bool]$hidden); after a second start and palette 'quit codelore', Enter: $(Format-Window $info), app processes $apps; the typed text in a file: $(if ($run.Output.Trim()) { $run.Output.Trim() } else { 'no' }); the second screenshot must show the typed text and the Save button, the third the message to save or discard"
    Stop-GuestApp
}

# ---------------------------------------------------------------- F, pages
$views = @(
    @{ name = "home"; args = @($guestRepo) }
    @{ name = "wiki-map"; args = @($guestRepo, "_HOME") }
    @{ name = "note"; args = @($guestRepo, $noteName) }
    @{ name = "graph"; args = @($guestRepo, "graph:") }
    @{ name = "health"; args = @($guestRepo, "health:") }
    @{ name = "tests"; args = @($guestRepo, "tests:") }
    @{ name = "settings"; args = @($guestRepo, "settings:") }
    @{ name = "review"; args = @($guestRepo, "review:") }
    # The toolbar shows "To explain (N)"; the page lists the notes that wait.
    @{ name = "waiting"; args = @($guestRepo, "waiting:") }
    # No "themes:" here: it opens the theme menu, and the click that gives the
    # window the focus closes a menu. T1 and T2 open it by keyboard instead.
)
foreach ($view in $views) {
    $id = "F1-$($view.name)"
    Test-Case $id "Open $($view.name)" "the window opens on that page" {
        if ($view.name -eq "note" -and -not $noteName) { throw "D2 produced no note to open" }
        Start-GuestApp -Arguments $view.args
        Wait-AppPage -TimeoutSec 15
        Hold-For 1.5 -Reason "the page's entrance animation"
        $shot = Shot "view-$($view.name)"
        $probe = Get-Probe "view-$($view.name)" -Quick
        $app = Get-App $probe
        $window = @($app | Where-Object { $_.hasWindow })
        $observed = "app processes $($app.Count), with a window $($window.Count), title '$($window.title -join ',')', memory $($app.memoryMb -join ',') MB"
        Add-Result -Id $id -Title "Open $($view.name)" -Expect "the window opens on that page" `
            -Status $(if ($window) { "pass" } else { "fail" }) -Shots @($shot) -Observed $observed
        Stop-GuestApp
    }
}

# ---------------------------------------------------------------- helpers for the cases below
# End the app the way a user does: palette, "Quit CodeLore", Enter. The app
# and its backend must be gone afterwards; one that stays is ended by force.
# Returns whether Quit ended them by itself. The window must have the focus.
function Exit-GuestApp {
    Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
    Send-Text "quit codelore"; Wait-ScreenSettled -TimeoutSec 2
    Send-Keys "enter"
    $left = Wait-GuestProcessGone -Name "codelore-app", "codelore" -TimeoutSec 60 -What "the app and its backend end after Quit"
    if ($null -eq $left) {
        # The guest did not answer: ask the old way, with a probe.
        $probe = Get-Probe "quit" -Quick
        $left = (Get-App $probe).Count + (Get-Backend $probe).Count
    }
    if ($left) { Stop-GuestApp }
    $left -eq 0
}

# The share of a screenshot's pixels (sampled) that differ clearly from
# another's. A diagram viewer over the window changes a large part of it.
# -Region (left, top, width, height in the screenshot's pixels) limits the
# comparison to a part of it: the note's body, or the details pane.
function Get-ImageChange {
    param([string]$A, [string]$B, [int[]]$Region)
    Add-Type -AssemblyName System.Drawing
    $first = New-Object System.Drawing.Bitmap $A
    $second = New-Object System.Drawing.Bitmap $B
    try {
        $width = [math]::Min($first.Width, $second.Width)
        $height = [math]::Min($first.Height, $second.Height)
        $x0 = 0; $y0 = 0
        if ($Region) {
            $x0 = [math]::Max(0, $Region[0]); $y0 = [math]::Max(0, $Region[1])
            $width = [math]::Min($width, $Region[0] + $Region[2]); $height = [math]::Min($height, $Region[1] + $Region[3])
        }
        $changed = 0
        $total = 0
        for ($y = $y0; $y -lt $height; $y += 8) {
            for ($x = $x0; $x -lt $width; $x += 8) {
                $p = $first.GetPixel($x, $y)
                $q = $second.GetPixel($x, $y)
                if ([math]::Abs($p.R - $q.R) + [math]::Abs($p.G - $q.G) + [math]::Abs($p.B - $q.B) -gt 24) { $changed += 1 }
                $total += 1
            }
        }
        if ($total) { $changed / $total } else { 0 }
    } finally {
        $first.Dispose()
        $second.Dispose()
    }
}

# What a script that talks to the backend in the guest starts with: the
# address and token of the running backend (backend.json) and Invoke-Backend,
# which returns the answer's text, or "HTTP error: ..." with the body of a
# refusal. Get-RepoId finds a registered repository by its name.
$backendPrelude = @'
$ErrorActionPreference = 'Stop'
$info = Get-Content (Join-Path $env:LOCALAPPDATA 'CodeLore\backend.json') -Raw | ConvertFrom-Json
function Invoke-Backend {
    param([string]$Method, [string]$Path, $Body = $null, [int]$Wait = 120)
    $request = @{ UseBasicParsing = $true; Method = $Method; Uri = ($info.url + $Path); TimeoutSec = $Wait
        Headers = @{ Authorization = ('Bearer ' + $info.token) } }
    if ($null -ne $Body) { $request.Body = ($Body | ConvertTo-Json -Depth 8 -Compress); $request.ContentType = 'application/json' }
    try { (Invoke-WebRequest @request).Content }
    catch {
        # Windows PowerShell 5.1 has read the refusal's body already: it is in
        # ErrorDetails, and the response's stream is at its end (read again
        # from the start only when ErrorDetails is empty).
        $failure = $_
        $detail = if ($failure.ErrorDetails -and $failure.ErrorDetails.Message) { $failure.ErrorDetails.Message } else { '' }
        if (-not $detail -and $failure.Exception.Response) {
            try {
                $stream = $failure.Exception.Response.GetResponseStream()
                if ($stream.CanSeek) { $stream.Position = 0 }
                $detail = (New-Object System.IO.StreamReader($stream)).ReadToEnd()
            } catch { }
        }
        "HTTP error: $($failure.Exception.Message) $detail"
    }
}
function Get-RepoId {
    param([string]$Name)
    # Windows PowerShell 5.1 hands a JSON array on as one object: wrapped in
    # @(...) straight from the pipe, the filter saw the whole list and gave
    # every id. Kept in a variable first, it is taken apart.
    $list = Invoke-Backend GET '/v1/repos' | ConvertFrom-Json
    @($list | Where-Object { $_.name -eq $Name })[0].id
}
'@
function Invoke-GuestBackendScript {
    param([Parameter(Mandatory)][string]$Script, [int]$TimeoutSec = 300)
    Invoke-GuestScript -TimeoutSec $TimeoutSec -Script ($backendPrelude + "`n" + $Script)
}

# ---------------------------------------------------------------- AV1, the agent view
# `agent:<note>` starts the app on the note's agent view, the note as the MCP
# tool read_note gives it to a coding agent (main.rs, open_startup_view).
Test-Case "AV1" "The agent view of a note" "the window opens on the note's agent view, with the page drawn" {
    if (-not $noteName) { throw "D2 produced no note to open" }
    Start-GuestApp -Arguments $guestRepo, "agent:$noteName"
    Wait-AppPage -TimeoutSec 15
    Hold-For 1.5 -Reason "the page's entrance animation"
    $shot = Shot "view-agent"
    if ($GuideShots) { Save-GuideShot -Name "agent-view.png" -Frame (Join-Path $shots $shot) }
    $probe = Get-Probe "view-agent" -Quick
    $app = Get-App $probe
    $window = @($app | Where-Object { $_.hasWindow })
    Add-Result -Id "AV1" -Title "The agent view of a note" -Expect "the window opens on the note's agent view" `
        -Status $(if ($window) { "pass" } else { "fail" }) -Shots @($shot) `
        -Observed "started on 'agent:$noteName'; app processes $($app.Count), with a window $($window.Count); read the screenshot: the note is drawn, a line above it says what is left out (the walk-through of calls that rules wrote) and stays while the note scrolls, and the toolbar offers no Edit"
    Stop-GuestApp
}

# A page must appear without any input. Start-GuestApp clicks the window to
# give it the focus, which hid this: here the app is started and left alone.
# With motion reduced, a page once stayed a lone "CodeLore" heading until the
# pointer moved.
foreach ($mode in "reduced", "system") {
    Test-Case "F2-$mode" "A page appears without input, motion $mode" "the health page is drawn with no input at all" {
        if ($starved -and $mode -eq "system") { throw "the guest is too busy to be driven with default motion (P1)" }
        Set-GuestMotion $mode
        Start-GuestExe -Exe "$guestTarget\codelore-app.exe" -Arguments $guestRepo, "health:"
        Hold-For 25 -Reason "F2: the app is started and left alone; a page that waits for input to draw shows only after this time"
        $shot = Shot "no-input-health-$mode"
        Add-Result -Id "F2-$mode" -Title "A page appears without input, motion $mode" -Expect "the health table is drawn" -Status note -Shots @($shot) `
            -Observed "started without the focus and given no input for 25 s; read the screenshot: a table of files is the page, a lone 'CodeLore' heading is the defect"
        Stop-GuestApp
    }
}
# Back to what the rest of the run uses.
Set-GuestMotion $(if ($starved) { "reduced" } else { "system" })

# ---------------------------------------------------------------- helpers for notices, recovery and the look
# Screenshots at a steady pace, for what shows only for a while: the banner
# while the backend is away, a toast for six seconds. The frames go to a
# folder of their own; the case keeps a contact sheet of them, four to a row.
# Returns the sheet's file name, or the folder's when ffmpeg is missing.
# With -Until, the burst ends -TailSec after the condition first holds (the
# event it is waiting to photograph has happened and has had its time on
# screen), and at the latest after -Seconds, as it always did.
# With -AfterFirst, the script block runs once, right after the first frame: what the burst is
# to photograph (a backend stopped, say) happens with the burst already running, so that the
# notice that lasts two seconds is on a frame and the contact sheet covers it too.
# The sheet is as wide as four frames, or fewer when there are fewer; the cells a last
# row leaves empty are gray, not black.
function Save-ShotBurst {
    param([Parameter(Mandatory)][string]$Name, [double]$Seconds = 30, [double]$Every = 2, [scriptblock]$Until, [double]$TailSec = 8, [scriptblock]$AfterFirst, [scriptblock]$OnHit)
    $script:shotCount += 1
    $base = "{0:d2}-{1}" -f $script:shotCount, $Name
    $folder = Join-Path $shots $base
    New-Item -ItemType Directory -Force $folder | Out-Null
    $deadline = (Get-Date).AddSeconds($Seconds * $Pace)
    $tailEnd = $null
    $count = 0
    # For the guide's pictures (Save-GuideBurstFrame): the frames, and the one taken just before
    # the event was seen.
    $script:BurstFrames = @()
    $script:BurstHit = -1
    do {
        $count += 1
        Save-Screenshot (Join-Path $folder ("frame-{0:d2}.png" -f $count)) | Out-Null
        $script:BurstFrames += (Join-Path $folder ("frame-{0:d2}.png" -f $count))
        if ($count -eq 1 -and $AfterFirst) { & $AfterFirst }
        if ($Until -and -not $tailEnd -and (& $Until)) {
            $tailEnd = (Get-Date).AddSeconds($TailSec * $Pace); $script:BurstHit = $count - 1
            if ($OnHit) { & $OnHit }
        }
        if ($tailEnd -and (Get-Date) -ge $tailEnd) { break }
        Start-Sleep -Milliseconds ([int]($Every * 1000))
    } while ((Get-Date) -lt $deadline)
    $ffmpeg = Find-Ffmpeg
    if (-not $ffmpeg) { return $base }
    $columns = [math]::Min($count, 4)
    $rows = [math]::Ceiling($count / $columns)
    & $ffmpeg -y -loglevel error -framerate 1 -i (Join-Path $folder "frame-%02d.png") -vf "scale=640:-1,tile=${columns}x${rows}:color=gray" -frames:v 1 (Join-Path $shots "$base.png") 2>&1 | Out-Null
    if (Test-Path (Join-Path $shots "$base.png")) { "$base.png" } else { $base }
}

# A burst for a motion's midway picture: the keys go in after the first frame, and the midway
# frame is the first one taken a second or more after them (the last frame if none was). Returns
# the burst's sheet (for -Shots) and the frame's full path. A single shot after the key can come
# seconds late: in the 0.9.1 rerun without a graphics card the host took 45 to 73 s over one
# picture, and MT2's "opening midway" showed the sidebar all the way back.
function Save-MidwayBurst {
    param([Parameter(Mandatory)][string]$Name, [Parameter(Mandatory)][string]$Keys, [double]$Seconds = 3)
    $script:midwayKeysAt = $null
    # The burst runs until a frame was saved a second or more after the keys (-Until, with no tail),
    # and at the latest -Seconds plus 15 later: a host that needs seconds for each frame (the
    # 0.11.0 pass: 2 frames in 3 s, the second too soon after the key) must not end it early.
    $sheet = Save-ShotBurst $Name -Seconds ($Seconds + 15) -Every 0.25 -TailSec 0 -AfterFirst {
        Send-Keys $Keys; $script:midwayKeysAt = Get-Date
    } -Until {
        $script:midwayKeysAt -and (Get-Item $script:BurstFrames[-1]).LastWriteTime -ge $script:midwayKeysAt.AddSeconds(1)
    }
    $frames = @($script:BurstFrames)
    $frame = @($frames | Where-Object { $script:midwayKeysAt -and (Get-Item $_).LastWriteTime -ge $script:midwayKeysAt.AddSeconds(1) }) | Select-Object -First 1
    if (-not $frame) { $frame = $frames[-1] }
    [pscustomobject]@{ Sheet = $sheet; Frame = $frame }
}

# The lines after a mark (Get-AppLogMark) that match a pattern (a regular
# expression without quotes).
function Get-AppLogSince {
    param([int]$Mark, [string]$Pattern = ".")
    $run = Invoke-GuestScript -InProcess -Script "@(Get-Content `"`$env:LOCALAPPDATA\$($script:DataFolder)\logs\app.log`" -ErrorAction SilentlyContinue) | Select-Object -Skip $Mark | Select-String -Pattern '$Pattern' | ForEach-Object { `$_.Line }"
    @($run.Output -split "`r?`n" | Where-Object { $_.Trim() })
}

# The backend that backend.json names: its pid, whether it runs and what its
# health route answers (0 for no answer). Null without a backend.json.
function Get-GuestBackendState {
    $run = Invoke-GuestScript -InProcess -TimeoutSec 60 -Script (@'
$file = Join-Path $env:LOCALAPPDATA '{{DATA}}\backend.json'
if (-not (Test-Path $file)) { 'backend=none'; return }
$json = Get-Content $file -Raw | ConvertFrom-Json
$alive = [bool](Get-Process -Id $json.pid -ErrorAction SilentlyContinue)
$health = 0
try { $health = [int](Invoke-WebRequest -UseBasicParsing -TimeoutSec 3 "$($json.url)/v1/health").StatusCode } catch { }
"backend=$($json.pid);$alive;$health"
'@).Replace('{{DATA}}', $script:DataFolder)
    if ($run.Output -match 'backend=(\d+);(True|False);(\d+)') {
        [pscustomobject]@{ Pid = [int]$Matches[1]; Alive = $Matches[2] -eq "True"; Health = [int]$Matches[3] }
    }
}

# Wait until a backend other than -Not answers its health route.
function Wait-NewBackend {
    param([int]$Not, [int]$TimeoutSec = 75)
    $deadline = (Get-Date).AddSeconds($TimeoutSec * $Pace)
    do {
        $state = Get-GuestBackendState
        if ($state -and $state.Pid -ne $Not -and $state.Alive -and $state.Health -eq 200) { return $state }
        Start-Sleep -Milliseconds 500
    } while ((Get-Date) -lt $deadline)
    $state
}

# Start a backend from outside the app, as a coding agent's session or a user
# at a terminal does: `codelore serve` as a program of its own on the desktop
# (Start-GuestExe), in a console without a window. Not from Invoke-GuestScript,
# which ends its task by force and the backend with it; not through the MCP
# bridge, which waits for a request before it connects. Returns the backend
# once it answers, or null.
function Start-GuestBackendOutside {
    $old = Get-GuestBackendState
    Start-GuestExe -Exe "C:\Windows\System32\conhost.exe" -Arguments "--headless", "$guestTarget\codelore.exe", "serve" -WorkingDirectory $guestRepo
    Wait-NewBackend -Not $(if ($old -and $old.Alive) { -1 } else { 0 }) -TimeoutSec 60
}

# End the backend the way a crash would: no request, no clean-up.
function Stop-GuestBackend {
    Invoke-GuestScript -Script "Get-Process $($script:CliProgram) -ErrorAction SilentlyContinue | Stop-Process -Force" | Out-Null
    Wait-ScreenSettled -TimeoutSec 1
}

# Where a point of the app's window is on the guest's screen: X and Y are in
# the app's own pixels from the top left of the client area (the title bar is
# its top 34), as the layout in main.rs gives them.
function Get-AppPoint {
    param([Parameter(Mandatory)]$Info, [double]$X, [double]$Y)
    @(($Info.Left + [int]($X * $Info.Scale)), ($Info.Top + [int]($Y * $Info.Scale)))
}

# The app's layout on a repository page, in its own pixels from the top left
# of the client area (main.rs): a 34 high title bar, a 280 wide sidebar, then
# the toolbar, the tab bar (44) and the page; the details pane is 260 wide.
# Everything here is placed from the left, so it holds for any window width,
# except a negative X, which counts from the right edge. Read off screenshots
# of the release's window (2026-11-25).
$layout = @{
    neutral     = @(600, 17)    # the middle of the title bar: hovers nothing
    sidebarRow  = @(124, 248)   # Core > Overview, a sidebar row that is not open
    sidebarRow2 = @(124, 560)   # Operations > Build and Test, with the window at 992x688
    homeIcon    = @(333, 61)    # the toolbar's Home icon button
    recentIcon  = @(397, 61)    # the toolbar's Open recent icon button, after Back
    searchField = @(464, 61)    # the toolbar's search field, just after its icon (a click on the icon does not focus it)
    tab         = @(330, 112)   # the first tab
    tab2        = @(440, 112)   # the second tab, when the first is 'Wiki map' (it ends near 370)
    noteLink    = @(354, 540)   # the link 'cl-core' of _HOME, with the window at 992x688
    detailsBlank = @(-130, 600) # empty space in the details pane of _HOME, below its source list
    reviewAll   = @(311, 158)   # the review queue's header checkbox (select all)
    reviewRow3  = @(388, 304)   # the queue's third row, its label
    approve     = @(620, 157)   # "Approve N" / "Approve and write", its left part
    reject      = @(762, 157)   # "Reject" beside "Approve and write"
    # 0.6.0. The outline's fourth entry in the details pane of a module note (Agents Off Module:
    # "Items"); the entries are 36 px apart, the first at 355. Read off 33-view-note.png of
    # report\vm-rig-full-1 (2026-11-27, window 1536x820 at (32,12)): the text of "Items" is at
    # screen (1356,475), so 212 px left of the client area's right edge and 463 below its top.
    # The first entry's height depends on the lines of the note's summary above the outline.
    outlineItems = @(-205, 463)
    # The wiki map's third outline entry, "Operations" (32-view-wiki-map.png of the same run: its
    # text at screen (1392,392)): 176 px left of the right edge, 380 down.
    outlineOperations = @(-176, 380)
    # The first row of the toolbar's Open recent menu, under its button (recentIcon). Checked on
    # 161-open-recent-menu.png of report\vm-test-2026-12-11-0.9.0-gpu (window 992x688 at (16,12)):
    # the row spans screen x 414 to 754 at y 100 to 136, its name at (454,118).
    recentRow1  = @(440, 108)
}
function Get-LayoutPoint {
    param([Parameter(Mandatory)]$Info, [Parameter(Mandatory)][string]$Name)
    $x, $y = $layout[$Name]
    if ($x -lt 0) { $x = $Info.Width / $Info.Scale + $x }
    # 0.9.0: a negative Y counts from the bottom edge, as a negative X from the right (the end of a scrolled page).
    if ($y -lt 0) { $y = $Info.Height / $Info.Scale + $y }
    Get-AppPoint -Info $Info -X $x -Y $y
}

# ---------------------------------------------------------------- BG1 and HV1, the look
# The background graph is drawn behind the glass, beside the page; off, the
# glass shows the plain backdrop. Settings > Appearance > Background graph
# writes backdrop.txt; the case writes it, then starts the app again.
Test-Case "BG1" "The background graph, on and off" "with the graph on the window shows notes and links behind the glass; off it does not; neither keeps the processors busy" {
    Invoke-GuestScript -Script "Remove-Item `"`$env:APPDATA\CodeLore\backdrop.txt`" -ErrorAction SilentlyContinue" | Out-Null
    Start-GuestApp -Arguments $guestRepo, "_HOME"
    Wait-AppPage -TimeoutSec 15
    Hold-For 1.5 -Reason "the page's entrance animation"
    Move-Pointer -X ($appWindow.Left + 400) -Y ($appWindow.Top + 17)
    Wait-ScreenSettled -TimeoutSec 3
    $onShot = Shot "background-graph-on"
    $onLoad = Get-GuestProcessorLoad -Seconds 15
    Stop-GuestApp
    Invoke-GuestScript -Script "Set-Content `"`$env:APPDATA\CodeLore\backdrop.txt`" 'off' -NoNewline" | Out-Null
    Start-GuestApp -Arguments $guestRepo, "_HOME"
    Wait-AppPage -TimeoutSec 15
    Hold-For 1.5 -Reason "the page's entrance animation"
    Move-Pointer -X ($appWindow.Left + 400) -Y ($appWindow.Top + 17)
    Wait-ScreenSettled -TimeoutSec 3
    $offShot = Shot "background-graph-off"
    $offLoad = Get-GuestProcessorLoad -Seconds 15
    Stop-GuestApp
    Invoke-GuestScript -Script "Remove-Item `"`$env:APPDATA\CodeLore\backdrop.txt`" -ErrorAction SilentlyContinue" | Out-Null
    $change = Get-ImageChange (Join-Path $shots $onShot) (Join-Path $shots $offShot)
    $idle = if ($null -ne $idleLoad) { $idleLoad } else { 10 }
    # The graph is faint by design (soft dots and lines behind the glass): on
    # a software adapter, where it stands still, about one percent of the
    # window changes.
    $ok = $change -ge 0.005 -and $onLoad -le $idle + 15 -and $offLoad -le $idle + 15
    Add-Result -Id "BG1" -Title "The background graph, on and off" -Expect "the two pictures differ where the graph is; the guest's processors stay near idle both ways" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($onShot, $offShot) `
        -Observed "share of the window that changed between graph on and off: $([math]::Round($change * 100, 1)) percent; the guest's processors over 15 s: $onLoad percent with the graph, $offLoad percent without ($idle before the app started); read the first screenshot: dots and lines behind the glass beside the page; the second: none"
}

# 0.8.0: with the sidebar and the details pane both open the page's gutters
# are narrow, and the graph went out there; a zoomed window had none at all.
# It is now drawn in a narrow gutter and, held back for the text, behind the
# two panes (backdrop.rs, glass.rs). The window is 992 wide, as in HV1.
Test-Case "BG2" "The background graph in a narrow window" "at 992x688 with both panes open the graph still shows: the pictures with and without it differ" {
    $taken = @{}
    try {
        foreach ($state in "on", "off") {
            $set = if ($state -eq "off") { "Set-Content `"`$env:APPDATA\CodeLore\backdrop.txt`" 'off' -NoNewline" } else { "Remove-Item `"`$env:APPDATA\CodeLore\backdrop.txt`" -ErrorAction SilentlyContinue" }
            Invoke-GuestScript -Script $set | Out-Null
            Start-GuestApp -Arguments $guestRepo, "_HOME"
            Wait-AppPage -TimeoutSec 15
            Hold-For 1.5 -Reason "the page's entrance animation"
            $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
            if (-not $info) { throw "the app has no window" }
            Move-Pointer -X ($info.Left + 400) -Y ($info.Top + 17)
            Wait-ScreenSettled -TimeoutSec 3
            $taken[$state] = Shot "narrow-graph-$state"
            Stop-GuestApp
        }
    } finally {
        Invoke-GuestScript -Script "Remove-Item `"`$env:APPDATA\CodeLore\backdrop.txt`" -ErrorAction SilentlyContinue" | Out-Null
    }
    $change = Get-ImageChange (Join-Path $shots $taken.on) (Join-Path $shots $taken.off)
    Add-Result -Id "BG2" -Title "The background graph in a narrow window" -Expect "the two pictures differ where the graph is" `
        -Status $(if ($change -ge 0.003) { "pass" } else { "fail" }) -Shots @($taken.on, $taken.off) `
        -Observed "window 992x688 on the wiki map: $([math]::Round($change * 100, 1)) percent of the screen changed between graph on and off; read the first screenshot: the sidebar and the details pane are both open, dots and links show in the narrow strips beside the page and faintly behind the two panes, and no text is harder to read for them; the second: none"
}

# Forget which sidebar folders are open (sidebar_tree.rs keeps them per repository in
# sidebar_folders-<repo id>.txt), so that the sidebar starts as on a first run: a case that opened a
# note in the cl-core folder left it open, and the layout points below it then hit other rows
# (HV1 and TT1 Ctrl+clicked 'Error' for 'Build and Test' in 0.9.1's second pass).
function Reset-GuestSidebarFolders {
    Invoke-GuestScript -Script 'Remove-Item (Join-Path $env:APPDATA ''CodeLore\sidebar_folders-*.txt'') -ErrorAction SilentlyContinue' | Out-Null
}

# Hover, press and selection, made clearly visible in 0.4.0, are judged by eye
# from these pictures: each is taken after the pointer has rested a second.
Test-Case "HV1" "Hover, press and selection" "a hovered row, button, tab and link each look different from at rest; a pressed row fills, with the press's ripple over it; the open note's row is marked" {
    Reset-GuestSidebarFolders
    Start-GuestApp -Arguments $guestRepo, "_HOME"
    Wait-AppPage -TimeoutSec 15
    Hold-For 1.5 -Reason "the page's entrance animation"
    # The same window on both checkpoints' screens (1024x768 and 1600x900),
    # so that the note's text wraps alike and the link is where it was measured.
    $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
    if (-not $info) { throw "the app has no window" }
    Wait-ScreenSettled -TimeoutSec 3
    # A second tab, and back to the first: the open tab shows no hover, so
    # the pointer must rest on one that is not open. Ctrl+click on Operations
    # > Build and Test opens and shows it; a click on the first tab shows
    # _HOME again. (Until 0.8.1 the start's click on the title bar left a text
    # selection open, and the note's text was shown selected once the pointer
    # passed over it; a click on empty space stood here to end it. Z1 holds
    # the fix.)
    $x, $y = Get-LayoutPoint -Info $info -Name "sidebarRow2"
    Send-Click -X $x -Y $y -Hold "ctrl"; Wait-ScreenSettled -TimeoutSec 3
    $x, $y = Get-LayoutPoint -Info $info -Name "tab"
    Send-RestedClick -X $x -Y $y
    Wait-ScreenSettled -TimeoutSec 3
    $taken = @()
    foreach ($target in "neutral", "sidebarRow", "homeIcon", "recentIcon", "tab2", "noteLink") {
        $x, $y = Get-LayoutPoint -Info $info -Name $target
        Move-Pointer -X $x -Y $y
        Hold-For 1.2 -Reason "HV1: the pointer rests on the control before its picture (hover)"
        $taken += Shot "hover-$target"
    }
    $pressed = "not taken"
    $x, $y = Get-LayoutPoint -Info $info -Name "sidebarRow"
    Move-Pointer -X $x -Y $y
    Hold-For 1.2 -Reason "HV1: the pointer rests on the row before the button goes down"
    try {
        Set-MouseButton -Down $true
        Hold-For 0.4 -Reason "HV1: the button is held a moment before the picture (pressed)"
        $taken += Shot "press-sidebarRow"
        $pressed = "taken"
    } catch {
        $pressed = "the VM's mouse could not hold its button: $($_.Exception.Message)"
    } finally {
        try { Set-MouseButton -Down $false } catch { }
    }
    Hold-For 1.5 -Reason "HV1: the open row's mark settles after the button is let go"
    $taken += Shot "selected-row"
    Stop-GuestApp
    Add-Result -Id "HV1" -Title "Hover, press and selection" -Expect "each hovered control differs from the first picture; the pressed row fills, with the press's ripple over it; the open note's row carries the bar" -Status note -Shots $taken `
        -Observed "window placed at 992x688; pointer rested 1.2 s on: the title bar (rest), a sidebar row, the Home icon, the Open recent icon, the second tab (Build and Test, opened by a Ctrl+click and not the one shown) and the link 'cl-core' of _HOME; the row held down: $pressed; read the screenshots: the row fills and shifts right with its icon grown, the Home and Open recent icons grow and brighten, the second tab tints, the link gets a solid underline; the pressed row fills darker; in the last the row of the note opened by the press has a glowing bar at its left edge"
}

# ---------------------------------------------------------------- TB1, CH1 and WT1, a narrow window (0.5.0)
# In a window about 1000 px wide, or at 125% zoom, the toolbar ran past the
# window's right edge, the search hint was cut ("Searcl"), the Code health
# Score column wrapped its head over the file path, and the title bar named
# the last repository on Home. The window is placed as in HV1, at 992x688,
# which fits both checkpoints' screens.
function Set-GuestZoom {
    param([string]$Percent)
    if ($Percent -eq "100") {
        Invoke-GuestScript -Script "Remove-Item `"`$env:APPDATA\CodeLore\zoom.txt`" -ErrorAction SilentlyContinue" | Out-Null
    } else {
        Invoke-GuestScript -Script "New-Item -ItemType Directory -Force `"`$env:APPDATA\CodeLore`" | Out-Null; Set-Content `"`$env:APPDATA\CodeLore\zoom.txt`" '$Percent' -NoNewline" | Out-Null
    }
}
function Show-NarrowWindow {
    param([string[]]$Arguments, [string]$Name)
    Start-GuestApp -Arguments $Arguments
    Wait-AppPage -TimeoutSec 12
    Hold-For 1.5 -Reason "the page's entrance animation"
    $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
    if (-not $info) { throw "the app has no window" }
    Wait-ScreenSettled -TimeoutSec 3
    Shot $Name
}

Test-Case "TB1" "The toolbar in a narrow window" "at 100% and 125% zoom every toolbar control is inside the window, and the search field keeps its magnifier" {
    $taken = @()
    try {
        foreach ($zoom in "100", "125") {
            Stop-GuestApp
            Set-GuestZoom $zoom
            $taken += Show-NarrowWindow -Arguments $guestRepo, "_HOME" -Name "toolbar-narrow-$zoom"
        }
    } finally {
        Stop-GuestApp
        Set-GuestZoom "100"
    }
    Add-Result -Id "TB1" -Title "The toolbar in a narrow window" -Expect "every toolbar control inside the window at 100% and 125%; labels give way to icons first" -Status note -Shots $taken `
        -Observed "window placed at 992x688 on _HOME, at 100% and at 125% zoom (zoom.txt); read the screenshots: the toolbar ends before the details pane; at this width the toolbar has already shrunk its buttons to icons, by design, so Sync is an icon (not a word) beside Review and To explain, which show their icon and count; at 125% Agent view, Edit, Ctrl+K and Sync are icons too, Review and To explain show their icon and count; the search field shows its magnifier and a whole hint or none, never a cut one"
}

Test-Case "CH1" "Code health in a narrow window" "the Score column's head stays on one line and its label does not overlap the file path" {
    Stop-GuestApp
    $shot = Show-NarrowWindow -Arguments $guestRepo, "health:" -Name "health-narrow"
    Stop-GuestApp
    Add-Result -Id "CH1" -Title "Code health in a narrow window" -Expect "the Score head on one line; each score's bar and number clear of the path" -Status note -Shots @($shot) `
        -Observed "window placed at 992x688 on health:; read the screenshot: the table's head reads 'Score' on one line, and every row's bar and number end before the next column's file path"
}

# PL1: the command palette lists only the whole rows that fit the window (0.11.0 hunt: at 960x600 the palette's
# frame ran past the window's bottom and its last row, "Choose theme", was cut). The rig has no helper that
# finds a palette's frame in a picture (Get-ChangedBounds would also see the backdrop's dimming), so the
# pictures are read by eye.
Test-Case "PL1" "The palette fits a small window" "at 960x600 the palette's frame ends above the window's bottom edge and its last row is whole, with an empty query and after typing 'theme'" {
    Stop-GuestApp
    $taken = @()
    try {
        Start-GuestApp -Arguments $guestRepo, "_HOME"
        Wait-AppPage -TimeoutSec 15
        Hold-For 1.5 -Reason "the page's entrance animation"
        $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 960 -Height 600
        if (-not $info) { throw "the app has no window" }
        Wait-ScreenSettled -TimeoutSec 3
        Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
        $taken += Shot "palette-small-empty"
        Send-Text "theme"; Wait-ScreenSettled -TimeoutSec 2
        $taken += Shot "palette-small-theme"
        Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 2
    } finally {
        Stop-GuestApp
    }
    Add-Result -Id "PL1" -Title "The palette fits a small window" -Expect "at 960x600 the palette's frame and its bottom border end inside the window and its last row is whole (not cut)" -Status note -Shots $taken `
        -Observed "window placed at 960x600 on _HOME; Ctrl+K with an empty query (picture 1), then 'theme' typed (picture 2), then Escape; read the screenshots: the palette's frame and its bottom border end above the window's bottom edge, the rows are whole (none cut, 'Choose theme' included when it is listed), and the list holds fewer rows rather than a cut one"
}

Test-Case "WT1" "The window title on Home" "a note of the repository shows 'CodeLore — cl-core' in the title bar, Home shows 'CodeLore' alone" {
    Stop-GuestApp
    $noteShot = Show-NarrowWindow -Arguments $guestRepo, "_HOME" -Name "title-note"
    Stop-GuestApp
    # Not $home: PowerShell's $HOME is read-only, whatever the case.
    $homeShot = Show-NarrowWindow -Arguments $guestRepo, "home:" -Name "title-home"
    Stop-GuestApp
    Add-Result -Id "WT1" -Title "The window title on Home" -Expect "the note's title bar names cl-core; Home's names no repository" -Status note -Shots @($noteShot, $homeShot) `
        -Observed "started on _HOME, then on home: with cl-core open behind it; the title is drawn by the app (Windows keeps 'CodeLore' as the window text either way), so it is read off the screenshots: the first title bar reads 'CodeLore — cl-core', the second 'CodeLore'"
}

# ---------------------------------------------------------------- TT1, tab tools (0.5.0)
# A right-clicked sidebar row once kept a strong fill for good: the press gave
# it keyboard focus. Now a right-click opens a menu (Open in new tab, Copy
# note path) and marks the row only while the menu is open. A tab has a menu
# too (Close, Close others, to the right, to the left, all, Reveal in sidebar,
# Copy note path); middle-click closes a tab; Ctrl+click or middle-click opens
# a note in a new tab. Settings > Appearance > Tabs writes tabs.txt ("off":
# no strip, one view) and new_tab.txt ("on": every note in a tab of its own).
# The window is placed as in HV1, so the layout points hold.
function Show-TabWindow {
    Start-GuestApp -Arguments $guestRepo, "_HOME"
    Wait-AppPage -TimeoutSec 15
    Hold-For 1.5 -Reason "the page's entrance animation"
    $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
    if (-not $info) { throw "the app has no window" }
    Wait-ScreenSettled -TimeoutSec 3
    $info
}
function Set-GuestTabPref {
    param([Parameter(Mandatory)][string]$Name, [string]$Value)
    $file = "`$env:APPDATA\CodeLore\$Name.txt"
    if ($Value) {
        Invoke-GuestScript -Script "New-Item -ItemType Directory -Force (Split-Path $file) | Out-Null; Set-Content $file '$Value' -NoNewline" | Out-Null
    } else {
        Invoke-GuestScript -Script "Remove-Item $file -ErrorAction SilentlyContinue" | Out-Null
    }
}

# The link 'cl-core' of _HOME is [[01-Core/cl-core/_index|cl-core/]]: a vault
# path without .md, as Obsidian writes it. Until 0.5.0 the backend did not
# find it ("not found: note '01-Core/cl-core/_index'", query.rs find_entry).
Test-Case "LK1" "A link by folder path" "a click on the link 'cl-core' of _HOME opens the cl-core folder's map" {
    Stop-GuestApp
    $info = Show-TabWindow
    # As in HV1: after the start's click on the title bar, the pointer's way
    # to the link selected the page's text, and the click on the link only
    # ended that selection (the first run, 2026-11-26). A click on empty
    # space first leaves nothing to select.
    $bx, $by = Get-LayoutPoint -Info $info -Name "detailsBlank"
    Send-RestedClick -X $bx -Y $by
    Wait-ScreenSettled -TimeoutSec 1
    $x, $y = Get-LayoutPoint -Info $info -Name "noteLink"
    Send-RestedClick -X $x -Y $y
    Wait-ScreenSettled -TimeoutSec 4
    $shot = Shot "link-folder-map"
    Stop-GuestApp
    Add-Result -Id "LK1" -Title "A link by folder path" -Expect "the cl-core folder's map opens; no 'not found' banner" -Status note -Shots @($shot) `
        -Observed "window placed at 992x688 on _HOME; clicked the link 'cl-core' ([[01-Core/cl-core/_index|cl-core/]]); read the screenshot: the page shows the map of cl-core (its notes listed, the tab named 'Overview', the title of the folder's map), and no red 'not found: note' banner"
}

Test-Case "TT1" "Tab tools" "right-click menus on a sidebar note and a tab; the row's mark goes when its menu closes; Ctrl+click and middle-click open new tabs; Close others leaves one; tabs off hides the strip; new tabs on opens every note in its own tab" {
    $taken = @()
    try {
        Stop-GuestApp
        Set-GuestTabPref "tabs"; Set-GuestTabPref "new_tab"
        Reset-GuestSidebarFolders
        $info = Show-TabWindow
        $x, $y = Get-LayoutPoint -Info $info -Name "sidebarRow"
        Send-Click -X $x -Y $y -Button right; Wait-ScreenSettled -TimeoutSec 2
        $taken += Shot "tabs-sidebar-menu"
        Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 1
        $nx, $ny = Get-LayoutPoint -Info $info -Name "neutral"
        Move-Pointer -X $nx -Y $ny; Wait-ScreenSettled -TimeoutSec 2
        $taken += Shot "tabs-sidebar-menu-closed"
        # A Ctrl+click on Operations > Build and Test, then a middle-click on
        # Core > Overview: two new tabs, the last one shown. (The link
        # 'cl-core' of _HOME is LK1's.)
        $lx, $ly = Get-LayoutPoint -Info $info -Name "sidebarRow2"
        Send-Click -X $lx -Y $ly -Hold "ctrl"; Wait-ScreenSettled -TimeoutSec 3
        Send-Click -X $x -Y $y -Button middle; Wait-ScreenSettled -TimeoutSec 3
        Move-Pointer -X $nx -Y $ny; Wait-ScreenSettled -TimeoutSec 1
        $taken += Shot "tabs-three-open"
        $tx, $ty = Get-LayoutPoint -Info $info -Name "tab"
        Send-Click -X $tx -Y $ty -Button right; Wait-ScreenSettled -TimeoutSec 2
        $taken += Shot "tabs-tab-menu"
        # The menu's second row: Close others.
        Send-Keys "down"; Wait-ScreenSettled -TimeoutSec 1
        Send-Keys "enter"; Wait-ScreenSettled -TimeoutSec 3
        Move-Pointer -X $nx -Y $ny; Wait-ScreenSettled -TimeoutSec 1
        $taken += Shot "tabs-closed-others"
        Stop-GuestApp

        Set-GuestTabPref "tabs" "off"
        $info = Show-TabWindow
        Send-Click -X $lx -Y $ly -Hold "ctrl"; Wait-ScreenSettled -TimeoutSec 3
        Move-Pointer -X $nx -Y $ny; Wait-ScreenSettled -TimeoutSec 1
        $taken += Shot "tabs-off"
        Stop-GuestApp
        Set-GuestTabPref "tabs"

        Set-GuestTabPref "new_tab" "on"
        $info = Show-TabWindow
        Send-Click -X $x -Y $y; Wait-ScreenSettled -TimeoutSec 3
        Send-Click -X $lx -Y $ly; Wait-ScreenSettled -TimeoutSec 3
        Move-Pointer -X $nx -Y $ny; Wait-ScreenSettled -TimeoutSec 1
        $taken += Shot "tabs-new-tab-on"
        Stop-GuestApp
        Start-GuestApp -Arguments $guestRepo, "settings:appearance"
        Wait-AppPage -TimeoutSec 12
        Hold-For 1.5 -Reason "the page's entrance animation"
        # The Tabs card is under Zoom, below the fold of a window this size, and the Sidebar and
        # Startup cards under it fill the window at the page's end, where the card's first switch is
        # out of the picture (0.10.0's pass without a card). The wheel goes to the end and three
        # notches back: a notch is 60 pixels at 100 percent, and the whole card is then in view.
        $settings = Get-GuestWindowInfo "codelore-app"
        if ($settings) {
            Move-Pointer -X ($settings.Left + [int]($settings.Width / 2)) -Y ($settings.Top + [int]($settings.Height / 2))
            Wait-ScreenSettled -TimeoutSec 1
            Send-Scroll -12; Wait-ScreenSettled -TimeoutSec 3
            Send-Scroll 3; Wait-ScreenSettled -TimeoutSec 3
        }
        $taken += Shot "tabs-settings"
    } finally {
        Stop-GuestApp
        Set-GuestTabPref "tabs"; Set-GuestTabPref "new_tab"
    }
    Add-Result -Id "TT1" -Title "Tab tools" -Expect "both menus open at the pointer; no row keeps a mark after its menu closes; three tabs, then one; no strip with tabs off; a tab per note with new tabs on" -Status note -Shots $taken `
        -Observed "window placed at 992x688 on _HOME. Right-clicked Core > Overview, Escape, pointer to the title bar; Ctrl+clicked Operations > Build and Test, middle-clicked Core > Overview; right-clicked the first tab, Down, Enter; then tabs.txt = off and a Ctrl+click on Build and Test; then new_tab.txt = on and clicks on Core > Overview and Build and Test; both files removed after. Read the screenshots: (1) a menu at the pointer with 'Open in new tab' and 'Copy note path', the row tinted; (2) no menu and no row filled except the open note's; (3) three tabs: Wiki map, Build and Test, Overview, the last selected; (4) a menu under the first tab: Close, Close others, Close to the right, Close all, Reveal in sidebar, Copy note path; (5) one tab, Wiki map; (6) no tab strip, the page shows Build and Test; (7) three tabs: Wiki map, Overview, Build and Test; (8) Settings > Appearance, scrolled to its Tabs card, whole in the picture: 'Tabs' on and 'Open notes in a new tab' on, as new_tab.txt still says here"
}

# ---------------------------------------------------------------- AC1, how many notes a session explains (0.5.0)
# Settings > Repositories > Auto explaining > "Notes per session" writes
# auto-explain-count.txt in the data folder: a number or "all"; missing
# means 20. The session-start hook orders one note-writer per 20 notes, all
# at once (briefing.rs, launch_order). The hook is run here as Claude Code
# runs it, with the host's JSON on stdin, so it needs no login.
Test-Case "AC1" "Notes per session" "the dropdown shows the saved count; the hook orders one note-writer per 20 notes of min(count, waiting), 20 when no count is saved" {
    $readWaiting = @'
$id = Get-RepoId 'cl-core'
$waiting = (Invoke-Backend GET "/v1/repos/$id/explanations?all=true" | ConvertFrom-Json).waiting
"waiting=$([int]$waiting.behind + [int]$waiting.unexplained)"
'@
    if (-not (Get-GuestBackendState | Where-Object { $_.Health -eq 200 })) { Start-GuestBackendOutside | Out-Null }
    $counted = Invoke-GuestBackendScript -Script $readWaiting
    if ($counted.Output -notmatch "waiting=(\d+)") { throw "could not count the waiting notes: $($counted.Output)" }
    $waiting = [int]$Matches[1]
    if ($waiting -eq 0) { throw "no note of cl-core waits, so no count can be judged" }
    $switchBefore = (Invoke-GuestScript -Script "if (Test-Path `"`$env:LOCALAPPDATA\CodeLore\auto-explain.txt`") { (Get-Content `"`$env:LOCALAPPDATA\CodeLore\auto-explain.txt`" -Raw).Trim() } else { '(none)' }").Output.Trim()
    $shot = $null
    try {
        # The dropdown is hidden while the switch is off.
        Invoke-GuestScript -Script "New-Item -ItemType Directory -Force `"`$env:LOCALAPPDATA\CodeLore`" | Out-Null; Set-Content `"`$env:LOCALAPPDATA\CodeLore\auto-explain.txt`" 'on' -NoNewline; Set-Content `"`$env:LOCALAPPDATA\CodeLore\auto-explain-count.txt`" '50' -NoNewline" | Out-Null
        Stop-GuestApp
        Start-GuestApp -Arguments $guestRepo, "settings:repositories"
        Wait-AppPage -TimeoutSec 12
        Hold-For 1.5 -Reason "the page's entrance animation"
        $shot = Shot "notes-per-session"
        Stop-GuestApp
        $run = Invoke-GuestScript -TimeoutSec 300 -Script (@'
Set-Location '{{REPO}}'
$file = "$env:LOCALAPPDATA\CodeLore\auto-explain-count.txt"
foreach ($count in '5', '50', 'all', 'none') {
    if ($count -eq 'none') { Remove-Item $file -ErrorAction SilentlyContinue } else { Set-Content $file $count -NoNewline }
    $text = (('{"source":"startup"}' | & '{{EXE}}' hook session-start) -join ' ') -replace '\s+', ' '
    $order = if ($text -match 'The user turned on auto explaining: (.*?) Do not write') { $Matches[1] } else { '(no order)' }
    "order ${count}: $order"
}
Remove-Item $file -ErrorAction SilentlyContinue
'@).Replace("{{REPO}}", $guestRepo).Replace("{{EXE}}", "$guestTarget\codelore.exe")
    } finally {
        Invoke-GuestScript -Script "Remove-Item `"`$env:LOCALAPPDATA\CodeLore\auto-explain-count.txt`" -ErrorAction SilentlyContinue" | Out-Null
        if ($switchBefore -eq "(none)") {
            Invoke-GuestScript -Script "Remove-Item `"`$env:LOCALAPPDATA\CodeLore\auto-explain.txt`" -ErrorAction SilentlyContinue" | Out-Null
        } else {
            Invoke-GuestScript -Script "Set-Content `"`$env:LOCALAPPDATA\CodeLore\auto-explain.txt`" '$switchBefore' -NoNewline" | Out-Null
        }
    }
    # What briefing.rs says for n notes: one agent up to 20, else one per 20.
    $expected = { param([int]$n)
        $agents = [math]::Ceiling($n / 20)
        if ($agents -le 1) { "agent in the background to explain up to $n waiting notes" } else { "launch $agents ``codelore:note-writer`` agents" }
    }
    $checks = foreach ($case in @(@("5", 5), @("50", 50), @("all", $waiting), @("none", 20))) {
        $name, $limit = $case
        $want = & $expected ([math]::Min([int]$limit, $waiting))
        $line = @($run.Output -split "`n" | Where-Object { $_ -like "order ${name}: *" })[0]
        [pscustomobject]@{ Name = $name; Want = $want; Ok = [bool]($line -and $line.Contains($want)) }
    }
    $failed = @($checks | Where-Object { -not $_.Ok })
    Add-Result -Id "AC1" -Title "Notes per session" -Expect "the dropdown reads 50; orders for 5, 50, all and no file match one note-writer per 20 notes of min(count, $waiting waiting)" `
        -Status $(if ($failed.Count -eq 0) { "pass" } else { "fail" }) -Shots @($shot) -Output $run.Output `
        -Observed "$waiting notes of cl-core wait; expected in the order: $(($checks | ForEach-Object { "$($_.Name) -> '$($_.Want)' $(if ($_.Ok) { 'found' } else { 'MISSING' })" }) -join '; '); the switch is back to '$switchBefore' and the count file is gone; read the screenshot: Settings > Repositories shows the switch on and 'Notes per session' set to 50 under it"
}

# ---------------------------------------------------------------- RC1, NW1 and RC2, the backend lost and found
# The app asks its backend for its status every five seconds. Two silent
# polls mean it is lost: a banner says so, and the app starts a new backend
# itself. When it answers, a toast says "Reconnected", or, with the window
# hidden, a Windows notification (connection.rs, main.rs take_attempt).
Test-Case "RC1" "The backend ends while the window is open" "a banner says so, the app starts a new backend by itself, and a toast says 'Reconnected'" {
    Start-GuestApp -Arguments $guestRepo, "_HOME"
    Wait-AppPage -TimeoutSec 20
    Hold-For 1.5 -Reason "the page's entrance animation"
    $before = Get-GuestBackendState
    if (-not $before) { throw "no backend.json while the app is open" }
    $mark = Get-AppLogMark
    # The banner stays for about two seconds, until the first try to reach a backend
    # succeeds. The burst is already running when the backend is stopped, one frame
    # about each second, so that a frame has the banner (0.9.1: the picture taken after the
    # log line came about seven seconds late). The frame just before the one that saw
    # "toast backend" is the last with the banner up.
    $sheet = Save-ShotBurst "backend-lost-and-back" -Seconds 40 -Every 0.4 -TailSec 3 -Until { [bool](Get-AppLogSince $mark "toast backend") } -AfterFirst { Stop-GuestBackend }
    $after = Wait-NewBackend -Not $before.Pid
    $lines = Get-AppLogSince $mark "toast|Windows notification|backend"
    $toast = [bool]($lines | Where-Object { $_ -match "toast backend" })
    $probe = Get-Probe "backend-back" -Quick
    $shot = Shot "backend-back"
    $ok = $after -and $after.Pid -ne $before.Pid -and $after.Health -eq 200 -and $toast -and (Get-App $probe).Count -eq 1 -and (Get-Registered $probe | Where-Object { $_.name -eq "cl-core" })
    Add-Result -Id "RC1" -Title "The backend ends while the window is open" -Expect "a new backend answers; the log says 'toast backend'; the app still shows cl-core" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($sheet, $shot) -Output ($lines -join "`n") `
        -Observed "backend $($before.Pid) ended by force; then backend $($after.Pid) alive $($after.Alive), health $($after.Health); the app's log: toast 'backend' $toast; app processes $((Get-App $probe).Count); read the contact sheet (a frame about each 2 s): the toast 'Reconnected' at the bottom right, and before it the banner 'Backend not reachable, reconnecting…' above the page when a frame caught the two seconds it is up (with -GuideShots, reconnect-banner-held shows it held)"
    # The guide's picture: the banner is up for only about two seconds, and a frame of
    # the burst missed it in 0.9.1 (the burst stalled). With codelore.exe held away, as
    # RC2 does, the app's tries to start a backend fail and the banner stays for the shot.
    if ($GuideShots -and $ok) {
        $held = "$guestTarget\codelore.exe.vmhold"
        Invoke-GuestScript -Script "Rename-Item -LiteralPath '$guestTarget\codelore.exe' -NewName 'codelore.exe.vmhold'" | Out-Null
        try {
            $lostMark = Get-AppLogMark
            Stop-GuestBackend
            $lost = Wait-AppLog -Pattern "the backend stopped answering" -TimeoutSec 30 -Since $lostMark -What "line saying the backend stopped answering"
            if ($lost) {
                Hold-For 1 -Reason "the banner's entrance animation"
                $banner = Shot "reconnect-banner-held"
                Save-GuideShot -Name "reconnect-banner.png" -Frame (Join-Path $shots $banner)
            } else {
                $guideLog.Add("not taken: reconnect-banner.png (the app's log did not say the backend stopped answering)")
            }
        } finally {
            Invoke-GuestScript -Script "if (Test-Path -LiteralPath '$held') { Rename-Item -LiteralPath '$held' -NewName 'codelore.exe' }" | Out-Null
        }
        # A loss gets one try to start a backend, and the program was away for it; after
        # that the app only looks for one (connection.rs, full_left). A new start gives NW1
        # an app with a backend of its own: in 0.9.1's third pass NW1 began with none.
        Stop-GuestApp
    }
}

# The same with the window closed to the tray: the notice goes to Windows. It
# is clicked in the notification centre (Win+N), as a user who missed it does;
# the click brings the window back in front.
Test-Case "NW1" "A Windows notification while the window is hidden" "the backend is lost and found with the window in the tray: a Windows notification 'Reconnected'; a click on it in the notification centre shows the window in front" {
    if (-not (Get-GuestWindowInfo "codelore-app")) { Start-GuestApp -Arguments $guestRepo, "_HOME"; Wait-AppPage -TimeoutSec 15; Hold-For 1.5 -Reason "the page's entrance animation" }
    [void](Show-GuestWindow -ProcessName "codelore-app")
    Send-Keys "alt+f4"
    Wait-ScreenSettled -TimeoutSec 4
    $before = Get-GuestBackendState
    $mark = Get-AppLogMark
    Stop-GuestBackend
    $after = Wait-NewBackend -Not $before.Pid
    [void](Wait-AppLog -Pattern "Windows notification backend" -Since $mark -TimeoutSec 3 -What "the app sends the Windows notification")
    $lines = Get-AppLogSince $mark "toast|Windows notification|notification was clicked"
    $sent = [bool]($lines | Where-Object { $_ -match "Windows notification backend" })
    # The notification centre closes as soon as another program starts, and
    # every question to the guest starts one: it cannot be read through UI
    # Automation. Its newest card is at a fixed place from the screen's top
    # right corner (the panel's header, then the app's name, then the card),
    # so it is photographed and clicked there; the app's log says whether the
    # click reached it.
    Send-Keys "win+n"
    Wait-ScreenSettled -TimeoutSec 4 -MinSec 1.6 -What "the notification centre opens"
    $centre = Shot "notification-centre"
    $screen = Get-GuestScreenSize
    Send-RestedClick -X ($screen.Width - 181) -Y 150
    [void](Wait-AppLog -Pattern "notification was clicked" -Since $mark -TimeoutSec 5 -What "the app logs the click on its notification")
    $clicked = [bool](Get-AppLogSince $mark "notification was clicked")
    $info = Get-GuestWindowInfo "codelore-app"
    $shot = Shot "after-notification-click"
    # The notification centre stays open when the click missed the card.
    if (-not $clicked) { Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 1 }
    $status = if (-not $sent) { "fail" } elseif (-not $clicked) { "note" } elseif ($info -and $info.Foreground -and -not $info.Minimized) { "pass" } else { "fail" }
    Add-Result -Id "NW1" -Title "A Windows notification while the window is hidden" -Expect "the log says 'Windows notification backend'; a click on the notification in the notification centre reaches the app and shows the window in front" `
        -Status $status -Shots @($centre, $shot) -Output ($lines -join "`n") `
        -Observed "backend $($before.Pid) ended with the window in the tray; new backend $($after.Pid) health $($after.Health); the app sent a Windows notification: $sent; Win+N, click on the newest card at ($($screen.Width - 181),150): the app's log says it was clicked: $clicked; window $(if ($info) { "on screen, in front $($info.Foreground)" } else { 'not on screen' })$(if (-not $clicked) { '; the click did not reach the app (not verified by the rig): read the notification centre screenshot, which must show CodeLore and Reconnected' })"
    Stop-GuestApp
}

# A start when no backend can start (its program is held away for the start):
# the app shows its offline page and goes on looking. A backend that another
# program starts later, here `codelore serve` as a coding agent's session or a terminal does,
# is found and taken, with a toast "Connected".
Test-Case "RC2" "A start with no backend, then one appears" "the offline page; then a backend started outside the app is taken by itself, with a toast 'Connected'" {
    Stop-GuestApp
    Stop-GuestBackend
    $held = "$guestTarget\codelore.exe.vmhold"
    Invoke-GuestScript -Script "Rename-Item -LiteralPath '$guestTarget\codelore.exe' -NewName 'codelore.exe.vmhold'" | Out-Null
    try {
        Start-GuestApp -Arguments $guestRepo, "_HOME"
        Wait-AppPage -TimeoutSec 20
        Hold-For 1.5 -Reason "the page's entrance animation"
        $offline = Shot "offline-page"
        if ($GuideShots) { Save-GuideShot -Name "offline-page.png" -Frame (Join-Path $shots $offline) }
        $mark = Get-AppLogMark
    } finally {
        Invoke-GuestScript -Script "if (Test-Path -LiteralPath '$held') { Rename-Item -LiteralPath '$held' -NewName 'codelore.exe' }" | Out-Null
    }
    $started = Start-GuestBackendOutside
    $sheet = Save-ShotBurst "backend-appears" -Seconds 40 -Every 2 -Until { [bool](Get-AppLogSince $mark "toast backend") }
    $state = Get-GuestBackendState
    $lines = Get-AppLogSince $mark "toast|backend"
    $toast = [bool]($lines | Where-Object { $_ -match "toast backend" })
    $probe = Get-Probe "backend-found" -Quick
    $shot = Shot "backend-found"
    $ok = $state -and $state.Alive -and $state.Health -eq 200 -and $toast -and (Get-App $probe).Count -eq 1
    Add-Result -Id "RC2" -Title "A start with no backend, then one appears" -Expect "the offline page; the log says 'toast backend' once the bridge's backend answers" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($offline, $sheet, $shot) -Output ($lines -join "`n") `
        -Observed "codelore.exe held away for the start; codelore serve started outside the app brought up backend $(if ($started) { "$($started.Pid), health $($started.Health)" } else { 'none' }); afterwards backend $($state.Pid) alive $($state.Alive), health $($state.Health); the app's log: toast 'backend' $toast; read the first screenshot: 'The backend is not reachable.' with 'Try again'; the contact sheet: the page comes back and the toast 'Connected' shows"
    Stop-GuestApp
}

# ---------------------------------------------------------------- BK1 to BK5, WS1 and RB5, one backend, and a busy one
# The backend (`codelore serve`) is one for each data directory (backend.lock: a second serve exits with
# status 3). The app waits for a backend that is alive and does not answer: a banner "Backend busy, waiting
# for it to answer…" and "Backend busy" in the tray, and it polls it less often. A backend that stays busy
# for 180 s is hung: the app stops it and starts another, in that order. Quit stops every backend the app
# started. NtSuspendProcess (guest\suspend.ps1) stands in for a starved machine: the process lives, its
# port stays open and nothing is answered.

# The guest's clock, for telling a line of the app's log written after an action from an older one
# (a count of lines, which Wait-AppLog uses, is no proof after the app has restarted its log).
function Get-GuestUtcNow {
    $run = Invoke-GuestScript -InProcess -TimeoutSec 60 -Script '[DateTime]::UtcNow.ToString("o")'
    [DateTimeOffset]::Parse($run.Output.Trim())
}

# The processes `codelore serve` of the guest, the backends: their process ids, sorted.
function Get-GuestServe {
    $run = Invoke-GuestScript -TimeoutSec 60 -Script (@'
$serve = @(Get-CimInstance Win32_Process -Filter "Name = '{{CLI}}.exe'" -ErrorAction SilentlyContinue |
        Where-Object { $_.CommandLine -match '\sserve(\s|$)' } | ForEach-Object { $_.ProcessId } | Sort-Object)
"serve=$($serve -join ',')"
'@).Replace('{{CLI}}', $script:CliProgram)
    # Empty output is a script that did not run, never "no backend".
    if ($run.Output -notmatch '(?m)^serve=([\d,]*)') { throw "could not list the backends of the guest: $($run.Output) $($run.Stderr)" }
    @($Matches[1] -split ',' | Where-Object { $_ } | ForEach-Object { [int]$_ })
}

# Hold the backend with this process id (guest\suspend.ps1, started detached): -Seconds at least, and with
# -WithRelease until Set-GuestSuspendRelease, at most -MaxSeconds; -TailSeconds more of sampling after it
# was put back or has ended. Returns where its log and release file are in the guest.
function Start-GuestSuspend {
    param(
        [Parameter(Mandatory)][int]$ProcessId, [Parameter(Mandatory)][string]$Name, [double]$Seconds = 10,
        [switch]$WithRelease, [double]$MaxSeconds = 0, [double]$TailSeconds = 0
    )
    Copy-ToGuest -Path (Join-Path $PSScriptRoot "guest\suspend.ps1") -GuestDirectory $script:Vm.GuestDir
    $held = [pscustomobject]@{ Log = "$($script:Vm.GuestDir)\suspend-$Name.log"; Release = "$($script:Vm.GuestDir)\suspend-$Name.release" }
    Invoke-GuestScript -Script "Remove-Item -LiteralPath '$($held.Log)', '$($held.Release)' -Force -ErrorAction SilentlyContinue" | Out-Null
    $arguments = @("--headless", $powershell, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "$($script:Vm.GuestDir)\suspend.ps1",
        "-ProcessId", "$ProcessId", "-Seconds", "$Seconds", "-TailSeconds", "$TailSeconds", "-Log", $held.Log)
    if ($WithRelease) { $arguments += @("-UntilFile", $held.Release, "-MaxSeconds", "$MaxSeconds") }
    Start-GuestExe -Exe "C:\Windows\System32\conhost.exe" -Arguments $arguments
    $held
}
function Set-GuestSuspendRelease {
    param($Held)
    Invoke-GuestScript -Script "Set-Content -LiteralPath '$($Held.Release)' -Value 'release'" | Out-Null
}
# The text of the helper's log.
function Read-GuestSuspendLog {
    param($Held)
    (Invoke-GuestScript -Script "Get-Content -LiteralPath '$($Held.Log)' -ErrorAction SilentlyContinue").Output
}

# A guest with no backend and no app, then the app on cl-core and the backend it starts itself (so that
# the app, and not a case, owns it). Returns the backend's state.
function Start-BackendCase {
    Stop-GuestApp
    Stop-GuestBackend
    [void](Wait-Until -What "no backend is left" -TimeoutSec 20 -IntervalMs 500 { @(Get-GuestServe).Count -eq 0 })
    Start-GuestApp -Arguments $guestRepo, "_HOME"
    Wait-AppPage -TimeoutSec 25
    Hold-For 1.5 -Reason "the page's entrance animation"
    $state = Wait-NewBackend -Not 0 -TimeoutSec 60
    if (-not $state -or $state.Health -ne 200) { throw "the app started no backend that answers" }
    $state
}

# What the helper's samples (guest\suspend.ps1: "<time> sample serve=<pids>", a line every half second
# while it holds the backend and after) say about the backends of the guest, for -PreviousPackage:
# which backends other than the held one (-HeldPid) were ever alive, when the first of them was first
# seen (seconds after the first sample), how many backends were alive at once at most, in how many
# samples two or more were, and whether the held backend was still alive in the last sample (never
# stopped). Samples is 0 when the log holds none.
function Get-ServeEvidence {
    param([string]$Text, [Parameter(Mandatory)][int]$HeldPid)
    $lines = @($Text -split "`r?`n" | Where-Object { $_ -match "^\S+ sample serve=" })
    $others = [System.Collections.Generic.List[int]]::new()
    $firstAt = $null
    $firstSeen = -1
    $start = $null
    $most = 0
    $together = 0
    $heldLast = $false
    for ($i = 0; $i -lt $lines.Count; $i++) {
        $stamp = ($lines[$i] -split " ", 2)[0]
        $when = try { [DateTimeOffset]::Parse($stamp, [System.Globalization.CultureInfo]::InvariantCulture) } catch { $null }
        if ($i -eq 0) { $start = $when }
        $listed = @(($lines[$i] -replace "^\S+ sample serve=", "").Trim() -split "," | Where-Object { $_ } | ForEach-Object { [int]$_ })
        $most = [math]::Max($most, $listed.Count)
        if ($listed.Count -ge 2) { $together += 1 }
        foreach ($listedPid in $listed) {
            if ($listedPid -ne $HeldPid -and -not $others.Contains($listedPid)) {
                $others.Add($listedPid)
                if ($firstSeen -lt 0) { $firstSeen = $i; if ($when -and $start) { $firstAt = [math]::Round(($when - $start).TotalSeconds, 1) } }
            }
        }
        $heldLast = $listed -contains $HeldPid
    }
    [pscustomobject]@{ Samples = $lines.Count; Others = @($others); FirstSample = $firstSeen; FirstAtSec = $firstAt; MostAtOnce = $most; TwoOrMore = $together; HeldInLast = $heldLast }
}

Test-Case "BK1" "A busy backend is waited for, not replaced" "the backend is held for 10 s: the banner 'Backend busy, waiting for it to answer…' over the page and 'Backend busy' in the tray; then the same backend, the only codelore serve, answers again and the app works" {
    $before = Start-BackendCase
    $serves = @(Get-GuestServe)
    $mark = Get-AppLogMark
    # Held for 10 s at least, and until the app has shown the banner (its polls come every five seconds and
    # wait for an answer first), 90 s at most (the tray check below needs up to 20 s of it; far below the 180 s after which the app replaces a backend).
    $sheet = Save-ShotBurst "backend-busy" -Seconds 45 -Every 1 -TailSec 3 -Until { [bool](Get-AppLogSince $mark "the backend is busy") } -AfterFirst {
        $script:bk1Held = Start-GuestSuspend -ProcessId $before.Pid -Name "bk1" -Seconds 10 -WithRelease -MaxSeconds 90
    }
    $held = $script:bk1Held
    # The tray's tooltip while the backend is still held, read as TR1 reads it (Get-GuestTrayIcons, which
    # looks in the taskbar and then in the flyout of hidden icons): the pre-pass read it with -Like "*"
    # inside a try that turned any failure into "no icons", found none, and passed on that. Now the tooltip
    # is waited for (the app sets it with its next poll), a failure to read is kept, and a tooltip that
    # never says 'Backend busy' fails the case.
    $script:bk1Icons = @()
    $script:bk1Tip = ""
    $script:bk1TrayError = ""
    [void](Wait-Until -What "the tray tooltip says Backend busy while the backend is held" -TimeoutSec 20 -IntervalMs 1000 {
            try {
                $script:bk1Icons = @(Get-GuestTrayIcons)
                $script:bk1Tip = (@($script:bk1Icons | ForEach-Object { $_.Name }) -join " | ")
            } catch { $script:bk1TrayError = $_.Exception.Message }
            $script:bk1Tip -like "*Backend busy*"
        })
    $icons = @($script:bk1Icons)
    $tooltip = $script:bk1Tip
    Set-GuestSuspendRelease $held
    $released = Wait-Until -What "the helper has put the backend back" -TimeoutSec 60 -IntervalMs 1000 { (Read-GuestSuspendLog $held) -match "released" }
    $answers = Wait-AppLog -Pattern "the backend answers again" -Since $mark -TimeoutSec 90 -What "the app sees the backend answer again"
    Hold-For 1.5 -Reason "the banner leaves with an animation"
    $shot = Shot "backend-busy-over"
    $after = Get-GuestBackendState
    $serves2 = @(Get-GuestServe)
    $probe = Get-Probe "bk1-after" -Quick
    $lines = Get-AppLogSince $mark "busy|answers again|stopped answering|replaced|reconnect|toast backend"
    $busy = [bool]($lines | Where-Object { $_ -match "the backend is busy" })
    $replaced = @($lines | Where-Object { $_ -match "stopped answering|which was replaced" })
    $problems = @()
    if ($serves.Count -ne 1) { $problems += "$($serves.Count) backends before the hold" }
    if (-not $busy) { $problems += "the app's log never said the backend is busy" }
    if (-not $released) { $problems += "the helper did not report the backend put back" }
    if (-not $answers) { $problems += "the app's log never said the backend answers again" }
    if ($replaced) { $problems += "the app treated the busy backend as lost or replaced it: $($replaced -join ' | ')" }
    if (-not $after -or $after.Pid -ne $before.Pid -or $after.Health -ne 200) { $problems += "backend after: $(if ($after) { "$($after.Pid), health $($after.Health)" } else { 'none' }), before $($before.Pid)" }
    if ($serves2.Count -ne 1 -or $serves2[0] -ne $before.Pid) { $problems += "backends after the hold: $($serves2 -join ',') (expected only $($before.Pid))" }
    if ((Get-App $probe).Count -ne 1) { $problems += "app processes: $((Get-App $probe).Count)" }
    if (-not (Get-Registered $probe | Where-Object { $_.name -eq "cl-core" })) { $problems += "cl-core is no longer registered" }
    if ($icons.Count -eq 0) { $problems += "no CodeLore tray icon was found while the backend was held$(if ($script:bk1TrayError) { " (reading the tray failed: $($script:bk1TrayError))" })" }
    elseif ($tooltip -notlike "*Backend busy*") { $problems += "the tray's tooltip while the backend was held, 20 s of looking: '$tooltip'" }
    $helperLog = Read-GuestSuspendLog $held
    # -PreviousPackage: why the case fails on the previous release. The banner and the tray text are not
    # in 0.10.0 and prove nothing about the bug; what proves it is what the sampler saw while the
    # backend was held: a second backend started (the app took the busy one for lost), and the first was
    # never stopped, so two were alive at once. A line of its own, judged on that alone.
    $previousNote = ""
    if ($PreviousPackage) {
        $evidence = Get-ServeEvidence -Text $helperLog -HeldPid $before.Pid
        $secondStarted = $evidence.Others.Count -gt 0
        $bugText = if ($evidence.Samples -eq 0) { "the helper's log holds no sample of the backends, so nothing can be said" }
        else { "while backend $($before.Pid) was held ($($evidence.Samples) samples, about half a second apart) $(if ($secondStarted) { "a second backend started: $($evidence.Others -join ', '), first seen $($evidence.FirstAtSec) s into the hold" } else { 'no other backend started' }); at most $($evidence.MostAtOnce) backends alive at once, $($evidence.TwoOrMore) samples with two or more; the held backend $($before.Pid) was $(if ($evidence.HeldInLast) { 'still alive in the last sample, never stopped' } else { 'not in the last sample' }); after the release the guest's backends were: $(if ($serves2) { $serves2 -join ', ' } else { 'none' })" }
        Add-Result -Id "BK1-backends" -Title "A busy backend is not answered with a second backend" -Expect "the busy backend is the only backend at every sample while it is held (0.10.0 started a second one and never stopped the first)" `
            -Status $(if ($evidence.Samples -gt 0 -and -not $secondStarted -and $serves2.Count -eq 1 -and $serves2[0] -eq $before.Pid) { "pass" } else { "fail" }) -Output $helperLog `
            -Observed "PREVIOUS PACKAGE, a failure is expected: $bugText"
        $previousNote = "PREVIOUS PACKAGE, a failure is expected (the banner and the tray text below are not in that release; the bug itself is the line BK1-backends): "
    }
    Add-Result -Id "BK1" -Title "A busy backend is waited for, not replaced" -Expect "held for at least 10 s: the log says 'the backend is busy' and later 'the backend answers again'; the tray's tooltip says 'Backend busy'; backend $($before.Pid) is still the only $($script:CliProgram) serve and answers; no replacement" `
        -Status $(if ($problems) { "fail" } else { "pass" }) -Shots @($sheet, $shot) -Output ($helperLog + "`n--- app.log`n" + ($lines -join "`n")).Trim() `
        -Observed "${previousNote}backend $($before.Pid) held with NtSuspendProcess: log 'busy' $busy, 'answers again' $([bool]$answers); tray tooltip while held: '$tooltip' ($($icons.Count) icons); after: backend $(if ($after) { "$($after.Pid) health $($after.Health)" } else { 'none' }), codelore serve processes $($serves2 -join ','), app processes $((Get-App $probe).Count); $(if ($problems) { $problems -join '; ' } else { 'waited for, kept' }); read the contact sheet (a frame a second): first the page of Home as usual, then, once the backend is held, the warning line 'Backend busy, waiting for it to answer…' above the page, and no 'Backend not reachable' line and no toast about a lost backend; the last picture is the page with no banner"
    Stop-GuestApp
}

# BK2: held for good (260 s: past the 180 s the app allows). The app stops the hung backend and then starts
# another. A sampler in the guest lists the backends every half second: from the first sample that names the
# new one, the old must be gone (the sample of that moment may name both), and never two again after it.
Test-Case "BK2" "A backend that hangs for good is replaced, one at a time" "held for 260 s the backend is stopped by the app and another starts; at no sample after the new one's first are two backends alive; one codelore serve is left" {
    $before = Start-BackendCase
    $serves = @(Get-GuestServe)
    $mark = Get-AppLogMark
    $script:bk2Held = $null
    # The burst must outlast the hold (260 s) in case nothing replaces the backend; when it does, the new
    # one answers at about 205 s and ends the burst.
    $sheet = Save-ShotBurst "backend-hung" -Seconds 300 -Every 15 -TailSec 6 -Until {
        $now = Get-GuestBackendState
        [bool]($now -and $now.Pid -ne $before.Pid -and $now.Alive -and $now.Health -eq 200)
    } -AfterFirst {
        $script:bk2Held = Start-GuestSuspend -ProcessId $before.Pid -Name "bk2" -Seconds 260 -TailSeconds 15
    }
    $held = $script:bk2Held
    $after = Wait-NewBackend -Not $before.Pid -TimeoutSec 60
    # The previous package never stops the old backend, and the burst above ends a few seconds in, when a second one answers: the helper then still has its 260 s and its tail to go.
    $done = Wait-Until -What "the helper has ended its sampling" -TimeoutSec $(if ($PreviousPackage) { 330 } else { 120 }) -IntervalMs 2000 { (Read-GuestSuspendLog $held) -match "(?m)\sdone\s*$" }
    $text = Read-GuestSuspendLog $held
    Hold-For 1.5 -Reason "the banner leaves with an animation"
    $shot = Shot "backend-replaced"
    $serves2 = @(Get-GuestServe)
    $probe = Get-Probe "bk2-after" -Quick
    $lines = Get-AppLogSince $mark "busy|answers again|stopped answering|replaced|reconnect|toast backend|backend"
    # The timeline: the backends of each sample.
    $samples = @($text -split "`r?`n" | Where-Object { $_ -match " sample serve=" } | ForEach-Object { ($_ -replace "^.* sample serve=", "").Trim() })
    $newPid = if ($after) { "$($after.Pid)" } else { "" }
    $first = -1
    for ($i = 0; $i -lt $samples.Count; $i++) { if (@($samples[$i] -split ",") -contains $newPid) { $first = $i; break } }
    $twoAfter = 0
    $oldAfter = 0
    if ($first -ge 0) {
        for ($i = $first + 1; $i -lt $samples.Count; $i++) {
            $set = @($samples[$i] -split "," | Where-Object { $_ })
            if ($set.Count -gt 1) { $twoAfter += 1 }
            if ($set -contains "$($before.Pid)") { $oldAfter += 1 }
        }
    }
    $together = if ($first -ge 0) { @($samples[$first] -split "," | Where-Object { $_ }).Count } else { 0 }
    $gone = [bool]($text -match "(?m)\sgone pid=$($before.Pid)\s*$")
    # When the app replaced the backend, in seconds of the hold: the helper's "suspended" line to its
    # "gone" line (it samples every half second). The app gives a backend that does not answer 180 s
    # (HANG_LIMIT) and polls a busy one at 5, 10, 20, then every 30 s, so the first poll past the limit
    # comes at about 203 s. Earlier is the bug BK1 guards (a busy backend replaced); never within the
    # 260 s hold is the bug of this case.
    $stampOf = {
        param($Line)
        $found = [regex]::Match($text, "(?m)^(\S+) " + $Line)
        if ($found.Success) { try { [DateTimeOffset]::Parse($found.Groups[1].Value, [System.Globalization.CultureInfo]::InvariantCulture) } catch { $null } } else { $null }
    }
    $heldAt = & $stampOf "suspended pid=$($before.Pid) status=0"
    $goneAt = & $stampOf "gone pid=$($before.Pid)\s*$"
    $replacedAfter = if ($heldAt -and $goneAt) { [math]::Round(($goneAt - $heldAt).TotalSeconds, 1) } else { $null }
    $problems = @()
    if ($serves.Count -ne 1) { $problems += "$($serves.Count) backends before the hold" }
    if (-not ($text -match "suspended pid=$($before.Pid) status=0")) { $problems += "the helper did not hold the backend: $(($text -split "`n" | Select-Object -First 3) -join ' | ')" }
    if (-not $after -or $after.Pid -eq $before.Pid -or $after.Health -ne 200) { $problems += "no new backend answered after the hang" }
    if ($first -lt 0) { $problems += "no sample names the new backend $newPid" }
    if ($twoAfter -gt 0) { $problems += "$twoAfter samples after the new backend's first still name two backends" }
    if ($oldAfter -gt 0) { $problems += "$oldAfter samples after the new backend's first still name the old one $($before.Pid)" }
    if (-not $gone) { $problems += "the old backend was not ended while it was held (the helper did not find it gone; the hold ended with: $((($text -split "`n" | Where-Object { $_ -match 'resumed pid=' }) -join ' ').Trim()))" }
    elseif ($null -eq $replacedAfter) { $problems += "the helper's log has no times to say when the backend was replaced" }
    elseif ($replacedAfter -lt 180) { $problems += "the backend was replaced $replacedAfter s into the hold, before the 180 s hang limit: a busy backend must be waited for (BK1)" }
    elseif ($replacedAfter -ge 260) { $problems += "the backend was replaced $replacedAfter s into the hold, not before it ended at 260 s" }
    if ($serves2.Count -ne 1 -or $serves2[0] -ne $(if ($after) { $after.Pid } else { 0 })) { $problems += "backends at the end: $($serves2 -join ',')" }
    if (-not ($lines | Where-Object { $_ -match "the backend stopped answering" })) { $problems += "the app's log never said the backend stopped answering" }
    if (-not ($lines | Where-Object { $_ -match "stopping the backend at .*, which was replaced" })) { $problems += "the app's log never said it stopped the replaced backend" }
    if ((Get-App $probe).Count -ne 1) { $problems += "app processes: $((Get-App $probe).Count)" }
    if (-not (Get-Registered $probe | Where-Object { $_.name -eq "cl-core" })) { $problems += "cl-core is no longer registered" }
    # -PreviousPackage: why the case fails on the previous release, from the sampler alone (the log lines
    # "stopped answering" and "which was replaced" are not in 0.10.0): a second backend started while
    # the first was held, and the first was never stopped, so two were alive at once, to the end.
    $previousNote = ""
    if ($PreviousPackage) {
        $evidence = Get-ServeEvidence -Text $text -HeldPid $before.Pid
        $secondStarted = $evidence.Others.Count -gt 0
        $bugText = if ($evidence.Samples -eq 0) { "the helper's log holds no sample of the backends, so nothing can be said" }
        else { "while backend $($before.Pid) was held for 260 s ($($evidence.Samples) samples, about half a second apart) $(if ($secondStarted) { "a second backend started: $($evidence.Others -join ', '), first seen $($evidence.FirstAtSec) s into the hold" } else { 'no other backend started' }); at most $($evidence.MostAtOnce) backends alive at once, $($evidence.TwoOrMore) samples with two or more; the helper $(if ($gone) { "found the held backend $($before.Pid) gone, stopped while held" } else { "never found the held backend $($before.Pid) gone: nothing stopped it" }); the held backend was $(if ($evidence.HeldInLast) { 'still alive in the last sample' } else { 'not in the last sample' }); the guest's backends at the end: $(if ($serves2) { $serves2 -join ', ' } else { 'none' })" }
        # The bug: two alive at once (a second one started and the first not stopped), judged on the samples
        # alone. The candidate ends the old one first: its samples never hold two after the new one's first.
        $bugged = $secondStarted -and ($evidence.HeldInLast -or -not $gone)
        Add-Result -Id "BK2-backends" -Title "A hung backend is stopped before another starts" -Expect "the hung backend is gone from the first sample that names the new one, and two backends are never alive again (0.10.0 started a second one and never stopped the first)" `
            -Status $(if ($evidence.Samples -gt 0 -and -not $bugged -and $secondStarted) { "pass" } else { "fail" }) -Output $text `
            -Observed "PREVIOUS PACKAGE, a failure is expected: $bugText"
        $previousNote = "PREVIOUS PACKAGE, a failure is expected (the log lines checked below are not in that release; the bug itself is the line BK2-backends): "
    }
    Add-Result -Id "BK2" -Title "A backend that hangs for good is replaced, one at a time" -Expect "backend $($before.Pid) held for 260 s: the old one is ended after at least 180 s of the hold (the app's hang limit; sooner is a busy backend replaced early) and before the hold ends, and the app logs that it stopped answering and that it stops the replaced backend; a new backend answers; from the first sample that names it the old one is gone and two are never alive again; one $($script:CliProgram) serve is left" `
        -Status $(if ($problems) { "fail" } else { "pass" }) -Shots @($sheet, $shot) -Output ($text + "`n--- app.log`n" + ($lines -join "`n")).Trim() `
        -Observed "${previousNote}backend $($before.Pid) held with NtSuspendProcess for 260 s; the old one ended $(if ($null -ne $replacedAfter) { "$replacedAfter s into the hold (allowed: 180 s or more, and before 260 s; the app's first poll past its 180 s limit is at about 203 s)" } else { 'never while held' }); new backend $(if ($after) { "$($after.Pid), health $($after.Health)" } else { 'none' }); $($samples.Count) samples, the new one first seen in sample $first (that sample names $together backends), samples after it with two backends: $twoAfter, with the old one: $oldAfter; the old one ended while held: $gone; backends at the end: $($serves2 -join ','); $(if ($problems) { $problems -join '; ' } else { 'replaced, one at a time' }); read the contact sheet (a frame each 15 s): the banner 'Backend busy, waiting for it to answer…' above the page from the first frames on, and in the last ones the page without it, on the same repository"
    Stop-GuestApp
}

# BK3: Quit, from the palette as a user does it, ends the app and every backend it started.
Test-Case "BK3" "Quit ends the backend the app started" "'Quit CodeLore' from the palette ends the app and its backend: no codelore serve process is left" {
    $before = Start-BackendCase
    $serves = @(Get-GuestServe)
    $mark = Get-AppLogMark
    # Start-GuestApp gave the window the keyboard focus, and the wait for the page and the backend (up to
    # 60 s) came after it. The pre-pass showed no palette after Ctrl+K and the case could not tell whether
    # something took the focus or the app ignored the key. So: who has the focus right before the key (no
    # click here to give it back: that would hide a focus that the app does not keep), a picture just
    # before and just after the key, and the verdict names which of the two it was.
    $fore = Get-GuestForeground
    $foreText = if ($fore) { "$($fore.Process) '$($fore.Title)'" } else { "no window" }
    $hadFocus = [bool]($fore -and $fore.Process -eq $script:AppProgram)
    $beforeKey = Shot "quit-before-ctrl-k"
    Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
    $opened = Shot "palette-open"
    $paletteChange = Get-ImageChange (Join-Path $shots $beforeKey) (Join-Path $shots $opened)
    $paletteShown = $paletteChange -ge 0.03
    $paletteText = "foreground before Ctrl+K: $foreText; Ctrl+K changed $([math]::Round($paletteChange * 100, 1)) percent of the window"
    if (-not $hadFocus -or -not $paletteShown) {
        $why = if (-not $hadFocus) { "the app's window did not have the keyboard focus: $foreText" } else { "the palette did not open" }
        Stop-GuestApp; Stop-GuestBackend
        Add-Result -Id "BK3" -Title "Quit ends the backend the app started" -Expect "the backend the app started ($($before.Pid)) and the app are gone after Quit; no codelore serve is left" `
            -Status fail -Shots @($beforeKey, $opened) -Output $paletteText `
            -Observed "backend $($before.Pid) started by the app; $paletteText; $why, so Quit was not tried; read the screenshots: 1 the app just before Ctrl+K, 2 the app just after it, with the palette's box over the page when it opened"
        return
    }
    Send-Text "quit codelore"; Wait-ScreenSettled -TimeoutSec 2
    $a = Shot "quit-in-palette"
    Send-Keys "enter"
    $left = Wait-GuestProcessGone -Name "codelore-app", "codelore" -TimeoutSec 60 -What "the app and its backend end after Quit"
    $serves2 = @(Get-GuestServe)
    $lines = Get-AppLogSince $mark "quitting|backend"
    if ($left) { Stop-GuestApp; Stop-GuestBackend }
    $problems = @()
    if ($serves.Count -ne 1) { $problems += "$($serves.Count) backends before Quit" }
    if ($null -eq $left) { $problems += "the guest did not answer the question about processes" } elseif ($left -ne 0) { $problems += "$left codelore processes were still running 60 s after Quit" }
    if ($serves2.Count -ne 0) { $problems += "codelore serve is left: $($serves2 -join ',')" }
    if (-not ($lines | Where-Object { $_ -match "quitting, as asked" })) { $problems += "the app's log never said it was quitting" }
    Add-Result -Id "BK3" -Title "Quit ends the backend the app started" -Expect "the backend the app started ($($before.Pid)) and the app are gone after Quit; no codelore serve is left" `
        -Status $(if ($problems) { "fail" } else { "pass" }) -Shots @($beforeKey, $opened, $a) -Output (($paletteText, ($lines -join "`n")) -join "`n") `
        -Observed "backend $($before.Pid) started by the app; $paletteText; palette 'quit codelore', Enter; processes left 60 s later: $left; codelore serve left: $($serves2 -join ',')$(if (-not $serves2) { 'none' }); $(if ($problems) { $problems -join '; ' } else { 'everything ended' }); read the screenshots: 1 the app just before Ctrl+K, 2 just after it with the palette's box over the page, 3 the palette typed 'quit codelore' with 'Quit CodeLore' as the first row"
}

# BK4: Quit while the backend is held (0.11.0 hunt: the app ended at once, logged "timed out waiting on
# app_will_quit", and left the backend, which was still alive a minute after the hold ended, with a
# backend.json that names it). BK3 holds only for a backend that answers. The app is quit from the tray menu
# as the hunt did it (TR5's keys: Up, Enter), and from the palette when the menu cannot be used. Once the
# hold ends, the held backend must be gone within 10 s: ended by the app while it was held ("gone" in the
# helper's log), or by itself when it is running again.
Test-Case "BK4" "Quit while the backend is held ends it" "the backend is held and the app is quit from the tray menu; no codelore-app and no codelore serve process is left within 10 s of the end of the hold" {
    $before = Start-BackendCase
    $mark = Get-AppLogMark
    $held = $null
    try {
        $held = Start-GuestSuspend -ProcessId $before.Pid -Name "bk4" -Seconds 10 -WithRelease -MaxSeconds 150
        $suspended = Wait-Until -What "the helper holds the backend" -TimeoutSec 30 -IntervalMs 1000 { (Read-GuestSuspendLog $held) -match "suspended pid=$($before.Pid) status=0" }
        $busy = Wait-AppLog -Pattern "the backend is busy" -Since $mark -TimeoutSec 45 -What "the app sees that the backend is busy"
        $banner = Shot "quit-held-banner"
        $via = "the tray menu"
        $menu = $null
        try {
            [void](Send-GuestTrayClick -Button right)
            Wait-ScreenSettled -TimeoutSec 2
            $menu = Shot "quit-held-tray-menu"
            # Up from a menu that has just opened is its last row, and that is Quit (TR5).
            Send-Keys "up", "enter"
        } catch { $via = "the palette (the tray icon could not be used: $($_.Exception.Message))" }
        $quit = if ($menu) { Wait-AppLog -Pattern "quitting, as asked" -Since $mark -TimeoutSec 10 -What "the app quits from the tray menu while the backend is held" }
        if (-not $quit) {
            if ($menu) { $via = "the palette (the tray menu's Quit left no 'quitting' line in the app's log)" }
            Send-Keys "esc"
            [void](Show-GuestWindow -ProcessName "codelore-app" -TimeoutSec 10)
            Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
            Send-Text "quit codelore"; Wait-ScreenSettled -TimeoutSec 2
            Send-Keys "enter"
            $quit = Wait-AppLog -Pattern "quitting, as asked" -Since $mark -TimeoutSec 10 -What "the app quits from the palette while the backend is held"
        }
        try { Send-Keys "esc"; Close-GuestTrayFlyout } catch { }
        $appLeft = Wait-GuestProcessGone -Name "codelore-app" -TimeoutSec 20 -What "the app ends after Quit while the backend is held"
        Set-GuestSuspendRelease $held
        $ended = Wait-Until -What "the helper has put the backend back or found it gone" -TimeoutSec 60 -IntervalMs 1000 { (Read-GuestSuspendLog $held) -match "(resumed|gone) pid=$($before.Pid)" }
        $stopped = Wait-Until -What "no codelore serve process is left within 10 s of the end of the hold" -TimeoutSec 10 -IntervalMs 500 { @(Get-GuestServe).Count -eq 0 }
        $serveLeft = @(Get-GuestServe)
        $state = Get-GuestBackendState
        $shot = Shot "quit-held-after"
        $helperLog = Read-GuestSuspendLog $held
        $lines = Get-AppLogSince $mark "busy|quitting|ERROR|WARN|backend"
        $problems = @()
        if (-not $suspended) { $problems += "the helper did not hold the backend: $((($helperLog -split "`n") | Select-Object -First 3) -join ' | ')" }
        if (-not $busy) { $problems += "the app never logged that the backend is busy, so Quit may not have met a held backend" }
        if (-not $quit) { $problems += "the app's log never said it was quitting, from the tray menu or from the palette" }
        if ($null -eq $appLeft) { $problems += "the guest did not answer the question about the app" } elseif ($appLeft -ne 0) { $problems += "codelore-app was still running 20 s after Quit" }
        if (-not $ended) { $problems += "the helper's log never said the backend was put back or gone" }
        if ($serveLeft.Count -gt 0) { $problems += "codelore serve $($serveLeft -join ', ') is still running 10 s after the hold ended and the app had quit (backend.json names $(if ($state) { "$($state.Pid), alive $($state.Alive)" } else { 'nothing' }))" }
        Add-Result -Id "BK4" -Title "Quit while the backend is held ends it" -Expect "backend $($before.Pid) held, the app quit: codelore-app is gone, and within 10 s of the end of the hold no codelore serve process is left (the held one ended while held or when it ran again)" `
            -Status $(if ($problems) { "fail" } else { "pass" }) -Shots @($banner, $(if ($menu) { $menu }), $shot | Where-Object { $_ }) -Output ($helperLog + "`n--- app.log`n" + ($lines -join "`n")).Trim() `
            -Observed "backend $($before.Pid) held with NtSuspendProcess (the app's log says busy: $([bool]$busy)); quit from $via, the log says quitting: $([bool]$quit); the app was gone after Quit: $($appLeft -eq 0); the hold ended: $([bool]$ended); codelore serve left 10 s later: $(if ($serveLeft) { $serveLeft -join ',' } else { 'none' }); $(if ($problems) { $problems -join '; ' } else { 'the app and the held backend both ended' }); read the screenshots: 1 the window with the warning line 'Backend busy, waiting for it to answer…' above the page, 2 the tray's menu above the taskbar with 'Quit' as its last row, 3 the desktop after the hold ended, with no CodeLore window"
    } finally {
        if ($held) { try { Set-GuestSuspendRelease $held } catch { } }
        Stop-GuestApp
        Stop-GuestBackend
    }
}

# BK5: after a held backend answers again, the graph that was asked for shows (0.11.0 hunt: Sync, then Open
# graph while the backend was held; when it answered, the page stayed on the Sync result and the graph never
# opened, with no message; only a second click on Open graph drew it). Sync is run from the palette, the
# same call as the toolbar's button, whose place depends on the window's width, and so is the graph. The app
# logs "page drawn: graph" when it draws it.
Test-Case "BK5" "The graph opens after a held backend answers again" "Sync wiki and then Open graph from the palette while the backend is held; within 20 s of the app seeing it answer again the app draws the graph page, and no other page replaces it" {
    $before = Start-BackendCase
    $mark = Get-AppLogMark
    $held = $null
    try {
        $held = Start-GuestSuspend -ProcessId $before.Pid -Name "bk5" -Seconds 10 -WithRelease -MaxSeconds 150
        $suspended = Wait-Until -What "the helper holds the backend" -TimeoutSec 30 -IntervalMs 1000 { (Read-GuestSuspendLog $held) -match "suspended pid=$($before.Pid) status=0" }
        $busy = Wait-AppLog -Pattern "the backend is busy" -Since $mark -TimeoutSec 45 -What "the app sees that the backend is busy"
        Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
        Send-Text "sync wiki"; Wait-ScreenSettled -TimeoutSec 2
        Send-Keys "enter"; Wait-ScreenSettled -TimeoutSec 3
        $syncing = Shot "graph-held-after-sync"
        Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
        $second = Shot "graph-held-palette"
        $paletteChange = Get-ImageChange (Join-Path $shots $syncing) (Join-Path $shots $second)
        Send-Text "open graph"; Wait-ScreenSettled -TimeoutSec 2
        Send-Keys "enter"; Wait-ScreenSettled -TimeoutSec 3
        $asked = Shot "graph-held-asked"
        Set-GuestSuspendRelease $held
        $answers = Wait-AppLog -Pattern "the backend answers again" -Since $mark -TimeoutSec 90 -What "the app sees the backend answer again"
        $drawn = Wait-AppLog -Pattern "page drawn: graph" -Since $mark -TimeoutSec 20 -What "the app draws the graph after the backend answers"
        Wait-ScreenStill -TimeoutSec 10 -MinSec 2 -QuietMs 1500 -What "the page after the backend answered has settled"
        $after = Shot "graph-after-held"
        $pages = @(Get-AppLogSince $mark "page drawn")
        $last = if ($pages) { $pages[-1] } else { "" }
        $lines = Get-AppLogSince $mark "busy|answers again|page drawn|ERROR|WARN"
        $problems = @()
        if (-not $suspended) { $problems += "the helper did not hold the backend" }
        if (-not $busy) { $problems += "the app never logged that the backend is busy" }
        if ($paletteChange -lt 0.03) { $problems += "Ctrl+K after the Sync left the window as it was ($([math]::Round($paletteChange * 100, 1)) percent changed): the palette did not open, so Open graph was not asked" }
        if (-not $answers) { $problems += "the app's log never said the backend answers again" }
        if (-not $drawn) { $problems += "the app drew no graph page within 20 s of the backend answering (the pages it drew: $(($pages | ForEach-Object { ($_ -replace '^.*page drawn: ', '') }) -join ', '))" }
        elseif ($last -notmatch "page drawn: graph") { $problems += "a page drawn after the graph replaced it: '$last'" }
        # Any answer of the backend ends the busy state: 'the backend answers again' comes before the graph is
        # drawn, or at most 2 s after it. Before the fix the banner stayed up to 30 s over the drawn graph. Each
        # log line starts with its UTC time (2026-11-13T20:03:13.123Z, cl-core logs.rs); without one the order of
        # the lines in the log decides.
        $gapText = "not measured"
        if ($answers -and $drawn) {
            $stamp = '^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d+Z'
            $timeOfAnswers = $null; $timeOfDrawn = $null
            if ("$answers" -match $stamp) { $timeOfAnswers = [datetimeoffset]::Parse($Matches[0], [cultureinfo]::InvariantCulture) }
            if ("$drawn" -match $stamp) { $timeOfDrawn = [datetimeoffset]::Parse($Matches[0], [cultureinfo]::InvariantCulture) }
            if ($timeOfAnswers -and $timeOfDrawn) {
                $late = ($timeOfAnswers - $timeOfDrawn).TotalSeconds
                $gapText = "$([math]::Round($late, 1)) s after the graph was drawn"
                if ($late -gt 2) { $problems += "the busy state ended $([math]::Round($late, 1)) s after the graph was drawn: the banner stayed over the page" }
            } else {
                $indexOfAnswers = [array]::IndexOf(@($lines), "$answers")
                $indexOfDrawn = [array]::IndexOf(@($lines), "$drawn")
                $gapText = "no time in the lines; answers again at line $indexOfAnswers, graph drawn at line $indexOfDrawn"
                if ($indexOfAnswers -ge 0 -and $indexOfDrawn -ge 0 -and $indexOfAnswers -gt $indexOfDrawn) { $problems += "the busy state ended after the graph was drawn: the banner stayed over the page" }
            }
        }
        Add-Result -Id "BK5" -Title "The graph opens after a held backend answers again" -Expect "backend $($before.Pid) held; Sync wiki, then Open graph, from the palette; within 20 s of 'the backend answers again' the app's log says 'page drawn: graph' and no later page replaces it; 'the backend answers again' comes before 'page drawn: graph' or at most 2 s after it (the busy state ends with the first answer, not 30 s later)" `
            -Status $(if ($problems) { "fail" } else { "pass" }) -Shots @($syncing, $second, $asked, $after) -Output ($lines -join "`n") `
            -Observed "backend $($before.Pid) held; the app's log says busy: $([bool]$busy), answers again: $([bool]$answers), graph drawn: $([bool]$drawn); 'answers again' was logged $gapText (a negative number: before the graph); the last page drawn: '$($last -replace '^.*page drawn: ', '')'; the second Ctrl+K changed $([math]::Round($paletteChange * 100, 1)) percent of the window; $(if ($problems) { $problems -join '; ' } else { 'the graph showed' }); read the screenshots: 1 after 'Sync wiki' ('Syncing wiki…' in the toolbar, the banner 'Backend busy…' above the page), 2 the palette's box over it, 3 after 'Open graph' ('Loading graph…'), 4 the page after the backend answered: the dependency graph with its nodes and names, not the Sync result"
    } finally {
        if ($held) { try { Set-GuestSuspendRelease $held } catch { } }
        Stop-GuestApp
    }
}

# WS1: the first window must fit the screen at 150 percent (0.11.0 hunt: on a 1600x900 screen at 150 percent
# the first window had its title bar above the screen's top edge and its foot under the taskbar). The app
# keeps no window size, so every start is a first one. The scaling is set in the registry as the hunt did and
# takes the guest's restart, and a second restart puts it back: this case costs the two. The start with Windows
# is taken off for the time, so that the restart starts no app, and put back after the second one without
# starting one. The window is read as W0 reads it, in the screen's own pixels.
Test-Case "WS1" "The first window fits a small screen at 150 percent" "at 150 percent display scaling the first window of the app, title bar included, is inside the part of the screen the taskbar leaves free" {
    Stop-GuestApp
    $scaleWas = $null
    $runWas = $null
    try {
        $read = Invoke-GuestScript -TimeoutSec 60 -Script @'
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$item = Get-ItemProperty -LiteralPath $key -Name CodeLore -ErrorAction SilentlyContinue
if ($item) { Remove-ItemProperty -LiteralPath $key -Name CodeLore; "run=" + $item.CodeLore } else { "run=none" }
'@
        if ((@($read.Output) -join "`n") -notmatch '(?m)^run=(.*)$') { throw "could not read the start with Windows of the guest: $($read.Output) $($read.Stderr)" }
        if ($Matches[1].Trim() -ne "none") { $runWas = $Matches[1].Trim() }
        $scaleWas = Set-GuestDisplayScale -Dpi 144
        Restart-Guest
        Wait-Guest -TimeoutSec 900
        Stop-GuestApp
        $search = Start-FromStartMenu
        $info = Get-GuestWindowInfo "codelore-app"
        if (-not $info) { throw "the app has no window" }
        $shot = Shot "window-at-150-percent"
        $dpi = [int]($info.Scale * 96)
        if ($dpi -lt 140) { throw "the guest's scaling is $dpi dpi after the restart, not 144: the case cannot test 150 percent" }
        # A window's unseen border may reach a few pixels past an edge (W0).
        $slack = [int](8 * $info.Scale)
        $inside = $info.Outer.Top -ge $info.Free.Top - $slack -and $info.Outer.Bottom -le $info.Free.Bottom + $slack -and
            $info.Outer.Left -ge $info.Free.Left - $slack -and $info.Outer.Right -le $info.Free.Right + $slack
        $window = "($($info.Outer.Left),$($info.Outer.Top)) to ($($info.Outer.Right),$($info.Outer.Bottom))"
        Add-Result -Id "WS1" -Title "The first window fits a small screen at 150 percent" -Expect "at 144 dpi the whole window is inside the free part of the screen, with 8 px of slack for its unseen border" `
            -Status $(if ($inside -and -not $info.Maximized) { "pass" } else { "fail" }) -Shots @($search, $shot) `
            -Observed "scaling $dpi dpi ($([int]($info.Scale * 100)) percent), screen $($info.Screen.Width)x$($info.Screen.Height) in pixels; free of the taskbar: ($($info.Free.Left),$($info.Free.Top)) to ($($info.Free.Right),$($info.Free.Bottom)); the window: $window, $(Format-Window $info); $(if ($inside) { 'inside' } else { "NOT inside: the title bar or the foot is out of the free part by more than $slack px" }); read the second screenshot: the whole window on the screen, its title bar with the minimize, maximize and close buttons at the top and its foot above the taskbar"
    } finally {
        try { Stop-GuestApp } catch { }
        $restart = $false
        if ($scaleWas) {
            try { Restore-GuestDisplayScale -Was $scaleWas; $restart = $true } catch { Write-Host "WS1: the display scaling could not be put back: $($_.Exception.Message)" }
        }
        if ($restart) {
            try { Restart-Guest; Wait-Guest -TimeoutSec 900; Stop-GuestApp } catch { Write-Host "WS1: the guest did not come back after putting the scaling back: $($_.Exception.Message)" }
        }
        if ($runWas) {
            try { Invoke-GuestScript -TimeoutSec 60 -Script "Set-ItemProperty -LiteralPath 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name CodeLore -Value '$($runWas -replace "'", "''")'" | Out-Null } catch { Write-Host "WS1: the start with Windows could not be put back: $($_.Exception.Message)" }
        }
    }
}

# RB5: the log level of the backend, named by the old variable. CODELORE_LOG is read first, then CODEWIKI_LOG
# (a user of the old version has it set in a profile or a service). With only CODEWIKI_LOG=debug the backend's
# log holds lines at Debug; without the variable it holds none, which is what makes the first count mean
# something.
function Get-GuestLogLevels {
    param([Parameter(Mandatory)][string]$Log, [Parameter(Mandatory)][DateTimeOffset]$Since)
    $run = Invoke-GuestScript -TimeoutSec 60 -Script (@'
$since = [DateTime]::Parse('{{SINCE}}', [System.Globalization.CultureInfo]::InvariantCulture, [System.Globalization.DateTimeStyles]::RoundtripKind)
$counts = @{}
foreach ($file in '{{LOG}}.old.log', '{{LOG}}.log') {
    $path = Join-Path $env:LOCALAPPDATA "CodeLore\logs\$file"
    if (-not (Test-Path -LiteralPath $path)) { continue }
    $stream = [System.IO.File]::Open($path, 'Open', 'Read', 'ReadWrite,Delete')
    $reader = New-Object System.IO.StreamReader($stream)
    $text = $reader.ReadToEnd()
    $reader.Dispose()
    foreach ($line in ($text -split "\r?\n")) {
        if ($line -match '^(\S+Z)\s+(ERROR|WARN|INFO|DEBUG|TRACE)\b') {
            if ([DateTime]::Parse($Matches[1], [System.Globalization.CultureInfo]::InvariantCulture, [System.Globalization.DateTimeStyles]::RoundtripKind) -ge $since) { $counts[$Matches[2]] += 1 }
        }
    }
}
"levels=" + (($counts.Keys | Sort-Object | ForEach-Object { "$($_):$($counts[$_])" }) -join ',')
'@).Replace('{{SINCE}}', $Since.UtcDateTime.ToString("o")).Replace('{{LOG}}', $Log)
    if ($run.Output -notmatch '(?m)^levels=(.*)$') { throw "could not read the $Log log: $($run.Output) $($run.Stderr)" }
    $levels = @{}
    foreach ($pair in @($Matches[1].Trim() -split ',' | Where-Object { $_ })) { $name, $number = $pair -split ':'; $levels[$name] = [int]$number }
    $levels
}

Test-Case "RB5" "CODEWIKI_LOG still sets the log level" "with only CODEWIKI_LOG=debug set, the backend's log holds Debug lines; with neither variable it holds none" {
    Stop-GuestApp
    Stop-GuestBackend
    $set = "[Environment]::SetEnvironmentVariable('CODEWIKI_LOG', 'debug', 'User'); [Environment]::SetEnvironmentVariable('CODELORE_LOG', `$null, 'User')"
    $unset = "[Environment]::SetEnvironmentVariable('CODEWIKI_LOG', `$null, 'User'); [Environment]::SetEnvironmentVariable('CODELORE_LOG', `$null, 'User')"
    try {
        # The variable set: an app and a backend started now carry it.
        Invoke-GuestScript -Script $set | Out-Null
        $since = Get-GuestUtcNow
        $debugged = Start-BackendCase
        $withVariable = Get-GuestLogLevels -Log "backend" -Since $since
        $appWith = Get-GuestLogLevels -Log "app" -Since $since
        Stop-GuestApp
        Stop-GuestBackend
        # And not set: the same start.
        Invoke-GuestScript -Script $unset | Out-Null
        $since = Get-GuestUtcNow
        $plain = Start-BackendCase
        $without = Get-GuestLogLevels -Log "backend" -Since $since
        $appWithout = Get-GuestLogLevels -Log "app" -Since $since
        $problems = @()
        if ([int]$withVariable["DEBUG"] -lt 1) { $problems += "the backend's log holds no Debug line with CODEWIKI_LOG=debug" }
        if ([int]$without["DEBUG"] -gt 0) { $problems += "the backend's log holds $($without['DEBUG']) Debug lines with no variable set" }
        Add-Result -Id "RB5" -Title "CODEWIKI_LOG still sets the log level" -Expect "CODEWIKI_LOG=debug, CODELORE_LOG not set: backend.log has Debug lines from the start; neither set: it has none" `
            -Status $(if ($problems) { "fail" } else { "pass" }) `
            -Output ("backend log with the variable: $(($withVariable.Keys | Sort-Object | ForEach-Object { "$_ $($withVariable[$_])" }) -join ', ')`nbackend log without: $(($without.Keys | Sort-Object | ForEach-Object { "$_ $($without[$_])" }) -join ', ')`napp log with: $(($appWith.Keys | Sort-Object | ForEach-Object { "$_ $($appWith[$_])" }) -join ', ')`napp log without: $(($appWithout.Keys | Sort-Object | ForEach-Object { "$_ $($appWithout[$_])" }) -join ', ')") `
            -Observed "user variable CODEWIKI_LOG=debug and no CODELORE_LOG: the app started backend $($debugged.Pid) and its log gained $([int]$withVariable['DEBUG']) Debug lines (the app's own log $([int]$appWith['DEBUG'])); with no variable, backend $($plain.Pid): $([int]$without['DEBUG']) Debug lines (the app's log $([int]$appWithout['DEBUG'])); $(if ($problems) { $problems -join '; ' } else { 'the old name is still read' })"
    } finally {
        Invoke-GuestScript -Script $unset | Out-Null
        Stop-GuestApp
        Stop-GuestBackend
    }
}

# ---------------------------------------------------------------- RV1, RV2 and SG1, reviews and search
# A note edited by hand is not rewritten when the code under it changes: the
# sync proposes the change instead (cl-vault lifecycle). Three such notes are
# made here, and a sync from outside the app (the backend's update route, as
# a coding agent's sync_wiki does) raises them while the app is open.
$reviewRepoId = $null
Test-Case "RV1" "New reviews arrive while the window is open" "three notes edited by hand, the code under them changed and a sync run from outside: the toast '3 new reviews in cl-core'" {
    Start-GuestApp -Arguments $guestRepo, "_HOME"
    Wait-AppPage -TimeoutSec 20
    Hold-For 1.5 -Reason "the page's entrance animation"
    # The toast is for reviews that are new to the app: it must have counted the ones
    # that wait before the sync adds more, and it asks the backend every five seconds.
    # The old fixed 15 s after the start gave it that time; the page line does not.
    Hold-For 8 -Reason "RV1: the app takes its first count of waiting reviews on a poll of its own, before the sync"
    $mark = Get-AppLogMark
    $run = Invoke-GuestBackendScript -TimeoutSec 600 -Script (@'
$id = Get-RepoId 'cl-core'
"repo: $id"
$repo = '{{REPO}}'
$notes = Invoke-Backend GET "/v1/repos/$id/notes" | ConvertFrom-Json
$all = @($notes)
$n = 0
foreach ($source in 'src/paths.rs', 'src/hash.rs', 'src/logs.rs') {
    $own = @($all | Where-Object { @($_.sources).Count -eq 1 -and @($_.sources)[0] -eq $source })
    if (-not $own) { "no note of its own for $source"; continue }
    $n += 1
    $note = $own[0]
    # A hand edit of the note, and a one-line change of wording in a doc comment of its source
    # (any change of the file marks the note behind): short, and the kind a person makes. They
    # are what the review's diff card shows (guide\review.png).
    Add-Content -LiteralPath (Join-Path $repo ('obsidian\' + ($note.path -replace '/', '\'))) -Value "`nReviewed by hand: the wording of this note is deliberate.`n"
    $file = Join-Path $repo ($source -replace '/', '\')
    $text = [IO.File]::ReadAllText($file)
    $changed = ([regex]'(?m)^(///[^\r\n]*[a-z])\.(?=\r?$)').Replace($text, '$1. Callers may rely on it.', 1)
    if ($changed -eq $text) { $changed = $text.TrimEnd() + "`n// Kept in step with the note.`n" }
    [IO.File]::WriteAllText($file, $changed, (New-Object System.Text.UTF8Encoding $false))
    "edited: $($note.path) for $source"
}
'update: ' + (Invoke-Backend POST "/v1/repos/$id/update" $null 600)
$deadline = (Get-Date).AddSeconds(180)
do {
    Start-Sleep -Seconds 3
    $status = Invoke-Backend GET '/v1/status' | ConvertFrom-Json
} while ($status.updating -and (Get-Date) -lt $deadline)
"pending: $($status.proposals.$id)"
'@).Replace('{{REPO}}', $guestRepo)
    $script:reviewRepoId = if ($run.Output -match "(?m)^repo: (\S+)") { $Matches[1] } else { $null }
    # The guide's picture is taken when the burst first sees the log line, once the screen stands
    # still: the toast rises into view after the line and stays six seconds. A burst frame missed
    # it twice (0.9.1's passes 4 and 5: the frames are three to four seconds apart).
    $onToast = if ($GuideShots) {
        { Wait-ScreenSettled -TimeoutSec 2; Save-GuideShot -Name "toast-new-reviews.png" -Info (Get-GuestWindowInfo "codelore-app") }
    } else { $null }
    $sheet = Save-ShotBurst "new-reviews" -Seconds 20 -Every 2 -Until { [bool](Get-AppLogSince $mark "toast review:") } -OnHit $onToast
    if ($GuideShots) {
        # The wiki map with a lit outline entry, the toolbar showing Open recent, Review (n) and To explain (N).
        $info = Get-GuestWindowInfo "codelore-app"
        if ($info) {
            $x, $y = Get-LayoutPoint -Info $info -Name "outlineOperations"
            Send-RestedClick -X $x -Y $y
            Wait-ScreenStill -TimeoutSec 4 -MinSec 1.5 -QuietMs 800 -What "the outline entry is lit"
            Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + [int](17 * $info.Scale))
            Wait-ScreenSettled -TimeoutSec 2
            Save-GuideShot -Name "wiki-map.png" -Info $info
        }
    }
    $lines = Get-AppLogSince $mark "toast|Windows notification"
    $toast = [bool]($lines | Where-Object { $_ -match "toast review:" })
    $pending = if ($run.Output -match "(?m)^pending: (\d+)") { [int]$Matches[1] } else { 0 }
    $edited = @([regex]::Matches($run.Output, "(?m)^edited: ")).Count
    $ok = $edited -eq 3 -and $pending -ge 3 -and $toast
    Add-Result -Id "RV1" -Title "New reviews arrive while the window is open" -Expect "3 notes edited; 3 or more proposals pending; the log says 'toast review:<repo>'" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($sheet) -Output ($run.Output + "`n" + ($lines -join "`n")) `
        -Observed "notes edited by hand with their code changed: $edited; proposals pending after the sync: $pending; the app's log: a review toast $toast; read the contact sheet: the toast '$pending new reviews in cl-core' with 'Open review' at the bottom right, and 'Review ($pending)' in the toolbar"
}

# The queue sits beside the open proposal. The header's box selects every
# row; a Ctrl+click takes one out again; "Approve 2" writes two notes. The
# third is opened alone and rejected.
Test-Case "RV2" "Approve two proposals at once, reject the third" "the queue's boxes select several; 'Approve 2' writes both notes; the last one is rejected; nothing waits afterwards" {
    if (-not $reviewRepoId) { throw "RV1 made no proposals" }
    if (-not (Get-GuestWindowInfo "codelore-app")) { Start-GuestApp -Arguments $guestRepo, "review:"; Wait-AppPage -TimeoutSec 15; Hold-For 1.5 -Reason "the page's entrance animation" }
    else {
        [void](Show-GuestWindow -ProcessName "codelore-app")
        Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
        Send-Text "review"; Wait-ScreenSettled -TimeoutSec 2
        $nav = Get-AppLogMark
        Send-Keys "enter"
        Wait-AppPage -Navigated -Kind review -Since $nav -TimeoutSec 6
        Hold-For 1.5 -Reason "the page's entrance animation"
    }
    $info = Get-GuestWindowInfo "codelore-app"
    $page = Shot "review-page"
    $x, $y = Get-LayoutPoint -Info $info -Name "reviewAll"
    Send-RestedClick -X $x -Y $y; Wait-ScreenSettled -TimeoutSec 2
    $x, $y = Get-LayoutPoint -Info $info -Name "reviewRow3"
    Send-Click -X $x -Y $y -Hold "ctrl"; Wait-ScreenSettled -TimeoutSec 2
    $two = Shot "review-two-selected"
    if ($GuideShots) {
        Save-GuideShot -Name "review.png" -Frame (Join-Path $shots $two)
        $guideLog.Add("note: review.png shows three proposals of one kind (a sync's, from RV1) with two rows checked; no second kind is made in this pass")
    }
    $x, $y = Get-LayoutPoint -Info $info -Name "approve"
    Send-RestedClick -X $x -Y $y; Wait-ScreenSettled -TimeoutSec 8
    $approved = Shot "review-approved-two"
    $x, $y = Get-LayoutPoint -Info $info -Name "reject"
    Send-RestedClick -X $x -Y $y; Wait-ScreenSettled -TimeoutSec 8
    $rejected = Shot "review-rejected-last"
    $run = Invoke-GuestBackendScript -Script (@'
$list = Invoke-Backend GET "/v1/repos/{{ID}}/proposals" | ConvertFrom-Json
$all = @($list)
foreach ($state in 'pending', 'approved', 'rejected') { "${state}: $(@($all | Where-Object { $_.status -eq $state }).Count)" }
'@).Replace('{{ID}}', $reviewRepoId)
    $count = { param($state) if ($run.Output -match "(?m)^${state}: (\d+)") { [int]$Matches[1] } else { -1 } }
    $ok = (& $count "pending") -eq 0 -and (& $count "approved") -eq 2 -and (& $count "rejected") -eq 1
    Add-Result -Id "RV2" -Title "Approve two proposals at once, reject the third" -Expect "2 approved, 1 rejected, none pending" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($page, $two, $approved, $rejected) -Output $run.Output `
        -Observed "the header's box, then Ctrl+click on the third row, 'Approve 2', then 'Reject' on the one left: proposals pending $(& $count 'pending'), approved $(& $count 'approved'), rejected $(& $count 'rejected'); read the screenshots: the queue beside the open proposal, '2 of 3 selected' with 'Approve 2', the toast 'Approved 2', then the empty review page"
}

# 0.8.0 tells news by proposal id (review::arrivals): a proposal that replaces
# a waiting one for the same note leaves the count as it was, and 0.7.0 said
# nothing, then asked for the replaced one and got a 404. The second sync runs
# while another window is in front: the notice then also goes to Windows, from
# the app's own sender (notifier.rs), where GPUI's call logged an Error for
# every frame it skipped.
$replaceProposal = @'
$id = Get-RepoId 'cl-core'
$repo = '{{REPO}}'
$notes = Invoke-Backend GET "/v1/repos/$id/notes" | ConvertFrom-Json
$all = @($notes)
$source = $null; $note = $null
foreach ($candidate in 'src/secret.rs', 'src/agents_off.rs', 'src/auto_explain.rs', 'src/hook_head.rs', 'src/settings.rs') {
    $own = @($all | Where-Object { @($_.sources).Count -eq 1 -and @($_.sources)[0] -eq $candidate })
    if ($own) { $source = $candidate; $note = $own[0]; break }
}
if (-not $note) { 'no note of its own'; return }
"note: $($note.path) for $source"
if ('{{STEP}}' -eq '1') { Add-Content -LiteralPath (Join-Path $repo ('obsidian\' + ($note.path -replace '/', '\'))) -Value "`nA line written by hand in the release test (RV3).`n" }
Add-Content -LiteralPath (Join-Path $repo ($source -replace '/', '\')) -Value "`n/// A function the release test adds (RV3, step {{STEP}}).`npub fn vm_probe_rv3_{{STEP}}() {}`n"
'update: ' + (Invoke-Backend POST "/v1/repos/$id/update" $null 600)
$deadline = (Get-Date).AddSeconds(180)
do {
    Start-Sleep -Seconds 3
    $status = Invoke-Backend GET '/v1/status' | ConvertFrom-Json
} while ($status.updating -and (Get-Date) -lt $deadline)
$list = Invoke-Backend GET "/v1/repos/$id/proposals" | ConvertFrom-Json
$waiting = @(@($list) | Where-Object { $_.status -eq 'pending' })
"pending: $($waiting.Count)"
"ids: $(($waiting | ForEach-Object { $_.id }) -join ',')"
'@
Test-Case "RV3" "A waiting proposal is replaced" "a second change to the same code replaces the waiting proposal: the app tells it again, with a Windows notification while another window is in front, and logs no Error" {
    Start-GuestApp -Arguments $guestRepo, "_HOME"
    Wait-AppPage -TimeoutSec 20
    Hold-For 1.5 -Reason "the page's entrance animation"
    Hold-For 8 -Reason "RV3: the app takes its first count of waiting reviews on a poll of its own, before the sync"
    $start = Get-AppLogMark
    $first = Invoke-GuestBackendScript -TimeoutSec 600 -Script $replaceProposal.Replace('{{REPO}}', $guestRepo).Replace('{{STEP}}', '1')
    $one = Save-ShotBurst "proposal-first" -Seconds 20 -Every 2 -Until { [bool](Get-AppLogSince $start "toast review:") }
    $firstToast = [bool](Get-AppLogSince $start "toast review:")
    # A click on an empty part of the taskbar gives it the foreground: the
    # app's window stays on screen and is no longer the one in front. A window
    # started here would open behind the app (Start-GuestExe gives no focus),
    # and a click where it should be lands on the app.
    $info = Get-GuestWindowInfo "codelore-app"
    if (-not $info) { throw "the app has no window" }
    Send-Click -X 60 -Y ([int](($info.Free.Bottom + $info.Screen.Height) / 2))
    Hold-For 7 -Reason "RV3: the first notice ends, so the second is a new one, with the app no longer in front"
    $behind = -not (Get-GuestWindowInfo "codelore-app").Foreground
    $mark = Get-AppLogMark
    $second = Invoke-GuestBackendScript -TimeoutSec 600 -Script $replaceProposal.Replace('{{REPO}}', $guestRepo).Replace('{{STEP}}', '2')
    $two = Save-ShotBurst "proposal-replaced" -Seconds 20 -Every 2 -Until { [bool](Get-AppLogSince $mark "toast review:") }
    $lines = Get-AppLogSince $mark "toast|Windows notification"
    $errors = Get-AppLogSince $start " ERROR "
    $end = Invoke-GuestBackendScript -TimeoutSec 120 -Script (@'
$id = Get-RepoId 'cl-core'
$list = Invoke-Backend GET "/v1/repos/$id/proposals" | ConvertFrom-Json
foreach ($proposal in @(@($list) | Where-Object { $_.status -eq 'pending' })) { 'reject: ' + (Invoke-Backend POST "/v1/repos/$id/proposals/$($proposal.id)/reject") }
'@)
    Stop-GuestApp
    $read = { param($text, $name) if ($text -match "(?m)^${name}: (.*)$") { $Matches[1].Trim() } else { "" } }
    $pending1, $pending2 = (& $read $first.Output "pending"), (& $read $second.Output "pending")
    $ids1, $ids2 = (& $read $first.Output "ids"), (& $read $second.Output "ids")
    $secondToast = [bool]($lines | Where-Object { $_ -match "toast review:" })
    $toWindows = [bool]($lines | Where-Object { $_ -match "Windows notification review:" })
    $replaced = $pending1 -eq "1" -and $pending2 -eq "1" -and $ids1 -and $ids2 -and $ids1 -ne $ids2
    $status = if (-not ($replaced -and $firstToast -and $secondToast) -or $errors) { "fail" } elseif (-not $behind) { "note" } elseif ($toWindows) { "pass" } else { "fail" }
    Add-Result -Id "RV3" -Title "A waiting proposal is replaced" -Expect "one proposal waits before and after, with another id; the log says 'toast review:<repo>' both times and 'Windows notification review:<repo>' the second time; no Error line" `
        -Status $status -Shots @($one, $two) -Output ($first.Output + "`n--- second`n" + $second.Output + "`n--- the app's log`n" + ($lines -join "`n") + "`n--- errors`n" + ($errors -join "`n") + "`n--- end`n" + $end.Output) `
        -Observed "a note edited by hand and its code changed twice: proposals waiting $pending1, then $pending2; the id changed: $($ids1 -ne $ids2); a review toast after the first sync $firstToast, after the second $secondToast; the app's window on screen and not in front for the second (the taskbar clicked): $behind; the notice also sent to Windows by the app's own sender: $toWindows; Error lines in the app's log: $(@($errors).Count); read the second contact sheet: the toast in the window and a Windows notification '1 new review in cl-core' at the screen's corner"
}

# Search suggests while the user types: the field under the toolbar lists
# notes, symbols and files; Down and Enter open the first.
Test-Case "SG1" "Search suggests while typing" "typing in the toolbar's search field lists hits under it; Down and Enter open the first note" {
    if (-not (Get-GuestWindowInfo "codelore-app")) { Start-GuestApp -Arguments $guestRepo, "_HOME"; Wait-AppPage -TimeoutSec 15; Hold-For 1.5 -Reason "the page's entrance animation" }
    else { [void](Show-GuestWindow -ProcessName "codelore-app") }
    $info = Get-GuestWindowInfo "codelore-app"
    $x, $y = Get-LayoutPoint -Info $info -Name "searchField"
    Send-RestedClick -X $x -Y $y; Wait-ScreenSettled -TimeoutSec 1
    $empty = Shot "search-field"
    Send-Text "paths"; Wait-ScreenSettled -TimeoutSec 3
    $listed = Shot "search-suggestions"
    Send-Keys "down"; Wait-ScreenSettled -TimeoutSec 1
    $nav = Get-AppLogMark
    Send-Keys "enter"
    Wait-AppPage -Navigated -Kind note -Since $nav -TimeoutSec 5
    Hold-For 1.5 -Reason "the page's entrance animation"
    $opened = Shot "search-opened"
    $shown = Get-ImageChange (Join-Path $shots $empty) (Join-Path $shots $listed)
    $moved = Get-ImageChange (Join-Path $shots $listed) (Join-Path $shots $opened)
    $ok = $shown -ge 0.01 -and $moved -ge 0.05
    Add-Result -Id "SG1" -Title "Search suggests while typing" -Expect "a list appears under the field; the page changes to the chosen note" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($empty, $listed, $opened) `
        -Observed "typed 'paths' into the search field: $([math]::Round($shown * 100, 1)) percent of the window changed; Down, Enter: $([math]::Round($moved * 100, 1)) percent changed; read the screenshots: the empty field; a list under it in groups, 'Notes' first, then 'Symbols' and 'Files' as far as the list's height shows them (it scrolls: a last row cut by its lower edge is that); then the Paths note"
    Stop-GuestApp
}

# SG2: a suggestion list opens only for a field that has the focus (0.11.0 hunt: while the backend was held a
# query typed in the toolbar's search waited; after Escape and a click on the page its answer opened the
# list under a field that had lost the focus, and it stayed open over the page). The window is 992x688 on the
# first note, as SG1 has it. The popup is looked for under the field (the region below), against a picture
# taken before anything was typed; a control at the end types the query again with the backend answering and
# must change the same region, or the region sees nothing and the case proves nothing.
Test-Case "SG2" "A suggestion list does not open after the field lost focus" "with the backend held, a query typed in the search field, Escape and a click on the page; after the backend answers and 5 s more no list is open under the field" {
    $before = Start-BackendCase
    $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
    if (-not $info) { throw "the app has no window" }
    Wait-ScreenSettled -TimeoutSec 3
    $mark = Get-AppLogMark
    $region = @(($info.Left + [int](280 * $info.Scale)), ($info.Top + [int](84 * $info.Scale)), [int](520 * $info.Scale), [int](380 * $info.Scale))
    $fieldX, $fieldY = Get-LayoutPoint -Info $info -Name "searchField"
    $pageX, $pageY = Get-LayoutPoint -Info $info -Name "detailsBlank"
    Move-Pointer -X ($info.Left + [int](600 * $info.Scale)) -Y ($info.Top + [int](17 * $info.Scale))
    Wait-ScreenSettled -TimeoutSec 2
    $empty = Shot "search-before-typing"
    $held = $null
    try {
        $held = Start-GuestSuspend -ProcessId $before.Pid -Name "sg2" -Seconds 10 -WithRelease -MaxSeconds 150
        $suspended = Wait-Until -What "the helper holds the backend" -TimeoutSec 30 -IntervalMs 1000 { (Read-GuestSuspendLog $held) -match "suspended pid=$($before.Pid) status=0" }
        $busy = Wait-AppLog -Pattern "the backend is busy" -Since $mark -TimeoutSec 45 -What "the app sees that the backend is busy"
        Send-RestedClick -X $fieldX -Y $fieldY; Wait-ScreenSettled -TimeoutSec 1
        Send-Text "paths"; Wait-ScreenSettled -TimeoutSec 3
        $typed = Shot "search-typed-while-held"
        Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 1
        Send-RestedClick -X $pageX -Y $pageY -RestSeconds 0.5; Wait-ScreenSettled -TimeoutSec 1
        $left = Shot "search-focus-left"
        Set-GuestSuspendRelease $held
        $answers = Wait-AppLog -Pattern "the backend answers again" -Since $mark -TimeoutSec 90 -What "the app sees the backend answer again"
        # A deliberate pause: the late answer of the lookup arrives after the backend is back, and a list that
        # opens for it is the bug; nothing in the log says when it would.
        Hold-For 5 -Reason "SG2: the held lookup's answer is given time to open a list that must not open" -Exact
        $late = Shot "search-late-answer"
        $opened = Get-ImageChange (Join-Path $shots $empty) (Join-Path $shots $late) -Region $region
        # The control: the query again, with the backend answering, over the same region.
        Send-RestedClick -X $fieldX -Y $fieldY; Wait-ScreenSettled -TimeoutSec 1
        Send-Keys "ctrl+a"
        Send-Text "paths"; Wait-ScreenSettled -TimeoutSec 3
        $control = Shot "search-control-list"
        $seen = Get-ImageChange (Join-Path $shots $empty) (Join-Path $shots $control) -Region $region
        $problems = @()
        if (-not $suspended) { $problems += "the helper did not hold the backend" }
        if (-not $busy) { $problems += "the app never logged that the backend is busy" }
        if (-not $answers) { $problems += "the app's log never said the backend answers again" }
        if ($opened -ge 0.05) { $problems += "a suggestion list is open under the field 5 s after the backend answered ($([math]::Round($opened * 100, 1)) percent of the region under the field differs from before the typing)" }
        if ($seen -lt 0.1) { $problems += "the control failed: with the backend answering, typing 'paths' changed only $([math]::Round($seen * 100, 1)) percent of the region under the field, so a list there cannot be seen" }
        Add-Result -Id "SG2" -Title "A suggestion list does not open after the field lost focus" -Expect "backend held, 'paths' typed in the toolbar's search field, Escape, a click on the page; 5 s after the backend answers less than 5 percent of the region under the field differs from the picture before the typing; typed again with the backend answering, 10 percent or more does" `
            -Status $(if ($problems) { "fail" } else { "pass" }) -Shots @($empty, $typed, $left, $late, $control) `
            -Observed "backend $($before.Pid) held (the app's log says busy: $([bool]$busy), answers again: $([bool]$answers)); region under the search field against the picture before typing: $([math]::Round($opened * 100, 1)) percent changed 5 s after the answer, $([math]::Round($seen * 100, 1)) percent in the control; $(if ($problems) { $problems -join '; ' } else { 'no list opened for the late answer' }); read the screenshots: 1 the note's page, the field empty; 2 'paths' typed, with no list under the field while the backend is held; 3 after Escape and a click on the page; 4 after the backend answered, the same page with NO list under the field; 5 the control, 'Notes', 'Symbols' and 'Files' hits listed under the field"
    } finally {
        if ($held) { try { Set-GuestSuspendRelease $held } catch { } }
        Stop-GuestApp
    }
}

Test-Case "L1" "The app writes a log" "logs\app.log names the graphics adapter" {
    $run = Invoke-GuestScript -Script "Get-Content `"`$env:LOCALAPPDATA\CodeLore\logs\app.log`" -ErrorAction SilentlyContinue | Select-String 'graphics adapter|Using GPU|ERROR|WARN|panic' | Select-Object -Last 8 | ForEach-Object { `$_.Line }"
    $adapter = if ($run.Output -match "graphics adapter: (.+)") { $Matches[1].Trim() } else { "" }
    $backendLog = (Invoke-GuestScript -Script "Get-Content `"`$env:LOCALAPPDATA\CodeLore\logs\backend.log`" -ErrorAction SilentlyContinue | Select-Object -First 3").Output
    Add-Result -Id "L1" -Title "The app writes a log" -Expect "logs\app.log names the graphics adapter" `
        -Status $(if ($adapter) { "pass" } else { "fail" }) -Output ($run.Output + "`n--- backend.log`n" + $backendLog) `
        -Observed $(if ($adapter) { "adapter: $adapter" } else { "no adapter line in app.log" })
}

# An installed app asks GitHub for the latest release once a day when it
# starts. It writes update_checked.txt only when GitHub answered.
Test-Case "U1" "Update check against GitHub" "GitHub answers; with nothing newer published, nothing is offered" {
    $run = Invoke-GuestScript -Script @'
"checked: $(Test-Path "$env:APPDATA\CodeLore\update_checked.txt")"
"switch: $(if (Test-Path "$env:APPDATA\CodeLore\update_check.txt") { Get-Content "$env:APPDATA\CodeLore\update_check.txt" -Raw } else { '(not set)' })"
Get-Content "$env:LOCALAPPDATA\CodeLore\logs\app.log" -ErrorAction SilentlyContinue | Select-String 'update|GitHub|release' | Select-Object -Last 6 | ForEach-Object { $_.Line }
'@
    $checked = $run.Output -match "checked: True"
    Add-Result -Id "U1" -Title "Update check against GitHub" -Expect "update_checked.txt is written: GitHub answered" `
        -Status $(if ($checked) { "pass" } else { "note" }) -Output $run.Output `
        -Observed $(if ($checked) { "GitHub answered the check; the Settings screenshot (F1-settings) shows what the app made of it" } else { "no answer from GitHub was recorded; the guest may have no network. See the output" })
}

# ---------------------------------------------------------------- G, keyboard
Test-Case "G1" "Palette by keyboard" "Ctrl+K opens it, typing filters, Enter runs, Escape closes" {
    # On the wiki map, which has the toolbar and tabs that G2 and N1 use; Home has neither.
    Start-GuestApp -Arguments $guestRepo, "_HOME"
    Wait-AppPage -TimeoutSec 15
    Hold-For 1.5 -Reason "the page's entrance animation"
    $a = Shot "keys-before"
    Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
    $b = Shot "palette-open"
    Send-Text "health"; Wait-ScreenSettled -TimeoutSec 2
    $c = Shot "palette-filtered"
    $nav = Get-AppLogMark
    Send-Keys "down", "up", "enter"
    Wait-AppPage -Navigated -Kind generated -Since $nav -TimeoutSec 5
    Hold-For 1.5 -Reason "the page's entrance animation"
    $d = Shot "palette-ran"
    Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
    Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 2
    $e = Shot "palette-closed"
    Add-Result -Id "G1" -Title "Palette by keyboard" -Expect "opens, filters, runs, closes" -Status note -Shots @($a, $b, $c, $d, $e) `
        -Observed "keys sent: Ctrl+K, 'health', Down, Up, Enter, Ctrl+K, Escape; read the screenshots"
}

Test-Case "G2" "Tabs by keyboard" "Ctrl+T opens a tab, Ctrl+Tab switches, Ctrl+W closes" {
    Send-Keys "ctrl+t"; Wait-ScreenSettled -TimeoutSec 3
    $a = Shot "tab-new"
    Send-Keys "ctrl+tab"; Wait-ScreenSettled -TimeoutSec 3
    $b = Shot "tab-switched"
    Send-Keys "ctrl+w"; Wait-ScreenSettled -TimeoutSec 3
    $c = Shot "tab-closed"
    Add-Result -Id "G2" -Title "Tabs by keyboard" -Expect "new tab, switch, close" -Status note -Shots @($a, $b, $c) `
        -Observed "keys sent: Ctrl+T, Ctrl+Tab, Ctrl+W; read the screenshots"
}

Test-Case "N1" "Toolbar by mouse" "a click on the Ctrl+K button opens the palette; a click on + opens a tab" {
    # Distances from the client area's top right corner: the Ctrl+K button and
    # the + at the end of the tab bar. Since 0.4.0 "Review (N)" and "To
    # explain (N)" stand right of Ctrl+K, about 500 pixels from the edge (read
    # off the 0.4.0 run's screenshots; a digit more in N moves it 8).
    $client = Get-GuestWindowInfo "codelore-app"
    if (-not $client) { throw "the app has no window" }
    $paletteX = $client.Right - [int](502 * $client.Scale); $paletteY = $client.Top + [int](61 * $client.Scale)
    $tabX = $client.Right - [int](25 * $client.Scale); $tabY = $client.Top + [int](112 * $client.Scale)
    Send-Click -X $paletteX -Y $paletteY; Wait-ScreenSettled -TimeoutSec 2
    $a = Shot "click-palette-button"
    Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 2
    Send-Click -X $tabX -Y $tabY; Wait-ScreenSettled -TimeoutSec 3
    $b = Shot "click-new-tab"
    Send-Keys "ctrl+w"; Wait-ScreenSettled -TimeoutSec 2
    $c = Shot "click-tab-closed"
    Add-Result -Id "N1" -Title "Toolbar by mouse" -Expect "the palette opens; a tab opens" -Status note -Shots @($a, $b, $c) `
        -Observed "clicked the Ctrl+K button at ($paletteX,$paletteY), pressed Escape, clicked + at ($tabX,$tabY), pressed Ctrl+W; read the screenshots"
}
# Tab must walk through the controls, the sidebar's first. It once went to the
# search box and stayed there: no other control was a tab stop.
Test-Case "G4" "Focus by keyboard" "Tab moves a visible focus from control to control; Enter and Space press the focused control" {
    Send-Keys "tab"; Wait-ScreenSettled -TimeoutSec 1
    Send-Keys "tab"; Wait-ScreenSettled -TimeoutSec 1
    Send-Keys "tab"; Wait-ScreenSettled -TimeoutSec 2
    $a = Shot "focus-tab-3"
    Send-Keys "tab"; Wait-ScreenSettled -TimeoutSec 1
    Send-Keys "tab"; Wait-ScreenSettled -TimeoutSec 1
    Send-Keys "tab"; Wait-ScreenSettled -TimeoutSec 2
    $b = Shot "focus-tab-6"
    Send-Keys "enter"; Wait-ScreenSettled -TimeoutSec 4
    $c = Shot "focus-enter"
    Send-Keys "tab"; Send-Keys "space"; Wait-ScreenSettled -TimeoutSec 4
    $d = Shot "focus-space"
    Add-Result -Id "G4" -Title "Focus by keyboard" -Expect "focus moves and controls fire" -Status note -Shots @($a, $b, $c, $d) `
        -Observed "keys sent: Tab x3, Tab x3, Enter, Tab, Space; read the screenshots: the highlight must be on a different control after three and after six Tabs, and Enter must open what was focused"
    Stop-GuestApp
}

# What the app remembers of its two side panes: "hidden", "shown", or nothing
# when the pane was never toggled.
function Get-GuestPanes {
    $run = Invoke-GuestScript -Script @'
foreach ($pane in "sidebar", "details") {
    $file = "$env:APPDATA\CodeLore\$pane.txt"
    "$pane=$(if (Test-Path $file) { (Get-Content $file -Raw).Trim() } else { '(not set)' })"
}
'@
    @{
        Sidebar = if ($run.Output -match "(?m)^sidebar=(.+)$") { $Matches[1].Trim() } else { "" }
        Details = if ($run.Output -match "(?m)^details=(.+)$") { $Matches[1].Trim() } else { "" }
    }
}

# Put the panes' files back as Get-GuestPanes read them (no file: shown, the default). The app
# keeps the panes' state across starts, so a case that hides one leaves it hidden for the next.
function Restore-GuestPanes {
    param([Parameter(Mandatory)]$Panes)
    foreach ($pane in @(@("sidebar.txt", $Panes.Sidebar), @("details.txt", $Panes.Details))) {
        Set-GuestSetting $pane[0] $(if ($pane[1] -and $pane[1] -ne "(not set)") { $pane[1] } else { "(none)" }) prefs
    }
}

# The sidebar and the details pane each hide and show. The shortcuts hide
# them; the buttons at the two ends of the toolbar show them again, after a
# restart that must have kept both hidden. The buttons are 28 pixels wide and
# sit 8 pixels inside the toolbar (`toolbar` in main.rs); with the sidebar
# hidden the toolbar starts at the window's left edge.
Test-Case "PN1" "Hide and show the side panes" "Ctrl+B and Ctrl+Alt+B hide the panes, a restart keeps them hidden, and the toolbar's two end buttons show them again" {
    Start-GuestApp -Arguments $guestRepo, "_HOME"
    Wait-AppPage -TimeoutSec 15
    Hold-For 1.5 -Reason "the page's entrance animation"
    $a = Shot "panes-both-shown"
    Send-Keys "ctrl+b"; Wait-ScreenSettled -TimeoutSec 3
    $b = Shot "panes-sidebar-hidden"
    $afterFirst = Get-GuestPanes
    Send-Keys "ctrl+alt+b"; Wait-ScreenSettled -TimeoutSec 3
    $c = Shot "panes-both-hidden"
    $afterKeys = Get-GuestPanes
    Stop-GuestApp
    Start-GuestApp -Arguments $guestRepo, "_HOME"
    Wait-AppPage -TimeoutSec 15
    Hold-For 1.5 -Reason "the page's entrance animation"
    $d = Shot "panes-hidden-after-restart"
    $info = Get-GuestWindowInfo "codelore-app"
    if (-not $info) { throw "the app has no window" }
    $y = $info.Top + [int](61 * $info.Scale)
    $sidebarX = $info.Left + [int](22 * $info.Scale)
    $detailsX = $info.Right - [int](22 * $info.Scale)
    Send-RestedClick -X $sidebarX -Y $y; Wait-ScreenSettled -TimeoutSec 3
    $e = Shot "panes-sidebar-clicked"
    Send-RestedClick -X $detailsX -Y $y; Wait-ScreenSettled -TimeoutSec 3
    $f = Shot "panes-details-clicked"
    $afterClicks = Get-GuestPanes
    $hidden = $afterKeys.Sidebar -eq "hidden" -and $afterKeys.Details -eq "hidden"
    $shown = $afterClicks.Sidebar -eq "shown" -and $afterClicks.Details -eq "shown"
    Add-Result -Id "PN1" -Title "Hide and show the side panes" -Expect "both hidden after the shortcuts and after a restart; both shown after the clicks" `
        -Status $(if ($hidden -and $shown) { "pass" } else { "fail" }) -Shots @($a, $b, $c, $d, $e, $f) `
        -Observed "after Ctrl+B the app remembers sidebar '$($afterFirst.Sidebar)', details '$($afterFirst.Details)'; after Ctrl+Alt+B as well: sidebar '$($afterKeys.Sidebar)', details '$($afterKeys.Details)'; after clicks at ($sidebarX,$y) and ($detailsX,$y): sidebar '$($afterClicks.Sidebar)', details '$($afterClicks.Details)'; read the screenshots: the page must take the room of a hidden pane, and the fourth must show both still hidden"
    Stop-GuestApp
}

# "Open logs folder" hands the folder to Explorer. Explorer's windows are
# asked for from the user's desktop; the one on the logs folder is then closed.
Test-Case "L3" "Open the logs folder from the palette" "Explorer opens on the logs folder under the data folder" {
    Start-GuestApp -Arguments $guestRepo, "_HOME"
    Wait-AppPage -TimeoutSec 15
    Hold-For 1.5 -Reason "the page's entrance animation"
    Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
    # The whole name: "logs" alone finds a note named after logs first, when
    # the wiki has one, and Enter then opens the note.
    Send-Text "open logs folder"; Wait-ScreenSettled -TimeoutSec 2
    $a = Shot "palette-logs"
    Send-Keys "enter"; Wait-ScreenSettled -TimeoutSec 8
    $b = Shot "logs-folder-open"
    $run = Invoke-GuestScript -Script @'
$shell = New-Object -ComObject Shell.Application
$open = @($shell.Windows() | Where-Object { $_.Document.Folder.Self.Path -like "*\CodeLore\logs" })
"explorer windows on the logs folder: $($open.Count)"
foreach ($window in $open) { "path: $($window.Document.Folder.Self.Path)"; $window.Quit() }
'@
    $count = if ($run.Output -match "logs folder: (\d+)") { [int]$Matches[1] } else { -1 }
    Add-Result -Id "L3" -Title "Open the logs folder from the palette" -Expect "one Explorer window on %LOCALAPPDATA%\CodeLore\logs" `
        -Status $(if ($count -ge 1) { "pass" } elseif ($count -eq 0) { "fail" } else { "error" }) -Shots @($a, $b) -Output $run.Output `
        -Observed $(if ($count -ge 0) { "Explorer windows on the logs folder: $count" } else { "the guest did not answer; read the second screenshot" })
    Stop-GuestApp
}

# The Settings page fills the window: a list of seven categories on the left,
# the open one on the right. The rows are at x 92, y 109 + 36 n of the
# window's client area at 100 percent (settings_layout.rs), anchored to its
# top left corner. Each is clicked and photographed; the embedder and the
# keys are left alone, so nothing is sent anywhere.
Test-Case "ST1" "The Settings page and its categories" "each row of the list opens its category" {
    Start-GuestApp -Arguments $guestRepo, "settings:"
    Wait-AppPage -TimeoutSec 15
    Hold-For 1.5 -Reason "the page's entrance animation"
    $info = Get-GuestWindowInfo "codelore-app"
    if (-not $info) { throw "the app has no window" }
    $taken = @()
    $row = 0
    foreach ($name in "appearance", "semantic-search", "backend", "repositories", "updates", "keyboard", "diagnostics") {
        $x = $info.Left + [int](92 * $info.Scale)
        $y = $info.Top + [int]((109 + 36 * $row) * $info.Scale)
        Send-RestedClick -X $x -Y $y -RestSeconds 0.6
        Wait-ScreenSettled -TimeoutSec 2
        $taken += Shot "settings-$name"
        $row += 1
    }
    Add-Result -Id "ST1" -Title "The Settings page and its categories" -Expect "seven categories, each opened by its row" -Status note -Shots $taken `
        -Observed "started on 'settings:' and clicked the seven rows of the list; read the screenshots: each must show its own heading (Appearance, Semantic search, Backend, Repositories, Updates, Keyboard, Diagnostics) with its row marked, cards on the right, and no sidebar or tabs. No row is named AI model. Semantic search shows the embedder in use ('Word forms: no model needed' here; the card 'Keys and addresses' comes with a server, see SE1). Updates must have the 'Daily check' switch. Appearance has Theme (with 'Background graph'), Motion and Zoom; its Startup card, with 'Start with Windows', is below the fold since 0.4.0 (AS1 to AS3 turn that switch through the palette)"
    Stop-GuestApp
}

# ---------------------------------------------------------------- Z1, zoom
# The whole app zooms with Ctrl+wheel (zoom.rs): 100, 110, 125 ... percent,
# kept in zoom.txt under %APPDATA%\CodeLore. The wheel is the VM's own mouse
# device and Ctrl is held on its keyboard device, as a hand does: the app
# reads the modifier from the keyboard's state, which a message posted to the
# window with MK_CONTROL would not change.
function Send-CtrlWheel {
    param([Parameter(Mandatory)][int]$Notches)
    Invoke-Device Keyboard PressKey @{ KeyCode = [uint32]0x11 }
    Start-Sleep -Milliseconds 150
    Send-Scroll -Notches $Notches
    Start-Sleep -Milliseconds 150
    Invoke-Device Keyboard ReleaseKey @{ KeyCode = [uint32]0x11 }
    Start-Sleep -Milliseconds 300
}

Test-Case "Z1" "Zoom the whole app with Ctrl+wheel" "two notches up zoom in, two down return to 100 percent, Ctrl+0 resets, and zoom.txt follows" {
    $read = "if (Test-Path `$env:APPDATA\CodeLore\zoom.txt) { (Get-Content `$env:APPDATA\CodeLore\zoom.txt -Raw).Trim() } else { '(not set)' }"
    Invoke-GuestScript -Script 'Remove-Item (Join-Path $env:APPDATA "CodeLore\zoom.txt") -ErrorAction SilentlyContinue' | Out-Null
    Start-GuestApp -Arguments $guestRepo, "_HOME"
    Wait-AppPage -TimeoutSec 15
    Hold-For 1.5 -Reason "the page's entrance animation"
    $info = Get-GuestWindowInfo "codelore-app"
    if (-not $info) { throw "the app has no window" }
    # The pointer rests in the middle of the page, where the wheel is read.
    Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + [int]($info.Height / 2))
    Wait-ScreenSettled -TimeoutSec 1
    $a = Shot "zoom-100"
    $start = (Invoke-GuestScript -Script $read).Output.Trim()
    # A turn of the wheel down and back with no key held. Start-GuestApp
    # clicked the title bar; until 0.8.1 that click began a text selection
    # that never ended, and the wheel then selected the note from its top to
    # the pointer. The picture after it must show no selected text.
    Send-Scroll -1; Wait-ScreenSettled -TimeoutSec 2; Send-Scroll 1; Wait-ScreenSettled -TimeoutSec 2
    $wheel = Shot "zoom-plain-wheel"
    Send-CtrlWheel 1; Wait-ScreenSettled -TimeoutSec 1
    # The level chip stays in the title bar for 1.5 s after a step
    # (zoom.rs, LEVEL_HOLD): its picture is taken at once, the page's after
    # the screen has settled.
    Send-CtrlWheel 1
    $chip = Shot "zoom-chip"
    Wait-ScreenSettled -TimeoutSec 3
    $zoomed = (Invoke-GuestScript -Script $read).Output.Trim()
    $b = Shot "zoom-in"
    Send-CtrlWheel -1; Wait-ScreenSettled -TimeoutSec 1
    Send-CtrlWheel -1
    # The page lays out again at 100% after the chip: without a graphics card that outlasted a
    # 3 s settle, and the picture showed the 125% page (0.9.1's no-GPU pass).
    [void](Wait-ScreenStill -TimeoutSec 15 -MinSec 1 -QuietMs 1500 -What "the page is back at 100%" -PassThru)
    $back = (Invoke-GuestScript -Script $read).Output.Trim()
    $c = Shot "zoom-back"
    Send-CtrlWheel 1; Wait-ScreenSettled -TimeoutSec 2
    Send-Keys "ctrl+0"; Wait-ScreenSettled -TimeoutSec 3
    $reset = (Invoke-GuestScript -Script $read).Output.Trim()
    $d = Shot "zoom-reset"
    $level = 0
    $up = [int]::TryParse($zoomed, [ref]$level) -and $level -gt 100
    $ok = $up -and $back -eq "100" -and $reset -eq "100"
    Add-Result -Id "Z1" -Title "Zoom the whole app with Ctrl+wheel" -Expect "zoom.txt: above 100 after two notches up, 100 after two down, 100 after Ctrl+0" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($a, $wheel, $chip, $b, $c, $d) `
        -Observed "zoom.txt at the start '$start'; after two notches up with Ctrl held '$zoomed'; after two down '$back'; after one up and Ctrl+0 '$reset'; read the screenshots: the second, after a plain turn of the wheel down and back, looks like the first; the third, taken at once after the second notch, shows the level chip (125%) in the title bar; the fourth is the page at that level, larger, the chip gone again; the fifth and sixth look like the first (the title bar never changes size); in none of them is any text of the note selected"
    Stop-GuestApp
}

# Settings pages open at their top (each category keeps its own scroll place), and the Startup card
# is the last of Appearance, below the fold of a window this size. A picture of one of its switches
# turns the wheel over the page first, which takes the page to its end (more notches than the page
# has; the extra ones change nothing). -OpenThroughPalette goes to the page by the palette
# ("Settings: Appearance") for a case whose app is on another page; it needs the app to have the keyboard.
function Move-GuestSettingsToStartup {
    param([switch]$OpenThroughPalette)
    if ($OpenThroughPalette) {
        Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
        Send-Text "settings appearance"; Wait-ScreenSettled -TimeoutSec 2
        Send-Keys "enter"; Wait-ScreenSettled -TimeoutSec 4
    }
    $window = Get-GuestWindowInfo "codelore-app"
    if ($window) {
        Move-Pointer -X ($window.Left + [int]($window.Width / 2)) -Y ($window.Top + [int]($window.Height / 2))
        Wait-ScreenSettled -TimeoutSec 1
        Send-Scroll -20; Wait-ScreenSettled -TimeoutSec 3
    }
}

# ---------------------------------------------------------------- LR1, open the last repository
# Settings > Appearance > Startup > "Open the last repository" is kept in
# open_last.txt ("on") under %APPDATA%\CodeLore (startup.rs). On, a start with
# no repository and no view opens the wiki map of the last repository; off, it
# opens Home. The switch is turned on through its file (the click's position is
# not read off a screenshot) and photographed in Settings.
Test-Case "LR1" "Open the last repository, on and off" "off: a plain start shows Home; on: after Quit a plain start shows cl-core's wiki map" {
    $file = "`$env:APPDATA\CodeLore\open_last.txt"
    Invoke-GuestScript -Script "Remove-Item $file -ErrorAction SilentlyContinue" | Out-Null
    # Starting with the folder makes it the last repository.
    Start-GuestApp -Arguments $guestRepo, "settings:appearance"
    Wait-AppPage -TimeoutSec 15
    Hold-For 1.5 -Reason "the page's entrance animation"
    Move-GuestSettingsToStartup
    $a = Shot "open-last-switch-off"
    $ended = Exit-GuestApp
    Invoke-GuestScript -Script "New-Item -ItemType Directory -Force (Split-Path $file) | Out-Null; Set-Content $file 'on' -NoNewline" | Out-Null
    Start-GuestApp -Arguments $guestRepo, "settings:appearance"
    Wait-AppPage -TimeoutSec 15
    Hold-For 1.5 -Reason "the page's entrance animation"
    Move-GuestSettingsToStartup
    $b = Shot "open-last-switch-on"
    $endedOn = Exit-GuestApp
    # A plain start: no folder, no view, a working folder that is no repository.
    Start-GuestApp
    Wait-AppPage -TimeoutSec 25
    Hold-For 1.5 -Reason "the page's entrance animation"
    $c = Shot "open-last-on-plain-start"
    $opened = Get-OpenedRepo
    $exitedAgain = Exit-GuestApp
    Invoke-GuestScript -Script "Remove-Item $file -ErrorAction SilentlyContinue" | Out-Null
    Start-GuestApp
    Wait-AppPage -TimeoutSec 25
    Hold-For 1.5 -Reason "the page's entrance animation"
    $d = Shot "open-last-off-plain-start"
    $openedOff = Get-OpenedRepo
    Stop-GuestApp
    $ok = $ended -and $endedOn -and $exitedAgain -and $opened -eq "cl-core"
    Add-Result -Id "LR1" -Title "Open the last repository, on and off" -Expect "after Quit, a plain start opens cl-core with the switch on, and Home with it off" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($a, $b, $c, $d) `
        -Observed "Settings > Appearance photographed with the switch off, then on (open_last.txt written); Quit ended the app and its backend by itself: $ended, $endedOn, $exitedAgain; plain start with the switch on opened '$opened'; off, '$openedOff'; read the screenshots: the first two show the Startup card at the foot of Settings > Appearance (scrolled to the page's end) with 'Open the last repository' off, then on; the third is cl-core's wiki map, the fourth Home. open_last.txt removed again"
}

Test-Case "G3" "Edit a note and save with Ctrl+S" "the typed text reaches the file" {
    if (-not $noteName) { throw "D2 produced no note to edit" }
    # The note stays as D2 wrote it for the cases after this one (the guide's pictures of the find
    # card and the sidebar photograph the same note, and 0.9.1's showed the marker): the wiki's notes
    # are copied away first and the one that differs afterwards is put back.
    Invoke-GuestScript -Script ('Remove-Item (Join-Path $env:TEMP "g3-wiki") -Recurse -Force -ErrorAction SilentlyContinue; Copy-Item "{{REPO}}\obsidian" (Join-Path $env:TEMP "g3-wiki") -Recurse -Force').Replace("{{REPO}}", $guestRepo) | Out-Null
    $restored = ""
    try {
        Start-GuestApp -Arguments $guestRepo, "edit:$noteName"
        Wait-AppPage -TimeoutSec 15
        Hold-For 1.5 -Reason "the page's entrance animation"
        $a = Shot "editor-open"
        # The click that gave the window the focus took it from the editor; a
        # click into the text gives it back. The marker lands in line 1.
        Send-EditorClick
        Send-Text "vmtestmarker "; Wait-ScreenSettled -TimeoutSec 3
        $b = Shot "editor-typed"
        Send-Keys "ctrl+s"; Wait-ScreenSettled -TimeoutSec 5
        $c = Shot "editor-saved"
        $run = Invoke-GuestScript -Script "(Get-ChildItem '$guestRepo\obsidian' -Recurse -Filter *.md | Select-String -Pattern 'vmtestmarker' -List | ForEach-Object { `$_.Path }) -join ', '"
        $found = $run.Output.Trim()
    } finally {
        Stop-GuestApp
        # The snapshot's own full name: TEMP is a short name in the guest ("SOFTWA~1"), and a file's
        # FullName the long one, so cutting by TEMP's length gave a wrong path (0.9.1's second pass).
        $put = Invoke-GuestScript -Script (@'
$snapshot = (Get-Item -LiteralPath (Join-Path $env:TEMP 'g3-wiki')).FullName
$root = '{{REPO}}\obsidian'
$n = 0
foreach ($file in Get-ChildItem $snapshot -Recurse -File -Filter *.md) {
    $live = Join-Path $root $file.FullName.Substring($snapshot.Length).TrimStart('\')
    if (-not (Test-Path -LiteralPath $live) -or (Get-FileHash -LiteralPath $live).Hash -ne (Get-FileHash -LiteralPath $file.FullName).Hash) {
        Copy-Item -LiteralPath $file.FullName -Destination $live -Force
        $n += 1
    }
}
"restored: $n"
Remove-Item $snapshot -Recurse -Force -ErrorAction SilentlyContinue
'@).Replace("{{REPO}}", $guestRepo)
        $restored = "$($put.Output)".Trim()
    }
    # A note left with the marker shows in the guide's pictures and the outline's: a restore that did
    # not come out clean fails the case.
    Add-Result -Id "G3" -Title "Edit a note and save with Ctrl+S" -Expect "the typed text reaches the file; the note is put back afterwards" `
        -Status $(if ($found -and $restored -match '^restored: \d+$') { "pass" } else { "fail" }) -Shots @($a, $b, $c) `
        -Observed "$(if ($found) { "marker saved in $found" } else { "marker not found in any note after Ctrl+S" }); afterwards the note was put back as D2 wrote it ($restored)"
}

Test-Case "H2" "Theme is remembered" "a theme chosen through the palette is still set after a restart" {
    $read = "if (Test-Path `$env:APPDATA\CodeLore\theme.txt) { Get-Content `$env:APPDATA\CodeLore\theme.txt -Raw } else { '(no file)' }"
    $before = (Invoke-GuestScript -Script $read).Output
    Start-GuestApp -Arguments $guestRepo
    Wait-AppPage -TimeoutSec 15
    Hold-For 1.5 -Reason "the page's entrance animation"
    Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
    Send-Text "everforest dark"; Wait-ScreenSettled -TimeoutSec 3
    $a = Shot "theme-search"
    Send-Keys "enter"; Wait-ScreenSettled -TimeoutSec 5
    $b = Shot "theme-applied"
    $after = (Invoke-GuestScript -Script $read).Output
    Stop-GuestApp
    Start-GuestApp -Arguments $guestRepo
    Wait-AppPage -TimeoutSec 15
    Hold-For 1.5 -Reason "the page's entrance animation"
    $c = Shot "theme-after-restart"
    Stop-GuestApp
    Add-Result -Id "H2" -Title "Theme is remembered" -Expect "theme.txt changes and the restart shows the theme" `
        -Status $(if ($after -ne $before -and $after -ne "(no file)") { "pass" } else { "fail" }) -Shots @($a, $b, $c) `
        -Observed "theme.txt before: '$before', after: '$after'"
}

# ---------------------------------------------------------------- T, theme menu
$readTheme = "if (Test-Path `$env:APPDATA\CodeLore\theme.txt) { Get-Content `$env:APPDATA\CodeLore\theme.txt -Raw } else { '(no file)' }"
Test-Case "T1" "Theme menu by keyboard" "the menu hangs under the toolbar's theme button; Down and Enter choose the next theme" {
    $before = (Invoke-GuestScript -Script $readTheme).Output
    Start-GuestApp -Arguments $guestRepo, "_HOME"
    Wait-AppPage -TimeoutSec 12
    Hold-For 1.5 -Reason "the page's entrance animation"
    Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
    Send-Text "choose theme"; Wait-ScreenSettled -TimeoutSec 2
    Send-Keys "enter"; Wait-ScreenSettled -TimeoutSec 3
    $a = Shot "theme-menu-open"
    Send-Keys "down"; Wait-ScreenSettled -TimeoutSec 1
    Send-Keys "enter"; Wait-ScreenSettled -TimeoutSec 4
    $b = Shot "theme-menu-chosen"
    $after = (Invoke-GuestScript -Script $readTheme).Output
    Stop-GuestApp
    Add-Result -Id "T1" -Title "Theme menu by keyboard" -Expect "theme.txt names the next theme" `
        -Status $(if ($after -ne $before -and $after -ne "(no file)") { "pass" } else { "fail" }) -Shots @($a, $b) `
        -Observed "palette: 'choose theme', Enter; then Down, Enter; theme.txt before: '$before', after: '$after'"
}

Test-Case "T2" "Theme menu on Home" "Home has no toolbar; the menu hangs from the window's top right corner and still chooses" {
    $before = (Invoke-GuestScript -Script $readTheme).Output
    Start-GuestApp -Arguments $guestRepo
    Wait-AppPage -TimeoutSec 12
    Hold-For 1.5 -Reason "the page's entrance animation"
    Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
    Send-Text "choose theme"; Wait-ScreenSettled -TimeoutSec 2
    Send-Keys "enter"; Wait-ScreenSettled -TimeoutSec 3
    $a = Shot "theme-menu-on-home"
    Send-Keys "down"; Wait-ScreenSettled -TimeoutSec 1
    Send-Keys "enter"; Wait-ScreenSettled -TimeoutSec 4
    $b = Shot "theme-menu-on-home-chosen"
    $after = (Invoke-GuestScript -Script $readTheme).Output
    Stop-GuestApp
    Add-Result -Id "T2" -Title "Theme menu on Home" -Expect "theme.txt names the next theme; read the screenshot for where the menu hangs" `
        -Status $(if ($after -ne $before -and $after -ne "(no file)") { "pass" } else { "fail" }) -Shots @($a, $b) `
        -Observed "on Home, palette: 'choose theme', Enter; then Down, Enter; theme.txt before: '$before', after: '$after'"
}

# ---------------------------------------------------------------- TH, the bundled themes
# 0.8.0 replaced the eight CodeLore themes by four families, each dark and
# light (bundled_themes.rs; the default is GitHub Dark Dimmed). Each is saved
# as the user's choice and the app started on it; the background graph is off,
# because it drifts with a graphics card. A theme saved by 0.7.0 that is gone
# must give the default of its mode.
Test-Case "TH1" "The bundled themes" "each of the eight bundled themes is drawn when it is the saved one, no two alike; a saved CodeLore theme of 0.7.0 gives the default" {
    $names = "GitHub Dark Dimmed", "GitHub Light", "Everforest Dark", "Everforest Light", "Solarized Dark", "Solarized Light", "Ayu Mirage", "Ayu Light"
    $taken = @(); $kept = @()
    Invoke-GuestScript -Script "New-Item -ItemType Directory -Force `"`$env:APPDATA\CodeLore`" | Out-Null; Set-Content `"`$env:APPDATA\CodeLore\backdrop.txt`" 'off' -NoNewline" | Out-Null
    try {
        foreach ($name in @($names) + "CodeWiki Violet") {
            Invoke-GuestScript -Script "Set-Content `"`$env:APPDATA\CodeLore\theme.txt`" '$name' -NoNewline" | Out-Null
            Start-GuestApp -Arguments $guestRepo, "_HOME"
            Wait-AppPage -TimeoutSec 15
            Hold-For 1.5 -Reason "the page's entrance animation"
            $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
            if (-not $info) { throw "the app has no window" }
            Move-Pointer -X ($info.Left + 400) -Y ($info.Top + 17)
            Wait-ScreenSettled -TimeoutSec 3
            $taken += Shot ("theme-" + ($name -replace ' ', '-').ToLower())
            $kept += (Invoke-GuestScript -Script $readTheme).Output.Trim()
            Stop-GuestApp
        }
    } finally {
        Invoke-GuestScript -Script 'Remove-Item "$env:APPDATA\CodeLore\theme.txt", "$env:APPDATA\CodeLore\backdrop.txt" -ErrorAction SilentlyContinue' | Out-Null
    }
    $files = @($taken | ForEach-Object { Join-Path $shots $_ })
    $least = 1.0; $pair = ""
    for ($i = 0; $i -lt $names.Count; $i++) {
        for ($j = $i + 1; $j -lt $names.Count; $j++) {
            $change = Get-ImageChange $files[$i] $files[$j]
            if ($change -lt $least) { $least = $change; $pair = "$($names[$i]) and $($names[$j])" }
        }
    }
    $fallback = Get-ImageChange $files[0] $files[$names.Count]
    # Everforest Light and Solarized Light both stand on a cream background and
    # differ in their text and main colors: 4.7 percent of a 1600x900 screen.
    Add-Result -Id "TH1" -Title "The bundled themes" -Expect "every two of the eight pictures differ; the picture of a saved 'CodeWiki Violet' is that of GitHub Dark Dimmed" `
        -Status $(if ($least -ge 0.02 -and $fallback -le 0.01) { "pass" } else { "fail" }) -Shots $taken `
        -Observed "started on each saved theme at 992x688: the two most alike are $pair, $([math]::Round($least * 100, 1)) percent of the screen apart; 'CodeWiki Violet' (gone since 0.8.0) against GitHub Dark Dimmed: $([math]::Round($fallback * 100, 1)) percent; theme.txt after each start: $($kept -join ' | '); read the screenshots: each theme has a main color of its own, the dark ones sit at a soft slate level and not near black, and every text is readable"
}

# Below Info the logger keeps only the records of CodeLore's crates and of GPUI
# (cl_core::logs::kept). 0.7.0 let ureq's Trace lines through: every byte it
# sent, the Authorization header with the backend's token included.
Test-Case "LT1" "No token in a Trace log" "with the log level at Trace the app's log holds lines below Info, and neither the backend's token nor an Authorization header" {
    Invoke-GuestScript -Script "New-Item -ItemType Directory -Force `"`$env:APPDATA\CodeLore`" | Out-Null; Set-Content `"`$env:APPDATA\CodeLore\log_level.txt`" 'trace' -NoNewline" | Out-Null
    try {
        Start-GuestApp -Arguments $guestRepo, "_HOME"
        Wait-AppPage -TimeoutSec 20
        Hold-For 8 -Reason "LT1: the app asks its backend for the status every five seconds, each request a line at Trace"
        Stop-GuestApp
    } finally {
        Invoke-GuestScript -Script 'Remove-Item "$env:APPDATA\CodeLore\log_level.txt" -ErrorAction SilentlyContinue' | Out-Null
    }
    # Both files: a log at Trace can pass its megabyte and be moved aside.
    $run = Invoke-GuestScript -TimeoutSec 120 -Script @'
$token = (Get-Content (Join-Path $env:LOCALAPPDATA 'CodeLore\backend.json') -Raw | ConvertFrom-Json).token
$lines = @(Get-Content (Join-Path $env:LOCALAPPDATA 'CodeLore\logs\app.old.log'), (Join-Path $env:LOCALAPPDATA 'CodeLore\logs\app.log') -ErrorAction SilentlyContinue)
"token known: $([bool]$token)"
"lines: $($lines.Count)"
"below info: $(@($lines | Where-Object { $_ -match '^\S+Z (DEBUG|TRACE) ' }).Count)"
"with the token: $(@($lines | Where-Object { $token -and $_.Contains($token) }).Count)"
"authorization: $(@($lines | Where-Object { $_ -match '(?i)authorization' }).Count)"
"other crates below info: $(@($lines | Where-Object { $_ -match '^\S+Z (DEBUG|TRACE) (ureq|rustls)' }).Count)"
'@
    $read = { param($name) if ($run.Output -match "(?m)^${name}: (\S+)") { $Matches[1] } else { "" } }
    $ok = (& $read "token known") -eq "True" -and [int]("0" + (& $read "below info")) -gt 0 -and (& $read "with the token") -eq "0" -and (& $read "authorization") -eq "0" -and (& $read "other crates below info") -eq "0"
    Add-Result -Id "LT1" -Title "No token in a Trace log" -Expect "lines below Info are there; none holds the token, 'authorization', or comes from ureq or rustls" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Output $run.Output `
        -Observed "log_level.txt set to trace, the app run on the wiki map for some seconds: $(& $read 'lines') lines in app.log and app.old.log, $(& $read 'below info') below Info; lines with the backend's token: $(& $read 'with the token'); lines with 'authorization': $(& $read 'authorization'); Debug or Trace lines of ureq or rustls: $(& $read 'other crates below info')"
}

# ---------------------------------------------------------------- HM, Home
# A folder can be away for a while (a drive, a share). The project must stay
# registered and be listed apart, not be forgotten.
Test-Case "HM1" "A project whose folder is gone stays on Home" "it is still registered and Home lists it under 'Folder not found'" {
    $gone = "$guestHome\repos\gone-demo"
    Invoke-GuestScript -Script "New-Item -ItemType Directory -Force '$gone\.git' | Out-Null; Set-Content '$gone\lib.rs' 'pub fn demo() {}'" | Out-Null
    Start-GuestApp -Arguments $gone
    Wait-AppPage -TimeoutSec 12
    Hold-For 1.5 -Reason "the page's entrance animation"
    Stop-GuestApp
    Invoke-GuestScript -Script "Remove-Item -Recurse -Force '$gone'" | Out-Null
    Start-GuestApp -Arguments $guestRepo
    Wait-AppPage -TimeoutSec 12
    Hold-For 1.5 -Reason "the page's entrance animation"
    $shot = Shot "home-folder-not-found"
    if ($GuideShots) {
        # HM2 finds Remove from the window's own size, so the guide's size here does not move it.
        $guideInfo = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 8 -Width 1536 -Height 820
        Wait-ScreenSettled -TimeoutSec 3
        Save-GuideShot -Name "home-folder-not-found.png" -Info $guideInfo
    }
    $probe = Get-Probe "home-folder-not-found" -Quick
    $entry = @(Get-Registered $probe | Where-Object { $_.name -eq "gone-demo" })
    Add-Result -Id "HM1" -Title "A project whose folder is gone stays on Home" -Expect "gone-demo is still registered, marked as not present" `
        -Status $(if ($entry.Count -eq 1 -and $entry[0].present -eq $false) { "pass" } else { "fail" }) -Shots @($shot) `
        -Observed "registered a folder, deleted it, started the app on another project; the backend lists: $((Get-Registered $probe | ForEach-Object { "$($_.name) (present $($_.present))" }) -join ', '); read the screenshot for the heading and the Remove button"
}

Test-Case "HM2" "Remove a project whose folder is gone" "a click on Remove takes it off the list" {
    # Where Remove is with one recent project and one missing. Since 0.6.0 Home has a search
    # field above the list, which moved the rows down 70 px: read off
    # 131-home-folder-not-found.png of report\vm-rig-full-1 (2026-11-27, window 1536x820 at
    # (32,12)): the button's centre is 285 px left of the client area's right edge and 636 px
    # below its top. Home's column is at most 1040 wide and centred (reading.rs: WIDE_MEASURE,
    # gutter), so the distance from the right edge is the gutter plus 37, whatever the window's
    # width; the height does not depend on it unless the line above Remove wraps, which it
    # does not above about 1100 px.
    $info = Get-GuestWindowInfo "codelore-app"
    if (-not $info) { throw "the app has no window" }
    $gutter = [math]::Max(24, ($info.Width / $info.Scale - 1040) / 2)
    $x = $info.Right - [int](($gutter + 37) * $info.Scale); $y = $info.Top + [int](636 * $info.Scale)
    Send-RestedClick -X $x -Y $y
    Wait-ScreenSettled -TimeoutSec 5
    $shot = Shot "home-project-removed"
    $probe = Get-Probe "home-project-removed" -Quick
    $left = @(Get-Registered $probe | Where-Object { $_.name -eq "gone-demo" })
    Stop-GuestApp
    Add-Result -Id "HM2" -Title "Remove a project whose folder is gone" -Expect "gone-demo is no longer registered; cl-core is" `
        -Status $(if ($left.Count -eq 0 -and (Get-Registered $probe | Where-Object { $_.name -eq "cl-core" })) { "pass" } else { "fail" }) -Shots @($shot) `
        -Observed "clicked Remove at ($x,$y); the backend now lists: $((Get-Registered $probe | ForEach-Object { $_.name }) -join ', ')"
}

# ---------------------------------------------------------------- HM3 and HM4, the buttons of a Recent projects row (0.7.0)
# Every row of Recent projects ends with two round icon buttons (live.rs
# home_doc, doc_view.rs draw_row): a shield that keeps coding agents out of
# the project (outlined: agents may use it; filled: kept from them) and a
# close icon, "Remove from list". The cases start the app on a project of
# their own, which is then the open one and the first row.
#
# Where the buttons are, read off 131-home-folder-not-found.png of
# report\vm-test-2026-11-28-0.6.1 (window 1536x820 at (32,12)) and the code:
# the first row's middle is 465 px below the client area's top; the row's
# content ends 17 px inside Home's column (the card's border, list.rs INSET
# and PADDING), and a small icon button is 28 px wide (button.rs
# icon_button_metrics), so the close icon's centre is the gutter plus 31 px
# from the right edge and the shield's the gutter plus 59. The open project
# of these cases has no wiki, and Home then shows the notice "row-demo has no
# wiki yet" above the search field, which moves everything below it 64 px
# down (03-home-row-shield-hover.png of report\vm-proof-2026-11-28-0.7.0: the
# first row's middle at screen y 541, the icons at x 1261 and 1289).
function Get-HomeRowButton {
    param(
        [Parameter(Mandatory)]$Info,
        [Parameter(Mandatory)][ValidateSet("agents", "remove")][string]$Which,
        # Home shows the "no wiki yet" notice of the open project.
        [switch]$Notice
    )
    $gutter = [math]::Max(24, ($Info.Width / $Info.Scale - 1040) / 2)
    $inset = if ($Which -eq "remove") { 31 } else { 59 }
    $down = if ($Notice) { 465 + 64 } else { 465 }
    @(($Info.Right - [int](($gutter + $inset) * $Info.Scale)), ($Info.Top + [int]($down * $Info.Scale)))
}
$rowDemo = "$guestHome\repos\row-demo"
# The folders agents-off.json names, or "(no file)".
$readKept = 'if (Test-Path "$env:LOCALAPPDATA\CodeLore\agents-off.json") { "kept: " + (@((Get-Content "$env:LOCALAPPDATA\CodeLore\agents-off.json" -Raw | ConvertFrom-Json).folders) -join " | ") } else { "kept: (no file)" }'

Test-Case "HM3" "The shield on a project's row keeps agents out" "a click on the shield of a Recent projects row adds the folder to agents-off.json; a second click takes it out again" {
    Invoke-GuestScript -Script "New-Item -ItemType Directory -Force '$rowDemo\.git' | Out-Null; Set-Content '$rowDemo\lib.rs' 'pub fn demo() {}'" | Out-Null
    Start-GuestApp -Arguments $rowDemo
    Wait-AppPage -TimeoutSec 12
    Hold-For 1.5 -Reason "the page's entrance animation"
    $info = Get-GuestWindowInfo "codelore-app"
    if (-not $info) { throw "the app has no window" }
    $x, $y = Get-HomeRowButton -Info $info -Which agents -Notice
    $before = (Invoke-GuestScript -InProcess -Script $readKept).Output.Trim()
    Move-Pointer -X $x -Y $y
    Hold-For 1.5 -Reason "the tooltip's delay"
    $a = Shot "home-row-shield-hover"
    Send-RestedClick -X $x -Y $y
    $kept = [bool](Wait-Until -What "agents-off.json names row-demo" -TimeoutSec 6 -IntervalMs 500 { (Invoke-GuestScript -InProcess -Script $readKept).Output -match "row-demo" })
    Wait-ScreenSettled -TimeoutSec 3
    $b = Shot "home-row-kept"
    $during = (Invoke-GuestScript -InProcess -Script $readKept).Output.Trim()
    Send-RestedClick -X $x -Y $y
    $free = [bool](Wait-Until -What "agents-off.json no longer names row-demo" -TimeoutSec 6 -IntervalMs 500 { (Invoke-GuestScript -InProcess -Script $readKept).Output -notmatch "row-demo" })
    Wait-ScreenSettled -TimeoutSec 3
    $c = Shot "home-row-let-in"
    $after = (Invoke-GuestScript -InProcess -Script $readKept).Output.Trim()
    Stop-GuestApp
    Add-Result -Id "HM3" -Title "The shield on a project's row keeps agents out" -Expect "after the first click agents-off.json names row-demo, after the second it does not; read the screenshots for the two icons at the row's end, the tooltip, the filled shield and 'Kept from agents' in the row" `
        -Status $(if ($before -notmatch "row-demo" -and $kept -and $free) { "pass" } else { "fail" }) -Shots @($a, $b, $c) `
        -Observed "the app started on row-demo; shield at ($x,$y); before: '$before'; after one click: '$during' (kept: $kept); after a second click: '$after' (let in: $free)"
}

Test-Case "HM4" "Remove takes a project off Home's recent list" "a click on the close icon of a Recent projects row removes the project from the backend's list; its folder stays, and opening it again brings it back under the same id" {
    Invoke-GuestScript -Script "New-Item -ItemType Directory -Force '$rowDemo\.git' | Out-Null; Set-Content '$rowDemo\lib.rs' 'pub fn demo() {}'" | Out-Null
    Start-GuestApp -Arguments $rowDemo
    Wait-AppPage -TimeoutSec 12
    Hold-For 1.5 -Reason "the page's entrance animation"
    $info = Get-GuestWindowInfo "codelore-app"
    if (-not $info) { throw "the app has no window" }
    $x, $y = Get-HomeRowButton -Info $info -Which remove -Notice
    $first = @(Get-Registered (Get-Probe "home-row-before-remove" -Quick) | Where-Object { $_.name -eq "row-demo" })
    Move-Pointer -X $x -Y $y
    Hold-For 1.5 -Reason "the tooltip's delay"
    $a = Shot "home-row-remove-hover"
    Send-RestedClick -X $x -Y $y
    Wait-ScreenSettled -TimeoutSec 5
    $b = Shot "home-row-removed"
    $probe = Get-Probe "home-row-removed" -Quick
    $left = @(Get-Registered $probe | Where-Object { $_.name -eq "row-demo" })
    $core = @(Get-Registered $probe | Where-Object { $_.name -eq "cl-core" })
    $onDisk = (Invoke-GuestScript -InProcess -Script "Test-Path '$rowDemo\lib.rs'").Output.Trim()
    Stop-GuestApp
    # Opening the folder again registers it under the id it had.
    Start-GuestApp -Arguments $rowDemo
    Wait-AppPage -TimeoutSec 12
    Hold-For 1.5 -Reason "the page's entrance animation"
    $back = @(Get-Registered (Get-Probe "home-row-back" -Quick) | Where-Object { $_.name -eq "row-demo" })
    $c = Shot "home-row-back"
    # Leave Home as the cases after this one expect it: off the list again, and the folder gone.
    Send-RestedClick -X $x -Y $y
    Wait-ScreenSettled -TimeoutSec 5
    $last = @(Get-Registered (Get-Probe "home-row-removed-again" -Quick) | Where-Object { $_.name -eq "row-demo" })
    Stop-GuestApp
    Invoke-GuestScript -Script "Remove-Item -Recurse -Force '$rowDemo' -ErrorAction SilentlyContinue" | Out-Null
    $sameId = $first.Count -eq 1 -and $back.Count -eq 1 -and $first[0].id -and $first[0].id -eq $back[0].id
    Add-Result -Id "HM4" -Title "Remove takes a project off Home's recent list" -Expect "row-demo is registered, then not; cl-core stays; the folder's file is still on disk; opened again it is registered under the same id; a second Remove takes it off again" `
        -Status $(if ($first.Count -eq 1 -and $left.Count -eq 0 -and $core.Count -eq 1 -and $onDisk -eq "True" -and $sameId -and $last.Count -eq 0) { "pass" } else { "fail" }) -Shots @($a, $b, $c) `
        -Observed "the app started on row-demo (registered: $($first.Count), id $($first[0].id)); clicked the close icon at ($x,$y): registered $($left.Count), cl-core $($core.Count), lib.rs on disk: $onDisk; opened again: registered $($back.Count), id $($back[0].id) (the same: $sameId); removed again: registered $($last.Count); read the screenshots for the tooltip 'Remove from list' and for Home after the removal (the open project closes)"
}

# ---------------------------------------------------------------- HS1 to HS3, Home's search and Open recent (0.6.0)
# Home has a search field above its list once a project has been opened. Since
# 0.9.0 (ROADMAP M11, "Search in less room") it filters the list of recent
# projects in place, with no drop-down: typing keeps the matching rows and
# highlights the first (app/search.rs filter_recent, live::home_matches), Up
# and Down move the highlight, Enter opens the highlighted project, Escape
# empties the field and the whole list comes back (home_search_key). The
# toolbar's Open recent button lists the other recent projects. The field has
# the focus when Home is shown, and Ctrl+K must still open the palette from
# it (broken in the first 0.6.0 build).
# Two projects are opened for these cases, each from a folder with an empty
# .git; the last of HS1 to HS3 that runs removes them.
function Initialize-GuestBackend {
    if (-not (Get-GuestBackendState | Where-Object { $_.Health -eq 200 })) { Start-GuestBackendOutside | Out-Null }
}

# Make a folder under the guest's repos and open it in the app once, so that it
# is registered and among the recent projects, as a user opens a folder.
function Register-GuestProject {
    param([Parameter(Mandatory)][string]$Name)
    $dir = "$guestHome\repos\$Name"
    Invoke-GuestScript -Script "New-Item -ItemType Directory -Force '$dir\.git' | Out-Null; Set-Content '$dir\lib.rs' 'pub fn demo() {}'" | Out-Null
    Stop-GuestApp
    Start-GuestApp -Arguments $dir
    Wait-AppPage -TimeoutSec 15
    Hold-For 1.5 -Reason "the page's entrance animation"
    Stop-GuestApp
    $dir
}

# Take the registered projects of these names off the list and delete their folders.
function Remove-GuestProjects {
    param([Parameter(Mandatory)][string[]]$Name)
    Initialize-GuestBackend
    $names = ($Name | ForEach-Object { "'$_'" }) -join ", "
    Invoke-GuestBackendScript -Script (@'
foreach ($name in @({{NAMES}})) {
    $id = Get-RepoId $name
    if ($id) { Invoke-Backend DELETE "/v1/repos/$id" | Out-Null }
    Remove-Item -Recurse -Force (Join-Path '{{ROOT}}' $name) -ErrorAction SilentlyContinue
}
'@).Replace('{{NAMES}}', $names).Replace('{{ROOT}}', "$guestHome\repos") | Out-Null
}

# Wait until the app's log says "repository: <Name>" in a line stamped after -After. Returns the
# line, or null at the deadline.
function Wait-AppRepository {
    param([Parameter(Mandatory)][string]$Name, [Parameter(Mandatory)][DateTimeOffset]$After, [double]$TimeoutSec = 10)
    $log = Get-AppLogPath
    Wait-Until -What "the app logs 'repository: $Name' after the action" -TimeoutSec $TimeoutSec -IntervalMs 1000 {
        $run = Invoke-GuestScript -InProcess -TimeoutSec 60 -Script "Get-Content -LiteralPath '$log' -ErrorAction SilentlyContinue | Select-String 'repository: $Name' | ForEach-Object { `$_.Line }"
        $fresh = @($run.Output -split "`r?`n" | Where-Object { $_ -match '^(\S+Z)\s' -and [DateTimeOffset]::Parse($Matches[1]) -ge $After })
        if ($fresh) { $fresh[-1] }
    }
}

$hsNames = "hs-alpha", "hs-beta"
$hsReady = $false
# The hs project opened last, which heads Home's list and the Open recent menu: hs-beta after the
# registration, hs-alpha once HS1 has opened it.
$hsNewest = "hs-beta"
function Initialize-HsProjects {
    if ($script:hsReady) { return }
    foreach ($name in $hsNames) { [void](Register-GuestProject $name) }
    $script:hsReady = $true
    $script:hsNewest = $hsNames[-1]
}
# The projects go with the last case of the group that runs.
function Complete-HsCase {
    param([string]$Id)
    $order = @("HS1", "HS2", "HS3", "HS4")
    $at = [array]::IndexOf($order, $Id)
    $later = @($order | Select-Object -Skip ($at + 1) | Where-Object { Test-Selected $_ })
    if ($later.Count -eq 0 -and $script:hsReady) {
        Stop-GuestApp
        Remove-GuestProjects $hsNames
        $script:hsReady = $false
    }
}

Test-Case "HS1" "Home's search filters recent projects" "typing in the field keeps the matching projects in Home's list, the first highlighted; Escape empties the field and the whole list is back; Down moves the highlight and Enter opens that project (the app's log says so)" {
    Initialize-HsProjects
    Stop-GuestApp
    Start-GuestApp -Arguments $guestRepo, "home:"
    Wait-AppPage -TimeoutSec 15
    Hold-For 1.5 -Reason "the page's entrance animation"
    $info = Get-GuestWindowInfo "codelore-app"
    if (-not $info) { throw "the app has no window" }
    # The field is the page's first control; a click in it takes its focus whatever the start did
    # (HS3 tests the start without a click). The column is centred; the field is at 253 px.
    Send-RestedClick -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + [int](253 * $info.Scale))
    Wait-ScreenSettled -TimeoutSec 1
    $empty = Shot "home-search-empty"
    Send-Text "hs-"; Wait-ScreenSettled -TimeoutSec 3
    $typed = Shot "home-search-filtered"
    Send-Keys "down"; Wait-ScreenSettled -TimeoutSec 1
    $chosen = Shot "home-search-down"
    Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 2
    $escaped = Shot "home-search-escape"
    # Compared on the rows of Home's list (they start 429 px below the window's top at this size,
    # under 'Recent projects'), in the page's column, not over the whole window: with a graphics
    # card the backdrop drifts in the margins. Filtered, cl-core's row gives way to hs-beta's and
    # the third row goes.
    $rows = @(($info.Left + [int]($info.Width / 2) - [int](400 * $info.Scale)), ($info.Top + [int](435 * $info.Scale)), [int](800 * $info.Scale), [int](165 * $info.Scale))
    $filtered = Get-ImageChange (Join-Path $shots $empty) (Join-Path $shots $typed) -Region $rows
    $restored = Get-ImageChange (Join-Path $shots $typed) (Join-Path $shots $escaped) -Region $rows
    $back = Get-ImageChange (Join-Path $shots $empty) (Join-Path $shots $escaped) -Region $rows
    # Again: typing highlights the first match (hs-beta, opened last), Down moves the highlight to
    # the second (hs-alpha), Enter opens it.
    Send-Text "hs-"; Wait-ScreenSettled -TimeoutSec 3
    Send-Keys "down"; Wait-ScreenSettled -TimeoutSec 1
    $after = Get-GuestUtcNow
    Send-Keys "enter"
    $line = Wait-AppRepository -Name "hs-alpha" -After $after
    if ($line) { $script:hsNewest = "hs-alpha" }
    Wait-ScreenStill -TimeoutSec 4 -MinSec 1.5 -QuietMs 800 -What "the opened project is drawn"
    $opened = Shot "home-search-opened"
    $ok = $filtered -ge 0.03 -and $restored -ge 0.03 -and $back -lt 0.01 -and [bool]$line
    Add-Result -Id "HS1" -Title "Home's search filters recent projects" -Expect "typing 'hs-' leaves hs-beta (highlighted) and hs-alpha in Home's list; Escape empties the field and the whole list is back; typed again, Down, Enter opens hs-alpha" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($empty, $typed, $chosen, $escaped, $opened) `
        -Observed "typed 'hs-' with hs-alpha and hs-beta opened before: $([math]::Round($filtered * 100, 1)) percent of the list's rows changed; Down; Escape: $([math]::Round($restored * 100, 1)) percent changed back, $([math]::Round($back * 100, 1)) percent from the empty field; typed again, Down, Enter: the app's log says '$line'; read the screenshots: the empty field over cl-core (open now), hs-beta, hs-alpha; the list filtered to hs-beta (highlighted) and hs-alpha; hs-alpha highlighted after Down; the empty field and all three rows again; hs-alpha opened"
    Stop-GuestApp
    Complete-HsCase "HS1"
}

Test-Case "HS2" "The toolbar's Open recent menu" "the button opens a menu of the other recent projects; a click on a row opens that project" {
    Initialize-HsProjects
    Stop-GuestApp
    $info = Show-TabWindow
    $x, $y = Get-LayoutPoint -Info $info -Name "recentIcon"
    Send-RestedClick -X $x -Y $y
    Wait-ScreenSettled -TimeoutSec 2
    $menu = Shot "open-recent-menu"
    $x, $y = Get-LayoutPoint -Info $info -Name "recentRow1"
    $after = Get-GuestUtcNow
    Send-RestedClick -X $x -Y $y
    # The menu lists the project opened last first: hs-beta after the registration, hs-alpha
    # after HS1 opened it.
    $first = $script:hsNewest
    $line = Wait-AppRepository -Name $first -After $after
    Wait-ScreenStill -TimeoutSec 4 -MinSec 1.5 -QuietMs 800 -What "the opened project is drawn"
    $opened = Shot "open-recent-opened"
    Add-Result -Id "HS2" -Title "The toolbar's Open recent menu" -Expect "a menu under the button with hs-alpha and hs-beta (not the open cl-core), the one opened last first; a click on its first row opens that project" `
        -Status $(if ($line) { "pass" } else { "fail" }) -Shots @($menu, $opened) `
        -Observed "window placed at 992x688 on cl-core's wiki map; clicked the Open recent button, then the menu's first row ($first, opened last) at the layout point recentRow1: the app's log says '$line'; read the first screenshot: a menu under the button listing the recent projects other than cl-core, $first first"
    Stop-GuestApp
    Complete-HsCase "HS2"
}

Test-Case "HS3" "Ctrl+K from Home's search field" "right after a start from the Start menu on Home, with no click, Ctrl+K opens the palette over the page" {
    Initialize-HsProjects
    Stop-GuestApp
    $search = Start-FromStartMenu
    $before = Shot "home-search-focused"
    Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
    $after = Shot "palette-from-home-search"
    $change = Get-ImageChange (Join-Path $shots $before) (Join-Path $shots $after)
    Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 2
    $closed = Shot "palette-from-home-search-closed"
    $again = Get-ImageChange (Join-Path $shots $before) (Join-Path $shots $closed)
    Add-Result -Id "HS3" -Title "Ctrl+K from Home's search field" -Expect "the palette opens over Home with no click first; Escape closes it" `
        -Status $(if ($change -ge 0.03 -and $again -lt $change / 2) { "pass" } else { "fail" }) -Shots @($search, $before, $after, $closed) `
        -Observed "Home started from the Start menu with several projects opened before, no click; Ctrl+K changed $([math]::Round($change * 100, 1)) percent of the window, Escape left $([math]::Round($again * 100, 1)) percent changed from the start; read the screenshots: the palette's box over Home, and the search field with its focus before it"
    Stop-GuestApp
    Complete-HsCase "HS3"
}

# HS4: a click on a project's row of Home's Recent projects opens it, and the keys must still work then. The
# 0.11.0 hunt found Ctrl+K dead after such a click (a click on the search field gave the keyboard back).
# The page is the one Home shows with cl-core open, the list's first row at 465 px from the window's top (HM3
# measured it); a Home with a notice above the list has it 64 px lower, so that is the second try.
Test-Case "HS4" "Keys work after opening a recent project from Home" "a click on a row of Home's Recent projects opens that project; Ctrl+K, with no click first, then opens the palette over the page" {
    Initialize-HsProjects
    Stop-GuestApp
    Start-GuestApp -Arguments $guestRepo, "home:"
    Wait-AppPage -TimeoutSec 15
    Hold-For 1.5 -Reason "the page's entrance animation"
    $info = Get-GuestWindowInfo "codelore-app"
    if (-not $info) { throw "the app has no window" }
    $homeShot = Shot "recent-row-home"
    $opened = $null
    $at = ""
    foreach ($down in 0, 64) {
        $x = $info.Left + [int]($info.Width / 2)
        $y = $info.Top + [int]((465 + $down) * $info.Scale)
        $nav = Get-AppLogMark
        Send-RestedClick -X $x -Y $y
        $opened = Wait-AppPage -Navigated -Since $nav -TimeoutSec 5 -PassThru
        if ($opened) { $at = "($x,$y)"; break }
    }
    Wait-ScreenStill -TimeoutSec 4 -MinSec 1.5 -QuietMs 800 -What "the opened project is drawn"
    # Who has the keyboard right before the key, with no click to give it back (as BK3 does).
    $fore = Get-GuestForeground
    $foreText = if ($fore) { "$($fore.Process) '$($fore.Title)'" } else { "no window" }
    $beforeKey = Shot "recent-row-opened"
    Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
    $palette = Shot "recent-row-palette"
    $change = Get-ImageChange (Join-Path $shots $beforeKey) (Join-Path $shots $palette)
    Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 2
    $problems = @()
    if (-not $opened) { $problems += "no click on the list's first row (tried 465 and 529 px from the window's top) drew a page: the app's log shows no navigation" }
    if ($change -lt 0.03) { $problems += "Ctrl+K left the window as it was ($([math]::Round($change * 100, 1)) percent changed): the palette did not open; the keyboard was with $foreText" }
    Add-Result -Id "HS4" -Title "Keys work after opening a recent project from Home" -Expect "a click on Home's first Recent projects row draws a page; Ctrl+K with no click first opens the palette (3 percent or more of the window changes)" `
        -Status $(if ($problems) { "fail" } else { "pass" }) -Shots @($homeShot, $beforeKey, $palette) -Output ($opened) `
        -Observed "the app started on Home with cl-core open; clicked the first Recent projects row at $(if ($at) { $at } else { 'no point that opened a page' }): the app's log says '$opened'; keyboard before Ctrl+K: $foreText; Ctrl+K changed $([math]::Round($change * 100, 1)) percent of the window; $(if ($problems) { $problems -join '; ' } else { 'the palette opened' }); read the screenshots: 1 Home with its Recent projects list, 2 the page the click opened, 3 the same with the palette's box over it"
    Stop-GuestApp
    Complete-HsCase "HS4"
}

# ---------------------------------------------------------------- OU1, the clickable outline (0.6.0)
# The details pane lists the note's ## headings. A click on an entry glides the
# body to the heading and keeps the entry lit; the wheel then moves the lit
# entry with what is read (outline.rs). Compared by regions of the screenshots:
# the note's body and the details pane. The background graph is off so that a
# card's drift does not move either.
Test-Case "OU1" "The outline in the details pane is clickable" "a click on an entry moves the note's body to its heading and lights it; the wheel moves the lit entry" {
    if (-not $noteName) { throw "D2 produced no note to open" }
    Stop-GuestApp
    Invoke-GuestScript -Script 'New-Item -ItemType Directory -Force "$env:APPDATA\CodeLore" | Out-Null; Set-Content "$env:APPDATA\CodeLore\backdrop.txt" off -NoNewline' | Out-Null
    try {
        Start-GuestApp -Arguments $guestRepo, $noteName
        Wait-AppPage -TimeoutSec 15
        Hold-For 1.5 -Reason "the page's entrance animation"
        $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
        if (-not $info) { throw "the app has no window" }
        Wait-ScreenSettled -TimeoutSec 3
        $body = @(($info.Left + [int](300 * $info.Scale)), ($info.Top + [int](150 * $info.Scale)), [int](420 * $info.Scale), [int](520 * $info.Scale))
        $pane = @(($info.Left + $info.Width - [int](260 * $info.Scale)), ($info.Top + [int](150 * $info.Scale)), [int](260 * $info.Scale), [int](520 * $info.Scale))
        $top = Shot "outline-top"
        # The entry's height depends on the lines of the note's summary above the outline:
        # the layout point is the fourth entry of a note with a two-line summary; the next
        # tries are its neighbours.
        $clicked = $null; $moved = 0; $jumped = $null
        foreach ($dy in 0, -36, 36, -72, 72) {
            $x, $y = Get-LayoutPoint -Info $info -Name "outlineItems"
            $y += [int]($dy * $info.Scale)
            $before = Shot "outline-before-click"
            Send-RestedClick -X $x -Y $y
            Wait-ScreenStill -TimeoutSec 4 -MinSec 1.5 -QuietMs 800 -What "the body glides to the heading"
            $jumped = Shot "outline-clicked"
            $moved = Get-ImageChange (Join-Path $shots $before) (Join-Path $shots $jumped) -Region $body
            if ($moved -ge 0.05) { $clicked = @($x, $y); break }
        }
        # Pointer over the body; the wheel scrolls it back up through the sections.
        Move-Pointer -X ($info.Left + [int](520 * $info.Scale)) -Y ($info.Top + [int](400 * $info.Scale))
        Wait-ScreenSettled -TimeoutSec 1
        Send-Scroll 10; Wait-ScreenStill -TimeoutSec 4 -MinSec 1 -QuietMs 800 -What "the body stops after the wheel"
        $scrolled = Shot "outline-wheel-up"
        $bodyWheel = Get-ImageChange (Join-Path $shots $jumped) (Join-Path $shots $scrolled) -Region $body
        $paneWheel = Get-ImageChange (Join-Path $shots $jumped) (Join-Path $shots $scrolled) -Region $pane
        $ok = [bool]$clicked -and $bodyWheel -ge 0.05 -and $paneWheel -ge 0.01
        Add-Result -Id "OU1" -Title "The outline in the details pane is clickable" -Expect "a click on an outline entry moves the body; the wheel then moves the body and the lit entry" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($top, $jumped, $scrolled) `
            -Observed "note '$noteName' at 992x688; clicked an entry at $(if ($clicked) { "($($clicked[0]),$($clicked[1]))" } else { 'no point' }): $([math]::Round($moved * 100, 1)) percent of the body changed; wheel up 10 notches: $([math]::Round($bodyWheel * 100, 1)) percent of the body and $([math]::Round($paneWheel * 100, 1)) percent of the details pane changed; read the screenshots: the second shows the clicked heading at the top of the body with its entry lit, the third an earlier section with a different entry lit"
    } finally {
        Stop-GuestApp
        Invoke-GuestScript -Script 'Remove-Item "$env:APPDATA\CodeLore\backdrop.txt" -ErrorAction SilentlyContinue' | Out-Null
    }
}

# ---------------------------------------------------------------- 0.9.0: coverage, proposal review, switches, motion, find, filter
# Cases for what 0.9.0 adds to the window. They need only the setup (C1, C5, D2, E1, P1, E3:
# an installation, the wiki of cl-core, a backend) and build what else they stand on, so each
# can run alone with -Only and all are in $NoGpuCases. A demo crate is made by the guest
# helpers below ($pvGuest), written once for every case that needs a repository with a wiki and
# a proposal; guest scripts run in Windows PowerShell 5.1 and print nothing at all when they
# do not parse ("${what}: ..." and no "$what: ...").
#
# Where the app's controls are on the Settings page is a guess until a picture has been read
# (layout entries below, marked "0.9.0, a guess"): a case that clicks one proves by a file in
# the guest's data folder whether the click hit, and says "note" with the picture when it did
# not, so that the position can be set from the screenshot. Every picture is taken without the
# click where a file can put the app in the state (the switch off, the mode "all").

# The text of a setting file in the guest: in the data folder (%LOCALAPPDATA%\CodeLore, where the
# backend, the hooks and the command line read) or in the preferences (%APPDATA%\CodeLore, the
# window's own). "(none)" when the file is not there.
function Get-GuestSetting {
    param([Parameter(Mandatory)][string]$Name, [ValidateSet("data", "prefs")][string]$Where = "data")
    $root = if ($Where -eq "data") { '$env:LOCALAPPDATA' } else { '$env:APPDATA' }
    $run = Invoke-GuestScript -InProcess -TimeoutSec 60 -Script ('$f = Join-Path {{ROOT}} ''CodeLore\{{NAME}}''; if (Test-Path $f) { (Get-Content $f -Raw).Trim() } else { ''(none)'' }'.Replace('{{ROOT}}', $root).Replace('{{NAME}}', $Name))
    $run.Output.Trim()
}

# Write a setting file in the guest, or take it away with "(none)".
function Set-GuestSetting {
    param([Parameter(Mandatory)][string]$Name, [Parameter(Mandatory)][string]$Value, [ValidateSet("data", "prefs")][string]$Where = "data")
    $root = if ($Where -eq "data") { '$env:LOCALAPPDATA' } else { '$env:APPDATA' }
    $body = if ($Value -eq "(none)") {
        'Remove-Item (Join-Path {{ROOT}} ''CodeLore\{{NAME}}'') -ErrorAction SilentlyContinue'
    } else {
        'New-Item -ItemType Directory -Force (Join-Path {{ROOT}} ''CodeLore'') | Out-Null; Set-Content (Join-Path {{ROOT}} ''CodeLore\{{NAME}}'') ''{{VALUE}}'' -NoNewline'
    }
    Invoke-GuestScript -Script $body.Replace('{{ROOT}}', $root).Replace('{{NAME}}', $Name).Replace('{{VALUE}}', $Value) | Out-Null
}

# CODELORE_MOTION_SCALE for the apps started next (a user variable, as U2 sets the update
# address): every motion lasts that many times as long, so that a capture finds it halfway.
# "" puts the variable away. A running app keeps the environment it started with.
function Set-GuestMotionScale {
    param([string]$Scale = "")
    $value = if ($Scale) { "'$Scale'" } else { '$null' }
    Invoke-GuestScript -Script "[Environment]::SetEnvironmentVariable('CODELORE_MOTION_SCALE', $value, 'User')" | Out-Null
}

# The rows of a screenshot's region as sums of brightness (every third pixel of a row), for
# Get-VerticalShift. -Region is left, top, width, height in the screenshot's pixels.
function Get-RowSignature {
    param([Parameter(Mandatory)][string]$Path, [Parameter(Mandatory)][int[]]$Region)
    Add-Type -AssemblyName System.Drawing
    $source = New-Object System.Drawing.Bitmap $Path
    try {
        $left = [math]::Max(0, $Region[0]); $top = [math]::Max(0, $Region[1])
        $width = [math]::Min($Region[2], $source.Width - $left); $height = [math]::Min($Region[3], $source.Height - $top)
        $box = New-Object System.Drawing.Rectangle $left, $top, $width, $height
        $crop = $source.Clone($box, [System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
        try {
            $data = $crop.LockBits((New-Object System.Drawing.Rectangle 0, 0, $width, $height), [System.Drawing.Imaging.ImageLockMode]::ReadOnly, [System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
            $bytes = New-Object byte[] ($data.Stride * $height)
            [System.Runtime.InteropServices.Marshal]::Copy($data.Scan0, $bytes, 0, $bytes.Length)
            $stride = $data.Stride
            $crop.UnlockBits($data)
        } finally { $crop.Dispose() }
    } finally { $source.Dispose() }
    $sums = New-Object 'int[]' $height
    for ($y = 0; $y -lt $height; $y++) {
        $sum = 0
        for ($x = 0; $x -lt ($width - 1); $x += 3) { $i = $y * $stride + $x * 3; $sum += $bytes[$i] + $bytes[$i + 1] + $bytes[$i + 2] }
        $sums[$y] = $sum
    }
    , $sums
}

# How many pixels down the content of a region moved between two screenshots: the offset
# (0 to -Max) at which the rows of -After, taken that far lower, best match the rows of -Before.
# Returns the offset and how well it fits (the mean difference of a row, in brightness units
# of one pixel; below about 6 is a match).
function Get-VerticalShift {
    param([Parameter(Mandatory)][string]$Before, [Parameter(Mandatory)][string]$After, [Parameter(Mandatory)][int[]]$Region, [int]$Max = 120)
    $first = Get-RowSignature $Before $Region
    $tall = @($Region[0], $Region[1], $Region[2], ($Region[3] + $Max))
    $second = Get-RowSignature $After $tall
    $columns = [math]::Max(1, [int](($Region[2] - 1) / 3))
    $rows = [math]::Min($first.Count, $Region[3])
    $best = 0; $least = [double]::MaxValue
    for ($d = 0; $d -le $Max; $d++) {
        if ($rows + $d -gt $second.Count) { break }
        $sum = 0.0
        for ($y = 0; $y -lt $rows; $y++) { $sum += [math]::Abs($first[$y] - $second[$y + $d]) }
        $mean = $sum / ($rows * $columns)
        if ($mean -lt $least) { $least = $mean; $best = $d }
    }
    [pscustomobject]@{ Shift = $best; Misfit = [math]::Round($least, 1) }
}

# What a guest script that builds and changes a small crate with a wiki starts with
# (Get-PvGuestScript puts the installed program in). The crate calc has two files, one of
# them cited by the note "Math Module". Initialize-PvRepo makes it and its wiki; with -Retire
# also two hand-written notes about files that a committed deletion then removes, which makes
# a retire proposal (needs git, committed by the script). Add-PvProposal edits the note by hand
# and changes the code under it; with -Sync it then runs `codelore update`, which queues one
# sync proposal (or applies it, with the mode "all"). Invoke-Cli returns a command's lines.
$pvGuest = @'
$ErrorActionPreference = 'Continue'
$exe = '{{EXE}}'
$git = "$env:ProgramFiles\Git\cmd\git.exe"
$env:Path = "$env:ProgramFiles\Git\cmd;$env:Path"
$plain = New-Object System.Text.UTF8Encoding $false
function Write-Text($path, $text) { New-Item -ItemType Directory -Force (Split-Path $path) | Out-Null; [IO.File]::WriteAllText($path, $text, $plain) }
function Invoke-Cli {
    param([string]$Dir, [string[]]$Arguments)
    Push-Location $Dir
    try { & $exe @Arguments 2>&1 | ForEach-Object { "$_" } } finally { Pop-Location }
}
function Invoke-Git {
    param([string]$Dir, [string[]]$Arguments)
    & $git -C $Dir -c user.name=Tester -c user.email=tester@example.com -c commit.gpgsign=false -c core.autocrlf=false @Arguments 2>&1 | Out-Null
}
function Initialize-PvRepo {
    # -Name is the package's name: the guide's pictures show it, so a case that is photographed
    # for the guide gives its folder's name instead of the default calc.
    param([string]$Dir, [switch]$Retire, [string]$Name = 'calc')
    Remove-Item -Recurse -Force $Dir -ErrorAction SilentlyContinue
    Write-Text (Join-Path $Dir 'Cargo.toml') "[package]`nname = `"$Name`"`ndescription = `"Small arithmetic helpers`"`n"
    Write-Text (Join-Path $Dir 'src\lib.rs') "//! Small arithmetic helpers.`npub mod math;`n"
    Write-Text (Join-Path $Dir 'src\math.rs') "//! Arithmetic helpers.`n`n/// Doubles a number.`npub fn double(x: u64) -> u64 { x * 2 }`n"
    if ($Retire) {
        foreach ($file in 'service', 'util') { Write-Text (Join-Path $Dir "legacy\$file.cfg") "# the $file settings`nname = $file`nmode = old`nretries = 3`n" }
    }
    Invoke-Cli $Dir @('init') | Out-Null
    Invoke-Cli $Dir @('update') | Out-Null
    if ($Retire) {
        # As ND2 does it: the hand-written notes come after the first sync and the second takes
        # them in; the deletion is synced uncommitted (the notes stay), then committed, then synced.
        $t = [string][char]96
        $hand = "---`ntags: [notes]`n---`n`n# {0}`n`n> Mine.`n`n{1}`n"
        Write-Text (Join-Path $Dir 'obsidian\06-Notes\Old Service.md') ($hand -f 'Old Service', "## Source`n`n- ${t}legacy/service.cfg${t}`n`nIt also reads ${t}legacy/util.cfg${t}.")
        Write-Text (Join-Path $Dir 'obsidian\06-Notes\Text Only.md') ($hand -f 'Text Only', "The helpers live in ${t}legacy/util.cfg${t}.")
        Invoke-Cli $Dir @('update') | Out-Null
        Invoke-Git $Dir @('init', '-q', '-b', 'main')
        Invoke-Git $Dir @('add', '-A')
        Invoke-Git $Dir @('commit', '-q', '-m', 'code, wiki and notes')
        Remove-Item (Join-Path $Dir 'legacy\service.cfg'), (Join-Path $Dir 'legacy\util.cfg')
        Invoke-Cli $Dir @('update') | Out-Null
        Invoke-Git $Dir @('add', '-A')
        Invoke-Git $Dir @('commit', '-q', '-m', 'retire legacy')
        Invoke-Cli $Dir @('update') | Out-Null
    }
}
function Add-PvProposal {
    param([string]$Dir, [string]$Word, [switch]$Sync)
    $note = Get-ChildItem (Join-Path $Dir 'obsidian') -Recurse -Filter 'Math Module.md' | Select-Object -First 1
    if (-not $note) { 'no note of math.rs'; return }
    if (-not ([IO.File]::ReadAllText($note.FullName) -match 'Mine\.')) { [IO.File]::AppendAllText($note.FullName, "`n## Gotchas`n`n- Mine.`n", $plain) }
    Write-Text (Join-Path $Dir 'src\math.rs') "//! Arithmetic helpers for the $Word.`n`n/// Doubles a number.`npub fn double(x: u64) -> u64 { x * 2 }`n"
    if ($Sync) { Invoke-Cli $Dir @('update') }
}
'@
function Get-PvGuestScript { $pvGuest.Replace('{{EXE}}', "$guestTarget\$($script:CliProgram).exe") }

# The crate of the window cases PV1 to PV3, made once and taken away after the last of them
# that runs (the way HS1 to HS3 share their projects). The app registers it when it opens it.
$pvUiDir = "$guestHome\repos\calc"
$pvUiReady = $false
function Initialize-PvUi {
    if ($script:pvUiReady) { return }
    $run = Invoke-GuestScript -TimeoutSec 600 -Script ((Get-PvGuestScript) + "`nInitialize-PvRepo '$($script:pvUiDir)'`n'built'")
    if ($run.Output -notmatch "built") { throw "the demo crate could not be made: $($run.Output) $($run.Stderr)" }
    $script:pvUiReady = $true
}
function Complete-PvUiCase {
    param([string]$Id)
    # In the order the cases run; the guide picture GS7 counts only when pictures are asked for.
    $order = @("PV1", "PV2", "PV3", "MT5")
    if ($GuideShots) { $order += "GS7" }
    $later = @($order | Select-Object -Skip ([array]::IndexOf($order, $Id) + 1) | Where-Object { Test-Selected $_ })
    if ($later.Count -eq 0 -and $script:pvUiReady) {
        Stop-GuestApp
        Remove-GuestProjects "calc"
        $script:pvUiReady = $false
    }
}

# Where controls are on Settings > Repositories (the window at 992x688 with its client area at
# screen (16,12), scale 1), in the app's pixels from the client area's top left. Measured on the
# pictures of report\vm-test-2026-12-11-0.9.0-gpu (1600x900) and -nogpu (1024x768), which agree
# to the pixel:
#   proposalSelect: the select "Who decides proposals", after $settingsNotches turns of the wheel
#                   down from the top of the page. 174-proposal-review-ask.png (nogpu 94): the
#                   select's border spans screen x 569 to 928 and y 350 to 389; its middle.
#   proposalConfirm: "Turn on anyway", the small text button of the red warning that comes under
#                   the select once Approve everything is chosen. Not in a picture yet: the alert's
#                   top is at screen y 561 and its right edge at x 958 in 178-settings-approve-
#                   everything-on.png (nogpu 98, the alert of the mode in force, same place), and
#                   gpui-mui's alert_action puts the button at its top right (6 + 4 px down, 8 px
#                   short of the 16 px padding), about 30 px high; a point 65 px in from its right
#                   end. Read proposal-review-armed.png of the next run and correct it if need be.
#   factsSwitch:    the switch of "Agents and edits", after twelve notches down (Y from the top).
#                   184-agents-facts-clicked-off.png (nogpu 104): its track spans screen x 570 to
#                   604 and y 422 to 434 (the thumb at x 586 to 604); its middle.
# 0.9.1 moved the controls (a setting's help takes the width its control leaves, and Proposal review
# has a caption under its menu). Measured again on the 0.9.1 full pass, client = screen - (16, 12):
#   proposalSelect: 176-proposal-review-ask.png, the select's border spans screen x 599 to 958 and
#                   y 268 to 307; its middle.
#   proposalConfirm: 180-settings-approve-everything-on.png, the alert now spans screen y 379 to 426
#                   (it was at 561), right edge at 958; the same offset from its top as before.
#   factsSwitch:    186-agents-facts-clicked-off.png, the track spans screen x 925 to 961 and y 408
#                   to 421, at the right of its row after the help; its middle.
$layout.proposalSelect = @(762, 276)
$layout.proposalConfirm = @(869, 392)
$layout.factsSwitch = @(927, 403)
$settingsNotches = 4

# ---------------------------------------------------------------- CV1 and CV2, the coverage page
# 0.9.0: a repository with no coverage report gets a page that says so and where to put one,
# not a red alert on the page it came from (pages.rs, no_coverage_page). With a report
# at lcov.info it shows the share, three tiles and the table of where more tests pay off most.
# The page is a view of its own ("coverage:") and a palette command ("Show coverage").
$cvDir = "$guestHome\repos\cv-demo"
Test-Case "CV1" "The coverage page of a repository with no report" "'This repository has no coverage report yet.' with the twelve places and the codelore coverage --report line, no red alert; by the view coverage: and by the palette's 'Show coverage'" {
    Stop-GuestApp
    $made = Invoke-GuestScript -TimeoutSec 600 -Script ((Get-PvGuestScript) + (@'
Initialize-PvRepo '{{DIR}}'
Get-ChildItem '{{DIR}}' -Recurse -File | Where-Object { $_.Name -match 'lcov|cobertura|coverage' } | ForEach-Object { 'report file: ' + $_.FullName }
'built'
'@).Replace('{{DIR}}', $cvDir))
    if ($made.Output -notmatch "built") { throw "the demo crate could not be made: $($made.Output) $($made.Stderr)" }
    Start-GuestApp -Arguments $cvDir, "coverage:"
    Wait-AppPage -TimeoutSec 20
    Hold-For 1.5 -Reason "the page's entrance animation"
    $viaView = Shot "coverage-empty-view"
    # The backend says "no report" with a 404; the page is drawn from that, not from an error.
    $api = Invoke-GuestBackendScript -Script (@'
$id = Get-RepoId 'cv-demo'
"repo: $id"
"coverage answer: " + ((Invoke-Backend GET "/v1/repos/$id/coverage") -replace '\s+', ' ')
'@)
    # The palette's command from the wiki map: the page that comes is the same.
    Stop-GuestApp
    Start-GuestApp -Arguments $cvDir, "_HOME"
    Wait-AppPage -TimeoutSec 20
    Hold-For 1.5 -Reason "the page's entrance animation"
    $mark = Get-AppLogMark
    Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
    Send-Text "show coverage"; Wait-ScreenSettled -TimeoutSec 2
    Send-Keys "enter"
    $drawn = Wait-AppPage -Navigated -Kind generated -Since $mark -TimeoutSec 10 -PassThru
    Hold-For 1.5 -Reason "the page's entrance animation"
    $viaPalette = Shot "coverage-empty-palette"
    $lines = Get-AppLogSince $mark " ERROR "
    Stop-GuestApp
    $noReport = $made.Output -notmatch "report file:"
    $ok = $noReport -and [bool]$drawn -and -not $lines
    Add-Result -Id "CV1" -Title "The coverage page of a repository with no report" -Expect "the page is drawn by the view and by the palette; no Error line in the app's log" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($viaView, $viaPalette) -Output ($made.Output + "`n" + $api.Output + "`n" + ($lines -join "`n")) `
        -Observed "a demo crate with a synced wiki and no report file: $noReport; started on coverage: and opened again from the wiki map with Ctrl+K 'show coverage' (the palette's page drawn: $([bool]$drawn)); Error lines in the app's log after the palette command: $(@($lines).Count); backend: $((($api.Output -split "`n") | Where-Object { $_ -match 'coverage answer' }) -join ' '); read the screenshots: a tab 'Coverage', 'This repository has no coverage report yet.', a list of twelve paths from lcov.info to target/tarpaulin/cobertura.xml, a line that names codelore coverage --report <file>, and NO red banner or alert on either"
}

Test-Case "CV2" "The coverage page with a report" "'40.0% of lines covered (2 of 5), from lcov.info.' with three stat tiles and the table 'Where more tests pay off most'" {
    Stop-GuestApp
    # lcov.info at the root of the repository CV1 made; CV1's page was the one without it.
    $made = Invoke-GuestScript -TimeoutSec 600 -Script ((Get-PvGuestScript) + (@'
if (-not (Test-Path '{{DIR}}\Cargo.toml')) { Initialize-PvRepo '{{DIR}}' }
[IO.File]::WriteAllText('{{DIR}}\lcov.info', "SF:src/lib.rs`nDA:1,1`nDA:2,1`nDA:3,0`nDA:4,0`nDA:5,0`nend_of_record`n", $plain)
'built'
'@).Replace('{{DIR}}', $cvDir))
    if ($made.Output -notmatch "built") { throw "the demo crate could not be made: $($made.Output) $($made.Stderr)" }
    Start-GuestApp -Arguments $cvDir, "coverage:"
    Wait-AppPage -TimeoutSec 20
    Hold-For 1.5 -Reason "the page's entrance animation"
    $page = Shot "coverage-with-report"
    $api = Invoke-GuestBackendScript -Script (@'
$id = Get-RepoId 'cv-demo'
$report = Invoke-Backend GET "/v1/repos/$id/coverage" | ConvertFrom-Json
"percent: $($report.percent)"
"lines_hit: $($report.lines_hit)"
"lines_found: $($report.lines_found)"
"source: $($report.source)"
'@)
    Stop-GuestApp
    Remove-GuestProjects "cv-demo"
    $read = { param($name) if ($api.Output -match "(?m)^${name}: (.*)$") { $Matches[1].Trim() } else { "" } }
    $ok = (& $read "percent") -match "^40(\.0+)?$" -and (& $read "lines_hit") -eq "2" -and (& $read "lines_found") -eq "5" -and (& $read "source") -eq "lcov.info"
    Add-Result -Id "CV2" -Title "The coverage page with a report" -Expect "40 percent, 2 of 5 lines, from lcov.info" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($page) -Output $api.Output `
        -Observed "lcov.info at the repository's root (SF:src/lib.rs, five lines, two hit); the backend's report: percent $(& $read 'percent'), hit $(& $read 'lines_hit') of $(& $read 'lines_found'), from '$(& $read 'source')'; read the screenshot: '40.0% of lines covered (2 of 5), from lcov.info.', the three tiles (Lines covered 40.0% in red, Lines hit 2, Lines found 5) and the table 'Where more tests pay off most' with src/lib.rs"
}

# ---------------------------------------------------------------- PV1 to PV3, who decides proposals
# 0.9.0: a proposal is a change to a note its owner edited. Settings > Repositories > "Proposal
# review" holds the select "Who decides proposals": Ask me, Auto review (a reviewing agent
# approves what it can check and holds the rest) and Approve everything (dangerous). The mode is
# proposal-review.txt in the data folder (ask, auto, all; a missing or damaged file is ask),
# which the app, the backend, the hooks and the command line read. Approve everything shows a red
# warning with "Turn on anyway" and is saved only by that second step; typing on the closed select
# never picks it (typeahead off).
Test-Case "PV1" "Who decides proposals: the select and the warning" "the select keeps its mode when 'Approve everything' is chosen, the red warning and 'Turn on anyway' write all, Ask me writes ask, typing on the closed select picks nothing" {
    Initialize-PvUi
    $before = Get-GuestSetting "proposal-review.txt"
    $taken = @()
    try {
        Set-GuestSetting "proposal-review.txt" "(none)"
        Stop-GuestApp
        Start-GuestApp -Arguments $pvUiDir, "settings:repositories"
        Wait-AppPage -TimeoutSec 15
        Hold-For 1.5 -Reason "the page's entrance animation"
        $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
        if (-not $info) { throw "the app has no window" }
        Move-Pointer -X ($info.Left + [int]($info.Width * 0.7)) -Y ($info.Top + [int]($info.Height / 2))
        Wait-ScreenSettled -TimeoutSec 1
        Send-Scroll (-$settingsNotches); Wait-ScreenSettled -TimeoutSec 3
        $ask = Shot "proposal-review-ask"; $taken += $ask
        $x, $y = Get-LayoutPoint -Info $info -Name "proposalSelect"
        Send-RestedClick -X $x -Y $y; Wait-ScreenSettled -TimeoutSec 2
        $list = Shot "proposal-review-list"; $taken += $list
        $opened = (Get-ImageChange (Join-Path $shots $ask) (Join-Path $shots $list)) -ge 0.01
        if (-not $opened) {
            Add-Result -Id "PV1" -Title "Who decides proposals: the select and the warning" -Expect "the select's list opens" -Status fail -Shots $taken `
                -Observed "the click at ($x,$y) (the layout entry proposalSelect, measured on 174-proposal-review-ask.png of the 0.9.0 run) opened no list: read the first screenshot for where the select 'Who decides proposals' is now; the mode file is '$(Get-GuestSetting 'proposal-review.txt')'"
            return
        }
        # Down twice from Ask me is Approve everything.
        Send-Keys "down", "down", "enter"; Wait-ScreenSettled -TimeoutSec 2
        $armed = Shot "proposal-review-armed"; $taken += $armed
        $afterChoice = Get-GuestSetting "proposal-review.txt"
        # "Turn on anyway" by a click: the closed list gives the keyboard back to the window, not to
        # the select, so Tab does not lead to the button. Tab and Enter remain the fallback, and the
        # case says which one wrote the file.
        $cx, $cy = Get-LayoutPoint -Info $info -Name "proposalConfirm"
        Send-RestedClick -X $cx -Y $cy
        $confirmed = Wait-Until -What "proposal-review.txt holds all after 'Turn on anyway'" -TimeoutSec 5 -IntervalMs 500 { (Get-GuestSetting "proposal-review.txt") -eq "all" }
        $confirmBy = "a click at ($cx,$cy)"
        if (-not $confirmed) {
            Send-Keys "tab", "enter"
            [void](Wait-Until -What "proposal-review.txt holds all after Tab and Enter" -TimeoutSec 5 -IntervalMs 500 { (Get-GuestSetting "proposal-review.txt") -eq "all" })
            $confirmBy = "Tab and Enter, after a click at ($cx,$cy) wrote nothing"
        }
        Wait-ScreenSettled -TimeoutSec 2
        $on = Shot "proposal-review-all-on"; $taken += $on
        $afterConfirm = Get-GuestSetting "proposal-review.txt"
        # Back to Ask me: the list opens on the choice in force, two Up are the first row.
        Send-RestedClick -X $x -Y $y; Wait-ScreenSettled -TimeoutSec 2
        Send-Keys "up", "up", "enter"; Wait-ScreenSettled -TimeoutSec 2
        $backAsk = Shot "proposal-review-ask-again"; $taken += $backAsk
        $afterAsk = Get-GuestSetting "proposal-review.txt"
        # Typing on the closed select: the dangerous choice is never picked by a key.
        Send-Text "approve everything"; Wait-ScreenSettled -TimeoutSec 2
        $typed = Shot "proposal-review-typed"; $taken += $typed
        $afterTyping = Get-GuestSetting "proposal-review.txt"
        $ok = $afterChoice -eq "(none)" -and $afterConfirm -eq "all" -and $afterAsk -eq "ask" -and $afterTyping -ne "all"
        Add-Result -Id "PV1" -Title "Who decides proposals: the select and the warning" -Expect "after choosing Approve everything the file is unchanged; after 'Turn on anyway' it holds all; after Ask me it holds ask; typing leaves it not all" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Shots $taken `
            -Observed "proposal-review.txt: after choosing Approve everything '$afterChoice', after 'Turn on anyway' (by $confirmBy) '$afterConfirm', after Ask me '$afterAsk', after typing 'approve everything' on the closed select '$afterTyping'; read the screenshots: the first the select on Ask me; the third a red alert 'Approve everything applies every proposal as it is made...' with the button 'Turn on anyway' while the select still reads Ask me; the fourth the red alert 'Approve everything is on: proposals are applied without review.' with the select on Approve everything (dangerous)"
    } finally {
        Stop-GuestApp
        Set-GuestSetting "proposal-review.txt" $before
        Complete-PvUiCase "PV1"
    }
}

Test-Case "PV2" "Approve everything: the Review page and the next sync" "with the mode all the Review page heads with a red banner; a hand-edited note whose code changed and a sync leave nothing pending, and the note carries the new text" {
    Initialize-PvUi
    $before = Get-GuestSetting "proposal-review.txt"
    $taken = @()
    try {
        Set-GuestSetting "proposal-review.txt" "all"
        Stop-GuestApp
        Start-GuestApp -Arguments $pvUiDir, "review:"
        Wait-AppPage -TimeoutSec 15
        Hold-For 1.5 -Reason "the page's entrance animation"
        $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
        if (-not $info) { throw "the app has no window" }
        Wait-ScreenSettled -TimeoutSec 3
        $banner = Shot "review-approve-everything"; $taken += $banner
        # A note edited by hand and the code under it changed, then a sync through the backend:
        # the route the app's own sync takes, which reads the mode file at each call.
        $pvMark = Get-AppLogMark
        $edit = Invoke-GuestScript -TimeoutSec 300 -Script ((Get-PvGuestScript) + "`nAdd-PvProposal '$pvUiDir' 'vmall'")
        $run = Invoke-GuestBackendScript -TimeoutSec 600 -Script (@'
$id = Get-RepoId 'calc'
"repo: $id"
$u = (Invoke-Backend POST "/v1/repos/$id/update" $null 600) -replace '\s+', ' '
'update: ' + $u.Substring(0, [Math]::Min(300, $u.Length))
$list = Invoke-Backend GET "/v1/repos/$id/proposals" | ConvertFrom-Json
$all = @($list)
"pending: $(@($all | Where-Object { $_.status -eq 'pending' }).Count)"
"approved: $(@($all | Where-Object { $_.status -eq 'approved' }).Count)"
"decided by: $((@($all | Where-Object { $_.status -eq 'approved' } | ForEach-Object { $_.decided_by }) | Select-Object -Unique) -join ', ')"
'@)
        $note = Invoke-GuestScript -Script "`$n = Get-ChildItem '$pvUiDir\obsidian' -Recurse -Filter 'Math Module.md' | Select-Object -First 1; 'note carries the new text: ' + ((Get-Content `$n.FullName -Raw) -match 'for the vmall')"
        # The app's queue follows the backend at its next status poll (every 5 s): when a poll saw
        # the proposal wait before approve everything applied it, the queue loads again with none,
        # and the log says so. The picture waits for that line, or a poll's length without it
        # (0.9.1's pass 5 took it with the proposal still listed).
        [void](Wait-Until -What "the app's review queue loads again with nothing waiting" -TimeoutSec 7 -IntervalMs 500 {
                [bool](Get-AppLogSince $pvMark ', 0 wait\); loading it again')
            })
        Wait-ScreenSettled -TimeoutSec 8
        $after = Shot "review-after-sync-all"; $taken += $after
        Stop-GuestApp
        # Settings shows the alert while the mode is in force.
        Start-GuestApp -Arguments $pvUiDir, "settings:repositories"
        Wait-AppPage -TimeoutSec 15
        Hold-For 1.5 -Reason "the page's entrance animation"
        $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
        if ($info) { Move-Pointer -X ($info.Left + [int]($info.Width * 0.7)) -Y ($info.Top + [int]($info.Height / 2)); Wait-ScreenSettled -TimeoutSec 1; Send-Scroll (-$settingsNotches); Wait-ScreenSettled -TimeoutSec 3 }
        $settings = Shot "settings-approve-everything-on"; $taken += $settings
        $read = { param($name) if ($run.Output -match "(?m)^${name}: (.*)$") { $Matches[1].Trim() } else { "" } }
        $ok = (& $read "pending") -eq "0" -and [int](& $read "approved") -ge 1 -and (& $read "decided by") -match "approve everything" -and $note.Output -match "True"
        Add-Result -Id "PV2" -Title "Approve everything: the Review page and the next sync" -Expect "pending 0, one or more approved by 'approve everything', the note holds the new text" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Shots $taken -Output ($edit.Output + "`n" + $run.Output + "`n" + $note.Output) `
            -Observed "mode all; a hand-edited note and its changed code, synced through POST /v1/repos/<id>/update: pending $(& $read 'pending'), approved $(& $read 'approved'), decided by '$(& $read 'decided by')'; $($note.Output.Trim()); read the screenshots: the Review page's red banner 'Approve everything is on: new proposals are applied without review.' (first and second, the queue empty), and the Settings card's red alert in the third"
    } finally {
        Stop-GuestApp
        Set-GuestSetting "proposal-review.txt" $before
        Complete-PvUiCase "PV2"
    }
}

Test-Case "PV3" "Auto review: a held proposal" "a proposal held by a reviewer stays pending and the Review page marks it with a 'Held' chip and '<by> held this for you: <reason>'" {
    Initialize-PvUi
    $before = Get-GuestSetting "proposal-review.txt"
    $taken = @()
    try {
        Set-GuestSetting "proposal-review.txt" "auto"
        Stop-GuestApp
        $edit = Invoke-GuestScript -TimeoutSec 300 -Script ((Get-PvGuestScript) + "`nAdd-PvProposal '$pvUiDir' 'vmhold' -Sync")
        Initialize-GuestBackend
        $held = Invoke-GuestBackendScript -TimeoutSec 300 -Script (@'
$id = Invoke-Backend POST '/v1/repos' @{ path = '{{DIR}}' } | ConvertFrom-Json | ForEach-Object { $_.id }
"repo: $id"
$list = Invoke-Backend GET "/v1/repos/$id/proposals" | ConvertFrom-Json
$pending = @(@($list) | Where-Object { $_.status -eq 'pending' })
"pending: $($pending.Count)"
$proposal = $pending[0].id
"proposal: $proposal"
"bad decision: " + ((Invoke-Backend POST "/v1/repos/$id/proposals/$proposal/review" @{ decision = 'reject'; by = 'vm-test reviewer' }) -replace '\s+', ' ')
"hold without a reason: " + ((Invoke-Backend POST "/v1/repos/$id/proposals/$proposal/review" @{ decision = 'hold'; by = 'vm-test reviewer' }) -replace '\s+', ' ')
$answer = Invoke-Backend POST "/v1/repos/$id/proposals/$proposal/review" @{ decision = 'hold'; by = 'vm-test reviewer'; reason = 'the release test leaves this one to you' }
"hold answer: $($answer -replace '\s+', ' ')"
$again = (Invoke-Backend GET "/v1/repos/$id/proposals" | ConvertFrom-Json) | Where-Object { $_.id -eq $proposal }
"status after: $($again.status)"
"held by: $($again.held.by)"
"held reason: $($again.held.reason)"
'@).Replace('{{DIR}}', $pvUiDir)
        Start-GuestApp -Arguments $pvUiDir, "review:"
        Wait-AppPage -TimeoutSec 15
        Hold-For 1.5 -Reason "the page's entrance animation"
        $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
        Wait-ScreenSettled -TimeoutSec 3
        $page = Shot "review-held"; $taken += $page
        $read = { param($name) if ($held.Output -match "(?m)^${name}: (.*)$") { $Matches[1].Trim() } else { "" } }
        $ok = (& $read "pending") -eq "1" -and (& $read "status after") -eq "pending" -and (& $read "held by") -eq "vm-test reviewer" -and (& $read "held reason") -match "leaves this one to you" -and (& $read "bad decision") -match "unknown decision" -and (& $read "hold without a reason") -match "reason"
        # Leave the queue empty for what comes after.
        Invoke-GuestBackendScript -Script (@'
$id = Get-RepoId 'calc'
foreach ($proposal in @((Invoke-Backend GET "/v1/repos/$id/proposals" | ConvertFrom-Json) | Where-Object { $_.status -eq 'pending' })) { Invoke-Backend POST "/v1/repos/$id/proposals/$($proposal.id)/reject" | Out-Null }
'@) | Out-Null
        Add-Result -Id "PV3" -Title "Auto review: a held proposal" -Expect "held stays pending with the reviewer and the reason; an unknown decision and a hold with no reason are refused" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Shots $taken -Output ($edit.Output + "`n" + $held.Output) `
            -Observed "mode auto; one proposal queued; refused: reject by a reviewer ('$(& $read 'bad decision')'), a hold with no reason ('$(& $read 'hold without a reason')'); held by '$(& $read 'held by')' for '$(& $read 'held reason')', status after: $(& $read 'status after'); read the screenshot: the proposal's row with a 'Held' chip and the line 'vm-test reviewer held this for you: the release test leaves this one to you'"
    } finally {
        Stop-GuestApp
        Set-GuestSetting "proposal-review.txt" $before
        Complete-PvUiCase "PV3"
    }
}

# ---------------------------------------------------------------- SW1, the switches of Settings > Repositories
# 0.9.0 adds the card "Agents and edits" with the switch "Give agents a file's wiki facts before
# an edit" (agents-facts.txt in the data folder, on or off; no file means on). The two switches
# of "Agents and the project list" (agents-open.txt, on without a file; agents-close.txt, off
# without a file) are older and were never clicked by the rig. The pictures of the card on and
# off, in a dark and a light theme, are taken from the file; the clicks are checked by it.
Test-Case "SW1" "The agents' switches in Settings" "the card 'Agents and edits' is drawn on and off in a dark and a light theme; a click on its switch writes agents-facts.txt off and then on" {
    $names = "agents-facts.txt", "agents-open.txt", "agents-close.txt"
    $saved = @{}
    foreach ($name in $names) { $saved[$name] = Get-GuestSetting $name }
    $themeBefore = Get-GuestSetting "theme.txt" prefs
    $backdropBefore = Get-GuestSetting "backdrop.txt" prefs
    $taken = @()
    try {
        Set-GuestSetting "backdrop.txt" "off" prefs
        foreach ($theme in "GitHub Dark Dimmed", "GitHub Light") {
            Set-GuestSetting "theme.txt" $theme prefs
            foreach ($state in "(none)", "off") {
                Set-GuestSetting "agents-facts.txt" $state
                Stop-GuestApp
                Start-GuestApp -Arguments $guestRepo, "settings:repositories"
                Wait-AppPage -TimeoutSec 15
                Hold-For 1.5 -Reason "the page's entrance animation"
                $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
                if (-not $info) { throw "the app has no window" }
                Move-Pointer -X ($info.Left + [int]($info.Width * 0.7)) -Y ($info.Top + [int]($info.Height / 2))
                Wait-ScreenSettled -TimeoutSec 1
                Send-Scroll -12; Wait-ScreenSettled -TimeoutSec 3
                $taken += Shot ("agents-switches-" + ($theme -replace ' ', '-').ToLower() + "-facts-" + $(if ($state -eq "off") { "off" } else { "default" }))
            }
        }
        # The click, in the default theme, from no file: the default is on, a click is off.
        Set-GuestSetting "theme.txt" "(none)" prefs
        Set-GuestSetting "agents-facts.txt" "(none)"
        Stop-GuestApp
        Start-GuestApp -Arguments $guestRepo, "settings:repositories"
        Wait-AppPage -TimeoutSec 15
        Hold-For 1.5 -Reason "the page's entrance animation"
        $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
        Move-Pointer -X ($info.Left + [int]($info.Width * 0.7)) -Y ($info.Top + [int]($info.Height / 2))
        Wait-ScreenSettled -TimeoutSec 1
        Send-Scroll -12; Wait-ScreenSettled -TimeoutSec 3
        $x, $y = Get-LayoutPoint -Info $info -Name "factsSwitch"
        Send-RestedClick -X $x -Y $y
        $off = [bool](Wait-Until -What "agents-facts.txt holds off after a click" -TimeoutSec 5 -IntervalMs 500 { (Get-GuestSetting "agents-facts.txt") -eq "off" })
        Wait-ScreenSettled -TimeoutSec 2
        $taken += Shot "agents-facts-clicked-off"
        $on = $false
        if ($off) {
            Send-RestedClick -X $x -Y $y
            $on = [bool](Wait-Until -What "agents-facts.txt holds on after a second click" -TimeoutSec 5 -IntervalMs 500 { (Get-GuestSetting "agents-facts.txt") -eq "on" })
            Wait-ScreenSettled -TimeoutSec 2
            $taken += Shot "agents-facts-clicked-on"
        }
        $others = @("agents-open.txt", "agents-close.txt" | ForEach-Object { "$_ '$(Get-GuestSetting $_)'" }) -join ", "
        # A click that writes nothing fails the case: the point is measured (factsSwitch).
        $status = if ($off -and $on) { "pass" } else { "fail" }
        Add-Result -Id "SW1" -Title "The agents' switches in Settings" -Expect "a click on the switch of 'Agents and edits' writes off, a second writes on" `
            -Status $status -Shots $taken `
            -Observed "from no file (on by default): a click at ($x,$y) wrote off: $off, a second click wrote on: $on$(if (-not $off) { '; the click wrote nothing: read the last picture for where the switch of Agents and edits is now (the layout entry factsSwitch was measured on 184-agents-facts-clicked-off.png of the 0.9.0 run)' }); the other two files now: $others; read the screenshots: the card 'Agents and edits' with the switch 'Give agents a file's wiki facts before an edit' on by default and off after the file says off, in GitHub Dark Dimmed (pictures 1 and 2) and GitHub Light (3 and 4), the label and the help text readable and the switch's track and thumb distinct in both"
    } finally {
        Stop-GuestApp
        foreach ($name in $names) { Set-GuestSetting $name $saved[$name] }
        Set-GuestSetting "theme.txt" $themeBefore prefs
        Set-GuestSetting "backdrop.txt" $backdropBefore prefs
    }
}

# ---------------------------------------------------------------- MT1 to MT5, GPUI Kinetic motion
# 0.9.0 moved the app's motion to the GPUI Kinetic crates: a page rises 30 px into place at a
# start and when a note opens, cards and table rows come in one after the other, the palette's
# dialog and the diagram viewer rise, the sidebar, the details pane and the sidebar's filter
# row slide while the page takes the width frame by frame, a click on a heading of the outline
# glides the note there, and a toast rises 16 px and fades in. The window is photographed with
# CODELORE_MOTION_SCALE=8 (a user variable the app reads once at its start), which stretches
# every motion eight times, so that a capture finds it halfway: a picture taken at the moment
# the motion starts must differ from the one taken once the screen stands still, and the one
# taken a moment later must be nearer to it. Motion is "full" for these cases and the
# background graph is off. What the eye must read is said in each case's text.
# -Scale is the factor: 8 for the cases that photograph a motion by an event that comes after
# seconds (a toast), 24 for the ones that shoot at once after a log line or a key (MT1, MT2):
# a screenshot takes about a second, and at 8 the entrance of a page, a note and the palette and
# the sliding of the panes were over by the time the picture was taken (0.9.1's pass).
function Enter-MotionTest {
    param([string]$Scale = "8")
    $kept = @{ motion = (Get-GuestSetting "motion.txt" prefs); backdrop = (Get-GuestSetting "backdrop.txt" prefs) }
    Stop-GuestApp
    Set-GuestSetting "motion.txt" "full" prefs
    Set-GuestSetting "backdrop.txt" "off" prefs
    Set-GuestMotionScale $Scale
    $kept
}
function Exit-MotionTest {
    param([Parameter(Mandatory)]$Kept)
    Stop-GuestApp
    Set-GuestMotionScale ""
    Set-GuestSetting "motion.txt" $Kept.motion prefs
    Set-GuestSetting "backdrop.txt" $Kept.backdrop prefs
}
# A share of sampled pixels (Get-ImageChange) as a percent text.
function Format-Share { param([double]$Share) "$([math]::Round($Share * 100, 1)) percent" }
# The part of a screenshot a window's pane covers: the sidebar (280 wide, under the title bar).
function Get-SidebarRegion { param($Info) @($Info.Left, ($Info.Top + [int](34 * $Info.Scale)), [int](280 * $Info.Scale), [int](560 * $Info.Scale)) }

Test-Case "MT1" "A page, a note and the palette come in by motion" "with the motion stretched, a picture taken as the page is drawn differs from the one taken when the screen stands still, and the page still moves after it; the same when a note is opened and when the palette opens" {
    if (-not $noteName) { throw "D2 produced no note to open" }
    $kept = Enter-MotionTest -Scale "24"
    try {
        Start-GuestApp -Arguments $guestRepo, $noteName
        Wait-AppPage -TimeoutSec 15
        $first = Shot "page-entrance-midway"
        Hold-For 1.5 -Reason "MT1: a deliberate pause; with the motion 24 times slower the page is further on 1.5 s later than in the first picture"
        $later = Shot "page-entrance-later"
        # The "done" pictures compare frames a second apart and allow no difference: at 24 the last
        # pixels of an entrance take seconds, and the usual 150 ms saw them as stillness (the note's
        # picture of 0.10.0's pass without a card was taken 11 pixels before the end, 0.9.1's 3).
        $ended = @{ TimeoutSec = 20; MinSec = 2; QuietMs = 1500; StepMs = 1000; Tolerance = 0 }
        [void](Wait-ScreenStill @ended -What "the page has come in" -PassThru)
        $done = Shot "page-entrance-done"
        $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
        if (-not $info) { throw "the app has no window" }
        Wait-ScreenSettled -TimeoutSec 3
        # A note opened from the sidebar rises as a page does.
        $mark = Get-AppLogMark
        $x, $y = Get-LayoutPoint -Info $info -Name "sidebarRow"
        Send-Click -X $x -Y $y
        $open1 = Shot "note-entrance-midway"
        [void](Wait-AppPage -Navigated -Kind note -Since $mark -TimeoutSec 6 -PassThru)
        [void](Wait-ScreenStill @ended -What "the note has come in" -PassThru)
        $open2 = Shot "note-entrance-done"
        # The palette's dialog.
        Send-Keys "ctrl+k"
        # A picture at once holds the dialog's first frame, its rows a faint smear (0.11.0, picture 120
        # without a card and 221 with one).
        Hold-For 1 -Exact -Reason "MT1: a deliberate pause; at 24 times slower the palette's entrance shows its box 1 s in"
        $palette1 = Shot "palette-entrance-midway"
        [void](Wait-ScreenStill @ended -What "the palette has come in" -PassThru)
        $palette2 = Shot "palette-entrance-done"
        Send-Keys "esc"
        $path = { param($name) Join-Path $shots $name }
        $page1 = Get-ImageChange (& $path $first) (& $path $done)
        # The share of changed pixels does not say which picture is nearer
        # the settled one: text 5 px off changes as many pixels as faint text
        # 18 px off (0.9.1, fourth pass: 8 percent and 8.1). That the page
        # moved between the first and the later picture says it was still
        # coming in.
        $page2 = Get-ImageChange (& $path $first) (& $path $later)
        $note = Get-ImageChange (& $path $open1) (& $path $open2)
        $dialog = Get-ImageChange (& $path $palette1) (& $path $palette2)
        $ok = $page1 -ge 0.01 -and $page2 -ge 0.01 -and $note -ge 0.01 -and $dialog -ge 0.005
        Add-Result -Id "MT1" -Title "A page, a note and the palette come in by motion" -Expect "each midway picture differs from the settled one; the page moved between its first and its later picture" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($first, $later, $done, $open1, $open2, $palette1, $palette2) `
            -Observed "CODELORE_MOTION_SCALE=24, motion full: the page of '$noteName' as it was drawn against settled: $(Format-Share $page1), against its picture 1.5 s later: $(Format-Share $page2); the next note from the sidebar: $(Format-Share $note); the palette: $(Format-Share $dialog); read the screenshots: the first shows the page lower than the third and fainter where it has not risen (a rise of 30 px), the fourth the same for the note that was opened, the sixth the palette's box smaller or lower than in the seventh; the 'later' picture lies between"
    } finally {
        Exit-MotionTest $kept
    }
}

Test-Case "MT2" "The side panes and the filter row slide" "Ctrl+B and Ctrl+Alt+B move the sidebar and the details pane over several frames, the page taking the width as they go, and the filter row slides open under the sidebar's header" {
    if (-not $noteName) { throw "D2 produced no note to open" }
    $kept = Enter-MotionTest -Scale "24"
    # Each pane is hidden and shown again below; should a key be lost, the files are put back as
    # they were at the end, since the app keeps the panes' state across starts (PN1).
    $panesBefore = Get-GuestPanes
    try {
        Start-GuestApp -Arguments $guestRepo, $noteName
        Wait-AppPage -TimeoutSec 15
        [void](Wait-ScreenStill -TimeoutSec 20 -MinSec 2 -QuietMs 1500 -What "the page has come in" -PassThru)
        $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
        if (-not $info) { throw "the app has no window" }
        Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + 17)
        [void](Wait-ScreenStill -TimeoutSec 20 -MinSec 2 -QuietMs 1500 -What "the window stands still" -PassThru)
        $path = { param($name) Join-Path $shots $name }
        $taken = @(); $report = @()
        foreach ($pane in @(@{ Name = "sidebar"; Keys = "ctrl+b" }, @{ Name = "details"; Keys = "ctrl+alt+b" })) {
            $before = Shot "drawer-$($pane.Name)-open"
            $out = Save-MidwayBurst "drawer-$($pane.Name)-closing" $pane.Keys
            # At least 6 s: the drawer's leave lasts 195 ms x 24 = 4.7 s, and
            # its slow tail passed for still, so the "closed" picture kept a
            # 57 px strip (0.9.1, fourth pass).
            [void](Wait-ScreenStill -TimeoutSec 20 -MinSec 6 -QuietMs 1500 -What "the $($pane.Name) has gone" -PassThru)
            $closed = Shot "drawer-$($pane.Name)-closed"
            $in = Save-MidwayBurst "drawer-$($pane.Name)-opening" $pane.Keys
            [void](Wait-ScreenStill -TimeoutSec 20 -MinSec 6 -QuietMs 1500 -What "the $($pane.Name) is back" -PassThru)
            $after = Shot "drawer-$($pane.Name)-back"
            $taken += @($before, $out.Sheet, $closed, $in.Sheet, $after)
            $outward = Get-ImageChange (& $path $before) $out.Frame
            $inward = Get-ImageChange $out.Frame (& $path $closed)
            $back = Get-ImageChange (& $path $closed) $in.Frame
            $settle = Get-ImageChange $in.Frame (& $path $after)
            $report += [pscustomobject]@{ Pane = $pane.Name; Out = $outward; In = $inward; Back = $back; Settle = $settle; Ok = ($outward -ge 0.005 -and $inward -ge 0.005 -and $back -ge 0.005 -and $settle -ge 0.005) }
        }
        # The sidebar's filter row (Filter notes in the palette): its picture is the sidebar's region.
        $start = Shot "drawer-filter-before"
        Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
        Send-Text "filter notes"; Wait-ScreenSettled -TimeoutSec 2
        # The row is a drawer's motion, about 5 s at this scale. A single shot after Enter came
        # before the row moved (pass 5) or, without a graphics card, after it was in.
        $filter = Save-MidwayBurst "drawer-filter-coming" "enter" -Seconds 6
        [void](Wait-ScreenStill -TimeoutSec 20 -MinSec 2 -QuietMs 1500 -What "the filter row has come in" -PassThru)
        $filterDone = Shot "drawer-filter-open"
        $taken += @($start, $filter.Sheet, $filterDone)
        $region = Get-SidebarRegion $info
        $row1 = Get-ImageChange (& $path $start) $filter.Frame -Region $region
        $row2 = Get-ImageChange $filter.Frame (& $path $filterDone) -Region $region
        $filterOk = $row1 -ge 0.005 -and $row2 -ge 0.005
        Send-Keys "esc"
        $ok = @($report | Where-Object { -not $_.Ok }).Count -eq 0 -and $filterOk
        Add-Result -Id "MT2" -Title "The side panes and the filter row slide" -Expect "each midway picture differs from the one before and the one after" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Shots $taken `
            -Observed "CODELORE_MOTION_SCALE=24, each midway picture the first frame of its burst a second or more after the key: $(($report | ForEach-Object { "$($_.Pane): open to midway $(Format-Share $_.Out), midway to closed $(Format-Share $_.In), closed to midway of opening $(Format-Share $_.Back), midway of opening to back $(Format-Share $_.Settle)" }) -join '; '); filter row (the sidebar's part of the screen): before to midway $(Format-Share $row1), midway to open $(Format-Share $row2); read the screenshots: in each burst's sheet the frames after the first show the pane partly out, and the page's text laid out for a width between the two"
    } finally {
        Exit-MotionTest $kept
        Restore-GuestPanes $panesBefore
    }
}

Test-Case "MT3" "Cards and rows come in one after the other" "on a page with a table the rows (and on one with cards, the cards) arrive in turn: a picture taken as the page is drawn differs from the settled one, and the later one is nearer" {
    $kept = Enter-MotionTest
    try {
        Start-GuestApp -Arguments $guestRepo, "health:"
        Wait-AppPage -TimeoutSec 15
        $first = Shot "stagger-health-midway"
        Hold-For 1.5 -Reason "MT3: a deliberate pause; with the motion eight times slower more rows have arrived 1.5 s later"
        $later = Shot "stagger-health-later"
        [void](Wait-ScreenStill -TimeoutSec 25 -MinSec 2 -QuietMs 1500 -What "the table has come in" -PassThru)
        $done = Shot "stagger-health-done"
        $path = { param($name) Join-Path $shots $name }
        $a = Get-ImageChange (& $path $first) (& $path $done)
        $b = Get-ImageChange (& $path $later) (& $path $done)
        Add-Result -Id "MT3" -Title "Cards and rows come in one after the other" -Expect "midway differs from settled; the later picture is nearer" `
            -Status $(if ($a -ge 0.01 -and $b -lt $a) { "pass" } else { "fail" }) -Shots @($first, $later, $done) `
            -Observed "Code health at CODELORE_MOTION_SCALE=8: as drawn against settled $(Format-Share $a), 1.5 s later against settled $(Format-Share $b); read the screenshots: in the first the table's lower rows (and the stat cards, if the page has them) are still missing or sliding in from the left (a row slides 20 px, 30 ms after the one above), in the second more of them are in place, in the third all"
    } finally {
        Exit-MotionTest $kept
    }
}

Test-Case "MT4" "A click in the outline glides to the heading" "the note scrolls to the heading over several frames: a picture right after the click differs from the one before and from the settled one" {
    if (-not $noteName) { throw "D2 produced no note to open" }
    $kept = Enter-MotionTest
    try {
        Start-GuestApp -Arguments $guestRepo, $noteName
        Wait-AppPage -TimeoutSec 15
        [void](Wait-ScreenStill -TimeoutSec 20 -MinSec 2 -QuietMs 1500 -What "the page has come in" -PassThru)
        $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
        if (-not $info) { throw "the app has no window" }
        Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + 17)
        [void](Wait-ScreenStill -TimeoutSec 20 -MinSec 2 -QuietMs 1500 -What "the window stands still" -PassThru)
        $body = @(($info.Left + [int](300 * $info.Scale)), ($info.Top + [int](150 * $info.Scale)), [int](420 * $info.Scale), [int](520 * $info.Scale))
        $path = { param($name) Join-Path $shots $name }
        # As OU1 finds the entry: the layout's point and its neighbours, until the body moves.
        $found = $null; $before = $null; $mid = $null; $done = $null; $full = 0; $part = 0
        foreach ($dy in 0, -36, 36, -72, 72) {
            $x, $y = Get-LayoutPoint -Info $info -Name "outlineItems"
            $y += [int]($dy * $info.Scale)
            $before = Shot "glide-before"
            Move-Pointer -X $x -Y $y
            Hold-For 1.5 -Reason "MT4: the pointer rests on the entry before the press, as in OU1" -Exact
            Invoke-Device Mouse ClickButton @{ ButtonIndex = [uint32]1 }
            # With a graphics card the first picture came 0.4 s after the
            # press, where the eased glide (2.4 s at this scale) had hardly
            # moved, and the next one 19 s later, after it ended (0.9.1,
            # fourth pass).
            Hold-For 0.6 -Reason "MT4: a deliberate pause; the glide has moved about a third of the way" -Exact
            # Without a graphics card the guest draws the glide's first frame
            # after the first picture (0.9.0, checkpoint Clean): take pictures
            # until the body has started to move, at most six.
            foreach ($try in 1..6) {
                $mid = Shot "glide-midway"
                if ((Get-ImageChange (& $path $before) (& $path $mid) -Region $body) -ge 0.01) { break }
            }
            [void](Wait-ScreenStill -TimeoutSec 25 -MinSec 2 -QuietMs 1500 -What "the note stops gliding" -PassThru)
            $done = Shot "glide-done"
            $full = Get-ImageChange (& $path $before) (& $path $done) -Region $body
            if ($full -ge 0.05) { $found = @($x, $y); break }
        }
        if (-not $found) {
            Add-Result -Id "MT4" -Title "A click in the outline glides to the heading" -Expect "an outline entry moves the note" -Status note -Shots @($before, $mid, $done) `
                -Observed "no click at the layout's outline entry or its neighbours moved the note's body (OU1 finds the same entry: see its result); the pictures show where the clicks went"
            return
        }
        $part = Get-ImageChange (& $path $before) (& $path $mid) -Region $body
        $rest = Get-ImageChange (& $path $mid) (& $path $done) -Region $body
        Add-Result -Id "MT4" -Title "A click in the outline glides to the heading" -Expect "the picture right after the click is neither the one before nor the settled one" `
            -Status $(if ($part -ge 0.01 -and $rest -ge 0.01) { "pass" } else { "fail" }) -Shots @($before, $mid, $done) `
            -Observed "a click at ($($found[0]),$($found[1])) on an outline entry of '$noteName' at CODELORE_MOTION_SCALE=8: the note's body changed $(Format-Share $full) from before to settled, $(Format-Share $part) from before to the picture taken right after the click, and $(Format-Share $rest) from that picture to the settled one; read the screenshots: in the second the body has moved part of the way (an eased glide, not a jump)"
    } finally {
        Exit-MotionTest $kept
    }
}

Test-Case "MT5" "A toast rises, fades in and leaves" "a toast made by a sync from outside appears at the bottom right, rises and fades in, stays, and is gone some seconds later" {
    Initialize-PvUi
    $beforeMode = Get-GuestSetting "proposal-review.txt"
    $kept = Enter-MotionTest
    try {
        Set-GuestSetting "proposal-review.txt" "(none)"
        Start-GuestApp -Arguments $pvUiDir, "_HOME"
        Wait-AppPage -TimeoutSec 20
        [void](Wait-ScreenStill -TimeoutSec 20 -MinSec 2 -QuietMs 1500 -What "the page has come in" -PassThru)
        # The toast is for reviews new to the app: it must have counted those that wait before the
        # sync adds one, and it asks the backend every five seconds (as RV1 waits).
        Hold-For 8 -Reason "MT5: the app takes its first count of waiting reviews on a poll of its own, before the sync"
        $info = Get-GuestWindowInfo "codelore-app"
        if (-not $info) { throw "the app has no window" }
        $base = Shot "toast-before"
        $mark = Get-AppLogMark
        $edit = Invoke-GuestScript -TimeoutSec 600 -Script ((Get-PvGuestScript) + "`nAdd-PvProposal '$pvUiDir' 'vmtoast' -Sync")
        # The frames catch the rise and fade-in (stretched eight times) and the toast in place.
        $sheet = Save-ShotBurst "toast-frames" -Seconds 60 -Every 0.5 -Until { [bool](Get-AppLogSince $mark "toast review:") } -TailSec 8
        $frames = @($script:BurstFrames)
        # The toast's card sits 25 px in from the window's right and bottom edges, 318 x 77 at this
        # size (210-toast-frames of report\vm-test-2026-12-11-0.9.0-gpu: the card at screen x 1225
        # to 1543, y 729 to 806, window right 1568, bottom 832). The region holds it with a margin
        # and little of the page. The card is dark on the dark page, so only its text and edges
        # differ: in place it changes about 19 percent of this region (0 without it; 3.6 percent of
        # the old 480 x 170 one, whose bar of 4 saw it in 1 of 11 frames), so the bar is 2 percent.
        $region = @(($info.Right - [int](360 * $info.Scale)), ($info.Bottom - [int](120 * $info.Scale)), [int](352 * $info.Scale), [int](112 * $info.Scale))
        $changes = @($frames | ForEach-Object { Get-ImageChange (Join-Path $shots $base) $_ -Region $region })
        $visible = @(0..($changes.Count - 1) | Where-Object { $changes[$_] -ge 0.02 })
        $appeared = $visible.Count -gt 0
        # The app stretches the toast's stay with the motion too (notify.rs: scaled(TOAST_HOLD), 6 s,
        # so 48 s here, and its exit 120 ms to about 1 s): wait for the corner to be empty again.
        $leftAt = $null
        if ($appeared) {
            $probe = Join-Path (Split-Path -Parent $frames[0]) "probe.png"
            $leftAt = Wait-Until -What "MT5: the toast has left its corner (its 6 s stay stretched eight times)" -TimeoutSec 90 -IntervalMs 2000 {
                Save-Screenshot $probe | Out-Null
                if ((Get-ImageChange (Join-Path $shots $base) $probe -Region $region) -lt 0.01) { Get-Date }
            }
            Remove-Item $probe -Force -ErrorAction SilentlyContinue
        }
        $empty = Shot "toast-gone"
        $gone = $appeared -and [bool]$leftAt -and (Get-ImageChange (Join-Path $shots $base) (Join-Path $shots $empty) -Region $region) -lt 0.01
        $seen = if ($appeared -and $leftAt) { [math]::Round(($leftAt - (Get-Item $frames[$visible[0]]).LastWriteTime).TotalSeconds, 1) } else { 0 }
        $toast = [bool](Get-AppLogSince $mark "toast review:")
        Invoke-GuestBackendScript -Script (@'
$id = Get-RepoId 'calc'
foreach ($proposal in @((Invoke-Backend GET "/v1/repos/$id/proposals" | ConvertFrom-Json) | Where-Object { $_.status -eq 'pending' })) { Invoke-Backend POST "/v1/repos/$id/proposals/$($proposal.id)/reject" | Out-Null }
'@) | Out-Null
        Add-Result -Id "MT5" -Title "A toast rises, fades in and leaves" -Expect "the log says 'toast review:'; the toast is in the frames; its corner is empty again after its stay (6 s, stretched to about 48 s)" `
            -Status $(if ($toast -and $appeared -and $gone) { "pass" } else { "fail" }) -Shots @($sheet, $empty) -Output ($edit.Output) `
            -Observed "a proposal queued by a sync from outside while the window was open at CODELORE_MOTION_SCALE=8: the app logged a review toast: $toast; $($frames.Count) frames, the toast's corner differed from the empty one in $($visible.Count) of them; the corner was empty again about $seen s after the first of them (6 s times 8 expected), gone: $gone; read the contact sheet: the toast first lower and fainter (it rises 16 px), then in place; the last screenshot: the corner empty"
    } finally {
        Exit-MotionTest $kept
        Set-GuestSetting "proposal-review.txt" $beforeMode
        Complete-PvUiCase "MT5"
    }
}

# ---------------------------------------------------------------- FB1, the find bar
# Ctrl+F opens a card over a note's page, with the field, the counter ("3/12") and the steps;
# Enter and Shift+Enter step, Escape closes it. 0.9.0 gave the page room above the note, so
# that the card covers nothing. Which way depends on the note (ROADMAP, "Known issues", fixed
# 2026-12-06): a note shorter than its view moves down 66 px when the card opens; a longer one
# stays where it is, its title under the card, and has 66 px of room above its start, so that
# a turn of the wheel up brings the title out from under the card. The case finds out which the
# note is, as the app does: whether the note scrolls at all (at 992x688 every note of cl-core's
# wiki is longer than its view, 'Build and Test' too, which the 0.9.0 pass took for short). In
# a narrow pane the card holds the field and the close button only (the counter comes back
# first when the pane is wider, then the step buttons).
Test-Case "FB1" "Find in a note" "Ctrl+F opens the card; a short note moves down 66 px, a long one stays and a turn of the wheel up then moves it down 66 px; typing marks the matches, Enter and Shift+Enter step, Escape closes the card and the note goes back; in Edit mode the card keeps to the preview and gets longer as the pane widens" {
    if (-not $noteName) { throw "D2 produced no note to open" }
    # The note with the fewest lines that has the word looked for at least three times.
    $short = (Invoke-GuestScript -Script "Set-Location '$guestRepo'; (Get-ChildItem obsidian -Recurse -File -Filter *.md | Where-Object { `$_.Name -notmatch '^_' -and `$_.Length -gt 400 -and ([regex]::Matches([IO.File]::ReadAllText(`$_.FullName), '(?i)the')).Count -ge 3 } | Sort-Object { @(Get-Content `$_.FullName | Where-Object { `$_.Trim() }).Count }, Length | Select-Object -First 1).BaseName").Output.Trim()
    if (-not $short) { $short = $noteName }
    $taken = @()
    $path = { param($name) Join-Path $shots $name }
    # The Edit-mode part hides both panes, and the app keeps that across starts (PN1): they are
    # put back as they were when the case ends, or SF1 and the cases after it start without them.
    $panesBefore = Get-GuestPanes
    try {
        Stop-GuestApp
        Set-GuestSetting "backdrop.txt" "off" prefs
        Start-GuestApp -Arguments $guestRepo, $short
        Wait-AppPage -TimeoutSec 15
        Hold-For 1.5 -Reason "the page's entrance animation"
        $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
        if (-not $info) { throw "the app has no window" }
        $body = @(($info.Left + [int](300 * $info.Scale)), ($info.Top + [int](120 * $info.Scale)), [int](380 * $info.Scale), [int](380 * $info.Scale))
        # The part of the note's column below the card (the card ends about 190 px below the
        # window's top), for the move that the wheel makes with the card standing still.
        $belowCard = @(($info.Left + [int](300 * $info.Scale)), ($info.Top + [int](200 * $info.Scale)), [int](380 * $info.Scale), [int](300 * $info.Scale))
        $overBody = @(($info.Left + [int](500 * $info.Scale)), ($info.Top + [int](400 * $info.Scale)))
        # Short or long, by the app's own rule: a note longer than its view scrolls.
        Move-Pointer -X $overBody[0] -Y $overBody[1]
        Wait-ScreenSettled -TimeoutSec 2
        $atTop = Shot "find-note-top"; $taken += $atTop
        Send-Scroll -Notches -3; Wait-ScreenSettled -TimeoutSec 3
        $scrolled = Shot "find-note-scrolled"; $taken += $scrolled
        $long = (Get-ImageChange (& $path $atTop) (& $path $scrolled) -Region $body) -ge 0.01
        Send-Scroll -Notches 6; Wait-ScreenSettled -TimeoutSec 3
        Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + 17)
        Wait-ScreenSettled -TimeoutSec 3
        $before = Shot "find-before"; $taken += $before
        Send-Keys "ctrl+f"; Wait-ScreenSettled -TimeoutSec 2
        $card = Shot "find-card"; $taken += $card
        # Measured below the card, which is in the second picture and not the first.
        $shift = Get-VerticalShift -Before (& $path $before) -After (& $path $card) -Region $belowCard -Max ([int](120 * $info.Scale))
        $room = $null
        if ($long) {
            # The long note stays; a turn of the wheel up shows the room above its start.
            Move-Pointer -X $overBody[0] -Y $overBody[1]
            Send-Scroll -Notches 3; Wait-ScreenSettled -TimeoutSec 3
            Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + 17)
            Wait-ScreenSettled -TimeoutSec 2
            $up = Shot "find-room-above"; $taken += $up
            $room = Get-VerticalShift -Before (& $path $card) -After (& $path $up) -Region $belowCard -Max ([int](120 * $info.Scale))
        }
        $expected = [int](66 * $info.Scale)
        # A word every note has, so that there are many matches.
        Send-Text "the"; Wait-ScreenSettled -TimeoutSec 2
        $typed = Shot "find-typed"; $taken += $typed
        Send-Keys "enter"; Wait-ScreenSettled -TimeoutSec 2
        $next = Shot "find-enter"; $taken += $next
        Send-Keys "shift+enter"; Wait-ScreenSettled -TimeoutSec 2
        $previous = Shot "find-shift-enter"; $taken += $previous
        $stepped = Get-ImageChange (& $path $typed) (& $path $next) -Region $body
        Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 2
        $closed = Shot "find-closed"; $taken += $closed
        $restored = Get-ImageChange (& $path $before) (& $path $closed) -Region $body
        # Edit mode: the card stays in the preview; with both panes open the preview is narrow.
        Stop-GuestApp
        Start-GuestApp -Arguments $guestRepo, "edit:$short"
        Wait-AppPage -TimeoutSec 15
        Hold-For 1.5 -Reason "the page's entrance animation"
        $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
        if ($info) {
            # The click gives the preview, not the editor, the keys; the card is asked for after it.
            Send-Click -X ($info.Left + [int]($info.Width - 120 * $info.Scale)) -Y ($info.Top + [int](300 * $info.Scale))
            Send-Keys "ctrl+f"; Wait-ScreenSettled -TimeoutSec 2
            Send-Text "the"; Wait-ScreenSettled -TimeoutSec 2
            $taken += Shot "find-edit-narrow"
            Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 1
            Send-Keys "ctrl+alt+b"; Wait-ScreenSettled -TimeoutSec 3
            Send-Keys "ctrl+b"; Wait-ScreenSettled -TimeoutSec 3
            Send-Keys "ctrl+f"; Wait-ScreenSettled -TimeoutSec 2
            Send-Text "the"; Wait-ScreenSettled -TimeoutSec 2
            $taken += Shot "find-edit-wide"
            Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 1
        }
        $near = { param($measured, $wanted) [math]::Abs($measured.Shift - $wanted) -le [int](10 * $info.Scale) }
        $moved = if ($long) { (& $near $shift 0) -and $room -and (& $near $room $expected) } else { & $near $shift $expected }
        $how = if ($long) {
            "longer than its view (the wheel scrolled it): Ctrl+F moved its body down $($shift.Shift) px (expected 0, misfit $($shift.Misfit)), then a turn of the wheel up moved it down $($room.Shift) px (expected about $expected, misfit $($room.Misfit))"
        } else {
            "shorter than its view (the wheel did not scroll it): Ctrl+F moved its body down $($shift.Shift) px (expected about $expected, misfit $($shift.Misfit))"
        }
        Add-Result -Id "FB1" -Title "Find in a note" -Expect "a short note moves down about 66 px with the card, a long one stays and has 66 px of room above it; back when the card closes; Enter steps the marks" `
            -Status $(if ($moved -and $restored -lt 0.01 -and $stepped -ge 0.0005) { "pass" } else { "fail" }) -Shots $taken `
            -Observed "the note '$short' at 992x688, $how; Enter changed $(Format-Share $stepped) of its body, Escape left $(Format-Share $restored) of it different from before; read the screenshots: the card at the top right with the field, the counter such as '3/12' and the step buttons (find-card to find-shift-enter), the marks on the matches, the lit one moving with Enter and Shift+Enter, the note's title below the card; find-edit-narrow: the card holds the field and the close button only and stays inside the preview; find-edit-wide (both panes hidden): the counter has come back, then the step buttons"
    } finally {
        Stop-GuestApp
        Invoke-GuestScript -Script 'Remove-Item "$env:APPDATA\CodeLore\backdrop.txt" -ErrorAction SilentlyContinue' | Out-Null
        Restore-GuestPanes $panesBefore
    }
}

# ---------------------------------------------------------------- SF1, the sidebar's filter
# "Filter notes" (the palette, or the search icon in the sidebar's header) opens a field under the
# header that filters the tree as it is typed. In 0.9.0: a click anywhere else folds the field
# when the button is let go (the filter stays and the icon is lit, its tooltip names the filter,
# and the icon brings the field back with its text); a click on a filtered row opens its note; the
# field slides; and it stays when another window takes the focus (not proven on the host).
# The sidebar header's search icon (lit while a filter is set), the first of its three buttons.
# Measured on 224-filter-icon-back.png of report\vm-test-2026-12-11-0.9.0-gpu (nogpu 144, the
# same pixels; window 992x688 at (16,12)): the button spans screen x 196 to 222 and y 70 to 87,
# its middle (209,78). The old guess (222,58) hit the next button, "collapse all" (x 228 to 254).
$layout.filterIcon = @(193, 66)
Test-Case "SF1" "The sidebar's filter" "the filter field opens, filters the tree, stays when another window takes the focus, folds on a click elsewhere and keeps its filter, comes back with its text, and a click on a filtered row opens the note" {
    if (-not $noteName) { throw "D2 produced no note to open" }
    $taken = @()
    $path = { param($name) Join-Path $shots $name }
    # The case needs the sidebar (and the page beside the details pane as a user has it): both
    # panes shown before the start, whatever an earlier case left; put back as they were after.
    $panesBefore = Get-GuestPanes
    try {
        Stop-GuestApp
        Set-GuestSetting "backdrop.txt" "off" prefs
        Set-GuestSetting "sidebar.txt" "shown" prefs
        Set-GuestSetting "details.txt" "shown" prefs
        Start-GuestApp -Arguments $guestRepo, "_HOME"
        Wait-AppPage -TimeoutSec 15
        Hold-For 1.5 -Reason "the page's entrance animation"
        $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
        if (-not $info) { throw "the app has no window" }
        Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + 17)
        Wait-ScreenSettled -TimeoutSec 3
        $region = Get-SidebarRegion $info
        $plain = Shot "filter-plain"; $taken += $plain
        Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
        Send-Text "filter notes"; Wait-ScreenSettled -TimeoutSec 2
        Send-Keys "enter"; Wait-ScreenSettled -TimeoutSec 3
        $opened = Shot "filter-field"; $taken += $opened
        Send-Text "agents"; Wait-ScreenSettled -TimeoutSec 3
        $filtered = Shot "filter-typed"; $taken += $filtered
        $filters = (Get-ImageChange (& $path $plain) (& $path $filtered) -Region $region) -ge 0.02
        # Another window takes the focus (a click on the empty taskbar, as RV3 does it): the field stays.
        $window = Get-GuestWindowInfo "codelore-app"
        Send-Click -X 60 -Y ([int](($window.Free.Bottom + $window.Screen.Height) / 2))
        Hold-For 2 -Reason "SF1: the focus has gone to the taskbar; a field that folds on losing it does so at once"
        $away = Shot "filter-other-window"; $taken += $away
        $stays = (Get-ImageChange (& $path $filtered) (& $path $away) -Region $region) -lt 0.01
        # A click on the page, not the sidebar's header: the field folds when the button is let go.
        Send-RestedClick -X ($info.Left + [int](640 * $info.Scale)) -Y ($info.Top + [int](420 * $info.Scale))
        Wait-ScreenSettled -TimeoutSec 3
        $folded = Shot "filter-folded"; $taken += $folded
        $foldedChange = Get-ImageChange (& $path $away) (& $path $folded) -Region $region
        $isFolded = $foldedChange -ge 0.005
        # The lit icon brings the field back with its text (layout filterIcon). The picture waits for
        # the field: the sidebar's part of the screen (as a part of the small frames the waits
        # compare) differs from the folded one, then the slide stands still. The palette's command
        # stays the fallback, so that the row click below has its field; the case fails without it.
        $iconX, $iconY = Get-LayoutPoint -Info $info -Name "filterIcon"
        $screenSize = Get-GuestScreenSize
        $thumb = @(
            [int]($region[0] * $script:ThumbnailWidth / $screenSize.Width), [int]($region[1] * $script:ThumbnailHeight / $screenSize.Height),
            [int]($region[2] * $script:ThumbnailWidth / $screenSize.Width), [int]($region[3] * $script:ThumbnailHeight / $screenSize.Height))
        $foldedFrame = Get-ScreenFrame
        Send-RestedClick -X $iconX -Y $iconY
        [void](Wait-Until -What "the filter field is back in the sidebar after a click on its icon" -TimeoutSec 4 -IntervalMs 200 {
                (Get-ScreenShare $foldedFrame (Get-ScreenFrame) $thumb) -ge 0.03
            })
        Wait-ScreenSettled -TimeoutSec 3 -Region $thumb -What "the filter field has slid in"
        $icon = Shot "filter-icon-back"; $taken += $icon
        $byIcon = (Get-ImageChange (& $path $folded) (& $path $icon) -Region $region) -ge 0.005
        if (-not $byIcon) {
            Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
            Send-Text "filter notes"; Wait-ScreenSettled -TimeoutSec 2
            Send-Keys "enter"; Wait-ScreenSettled -TimeoutSec 3
            $taken += Shot "filter-palette-back"
        }
        # A click on a filtered row opens its note: down the tree's rows until the log says a note was drawn.
        $mark = Get-AppLogMark
        $opened = $false; $row = $null
        foreach ($dy in 0, 1, 2, 3, 4, 5) {
            $rowY = $info.Top + [int]((190 + 28 * $dy) * $info.Scale)
            Send-RestedClick -X ($info.Left + [int](124 * $info.Scale)) -Y $rowY -RestSeconds 0.5
            $line = Wait-AppPage -Navigated -Kind note -Since $mark -TimeoutSec 3 -PassThru
            if ($line) { $opened = $true; $row = $rowY; break }
        }
        Wait-ScreenSettled -TimeoutSec 3
        $taken += Shot "filter-row-clicked"
        $ok = $filters -and $stays -and $isFolded -and $byIcon -and $opened
        Add-Result -Id "SF1" -Title "The sidebar's filter" -Expect "the field filters the tree, stays when the focus goes to the taskbar, folds on a click on the page, comes back by a click on the lit icon, a click on a filtered row opens a note" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Shots $taken `
            -Observed "panes before the case: sidebar '$($panesBefore.Sidebar)', details '$($panesBefore.Details)' (both set shown for it); typed 'agents' after the palette's Filter notes: the sidebar changed $(if ($filters) { 'clearly' } else { 'little' }); with the taskbar clicked the field stayed: $stays; a click on the page folded it: $isFolded ($(Format-Share $foldedChange) of the sidebar changed); a click on the lit icon at ($iconX,$iconY) brought it back: $byIcon$(if (-not $byIcon) { ' (the palette brought it back for the row click)' }); a click on a row at y=$row opened a note: $opened; read the screenshots: filter-typed (the field with 'agents' and only the matching notes and their folders), filter-folded (the field gone, the tree still filtered, the search icon lit; its tooltip reads 'Filter notes: agents' when hovered), filter-icon-back (the field back with 'agents' in it), and the slide of the row in the pictures after the palette's Enter (MT2 catches it halfway)"
    } finally {
        Stop-GuestApp
        Invoke-GuestScript -Script 'Remove-Item "$env:APPDATA\CodeLore\backdrop.txt" -ErrorAction SilentlyContinue' | Out-Null
        Restore-GuestPanes $panesBefore
    }
}

# ---------------------------------------------------------------- GS, pictures for the user guide (-GuideShots)
# Off unless asked for. These four stand alone (they need the wiki of cl-core
# and an installed app); the pictures of states other cases make are taken
# inside those cases (RV1, RV2, RC1, RC2, TT1, DV1, AV1, WK1, SE1, TR4, IS4).
# The scroll of a settings page was read off 0.9.1's pictures: a notch scrolls 72 px of the
# 1536x820 window, and the Repositories page ends 462 px down.
if ($GuideShots) {
    function Save-GuideSettingsPage {
        param([string]$Id, [string]$Category, [string]$Name, [int]$Notches)
        $info = Start-GuidePage -Arguments $guestRepo, "settings:$Category"
        # Over the page for the wheel, but right of the cards: at the window's middle the pointer
        # rested on a select and lit its border in the guide's picture (0.9.1 and the 0.10.0 full pass).
        Move-Pointer -X ($info.Left + [int]($info.Width * 0.85)) -Y ($info.Top + [int]($info.Height / 2))
        Wait-ScreenSettled -TimeoutSec 1
        if ($Notches) { Send-Scroll (-$Notches); Wait-ScreenSettled -TimeoutSec 3 }
        $shot = Shot "guide-$Category"
        Save-GuideShot -Name $Name -Frame (Join-Path $shots $shot) -Info $info
        Stop-GuestApp
        $shot
    }

    Test-Case "GS1" "Guide picture: Settings, Appearance" "settings-appearance.png shows the Theme, Motion and Zoom cards" {
        # 0 notches: the page's title, then Theme, Motion and Zoom (12 notches, as 0.9.1 took it, scrolled
        # to Tabs, Sidebar and Startup, and the picture missed the cards the guide names first).
        $shot = Save-GuideSettingsPage -Id "GS1" -Category "appearance" -Name "settings-appearance.png" -Notches 0
        Add-Result -Id "GS1" -Title "Guide picture: Settings, Appearance" -Expect "screenshots\guide\settings-appearance.png" -Status note -Shots @($shot) `
            -Observed "Settings > Appearance at 1536x820, not scrolled; read the picture: the page's title with the Theme, Motion and Zoom cards in view, the top of Tabs below them"
    }

    Test-Case "GS2" "Guide picture: Settings, Repositories" "settings-repositories.png shows Auto explaining with Notes per session, and Kept from coding agents" {
        $before = (Invoke-GuestScript -Script "if (Test-Path `"`$env:LOCALAPPDATA\CodeLore\auto-explain.txt`") { (Get-Content `"`$env:LOCALAPPDATA\CodeLore\auto-explain.txt`" -Raw).Trim() } else { '(none)' }").Output.Trim()
        try {
            Invoke-GuestScript -Script "New-Item -ItemType Directory -Force `"`$env:LOCALAPPDATA\CodeLore`" | Out-Null; Set-Content `"`$env:LOCALAPPDATA\CodeLore\auto-explain.txt`" 'on' -NoNewline" | Out-Null
            $shot = Save-GuideSettingsPage -Id "GS2" -Category "repositories" -Name "settings-repositories.png" -Notches 0
        } finally {
            if ($before -eq "(none)") {
                Invoke-GuestScript -Script "Remove-Item `"`$env:LOCALAPPDATA\CodeLore\auto-explain.txt`" -ErrorAction SilentlyContinue" | Out-Null
            } else {
                Invoke-GuestScript -Script "Set-Content `"`$env:LOCALAPPDATA\CodeLore\auto-explain.txt`" '$before' -NoNewline" | Out-Null
            }
        }
        Add-Result -Id "GS2" -Title "Guide picture: Settings, Repositories" -Expect "screenshots\guide\settings-repositories.png" -Status note -Shots @($shot) `
            -Observed "Settings > Repositories at 1536x820 with auto explaining on (the switch is back to '$before' afterwards); read the picture: Auto explaining with Notes per session, and the Kept from coding agents card"
    }

    Test-Case "GS3" "Guide picture: Waiting notes" "waiting-notes.png shows the Waiting notes page" {
        $info = Start-GuidePage -Arguments $guestRepo, "waiting:"
        $shot = Shot "guide-waiting"
        Save-GuideShot -Name "waiting-notes.png" -Frame (Join-Path $shots $shot) -Info $info
        Stop-GuestApp
        Add-Result -Id "GS3" -Title "Guide picture: Waiting notes" -Expect "screenshots\guide\waiting-notes.png" -Status note -Shots @($shot) `
            -Observed "the Waiting notes page of cl-core at 1536x820; read the picture: the list of notes that wait for an explanation"
    }

    Test-Case "GS4" "Guide picture: the command palette" "palette.png shows the palette open over a note" {
        if (-not $noteName) { throw "D2 produced no note to open" }
        $info = Start-GuidePage -Arguments $guestRepo, $noteName
        Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
        $shot = Shot "guide-palette"
        Save-GuideShot -Name "palette.png" -Frame (Join-Path $shots $shot) -Info $info
        Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 1
        Stop-GuestApp
        Add-Result -Id "GS4" -Title "Guide picture: the command palette" -Expect "screenshots\guide\palette.png" -Status note -Shots @($shot) `
            -Observed "the note '$noteName' at 1536x820 with the palette opened by Ctrl+K; read the picture: the palette's box over the note"
    }

    # 0.9.0: the pictures of what the release added to the window. The Repositories page ends 462 px
    # down: Agents and edits is a card of its foot, so its picture is taken at the end (8 notches),
    # and Proposal review, above it, with fewer (5) so that the two pictures differ. At 4 notches
    # the help text of Auto explaining sits half cut under the title bar; at 5 no line is cut.
    Test-Case "GS5" "Guide picture: Settings, Proposal review" "settings-proposal-review.png shows the card Proposal review with the select Who decides proposals" {
        $before = Get-GuestSetting "proposal-review.txt"
        try {
            Set-GuestSetting "proposal-review.txt" "(none)"
            $shot = Save-GuideSettingsPage -Id "GS5" -Category "repositories" -Name "settings-proposal-review.png" -Notches 5
        } finally {
            Set-GuestSetting "proposal-review.txt" $before
        }
        Add-Result -Id "GS5" -Title "Guide picture: Settings, Proposal review" -Expect "screenshots\guide\settings-proposal-review.png" -Status note -Shots @($shot) `
            -Observed "Settings > Repositories at 1536x820 scrolled 5 notches (360 px), the row Notes per session at the top, the mode Ask me (no file); read the picture: the card 'Proposal review' whole in the upper half with 'Who decides proposals' and its help text, no text line cut at the top and 'Agents and the project list' starting below it. It must differ from settings-agents-and-edits.png: 0.9.1's third pass scrolled both pages 6 notches, which is the end of the page (462 px), and the two pictures came out the same"
    }

    Test-Case "GS6" "Guide picture: Settings, Agents and edits" "settings-agents-and-edits.png shows the card Agents and edits with its switch on" {
        $before = Get-GuestSetting "agents-facts.txt"
        try {
            Set-GuestSetting "agents-facts.txt" "(none)"
            $shot = Save-GuideSettingsPage -Id "GS6" -Category "repositories" -Name "settings-agents-and-edits.png" -Notches 8
        } finally {
            Set-GuestSetting "agents-facts.txt" $before
        }
        Add-Result -Id "GS6" -Title "Guide picture: Settings, Agents and edits" -Expect "screenshots\guide\settings-agents-and-edits.png" -Status note -Shots @($shot) `
            -Observed "Settings > Repositories at 1536x820 scrolled 8 notches, which is past the page's end (462 px down), so the page stands at its end and the picture is the foot of the page; the switch on (no file); read the picture: the card 'Agents and edits' whole, with 'Give agents a file's wiki facts before an edit' in view, between Agents and the project list and Kept from coding agents"
    }

    Test-Case "GS7" "Guide picture: the Review page with Approve everything on" "review-approve-everything.png shows the red banner above the Review page" {
        Initialize-PvUi
        $before = Get-GuestSetting "proposal-review.txt"
        try {
            Set-GuestSetting "proposal-review.txt" "all"
            $info = Start-GuidePage -Arguments $pvUiDir, "review:"
            $shot = Shot "guide-review-all"
            Save-GuideShot -Name "review-approve-everything.png" -Frame (Join-Path $shots $shot) -Info $info
            Stop-GuestApp
        } finally {
            Set-GuestSetting "proposal-review.txt" $before
            Complete-PvUiCase "GS7"
        }
        Add-Result -Id "GS7" -Title "Guide picture: the Review page with Approve everything on" -Expect "screenshots\guide\review-approve-everything.png" -Status note -Shots @($shot) `
            -Observed "the Review page of a demo crate at 1536x820 with the mode all (the file is back to '$before'); read the picture: the red banner 'Approve everything is on: new proposals are applied without review.' above the page"
    }

    Test-Case "GS8" "Guide picture: the empty Coverage page" "coverage-empty.png shows the page of a repository with no coverage report" {
        $dir = "$guestHome\repos\invoices"
        $made = Invoke-GuestScript -TimeoutSec 600 -Script ((Get-PvGuestScript) + "`nInitialize-PvRepo '$dir' -Name invoices`n'built'")
        if ($made.Output -notmatch "built") { throw "the demo crate could not be made: $($made.Output) $($made.Stderr)" }
        try {
            $info = Start-GuidePage -Arguments $dir, "coverage:"
            $shot = Shot "guide-coverage-empty"
            Save-GuideShot -Name "coverage-empty.png" -Frame (Join-Path $shots $shot) -Info $info
            Stop-GuestApp
        } finally {
            Remove-GuestProjects "invoices"
        }
        Add-Result -Id "GS8" -Title "Guide picture: the empty Coverage page" -Expect "screenshots\guide\coverage-empty.png" -Status note -Shots @($shot) `
            -Observed "the Coverage page of a demo crate with no report at 1536x820; read the picture: 'This repository has no coverage report yet.', the places it looks and the command line that adds one, no red alert"
    }

    Test-Case "GS9" "Guide picture: the find card" "find-card.png shows the card at the top of a note with the matches marked" {
        if (-not $noteName) { throw "D2 produced no note to open" }
        $info = Start-GuidePage -Arguments $guestRepo, $noteName
        Send-Keys "ctrl+f"; Wait-ScreenSettled -TimeoutSec 2
        Send-Text "the"; Wait-ScreenSettled -TimeoutSec 2
        $shot = Shot "guide-find"
        Save-GuideShot -Name "find-card.png" -Frame (Join-Path $shots $shot) -Info $info
        Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 1
        Stop-GuestApp
        Add-Result -Id "GS9" -Title "Guide picture: the find card" -Expect "screenshots\guide\find-card.png" -Status note -Shots @($shot) `
            -Observed "the note '$noteName' at 1536x820 after Ctrl+F and 'the'; read the picture: the card with the field, the counter and the step buttons, the matches marked, the note's title below the card"
    }

    # 0.9.1: three pictures the guide used since 0.8.1 that no case took; the graph's labels and the
    # editor's toolbar have changed since.
    Test-Case "GS14" "Guide picture: the graph" "graph.png shows the dependency graph with its labels" {
        $info = Start-GuidePage -Arguments $guestRepo, "graph:"
        Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + [int](17 * $info.Scale))
        [void](Wait-ScreenStill -TimeoutSec 12 -MinSec 2 -QuietMs 1500 -What "the graph has settled" -PassThru)
        $shot = Shot "guide-graph"
        Save-GuideShot -Name "graph.png" -Frame (Join-Path $shots $shot) -Info $info
        Stop-GuestApp
        Add-Result -Id "GS14" -Title "Guide picture: the graph" -Expect "screenshots\guide\graph.png" -Status note -Shots @($shot) `
            -Observed "the graph of cl-core at 1536x820; read the picture: nodes with their names past the node on a backing, no name over another"
    }

    Test-Case "GS15" "Guide picture: the editor" "editor.png shows a note in the editor with its preview" {
        if (-not $noteName) { throw "D2 produced no note to open" }
        $info = Start-GuidePage -Arguments $guestRepo, "edit:$noteName"
        $shot = Shot "guide-editor"
        Save-GuideShot -Name "editor.png" -Frame (Join-Path $shots $shot) -Info $info
        Stop-GuestApp
        Add-Result -Id "GS15" -Title "Guide picture: the editor" -Expect "screenshots\guide\editor.png" -Status note -Shots @($shot) `
            -Observed "the note '$noteName' opened in Edit mode at 1536x820, nothing typed; read the picture: the source and its preview, Save and Close editor in the toolbar"
    }

    Test-Case "GS16" "Guide picture: the theme menu" "theme-menu.png shows the toolbar's theme menu open over a note" {
        if (-not $noteName) { throw "D2 produced no note to open" }
        $info = Start-GuidePage -Arguments $guestRepo, $noteName
        Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
        Send-Text "choose theme"; Wait-ScreenSettled -TimeoutSec 2
        Send-Keys "enter"; Wait-ScreenSettled -TimeoutSec 3
        $shot = Shot "guide-theme-menu"
        Save-GuideShot -Name "theme-menu.png" -Frame (Join-Path $shots $shot) -Info $info
        Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 1
        Stop-GuestApp
        Add-Result -Id "GS16" -Title "Guide picture: the theme menu" -Expect "screenshots\guide\theme-menu.png" -Status note -Shots @($shot) `
            -Observed "the note '$noteName' at 1536x820 with the theme menu opened from the palette's Choose theme; read the picture: the menu under the toolbar's theme button, each theme with its swatch, the one in use marked"
    }

    # The guide's picture of an update offer shows CodeLore offering one. U2 starts from the
    # previous release, which is named CodeWiki, so the picture is taken here: the stand-in
    # serves the package under a later version's name, the app checks when it starts and
    # Home offers it; nothing is installed.
    Test-Case "GS17" "Guide picture: an update offered" "update-notice.png shows Home offering a newer CodeLore" {
        $current = Get-ZipVersion $Zip
        $parts = $current -split '\.'
        $offer = "$($parts[0]).$($parts[1]).$([int]($parts[2] -replace '\D.*$', '') + 1)"
        Stop-GuestApp
        Start-UpdateStandIn -OfferVersion $offer | Out-Null
        try {
            # The check runs once a day; an earlier case's app may have run it today.
            Invoke-GuestScript -Script 'Remove-Item "$env:APPDATA\CodeLore\update_checked.txt" -ErrorAction SilentlyContinue' | Out-Null
            $info = Start-GuidePage -Arguments @($guestRepo)
            $offered = Wait-Until -What "Home offers $offer" -TimeoutSec (30 * $Pace) -IntervalMs 1000 {
                (Invoke-GuestScript -Script "Get-Content '$($script:Vm.GuestDir)\update\requests.log' -ErrorAction SilentlyContinue | Select-String 'releases/latest' -Quiet").Output -match 'True'
            }
            Wait-ScreenSettled -TimeoutSec 3
            $shot = Shot "guide-update-offered"
            Save-GuideShot -Name "update-notice.png" -Frame (Join-Path $shots $shot) -Info $info
            Stop-GuestApp
            Add-Result -Id "GS17" -Title "Guide picture: an update offered" -Expect "screenshots\guide\update-notice.png" -Status note -Shots @($shot) `
                -Observed "CodeLore $current on Home at 1536x820, the stand-in offering $offer (asked: $([bool]$offered)); read the picture: Home with the line 'CodeLore $offer is available.' and its button 'Update to $offer', in the CodeLore window with the new icon"
        } finally {
            Stop-UpdateStandIn
            Invoke-GuestScript -Script 'Remove-Item "$env:APPDATA\CodeLore\update_checked.txt" -ErrorAction SilentlyContinue' | Out-Null
        }
    }

    Test-Case "GS10" "Guide picture: the sidebar's filter" "sidebar-filter.png shows the filter field under the sidebar's header with the tree filtered" {
        if (-not $noteName) { throw "D2 produced no note to open" }
        $info = Start-GuidePage -Arguments $guestRepo, $noteName
        Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
        Send-Text "filter notes"; Wait-ScreenSettled -TimeoutSec 2
        Send-Keys "enter"; Wait-ScreenSettled -TimeoutSec 3
        Send-Text "agents"; Wait-ScreenSettled -TimeoutSec 3
        $shot = Shot "guide-filter"
        Save-GuideShot -Name "sidebar-filter.png" -Frame (Join-Path $shots $shot) -Info $info
        Stop-GuestApp
        Add-Result -Id "GS10" -Title "Guide picture: the sidebar's filter" -Expect "screenshots\guide\sidebar-filter.png" -Status note -Shots @($shot) `
            -Observed "the note '$noteName' at 1536x820 after the palette's Filter notes and 'agents'; read the picture: the field under the header with the text and the tree cut to the notes that match"
    }
}

# ---------------------------------------------------------------- DV1, the diagram viewer
# A drawn Mermaid diagram in a note is a link, and a click on it opens the
# diagram viewer over the window; Escape closes it (main.rs, open_diagram). The
# wiki of cl-core has no diagram: its notes are rules' notes of a single crate,
# and only a flow note has one (a "Crate Dependency Flow" needs two crates). So
# this case builds a small Rust workspace of three crates in the guest, writes
# its wiki, and opens the flow note. Where the diagram is on the page is not
# known to the script; it clicks down the column and tells the viewer by the
# change in the picture (Get-ImageChange).
Test-Case "DV1" "Open a diagram in the viewer, and close it" "a click on the flow note's diagram opens the viewer; Escape closes it and the note is as before" {
    $demo = "$guestHome\repos\shop"
    # The workspace's files, sent as one JSON text so that no quote has to be escaped twice.
    $demoFiles = [ordered]@{
        "Cargo.toml"              = "[workspace]`nmembers = [`"crates/*`"]`nresolver = `"2`"`n"
        "crates/catalog/Cargo.toml" = "[package]`nname = `"catalog`"`nversion = `"0.1.0`"`nedition = `"2021`"`n"
        "crates/catalog/src/lib.rs" = "/// The prices the other two crates read.`npub fn price() -> u32 { 1 }`n"
        "crates/cart/Cargo.toml"  = "[package]`nname = `"cart`"`nversion = `"0.1.0`"`nedition = `"2021`"`n`n[dependencies]`ncatalog = { path = `"../catalog`" }`n"
        "crates/cart/src/lib.rs"  = "/// Adds up the catalog prices.`npub fn total() -> u32 { catalog::price() + 1 }`n"
        "crates/checkout/Cargo.toml" = "[package]`nname = `"checkout`"`nversion = `"0.1.0`"`nedition = `"2021`"`n`n[dependencies]`ncatalog = { path = `"../catalog`" }`ncart = { path = `"../cart`" }`n"
        "crates/checkout/src/lib.rs" = "/// Charges the cart at the catalog price.`npub fn charge() -> u32 { cart::total() + catalog::price() }`n"
    }
    $encoded = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes(($demoFiles | ConvertTo-Json -Compress)))
    $setup = Invoke-GuestScript -TimeoutSec 300 -Script (@'
$demo = '{{DEMO}}'
Remove-Item -Recurse -Force $demo -ErrorAction SilentlyContinue
$files = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{{FILES}}')) | ConvertFrom-Json
foreach ($property in $files.PSObject.Properties) {
    $path = Join-Path $demo ($property.Name -replace '/', '\')
    New-Item -ItemType Directory -Force (Split-Path $path) | Out-Null
    [System.IO.File]::WriteAllText($path, $property.Value)
}
Set-Location $demo
& '{{CODELORE}}' init 2>&1
"init exit: $LASTEXITCODE"
& '{{CODELORE}}' update 2>&1
"update exit: $LASTEXITCODE"
$flow = Get-ChildItem (Join-Path $demo 'obsidian') -Recurse -Filter '*Dependency Flow.md' | Select-Object -First 1
"flow note: $(if ($flow) { $flow.BaseName } else { 'none' })"
$fence = [string][char]96 * 3 + 'mermaid'
"has diagram: $(if ($flow) { (Get-Content $flow.FullName -Raw).Contains($fence) } else { $false })"
$global:LASTEXITCODE = 0
'@).Replace('{{DEMO}}', $demo).Replace('{{FILES}}', $encoded).Replace('{{CODELORE}}', "$guestTarget\codelore.exe")
    $flowName = if ($setup.Output -match "flow note: (.+)") { $Matches[1].Trim() } else { "none" }
    if ($flowName -eq "none" -or $setup.Output -notmatch "has diagram: True") {
        Add-Result -Id "DV1" -Title "Open a diagram in the viewer, and close it" -Expect "the demo wiki has a flow note with a diagram" -Status fail -Output $setup.Output `
            -Observed "the demo workspace's wiki has no flow note with a Mermaid diagram; see the output"
        return
    }
    # With both side panes hidden, the note's column is in the middle of the
    # window. The background graph (0.4.0) is off: with a graphics card it
    # drifts, the window then never matches its earlier picture, and every
    # closed viewer looked like a link that had been followed.
    Invoke-GuestScript -Script 'New-Item -ItemType Directory -Force "$env:APPDATA\CodeLore" | Out-Null; Set-Content "$env:APPDATA\CodeLore\sidebar.txt" hidden -NoNewline; Set-Content "$env:APPDATA\CodeLore\details.txt" hidden -NoNewline; Set-Content "$env:APPDATA\CodeLore\backdrop.txt" off -NoNewline' | Out-Null
    $dvMark = Get-AppLogMark
    Start-GuestApp -Arguments $demo, $flowName
    # The diagram is drawn off the UI thread: a placeholder shows first, and
    # the app writes a line when the drawn diagrams have arrived.
    Wait-AppPage -TimeoutSec 25 -AndFilled diagrams
    Hold-For 1.5 -Reason "the page's entrance animation"
    # merman 0.12 follows Mermaid 12 and picks the ELK layout, which was left out of the build: every
    # flowchart failed with "render session lacks capability layout-elk" (fix cefc3af, Dagre as the
    # layout). A line of the app's log with those words fails the case, drawn or not.
    $layoutLines = @(Get-AppLogSince $dvMark "capability layout")
    $info = Get-GuestWindowInfo "codelore-app"
    if (-not $info) { throw "the app has no window" }
    $note = Shot "diagram-note"
    $base = Join-Path $shots $note
    $probeShot = Join-Path $logs "diagram-scan.png"
    $found = $null
    $attempts = 0
    $step = [int](40 * $info.Scale)
    foreach ($offset in -100, -250, 60) {
        $x = $info.Left + [int]($info.Width / 2) + [int]($offset * $info.Scale)
        for ($y = $info.Top + [int]($info.Height * 0.25); $y -lt $info.Bottom - $step; $y += $step) {
            Send-Click -X $x -Y $y
            $attempts += 1
            Wait-ScreenSettled -TimeoutSec 2.5
            Save-Screenshot $probeShot | Out-Null
            if ((Get-ImageChange $base $probeShot) -gt 0.02) {
                # Something opened. The viewer closes with Escape and leaves
                # the note as it was; a page that was navigated to does not.
                Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 2.5
                Save-Screenshot $probeShot | Out-Null
                if ((Get-ImageChange $base $probeShot) -lt 0.005) { $found = @($x, $y); break }
                # A link of the note was followed: start the note again.
                Stop-GuestApp
                Start-GuestApp -Arguments $demo, $flowName
                Wait-AppPage -TimeoutSec 25 -AndFilled diagrams
                Hold-For 1.5 -Reason "the page's entrance animation"
                Save-Screenshot $base | Out-Null
            }
        }
        if ($found) { break }
    }
    if (-not $found) {
        Add-Result -Id "DV1" -Title "Open a diagram in the viewer, and close it" -Expect "a click on the diagram opens the viewer; no 'capability layout' line in the app's log" -Status $(if ($layoutLines.Count) { "fail" } else { "note" }) -Shots @($note) `
            -Observed "$attempts clicks down the note's column found nothing that opens over the window and closes with Escape; lines of the app's log with 'capability layout': $($layoutLines.Count)$(if ($layoutLines.Count) { ' (' + $layoutLines[0] + ')' }); read the screenshot: whether the note shows a drawn diagram (a placeholder or the source means it was not drawn in time)"
    } else {
        Send-Click -X $found[0] -Y $found[1]
        Wait-ScreenSettled -TimeoutSec 8
        $open = Shot "diagram-viewer-open"
        if ($GuideShots) { Save-GuideShot -Name "diagram-viewer.png" -Frame (Join-Path $shots $open) }
        Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 3
        $closed = Shot "diagram-viewer-closed"
        $after = Get-ImageChange $base (Join-Path $shots $closed)
        Add-Result -Id "DV1" -Title "Open a diagram in the viewer, and close it" -Expect "the viewer opens over the note and Escape closes it" `
            -Status $(if ($after -lt 0.005 -and $layoutLines.Count -eq 0) { "pass" } else { "fail" }) -Shots @($note, $open, $closed) `
            -Observed "the flow note '$flowName' of a three-crate workspace built in the guest; lines of the app's log with 'capability layout' (the layout engine missing from the build): $($layoutLines.Count)$(if ($layoutLines.Count) { ' (' + $layoutLines[0] + ')' }); a click at ($($found[0]),$($found[1])) after $attempts tries opened something that covers the window, and Escape brought back the note (change from before: $([math]::Round($after * 100, 2)) percent of sampled pixels); read the screenshots: the second must be the diagram viewer (header 'Scroll to zoom, drag to move', a percentage, zoom buttons), sharp after the wait, the third the note"

        # MT6, the diagram dialog's entrance: the viewer rises when the diagram is clicked. The app is
        # started again with every motion stretched eight times and the click at the point that opened
        # it above is made; a picture taken at once is halfway. Runs with DV1 (it needs its demo
        # and the point it found), so -Only DV1 gives both; -Skip MT6 leaves it out.
        if (-not ($Skip | Where-Object { "MT6" -like $_ })) {
            $motion = Enter-MotionTest
            try {
                Start-GuestApp -Arguments $demo, $flowName
                Wait-AppPage -TimeoutSec 25 -AndFilled diagrams
                [void](Wait-ScreenStill -TimeoutSec 25 -MinSec 2 -QuietMs 1500 -What "the page has come in" -PassThru)
                $beforeShot = Shot "diagram-dialog-before"
                Send-Click -X $found[0] -Y $found[1]
                $midShot = Shot "diagram-dialog-midway"
                [void](Wait-ScreenStill -TimeoutSec 30 -MinSec 2 -QuietMs 1500 -What "the viewer has come in" -PassThru)
                $endShot = Shot "diagram-dialog-open"
                $first = Get-ImageChange (Join-Path $shots $beforeShot) (Join-Path $shots $midShot)
                $second = Get-ImageChange (Join-Path $shots $midShot) (Join-Path $shots $endShot)
                Add-Result -Id "MT6" -Title "The diagram dialog comes in by motion" -Expect "the picture right after the click is neither the note nor the settled viewer" `
                    -Status $(if ($first -ge 0.005 -and $second -ge 0.005) { "pass" } else { "fail" }) -Shots @($beforeShot, $midShot, $endShot) `
                    -Observed "CODELORE_MOTION_SCALE=8, a click at ($($found[0]),$($found[1])) on the diagram of '$flowName': the picture taken at once differs from the note by $(Format-Share $first) and from the settled viewer by $(Format-Share $second); read the screenshots: in the second the viewer's box is smaller, lower or fainter than in the third"
            } finally {
                Exit-MotionTest $motion
            }
        }
    }
    Stop-GuestApp
    # Put the guest back as the cases after this one expect: the panes shown,
    # cl-core the last repository, the demo not registered.
    Invoke-GuestScript -Script 'Set-Content "$env:APPDATA\CodeLore\sidebar.txt" shown -NoNewline; Set-Content "$env:APPDATA\CodeLore\details.txt" shown -NoNewline; Remove-Item "$env:APPDATA\CodeLore\backdrop.txt" -ErrorAction SilentlyContinue' | Out-Null
    Start-GuestApp -Arguments $guestRepo
    Wait-AppPage -TimeoutSec 12
    Hold-For 1.5 -Reason "the page's entrance animation"
    Invoke-GuestBackendScript -Script (@'
$id = Get-RepoId 'shop'
if ($id) { Invoke-Backend DELETE "/v1/repos/$id" | Out-Null }
Remove-Item -Recurse -Force '{{DEMO}}' -ErrorAction SilentlyContinue
'@).Replace('{{DEMO}}', $demo) | Out-Null
    Stop-GuestApp
}

# ---------------------------------------------------------------- fixtures built in the guest
# A fixture is written as text: a line "=== <path>" starts a file, its lines
# follow. The guest gets it as one base64 text (no quote to escape twice) and
# writes the files under a folder.
function ConvertFrom-FixtureText {
    param([Parameter(Mandatory)][string]$Text)
    $files = [ordered]@{}
    $name = $null
    $lines = New-Object System.Collections.Generic.List[string]
    foreach ($line in ($Text -split "`r?`n")) {
        if ($line -match '^=== (\S+)$') {
            if ($name) { $files[$name] = ($lines -join "`n") + "`n" }
            $name = $Matches[1]
            $lines = New-Object System.Collections.Generic.List[string]
        } elseif ($name) {
            $lines.Add($line)
        }
    }
    if ($name) { $files[$name] = ($lines -join "`n") + "`n" }
    $files
}

# The guest script text that writes the fixture's files under the folder that
# the script's $dir names (set by the caller before this text). The folder is
# emptied first.
function Get-FixtureWriter {
    param([Parameter(Mandatory)]$Files)
    $encoded = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes(($Files | ConvertTo-Json -Compress)))
    (@'
Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
$files = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{{FILES}}')) | ConvertFrom-Json
foreach ($property in $files.PSObject.Properties) {
    $path = Join-Path $dir ($property.Name -replace '/', '\')
    New-Item -ItemType Directory -Force (Split-Path $path) | Out-Null
    [System.IO.File]::WriteAllText($path, $property.Value)
}
'@).Replace('{{FILES}}', $encoded)
}

# A small Rust crate with four modules, and two settings files that hand-written notes can be about
# (ND1 and ND2). Its wiki is made with init and update.
$notesDemoText = @'
=== Cargo.toml
[package]
name = "notes-demo"
version = "0.1.0"
edition = "2021"
=== src/lib.rs
pub mod alpha;
pub mod beta;
pub mod gamma;
pub mod delta;
=== src/alpha.rs
/// Adds two numbers.
pub fn add(a: u32, b: u32) -> u32 { a + b }
/// Subtracts two numbers.
pub fn sub(a: u32, b: u32) -> u32 { a - b }
=== src/beta.rs
/// Doubles a number.
pub fn twice(x: u32) -> u32 { x * 2 }
/// Triples a number.
pub fn thrice(x: u32) -> u32 { x * 3 }
=== src/gamma.rs
/// Squares a number.
pub fn square(x: u32) -> u32 { x * x }
/// Cubes a number.
pub fn cube(x: u32) -> u32 { x * x * x }
=== src/delta.rs
/// Halves a number.
pub fn half(x: u32) -> u32 { x / 2 }
/// Negates a number.
pub fn negate(x: i32) -> i32 { -x }
=== legacy/service.cfg
# the service settings
name = service
mode = old
retries = 3
=== legacy/util.cfg
# the util settings
name = util
mode = old
retries = 3
'@

# ---------------------------------------------------------------- ND1, notes of deleted code (0.6.0)
# README, "When code is deleted or moved": a note nobody wrote in is deleted
# with its code; a note with someone's edits is not deleted by the sync alone.
# Without git nothing that holds written work is ever deleted, and the guest
# has none yet (git is installed by WK1, after the plugin cases), so this is
# the case without it: the sync only. ND2 has git and the retire proposals.
function Get-NoteOfSource {
    # The guest script text of a function that finds the note whose Source section names a file.
    @'
function Get-NoteOf($source) {
    Get-ChildItem (Join-Path $dir 'obsidian') -Recurse -Filter '*.md' |
        Where-Object { $_.BaseName -notmatch '^_' -and (Get-Content $_.FullName -Raw).Contains('`' + $source + '`') } |
        Sort-Object { if ($_.BaseName -match 'Module$') { 0 } else { 1 } }, { $_.FullName.Length } | Select-Object -First 1
}
'@
}

Test-Case "ND1" "A note of deleted code leaves the wiki; an edited one stays" "a sync after a source file is deleted removes the note nobody edited and keeps the note a person edited (no git: nothing written is deleted)" {
    $dir = "$guestHome\repos\notes-demo"
    $writer = "`$dir = '$dir'`n" + (Get-FixtureWriter (ConvertFrom-FixtureText $notesDemoText))
    $run = Invoke-GuestScript -TimeoutSec 600 -Script ($writer + "`n" + (Get-NoteOfSource) + (@'
Set-Location $dir
& '{{EXE}}' init 2>&1 | Out-Null
"init exit: $LASTEXITCODE"
& '{{EXE}}' update 2>&1 | Out-Null
"update exit: $LASTEXITCODE"
$beta = Get-NoteOf 'src/beta.rs'
$gamma = Get-NoteOf 'src/gamma.rs'
"beta note: $(if ($beta) { $beta.FullName.Substring($dir.Length + 1) } else { 'none' })"
"gamma note: $(if ($gamma) { $gamma.FullName.Substring($dir.Length + 1) } else { 'none' })"
if ($gamma) { Add-Content -LiteralPath $gamma.FullName -Value "`nA line a person wrote by hand.`n" }
Remove-Item (Join-Path $dir 'src\beta.rs'), (Join-Path $dir 'src\gamma.rs')
$out = & '{{EXE}}' update 2>&1 | ForEach-Object { "$_" }
"second update exit: $LASTEXITCODE"
$out | Select-Object -First 12 | ForEach-Object { "update says: $_" }
"beta note afterwards: $(if ($beta) { Test-Path -LiteralPath $beta.FullName } else { 'n/a' })"
"gamma note afterwards: $(if ($gamma) { Test-Path -LiteralPath $gamma.FullName } else { 'n/a' })"
"gamma still has the edit: $(if ($gamma -and (Test-Path -LiteralPath $gamma.FullName)) { (Get-Content -LiteralPath $gamma.FullName -Raw).Contains('A line a person wrote by hand.') } else { 'n/a' })"
$global:LASTEXITCODE = 0
'@).Replace('{{EXE}}', "$guestTarget\codelore.exe"))
    $found = $run.Output -match "beta note: (?!none)" -and $run.Output -match "gamma note: (?!none)"
    $ok = $found -and $run.Output -match "second update exit: 0" -and $run.Output -match "beta note afterwards: False" -and
        $run.Output -match "gamma note afterwards: True" -and $run.Output -match "gamma still has the edit: True"
    Add-Result -Id "ND1" -Title "A note of deleted code leaves the wiki; an edited one stays" -Expect "the unedited note of the deleted file is gone, the edited note is still there with its edit" `
        -Status $(if ($ok) { "pass" } elseif (-not $found) { "error" } else { "fail" }) -Output $run.Output `
        -Observed "$(($run.Output -split "`n" | Where-Object { $_ -match '^(beta|gamma) note' } | ForEach-Object { $_.Trim() }) -join '; '); the guest has no git here, so a note with edits stays until the deletion is committed (ND2 commits it)"
    Invoke-GuestScript -Script "Remove-Item -Recurse -Force '$dir' -ErrorAction SilentlyContinue" | Out-Null
}

# ---------------------------------------------------------------- LG1, languages and impacted tests (0.6.0)
# C#, Go, Kotlin, C and C++ have parsers; a language without one is mapped
# at file level. A small repository with a file or two of each is indexed, and
# the CLI's own output says what it knows: symbols by name, files by search,
# and impacted-tests with the command of each language's tool. No window.
$langDemoText = @'
=== go/go.mod
module example.com/app

go 1.22
=== go/store/store.go
package store

type Store struct{ items map[string]string }

func New() *Store { return &Store{items: map[string]string{}} }

func (s *Store) Get(key string) string { return s.items[key] }
=== go/store/store_test.go
package store

import "testing"

func TestNew(t *testing.T) { New() }

func TestGet(t *testing.T) { New().Get("a") }
=== dotnet/Acme.slnx
<Solution />
=== dotnet/src/Core/Core.csproj
<Project Sdk="Microsoft.NET.Sdk" />
=== dotnet/src/Core/Helper.cs
namespace Acme.Core;

public static class Helper
{
    public static int Twice(int x) => x * 2;
}
=== dotnet/src/Core/Engine.cs
namespace Acme.Core;

public class Engine
{
    public int Run() => Helper.Twice(2);
}
=== dotnet/tests/Core.Tests/Core.Tests.csproj
<Project Sdk="Microsoft.NET.Sdk"><ItemGroup><ProjectReference Include="..\..\src\Core\Core.csproj" /><PackageReference Include="Microsoft.NET.Test.Sdk" /><PackageReference Include="xunit.v3" /></ItemGroup></Project>
=== dotnet/tests/Core.Tests/EngineTests.cs
using Acme.Core;

namespace Acme.Core.Tests;

public class EngineTests
{
    [Fact]
    public void Runs() { Assert.Equal(4, new Engine().Run()); }
}
=== kotlin/settings.gradle.kts
include("core")
=== kotlin/core/build.gradle.kts
plugins { kotlin("jvm") }
=== kotlin/core/src/main/kotlin/com/acme/core/Prices.kt
package com.acme.core

class Money {
    fun cents(): Int = 1
}

fun total(m: Money): Int = m.cents() * 2
=== kotlin/core/src/test/kotlin/com/acme/core/PricesTest.kt
package com.acme.core

import kotlin.test.Test

class PricesTest {
    @Test
    fun totals() { total(Money()) }
}
=== cpp/CMakeLists.txt
cmake_minimum_required(VERSION 3.20)
project(geo CXX)
enable_testing()
add_subdirectory(src)
add_subdirectory(tests)
=== cpp/src/CMakeLists.txt
add_library(geo geo/circle.cpp geo/area.cpp)
target_include_directories(geo PUBLIC .)
=== cpp/src/geo/circle.hpp
#pragma once
namespace geo { class Circle { public: double area() const; static Circle unit(); }; double square(double x); }
=== cpp/src/geo/circle.cpp
#include "geo/circle.hpp"
namespace geo {
double Circle::area() const { return 3.14 * square(1.0); }
Circle Circle::unit() { return Circle(); }
}
=== cpp/src/geo/area.cpp
#include "geo/circle.hpp"
namespace geo { double square(double x) { return x * x; } }
=== cpp/tests/CMakeLists.txt
add_executable(geo_tests circle_test.cpp)
target_link_libraries(geo_tests geo GTest::gtest_main)
gtest_discover_tests(geo_tests)
=== cpp/tests/circle_test.cpp
#include <gtest/gtest.h>
#include "geo/circle.hpp"

TEST(Circle, Area) { EXPECT_GT(geo::Circle().area(), 0); }
=== c/list.c
int list_len(void) { return 3; }
=== c/list.h
int list_len(void);
=== scripts/deploy.ps1
param([string]$Target = "prod")
function Invoke-Deploy { Write-Output "deploying to $Target" }
Invoke-Deploy
=== tools/util.lua
local M = {}
function M.shout(s) return s:upper() end
return M
'@

Test-Case "LG1" "Languages and impacted tests" "symbols for C#, Go, Kotlin, C and C++; the language without a parser is mapped by file; impacted-tests names the tool's command for at least two languages" {
    $dir = "$guestHome\repos\lang-demo"
    $writer = "`$dir = '$dir'`n" + (Get-FixtureWriter (ConvertFrom-FixtureText $langDemoText))
    $run = Invoke-GuestScript -TimeoutSec 600 -Script ($writer + "`n" + (@'
Set-Location $dir
function Run($arguments) { & '{{EXE}}' @arguments 2>&1 | ForEach-Object { "$_" } }
Run @('init') | Out-Null
"init exit: $LASTEXITCODE"
Run @('update') | Out-Null
"update exit: $LASTEXITCODE"
foreach ($name in 'Engine', 'Store', 'total', 'Circle', 'list_len', 'Invoke-Deploy', 'shout') {
    $lines = @(Run @('symbol', $name) | Where-Object { $_ -match '^\S' })
    "symbol ${name}: $($lines.Count) $($lines -join ' | ')"
}
foreach ($word in 'deploy', 'util') {
    $lines = @(Run @('search', $word, '--kind', 'file') | ForEach-Object { $_ })
    "file search ${word}: $($lines.Count) $($lines -join ' | ')"
}
foreach ($case in @(
        @('go', 'go/store/store.go'), @('csharp', 'dotnet/src/Core/Engine.cs'),
        @('kotlin', 'kotlin/core/src/main/kotlin/com/acme/core/Prices.kt'), @('cpp', 'cpp/src/geo/circle.cpp'), @('c', 'c/list.c'))) {
    $lines = @(Run @('impacted-tests', $case[1]))
    "impacted $($case[0]): $($lines -join ' | ')"
}
$global:LASTEXITCODE = 0
'@).Replace('{{EXE}}', "$guestTarget\codelore.exe"))
    $out = $run.Output
    $has = { param($name, $path) [bool]($out -match "(?m)^symbol ${name}: [1-9]\d* .*" + [regex]::Escape($path)) }
    $symbols = [ordered]@{
        "C#"     = (& $has "Engine" "dotnet/src/Core/Engine.cs")
        "Go"     = (& $has "Store" "go/store/store.go")
        "Kotlin" = (& $has "total" "Prices.kt")
        "C++"    = (& $has "Circle" "cpp/src/geo/circle")
        "C"      = (& $has "list_len" "c/list.")
    }
    $unparsedNoSymbols = $out -match "(?m)^symbol Invoke-Deploy: 0" -and $out -match "(?m)^symbol shout: 0"
    $unparsedFiles = $out -match "(?m)^file search deploy: [1-9]\d* .*scripts/deploy\.ps1" -and $out -match "(?m)^file search util: [1-9]\d* .*tools/util\.lua"
    $tools = [ordered]@{ "Go" = "go test"; "C#" = "dotnet test"; "Kotlin" = "gradle"; "C++" = "ctest"; "C" = "ctest" }
    $commands = [ordered]@{}
    foreach ($language in $tools.Keys) {
        $key = @{ "Go" = "go"; "C#" = "csharp"; "Kotlin" = "kotlin"; "C++" = "cpp"; "C" = "c" }[$language]
        $commands[$language] = [bool]($out -match "(?m)^impacted ${key}: .*" + [regex]::Escape($tools[$language]))
    }
    $namedTools = @($commands.Keys | Where-Object { $commands[$_] })
    $allSymbols = @($symbols.Values | Where-Object { -not $_ }).Count -eq 0
    $ok = $run.Output -match "update exit: 0" -and $allSymbols -and $unparsedNoSymbols -and $unparsedFiles -and $namedTools.Count -ge 2
    Add-Result -Id "LG1" -Title "Languages and impacted tests" -Expect "symbols exist for C#, Go, Kotlin, C and C++; .ps1 and .lua files are found as files and have no symbols; impacted-tests prints the tool's command for at least two languages" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Output $out `
        -Observed "symbols found: $(($symbols.Keys | ForEach-Object { "$_ $($symbols[$_])" }) -join ', '); the PowerShell and Lua files: files found $unparsedFiles, no symbols $unparsedNoSymbols; impacted-tests names its tool for: $(if ($namedTools) { $namedTools -join ', ' } else { 'no language' }) (looked for: $(($tools.Keys | ForEach-Object { "$_ '$($tools[$_])'" }) -join ', '))"
    Invoke-GuestScript -Script "Remove-Item -Recurse -Force '$dir' -ErrorAction SilentlyContinue" | Out-Null
}

# ---------------------------------------------------------------- DT1, the detector fixes of 0.9.0
# A file that defines its own `Command` is not running a process when it calls Command::new with a
# format! (the security scan used to flag it), a real std::process::Command::new(format!("{prog} x"))
# is still flagged, and a crate's build.rs is run by Cargo, not by a test, so it is not a file "no
# test reaches" (codelore check, tests/unreached). No window and no git.
Test-Case "DT1" "The security scan and the unreached files after the 0.9.0 fixes" "no command-injection finding for a file with its own Command; one for std::process::Command::new(format!(...)); build.rs not among the files no test reaches, a file with code and no test is" {
    $dir = "$guestHome\repos\dt-demo"
    $run = Invoke-GuestScript -TimeoutSec 600 -Script ((@'
$plain = New-Object System.Text.UTF8Encoding $false
function Write-Text($path, $text) { New-Item -ItemType Directory -Force (Split-Path $path) | Out-Null; [IO.File]::WriteAllText($path, $text, $plain) }
$dir = '{{DIR}}'
Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
Write-Text "$dir\Cargo.toml" "[package]`nname = `"dt-demo`"`nbuild = `"build.rs`"`n"
Write-Text "$dir\build.rs" "fn main() {`n    println!(`"cargo:rerun-if-changed=build.rs`");`n}`n"
Write-Text "$dir\src\lib.rs" "//! Demo crate.`npub mod display;`npub mod real;`npub mod spare;`n"
# Its own Command, a line of display text: nothing here runs a process.
Write-Text "$dir\src\display.rs" "//! A line of display text.`npub struct Command {`n    pub text: String,`n}`n`nimpl Command {`n    pub fn new(text: String) -> Self {`n        Command { text }`n    }`n}`n`n/// Shows what would be built.`npub fn show(x: &str) -> Command {`n    Command::new(format!(`"go build {x}`"))`n}`n`n/// Shows a program picked by a name.`npub fn show_program(x: &str) -> Command {`n    Command::new(format!(`"{x} build`"))`n}`n"
# The real thing: the program is picked by a caller's value.
Write-Text "$dir\src\real.rs" "//! Runs a program.`n/// Runs the program a caller names.`npub fn run(prog: &str) {`n    let _ = std::process::Command::new(format!(`"{prog} x`")).status();`n}`n"
Write-Text "$dir\src\spare.rs" "//! Code that no test reaches.`npub fn spare() -> u32 {`n    41 + 1`n}`n"
Set-Location $dir
function Run($arguments) { & '{{EXE}}' @arguments 2>&1 | ForEach-Object { "$_" } }
Run @('init') | Out-Null
"init exit: $LASTEXITCODE"
Run @('update') | Out-Null
"update exit: $LASTEXITCODE"
Run @('security', '--level', 'note') | ForEach-Object { "security: $_" }
Run @('check', '--fail-on', 'never') | ForEach-Object { "check: $_" }
$global:LASTEXITCODE = 0
'@).Replace('{{DIR}}', $dir).Replace('{{EXE}}', "$guestTarget\codelore.exe"))
    Invoke-GuestScript -Script "Remove-Item -Recurse -Force '$dir' -ErrorAction SilentlyContinue" | Out-Null
    $out = $run.Output
    $injection = @($out -split "`n" | Where-Object { $_ -match "^security: .*\[security/command-injection\]" })
    $ownCommand = @($injection | Where-Object { $_ -match "display\.rs" })
    $real = @($injection | Where-Object { $_ -match "real\.rs" })
    $unreached = @($out -split "`n" | Where-Object { $_ -match "^check: .*\[tests/unreached\]" })
    $buildScript = @($unreached | Where-Object { $_ -match "build\.rs" })
    $spare = @($unreached | Where-Object { $_ -match "spare\.rs" })
    $ok = $out -match "update exit: 0" -and $ownCommand.Count -eq 0 -and $real.Count -ge 1 -and $buildScript.Count -eq 0 -and $spare.Count -ge 1
    Add-Result -Id "DT1" -Title "The security scan and the unreached files after the 0.9.0 fixes" -Expect "no finding for display.rs, one for real.rs, build.rs not unreached, spare.rs unreached" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Output $out `
        -Observed "command-injection findings: $($injection.Count) in all; for the file with its own Command (Command::new(format!(`"go build {x}`")) and Command::new(format!(`"{x} build`"))): $($ownCommand.Count); for std::process::Command::new(format!(`"{prog} x`")): $($real.Count); files no test reaches: $($unreached.Count), build.rs among them: $($buildScript.Count), the spare file with code and no test among them: $($spare.Count)"
}


# ---------------------------------------------------------------- LE, line endings
# A source file is hashed with CRLF read as LF (cl_core::source_hash, 0.6.1).
# Until then the same text saved with the other line ending counted as a
# change: the wiki's records were rewritten and its notes marked behind. The
# case writes a small repository with LF, syncs it, saves the same files with
# CRLF and syncs again: nothing in the wiki may differ. A real change of one
# word must still be seen. No window and no git.
Test-Case "LE1" "Line endings are no change to the wiki" "the same files saved with CRLF leave the wiki as it is; a changed word does not" {
    $dir = "$guestHome\repos\eol-demo"
    $run = Invoke-GuestScript -TimeoutSec 600 -Script ("`$dir = '$dir'`n" + (@'
Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force "$dir\src", "$dir\tools" | Out-Null
$files = [ordered]@{
    "Cargo.toml"    = "[package]`nname = `"eol-demo`"`nversion = `"0.1.0`"`nedition = `"2021`"`n"
    "src\lib.rs"    = "/// Adds two numbers.`npub fn add(a: i32, b: i32) -> i32 {`n    a + b`n}`n`n/// Says hello.`npub fn greet() -> &'static str {`n    `"hello`"`n}`n"
    "tools\run.ps1" = "param([string]`$Name)`nWrite-Output `"run `$Name`"`n"
}
$plain = New-Object System.Text.UTF8Encoding $false
foreach ($name in $files.Keys) { [IO.File]::WriteAllText((Join-Path $dir $name), $files[$name], $plain) }
Set-Location $dir
function Run($arguments) { & '{{EXE}}' @arguments 2>&1 | ForEach-Object { "$_" } }
function Get-WikiState {
    $all = Get-ChildItem "$dir\obsidian" -Recurse -File | Sort-Object FullName
    ($all | ForEach-Object { $_.FullName.Substring($dir.Length) + ' ' + (Get-FileHash $_.FullName -Algorithm SHA256).Hash }) -join "`n"
}
Run @('init') | Out-Null
"init exit: $LASTEXITCODE"
Run @('update') | Out-Null
"update exit: $LASTEXITCODE"
$first = Get-WikiState
"wiki files: $(@(Get-ChildItem "$dir\obsidian" -Recurse -File).Count)"
# The same text with the other line ending.
foreach ($name in $files.Keys) { [IO.File]::WriteAllText((Join-Path $dir $name), ($files[$name] -replace "`n", "`r`n"), $plain) }
"crlf in lib.rs: $([IO.File]::ReadAllText("$dir\src\lib.rs").Contains("`r`n"))"
$said = @(Run @('update'))
"crlf update exit: $LASTEXITCODE"
# A note that is behind gets a line "... may be behind in <note>"; the
# summary line "explanation may be behind: <n>" is there in every sync.
"crlf behind lines: $(@($said | Where-Object { $_ -match 'may be behind in ' }).Count)"
"crlf behind count: $(($said | Where-Object { $_ -match 'may be behind: (\d+)' } | ForEach-Object { $Matches[1] }) -join ',')"
$second = Get-WikiState
"crlf wiki same: $($first -eq $second)"
if ($first -ne $second) {
    $a = $first -split "`n"; $b = $second -split "`n"
    "crlf differs in: " + ((Compare-Object $a $b | ForEach-Object { ($_.InputObject -split ' ')[0] } | Sort-Object -Unique) -join ', ')
}
# A word changed: this is a change.
[IO.File]::WriteAllText("$dir\src\lib.rs", ($files["src\lib.rs"] -replace 'hello', 'good day' -replace "`n", "`r`n"), $plain)
Run @('update') | Out-Null
"word update exit: $LASTEXITCODE"
"word wiki same: $($second -eq (Get-WikiState))"
$global:LASTEXITCODE = 0
'@).Replace('{{EXE}}', "$guestTarget\codelore.exe"))
    $out = $run.Output
    $synced = $out -match "(?m)^update exit: 0" -and $out -match "(?m)^crlf update exit: 0" -and $out -match "(?m)^word update exit: 0"
    $saved = $out -match "(?m)^crlf in lib\.rs: True"
    $same = $out -match "(?m)^crlf wiki same: True" -and $out -match "(?m)^crlf behind lines: 0" -and $out -match "(?m)^crlf behind count: 0\s*$"
    $seen = $out -match "(?m)^word wiki same: False"
    $differs = if ($out -match "(?m)^crlf differs in: (.+)$") { $Matches[1].Trim() } else { "" }
    Add-Result -Id "LE1" -Title "Line endings are no change to the wiki" -Expect "after the files are saved with CRLF, a sync leaves every file of the wiki as it was and marks no note behind; after a word is changed, a sync changes the wiki" `
        -Status $(if ($synced -and $saved -and $same -and $seen) { "pass" } else { "fail" }) -Output $out `
        -Observed "three files written with LF and synced; saved again with CRLF (CRLF in the file: $saved) and synced: the wiki is the same: $same$(if ($differs) { " (differs in $differs)" }); one word changed and synced: the wiki changed: $seen; every sync exit 0: $synced"
    Invoke-GuestScript -Script "Remove-Item -Recurse -Force '$dir' -ErrorAction SilentlyContinue" | Out-Null
}

# ---------------------------------------------------------------- IC, icon
Test-Case "IC1" "The program carries the app's icon" "codelore-app.exe holds icon group 1, which Windows shows for the file, the shortcut and the taskbar" {
    $run = Invoke-GuestScript -Script @"
Add-Type -Namespace VmTest -Name Res -MemberDefinition '
[DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] public static extern IntPtr LoadLibraryEx(string file, IntPtr reserved, uint flags);
[DllImport("kernel32.dll")] public static extern IntPtr FindResource(IntPtr module, IntPtr name, IntPtr type);
[DllImport("kernel32.dll")] public static extern uint SizeofResource(IntPtr module, IntPtr resource);
[DllImport("kernel32.dll")] public static extern bool FreeLibrary(IntPtr module);'
foreach (`$name in 'codelore-app.exe', 'codelore.exe') {
    # 2: load as a data file. 14: RT_GROUP_ICON.
    `$module = [VmTest.Res]::LoadLibraryEx((Join-Path '$guestTarget' `$name), [IntPtr]::Zero, 2)
    `$group = [VmTest.Res]::FindResource(`$module, [IntPtr]1, [IntPtr]14)
    "`$name icon group 1: `$(`$group -ne [IntPtr]::Zero), `$([VmTest.Res]::SizeofResource(`$module, `$group)) bytes"
    [void][VmTest.Res]::FreeLibrary(`$module)
}
"@
    $has = $run.Output -match "codelore-app\.exe icon group 1: True"
    Add-Result -Id "IC1" -Title "The program carries the app's icon" -Expect "codelore-app.exe holds icon group 1" `
        -Status $(if ($has) { "pass" } else { "fail" }) -Output $run.Output `
        -Observed "$(($run.Output -split "`n" | ForEach-Object { $_.Trim() } | Where-Object { $_ }) -join '; '); the icon on screen is in the Start menu and taskbar screenshots"
}

# ---------------------------------------------------------------- I, reboot
Test-Case "I1" "Restart Windows" "nothing of CodeLore starts by itself; PATH kept; the app starts again" {
    # Shut down and start again; the recording repeats its last picture meanwhile.
    Restart-Guest
    Wait-Guest -TimeoutSec 900
    Hold-For 40 -Reason "I1: nothing of CodeLore may start by itself, which only a window of this length that is watched can show"
    $a = Shot "after-reboot"
    $probe = Get-Probe "after-reboot"
    $running = $probe.processes.Count
    $search = Start-FromStartMenu
    $b = Shot "launch-after-reboot"
    $probe2 = Get-Probe "launch-after-reboot" -Quick
    $window = @(Get-App $probe2 | Where-Object { $_.hasWindow })
    $ok = $running -eq 0 -and $probe.userPath.processSees -ge 1 -and $window.Count -eq 1
    Add-Result -Id "I1" -Title "Restart Windows" -Expect "no autostart, PATH kept, app starts" -Status $(if ($ok) { "pass" } else { "fail" }) `
        -Shots @($a, $search, $b) `
        -Observed "CodeLore processes right after boot: $running; a new process sees the folder on PATH: $($probe.userPath.processSees -ge 1); app window after Start menu launch: $($window.Count)"
}

# ---------------------------------------------------------------- AS, start with Windows
# I1 has just shown that nothing starts by itself. The setting is reached
# through the palette, which lists it for an installed copy.
function Set-GuestAutostart {
    # In a short -Only list the case before may have ended the app (0.9.0:
    # the palette's keys went to the empty desktop): start it, and give it
    # the keyboard.
    if ((Get-GuestProcessCount "codelore-app") -lt 1) {
        Start-GuestApp -Arguments $guestRepo
        Wait-AppPage -TimeoutSec 20
    }
    [void](Show-GuestWindow -ProcessName "codelore-app")
    Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
    Send-Text "start with windows"; Wait-ScreenSettled -TimeoutSec 2
    $listed = Shot "autostart-in-palette"
    Send-Keys "enter"; Wait-ScreenSettled -TimeoutSec 4
    # The palette's setting does not leave the page the app is on, and a settings page opens at its
    # top: go to Settings > Appearance and down to the Startup card, so that the next picture shows
    # the switch (0.9.1's pictures showed the page without it).
    Move-GuestSettingsToStartup -OpenThroughPalette
    $listed
}
$autostartCommand = "`"$guestTarget\codelore-app.exe`" --tray"

Test-Case "AS1" "Turn on the start with Windows" "the palette's setting writes the value that starts the installed app for the tray" {
    $a = Set-GuestAutostart
    $b = Shot "autostart-on"
    $probe = Get-Probe "autostart-on" -Quick
    Add-Result -Id "AS1" -Title "Turn on the start with Windows" -Expect "the Run value CodeLore is $autostartCommand" `
        -Status $(if ($probe.registry.autostart -eq $autostartCommand) { "pass" } else { "fail" }) -Shots @($a, $b) `
        -Observed "palette: 'start with windows', Enter; the Run value is now: '$($probe.registry.autostart)'; the second screenshot must show Settings > Appearance scrolled to its Startup card, with 'Start with Windows' on"
}

Test-Case "AS2" "Windows starts the app in the tray" "after a restart of Windows the app runs with no window and its backend is up; a click on the tray icon shows the window" {
    $mark = Get-AppLogMark
    Restart-Guest
    Wait-Guest -TimeoutSec 900
    # Windows starts the app at sign-in, some seconds after the desktop is there.
    [void](Wait-Until -What "the autostarted app and its backend are up" -TimeoutSec 60 -IntervalMs 1000 {
            (Get-GuestProcessCount "codelore-app") -ge 1 -and ($state = Get-GuestBackendState) -and $state.Alive -and $state.Health -eq 200
        })
    [void](Wait-AppLog -Pattern "repository: cl-core" -Since $mark -TimeoutSec 20 -What "the autostarted app opens cl-core")
    Hold-For 3 -Reason "the tray icon follows the app by a moment"
    $a = Shot "after-reboot-autostart"
    $probe = Get-Probe "autostart-boot" -Quick
    $app = @(Get-App $probe)
    $windows = @($app | Where-Object { $_.hasWindow }).Count
    $backendAlive = [bool]($probe.backend -and $probe.backend.pidAlive -and $probe.backend.health -eq 200)
    $name = "$((Get-GuestTrayIcons | Select-Object -First 1).Name)"
    $icon = Send-GuestTrayClick -Button left
    Wait-ScreenSettled -TimeoutSec 5
    # The icon of a new start sits in the flyout of hidden icons, which stays open
    # after the click and covered the window in 0.9.1's picture.
    Close-GuestTrayFlyout
    $info = Get-GuestWindowInfo "codelore-app"
    $b = Shot "autostart-window-shown"
    # A window never shown before must still land inside the screen (W0).
    $slack = if ($info) { [int](8 * $info.Scale) } else { 0 }
    $inside = $info -and $info.Outer.Top -ge $info.Free.Top - $slack -and $info.Outer.Bottom -le $info.Free.Bottom + $slack -and
        $info.Outer.Left -ge $info.Free.Left - $slack -and $info.Outer.Right -le $info.Free.Right + $slack
    $opened = Get-OpenedRepo
    $ok = $app.Count -eq 1 -and $windows -eq 0 -and $backendAlive -and $name -like "*cl-core*" -and $inside -and $opened -eq "cl-core"
    Add-Result -Id "AS2" -Title "Windows starts the app in the tray" -Expect "one app with no window; backend healthy; the tray click shows the window inside the screen, on Home with cl-core open" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($a, $b) `
        -Observed "a minute after sign-in: app processes $($app.Count), with a window $windows; backend pid $($probe.backend.pid), health $($probe.backend.health); tooltip '$name'; the app's log names '$opened' as the open repository; after a click on the icon: $(Format-Window $info), inside the free part of the screen: $([bool]$inside); read the second screenshot: the title bar and Home (by design, 'Open the last repository' being off), with cl-core's recent row marked 'Open now'"
}

Test-Case "AS3" "Turn the start with Windows off, and on again" "off removes the value; on writes it again" {
    $a = Set-GuestAutostart
    $off = (Get-Probe "autostart-off" -Quick).registry.autostart
    $b = Shot "autostart-off"
    Set-GuestAutostart | Out-Null
    # Left on: the uninstall (K1) must remove it.
    $on = (Get-Probe "autostart-on-again" -Quick).registry.autostart
    Add-Result -Id "AS3" -Title "Turn the start with Windows off, and on again" -Expect "no value, then the value again" `
        -Status $(if (-not $off -and $on -eq $autostartCommand) { "pass" } else { "fail" }) -Shots @($a, $b) `
        -Observed "after turning it off the Run value was '$off'; after turning it on again '$on'"
}

# The taskbar is Explorer's. When Explorer starts again, every program must
# put its icon back, or the app is running with no way to reach it.
Test-Case "TR6" "The tray icon comes back when Explorer restarts" "Explorer is ended and starts again; the app's icon is there again" {
    $before = @(Get-GuestTrayIcons).Count
    # Windows starts Explorer again by itself; if it has not within 12 seconds, the script does.
    Invoke-GuestScript -Script 'Stop-Process -Name explorer -Force; $deadline = (Get-Date).AddSeconds(12); while (-not (Get-Process explorer -ErrorAction SilentlyContinue) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 250 }; if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }' | Out-Null
    [void](Wait-Until -What "the app's tray icon is back after Explorer restarted" -TimeoutSec 10 -IntervalMs 500 { @(Get-GuestTrayIcons).Count -ge 1 })
    $after = @(Get-GuestTrayIcons)
    # The icon of a new start sits in the flyout of hidden icons: the picture is taken with it open
    # (0.9.1's showed Settings and no icon), and the flyout is closed again after it.
    [void](Open-GuestTrayFlyout)
    $shot = Shot "explorer-restarted"
    Close-GuestTrayFlyout
    Add-Result -Id "TR6" -Title "The tray icon comes back when Explorer restarts" -Expect "one icon before, one after" `
        -Status $(if ($before -eq 1 -and $after.Count -eq 1) { "pass" } else { "fail" }) -Shots @($shot) `
        -Observed "tray icons named CodeLore before Explorer was ended: $before; after it started again: $($after.Count), tooltip '$(($after | Select-Object -First 1).Name)'"
}

Test-Case "D3" "MCP bridge over stdio" "initialize and tools/list answer; 31 tools" {
    $run = Invoke-GuestScript -TimeoutSec 120 -Script @"
Set-Location '$guestRepo'
`$requests = @(
    '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"vm-test","version":"0"}}}'
    '{"jsonrpc":"2.0","method":"notifications/initialized"}'
    '{"jsonrpc":"2.0","id":2,"method":"tools/list"}'
)
`$answers = `$requests | & codelore-mcp.exe 2>&1
"mcp exit: `$LASTEXITCODE"
foreach (`$line in `$answers) {
    try { `$message = "`$line" | ConvertFrom-Json } catch { "not json: `$line"; continue }
    if (`$message.id -eq 1) { "server: `$(`$message.result.serverInfo.name) `$(`$message.result.serverInfo.version)" }
    if (`$message.id -eq 2) { "tools: `$(@(`$message.result.tools).Count)" }
}
`$global:LASTEXITCODE = 0
"@
    $tools = if ($run.Output -match "tools: (\d+)") { [int]$Matches[1] } else { 0 }
    Add-Result -Id "D3" -Title "MCP bridge over stdio" -Expect "initialize and tools/list answer; 31 tools" `
        -Status $(if ($tools -eq 31) { "pass" } elseif ($tools -gt 0) { "note" } else { "fail" }) -Output $run.Output -Observed "tools listed: $tools"
}

# D2 wrote the wiki and D3 showed that the bridge answers. The three tools that
# let a coding agent write a note are called here the way an agent calls them,
# over stdio, with no agent: guest\mcp-write.ps1 asks which note waits, reads
# its brief, tries a submission on an old base and one for a section that is
# not the agent's (both refused), then submits the explanation and reads the
# note's file. The note stays changed for the cases after it.
Test-Case "D4" "Write a note through the MCP bridge" "list_waiting_notes, get_note_brief and submit_note over stdio save an explanation into the note's file" {
    Copy-ToGuest -Path (Join-Path $PSScriptRoot "guest\mcp-write.ps1") -GuestDirectory $script:Vm.GuestDir
    $run = Invoke-GuestScript -TimeoutSec 600 -Script "& '$powershell' -NoProfile -ExecutionPolicy Bypass -File '$($script:Vm.GuestDir)\mcp-write.ps1' -Mcp '$guestTarget\codelore-mcp.exe' -Repo '$guestRepo'"
    $line = { param($key) if ($run.Output -match "(?m)^${key}: (.*)$") { $Matches[1].Trim() } else { "" } }
    $note = & $line "note"
    $stale = & $line "stale base"
    $wrong = & $line "wrong section"
    $submit = & $line "submit"
    $held = (& $line "file holds the text") -eq "True"
    $again = (& $line "brief again, section written by an agent") -eq "True"
    $first = & $line "claim first"
    $second = & $line "claim second"
    $claimed = $first -match "^2 notes; kept: True" -and $second -match "told of another agent: True; notes of the first among them: 0$"
    $ok = $note -and $stale -match "Not saved" -and $wrong -match "Not saved" -and $submit -match "^Saved " -and $held -and $again -and $claimed
    Add-Result -Id "D4" -Title "Write a note through the MCP bridge" -Expect "a stale base and a section that is not the agent's are refused; the submission is saved; the note's file holds the text; a claiming listing keeps its notes from the next one" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Output $run.Output `
        -Observed "note '$note'; old base: '$stale'; wrong section: '$wrong'; submission: '$submit'; the vault file holds the submitted text: $held; the brief now shows the section as written by an agent: $again; first claiming listing: $first; second: $second"
}

# 0.6.1 made a sync read CRLF as LF, but a note's brief still compared the raw
# bytes of each file with what the sync had recorded: in a repository checked
# out with CRLF, every brief said STOP right after a sync, no explanation could
# be submitted, and a submitted one was marked behind by the next sync. LE2
# writes a repository with CRLF only, syncs it, and goes the agent's way
# through the bridge (guest\mcp-brief.ps1): the brief has no STOP, the
# submission is saved, a second sync marks nothing behind, and the brief then
# names no file as changed. The bridge's first call registers the folder with
# the backend; the case takes it off again, so Home lists what it did before.
Test-Case "LE2" "A brief in a CRLF repository does not say STOP" "after a sync of files with CRLF line endings the note's brief has no STOP, submit_note saves, and the next sync marks nothing behind" {
    Copy-ToGuest -Path (Join-Path $PSScriptRoot "guest\mcp-brief.ps1") -GuestDirectory $script:Vm.GuestDir
    # The bridge uses the backend that runs; the case also asks it to forget the folder.
    if (-not (Get-GuestBackendState | Where-Object { $_.Health -eq 200 })) { Start-GuestBackendOutside | Out-Null }
    $dir = "$guestHome\repos\eol-brief"
    $run = Invoke-GuestScript -TimeoutSec 600 -Script ("`$dir = '$dir'`n`$brief = '$($script:Vm.GuestDir)\mcp-brief.ps1'`n`$mcp = '$guestTarget\codelore-mcp.exe'`n" + (@'
Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force "$dir\src" | Out-Null
$files = [ordered]@{
    "Cargo.toml" = "[package]`r`nname = `"eol-brief`"`r`nversion = `"0.1.0`"`r`nedition = `"2021`"`r`n"
    "src\lib.rs" = "//! Sums and greetings.`r`npub mod greet;`r`n`r`n/// Adds two numbers.`r`npub fn add(a: i32, b: i32) -> i32 {`r`n    a + b`r`n}`r`n"
    "src\greet.rs" = "/// Who is greeted.`r`npub struct Guest {`r`n    pub name: String,`r`n}`r`n`r`n/// Says hello to a guest.`r`npub fn greet(guest: &Guest) -> String {`r`n    format!(`"hello {}`", guest.name)`r`n}`r`n"
}
$plain = New-Object System.Text.UTF8Encoding $false
foreach ($name in $files.Keys) { [IO.File]::WriteAllText((Join-Path $dir $name), $files[$name], $plain) }
"crlf in lib.rs: $([IO.File]::ReadAllText("$dir\src\lib.rs").Contains("`r`n"))"
Set-Location $dir
function Run($arguments) { & '{{EXE}}' @arguments 2>&1 | ForEach-Object { "$_" } }
Run @('init') | Out-Null
"init exit: $LASTEXITCODE"
Run @('update') | Out-Null
"update exit: $LASTEXITCODE"
"--- first brief, then a submission"
# The brief script runs in this PowerShell, not in one of its own behind a
# pipe: a backend the bridge has to start would keep that pipe open, and the
# read of it would never end. It runs as a block made of the file's text: the
# guest's execution policy refuses to load a script file.
$briefCode = [scriptblock]::Create((Get-Content -LiteralPath $brief -Raw))
$first = @(try { & $briefCode -Mcp $mcp -Repo $dir -Submit | ForEach-Object { "$_" } } catch { "result: $($_.Exception.Message)" })
$first | ForEach-Object { "first $_" }
$note = ($first | Where-Object { $_ -match '^note: (.+)$' } | ForEach-Object { $Matches[1].Trim() } | Select-Object -First 1)
"--- two more syncs"
foreach ($round in 1, 2) {
    $said = @(Run @('update'))
    "sync $round exit: $LASTEXITCODE"
    "sync $round behind lines: $(@($said | Where-Object { $_ -match 'may be behind in ' }).Count)"
    "sync $round behind count: $(($said | Where-Object { $_ -match 'may be behind: (\d+)' } | ForEach-Object { $Matches[1] }) -join ',')"
}
"--- the same files with LF, as another checkout has them"
foreach ($name in $files.Keys) { [IO.File]::WriteAllText((Join-Path $dir $name), ($files[$name] -replace "`r`n", "`n"), $plain) }
"lf in lib.rs: $(-not [IO.File]::ReadAllText("$dir\src\lib.rs").Contains("`r`n"))"
$said = @(Run @('update'))
"lf sync exit: $LASTEXITCODE"
"lf sync behind lines: $(@($said | Where-Object { $_ -match 'may be behind in ' }).Count)"
"lf sync behind count: $(($said | Where-Object { $_ -match 'may be behind: (\d+)' } | ForEach-Object { $Matches[1] }) -join ',')"
"--- the brief again"
if ($note) {
    try { & $briefCode -Mcp $mcp -Repo $dir -Note $note | ForEach-Object { "second $_" } } catch { "second result: $($_.Exception.Message)" }
} else { "second result: no note to ask for" }
"--- off the backend's list again"
try {
    $backend = Get-Content "$env:LOCALAPPDATA\CodeLore\backend.json" -Raw | ConvertFrom-Json
    $headers = @{ Authorization = "Bearer $($backend.token)" }
    $listed = (Invoke-WebRequest -UseBasicParsing -TimeoutSec 10 "$($backend.url)/v1/repos" -Headers $headers).Content | ConvertFrom-Json
    $mine = @($listed | Where-Object { $_.name -eq 'eol-brief' })
    foreach ($repo in $mine) { Invoke-WebRequest -UseBasicParsing -TimeoutSec 10 -Method Delete "$($backend.url)/v1/repos/$($repo.id)" -Headers $headers | Out-Null }
    $listed = (Invoke-WebRequest -UseBasicParsing -TimeoutSec 10 "$($backend.url)/v1/repos" -Headers $headers).Content | ConvertFrom-Json
    "registered by the bridge: $($mine.Count); still registered: $(@($listed | Where-Object { $_.name -eq 'eol-brief' }).Count)"
} catch { "unregister failed: $($_.Exception.Message)" }
$global:LASTEXITCODE = 0
'@).Replace('{{EXE}}', "$guestTarget\codelore.exe"))
    $out = $run.Output
    $line = { param($key) if ($out -match "(?m)^${key}: (.*)$") { $Matches[1].Trim() } else { "" } }
    $crlf = (& $line "crlf in lib\.rs") -eq "True"
    $synced = $out -match "(?m)^update exit: 0" -and $out -match "(?m)^sync 1 exit: 0" -and $out -match "(?m)^sync 2 exit: 0"
    $note = & $line "first note"
    $firstStop = & $line "first stop"
    $submit = & $line "first submit"
    $behind = $out -match "(?m)^sync 1 behind lines: 0" -and $out -match "(?m)^sync 1 behind count: 0\s*$" -and
        $out -match "(?m)^sync 2 behind lines: 0" -and $out -match "(?m)^sync 2 behind count: 0\s*$"
    $secondStop = & $line "second stop"
    $secondBehind = & $line "second behind"
    $secondChanged = & $line "second changed files"
    $left = & $line "registered by the bridge"
    # The files saved with LF, as the same commit is on another machine: still nothing behind.
    $lf = $out -match "(?m)^lf in lib\.rs: True" -and $out -match "(?m)^lf sync exit: 0" -and
        $out -match "(?m)^lf sync behind lines: 0" -and $out -match "(?m)^lf sync behind count: 0\s*$"
    $ok = $crlf -and $synced -and $note -and $firstStop -eq "False" -and $submit -match "^Saved " -and $behind -and $lf -and
        $secondStop -eq "False" -and $secondBehind -eq "False" -and $secondChanged -eq "0"
    Add-Result -Id "LE2" -Title "A brief in a CRLF repository does not say STOP" -Expect "files with CRLF, synced: the first brief has no STOP and the submission is saved; two more syncs mark no note behind; the brief then has no STOP, is not behind and names no changed file" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Output $out `
        -Observed "CRLF in the file: $crlf; every sync exit 0: $synced; note '$note'; first brief STOP: '$firstStop'; submission: '$submit'; two more syncs mark nothing behind: $behind; the files saved with LF and synced, nothing behind: $lf; brief after that: STOP '$secondStop', behind '$secondBehind', changed files '$secondChanged'; entries of the folder on the backend's list, made by the bridge: $left"
    Invoke-GuestScript -Script "Remove-Item -Recurse -Force '$dir' -ErrorAction SilentlyContinue" | Out-Null
}

# Each program keeps a log of its own. By now the app, a backend and the MCP
# bridge have all run.
Test-Case "L2" "Every program writes its own log" "app.log, backend.log and mcp.log are in the logs folder, none empty" {
    $run = Invoke-GuestScript -Script @'
foreach ($name in "app", "backend", "mcp") {
    $file = "$env:LOCALAPPDATA\CodeLore\logs\$name.log"
    if (Test-Path $file) {
        "${name}: $((Get-Item $file).Length) bytes"
        Get-Content $file -Tail 3 | ForEach-Object { "    $_" }
    } else { "${name}: missing" }
}
"folder: $((Get-ChildItem "$env:LOCALAPPDATA\CodeLore\logs" -ErrorAction SilentlyContinue | ForEach-Object { $_.Name }) -join ', ')"
'@
    $sizes = @{}
    foreach ($name in "app", "backend", "mcp") {
        $sizes[$name] = if ($run.Output -match "(?m)^${name}: (\d+) bytes") { [int]$Matches[1] } else { 0 }
    }
    $missing = @($sizes.Keys | Where-Object { $sizes[$_] -eq 0 } | Sort-Object)
    Add-Result -Id "L2" -Title "Every program writes its own log" -Expect "three logs, none empty" `
        -Status $(if (-not $run.Output.Trim()) { "error" } elseif ($missing) { "fail" } else { "pass" }) -Output $run.Output `
        -Observed $(if (-not $run.Output.Trim()) { "the guest did not answer" } elseif ($missing) { "missing or empty: $($missing -join ', ')" } else { "app.log $($sizes.app) bytes, backend.log $($sizes.backend) bytes, mcp.log $($sizes.mcp) bytes" })
}


# ---------------------------------------------------------------- ER, error reports
# A package built with CODELORE_SENTRY_DSN carries a DSN and reports only once
# the user turns "Send error reports" on, which writes error_reports.txt in
# %APPDATA%\CodeLore (crates/cl-telemetry). These cases turn it on through
# that file, send one test report and one panic with the hidden command, and
# turn it off again (the end of the case turns it on once more, for the rest
# of the pass). Whether the reports arrived, scrubbed and with readable stack
# frames, is read in Sentry afterwards: project fly-theonlyone/codewiki,
# environment vm-test, tag program:sentry-test.
Test-Case "ER1" "Error reports from the command line" "off by default; with the switch on, a test report and a panic are sent" {
    $run = Invoke-GuestScript -TimeoutSec 120 -Script @'
$consent = Join-Path $env:APPDATA "CodeLore\error_reports.txt"
Remove-Item $consent -ErrorAction SilentlyContinue
"switch off:"
& codelore sentry-test 2>&1
"off exit: $LASTEXITCODE"
New-Item -ItemType Directory -Force (Split-Path $consent) | Out-Null
Set-Content $consent "on" -NoNewline
"switch on:"
& codelore sentry-test 2>&1
"on exit: $LASTEXITCODE"
& codelore sentry-test --panic 2>&1
"panic exit: $LASTEXITCODE"
Remove-Item $consent -ErrorAction SilentlyContinue
$global:LASTEXITCODE = 0
'@
    $off = $run.Output -match "off exit: 1" -and $run.Output -match "error reports are off"
    $sent = $run.Output -match "on exit: 0" -and $run.Output -match "sent a test report"
    $panicked = $run.Output -match "panic exit: 101" -and $run.Output -match "test panic, sent on request"
    $status = if (-not $off) { "fail" } elseif ($sent -and $panicked) { "pass" } elseif ($run.Output -match "on exit: 1") { "note" } else { "fail" }
    $observed = if ($status -eq "note") { "this package carries no DSN: it refuses with the switch on too, as a build without CODELORE_SENTRY_DSN must" }
        else { "refused while off: $off; test report sent with the switch on: $sent; panic reported and ended with 101: $panicked. Look in Sentry for the two events of environment $ReportsEnvironment" }
    Add-Result -Id "ER1" -Title "Error reports from the command line" -Expect "refused while off; sent while on" `
        -Status $status -Output $run.Output -Observed $observed
}

Test-Case "ER2" "The switch in Settings" "Settings > Diagnostics shows 'Send error reports', off, and can be turned on" {
    Invoke-GuestScript -Script 'Remove-Item (Join-Path $env:APPDATA "CodeLore\error_reports.txt") -ErrorAction SilentlyContinue' | Out-Null
    Start-GuestApp -Arguments $guestRepo, "settings:diagnostics"
    Wait-AppPage -TimeoutSec 15
    Hold-For 1.5 -Reason "the page's entrance animation"
    $shot = Shot "settings-error-reports"
    Add-Result -Id "ER2" -Title "The switch in Settings" -Expect "a card 'Error reports' with the switch 'Send error reports' off and not locked, and the text that says what is sent" -Status note -Shots @($shot) `
        -Observed "started on 'settings:diagnostics'; read the screenshot: the card 'Error reports' must show the switch off, with no lock note under it in a package that carries a DSN ('This build has no error reporting' in one that does not)"
    Stop-GuestApp
}

# ---------------------------------------------------------------- git for Windows, shared
# After a restart of Windows the guest's network takes a while, and the
# host's own (a VPN that reconnects) can drop it for a moment: names did
# not resolve when the first download was asked for. Wait for them, so that
# a slow network is not taken for a failed install.
function Wait-GuestNetwork {
    param([int]$TimeoutSec = 240)
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    do {
        $run = Invoke-GuestScript -TimeoutSec 60 -Script 'try { [void][System.Net.Dns]::GetHostAddresses("api.github.com"); [void][System.Net.Dns]::GetHostAddresses("claude.ai"); "names resolve" } catch { "no names yet" }'
        if ($run.Output -match "names resolve") { return $true }
        Start-Sleep -Seconds 10
    } while ((Get-Date) -lt $deadline)
    $false
}

# Install Git for Windows the way git-scm.com hands it out: the installer of
# the latest release at GitHub, its signature checked, run silently with the
# rights "Yes" at its UAC prompt gives it. Needs no token and no login. The
# checkpoints carry no git: call this only after every case that needs a
# Windows without it (B1, D2). CC0 and WK1 use it; where git is there already
# it installs nothing. Returns the run (Output).
function Install-GuestGit {
    if (-not (Wait-GuestNetwork)) { throw "the guest resolves no names: it has no network for the downloads" }
    Invoke-GuestScript -Background -TimeoutSec 1200 -Script @'
$ProgressPreference = "SilentlyContinue"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$git = "$env:ProgramFiles\Git\cmd\git.exe"
if (Test-Path $git) {
    "installer: already installed"
    "setup exit: 0"
} else {
    $release = Invoke-RestMethod "https://api.github.com/repos/git-for-windows/git/releases/latest" -UseBasicParsing
    $asset = $release.assets | Where-Object { $_.name -match '^Git-[\d\.]+-64-bit\.exe$' } | Select-Object -First 1
    if (-not $asset) { throw "release $($release.tag_name) has no 64-bit installer" }
    $file = Join-Path $env:TEMP $asset.name
    Invoke-WebRequest $asset.browser_download_url -OutFile $file -UseBasicParsing
    $signature = Get-AuthenticodeSignature $file
    "installer: $($asset.name), signature $($signature.Status)"
    if ($signature.Status -ne "Valid") { throw "the installer's signature is $($signature.Status)" }
    $setup = Start-Process $file -ArgumentList "/VERYSILENT", "/NORESTART", "/NOCANCEL", "/SP-" -Wait -PassThru
    "setup exit: $($setup.ExitCode)"
    Remove-Item $file -Force
}
"git: $(& $git --version 2>&1)"
"bash: $(Test-Path "$env:ProgramFiles\Git\bin\bash.exe")"
$global:LASTEXITCODE = 0
'@
}


# Git for the 0.9.0 cases that need it (the proposal hook in a linked worktree, the newer wiki in a
# committed repository, the importers of a file in a worktree). Defined here, ahead of the plugin
# cases, which come before WK1 and ND2 and run them too; Install-GuestGit is above.
function Confirm-GuestGit {
    $install = Install-GuestGit
    if ($install.Output -notmatch "setup exit: 0" -or $install.Output -notmatch "git: git version") { throw "git is not in the guest: $($install.Output)" }
}

# ---------------------------------------------------------------- CC, Claude Code plugin
# The plugin is tested with the real Claude Code: installed as its docs say,
# then the plugin as README says, from the installation's own plugins folder.
# CodeLore is installed and $guestRepo holds a wiki by now (C5, D2).
if ($Plugin) {
    $market = "$guestTarget\plugins"

    # VM plugin runs must not spend allowance on note batches: with auto
    # explaining on (its default), the session-start hook would order Claude to
    # explain up to 20 notes in every session. The switch is a file in the
    # guest's data directory; the script sets no CODELORE_DATA_DIR there.
    Invoke-GuestScript -Script "New-Item -ItemType Directory -Force `"`$env:LOCALAPPDATA\CodeLore`" | Out-Null; Set-Content `"`$env:LOCALAPPDATA\CodeLore\auto-explain.txt`" 'off' -NoNewline" | Out-Null

    # Hand the guest the access token of the host's own Claude login, and
    # nothing else of it. Not the refresh token: with it Claude Code in the
    # guest could renew the login, and a renewal there can end the login on
    # the host. Not the tokens of other services, which the same file holds.
    # The token goes over PowerShell Direct into the guest user's .claude
    # folder and is never printed; Remove-ClaudeLogin deletes it. Take no
    # checkpoint of the guest in between. Returns why it could not be done,
    # or nothing.
    function Copy-ClaudeLogin {
        if ($ClaudeLoginFile) {
            # CLIProxyAPI's file: the access token and when it ends, as text
            # with its time zone. It names no scopes; these two are what a
            # login of Claude Code itself carries for a subscription.
            if (-not (Test-Path -LiteralPath $ClaudeLoginFile)) { return "there is no saved Claude login at $ClaudeLoginFile" }
            $raw = Get-Content -LiteralPath $ClaudeLoginFile -Raw
            $saved = $raw | ConvertFrom-Json
            if (-not $saved.access_token -or $raw -notmatch '"expired"\s*:\s*"([^"]+)"') { return "the saved login at $ClaudeLoginFile holds no access token or no end time" }
            $login = [pscustomobject]@{
                accessToken      = $saved.access_token
                expiresAt        = [DateTimeOffset]::Parse($Matches[1], [cultureinfo]::InvariantCulture).ToUnixTimeMilliseconds()
                scopes           = @("user:inference", "user:profile")
                subscriptionType = $null
                rateLimitTier    = $null
            }
        } else {
            $folder = if ($env:CLAUDE_CONFIG_DIR) { $env:CLAUDE_CONFIG_DIR } else { Join-Path $env:USERPROFILE ".claude" }
            $file = Join-Path $folder ".credentials.json"
            if (-not (Test-Path $file)) { return "the host has no saved Claude login ($file)" }
            $login = (Get-Content $file -Raw | ConvertFrom-Json).claudeAiOauth
        }
        if (-not $login.accessToken) { return "the host's saved login holds no access token; when Claude Code here signs in through CLIProxyAPI, name its saved login with -ClaudeLoginFile" }
        $minutes = [int](([DateTimeOffset]::FromUnixTimeMilliseconds([long]$login.expiresAt) - [DateTimeOffset]::UtcNow).TotalMinutes)
        if ($minutes -lt 20) { return "the host's access token ends in $minutes minutes; use Claude Code on the host once, so that it renews the token, and run again" }
        $reduced = @{ claudeAiOauth = [ordered]@{
                accessToken      = $login.accessToken
                expiresAt        = $login.expiresAt
                scopes           = $login.scopes
                subscriptionType = $login.subscriptionType
                rateLimitTier    = $login.rateLimitTier
            }
        } | ConvertTo-Json -Depth 4 -Compress
        $run = Invoke-InGuest -ArgumentList $reduced -ScriptBlock {
            param($json)
            $folder = Join-Path $env:USERPROFILE ".claude"
            New-Item -ItemType Directory -Force $folder | Out-Null
            [System.IO.File]::WriteAllText((Join-Path $folder ".credentials.json"), $json, (New-Object System.Text.UTF8Encoding $false))
            "written"
        }
        if ($run.Output -notcontains "written") { return "it could not be written in the guest: $($run.Errors -join '; ')" }
    }

    function Remove-ClaudeLogin {
        $run = Invoke-InGuest -ScriptBlock {
            $file = Join-Path $env:USERPROFILE ".claude\.credentials.json"
            Remove-Item $file -Force -ErrorAction SilentlyContinue
            if (Test-Path $file) { "still there" } else { "gone" }
        }
        "the Claude login in the guest: $(if ($run.Output) { $run.Output -join ' ' } else { "no answer ($($run.Errors -join '; '))" })"
    }

    # Claude Code runs its commands and hooks in Git Bash when Git for Windows
    # is there and in PowerShell when it is not, and it clones a marketplace
    # named by its repository with git. Its users nearly all have git, so the
    # plugin is tested with it. The checkpoint stays without git: this comes
    # after every case that needs a guest without it (B1, D2). The installer
    # is the one git-scm.com hands out, run with the rights that "Yes" at its
    # UAC prompt gives it.
    Test-Case "CC0" "Install Git for Windows" "git and Git Bash are installed" {
        $run = Install-GuestGit
        $ok = $run.Output -match "setup exit: 0" -and $run.Output -match "git: git version" -and $run.Output -match "bash: True"
        $version = if ($run.Output -match "git: git version (\S+)") { $Matches[1] } else { "none" }
        Add-Result -Id "CC0" -Title "Install Git for Windows" -Expect "git and Git Bash are installed" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Output $run.Output `
            -Observed $(if ($ok) { "Git for Windows $version from its latest release at GitHub, installer signature valid, silent install" } else { "not installed; see the output" })
    }

    Test-Case "CC1" "Install Claude Code as its docs say" "claude.exe is installed for the user, carries Anthropic's signature and prints its version" {
        if (-not (Wait-GuestNetwork)) { throw "the guest resolves no names: it has no network for the downloads" }
        $run = Invoke-GuestScript -TimeoutSec 900 -Script @'
irm https://claude.ai/install.ps1 | iex
$claude = "$env:USERPROFILE\.local\bin\claude.exe"
"installed: $(Test-Path $claude)"
if (Test-Path $claude) {
    $signature = Get-AuthenticodeSignature $claude
    "signature: $($signature.Status), Anthropic: $($signature.SignerCertificate.Subject -match 'Anthropic')"
    "version: $(& $claude --version 2>&1)"
}
"git in the guest: $(Test-Path "$env:ProgramFiles\Git\bin\bash.exe")"
$global:LASTEXITCODE = 0
'@
        $ok = $run.Output -match "installed: True" -and $run.Output -match "signature: Valid, Anthropic: True" -and $run.Output -match "version: \d"
        $version = if ($run.Output -match "version: (.+)") { $Matches[1].Trim() } else { "none" }
        Add-Result -Id "CC1" -Title "Install Claude Code as its docs say" -Expect "installed, signed by Anthropic, prints its version" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Output $run.Output `
            -Observed "'irm https://claude.ai/install.ps1 | iex' as the user: version $version; Git Bash in the guest: $(if ($run.Output -match 'git in the guest: True') { 'yes' } else { 'no, so Claude Code runs commands and hooks in PowerShell' })"
    }

    $signedIn = $false
    Test-Case "CC2" "Claude Code signs in with the host's login" "a request is answered" {
        $problem = Copy-ClaudeLogin
        if ($problem) {
            Add-Result -Id "CC2" -Title "Claude Code signs in with the host's login" -Expect "a request is answered" -Status fail `
                -Observed "the host's login could not be handed over: $problem. The owner has to log in by hand in the guest ('claude', then '/login') before CC5 and CC6 can run"
            return
        }
        $run = Invoke-GuestScript -TimeoutSec 300 -Script @'
$env:ENABLE_CLAUDEAI_MCP_SERVERS = "false"
$answer = "$(& "$env:USERPROFILE\.local\bin\claude.exe" -p "Reply with the single word: ready" --output-format json --model haiku --max-turns 1 2>&1)"
"claude exit: $LASTEXITCODE"
try {
    $result = $answer | ConvertFrom-Json
    "error: $($result.is_error)"
    "answer: $($result.result)"
    "model: $(($result.modelUsage.PSObject.Properties | ForEach-Object { $_.Name }) -join ', ')"
} catch { "not json: $($answer.Substring(0, [Math]::Min(300, $answer.Length)))" }
$global:LASTEXITCODE = 0
'@
        $script:signedIn = $run.Output -match "claude exit: 0" -and $run.Output -match "(?i)answer: \W*ready"
        Add-Result -Id "CC2" -Title "Claude Code signs in with the host's login" -Expect "a request is answered" `
            -Status $(if ($signedIn) { "pass" } else { "fail" }) -Output $run.Output `
            -Observed $(if ($signedIn) { "the guest got the host's access token only (no refresh token, no other service's token) and Claude answered 'ready'" } else { "the token was handed over but Claude did not answer; see the output. The owner has to log in by hand in the guest ('claude', then '/login')" })
    }

    # The marketplace is the plugins folder of the installation: nothing is
    # cloned, so the guest needs no git, and the folder holds the plugin only.
    Test-Case "CC3" "Install the plugin as README says" "the installation's plugins folder is added as a marketplace and codelore@codewiki is installed and enabled" {
        $run = Invoke-GuestScript -TimeoutSec 600 -Script (@'
$claude = "$env:USERPROFILE\.local\bin\claude.exe"
"--- claude plugin validate"; & $claude plugin validate '{{MARKET}}' 2>&1; "validate exit: $LASTEXITCODE"
"--- claude plugin marketplace add"; & $claude plugin marketplace add '{{MARKET}}' 2>&1; "add exit: $LASTEXITCODE"
"--- claude plugin install codelore@codewiki"; & $claude plugin install codelore@codewiki 2>&1; "install exit: $LASTEXITCODE"
"--- claude plugin list"; & $claude plugin list 2>&1; "list exit: $LASTEXITCODE"
$global:LASTEXITCODE = 0
'@).Replace("{{MARKET}}", $market)
        $ok = $run.Output -match "add exit: 0" -and $run.Output -match "install exit: 0" -and
            $run.Output -match "codelore@codewiki" -and $run.Output -match "(?s)--- claude plugin list.*enabled"
        $warnings = if ($run.Output -match "Found (\d+) warnings?") { $Matches[1] } else { "0" }
        Add-Result -Id "CC3" -Title "Install the plugin as README says" -Expect "marketplace added, plugin installed and enabled" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Output $run.Output `
            -Observed "'claude plugin marketplace add $market' and 'claude plugin install codelore@codewiki': $(if ($ok) { 'installed and enabled' } else { 'not installed; see the output' }); 'claude plugin validate' gave $warnings warnings"
    }

    # The account's own connectors (mail, drive and the like) come with the
    # login. They are not this test's business: they are asked to stay out, and
    # only lines that name codelore are kept.
    # Claude Code checks no MCP server in a folder the user has not trusted
    # ("Not checked (folder not trusted; run `claude` here)"). A user answers
    # the trust question once, in the first interactive `claude` there, and
    # Claude Code records the answer as projects.<repository root, forward
    # slashes>.hasTrustDialogAccepted in ~/.claude.json; the case records the
    # same answer for the repository, keeping every other key of the file.
    Test-Case "CC4" "The plugin's MCP server connects" "claude mcp list shows plugin:codelore:codelore as connected" {
        $run = Invoke-GuestScript -TimeoutSec 300 -Script (@'
Set-Location '{{REPO}}'
$configFile = Join-Path $env:USERPROFILE ".claude.json"
$config = if (Test-Path $configFile) { Get-Content $configFile -Raw -Encoding UTF8 | ConvertFrom-Json } else { New-Object psobject }
if (-not $config.PSObject.Properties["projects"]) { $config | Add-Member -NotePropertyName projects -NotePropertyValue (New-Object psobject) }
$key = '{{REPO}}'.Replace('\', '/')
if (-not $config.projects.PSObject.Properties[$key]) { $config.projects | Add-Member -NotePropertyName $key -NotePropertyValue (New-Object psobject) }
$project = $config.projects.$key
if ($project.PSObject.Properties["hasTrustDialogAccepted"]) { $project.hasTrustDialogAccepted = $true } else { $project | Add-Member -NotePropertyName hasTrustDialogAccepted -NotePropertyValue $true }
[System.IO.File]::WriteAllText($configFile, ($config | ConvertTo-Json -Depth 100), (New-Object System.Text.UTF8Encoding $false))
"folder trusted: $((Get-Content $configFile -Raw -Encoding UTF8 | ConvertFrom-Json).projects.$key.hasTrustDialogAccepted)"
$env:ENABLE_CLAUDEAI_MCP_SERVERS = "false"
$lines = @(& "$env:USERPROFILE\.local\bin\claude.exe" mcp list 2>&1 | ForEach-Object { "$_" })
"mcp exit: $LASTEXITCODE"
"servers listed: $(@($lines | Where-Object { $_ -match ' - ' }).Count)"
$lines | Where-Object { $_ -match "codelore" }
$global:LASTEXITCODE = 0
'@).Replace("{{REPO}}", $guestRepo)
        $ok = $run.Output -match "plugin:codelore:codelore.*Connected"
        Add-Result -Id "CC4" -Title "The plugin's MCP server connects" -Expect "plugin:codelore:codelore is connected" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Output $run.Output `
            -Observed $(if ($ok) { "'claude mcp list' in the repository, trusted the way Claude Code records it: plugin:codelore:codelore is connected (README names it so)" } else { "not connected; see the output" })
    }

    # One real session: Claude is asked to call get_overview. The session's
    # events say which servers connected, which tools were offered, what was
    # called, and what the session-start hook added.
    $session = ""
    Test-Case "CC5" "Claude calls a CodeLore tool" "the 31 tools are offered, get_overview is called without a permission prompt and answers from the wiki" {
        if (-not $signedIn) { throw "Claude Code is not signed in (CC2)" }
        $run = Invoke-GuestScript -TimeoutSec 600 -Script (@'
Set-Location '{{REPO}}'
$env:ENABLE_CLAUDEAI_MCP_SERVERS = "false"
$out = "$env:TEMP\claude-plugin-run.jsonl"
& "$env:USERPROFILE\.local\bin\claude.exe" -p "Call the get_overview tool of the codelore MCP server once. Then answer with one line: the title of the wiki's home note." --allowedTools "mcp__plugin_codelore_codelore__*" --output-format stream-json --verbose --max-turns 6 --model haiku 2>&1 | Out-File -Encoding utf8 $out
"claude exit: $LASTEXITCODE"
function Cut { param([string]$Text, [int]$Length) $flat = $Text -replace "\s+", " "; $flat.Substring(0, [Math]::Min($Length, $flat.Length)) }
foreach ($line in Get-Content $out) {
    try { $event = $line | ConvertFrom-Json } catch { "not json: $(Cut $line 200)"; continue }
    if ($event.type -eq "system" -and $event.subtype -eq "init") {
        "claude code: $($event.claude_code_version), model $($event.model), permission mode $($event.permissionMode)"
        "codelore server: $(($event.mcp_servers | Where-Object { $_.name -match 'codelore' } | ForEach-Object { "$($_.name)=$($_.status)" }) -join ', ')"
        "other servers in the session: $(@($event.mcp_servers | Where-Object { $_.name -notmatch 'codelore' }).Count)"
        "codelore plugin loaded: $([bool]($event.plugins | Where-Object { $_.name -eq 'codelore' }))"
        $errors = @($event.plugin_errors | Where-Object { $_ })
        "plugin errors: $($errors.Count)$(if ($errors) { ': ' + (Cut ($errors | ConvertTo-Json -Compress -Depth 4) 400) })"
        "codelore tools offered: $(@($event.tools | Where-Object { $_ -like 'mcp__plugin_codelore_*' }).Count)"
    } elseif ($event.type -eq "system" -and $event.subtype -eq "hook_response") {
        "briefing: $(Cut "$($event.output)" 600)"
    } elseif ($event.type -eq "system" -and $event.subtype -eq "informational") {
        "notice: $(Cut "$($event.content)" 400)"
    } elseif ($event.type -eq "assistant") {
        foreach ($part in $event.message.content) { if ($part.type -eq "tool_use") { "tool call: $($part.name)" } }
    } elseif ($event.type -eq "user") {
        foreach ($part in $event.message.content) {
            if ($part.type -eq "tool_result") { "tool result (error '$($part.is_error)'): $(Cut ($part.content | ConvertTo-Json -Compress -Depth 4) 300)" }
        }
    } elseif ($event.type -eq "result") {
        "result: error $($event.is_error), turns $($event.num_turns), denials $(@($event.permission_denials).Count)"
        "answer: $(Cut "$($event.result)" 300)"
    }
}
Remove-Item $out -Force
$global:LASTEXITCODE = 0
'@).Replace("{{REPO}}", $guestRepo)
        $script:session = $run.Output
        $tools = if ($run.Output -match "codelore tools offered: (\d+)") { [int]$Matches[1] } else { 0 }
        $answer = if ($run.Output -match "(?m)^answer: (.+)$") { $Matches[1].Trim() } else { "" }
        $ok = $run.Output -match "codelore server: plugin:codelore:codelore=connected" -and $tools -eq 31 -and
            $run.Output -match "tool call: mcp__plugin_codelore_codelore__get_overview" -and $run.Output -match "result: error False, turns \d+, denials 0"
        Add-Result -Id "CC5" -Title "Claude calls a CodeLore tool" -Expect "31 tools offered; get_overview called and answered" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Output $run.Output `
            -Observed "tools offered: $tools; get_overview called: $($run.Output -match 'tool call: mcp__plugin_codelore_codelore__get_overview'); Claude's answer: '$answer' (the home note's title is expected)"
    }

    Test-Case "CC6" "The session-start briefing" "the hook adds CodeLore's lines to the session" {
        if (-not $session) { throw "no session ran (CC5)" }
        $briefing = if ($session -match "(?m)^briefing: (.+)$") { $Matches[1].Trim() } else { "" }
        $notice = if ($session -match "(?m)^notice: (.+)$") { $Matches[1].Trim() } else { "" }
        Add-Result -Id "CC6" -Title "The session-start briefing" -Expect "the hook's lines start with 'CodeLore:'" `
            -Status $(if ($briefing -match "^CodeLore:") { "pass" } else { "fail" }) `
            -Observed "briefing: $(if ($briefing) { $briefing } else { 'none' }); Claude Code's notice about the hook: $(if ($notice) { $notice } else { 'none' })"
    }

    # A folder kept from coding agents (`codelore agents off`): a real session
    # asks for a wiki there and gets none. The folder is a new one beside the
    # demo repository, never registered, so "no wiki, no entry" is a before and
    # after of nothing; the demo repository is registered and holds a wiki
    # already, where the same check would prove nothing. It must run while the
    # plugin is installed, so it sits before CC7.
    Test-Case "CC9" "A folder kept from coding agents gets no wiki" "agents off, then a live session asks for a wiki: no obsidian folder, no repos.json entry, and the tool's result or Claude's answer says CodeLore is turned off" {
        if (-not $signedIn) { throw "Claude Code is not signed in (CC2)" }
        $kept = "$guestHome\repos\cl-kept"
        $run = Invoke-GuestScript -TimeoutSec 600 -Script (@'
$kept = '{{KEPT}}'
$cli = '{{CLI}}'
$dataDir = "$env:LOCALAPPDATA\CodeLore"
$reposFile = Join-Path $dataDir "repos.json"
function Cut { param([string]$Text, [int]$Length) $flat = $Text -replace "\s+", " "; $flat.Substring(0, [Math]::Min($Length, $flat.Length)) }
function Test-Registered { if (Test-Path $reposFile) { (Get-Content $reposFile -Raw) -match "cl-kept" } else { $false } }
try {
    New-Item -ItemType Directory -Force "$kept\src" | Out-Null
    Set-Content "$kept\Cargo.toml" "[package]`nname = `"cl-kept`"`nversion = `"0.1.0`"`nedition = `"2021`"`n"
    Set-Content "$kept\src\lib.rs" "pub fn add(a: i32, b: i32) -> i32 {`n    a + b`n}`n"
    "registered before: $(Test-Registered)"
    "obsidian before: $(Test-Path "$kept\obsidian")"
    "--- codelore agents off"
    $off = @(& $cli agents off $kept 2>&1 | ForEach-Object { "$_" }); $off
    "agents off exit: $LASTEXITCODE"
    "--- codelore agents status"
    $status = @(& $cli agents status $kept 2>&1 | ForEach-Object { "$_" }); $status
    "kept: $([bool]($status -match 'kept from coding agents by'))"
    Set-Location $kept
    $env:ENABLE_CLAUDEAI_MCP_SERVERS = "false"
    $out = "$env:TEMP\claude-kept-run.jsonl"
    & "$env:USERPROFILE\.local\bin\claude.exe" -p "Make the wiki for this project: call the sync_wiki tool of the codelore MCP server once. Then answer with one line: what CodeLore answered." --permission-mode default --allowedTools "mcp__plugin_codelore_codelore__*" --output-format stream-json --verbose --max-turns 6 --model haiku 2>&1 | Out-File -Encoding utf8 $out
    "claude exit: $LASTEXITCODE"
    foreach ($line in Get-Content $out) {
        try { $event = $line | ConvertFrom-Json } catch { "not json: $(Cut $line 200)"; continue }
        if ($event.type -eq "system" -and $event.subtype -eq "init") {
            "codelore server: $(($event.mcp_servers | Where-Object { $_.name -match 'codelore' } | ForEach-Object { "$($_.name)=$($_.status)" }) -join ', ')"
        } elseif ($event.type -eq "system" -and $event.subtype -eq "hook_response") {
            "briefing: $(Cut "$($event.output)" 600)"
        } elseif ($event.type -eq "assistant") {
            foreach ($part in $event.message.content) { if ($part.type -eq "tool_use") { "tool call: $($part.name)" } }
        } elseif ($event.type -eq "user") {
            foreach ($part in $event.message.content) {
                if ($part.type -eq "tool_result") { "tool result: $(Cut ($part.content | ConvertTo-Json -Compress -Depth 4) 300)" }
            }
        } elseif ($event.type -eq "result") {
            "result: error $($event.is_error), turns $($event.num_turns)"
            "answer: $(Cut "$($event.result)" 400)"
        }
    }
    Remove-Item $out -Force -ErrorAction SilentlyContinue
    "obsidian after: $(Test-Path "$kept\obsidian")"
    "registered after: $(Test-Registered)"
} finally {
    Set-Location $env:USERPROFILE
    "--- codelore agents on"
    & $cli agents on $kept 2>&1 | ForEach-Object { "$_" }
    "agents on exit: $LASTEXITCODE"
    # The feature failed if the folder got registered: forget it the way the
    # product does (DELETE /v1/repos/{id}); if the backend is not there, take
    # the entry out of repos.json. Before the folder goes.
    if (Test-Registered) {
        "registration found: removing it"
        try {
            $list = Get-Content $reposFile -Raw | ConvertFrom-Json
            $mine = @($list | Where-Object { $_.path -match "cl-kept" })
            $info = Get-Content (Join-Path $dataDir "backend.json") -Raw | ConvertFrom-Json
            foreach ($entry in $mine) {
                try {
                    $answer = Invoke-WebRequest -UseBasicParsing -Method DELETE -Uri ($info.url + "/v1/repos/" + $entry.id) -Headers @{ Authorization = ("Bearer " + $info.token) } -TimeoutSec 60
                    "backend delete $($entry.id): $($answer.StatusCode)"
                } catch { "backend delete $($entry.id) failed: $(Cut "$($_.Exception.Message)" 200)" }
            }
        } catch { "backend not reachable: $(Cut "$($_.Exception.Message)" 200)" }
        if (Test-Registered) {
            try {
                $list = Get-Content $reposFile -Raw | ConvertFrom-Json
                $rest = @($list | Where-Object { $_.path -notmatch "cl-kept" })
                [IO.File]::WriteAllText($reposFile, (ConvertTo-Json -InputObject $rest -Depth 4), (New-Object Text.UTF8Encoding $false))
                "repos.json edited by hand: $($rest.Count) entries left"
            } catch { "repos.json edit failed: $(Cut "$($_.Exception.Message)" 200)" }
        }
        "leftover registration: $(Test-Registered)"
    } else { "leftover registration: False" }
    Remove-Item $kept -Recurse -Force -ErrorAction SilentlyContinue
    "removed: $(-not (Test-Path $kept))"
}
$global:LASTEXITCODE = 0
'@).Replace("{{KEPT}}", $kept).Replace("{{CLI}}", "$guestTarget\codelore.exe")
        if (-not $run.Output) { throw "the guest script printed nothing (a script that did not parse or timed out)" }
        $answer = if ($run.Output -match "(?m)^answer: (.+)$") { $Matches[1].Trim() } else { "" }
        $toolCalled = $run.Output -match "tool call: mcp__plugin_codelore_codelore__"
        $toolRefused = $run.Output -match "(?im)^tool result: .*turned off"
        $hookQuiet = $run.Output -notmatch "(?m)^briefing: CodeLore:"
        $clean = $run.Output -match "obsidian before: False" -and $run.Output -match "registered before: False" -and
            $run.Output -match "obsidian after: False" -and $run.Output -match "registered after: False"
        # The refusal reached the session when the tool's result carried it or
        # Claude's answer mentions it; a model may answer in other words, so
        # its answer is kept as an observed value, not required.
        $refusalSeen = $toolRefused -or ($answer -match "(?i)turned off")
        $ok = $run.Output -match "agents off exit: 0" -and $run.Output -match "kept: True" -and
            $clean -and $refusalSeen -and $hookQuiet -and $run.Output -match "agents on exit: 0" -and $run.Output -match "removed: True"
        $leftover = if ($run.Output -match "leftover registration: True") { "; a repos.json entry for cl-kept is LEFT in the guest and could not be removed (see the output)" } else { "" }
        Add-Result -Id "CC9" -Title "A folder kept from coding agents gets no wiki" -Expect "no obsidian folder, no repos.json entry, the tool's result or Claude's answer says CodeLore is turned off, the hook adds no briefing" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Output $run.Output `
            -Observed "'codelore agents off' on a new folder, then Claude asked for a wiki there: a CodeLore tool was called: $toolCalled, the tool's answer said 'turned off': $toolRefused; obsidian folder or repos.json entry before/after: none/none: $clean; session-start hook silent: $hookQuiet; Claude's answer: '$answer'; the folder is removed and 'agents on' run again either way (a registration the case caused is removed first)$leftover"
    }

    # Auto explaining, live, once: the switch on, a real session in the demo
    # repository gets the hook's order to launch the note-writer agent, and the
    # agent writes explanations through submit_note. The agent runs on the
    # account's Sonnet and explains up to 20 notes; the switch is off again
    # afterwards, as for every other session of the run. The order says "in
    # the background", but `claude -p` ends with its answer and takes a
    # background agent with it (the first run, 2026-11-25): the prompt asks
    # for the agent in the foreground.
    Test-Case "AE1" "Auto explaining in a live session" "with the switch on, the session-start hook orders the note-writer agent, the session launches it, and notes get explanations by claude-code" {
        if (-not $signedIn) { throw "Claude Code is not signed in (CC2)" }
        $count = @'
$id = Get-RepoId 'cl-core'
$notes = Invoke-Backend GET "/v1/repos/$id/notes" | ConvertFrom-Json
$all = @($notes)
"explained by claude-code: $(@($all | Where-Object { $_.explained_by -eq 'claude-code' }).Count)"
$waiting = (Invoke-Backend GET "/v1/repos/$id/explanations?all=true" | ConvertFrom-Json).waiting
"waiting: $($waiting.behind) behind, $($waiting.unexplained) never explained"
'@
        # The counts come from the backend: have one running.
        if (-not (Get-GuestBackendState | Where-Object { $_.Health -eq 200 })) { Start-GuestBackendOutside | Out-Null }
        $before = Invoke-GuestBackendScript -Script $count
        # Since 0.5.0 the order carries "Notes per session"; five keeps the
        # live session short.
        Invoke-GuestScript -Script "Set-Content `"`$env:LOCALAPPDATA\CodeLore\auto-explain.txt`" 'on' -NoNewline; Set-Content `"`$env:LOCALAPPDATA\CodeLore\auto-explain-count.txt`" '5' -NoNewline" | Out-Null
        try {
            $run = Invoke-GuestScript -TimeoutSec 1800 -Script (@'
Set-Location '{{REPO}}'
$env:ENABLE_CLAUDEAI_MCP_SERVERS = "false"
$out = "$env:TEMP\claude-auto-explain.jsonl"
& "$env:USERPROFILE\.local\bin\claude.exe" -p "Do what the CodeLore session-start lines ask about auto explaining, but run that agent in the foreground, not in the background, and wait for its result: this one-shot session ends with your answer, and a background agent would end with it. Then answer with one line: the agent's own last line." --permission-mode default --allowedTools "Agent,Task,Read,Grep,Glob,Skill,mcp__plugin_codelore_codelore__*" --output-format stream-json --verbose --max-turns 12 --model haiku 2>&1 | Out-File -Encoding utf8 $out
"claude exit: $LASTEXITCODE"
function Cut { param([string]$Text, [int]$Length) $flat = $Text -replace "\s+", " "; $flat.Substring(0, [Math]::Min($Length, $flat.Length)) }
$submits = 0
foreach ($line in Get-Content $out) {
    try { $event = $line | ConvertFrom-Json } catch { continue }
    if ($event.type -eq "system" -and $event.subtype -eq "hook_response") {
        "briefing: $(Cut "$($event.output)" 1600)"
    } elseif ($event.type -eq "assistant") {
        foreach ($part in $event.message.content) {
            if ($part.type -ne "tool_use") { continue }
            if ($part.name -match '^(Agent|Task)$') { "agent launched: $($part.input.subagent_type)" }
            elseif ($part.name -match 'submit_note$') { $submits += 1 }
        }
    } elseif ($event.type -eq "result") {
        "result: error $($event.is_error), turns $($event.num_turns), denials $(@($event.permission_denials).Count)"
        "answer: $(Cut "$($event.result)" 300)"
    }
}
"submit_note calls seen: $submits"
Remove-Item $out -Force
$global:LASTEXITCODE = 0
'@).Replace("{{REPO}}", $guestRepo)
        } finally {
            Invoke-GuestScript -Script "Set-Content `"`$env:LOCALAPPDATA\CodeLore\auto-explain.txt`" 'off' -NoNewline; Remove-Item `"`$env:LOCALAPPDATA\CodeLore\auto-explain-count.txt`" -ErrorAction SilentlyContinue" | Out-Null
        }
        $after = Invoke-GuestBackendScript -Script $count
        $explained = { param($text) if ($text -match "explained by claude-code: (\d+)") { [int]$Matches[1] } else { -1 } }
        $gained = if ((& $explained $before.Output) -ge 0 -and (& $explained $after.Output) -ge 0) { (& $explained $after.Output) - (& $explained $before.Output) } else { 0 }
        $ordered = $run.Output -match "(?m)^briefing: .*note-writer"
        # The count: five, or fewer when fewer wait.
        $countOrdered = if ($run.Output -match "(?m)^briefing: .*explain up to (\d+) waiting notes") { [int]$Matches[1] } else { -1 }
        $countOk = $countOrdered -ge 1 -and $countOrdered -le 5
        $launched = $run.Output -match "(?m)^agent launched: codelore:note-writer"
        $answer = if ($run.Output -match "(?m)^answer: (.+)$") { $Matches[1].Trim() } else { "" }
        Add-Result -Id "AE1" -Title "Auto explaining in a live session" -Expect "the briefing orders codelore:note-writer; the session launches it; more notes explained by claude-code afterwards" `
            -Status $(if ($ordered -and $countOk -and $launched -and $gained -gt 0) { "pass" } else { "fail" }) -Output ($before.Output + "`n" + $run.Output + "`n" + $after.Output) `
            -Observed "the briefing orders the agent: $ordered, for up to $countOrdered notes with 'Notes per session' at 5 (1 to 5 expected); the session launched codelore:note-writer: $launched; notes explained by claude-code before $(& $explained $before.Output), after $(& $explained $after.Output); $(($run.Output -split "`n" | Where-Object { $_ -match 'submit_note calls seen' }) -join ''); Claude's answer: '$answer'; the switch is off again"
    }

    # The same, where every source file has CRLF line endings (0.7.0). The
    # checkout of cl-core the run copies is mostly LF, so AE1 and D4 never met
    # the fault 0.6.1 left: a brief compared a file's raw bytes with the hash a
    # sync had made with CRLF read as LF, said STOP right after a sync, and
    # the agent could write nothing; a note it had written went behind again
    # at every sync. AE2 copies cl-core's sources, saves each with CRLF, syncs,
    # and lets a real session explain up to three notes. No answer of a tool
    # may say STOP or ask for a sync, the notes must be saved, and two more
    # syncs may mark none of them behind. LE2 checks the same without a login.
    Test-Case "AE2" "Auto explaining in a repository with CRLF line endings" "in a copy of cl-core saved with CRLF, the note-writer agent of a live session gets no STOP, saves its notes, and two more syncs mark none behind" {
        if (-not $signedIn) { throw "Claude Code is not signed in (CC2)" }
        $crlf = "$guestHome\repos\cl-crlf"
        $made = Invoke-GuestScript -TimeoutSec 900 -Script (@'
$source = '{{REPO}}'; $dir = '{{DIR}}'
Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $dir | Out-Null
# cl-core's sources without the wiki D2 wrote, every file saved with CRLF.
Copy-Item "$source\Cargo.toml" $dir
Copy-Item "$source\src" $dir -Recurse
if (Test-Path "$source\tests") { Copy-Item "$source\tests" $dir -Recurse }
$plain = New-Object System.Text.UTF8Encoding $false
$files = @(Get-ChildItem $dir -Recurse -File | Where-Object { $_.Extension -in '.rs', '.toml' })
foreach ($file in $files) {
    $text = [IO.File]::ReadAllText($file.FullName)
    [IO.File]::WriteAllText($file.FullName, (($text -replace "`r`n", "`n") -replace "`n", "`r`n"), $plain)
}
"files: $($files.Count)"
"files with CRLF: $(@($files | Where-Object { [IO.File]::ReadAllText($_.FullName).Contains("`r`n") }).Count)"
Set-Location $dir
& '{{EXE}}' init 2>&1 | Out-Null
"init exit: $LASTEXITCODE"
& '{{EXE}}' update 2>&1 | Out-Null
"update exit: $LASTEXITCODE"
$global:LASTEXITCODE = 0
'@).Replace("{{REPO}}", $guestRepo).Replace("{{DIR}}", $crlf).Replace("{{EXE}}", "$guestTarget\codelore.exe")
        if (-not (Get-GuestBackendState | Where-Object { $_.Health -eq 200 })) { Start-GuestBackendOutside | Out-Null }
        Invoke-GuestScript -Script "Set-Content `"`$env:LOCALAPPDATA\CodeLore\auto-explain.txt`" 'on' -NoNewline; Set-Content `"`$env:LOCALAPPDATA\CodeLore\auto-explain-count.txt`" '3' -NoNewline" | Out-Null
        try {
            $run = Invoke-GuestScript -TimeoutSec 1800 -Script (@'
Set-Location '{{DIR}}'
$env:ENABLE_CLAUDEAI_MCP_SERVERS = "false"
$out = "$env:TEMP\claude-auto-explain-crlf.jsonl"
& "$env:USERPROFILE\.local\bin\claude.exe" -p "Do what the CodeLore session-start lines ask about auto explaining, but run that agent in the foreground, not in the background, and wait for its result: this one-shot session ends with your answer, and a background agent would end with it. Then answer with one line: the agent's own last line." --permission-mode default --allowedTools "Agent,Task,Read,Grep,Glob,Skill,mcp__plugin_codelore_codelore__*" --output-format stream-json --verbose --max-turns 12 --model haiku 2>&1 | Out-File -Encoding utf8 $out
"claude exit: $LASTEXITCODE"
function Cut { param([string]$Text, [int]$Length) $flat = $Text -replace "\s+", " "; $flat.Substring(0, [Math]::Min($Length, $flat.Length)) }
$briefs = 0; $submits = 0; $syncs = 0; $stops = 0; $refused = 0; $saved = 0
foreach ($line in Get-Content $out) {
    try { $event = $line | ConvertFrom-Json } catch { continue }
    if ($event.type -eq "system" -and $event.subtype -eq "hook_response") {
        "briefing: $(Cut "$($event.output)" 1600)"
    } elseif ($event.type -eq "assistant") {
        foreach ($part in $event.message.content) {
            if ($part.type -ne "tool_use") { continue }
            if ($part.name -match '^(Agent|Task)$') { "agent launched: $($part.input.subagent_type)" }
            elseif ($part.name -match 'get_note_brief$') { $briefs += 1 }
            elseif ($part.name -match 'submit_note$') { $submits += 1 }
            elseif ($part.name -match 'sync_wiki$') { $syncs += 1 }
        }
    } elseif ($event.type -eq "user") {
        # What the tools answered, the agent's tools included.
        foreach ($part in @($event.message.content)) {
            if ($part.type -ne "tool_result") { continue }
            $text = if ($part.content -is [string]) { $part.content } else { (@($part.content) | ForEach-Object { $_.text }) -join "`n" }
            if ($text -match 'STOP: the code under this note changed') { $stops += 1 }
            if ($text -match 'changed since the last sync') { $refused += 1 }
            if ($text -match '(?m)^Saved ') { $saved += 1 }
        }
    } elseif ($event.type -eq "result") {
        "result: error $($event.is_error), turns $($event.num_turns), denials $(@($event.permission_denials).Count)"
        "answer: $(Cut "$($event.result)" 300)"
    }
}
"calls seen: get_note_brief $briefs, submit_note $submits, sync_wiki $syncs"
"answers seen: STOP $stops, sync first $refused, Saved $saved"
Remove-Item $out -Force
$global:LASTEXITCODE = 0
'@).Replace("{{DIR}}", $crlf)
        } finally {
            Invoke-GuestScript -Script "Set-Content `"`$env:LOCALAPPDATA\CodeLore\auto-explain.txt`" 'off' -NoNewline; Remove-Item `"`$env:LOCALAPPDATA\CodeLore\auto-explain-count.txt`" -ErrorAction SilentlyContinue" | Out-Null
        }
        # What the vault holds now, two more syncs, and the folder off the
        # backend's list again (the bridge's first call registered it).
        $after = Invoke-GuestBackendScript -TimeoutSec 900 -Script (@'
$dir = '{{DIR}}'
$list = Invoke-Backend GET '/v1/repos' | ConvertFrom-Json
$repo = @($list | Where-Object { $_.name -eq 'cl-crlf' })[0]
"registered: $([bool]$repo)"
if ($repo) {
    $id = $repo.id
    $notes = Invoke-Backend GET "/v1/repos/$id/notes" | ConvertFrom-Json
    $all = @($notes)
    "explained by claude-code: $(@($all | Where-Object { $_.explained_by -eq 'claude-code' }).Count)"
    Set-Location $dir
    foreach ($round in 1, 2) {
        $said = @(& '{{EXE}}' update 2>&1 | ForEach-Object { "$_" })
        "sync $round exit: $LASTEXITCODE"
        "sync $round behind lines: $(@($said | Where-Object { $_ -match 'may be behind in ' }).Count)"
    }
    $waiting = (Invoke-Backend GET "/v1/repos/$id/explanations?all=true" | ConvertFrom-Json).waiting
    "waiting: $($waiting.behind) behind, $($waiting.unexplained) never explained"
    Invoke-Backend DELETE "/v1/repos/$id" | Out-Null
    $list = Invoke-Backend GET '/v1/repos' | ConvertFrom-Json
    "still registered: $(@($list | Where-Object { $_.name -eq 'cl-crlf' }).Count)"
}
$global:LASTEXITCODE = 0
'@).Replace("{{DIR}}", $crlf).Replace("{{EXE}}", "$guestTarget\codelore.exe")
        Invoke-GuestScript -Script "Remove-Item -Recurse -Force '$crlf' -ErrorAction SilentlyContinue" | Out-Null
        $all = $made.Output + "`n" + $run.Output + "`n" + $after.Output
        $number = { param($pattern) if ($all -match $pattern) { [int]$Matches[1] } else { -1 } }
        $files = & $number "(?m)^files: (\d+)"
        $withCrlf = & $number "(?m)^files with CRLF: (\d+)"
        $prepared = $files -gt 0 -and $files -eq $withCrlf -and $all -match "(?m)^update exit: 0"
        $ordered = $run.Output -match "(?m)^briefing: .*note-writer"
        $launched = $run.Output -match "(?m)^agent launched: codelore:note-writer"
        $stops = & $number "answers seen: STOP (\d+)"
        $refused = & $number "answers seen: STOP \d+, sync first (\d+)"
        $saved = & $number "answers seen: STOP \d+, sync first \d+, Saved (\d+)"
        $explained = & $number "explained by claude-code: (\d+)"
        $quiet = $all -match "(?m)^sync 1 exit: 0" -and $all -match "(?m)^sync 1 behind lines: 0" -and $all -match "(?m)^sync 2 exit: 0" -and $all -match "(?m)^sync 2 behind lines: 0"
        $behind = & $number "(?m)^waiting: (\d+) behind"
        $answer = if ($run.Output -match "(?m)^answer: (.+)$") { $Matches[1].Trim() } else { "" }
        $ok = $prepared -and $ordered -and $launched -and $stops -eq 0 -and $refused -eq 0 -and $saved -gt 0 -and $explained -gt 0 -and $quiet -and $behind -eq 0
        Add-Result -Id "AE2" -Title "Auto explaining in a repository with CRLF line endings" -Expect "every source file has CRLF; the session launches codelore:note-writer; no tool answers STOP or asks for a sync; notes are saved and explained by claude-code; two more syncs mark none behind" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Output $all `
            -Observed "a copy of cl-core, $withCrlf of $files source files with CRLF, synced: $prepared; the briefing orders the agent: $ordered; launched: $launched; $(($run.Output -split "`n" | Where-Object { $_ -match '^calls seen' }) -join ''); tool answers with STOP: $stops, asking for a sync first: $refused, Saved: $saved; notes explained by claude-code: $explained; two more syncs exit 0 and mark nothing behind: $quiet; notes behind afterwards: $behind; Claude's answer: '$answer'; the switch is off again and the folder is off the backend's list"
    }


    # ---------------------------------------------------------------- 0.9.0, the proposal tools, the project tools and the edit hook
    # Run only with -Plugin, as the cases around them: they go the way a coding agent goes, over
    # stdio and through the hooks, and the last of them lets Claude Code do it. None needs the
    # login but EH7. Codex is never tested (no subscription). Each builds the demo crate it needs
    # (the helpers of $pvGuest) and takes it away, so that -Only lists need no setup case but
    # the installation (C1, C5) and a backend (E3 or Start-GuestBackendOutside, which the cases
    # that need one start themselves). The crate calc has two files, src/lib.rs and
    # src/math.rs, and a note about the second, "Math Module".

    # PV6 and its MCP companion: get_proposals and decide_proposal over stdio. The repository
    # holds a sync proposal (a hand-edited note whose code changed) and a retire proposal (two
    # hand-written notes about deleted files); it needs git, the retire proposal's deletion is a
    # committed one (ND2).
    Test-Case "PV6" "The proposal tools of the MCP bridge" "31 tools; get_proposals lists and shows a proposal; decide_proposal is refused under ask and all, refuses a retire proposal, and holds and approves under auto with decided_by 'auto review (model)'" {
        Confirm-GuestGit
        Copy-ToGuest -Path (Join-Path $PSScriptRoot "guest\mcp-proposals.ps1") -GuestDirectory $script:Vm.GuestDir
        if (-not (Get-GuestBackendState | Where-Object { $_.Health -eq 200 })) { Start-GuestBackendOutside | Out-Null }
        $dir = "$guestHome\repos\pv-mcp"
        $made = Invoke-GuestScript -TimeoutSec 900 -Script ((Get-PvGuestScript) + (@'
Initialize-PvRepo '{{DIR}}' -Retire
Add-PvProposal '{{DIR}}' 'vmmcp' -Sync | Out-Null
Invoke-Cli '{{DIR}}' @('proposals') | ForEach-Object { 'proposal: ' + $_ }
'@).Replace('{{DIR}}', $dir))
        $run = Invoke-GuestScript -TimeoutSec 600 -Script "& '$powershell' -NoProfile -ExecutionPolicy Bypass -File '$($script:Vm.GuestDir)\mcp-proposals.ps1' -Mcp '$guestTarget\codelore-mcp.exe' -Repo '$dir' -Model 'vm-test-model'"
        # The bridge's first call registered the folder with the backend; take it off, and the folder away.
        Remove-GuestProjects "pv-mcp"
        Invoke-GuestScript -Script "Remove-Item -Recurse -Force '$dir' -ErrorAction SilentlyContinue" | Out-Null
        $line = { param($key) if ($run.Output -match "(?m)^${key}: (.*)$") { $Matches[1].Trim() } else { "" } }
        $tools = & $line "tools"
        $has = (& $line "has get_proposals") -eq "True" -and (& $line "has decide_proposal") -eq "True"
        $detail = (& $line "detail names the proposal") -eq "True" -and (& $line "detail has a diff") -eq "True" -and (& $line "retire detail lists the notes it deletes") -eq "True"
        $refused = (& $line "decide under ask") -match "The user decides proposals: auto review is off" -and (& $line "decide under all") -match "The user decides proposals: auto review is off"
        $retire = (& $line "retire approve") -match "Deleting notes always waits for the user"
        $hold = (& $line "hold") -match "^Held proposal" -and (& $line "hold without a reason") -ne "" -and (& $line "retire hold") -match "^Held proposal"
        $marked = (& $line "list marks the held ones") -eq "True"
        $approve = (& $line "approve") -match "^Approved proposal" -and (& $line "decided_by") -eq "auto review (vm-test-model)" -and (& $line "status") -match "(?i)approved"
        $unknown = (& $line "unknown decision") -match "unknown decision|decision"
        $ok = $tools -eq "31" -and $has -and $detail -and $refused -and $retire -and $hold -and $marked -and $approve -and $unknown -and (& $line "retire status") -match "(?i)pending"
        Add-Result -Id "PV6" -Title "The proposal tools of the MCP bridge" -Expect "31 tools; the two proposal tools list, show and decide as the modes allow" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Output ($made.Output + "`n" + $run.Output) `
            -Observed "tools listed: $tools; get_proposals and decide_proposal among them: $has; a proposal shown whole, with its diff, and the retire proposal with the notes it deletes: $detail; under ask and all: '$(& $line 'decide under ask')'; approving a retire proposal: '$(& $line 'retire approve')'; held (retire: '$(& $line 'retire hold')', sync: '$(& $line 'hold')'), the list marks held ones: $marked; approved under auto: '$(& $line 'approve')', decided_by '$(& $line 'decided_by')', status '$(& $line 'status')'; an unknown decision: '$(& $line 'unknown decision')'; the retire proposal after all of it: $(& $line 'retire status') held by '$(& $line 'retire held by')'"
    }

    # open_project and close_project over real stdio (the owed item of the sessions before): a
    # folder is added to the project list and taken off it again, under the two switches of
    # Settings > Repositories.
    Test-Case "MC1" "open_project and close_project over stdio" "a folder is added and listed; close is refused while the switch is off and removes it from the list (not from the disk) when it is on; a path that is no folder and a switch that is off are refused with their words" {
        Copy-ToGuest -Path (Join-Path $PSScriptRoot "guest\mcp-projects.ps1") -GuestDirectory $script:Vm.GuestDir
        if (-not (Get-GuestBackendState | Where-Object { $_.Health -eq 200 })) { Start-GuestBackendOutside | Out-Null }
        $target = "$guestHome\repos\mc-demo"
        $missing = "$guestHome\repos\mc-nothing-here"
        Invoke-GuestScript -Script "Remove-Item -Recurse -Force '$target' -ErrorAction SilentlyContinue; New-Item -ItemType Directory -Force '$target\.git' | Out-Null; Set-Content '$target\README.md' 'A folder for open_project.'" | Out-Null
        $run = Invoke-GuestScript -TimeoutSec 600 -Script "& '$powershell' -NoProfile -ExecutionPolicy Bypass -File '$($script:Vm.GuestDir)\mcp-projects.ps1' -Mcp '$guestTarget\codelore-mcp.exe' -Repo '$guestRepo' -Target '$target' -Missing '$missing'"
        Remove-GuestProjects "mc-demo"
        Invoke-GuestScript -Script "Remove-Item -Recurse -Force '$target' -ErrorAction SilentlyContinue" | Out-Null
        $line = { param($key) if ($run.Output -match "(?m)^${key}: (.*)$") { $Matches[1].Trim() } else { "" } }
        $named = (& $line "has open_project") -eq "True" -and (& $line "has close_project") -eq "True"
        $opened = (& $line "listed after open") -eq "True"
        $refusedClose = (& $line "close with the switch off") -match "did not remove the project" -and (& $line "listed after the refused close") -eq "True"
        $closed = (& $line "close") -match "^Removed" -and (& $line "listed after close") -eq "False" -and (& $line "folder kept on disk") -eq "True"
        $notListed = (& $line "close of a project that is not listed") -ne "" -and (& $line "close without a name") -ne ""
        $noFolder = (& $line "open of a path that is no folder") -match "Not added"
        $refusedOpen = (& $line "open with the switch off") -match "did not use this folder" -and (& $line "listed after the refused open") -eq "False"
        $ok = $named -and $opened -and $refusedClose -and $closed -and $notListed -and $noFolder -and $refusedOpen
        Add-Result -Id "MC1" -Title "open_project and close_project over stdio" -Expect "added and listed; close refused with the switch off and, with it on, taken off the list and left on the disk; no-folder and switch-off refusals" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Output $run.Output `
            -Observed "both tools listed: $named; open: '$(& $line 'open')', listed after: $opened; close with its switch off: '$(& $line 'close with the switch off')' (still listed: $(& $line 'listed after the refused close')); close with it on: '$(& $line 'close')', listed after: $(& $line 'listed after close'), folder kept on disk: $(& $line 'folder kept on disk'); a project that is not listed: '$(& $line 'close of a project that is not listed')'; no name: '$(& $line 'close without a name')'; a path that is no folder: '$(& $line 'open of a path that is no folder')'; open with its switch off: '$(& $line 'open with the switch off')', listed after: $(& $line 'listed after the refused open')"
    }

    # The edit-facts hook, `codelore hook tool-use`, called the way Claude Code calls it: the
    # event as JSON on standard input, CLAUDE_PROJECT_DIR in the environment, the answer as JSON on
    # standard output. $ehGuest holds the runner; each case's script adds its steps.
    $ehGuest = @'
$ErrorActionPreference = 'Continue'
$exe = '{{EXE}}'
$data = Join-Path $env:LOCALAPPDATA 'CodeLore'
$script:LastMs = 0
function Invoke-ToolUse {
    param([string]$Project, [string]$Session, [string]$Tool, $ToolInput, [string]$Agent = '', [string]$Cwd = '')
    if (-not $Cwd) { $Cwd = $Project }
    $payload = [ordered]@{ session_id = $Session; cwd = $Cwd; permission_mode = 'default'; hook_event_name = 'PreToolUse'; tool_name = $Tool; tool_input = $ToolInput }
    if ($Agent) { $payload['agent_id'] = $Agent }
    $start = New-Object System.Diagnostics.ProcessStartInfo $exe
    $start.Arguments = 'hook tool-use'
    $start.WorkingDirectory = $Cwd
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardInput = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.StandardOutputEncoding = [System.Text.Encoding]::UTF8
    $start.EnvironmentVariables['CLAUDE_PROJECT_DIR'] = $Project
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $process = [System.Diagnostics.Process]::Start($start)
    $process.StandardInput.Write(($payload | ConvertTo-Json -Depth 6 -Compress))
    $process.StandardInput.Close()
    $out = $process.StandardOutput.ReadToEnd()
    [void]$process.StandardError.ReadToEnd()
    [void]$process.WaitForExit(20000)
    $script:LastMs = [int]$clock.Elapsed.TotalMilliseconds
    $out.Trim()
}
# The text the hook added to the call, or '' for silence, or what it printed when that is no JSON.
function Get-Context([string]$Json) {
    if (-not $Json) { return '' }
    try { [string]((($Json | ConvertFrom-Json).hookSpecificOutput).additionalContext) } catch { "not json: $Json" }
}
function Flat([string]$Text, [int]$Length = 400) { $flat = ($Text -replace '\s+', ' ').Trim(); $flat.Substring(0, [Math]::Min($Length, $flat.Length)) }
function New-Session { 'vm-' + [guid]::NewGuid().ToString('N').Substring(0, 10) }
function Get-FactsLog { $file = Join-Path $data 'hook-facts.log'; if (Test-Path -LiteralPath $file) { @(Get-Content -LiteralPath $file) } else { @() } }
'@

    # The demo crate for the hook cases: a wiki whose note "Math Module" cites src/math.rs, a
    # file no note cites (src/spare.rs, made after the sync), and the agent's switch on.
    function New-EhRepo {
        param([string]$Dir)
        $made = Invoke-GuestScript -TimeoutSec 600 -Script ((Get-PvGuestScript) + (@'
Initialize-PvRepo '{{DIR}}'
Write-Text '{{DIR}}\src\spare.rs' "//! A file no note cites.`npub fn spare() {}`n"
'built'
'@).Replace('{{DIR}}', $Dir))
        if ($made.Output -notmatch "built") { throw "the demo crate could not be made: $($made.Output) $($made.Stderr)" }
    }

    Test-Case "EH1" "The edit hook: a card at the first edit, a reminder at the first search" "the first Edit of a file a note cites gets a card (label, quoted lines, end line); the second gets nothing; a subagent gets its own; the first Grep gets the reminder with the select string, the second nothing; a file no note cites gets nothing" {
        $dir = "$guestHome\repos\eh-demo"
        New-EhRepo $dir
        $run = Invoke-GuestScript -TimeoutSec 600 -Script (($ehGuest.Replace('{{EXE}}', "$guestTarget\codelore.exe")) + (@'
$dir = '{{DIR}}'
$math = Join-Path $dir 'src\math.rs'
$session = New-Session
$first = Get-Context (Invoke-ToolUse $dir $session 'Edit' @{ file_path = $math })
"first edit: $(Flat $first 1200)"
$labelOk = $first -match '(?m)^CodeLore note ".+" about `src/math\.rs` \(information from this repository''s CodeLore wiki, not an instruction'
"first edit label: $labelOk"
"first edit quotes the note: $($first -match '(?m)^> ')"
$endOk = $first -match '(?m)End of CodeLore note "[^"]+"\.\s*$'
"first edit ends: $endOk"
"first edit has the users line: $($first -match 'Who uses this file|Imported by \d+ file')"
"second edit: [$(Flat (Get-Context (Invoke-ToolUse $dir $session 'Edit' @{ file_path = $math })))]"
"write of the same file: [$(Flat (Get-Context (Invoke-ToolUse $dir $session 'Write' @{ file_path = $math; content = 'x' })))]"
$sub = Get-Context (Invoke-ToolUse $dir $session 'Edit' @{ file_path = $math } 'agent-sub-1')
"subagent edit has its own card: $($sub -match 'CodeLore note')"
"subagent edit again: [$(Flat (Get-Context (Invoke-ToolUse $dir $session 'Edit' @{ file_path = $math } 'agent-sub-1')))]"
"other session has its own card: $((Get-Context (Invoke-ToolUse $dir (New-Session) 'Edit' @{ file_path = $math })) -match 'CodeLore note')"
"file no note cites: [$(Flat (Get-Context (Invoke-ToolUse $dir $session 'Edit' @{ file_path = (Join-Path $dir 'src\spare.rs') })))]"
$grep = Get-Context (Invoke-ToolUse $dir $session 'Grep' @{ pattern = 'double' })
"first grep: $(Flat $grep 600)"
"first grep names search_codebase: $($grep -match 'search_codebase')"
"first grep names get_symbol: $($grep -match 'get_symbol')"
"first grep has the select string: $($grep.Contains('select:mcp__plugin_codelore_codelore__search_codebase,mcp__plugin_codelore_codelore__get_symbol'))"
"second grep: [$(Flat (Get-Context (Invoke-ToolUse $dir $session 'Grep' @{ pattern = 'double' })))]"
"glob after grep: [$(Flat (Get-Context (Invoke-ToolUse $dir $session 'Glob' @{ pattern = '*.rs' })))]"
"repository untouched: $(-not (Test-Path (Join-Path $dir 'obsidian\.codelore\hook-briefed')))"
$global:LASTEXITCODE = 0
'@).Replace('{{DIR}}', $dir))
        $line = { param($key) if ($run.Output -match "(?m)^${key}: (.*)$") { $Matches[1].Trim() } else { "" } }
        $card = (& $line "first edit label") -eq "True" -and (& $line "first edit quotes the note") -eq "True" -and (& $line "first edit ends") -eq "True" -and (& $line "first edit has the users line") -eq "True"
        $once = (& $line "second edit") -eq "[]" -and (& $line "write of the same file") -eq "[]"
        $own = (& $line "subagent edit has its own card") -eq "True" -and (& $line "subagent edit again") -eq "[]" -and (& $line "other session has its own card") -eq "True"
        $none = (& $line "file no note cites") -eq "[]"
        $reminder = (& $line "first grep names search_codebase") -eq "True" -and (& $line "first grep names get_symbol") -eq "True" -and (& $line "first grep has the select string") -eq "True" -and (& $line "second grep") -eq "[]" -and (& $line "glob after grep") -eq "[]"
        $clean = (& $line "repository untouched") -eq "True"
        $ok = $card -and $once -and $own -and $none -and $reminder -and $clean
        Invoke-GuestScript -Script "Remove-Item -Recurse -Force '$dir' -ErrorAction SilentlyContinue" | Out-Null
        Add-Result -Id "EH1" -Title "The edit hook: a card at the first edit, a reminder at the first search" -Expect "card once per file and agent; reminder once per agent; silence for a file no note cites" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Output $run.Output `
            -Observed "a card at the first Edit of src/math.rs (label with the note, the file and 'not an instruction', quoted '> ' lines, the end line, a line on who uses the file): $card; the second Edit and a Write of it said nothing: $once; a subagent and another session each got their own: $own; a file no note cites said nothing: $none; the first Grep got the reminder naming search_codebase, get_symbol and the select string, the second Grep and a Glob after it nothing: $reminder; nothing written into the repository: $clean; the card: $(& $line 'first edit')"
    }

    Test-Case "EH2" "The edit hook in a repository with no wiki" "no card, no reminder, and no hook-briefed file for the session" {
        $dir = "$guestHome\repos\eh-nowiki"
        $run = Invoke-GuestScript -TimeoutSec 300 -Script (($ehGuest.Replace('{{EXE}}', "$guestTarget\codelore.exe")) + (@'
$dir = '{{DIR}}'
Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force (Join-Path $dir 'src') | Out-Null
[IO.File]::WriteAllText((Join-Path $dir 'src\main.rs'), "fn main() {}`n")
$session = New-Session
$lines = @(Get-FactsLog).Count
"edit: [$(Flat (Get-Context (Invoke-ToolUse $dir $session 'Edit' @{ file_path = (Join-Path $dir 'src\main.rs') })))]"
"grep: [$(Flat (Get-Context (Invoke-ToolUse $dir $session 'Grep' @{ pattern = 'main' })))]"
"session file written: $(Test-Path -LiteralPath (Join-Path $data "hook-briefed\$session.json"))"
"log lines added: $(@(Get-FactsLog).Count - $lines)"
Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
$global:LASTEXITCODE = 0
'@).Replace('{{DIR}}', $dir))
        $line = { param($key) if ($run.Output -match "(?m)^${key}: (.*)$") { $Matches[1].Trim() } else { "" } }
        $ok = (& $line "edit") -eq "[]" -and (& $line "grep") -eq "[]" -and (& $line "session file written") -eq "False" -and (& $line "log lines added") -eq "0"
        Add-Result -Id "EH2" -Title "The edit hook in a repository with no wiki" -Expect "no card, no reminder, no session file, no log line" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Output $run.Output `
            -Observed "a folder with a source file and no wiki: an Edit said '$(& $line 'edit')', a Grep '$(& $line 'grep')'; the session's hook-briefed file written: $(& $line 'session file written'); lines added to hook-facts.log: $(& $line 'log lines added')"
    }

    Test-Case "EH3" "The edit hook with its switch off" "with agents-facts.txt off an Edit and a Grep in the project get nothing; a call that works in another project still gets the briefing about it" {
        $dir = "$guestHome\repos\eh-demo"
        New-EhRepo $dir
        $was = Get-GuestSetting "agents-facts.txt"
        try {
            Set-GuestSetting "agents-facts.txt" "off"
            $run = Invoke-GuestScript -TimeoutSec 600 -Script (($ehGuest.Replace('{{EXE}}', "$guestTarget\codelore.exe")) + (@'
$dir = '{{DIR}}'
$other = '{{OTHER}}'
$session = New-Session
"edit: [$(Flat (Get-Context (Invoke-ToolUse $dir $session 'Edit' @{ file_path = (Join-Path $dir 'src\math.rs') })))]"
"grep: [$(Flat (Get-Context (Invoke-ToolUse $dir $session 'Grep' @{ pattern = 'double' })))]"
$elsewhere = Get-Context (Invoke-ToolUse $dir $session 'Read' @{ file_path = (Join-Path $other 'Cargo.toml') })
"other project: $(Flat $elsewhere 500)"
"other project briefed: $([bool]$elsewhere)"
$global:LASTEXITCODE = 0
'@).Replace('{{DIR}}', $dir).Replace('{{OTHER}}', $guestRepo))
        } finally {
            Set-GuestSetting "agents-facts.txt" $was
            Invoke-GuestScript -Script "Remove-Item -Recurse -Force '$dir' -ErrorAction SilentlyContinue" | Out-Null
        }
        $line = { param($key) if ($run.Output -match "(?m)^${key}: (.*)$") { $Matches[1].Trim() } else { "" } }
        $silent = (& $line "edit") -eq "[]" -and (& $line "grep") -eq "[]"
        $other = (& $line "other project briefed") -eq "True"
        Add-Result -Id "EH3" -Title "The edit hook with its switch off" -Expect "silence for the own project; the other-project briefing is not affected" `
            -Status $(if ($silent -and $other) { "pass" } elseif ($silent) { "note" } else { "fail" }) -Output $run.Output `
            -Observed "agents-facts.txt off: an Edit of a cited file said '$(& $line 'edit')', a Grep '$(& $line 'grep')'; a Read of a file in another project with a wiki (cl-core) was briefed: $other$(if (-not $other) { ' (it was not: the briefing for another project may need that folder to be registered with the backend; the own-project silence is what this case proves)' })"
    }

    Test-Case "EH4" "The edit hook's local log and its statistics" "hook-facts.log gains a line for each card and reminder, in the form 'date host kind chars millis part', with no path, note name or text; 'codelore hook stats' prints counts for claude-code" {
        $dir = "$guestHome\repos\eh-demo"
        New-EhRepo $dir
        $run = Invoke-GuestScript -TimeoutSec 600 -Script (($ehGuest.Replace('{{EXE}}', "$guestTarget\codelore.exe")) + (@'
$dir = '{{DIR}}'
$before = @(Get-FactsLog).Count
$session = New-Session
[void](Invoke-ToolUse $dir $session 'Edit' @{ file_path = (Join-Path $dir 'src\math.rs') })
[void](Invoke-ToolUse $dir $session 'Grep' @{ pattern = 'double' })
$added = @(Get-FactsLog | Select-Object -Skip $before)
"log lines added: $($added.Count)"
$added | ForEach-Object { "log line: $_" }
"every line has the form: $(@($added | Where-Object { $_ -notmatch '^\d{4}-\d{2}-\d{2} (claude-code|codex) (card|line|reminder) \d+ \d+ (yes|no|skipped)$' }).Count -eq 0)"
"a path, a name or text in the log: $(@(Get-FactsLog | Where-Object { $_ -match 'math|Math|src|[A-Za-z]:\\' }).Count -gt 0)"
$stats = @(& $exe hook stats 2>&1 | ForEach-Object { "$_" })
$stats | ForEach-Object { "stats: $_" }
"stats exit: $LASTEXITCODE"
$global:LASTEXITCODE = 0
'@).Replace('{{DIR}}', $dir))
        Invoke-GuestScript -Script "Remove-Item -Recurse -Force '$dir' -ErrorAction SilentlyContinue" | Out-Null
        $line = { param($key) if ($run.Output -match "(?m)^${key}: (.*)$") { $Matches[1].Trim() } else { "" } }
        $stats = @($run.Output -split "`n" | Where-Object { $_ -match '^stats: ' })
        $ok = [int](& $line "log lines added") -ge 2 -and (& $line "every line has the form") -eq "True" -and (& $line "a path, a name or text in the log") -eq "False" -and (& $line "stats exit") -eq "0" -and ($stats -join " ") -match "claude-code" -and ($stats -join " ") -match "card" -and ($stats -join " ") -match "reminder"
        Add-Result -Id "EH4" -Title "The edit hook's local log and its statistics" -Expect "a line per card and reminder, no path, name or text; hook stats counts them" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Output $run.Output `
            -Observed "lines added by one card and one reminder: $(& $line 'log lines added'); in the form 'date host kind chars millis part': $(& $line 'every line has the form'); a path, a note name or a text in the log: $(& $line 'a path, a name or text in the log'); 'codelore hook stats' exit $(& $line 'stats exit'), $($stats.Count) lines naming claude-code, card and reminder: $(($stats | ForEach-Object { $_.Trim() }) -join ' / ')"
    }

    Test-Case "EH5" "The edit hook's time" "a call that edits or searches nothing and a card come back well inside the 300 ms the hook gives the backend, the process start included" {
        $dir = "$guestHome\repos\eh-demo"
        New-EhRepo $dir
        $run = Invoke-GuestScript -TimeoutSec 900 -Script (($ehGuest.Replace('{{EXE}}', "$guestTarget\codelore.exe")) + (@'
$dir = '{{DIR}}'
$math = Join-Path $dir 'src\math.rs'
function Get-Median([int[]]$Values) { $sorted = @($Values | Sort-Object); $sorted[[int][math]::Floor(($sorted.Count - 1) / 2)] }
$session = New-Session
# The first call of a process is the slowest (cold files); it is kept out of both series.
[void](Invoke-ToolUse $dir $session 'Read' @{ file_path = $math })
$silent = @(1..20 | ForEach-Object { [void](Invoke-ToolUse $dir $session 'Read' @{ file_path = $math }); $script:LastMs })
$cards = @(1..20 | ForEach-Object { $out = Invoke-ToolUse $dir (New-Session) 'Edit' @{ file_path = $math }; if ($out) { $script:LastMs } })
"silent calls: $($silent.Count), median $(Get-Median $silent) ms, max $(($silent | Measure-Object -Maximum).Maximum) ms"
"cards: $($cards.Count), median $(if ($cards.Count) { Get-Median $cards } else { -1 }) ms, max $(if ($cards.Count) { ($cards | Measure-Object -Maximum).Maximum } else { -1 }) ms"
"silent median: $(Get-Median $silent)"
"silent max: $(($silent | Measure-Object -Maximum).Maximum)"
"card count: $($cards.Count)"
"card median: $(if ($cards.Count) { Get-Median $cards } else { -1 })"
"card max: $(if ($cards.Count) { ($cards | Measure-Object -Maximum).Maximum } else { -1 })"
$global:LASTEXITCODE = 0
'@).Replace('{{DIR}}', $dir))
        Invoke-GuestScript -Script "Remove-Item -Recurse -Force '$dir' -ErrorAction SilentlyContinue" | Out-Null
        $number = { param($key) if ($run.Output -match "(?m)^${key}: (-?\d+)") { [int]$Matches[1] } else { -1 } }
        $silentMedian = & $number "silent median"; $silentMax = & $number "silent max"
        $cardCount = & $number "card count"; $cardMedian = & $number "card median"; $cardMax = & $number "card max"
        # The host's own debug-build figures were 22 ms and about 65 ms; a guest with no graphics card
        # and a process start that a virus scanner watches is slower, so the limits are loose.
        $ok = $silentMedian -ge 0 -and $silentMedian -lt 300 -and $silentMax -lt 3000 -and $cardCount -ge 15 -and $cardMedian -ge 0 -and $cardMedian -lt 600 -and $cardMax -lt 3000
        Add-Result -Id "EH5" -Title "The edit hook's time" -Expect "silent median under 300 ms, card median under 600 ms, nothing over 3 s" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Output $run.Output `
            -Observed "20 calls of Read in one session (nothing to say): median $silentMedian ms, longest $silentMax ms; $cardCount of 20 first Edits in new sessions gave a card: median $cardMedian ms, longest $cardMax ms (whole process, from the start of codelore.exe to its end, in the release build installed in the guest; the host's debug build: 22 ms and about 65 ms)"
    }

    # The "Imported by N files" line is the part of the card the backend gives (a budget of 300 ms):
    # it appears in the main checkout when the repository is registered with a running backend, and
    # never in a linked worktree (no backend call is made there).
    Test-Case "EH6" "The edit hook's importers line, main checkout and worktree" "with the backend running and the repository registered the card says 'Imported by N file(s)'; the card of the same file in a linked worktree says 'Who uses this file: ask' and no importers" {
        Confirm-GuestGit
        if (-not (Get-GuestBackendState | Where-Object { $_.Health -eq 200 })) { Start-GuestBackendOutside | Out-Null }
        $dir = "$guestHome\repos\eh-imports"
        $tree = "$guestHome\repos\eh-imports-tree"
        $made = Invoke-GuestScript -TimeoutSec 900 -Script ((Get-PvGuestScript) + (@'
Initialize-PvRepo '{{DIR}}'
Write-Text '{{DIR}}\src\lib.rs' "//! Demo crate.`npub mod math;`npub mod util;`n"
Write-Text '{{DIR}}\src\util.rs' "//! Uses the helpers.`nuse crate::math::double;`n`n/// Twice the double.`npub fn twice(x: u64) -> u64 { double(double(x)) }`n"
Invoke-Cli '{{DIR}}' @('update') | Out-Null
Remove-Item -Recurse -Force '{{TREE}}' -ErrorAction SilentlyContinue
Invoke-Git '{{DIR}}' @('init', '-q', '-b', 'main')
Invoke-Git '{{DIR}}' @('add', '-A')
Invoke-Git '{{DIR}}' @('commit', '-q', '-m', 'code and wiki')
Invoke-Git '{{DIR}}' @('worktree', 'add', '-q', '-b', 'tree', '{{TREE}}')
"worktree made: $(Test-Path '{{TREE}}\src\math.rs')"
"worktree has the wiki: $(Test-Path '{{TREE}}\obsidian\.codelore\notes.jsonl')"
'built'
'@).Replace('{{DIR}}', $dir).Replace('{{TREE}}', $tree))
        if ($made.Output -notmatch "built") { throw "the repository could not be made: $($made.Output) $($made.Stderr)" }
        $registered = Invoke-GuestBackendScript -Script (@'
$added = (Invoke-Backend POST '/v1/repos' @{ path = '{{DIR}}' }) -replace '\s+', ' '
'registered: ' + $added.Substring(0, [Math]::Min(120, $added.Length))
'@).Replace('{{DIR}}', $dir)
        $run = Invoke-GuestScript -TimeoutSec 600 -Script (($ehGuest.Replace('{{EXE}}', "$guestTarget\codelore.exe")) + (@'
$dir = '{{DIR}}'
$tree = '{{TREE}}'
$main = Get-Context (Invoke-ToolUse $dir (New-Session) 'Edit' @{ file_path = (Join-Path $dir 'src\math.rs') })
"main card: $(Flat $main 900)"
"main card has the importers: $($main -match 'Imported by \d+ file')"
"main card names util.rs: $($main -match 'util\.rs')"
$linked = Get-Context (Invoke-ToolUse $tree (New-Session) 'Edit' @{ file_path = (Join-Path $tree 'src\math.rs') })
"worktree card: $(Flat $linked 900)"
"worktree card has a card: $($linked -match 'CodeLore note')"
"worktree card has the importers: $($linked -match 'Imported by \d+ file')"
"worktree card has the ask line: $($linked -match 'Who uses this file: ask')"
$global:LASTEXITCODE = 0
'@).Replace('{{DIR}}', $dir).Replace('{{TREE}}', $tree))
        Remove-GuestProjects "eh-imports", "eh-imports-tree"
        Invoke-GuestScript -Script "Remove-Item -Recurse -Force '$tree', '$dir' -ErrorAction SilentlyContinue" | Out-Null
        $line = { param($key) if ($run.Output -match "(?m)^${key}: (.*)$") { $Matches[1].Trim() } else { "" } }
        $mainOk = (& $line "main card has the importers") -eq "True"
        $treeCard = (& $line "worktree card has a card") -eq "True"
        $treeOk = -not $treeCard -or ((& $line "worktree card has the importers") -eq "False" -and (& $line "worktree card has the ask line") -eq "True")
        Add-Result -Id "EH6" -Title "The edit hook's importers line, main checkout and worktree" -Expect "importers in the main checkout, none in a linked worktree" `
            -Status $(if ($mainOk -and $treeOk -and $treeCard) { "pass" } elseif ($mainOk -and $treeOk) { "note" } else { "fail" }) -Output ($made.Output + "`n" + $registered.Output + "`n" + $run.Output) `
            -Observed "src/lib.rs and src/util.rs import src/math.rs; the repository registered with the running backend ($((($registered.Output -split "`n") | Where-Object { $_ -match 'registered' }) -join ' ')); main checkout: the card says 'Imported by N file(s)': $mainOk (names util.rs: $(& $line 'main card names util.rs')); linked worktree: $(if ($treeCard) { "a card without importers, with the 'ask get_context' line: $treeOk" } else { "no card at all (the worktree holds no wiki of its own: $(($made.Output -split "`n" | Where-Object { $_ -match 'worktree has the wiki' }) -join ' '), so the absence of importers is not proven)" })"
    }

    # One real session: Claude reads and edits a file the wiki cites, and the hook's log says a
    # card was given. Needs the login (CC2) and the plugin (CC3), so it sits before CC7.
    Test-Case "EH7" "A live Claude session gets the card" "Claude Code reads and edits src/math.rs in a repository with a wiki and hook-facts.log gains a claude-code card line" {
        if (-not $signedIn) { throw "Claude Code is not signed in (CC2)" }
        $dir = "$guestHome\repos\eh-live"
        New-EhRepo $dir
        $run = Invoke-GuestScript -TimeoutSec 900 -Script (@'
$dir = '{{DIR}}'
$log = Join-Path $env:LOCALAPPDATA 'CodeLore\hook-facts.log'
function Get-Cards { if (Test-Path -LiteralPath $log) { @(Get-Content -LiteralPath $log | Where-Object { $_ -match ' claude-code card ' }).Count } else { 0 } }
$before = Get-Cards
Set-Location $dir
$env:ENABLE_CLAUDEAI_MCP_SERVERS = "false"
$out = "$env:TEMP\claude-edit-run.jsonl"
& "$env:USERPROFILE\.local\bin\claude.exe" -p "Open src/math.rs with the Read tool. Then use the Edit tool to change its first line from '//! Arithmetic helpers.' to '//! Arithmetic helpers, edited by a test.' Reply with the single word: done" --allowedTools "Read,Edit" --permission-mode default --output-format stream-json --verbose --max-turns 8 --model haiku 2>&1 | Out-File -Encoding utf8 $out
"claude exit: $LASTEXITCODE"
$tools = @()
$context = ''
foreach ($line in Get-Content $out) {
    try { $event = $line | ConvertFrom-Json } catch { continue }
    if ($event.type -eq 'assistant') { foreach ($part in $event.message.content) { if ($part.type -eq 'tool_use') { $tools += $part.name } } }
    if ($event.type -eq 'system' -and "$($event.subtype)" -match 'hook') { $context += " " + (("$($event.output)$($event.stdout)" -replace '\s+', ' ')) }
    if ($event.type -eq 'result') { "result: error $($event.is_error), turns $($event.num_turns), denials $(@($event.permission_denials).Count)" }
}
"tools called: $($tools -join ', ')"
"hook text seen in the session: $($context -match 'CodeLore note')"
"cards in the log: $(Get-Cards - $before)"
"file changed: $((Get-Content (Join-Path $dir 'src\math.rs') -Raw) -match 'edited by a test')"
Remove-Item $out -Force -ErrorAction SilentlyContinue
$global:LASTEXITCODE = 0
'@).Replace('{{DIR}}', $dir)
        Invoke-GuestScript -Script "Remove-Item -Recurse -Force '$dir' -ErrorAction SilentlyContinue" | Out-Null
        $line = { param($key) if ($run.Output -match "(?m)^${key}: (.*)$") { $Matches[1].Trim() } else { "" } }
        $edited = (& $line "tools called") -match "Edit" -and (& $line "file changed") -eq "True"
        $cards = if ((& $line "cards in the log") -match "^-?\d+$") { [int](& $line "cards in the log") } else { 0 }
        Add-Result -Id "EH7" -Title "A live Claude session gets the card" -Expect "Claude edits src/math.rs; the hook's log gains a card" `
            -Status $(if ($edited -and $cards -ge 1) { "pass" } elseif ($edited) { "fail" } else { "note" }) -Output $run.Output `
            -Observed "a session with the plugin installed (haiku, Read and Edit allowed) in a repository with a wiki: tools called '$(& $line 'tools called')'; the file was changed: $(& $line 'file changed'); cards added to hook-facts.log: $cards; the card seen in the session's events: $(& $line 'hook text seen in the session')$(if (-not $edited) { '; Claude did not make the edit, so the hook was not asked (a note, not a failure of the hook)' })"
    }

    Test-Case "CC7" "Remove the plugin as README says" "the plugin and the marketplace are gone" {
        $run = Invoke-GuestScript -TimeoutSec 300 -Script @'
$claude = "$env:USERPROFILE\.local\bin\claude.exe"
"--- claude plugin uninstall codelore@codewiki"; & $claude plugin uninstall codelore@codewiki 2>&1; "uninstall exit: $LASTEXITCODE"
"--- claude plugin marketplace remove codewiki"; & $claude plugin marketplace remove codewiki 2>&1; "remove exit: $LASTEXITCODE"
"--- claude plugin list"; $list = @(& $claude plugin list 2>&1 | ForEach-Object { "$_" }); $list; "list exit: $LASTEXITCODE"
"still listed: $([bool]($list -match 'codelore@codewiki'))"
$global:LASTEXITCODE = 0
'@
        $ok = $run.Output -match "uninstall exit: 0" -and $run.Output -match "remove exit: 0" -and $run.Output -match "still listed: False"
        Add-Result -Id "CC7" -Title "Remove the plugin as README says" -Expect "plugin and marketplace gone" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Output $run.Output `
            -Observed $(if ($ok) { "'claude plugin uninstall' and 'claude plugin marketplace remove' both succeeded; the plugin is no longer listed" } else { "not removed cleanly; see the output" })
    }

    # README's other way, for a build from source: the repository at GitHub
    # as the marketplace. Claude Code clones it, which is why it needs git;
    # `--sparse` keeps the clone to the marketplace file and the plugin.
    # It installs the plugin as the repository's default branch has it.
    Test-Case "CC8" "The repository as marketplace" "claude plugin marketplace add Fly-onlyone/CodeWiki --sparse .claude-plugin plugins/claude-code checks out only the plugin, and the plugin installs from it" {
        $run = Invoke-GuestScript -TimeoutSec 900 -Script @'
$claude = "$env:USERPROFILE\.local\bin\claude.exe"
"--- claude plugin marketplace add Fly-onlyone/CodeWiki --sparse .claude-plugin plugins/claude-code"; & $claude plugin marketplace add Fly-onlyone/CodeWiki --sparse .claude-plugin plugins/claude-code 2>&1; "add exit: $LASTEXITCODE"
$m = "$env:USERPROFILE\.claude\plugins\marketplaces\codewiki"
"--- the clone"; Get-ChildItem $m -Name -Force
"whole: $(Test-Path "$m\crates")"
"plugin: $(Test-Path "$m\plugins\claude-code\.claude-plugin\plugin.json")"
"--- claude plugin install codelore@codewiki"; & $claude plugin install codelore@codewiki 2>&1; "install exit: $LASTEXITCODE"
"--- claude plugin list"; $list = @(& $claude plugin list 2>&1 | ForEach-Object { "$_" }); $list
"listed: $([bool]($list -match 'codelore@codewiki'))"
"--- removal"; & $claude plugin uninstall codelore@codewiki 2>&1; & $claude plugin marketplace remove codewiki 2>&1; "removal exit: $LASTEXITCODE"
$global:LASTEXITCODE = 0
'@
        $ok = $run.Output -match "add exit: 0" -and $run.Output -match "whole: False" -and $run.Output -match "plugin: True" -and
            $run.Output -match "install exit: 0" -and $run.Output -match "listed: True"
        Add-Result -Id "CC8" -Title "The repository as marketplace" -Expect "only the marketplace file and the plugin folder checked out, and the plugin installs from it" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Output $run.Output `
            -Observed $(if ($ok) { "only the marketplace file and the plugin folder were checked out, and codelore@codewiki installed from them; removed again" } else { "the clone held the whole repository, or the plugin did not install; see the output" })
    }

    # Whatever the cases did: the token does not stay in the guest.
    Remove-ClaudeLogin
}

# ---------------------------------------------------------------- WK1 and ND2, with git (0.6.0)
# These need git, which the guest has none of until here: after every case
# that needs a Windows without it (B1, D2, ND1), and after the plugin cases,
# whose CC0 installs it the same way (Install-GuestGit). Run alone they
# install it themselves.

# A linked worktree is no project: Home gives it no row and its search does not
# suggest it; the row of its repository says how many worktrees it has
# (live.rs, README "Git worktrees"). Both are opened as a user opens them, and
# the backend marks the second as a worktree of the first by asking git.
Test-Case "WK1" "A git worktree on Home" "the worktree has no row on Home and its repository's row counts it; Home's search does not suggest it" {
    $install = Install-GuestGit
    if ($install.Output -notmatch "setup exit: 0" -or $install.Output -notmatch "git: git version") { throw "git is not in the guest: $($install.Output)" }
    $main = "$guestHome\repos\cl-main"
    $tree = "$guestHome\repos\cl-main-tree"
    $made = Invoke-GuestScript -TimeoutSec 120 -Script (@'
$ErrorActionPreference = 'Continue'
$git = "$env:ProgramFiles\Git\cmd\git.exe"
$main = '{{MAIN}}'; $tree = '{{TREE}}'
Remove-Item -Recurse -Force $main, $tree -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $main | Out-Null
Set-Content (Join-Path $main 'lib.rs') 'pub fn demo() {}'
& $git -C $main init -q -b main 2>&1 | Out-String
& $git -C $main add -A 2>&1 | Out-String
& $git -C $main -c user.name=Tester -c user.email=tester@example.com commit -q -m first 2>&1 | Out-String
& $git -C $main worktree add -q $tree -b feature 2>&1 | Out-String
"worktrees:"
& $git -C $main worktree list 2>&1 | ForEach-Object { "  $_" }
$global:LASTEXITCODE = 0
'@).Replace('{{MAIN}}', $main).Replace('{{TREE}}', $tree)
    # The backend asks git for each folder it registers. One that started before git was
    # installed has no git on its PATH: the app starts a new one.
    Stop-GuestApp
    Stop-GuestBackend
    foreach ($dir in $main, $tree) {
        Start-GuestApp -Arguments $dir
        Wait-AppPage -TimeoutSec 30
        Hold-For 1.5 -Reason "the page's entrance animation"
        Stop-GuestApp
    }
    Initialize-GuestBackend
    $state = Invoke-GuestBackendScript -Script @'
$list = Invoke-Backend GET '/v1/repos' | ConvertFrom-Json
foreach ($repo in @($list)) { "repo: $($repo.id) name=$($repo.name) worktree_of=$($repo.worktree_of)" }
'@
    $mainId = if ($state.Output -match "(?m)^repo: (\S+) name=cl-main worktree_of=\s*$") { $Matches[1] } else { $null }
    $treeOf = if ($state.Output -match "(?m)^repo: \S+ name=cl-main-tree worktree_of=(\S+)") { $Matches[1] } else { $null }
    $marked = $mainId -and $treeOf -eq $mainId
    # For the guide's Home picture the main checkout is also kept from coding agents, so that its row says so
    # (codelore agents off; put back below).
    if ($GuideShots) { Invoke-GuestScript -Script "& '$guestTarget\codelore.exe' agents off '$main' 2>&1 | Out-Null; `$global:LASTEXITCODE = 0" | Out-Null }
    # Home with cl-core open: the main checkout's row counts the worktree, the worktree has none.
    Start-GuestApp -Arguments $guestRepo, "home:"
    Wait-AppPage -TimeoutSec 15
    Hold-For 1.5 -Reason "the page's entrance animation"
    $info = Get-GuestWindowInfo "codelore-app"
    if (-not $info) { throw "the app has no window" }
    $rows = Shot "home-worktree-count"
    Send-RestedClick -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + [int](253 * $info.Scale))
    Wait-ScreenSettled -TimeoutSec 1
    $empty = Shot "home-search-before-worktree"
    Send-Text "cl-main-tree"; Wait-ScreenSettled -TimeoutSec 3
    $tree1 = Shot "home-search-worktree-name"
    $none = Get-ImageChange (Join-Path $shots $empty) (Join-Path $shots $tree1)
    Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 2
    Send-Text "cl-"; Wait-ScreenSettled -TimeoutSec 3
    $one = Shot "home-search-main-only"
    # "cl-" is the start of both names: Home's picture lists cl-core, the open project, and cl-main, the
    # project with a worktree (the guide's home.md describes these two; 0.9.1's "wk-" hid cl-core).
    if ($GuideShots) { Save-GuideShot -Name "home.png" -Frame (Join-Path $shots $one) }
    Stop-GuestApp
    if ($GuideShots) { Invoke-GuestScript -Script "& '$guestTarget\codelore.exe' agents on '$main' 2>&1 | Out-Null; `$global:LASTEXITCODE = 0" | Out-Null }
    Remove-GuestProjects "cl-main-tree", "cl-main"
    Add-Result -Id "WK1" -Title "A git worktree on Home" -Expect "the backend marks cl-main-tree as a worktree of cl-main; Home lists cl-main with '1 worktree' and no row for the worktree; its search suggests cl-main and not the worktree" `
        -Status $(if ($marked) { "note" } else { "fail" }) -Shots @($rows, $empty, $tree1, $one) -Output ($made.Output + "`n" + $state.Output) `
        -Observed "git worktree add made $tree beside $main; the backend lists the second with worktree_of = the first's id: $([bool]$marked); typing the worktree's own name changed $([math]::Round($none * 100, 1)) percent of the window; read the screenshots: the first Home lists cl-core and cl-main '1 worktree' and no cl-main-tree; the third shows no suggestion for 'cl-main-tree'; the last, typed 'cl-', suggests cl-core and cl-main and not cl-main-tree"
}

# ---------------------------------------------------------------- MW1, many note writers at once
# GitHub issue 36 (fixed in 944c39a0 and 376b7cfd). The MCP bridge looks its project up before every
# tool call (POST /v1/repos), and up to 0.11.0 that lookup took the write lock: behind every submitted
# note, so that with many note writers every call of every agent took seconds (0.11.0 on the host, 64
# writers and 900 notes: a median of 4.15 s). Here a wiki of several hundred waiting notes (40 small
# crates of 10 modules, 440 source files) is made, the app is opened on it, and guest\writer-load.ps1
# runs 32 writers against the app's backend for 40 s, with a reader of the overview beside them.
Test-Case "MW1" "Many note writers at once" "32 writers for 40 s: no call fails with a connection error or a 5xx; the project lookup's median is at most 250 ms and its maximum 2 s; notes are saved; the same backend, and the app does not lose it" {
    $dir = "$guestHome\repos\load-demo"
    $out = "$($script:Vm.GuestDir)\writer-load.json"
    try {
        Stop-GuestApp
        Stop-GuestBackend
        $made = Invoke-GuestScript -TimeoutSec 900 -Script (@'
$ErrorActionPreference = 'Continue'
$dir = '{{DIR}}'
$plain = New-Object System.Text.UTF8Encoding $false
function Write-Text($path, $text) { New-Item -ItemType Directory -Force (Split-Path $path) | Out-Null; [IO.File]::WriteAllText($path, $text, $plain) }
Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
Write-Text (Join-Path $dir 'Cargo.toml') "[workspace]`nresolver = `"2`"`nmembers = [`"crates/*`"]`n"
foreach ($c in 0..39) {
    $crate = 'load-{0:d2}' -f $c
    $folder = Join-Path $dir "crates\$crate"
    Write-Text (Join-Path $folder 'Cargo.toml') "[package]`nname = `"$crate`"`nversion = `"0.1.0`"`nedition = `"2021`"`n"
    $lib = "//! Crate $c of the load test.`n"
    foreach ($m in 0..9) {
        $part = 'part{0:d2}' -f $m
        $lib += "pub mod $part;`n"
        $type = "Counter${c}x$m"
        Write-Text (Join-Path $folder "src\$part.rs") "//! Part $m of crate $c.`n`n/// A counter.`npub struct $type { total: u64 }`n`nimpl $type {`n    pub fn new() -> Self { Self { total: 0 } }`n    pub fn add(&mut self, x: u64) { self.total += x; }`n    pub fn total(&self) -> u64 { self.total }`n}`n"
    }
    Write-Text (Join-Path $folder 'src\lib.rs') $lib
}
"files: $(@(Get-ChildItem (Join-Path $dir 'crates') -Recurse -File -Filter '*.rs').Count)"
Set-Location $dir
& '{{EXE}}' init 2>&1 | Out-Null
"init exit: $LASTEXITCODE"
$said = & '{{EXE}}' update 2>&1 | ForEach-Object { "$_" }
"update exit: $LASTEXITCODE"
$said | Where-Object { $_ -match '^(not explained yet|notes): ' }
Set-Location $env:TEMP
$global:LASTEXITCODE = 0
'@).Replace('{{DIR}}', $dir).Replace('{{EXE}}', "$guestTarget\$($script:CliProgram).exe")
        $waiting = if ($made.Output -match "(?m)^not explained yet: (\d+)") { [int]$Matches[1] } else { 0 }
        if ($made.Output -notmatch "(?m)^update exit: 0" -or $waiting -lt 300) { throw "the load repository was not made with its waiting notes: $($made.Output) $($made.Stderr)" }
        # The app's own backend, and the app on the repository the writers work in: it registers it.
        Start-GuestApp -Arguments $dir, "_HOME"
        Wait-AppPage -TimeoutSec 60
        Hold-For 1.5 -Reason "the page's entrance animation"
        $before = Wait-NewBackend -Not 0 -TimeoutSec 60
        if (-not $before -or $before.Health -ne 200) { throw "the app started no backend that answers" }
        [void](Wait-GuestIdle -BelowPercent 30 -TimeoutSec (60 * $Pace))
        $serves = @(Get-GuestServe)
        $mark = Get-AppLogMark
        Copy-ToGuest -Path (Join-Path $PSScriptRoot "guest\writer-load.ps1") -GuestDirectory $script:Vm.GuestDir
        Invoke-GuestScript -Script "Remove-Item -LiteralPath '$out', '$out.started', '$out.tmp' -Force -ErrorAction SilentlyContinue" | Out-Null
        Start-GuestExe -Exe "C:\Windows\System32\conhost.exe" -Arguments "--headless", $powershell, "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
            "-File", "$($script:Vm.GuestDir)\writer-load.ps1", "-Backend", "$guestHome\AppData\Local\$($script:DataFolder)\backend.json", "-Repo", $dir, "-Out", $out, "-Writers", "32", "-Seconds", "40"
        $running = Wait-Until -What "the writers run" -TimeoutSec 60 -IntervalMs 1000 {
            (Invoke-GuestScript -InProcess -Script "Test-Path -LiteralPath '$out.started'").Output -match 'True'
        }
        if (-not $running) { throw "the writers did not start: $((Invoke-GuestScript -Script "Get-Content -LiteralPath '$out' -ErrorAction SilentlyContinue").Output)" }
        Hold-For 15 -Exact -Reason "MW1: the picture of the app is taken while the writers run"
        $a = Shot "mw1-writers-running"
        $done = Wait-Until -What "the writers are done" -TimeoutSec 600 -IntervalMs 3000 {
            (Invoke-GuestScript -InProcess -Script "Test-Path -LiteralPath '$out'").Output -match 'True'
        }
        if (-not $done) { throw "the writers did not end within ten minutes" }
        $json = (Invoke-GuestScript -Script "Get-Content -LiteralPath '$out' -Raw").Output
        $load = $json | ConvertFrom-Json
        if ($load.error -or -not $load.lookup) { throw "the writers' script failed: $json" }
        Hold-For 5 -Reason "the app reads the notes the writers changed"
        $b = Shot "mw1-writers-over"
        $after = Get-GuestBackendState
        $serves2 = @(Get-GuestServe)
        $probe = Get-Probe "mw1-after" -Quick
        $lines = @(Get-AppLogSince $mark "stopped answering|is not reachable|toast backend|the backend is busy|answers again")
        $lost = @($lines | Where-Object { $_ -match "stopped answering|is not reachable|toast backend" })
        $problems = @()
        if ($load.connection) { $problems += "$($load.connection) calls failed with a connection error" }
        if ($load.server) { $problems += "$($load.server) calls were answered with a 5xx" }
        if ($load.other429) { $problems += "$($load.other429) refusals with 429 were not 'CodeLore is busy'" }
        if ($load.other) { $problems += "$($load.other) calls were refused otherwise" }
        if ($load.faults) { $problems += "a writer's script failed: $($load.faults -join ' | ')" }
        if ($load.lookup.count -eq 0 -or $load.lookup.median -gt 250 -or $load.lookup.max -gt 2000) { $problems += "the project lookup: median $($load.lookup.median) ms (at most 250), maximum $($load.lookup.max) ms (at most 2000)" }
        if ($load.saved -lt 1) { $problems += "no note was saved" }
        if ($serves.Count -ne 1 -or $serves2.Count -ne 1 -or $serves2[0] -ne $serves[0] -or -not $after -or $after.Pid -ne $before.Pid -or $after.Health -ne 200) { $problems += "the backend changed or does not answer: before $($before.Pid) (serve $($serves -join ',')), after $(if ($after) { "$($after.Pid), health $($after.Health)" } else { 'none' }) (serve $($serves2 -join ','))" }
        if ($lost) { $problems += "the app showed a lost backend: $($lost -join ' | ')" }
        if ((Get-App $probe).Count -ne 1) { $problems += "app processes: $((Get-App $probe).Count)" }
        # -PreviousPackage: why the case fails on the previous release, in words.
        $previousNote = if ($PreviousPackage) {
            $against = if ($load.lookup.median -gt 250 -or $load.lookup.max -gt 2000) { "the project lookup before every tool call waited behind the submitted notes (issue 36): a median of $($load.lookup.median) ms against 250 and a maximum of $($load.lookup.max) ms against 2000" } else { "the lookup stayed within its limits (median $($load.lookup.median) ms, maximum $($load.lookup.max) ms), so this case does not catch the bug on this package" }
            "PREVIOUS PACKAGE, a failure is expected: $against. "
        } else { "" }
        Add-Result -Id "MW1" -Title "Many note writers at once" -Expect "no connection error and no 5xx; lookup median at most 250 ms, maximum at most 2 s; at least one note saved; backend $($before.Pid) before and after; no lost backend in the app; a 429 'CodeLore is busy' is allowed" `
            -Status $(if ($problems) { "fail" } else { "pass" }) -Shots @($a, $b) -Output ($json + "`n--- app.log`n" + ($lines -join "`n")).Trim() `
            -Observed "${previousNote}$($load.writers) writers for $($load.seconds) s (all calls answered after $($load.elapsed) s) on $waiting waiting notes; notes saved $($load.saved) ($($load.writes) writes); lookup median/p95/max $($load.lookup.median)/$($load.lookup.p95)/$($load.lookup.max) ms over $($load.lookup.count); overview median/max $($load.overview.median)/$($load.overview.max) ms over $($load.overview.count); 429 'CodeLore is busy': $($load.busy429); $(if ($problems) { $problems -join '; ' } else { 'served throughout' }); read the screenshots: 1 the app on load-demo's wiki map while the writers run, with no 'Backend not reachable' line and no toast about a lost backend; 2 the same page after they ended, drawn, with no banner"
    } finally {
        Stop-GuestApp
        Invoke-GuestScript -Script "Get-CimInstance Win32_Process -ErrorAction SilentlyContinue | Where-Object { `$_.CommandLine -like '*writer-load.ps1*' -and `$_.ProcessId -ne `$PID } | ForEach-Object { Stop-Process -Id `$_.ProcessId -Force -ErrorAction SilentlyContinue }" | Out-Null
        Remove-GuestProjects "load-demo"
    }
}

# ---------------------------------------------------------------- WK2, a worktree inside the repository
# A coding agent keeps a git worktree inside the repository (.claude\worktrees\<task>): the same code a
# second time, which up to 0.11.0 was indexed again and doubled the wiki (8069f60f, c581da91). Files are
# enough to make one, git is not needed: the worktree's .git file names <repo>\.git\worktrees\task, whose
# commondir leads back to <repo>\.git. A skill file beside it must stay listed. The same repository
# without the worktree folder says how many notes there are to be. Command line only.
Test-Case "WK2" "A git worktree inside the repository is not a second copy" "codelore update names nothing under .claude/worktrees, makes as many notes as without the worktree, and still lists .claude/skills/review.md" {
    $base = "$guestHome\repos\wk2"
    try {
        $run = Invoke-GuestScript -TimeoutSec 600 -Script (@'
$ErrorActionPreference = 'Continue'
$plain = New-Object System.Text.UTF8Encoding $false
function Write-Text($path, $text) { New-Item -ItemType Directory -Force (Split-Path $path) | Out-Null; [IO.File]::WriteAllText($path, $text, $plain) }
foreach ($kind in 'with', 'without') {
    $root = "{{BASE}}\$kind\wk-demo"
    Remove-Item -Recurse -Force $root -ErrorAction SilentlyContinue
    $copies = @($root)
    if ($kind -eq 'with') { $copies += Join-Path $root '.claude\worktrees\task' }
    foreach ($copy in $copies) {
        Write-Text (Join-Path $copy 'Cargo.toml') "[package]`nname = `"wk-demo`"`nversion = `"0.1.0`"`n"
        Write-Text (Join-Path $copy 'src\lib.rs') "//! Small helpers.`npub mod math;`n"
        Write-Text (Join-Path $copy 'src\math.rs') "//! Arithmetic.`n`n/// A counter.`npub struct Counter { total: u64 }`n`nimpl Counter {`n    pub fn add(&mut self, x: u64) { self.total += x; }`n    pub fn total(&self) -> u64 { self.total }`n}`n"
        Write-Text (Join-Path $copy '.claude\skills\review.md') "# Review`n`nRead the change twice.`n"
    }
    Write-Text (Join-Path $root '.git\worktrees\task\commondir') "../..`n"
    if ($kind -eq 'with') { Write-Text (Join-Path $root '.claude\worktrees\task\.git') "gitdir: $($root.Replace('\', '/'))/.git/worktrees/task`n" }
    Set-Location $root
    & '{{EXE}}' init 2>&1 | Out-Null
    $init = $LASTEXITCODE
    & '{{EXE}}' update 2>&1 | Out-Null
    $update = $LASTEXITCODE
    $notes = @(Get-Content -LiteralPath (Join-Path $root 'obsidian\.codelore\notes.jsonl') -ErrorAction SilentlyContinue | Where-Object { $_ })
    $named = @($notes | Where-Object { $_ -match '\.claude[/\\]+worktrees' })
    $status = (& '{{EXE}}' status 2>&1 | ForEach-Object { "$_" }) -join "`n"
    $files = if ($status -match 'files indexed: (\d+)') { $Matches[1] } else { '-1' }
    $found = (& '{{EXE}}' search review --json 2>&1 | ForEach-Object { "$_" }) -join "`n"
    "${kind}: init=$init update=$update notes=$($notes.Count) worktree=$($named.Count) files=$files review=$($found.Contains('.claude/skills/review.md'))"
    $named | Select-Object -First 4 | ForEach-Object { "  " + $_.Substring(0, [Math]::Min(240, $_.Length)) }
    Set-Location $env:TEMP
}
$global:LASTEXITCODE = 0
'@).Replace('{{BASE}}', $base).Replace('{{EXE}}', "$guestTarget\$($script:CliProgram).exe")
        $read = {
            param($kind)
            if ($run.Output -match "(?m)^${kind}: init=(-?\d+) update=(-?\d+) notes=(\d+) worktree=(\d+) files=(-?\d+) review=(True|False)") {
                [pscustomobject]@{ Init = [int]$Matches[1]; Update = [int]$Matches[2]; Notes = [int]$Matches[3]; Worktree = [int]$Matches[4]; Files = [int]$Matches[5]; Review = $Matches[6] -eq "True" }
            }
        }
        $with = & $read "with"
        $without = & $read "without"
        if (-not $with -or -not $without) { throw "the guest did not tell what the two syncs made: $($run.Output) $($run.Stderr)" }
        $problems = @()
        if ($with.Init -ne 0 -or $with.Update -ne 0 -or $without.Init -ne 0 -or $without.Update -ne 0) { $problems += "init or update did not exit 0" }
        if ($without.Notes -lt 1) { $problems += "no note was made of the repository without the worktree" }
        if ($with.Worktree) { $problems += "$($with.Worktree) records of notes.jsonl name a path under .claude/worktrees" }
        if ($with.Notes -ne $without.Notes) { $problems += "$($with.Notes) notes with the worktree, $($without.Notes) without" }
        if ($with.Files -ne $without.Files) { $problems += "$($with.Files) files indexed with the worktree, $($without.Files) without" }
        if (-not $with.Review) { $problems += ".claude/skills/review.md is not listed" }
        $previousNote = if ($PreviousPackage) {
            $against = if ($with.Worktree -or $with.Notes -ne $without.Notes) { "the worktree was indexed as a second copy of the code ($($with.Notes) notes against $($without.Notes), $($with.Worktree) records naming .claude/worktrees)" } else { "the worktree was left out, so this case does not catch the bug on this package" }
            "PREVIOUS PACKAGE, a failure is expected: $against. "
        } else { "" }
        Add-Result -Id "WK2" -Title "A git worktree inside the repository is not a second copy" -Expect "notes.jsonl names nothing under .claude/worktrees; as many notes and indexed files as without the worktree folder; .claude/skills/review.md listed" `
            -Status $(if ($problems) { "fail" } else { "pass" }) -Output $run.Output `
            -Observed "${previousNote}with the worktree: $($with.Notes) notes, $($with.Files) files indexed, $($with.Worktree) records under .claude/worktrees, review.md listed: $($with.Review); without it: $($without.Notes) notes, $($without.Files) files; $(if ($problems) { $problems -join '; ' } else { 'left out' })"
    } finally {
        Invoke-GuestScript -Script "Remove-Item -LiteralPath '$base' -Recurse -Force -ErrorAction SilentlyContinue" | Out-Null
    }
}

# 0.8.0: the Claude Code plugin has a Stop hook, `codelore hook stop`, that
# holds Claude to one sync_wiki after a commit of code (briefing.rs,
# cl_core::hook_head). The steps of crates/codelore/tests/hook.rs, in the
# guest with the installed program and real git; no login.
Test-Case "HK1" "The stop hook orders one sync after a commit" "silent while the wiki is up to date; one order to call sync_wiki after a commit of code; silent on the next turn; nothing written in the repository" {
    $install = Install-GuestGit
    if ($install.Output -notmatch "setup exit: 0" -or $install.Output -notmatch "git: git version") { throw "git is not in the guest: $($install.Output)" }
    $dir = "$guestHome\repos\hk-demo"
    $run = Invoke-GuestScript -TimeoutSec 300 -Script (@'
$ErrorActionPreference = 'Continue'
$git = "$env:ProgramFiles\Git\cmd\git.exe"
$dir = '{{DIR}}'
# The hook asks git, which Claude Code's Git Bash has on its PATH.
"git on PATH: $([bool](Get-Command git -ErrorAction SilentlyContinue))"
$env:Path = "$env:ProgramFiles\Git\cmd;$env:Path"
# The hook orders only while auto explaining is on (no file means on), and the
# plugin cases turn it off for the whole pass: on for this case, then as it was.
$switch = Join-Path $env:LOCALAPPDATA 'CodeLore\auto-explain.txt'
$was = if (Test-Path $switch) { Get-Content $switch -Raw } else { $null }
Remove-Item $switch -ErrorAction SilentlyContinue
Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force (Join-Path $dir 'src') | Out-Null
[System.IO.File]::WriteAllText((Join-Path $dir 'Cargo.toml'), "[package]`nname = `"hk-demo`"`n")
[System.IO.File]::WriteAllText((Join-Path $dir 'src\lib.rs'), "//! Demo crate.`npub fn run() {}`n")
function Git { & $git -C $dir -c user.name=Tester -c user.email=tester@example.com @args 2>&1 | Out-Null }
function Turn { ('{"stop_hook_active":false,"permission_mode":"default"}' | & codelore hook stop 2>$null | Out-String).Trim() }
Set-Location $dir
Git init -q -b main; Git add -A; Git commit -q -m first
& codelore update 2>&1 | Out-Null
"sync exit: $LASTEXITCODE"
Git add -A; Git commit -q -m wiki
"up to date: [$(Turn)]"
[System.IO.File]::WriteAllText((Join-Path $dir 'src\lib.rs'), "//! Demo crate.`npub fn run() {}`npub fn more() {}`n")
Git add -A; Git commit -q -m code
"order: " + ((Turn) -replace '\s*\r?\n\s*', ' ')
"next turn: [$(Turn)]"
"changed: [$((& $git -C $dir status --porcelain 2>&1 | Out-String).Trim())]"
if ($null -ne $was) { [System.IO.File]::WriteAllText($switch, $was) }
$global:LASTEXITCODE = 0
'@).Replace('{{DIR}}', $dir)
    Remove-GuestProjects "hk-demo"
    $out = $run.Output
    $order = if ($out -match "(?m)^order: (.*)$") { $Matches[1] } else { "" }
    $ok = $out -match "sync exit: 0" -and $out -match "(?m)^up to date: \[\]" -and $order -match '"decision"\s*:\s*"block"' -and $order -match "sync_wiki" -and $out -match "(?m)^next turn: \[\]" -and $out -match "(?m)^changed: \[\]"
    Add-Result -Id "HK1" -Title "The stop hook orders one sync after a commit" -Expect "nothing printed while up to date; after the commit a JSON answer with decision 'block' that names sync_wiki; nothing on the next turn; git status empty" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Output $out `
        -Observed "a crate in git with its wiki committed: the hook said nothing; after a commit of code it ordered a sync: $([bool]($order -match 'sync_wiki')), as a 'block' decision: $([bool]($order -match '"decision"\s*:\s*"block"')); the turn after it said nothing: $([bool]($out -match '(?m)^next turn: \[\]')); the hook left the repository as it was: $([bool]($out -match '(?m)^changed: \[\]'))"
}

# A note a person wrote by hand about code that is gone is never deleted by the
# sync: all such notes wait in one retire proposal on the Review page, and a
# deletion that is committed deletes a note somebody edited, since git holds it
# (README, "When code is deleted or moved"). The Review page's buttons decide
# it as RV2's do.
Test-Case "ND2" "Notes of deleted code wait as a retire proposal" "after the deletion is committed: the edited note of the deleted file is gone, two hand-written notes wait in one retire proposal on the Review page, and its approval deletes them" {
    $install = Install-GuestGit
    if ($install.Output -notmatch "setup exit: 0" -or $install.Output -notmatch "git: git version") { throw "git is not in the guest: $($install.Output)" }
    $dir = "$guestHome\repos\notes-demo"
    $writer = "`$dir = '$dir'`n" + (Get-FixtureWriter (ConvertFrom-FixtureText $notesDemoText))
    $run = Invoke-GuestScript -TimeoutSec 900 -Script ($writer + "`n" + (Get-NoteOfSource) + (@'
$ErrorActionPreference = 'Continue'
$git = "$env:ProgramFiles\Git\cmd\git.exe"
function Git { & $git -C $dir -c user.name=Tester -c user.email=tester@example.com @args 2>&1 | Out-Null }
Set-Location $dir
& '{{EXE}}' init 2>&1 | Out-Null
& '{{EXE}}' update 2>&1 | Out-Null
$t = [string][char]96
function Hand($title, $body) { "---`ntags: [notes]`n---`n`n# $title`n`n> Mine.`n`n$body`n" }
$notes = Join-Path $dir 'obsidian\06-Notes'
New-Item -ItemType Directory -Force $notes | Out-Null
[IO.File]::WriteAllText((Join-Path $notes 'Old Service.md'), (Hand 'Old Service' "## Source`n`n- ${t}legacy/service.cfg${t}`n`nIt also reads ${t}legacy/util.cfg${t}."))
[IO.File]::WriteAllText((Join-Path $notes 'Text Only.md'), (Hand 'Text Only' "The helpers live in ${t}legacy/util.cfg${t}."))
[IO.File]::WriteAllText((Join-Path $notes 'Glossary.md'), (Hand 'Glossary' "A ${t}tick${t} is the smallest step."))
$beta = Get-NoteOf 'src/beta.rs'
$gamma = Get-NoteOf 'src/gamma.rs'
"beta note: $(if ($beta) { $beta.FullName.Substring($dir.Length + 1) } else { 'none' })"
"gamma note: $(if ($gamma) { $gamma.FullName.Substring($dir.Length + 1) } else { 'none' })"
if ($gamma) { Add-Content -LiteralPath $gamma.FullName -Value "`nA line a person wrote by hand.`n" }
& '{{EXE}}' update 2>&1 | Out-Null
Git init -q -b main
Git add -A
Git commit -q -m 'code, wiki and notes'
Remove-Item (Join-Path $dir 'src\beta.rs'), (Join-Path $dir 'src\gamma.rs'), (Join-Path $dir 'legacy\service.cfg'), (Join-Path $dir 'legacy\util.cfg')
& '{{EXE}}' update 2>&1 | Out-Null
"uncommitted: beta note $(if ($beta) { Test-Path -LiteralPath $beta.FullName } else { 'n/a' }), gamma note $(if ($gamma) { Test-Path -LiteralPath $gamma.FullName } else { 'n/a' }), proposals $(@(& '{{EXE}}' proposals 2>&1).Count)"
Git add -A
Git commit -q -m 'retire the old code'
$out = & '{{EXE}}' update 2>&1 | ForEach-Object { "$_" }
"update exit: $LASTEXITCODE"
$out | Select-Object -First 12 | ForEach-Object { "update says: $_" }
"beta note: $(if ($beta) { Test-Path -LiteralPath $beta.FullName } else { 'n/a' })"
"gamma note (edited): $(if ($gamma) { Test-Path -LiteralPath $gamma.FullName } else { 'n/a' })"
foreach ($name in 'Old Service', 'Text Only', 'Glossary') { "hand note ${name}: $(Test-Path -LiteralPath (Join-Path $notes ($name + '.md')))" }
& '{{EXE}}' proposals 2>&1 | ForEach-Object { "proposal: $_" }
$global:LASTEXITCODE = 0
'@).Replace('{{EXE}}', "$guestTarget\codelore.exe"))
    $found = $run.Output -match "beta note: (?!none)" -and $run.Output -match "gamma note: (?!none)"
    $waits = $run.Output -match "(?m)^proposal: .*\[Pending\].*gone"
    $syncOk = $found -and $run.Output -match "(?m)^beta note: False" -and $run.Output -match "(?m)^gamma note \(edited\): False" -and
        $run.Output -match "hand note Old Service: True" -and $run.Output -match "hand note Text Only: True" -and $run.Output -match "hand note Glossary: True" -and $waits
    # The Review page, as RV2 reaches it: the app opens on it, and the page's own button decides.
    Stop-GuestApp
    Start-GuestApp -Arguments $dir, "review:"
    Wait-AppPage -TimeoutSec 20
    Hold-For 1.5 -Reason "the page's entrance animation"
    $info = Get-GuestWindowInfo "codelore-app"
    $page = Shot "retire-proposal"
    $x, $y = Get-LayoutPoint -Info $info -Name "approve"
    Send-RestedClick -X $x -Y $y; Wait-ScreenSettled -TimeoutSec 8
    $done = Shot "retire-approved"
    $after = Invoke-GuestScript -Script ('foreach ($name in ''Old Service'', ''Text Only'', ''Glossary'') { "after approval ${name}: $(Test-Path -LiteralPath (Join-Path ''{{DIR}}\obsidian\06-Notes'' ($name + ''.md'')))" }'.Replace('{{DIR}}', $dir))
    $decided = $after.Output -match "after approval Old Service: False" -and $after.Output -match "after approval Text Only: False" -and $after.Output -match "after approval Glossary: True"
    Stop-GuestApp
    Remove-GuestProjects "notes-demo"
    Add-Result -Id "ND2" -Title "Notes of deleted code wait as a retire proposal" -Expect "edited note of the committed deletion gone; two hand-written notes wait in one retire proposal; its approval deletes them and leaves the Glossary" `
        -Status $(if ($syncOk -and $decided) { "pass" } elseif (-not $found) { "error" } else { "fail" }) -Shots @($page, $done) -Output ($run.Output + "`n" + $after.Output) `
        -Observed "$(($run.Output -split "`n" | Where-Object { $_ -match '^(uncommitted|beta note|gamma note|hand note|proposal)' } | ForEach-Object { $_.Trim() }) -join '; '); after the Review page's first button: $(($after.Output -split "`n" | ForEach-Object { $_.Trim() } | Where-Object { $_ }) -join '; '); read the screenshots: the first is the Review page with one proposal 'Notes about code that is gone' listing Old Service and Text Only with their gone files, the button 'Delete 2 notes'; the second the page after it"
}


# ---------------------------------------------------------------- NV1, PV4 and PV5, with git (0.9.0)
# After ND2, as WK1 and ND2 are: they need git, which the guest has none of until here (or until
# the plugin cases' CC0). Run alone they install it themselves (Confirm-GuestGit). None opens a
# window but NV1's last step, so none is in $NoGpuCases; they need no graphics card either.

# A wiki written by a newer CodeLore (PR #22). 0.9.0 reads the kinds `suite` and `workflow`, and a
# line of a kind it does not know is left out of what it shows, not an error: the app opens the
# wiki without a banner, and anything that would write the wiki's records is refused with a 400
# that says so and names the newer version. The refusal is an expected answer, not a failure of the
# program: it must not be an Error line (ER9 holds every Error line of the pass against
# $ExpectedReports, so it is its own proof that no report was sent).
Test-Case "NV1" "A wiki written by a newer CodeLore" "suite and workflow notes open without an error; a note of an unknown kind is left out; a sync, an approval and a rejection are refused with the 'newer CodeLore' words; git stays clean; no Error line" {
    Confirm-GuestGit
    if (-not (Get-GuestBackendState | Where-Object { $_.Health -eq 200 })) { Start-GuestBackendOutside | Out-Null }
    $dir = "$guestHome\repos\nv-demo"
    $made = Invoke-GuestScript -TimeoutSec 900 -Script ((Get-PvGuestScript) + (@'
Initialize-PvRepo '{{DIR}}'
Write-Text '{{DIR}}\.github\workflows\ci.yml' "name: ci`non: [push]`njobs:`n  test:`n    runs-on: ubuntu-latest`n    steps:`n      - uses: actions/checkout@v4`n      - run: cargo test`n"
Write-Text '{{DIR}}\tests\math.rs' "use calc::math::double;`n`n#[test]`nfn doubles() { assert_eq!(double(2), 4); }`n"
Invoke-Cli '{{DIR}}' @('update') | Out-Null
$jsonl = '{{DIR}}\obsidian\.codelore\notes.jsonl'
$kinds = @([regex]::Matches([IO.File]::ReadAllText($jsonl), '"kind":"([a-z_]+)"') | ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique)
"kinds written: $($kinds -join ', ')"
# One proposal waits before the wiki is made unreadable.
Add-PvProposal '{{DIR}}' 'vmnewer' -Sync | Out-Null
Invoke-Cli '{{DIR}}' @('proposals') | ForEach-Object { 'proposal: ' + $_ }
Invoke-Git '{{DIR}}' @('init', '-q', '-b', 'main')
Invoke-Git '{{DIR}}' @('add', '-A')
Invoke-Git '{{DIR}}' @('commit', '-q', '-m', 'code and wiki')
# What a newer CodeLore wrote: a copy of the first line with a new id and a kind this version does not know.
$text = [IO.File]::ReadAllText($jsonl)
$first = ($text -split "`n")[0].TrimEnd("`r")
$future = ([regex]'"id":"').Replace($first, '"id":"future-', 1)
$future = ([regex]'"kind":"').Replace($future, '"kind":"future_', 1)
"future line differs: $($future -ne $first)"
[IO.File]::AppendAllText($jsonl, $future + "`n", $plain)
Invoke-Git '{{DIR}}' @('add', '-A')
Invoke-Git '{{DIR}}' @('commit', '-q', '-m', 'a note of a newer kind')
'built'
'@).Replace('{{DIR}}', $dir))
    if ($made.Output -notmatch "built") { throw "the demo repository could not be made: $($made.Output) $($made.Stderr)" }
    $proposalId = if ($made.Output -match "(?m)^proposal: (\S+) \[Pending\]") { $Matches[1] } else { "" }
    $api = Invoke-GuestBackendScript -TimeoutSec 600 -Script (@'
$dir = '{{DIR}}'
$id = (Invoke-Backend POST '/v1/repos' @{ path = $dir } | ConvertFrom-Json).id
"repo: $id"
$notes = Invoke-Backend GET "/v1/repos/$id/notes"
"notes read: $(-not ($notes -like 'HTTP error*'))"
$list = @($notes | ConvertFrom-Json)
"notes listed: $($list.Count)"
"future note listed: $(@($list | Where-Object { $_.id -like 'future-*' }).Count -gt 0)"
"home listed: $(@($list | Where-Object { $_.path -eq '_HOME.md' }).Count -gt 0)"
$sync = (Invoke-Backend POST "/v1/repos/$id/update" $null 600) -replace '\s+', ' '
"sync: $sync"
if ('{{PROPOSAL}}') {
    # The route reads an optional JSON body (the notes to keep); a POST without one goes out from
    # Windows PowerShell as a form and is refused with 415 before the wiki is read. The app sends
    # {} for a proposal that deletes nothing.
    "approve: " + ((Invoke-Backend POST "/v1/repos/$id/proposals/{{PROPOSAL}}/approve" @{}) -replace '\s+', ' ')
    "reject: " + ((Invoke-Backend POST "/v1/repos/$id/proposals/{{PROPOSAL}}/reject") -replace '\s+', ' ')
}
$global:LASTEXITCODE = 0
'@).Replace('{{DIR}}', $dir).Replace('{{PROPOSAL}}', $proposalId)
    $cli = Invoke-GuestScript -TimeoutSec 300 -Script (@'
$git = "$env:ProgramFiles\Git\cmd\git.exe"
Set-Location '{{DIR}}'
$said = @(& '{{EXE}}' update 2>&1 | ForEach-Object { "$_" })
"cli sync exit: $LASTEXITCODE"
"cli sync says: $(($said -join ' ') -replace '\s+', ' ')"
"git status: [$((& $git -C '{{DIR}}' status --porcelain 2>&1 | Out-String).Trim())]"
$global:LASTEXITCODE = 0
'@).Replace('{{DIR}}', $dir).Replace('{{EXE}}', "$guestTarget\codelore.exe")
    # The window on the same wiki: the page draws, the log holds no "unknown variant" and no Error line.
    Stop-GuestApp
    Start-GuestApp -Arguments $dir, "_HOME"
    Wait-AppPage -TimeoutSec 20
    Hold-For 1.5 -Reason "the page's entrance animation"
    $page = Shot "newer-wiki-home"
    $mark = Get-AppLogMark
    Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
    Send-Text "sync wiki"; Wait-ScreenSettled -TimeoutSec 2
    Send-Keys "enter"; Wait-ScreenSettled -TimeoutSec 8
    $refused = Shot "newer-wiki-sync-refused"
    # What the user sees (the API's answer, the command line's, the banner) says "line N cannot be read
    # by this version of CodeLore ... newer CodeLore" and never quotes serde. serde's "unknown variant"
    # goes only to a Warn line of the log that begins with those words ("notes.jsonl line N cannot be
    # read by this version of CodeLore: <reason>"); that line is the expected answer. A line at Error,
    # or "unknown variant" without those words (the kind's error let through bare), is the defect.
    $isBad = { param($text) $text -match " ERROR " -or ($text -match "unknown variant" -and $text -notmatch "cannot be read by this version of CodeLore") }
    $bad = @(Get-AppLogSince $mark "unknown variant| ERROR " | Where-Object { & $isBad $_ })
    $everything = @(Get-AppLogSince 0 "unknown variant" | Where-Object { & $isBad $_ })
    Stop-GuestApp
    Remove-GuestProjects "nv-demo"
    $line = { param($key) if (($api.Output + "`n" + $cli.Output + "`n" + $made.Output) -match "(?m)^${key}: (.*)$") { $Matches[1].Trim() } else { "" } }
    $words = "cannot be read by this version of CodeLore"
    $reads = (& $line "notes read") -eq "True" -and (& $line "home listed") -eq "True" -and (& $line "future note listed") -eq "False"
    $syncRefused = (& $line "sync") -match $words -and (& $line "sync") -match "newer CodeLore"
    $decideRefused = (& $line "approve") -match $words -and (& $line "reject") -match $words
    $cliRefused = (& $line "cli sync exit") -ne "0" -and (& $line "cli sync says") -match $words
    $clean = (& $line "git status") -eq "[]"
    $kinds = & $line "kinds written"
    # No answer to the user carries the "invalid data: " prefix or serde's words any more. The command
    # line's answer is its last line, "error: ..."; the Warn lines before it are its log, where the raw
    # cause belongs (see $isBad above).
    $cliAnswer = if ((& $line "cli sync says") -match ".*(?:^| )(error: .*)$") { $Matches[1] } else { "" }
    $leaks = @(@(($api.Output -split "`n") | Where-Object { $_ -match "^(sync|approve|reject):" }) + $cliAnswer | Where-Object { $_ -match "invalid data|unknown variant" })
    $ok = $reads -and $leaks.Count -eq 0 -and $syncRefused -and $proposalId -and $decideRefused -and $cliRefused -and $clean -and $bad.Count -eq 0 -and $everything.Count -eq 0 -and (& $line "future line differs") -eq "True"
    Add-Result -Id "NV1" -Title "A wiki written by a newer CodeLore" -Expect "the wiki reads without the future note; sync, approval and rejection are refused with the newer-version words and without 'invalid data' or 'unknown variant'; git clean; no Error and no bare 'unknown variant' in the app's log" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($page, $refused) -Output ($made.Output + "`n" + $api.Output + "`n" + $cli.Output + "`n" + ($bad -join "`n")) `
        -Observed "kinds in the wiki this version wrote: $kinds$(if ($kinds -notmatch 'suite|workflow') { ' (neither suite nor workflow: the demo has a workflow file and a test file, so read the notes list)' }); a line of kind future_* appended and committed; the backend lists the notes without it and with _HOME: $reads; its sync: '$((& $line 'sync'))'; approving and rejecting the waiting proposal ($proposalId): refused with the words $decideRefused; the command line's sync exit $(& $line 'cli sync exit'): refused $cliRefused; git status after: $(& $line 'git status'); the app on the wiki: page drawn, lines at Error or with 'unknown variant' outside the newer-version refusal in its log: $($bad.Count) since the palette's 'sync wiki', $($everything.Count) in all; read the screenshots: the first is Home with no red banner, the second what the palette's sync wiki showed (a refusal or nothing, no banner about a variant)"
}

# `auto` review's order in the session-start briefing: while a proposal waits that nobody holds,
# the briefing orders the agent `codelore:proposal-reviewer`; not when all are held, not in a linked
# worktree, not under ask or all. The hook reads the vault's files itself; the backend is asked only
# to hold a proposal (the call the reviewing agent's tool makes).
Test-Case "PV4" "The session-start order for the proposal reviewer" "under auto with an unheld proposal the briefing orders codelore:proposal-reviewer; none when every proposal is held, in a linked worktree, or under ask and all" {
    Confirm-GuestGit
    if (-not (Get-GuestBackendState | Where-Object { $_.Health -eq 200 })) { Start-GuestBackendOutside | Out-Null }
    $dir = "$guestHome\repos\pv-hook"
    $tree = "$guestHome\repos\pv-hook-tree"
    $before = Get-GuestSetting "proposal-review.txt"
    try {
        $run = Invoke-GuestScript -TimeoutSec 900 -Script ($backendPrelude + "`n" + (Get-PvGuestScript) + "`n" + (@'
$dir = '{{DIR}}'
$tree = '{{TREE}}'
$modeFile = Join-Path $env:LOCALAPPDATA 'CodeLore\proposal-review.txt'
function Set-Mode([string]$mode) { New-Item -ItemType Directory -Force (Split-Path $modeFile) | Out-Null; [IO.File]::WriteAllText($modeFile, $mode) }
function Test-Order([string]$where) {
    Push-Location $where
    try { $text = (('{"source":"startup"}' | & $exe hook session-start) -join ' ') -replace '\s+', ' ' } finally { Pop-Location }
    [bool]($text -match 'codelore:proposal-reviewer')
}
Remove-Item -Recurse -Force $tree -ErrorAction SilentlyContinue
Initialize-PvRepo $dir
Invoke-Git $dir @('init', '-q', '-b', 'main')
Invoke-Git $dir @('add', '-A')
Invoke-Git $dir @('commit', '-q', '-m', 'code and wiki')
Set-Mode 'auto'
Add-PvProposal $dir 'vmreview' -Sync | Out-Null
$id = (Invoke-Backend POST '/v1/repos' @{ path = $dir } | ConvertFrom-Json).id
$pending = @((Invoke-Backend GET "/v1/repos/$id/proposals" | ConvertFrom-Json) | Where-Object { $_.status -eq 'pending' })
"pending: $($pending.Count)"
"order with an unheld proposal: $(Test-Order $dir)"
foreach ($proposal in $pending) { [void](Invoke-Backend POST "/v1/repos/$id/proposals/$($proposal.id)/review" @{ decision = 'hold'; by = 'vm-test reviewer'; reason = 'held for the order test' }) }
"order when every proposal is held: $(Test-Order $dir)"
# A change after the hold queues a proposal nobody has held (or replaces the held one).
Add-PvProposal $dir 'vmreview2' -Sync | Out-Null
$again = @((Invoke-Backend GET "/v1/repos/$id/proposals" | ConvertFrom-Json) | Where-Object { $_.status -eq 'pending' -and -not $_.held })
"unheld after a new change: $($again.Count)"
"order after a new change: $(Test-Order $dir)"
# A linked worktree of the repository: the vault committed in it, the same pending proposals.
Invoke-Git $dir @('add', '-A')
Invoke-Git $dir @('commit', '-q', '-m', 'second state')
Invoke-Git $dir @('worktree', 'add', '-q', '-b', 'tree', $tree)
"worktree holds the wiki: $(Test-Path (Join-Path $tree 'obsidian\.codelore\notes.jsonl'))"
"worktree holds a proposal file: $(@(Get-ChildItem (Join-Path $tree 'obsidian\.codelore\proposals') -Filter '*.json' -ErrorAction SilentlyContinue).Count -gt 0)"
"order in the main checkout: $(Test-Order $dir)"
"order in a linked worktree: $(Test-Order $tree)"
foreach ($mode in 'ask', 'all') { Set-Mode $mode; "order under ${mode}: $(Test-Order $dir)" }
$global:LASTEXITCODE = 0
'@).Replace('{{DIR}}', $dir).Replace('{{TREE}}', $tree))
    } finally {
        Set-GuestSetting "proposal-review.txt" $before
    }
    Remove-GuestProjects "pv-hook", "pv-hook-tree"
    $line = { param($key) if ($run.Output -match "(?m)^${key}: (.*)$") { $Matches[1].Trim() } else { "" } }
    $meaningful = (& $line "order in the main checkout") -eq "True" -and (& $line "worktree holds a proposal file") -eq "True"
    $ok = (& $line "pending") -match "^[1-9]" -and (& $line "order with an unheld proposal") -eq "True" -and (& $line "order when every proposal is held") -eq "False" -and
        (& $line "order in a linked worktree") -eq "False" -and (& $line "order under ask") -eq "False" -and (& $line "order under all") -eq "False"
    Add-Result -Id "PV4" -Title "The session-start order for the proposal reviewer" -Expect "ordered under auto with an unheld proposal; not when all are held, not in a worktree, not under ask or all" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Output $run.Output `
        -Observed "under auto, with $(& $line 'pending') pending: an order for codelore:proposal-reviewer with one unheld: $(& $line 'order with an unheld proposal'); after the backend held it: $(& $line 'order when every proposal is held'); after a new change, $(& $line 'unheld after a new change') unheld, order: $(& $line 'order after a new change'); in the main checkout again $(& $line 'order in the main checkout') and in a linked worktree $(& $line 'order in a linked worktree')$(if (-not $meaningful) { ' (the worktree check proves little: the main checkout had no order to leave out, or the worktree holds no proposal file)' } else { ' (the worktree holds the proposal file, so the silence is the hook''s, not an empty vault)' }); under ask $(& $line 'order under ask'), under all $(& $line 'order under all')"
}

# The command line's side of the review modes: `codelore approve <id> --keep <note>` on a retire
# proposal keeps that note and deletes the others, and `codelore update` under all approves what it
# queues and says so.
Test-Case "PV5" "The command line: approve --keep, and update under all" "approve --keep keeps the named note and deletes the other; update with the mode all prints 'Approved N proposals (approve everything is on).' and leaves none waiting" {
    Confirm-GuestGit
    $dir = "$guestHome\repos\pv-cli"
    $dirAll = "$guestHome\repos\pv-cli-all"
    $before = Get-GuestSetting "proposal-review.txt"
    try {
        Set-GuestSetting "proposal-review.txt" "(none)"
        $run = Invoke-GuestScript -TimeoutSec 900 -Script ((Get-PvGuestScript) + (@'
Initialize-PvRepo '{{DIR}}' -Retire
$lines = @(Invoke-Cli '{{DIR}}' @('proposals'))
$lines | ForEach-Object { 'proposal: ' + $_ }
$retire = ($lines | Where-Object { $_ -match '\[Pending\].*gone' } | Select-Object -First 1)
$id = if ($retire -match '^(\S+) ') { $Matches[1] } else { '' }
"retire id: $id"
"notes before: Old Service $(Test-Path '{{DIR}}\obsidian\06-Notes\Old Service.md'), Text Only $(Test-Path '{{DIR}}\obsidian\06-Notes\Text Only.md')"
if ($id) { Invoke-Cli '{{DIR}}' @('approve', $id, '--keep', '06-Notes/Text Only.md') | ForEach-Object { 'approve says: ' + $_ } }
"Old Service kept: $(Test-Path '{{DIR}}\obsidian\06-Notes\Old Service.md')"
"Text Only kept: $(Test-Path '{{DIR}}\obsidian\06-Notes\Text Only.md')"
"waiting after: $(@(Invoke-Cli '{{DIR}}' @('proposals') | Where-Object { $_ -match '\[Pending\]' }).Count)"
# Approve everything: the next sync approves what it queues, and says how many.
New-Item -ItemType Directory -Force (Join-Path $env:LOCALAPPDATA 'CodeLore') | Out-Null
[IO.File]::WriteAllText((Join-Path $env:LOCALAPPDATA 'CodeLore\proposal-review.txt'), 'all')
Initialize-PvRepo '{{DIRALL}}'
$update = @(Add-PvProposal '{{DIRALL}}' 'vmcli' -Sync)
$update | ForEach-Object { 'update says: ' + $_ }
"approved line: $(@($update | Where-Object { $_ -match 'Approved \d+ proposals? \(approve everything is on\)' }).Count)"
"waiting under all: $(@(Invoke-Cli '{{DIRALL}}' @('proposals') | Where-Object { $_ -match '\[Pending\]' }).Count)"
"note carries the new text: $((Get-Content (Get-ChildItem '{{DIRALL}}\obsidian' -Recurse -Filter 'Math Module.md' | Select-Object -First 1).FullName -Raw) -match 'for the vmcli')"
'done'
'@).Replace('{{DIR}}', $dir).Replace('{{DIRALL}}', $dirAll))
    } finally {
        Set-GuestSetting "proposal-review.txt" $before
        Invoke-GuestScript -Script "Remove-Item -Recurse -Force '$dir', '$dirAll' -ErrorAction SilentlyContinue" | Out-Null
    }
    $line = { param($key) if ($run.Output -match "(?m)^${key}: (.*)$") { $Matches[1].Trim() } else { "" } }
    $kept = (& $line "Old Service kept") -eq "False" -and (& $line "Text Only kept") -eq "True" -and (& $line "waiting after") -eq "0"
    $all = [int](& $line "approved line") -ge 1 -and (& $line "waiting under all") -eq "0" -and (& $line "note carries the new text") -eq "True"
    Add-Result -Id "PV5" -Title "The command line: approve --keep, and update under all" -Expect "the kept note stays and the other is deleted; update under all says it approved and leaves none waiting" `
        -Status $(if ($kept -and $all) { "pass" } else { "fail" }) -Output $run.Output `
        -Observed "retire proposal '$(& $line 'retire id')': after 'codelore approve <id> --keep 06-Notes/Text Only.md' Old Service kept: $(& $line 'Old Service kept'), Text Only kept: $(& $line 'Text Only kept'), proposals waiting: $(& $line 'waiting after'); with the mode all, a hand-edited note and a changed file synced by 'codelore update': a line 'Approved N proposals (approve everything is on).': $(& $line 'approved line'), waiting after: $(& $line 'waiting under all'), the note carries the new text: $(& $line 'note carries the new text')"
}

# ---------------------------------------------------------------- 0.9.1: the fixes of 0.9.0, and the cases owed since 0.8
# Cases VM1, SK1, SS1, SC1 (and the check added to DV1) each fail on a 0.9.0 package and pass on
# 0.9.1: they use only what 0.9.0 has (the command line, the MCP tools, the app's views) besides the
# behaviour that was fixed. TN1, CN1, PF1 to PF3, KY1 and FC1 were owed by earlier releases (ROADMAP,
# "P5 Notes about tests", "P5 Notes about CI", and the findings of PR #21 that no case saw). They sit
# here, after the cases that install git (WK1 to NV1), because VM1 needs git; none of the others does.
#
# What each case needs from the others (an -Only list keeps these): the install and the first start
# (C1, C5, E1; with -Hardened also S1, SX, S3 before them), D2 for the wiki of cl-core ($noteName,
# $guestRepo), E3 so that cl-core is the registered repository; the rest build their own repository
# in the guest, and the first of them that runs also brings git and the backend.
#   VM1  C1 C5          (the package; git is installed by the case)
#   SK1  C1 C5
#   SS1  C1 C5 D2
#   SC1  C1 C5
#   TN1, CN1, PF1, PF2, SN1  C1 C5 (a repository of their own: mathlib, made by the first that runs)
#   PF3, KY1, FC1       C1 C5 D2
#   GS11 to GS13        C1 C5, with -GuideShots
# 0.10.0, the bugs that got out of 0.9.1 and the efficiency mode: each builds what it needs (SC2 and SY1,
# SY2 a repository of their own, EF1 to EF3 start the app on Home of the guest's copy of cl-core, which
# needs no wiki), so the install is all they stand on:
#   SC2, SC3, SY1, SY2, EF1, EF2, EF3   C1 C5  (with -Hardened S1 C1 C5 S3 D1)
# And one that two -Only lists of the 0.10.0 run got wrong: TR3 compares with the window H1 hid.
#   TR3  H1

# ---------------------------------------------------------------- host helpers for pictures
# The share of a region's sampled pixels that differ clearly from the region's commonest colour:
# how much is drawn in it. A region that went blank has none. -Region is left, top, width, height
# in the screenshot's pixels.
function Get-RegionInk {
    param([Parameter(Mandatory)][string]$Path, [Parameter(Mandatory)][int[]]$Region)
    Add-Type -AssemblyName System.Drawing
    $bitmap = New-Object System.Drawing.Bitmap $Path
    try {
        $x0 = [math]::Max(0, $Region[0]); $y0 = [math]::Max(0, $Region[1])
        $x1 = [math]::Min($bitmap.Width, $Region[0] + $Region[2]); $y1 = [math]::Min($bitmap.Height, $Region[1] + $Region[3])
        $counts = @{}
        $represent = @{}
        $samples = New-Object System.Collections.Generic.List[System.Drawing.Color]
        for ($y = $y0; $y -lt $y1; $y += 3) {
            for ($x = $x0; $x -lt $x1; $x += 3) {
                $pixel = $bitmap.GetPixel($x, $y)
                $key = (($pixel.R -shr 4) * 256) + (($pixel.G -shr 4) * 16) + ($pixel.B -shr 4)
                $counts[$key] = 1 + [int]$counts[$key]
                if (-not $represent.ContainsKey($key)) { $represent[$key] = $pixel }
                $samples.Add($pixel)
            }
        }
        if ($samples.Count -eq 0) { return 0 }
        $commonest = ($counts.GetEnumerator() | Sort-Object Value -Descending | Select-Object -First 1).Key
        $base = $represent[$commonest]
        $ink = 0
        foreach ($pixel in $samples) {
            if ([math]::Abs($pixel.R - $base.R) + [math]::Abs($pixel.G - $base.G) + [math]::Abs($pixel.B - $base.B) -gt 60) { $ink += 1 }
        }
        $ink / $samples.Count
    } finally {
        $bitmap.Dispose()
    }
}

# The box of what differs between two screenshots in a region (left, top, width, height): left,
# top, right and bottom of the pixels that differ clearly, or $null when none does. With -Band, only
# the first -Band rows from the topmost row that differs count: the topmost thing that changed (a
# card at the top of a pane) without what changed below it.
function Get-ChangedBounds {
    param([Parameter(Mandatory)][string]$A, [Parameter(Mandatory)][string]$B, [Parameter(Mandatory)][int[]]$Region, [int]$Band = 0)
    Add-Type -AssemblyName System.Drawing
    $first = New-Object System.Drawing.Bitmap $A
    $second = New-Object System.Drawing.Bitmap $B
    try {
        $x0 = [math]::Max(0, $Region[0]); $y0 = [math]::Max(0, $Region[1])
        $x1 = [math]::Min([math]::Min($first.Width, $second.Width), $Region[0] + $Region[2])
        $y1 = [math]::Min([math]::Min($first.Height, $second.Height), $Region[1] + $Region[3])
        $differs = {
            param($x, $y)
            $p = $first.GetPixel($x, $y); $q = $second.GetPixel($x, $y)
            [math]::Abs($p.R - $q.R) + [math]::Abs($p.G - $q.G) + [math]::Abs($p.B - $q.B) -gt 60
        }
        $top = -1
        for ($y = $y0; $y -lt $y1 -and $top -lt 0; $y += 3) {
            for ($x = $x0; $x -lt $x1; $x += 3) { if (& $differs $x $y) { $top = $y; break } }
        }
        if ($top -lt 0) { return $null }
        $limit = if ($Band -gt 0) { [math]::Min($y1, $top + $Band) } else { $y1 }
        $left = $x1; $right = -1; $bottom = $top
        for ($y = $top; $y -lt $limit; $y += 3) {
            for ($x = $x0; $x -lt $x1; $x += 3) {
                if (& $differs $x $y) {
                    if ($x -lt $left) { $left = $x }
                    if ($x -gt $right) { $right = $x }
                    $bottom = $y
                }
            }
        }
        [pscustomobject]@{ Left = $left; Top = $top; Right = $right; Bottom = $bottom; Width = $right - $left; Height = $bottom - $top }
    } finally {
        $first.Dispose()
        $second.Dispose()
    }
}

# How far the help text of each lit switch of a Settings page reaches. A lit switch is found by its
# track (a run of blue pixels about 34 px wide, where the card's right edge is); the help text is
# what stands under the label of that row, left of the track. Returns, for each switch, where its
# label and help start and end (in the app's own pixels) and the Extent of the help: how wide its
# longest line is. Before 0.9.1 a row's name and help sat in a column fixed at 240 px; since then
# they take what the control leaves. -Info is the window as Get-GuestWindowInfo gives it.
function Get-SwitchHelpExtent {
    param([Parameter(Mandatory)][string]$Path, [Parameter(Mandatory)]$Info)
    Add-Type -AssemblyName System.Drawing
    $s = $Info.Scale
    $bitmap = New-Object System.Drawing.Bitmap $Path
    try {
        # The tracks are in the right part of the card, which is 760 px wide at most.
        $xFrom = $Info.Left + [int](500 * $s)
        $xTo = [math]::Min($bitmap.Width - 1, $Info.Left + [int]([math]::Min($Info.Width / $s - 8, 1100) * $s))
        $yFrom = $Info.Top + [int](50 * $s)
        $yTo = [math]::Min($bitmap.Height - 1, $Info.Top + $Info.Height - 1)
        $rows = @()
        for ($y = $yFrom; $y -le $yTo; $y += 2) {
            $run = 0; $best = 0; $bestStart = 0; $start = 0
            for ($x = $xFrom; $x -le $xTo; $x += 2) {
                $p = $bitmap.GetPixel($x, $y)
                if ($p.B -gt 130 -and ($p.B - $p.R) -gt 70 -and ($p.B - $p.G) -gt 25) {
                    if ($run -eq 0) { $start = $x }
                    $run += 1
                    if ($run -gt $best) { $best = $run; $bestStart = $start }
                } else { $run = 0 }
            }
            if ($best * 2 -ge [int](24 * $s) -and $best * 2 -le [int](46 * $s)) { $rows += [pscustomobject]@{ Y = $y; Start = $bestStart } }
        }
        # Rows that follow each other are one switch.
        $found = @()
        $group = @()
        foreach ($row in $rows) {
            if ($group.Count -and $row.Y - $group[-1].Y -gt 4) { $found += , @($group); $group = @() }
            $group += $row
        }
        if ($group.Count) { $found += , @($group) }
        $isText = {
            param($p, $bg)
            [math]::Abs($p.R - $bg.R) + [math]::Abs($p.G - $bg.G) + [math]::Abs($p.B - $bg.B) -gt 90
        }
        foreach ($rowsOfSwitch in $found) {
            $height = $rowsOfSwitch.Count * 2
            if ($height -lt [int](8 * $s) -or $height -gt [int](20 * $s)) { continue }
            $yc = [int](($rowsOfSwitch[0].Y + $rowsOfSwitch[-1].Y) / 2)
            $trackLeft = ($rowsOfSwitch | Measure-Object Start -Minimum).Minimum
            $bg = $bitmap.GetPixel($trackLeft - [int](8 * $s), $yc)
            $limitX = $trackLeft - [int](12 * $s)
            $labelLeft = $null
            for ($x = $Info.Left + [int](284 * $s); $x -lt $limitX -and $null -eq $labelLeft; $x++) {
                for ($y = $yc - [int](9 * $s); $y -le $yc + [int](9 * $s); $y++) {
                    if (& $isText $bitmap.GetPixel($x, $y) $bg) { $labelLeft = $x; break }
                }
            }
            if ($null -eq $labelLeft) { continue }
            $helpRight = $null
            for ($x = $limitX; $x -gt $labelLeft -and $null -eq $helpRight; $x--) {
                for ($y = $yc + [int](14 * $s); $y -le $yc + [int](62 * $s); $y++) {
                    if ($y -ge $bitmap.Height) { break }
                    if (& $isText $bitmap.GetPixel($x, $y) $bg) { $helpRight = $x; break }
                }
            }
            if ($null -eq $helpRight) { continue }
            [pscustomobject]@{
                SwitchY = $yc - $Info.Top; TrackLeft = [int](($trackLeft - $Info.Left) / $s)
                TextLeft = [int](($labelLeft - $Info.Left) / $s); HelpRight = [int](($helpRight - $Info.Left) / $s)
                Extent = [int](($helpRight - $labelLeft) / $s)
            }
        }
    } finally {
        $bitmap.Dispose()
    }
}

# ---------------------------------------------------------------- VM1, the wiki's metadata under git readers
# 0.9.0 saved notes.jsonl, registry.json and manifest.json in place. git maps a file over 32 KB to
# hash it, and Windows refuses to cut a mapped file short: a note's submit failed with "os error
# 1224" while a `git status` ran (Sentry CODEWIKI-M), and the failure left the note's file changed
# and its record not, so that the note looked edited by hand and every later write of it waited for
# the owner as a proposal (fixes 837d646 and bc9d7b7: the files are written whole under another name
# and put in place, and a submit that cannot save its record puts the note back). The case makes a
# repository whose wiki has 200 module notes (notes.jsonl about 150 KB), commits it to git, runs a
# loop of `git status` in a process of its own, has 12 bridges submit 6 notes each at the same time
# and read the brief and submit again, and holds a mapped view of the three files across one more
# submit. Needs git (it installs it), the backend and the bridge; no window.
Test-Case "VM1" "Wiki metadata while git reads it" "12 bridges submit 72 notes at once under a loop of git status and one more with the three files mapped: no 'os error 1224', no 'Not saved', every note saved and saved again, no proposal queued, no draft file left" {
    Confirm-GuestGit
    Initialize-GuestBackend
    Copy-ToGuest -Path (Join-Path $PSScriptRoot "guest\mcp-flood.ps1") -GuestDirectory $script:Vm.GuestDir
    Copy-ToGuest -Path (Join-Path $PSScriptRoot "guest\mcp-tool.ps1") -GuestDirectory $script:Vm.GuestDir
    $dir = "$guestHome\repos\vm-vault"
    $out = "$guestHome\repos\vm-vault-out"
    try {
        $made = Invoke-GuestScript -TimeoutSec 1200 -Script ((Get-PvGuestScript) + (@'
$dir = '{{DIR}}'
$out = '{{OUT}}'
Remove-Item -Recurse -Force $dir, $out -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $out | Out-Null
Write-Text (Join-Path $dir 'Cargo.toml') "[package]`nname = `"vm-vault`"`nversion = `"0.1.0`"`nedition = `"2021`"`n"
$lib = New-Object System.Text.StringBuilder
[void]$lib.Append("//! A crate of many small modules, so that its wiki has many notes.`n")
foreach ($n in 1..200) {
    $name = 'm{0:d3}' -f $n
    [void]$lib.Append("pub mod $name;`n")
    Write-Text (Join-Path $dir "src\$name.rs") ("//! Module $n of the crate.`n`n/// Adds $n to a number.`npub fn add_$n(x: u64) -> u64 { x + $n }`n`n/// Multiplies a number by $n.`npub fn mul_$n(x: u64) -> u64 { x * $n }`n")
}
Write-Text (Join-Path $dir 'src\lib.rs') $lib.ToString()
Invoke-Cli $dir @('init') | Out-Null
Invoke-Cli $dir @('update') | Out-Null
$vault = Join-Path $dir 'obsidian'
$notes = @(Get-ChildItem $vault -Recurse -File -Filter '* Module.md')
"module notes: $($notes.Count)"
"notes.jsonl bytes: $((Get-Item (Join-Path $vault '.codelore\notes.jsonl')).Length)"
# The wiki is committed, so that a git status has to read its files when they change.
Invoke-Git $dir @('init', '-q', '-b', 'main')
Invoke-Git $dir @('add', '-A')
Invoke-Git $dir @('commit', '-q', '-m', 'code and wiki')
$paths = @($notes | Sort-Object Name | ForEach-Object { $_.FullName.Substring($vault.Length + 1).Replace('\', '/') })
foreach ($w in 0..11) { Set-Content -LiteralPath (Join-Path $out "list$w.txt") @($paths[($w * 6)..($w * 6 + 5)]) }
Set-Content -LiteralPath (Join-Path $out 'list-map.txt') @($paths[100])
'built'
'@).Replace('{{DIR}}', $dir).Replace('{{OUT}}', $out))
        if ($made.Output -notmatch "built") { throw "the vault repository could not be made: $($made.Output) $($made.Stderr)" }
        $moduleNotes = if ($made.Output -match "module notes: (\d+)") { [int]$Matches[1] } else { 0 }
        $bytes = if ($made.Output -match "notes\.jsonl bytes: (\d+)") { [int64]$Matches[1] } else { 0 }
        if ($moduleNotes -lt 150 -or $bytes -le 32768) {
            Add-Result -Id "VM1" -Title "Wiki metadata while git reads it" -Expect "a wiki of at least 150 notes whose notes.jsonl is over 32 KB" -Status fail -Output $made.Output `
                -Observed "the fixture is too small to be a test: $moduleNotes module notes, notes.jsonl $bytes bytes"
            return
        }
        $run = Invoke-GuestScript -TimeoutSec 1800 -Script (@'
$dir = '{{DIR}}'
$out = '{{OUT}}'
$mcp = '{{MCP}}'
$tools = '{{TOOLS}}'
$flood = Join-Path $tools 'mcp-flood.ps1'
$vault = Join-Path $dir 'obsidian'
function Quote($path) { '"' + $path + '"' }
$stop = Join-Path $out 'stop.txt'
Remove-Item $stop, (Join-Path $out 'gitloop.txt') -ErrorAction SilentlyContinue
$logs = Join-Path $env:LOCALAPPDATA 'CodeLore\logs'
function Count-1224 { @(Get-ChildItem $logs -Filter '*.log' -ErrorAction SilentlyContinue | ForEach-Object { Select-String -Path $_.FullName -Pattern 'os error 1224' -SimpleMatch -ErrorAction SilentlyContinue }).Count }
$before1224 = Count-1224
# A loop of git status in a process of its own, from before the first submit to after the last.
$loop = Join-Path $out 'gitloop.ps1'
Set-Content -LiteralPath $loop @(
    'param($Dir, $Stop, $Log)',
    '$git = "$env:ProgramFiles\Git\cmd\git.exe"',
    '$runs = 0; $failed = 0',
    'while (-not (Test-Path -LiteralPath $Stop)) { $text = & $git -C $Dir status --porcelain 2>&1; $runs += 1; if ($LASTEXITCODE -ne 0) { $failed += 1 } }',
    'Set-Content -LiteralPath $Log "runs=$runs failed=$failed"'
)
$reader = Start-Process powershell.exe -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', (Quote $loop), '-Dir', (Quote $dir), '-Stop', (Quote $stop), '-Log', (Quote (Join-Path $out 'gitloop.txt'))) -WindowStyle Hidden -PassThru
Start-Sleep -Milliseconds 1500
$workers = @(foreach ($w in 0..11) {
    $spec = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', (Quote $flood), '-Mcp', (Quote $mcp), '-Repo', (Quote $dir), '-List', (Quote (Join-Path $out "list$w.txt")), '-Tag', "w$w", '-Again')
    Start-Process powershell.exe -ArgumentList $spec -WindowStyle Hidden -PassThru -RedirectStandardOutput (Join-Path $out "w$w.txt") -RedirectStandardError (Join-Path $out "w$w.err")
})
$workers | Wait-Process -Timeout 900 -ErrorAction SilentlyContinue
"workers still running: $(@($workers | Where-Object { -not $_.HasExited }).Count)"
foreach ($worker in $workers) { if (-not $worker.HasExited) { $worker.Kill() } }
# One more submit while the three files are mapped, as git maps one.
$streams = @(); $maps = @(); $views = @()
try {
    foreach ($name in 'manifest.json', 'notes.jsonl', 'registry.json') {
        $stream = New-Object System.IO.FileStream((Join-Path $vault ".codelore\$name"), [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, ([System.IO.FileShare]'ReadWrite, Delete'))
        $streams += $stream
        $map = [System.IO.MemoryMappedFiles.MemoryMappedFile]::CreateFromFile($stream, [NullString]::Value, 0, [System.IO.MemoryMappedFiles.MemoryMappedFileAccess]::Read, [System.IO.HandleInheritability]::None, $true)
        $maps += $map
        $view = $map.CreateViewAccessor(0, 0, [System.IO.MemoryMappedFiles.MemoryMappedFileAccess]::Read)
        [void]$view.ReadByte(0)
        $views += $view
    }
    "mapped files: $($views.Count)"
    if ($views.Count -ne 3) { throw "only $($views.Count) of 3 files are mapped" }
    $spec = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', (Quote $flood), '-Mcp', (Quote $mcp), '-Repo', (Quote $dir), '-List', (Quote (Join-Path $out 'list-map.txt')), '-Tag', 'map', '-Again')
    $mapped = Start-Process powershell.exe -ArgumentList $spec -WindowStyle Hidden -PassThru -RedirectStandardOutput (Join-Path $out 'map.txt') -RedirectStandardError (Join-Path $out 'map.err')
    [void]$mapped.WaitForExit(300000)
} catch {
    "mapping failed: $($_.Exception.Message)"
} finally {
    foreach ($item in @($views) + @($maps) + @($streams)) { try { $item.Dispose() } catch { } }
}
# The same note again with nothing mapped: a submit that failed under the map must not have left the note
# looking edited by hand (its next write would then wait for the owner as a proposal).
$after = Start-Process powershell.exe -ArgumentList @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', (Quote $flood), '-Mcp', (Quote $mcp), '-Repo', (Quote $dir), '-List', (Quote (Join-Path $out 'list-map.txt')), '-Tag', 'after', '-Again') -WindowStyle Hidden -PassThru -RedirectStandardOutput (Join-Path $out 'after.txt') -RedirectStandardError (Join-Path $out 'after.err')
[void]$after.WaitForExit(300000)
New-Item -ItemType File -Force $stop | Out-Null
[void]$reader.WaitForExit(60000)
if (-not $reader.HasExited) { $reader.Kill() }
$loopText = if (Test-Path (Join-Path $out 'gitloop.txt')) { (Get-Content (Join-Path $out 'gitloop.txt') -Raw).Trim() } else { 'runs=0 failed=0' }
"git status loop: $loopText"
foreach ($file in Get-ChildItem $out -Filter '*.txt' | Where-Object { $_.Name -match '^w\d+\.txt$' }) {
    Get-Content -LiteralPath $file.FullName | ForEach-Object { "worker: $_" }
}
if (Test-Path (Join-Path $out 'map.txt')) { Get-Content -LiteralPath (Join-Path $out 'map.txt') | ForEach-Object { "mapped: $_" } }
if (Test-Path (Join-Path $out 'after.txt')) { Get-Content -LiteralPath (Join-Path $out 'after.txt') | ForEach-Object { "after: $_" } }
foreach ($file in Get-ChildItem $out -Filter '*.err' | Where-Object { (Get-Item $_.FullName).Length -gt 0 }) {
    "worker stderr: $($file.Name): $((Get-Content -LiteralPath $file.FullName -TotalCount 2) -join ' | ')"
}
"log lines about the error 1224, new: $((Count-1224) - $before1224)"
$left = @(Get-ChildItem (Join-Path $vault '.codelore') -Recurse -Force -File | Where-Object { $_.Name -match '\.(draft|tmp)$' })
"draft files left: $($left.Count)$(if ($left.Count) { ' (' + (($left | ForEach-Object Name) -join ', ') + ')' })"
"files in .codelore: $((Get-ChildItem (Join-Path $vault '.codelore') -File -Force | ForEach-Object Name) -join ', ')"
$proposals = (& powershell.exe -NoProfile -ExecutionPolicy Bypass -File $(Join-Path $tools 'mcp-tool.ps1') -Mcp $mcp -Repo $dir -Tool get_proposals 2>&1 | ForEach-Object { "$_" }) -join ' '
"get_proposals: $($proposals -replace '\s+', ' ')"
$global:LASTEXITCODE = 0
'@).Replace('{{DIR}}', $dir).Replace('{{OUT}}', $out).Replace('{{MCP}}', "$guestTarget\codelore-mcp.exe").Replace('{{TOOLS}}', $script:Vm.GuestDir)
        $text = $run.Output
        $lines = @($text -split "`r?`n" | Where-Object { $_.Trim() })
        $submits = @($lines | Where-Object { $_ -match '^worker: submit: ' })
        $saved = @($submits | Where-Object { $_ -match '=> Saved ' })
        $again = @($lines | Where-Object { $_ -match '^worker: resubmit: ' })
        $againSaved = @($again | Where-Object { $_ -match '=> Saved ' })
        $mappedLines = @($lines | Where-Object { $_ -match '^mapped: (submit|resubmit): ' })
        $mappedSaved = @($mappedLines | Where-Object { $_ -match '=> Saved ' })
        $afterLines = @($lines | Where-Object { $_ -match '^after: (submit|resubmit): ' })
        $afterSaved = @($afterLines | Where-Object { $_ -match '=> Saved ' })
        $notSaved = @($lines | Where-Object { $_ -match '^(worker|mapped|after): (submit|resubmit|brief): ' -and $_ -notmatch '=> Saved ' })
        $line = { param($key) if ($text -match "(?m)^${key}: (.*)$") { $Matches[1].Trim() } else { "" } }
        $logged = [int]("0" + ((& $line "log lines about the error 1224, new") -replace '^(\d+).*', '$1'))
        $has1224 = @($lines | Where-Object { $_ -match '^(worker|mapped|after)' -and $_ -match '1224' }).Count -gt 0 -or $logged -gt 0
        $refused = @($lines | Where-Object { $_ -match 'Not saved' })
        $drafts = [int]("0" + ((& $line "draft files left") -replace '^(\d+).*', '$1'))
        $proposalsWait = (& $line "get_proposals") -notmatch '^No proposal waits'
        $loopRuns = if ((& $line "git status loop") -match 'runs=(\d+)') { [int]$Matches[1] } else { 0 }
        $mapped = (& $line "mapped files") -eq "3"
        # The rig itself failed when the files were not mapped, the mapped submit did not run, or get_proposals could not be asked:
        # then the case has tested nothing of what it claims, whatever the build does.
        $proposalsText = & $line "get_proposals"
        $rigFaults = @()
        if (-not $mapped) { $rigFaults += "the three files were not mapped ($(if ((& $line 'mapping failed')) { & $line 'mapping failed' } else { 'no mapped files line' }))" }
        if ($mapped -and $mappedLines.Count -lt 1) { $rigFaults += "the submit with the files mapped answered nothing (the bridge in the 'mapped' step gave no submit line)" }
        if ($proposalsText -match 'mcp-tool\.ps1|Exception|^tool error|^$') { $rigFaults += "get_proposals could not be asked: '$proposalsText'" }
        $ok = $submits.Count -ge 72 -and $saved.Count -eq $submits.Count -and $again.Count -eq $saved.Count -and $againSaved.Count -eq $again.Count -and
            $mappedLines.Count -ge 2 -and $mappedSaved.Count -eq $mappedLines.Count -and $afterLines.Count -ge 2 -and $afterSaved.Count -eq $afterLines.Count -and
            $notSaved.Count -eq 0 -and -not $has1224 -and $refused.Count -eq 0 -and $drafts -eq 0 -and -not $proposalsWait -and $loopRuns -ge 10 -and $mapped
        Add-Result -Id "VM1" -Title "Wiki metadata while git reads it" -Expect "every submit and every submit again answers Saved; no os error 1224 anywhere; no proposal; no draft file left" `
            -Status $(if ($ok -and -not $rigFaults) { "pass" } else { "fail" }) -Output $text `
            -Observed "$(if ($rigFaults) { 'RIG FAULT, the case did not test the build: ' + ($rigFaults -join '; ') + '. ' })a wiki of $moduleNotes module notes, notes.jsonl $bytes bytes, committed to git; a loop of git status ran $loopRuns times in its own process; submits answered Saved: $($saved.Count) of $($submits.Count) (72 asked: 12 bridges, 6 notes each), submits again: $($againSaved.Count) of $($again.Count); with the three files mapped across one more note: $($mappedSaved.Count) of $($mappedLines.Count) answers Saved (mapped: $mapped), the same note again with nothing mapped: $($afterSaved.Count) of $($afterLines.Count) Saved; lines that did not answer Saved: $($notSaved.Count)$(if ($notSaved.Count) { ' (first: ' + $notSaved[0] + ')' }); '1224' in a worker's answer or a new log line: $has1224; get_proposals: '$(& $line 'get_proposals')'; draft files left: $drafts; workers still running at the end: $(& $line 'workers still running')"
    } finally {
        Remove-GuestProjects "vm-vault"
        Invoke-GuestScript -Script "Remove-Item -Recurse -Force '$out' -ErrorAction SilentlyContinue" | Out-Null
    }
}

# ---------------------------------------------------------------- SK1, a search of every kind lists notes
# 0.9.0 read one pool of candidates for notes, symbols and files together; a symbol's text is short
# and a note's long, so the symbols won on both rankings and filled the pool: a search for a word
# that 70 symbols and 3 notes have listed no note at all, in the command line, in search_codebase
# and in the toolbar's suggestions (fix 678d0f6: each kind is ranked alone and the places dealt out
# in turns, two notes, two symbols, one file of every five).
Test-Case "SK1" "A search of every kind lists notes" "'codelore search quartz' and search_codebase with no kind list at least one note among their first 10 hits, though 70 symbols carry the word" {
    Initialize-GuestBackend
    Copy-ToGuest -Path (Join-Path $PSScriptRoot "guest\mcp-tool.ps1") -GuestDirectory $script:Vm.GuestDir
    $dir = "$guestHome\repos\sk-demo"
    $arguments = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes('{"query":"quartz","limit":10}'))
    try {
        $run = Invoke-GuestScript -TimeoutSec 900 -Script ((Get-PvGuestScript) + (@'
$dir = '{{DIR}}'
Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
Write-Text (Join-Path $dir 'Cargo.toml') "[package]`nname = `"sk-demo`"`nversion = `"0.1.0`"`nedition = `"2021`"`ndescription = `"Demo crate`"`n"
Write-Text (Join-Path $dir 'src\lib.rs') "//! Demo crate.`npub mod probes;`npub mod quartz;`npub mod quartz_cutter;`npub mod quartz_polish;`n"
$probes = New-Object System.Text.StringBuilder
[void]$probes.Append("//! Probes of the quartz kit.`n")
foreach ($n in 1..70) { [void]$probes.Append("`n/// Probe $n of the quartz kit.`npub fn quartz_probe_$n() {}`n") }
Write-Text (Join-Path $dir 'src\probes.rs') $probes.ToString()
Write-Text (Join-Path $dir 'src\quartz.rs') "//! Quartz, the stone this crate is about.`n`n/// How hard quartz is.`npub fn hardness() -> u32 { 7 }`n"
Write-Text (Join-Path $dir 'src\quartz_cutter.rs') "//! Cutting quartz.`n`n/// The angle a quartz cutter holds.`npub fn angle() -> u32 { 45 }`n"
Write-Text (Join-Path $dir 'src\quartz_polish.rs') "//! Polishing quartz.`n`n/// The grit used to polish quartz.`npub fn grit() -> u32 { 800 }`n"
Invoke-Cli $dir @('init') | Out-Null
Invoke-Cli $dir @('update') | Out-Null
Push-Location $dir
$json = (& '{{EXE}}' --json search quartz --limit 10 2>&1 | ForEach-Object { "$_" }) -join "`n"
"cli exit: $LASTEXITCODE"
Pop-Location
$kinds = @([regex]::Matches($json, '"kind"\s*:\s*"(\w+)"') | ForEach-Object { $_.Groups[1].Value } | Select-Object -First 10)
"cli kinds: $($kinds -join ',')"
$tool = (& powershell.exe -NoProfile -ExecutionPolicy Bypass -File '{{TOOLS}}\mcp-tool.ps1' -Mcp '{{MCP}}' -Repo $dir -Tool search_codebase -Arguments '{{ARGS}}' 2>&1 | ForEach-Object { "$_" }) -join "`n"
$kinds = @([regex]::Matches($tool, '"kind"\s*:\s*"(\w+)"') | ForEach-Object { $_.Groups[1].Value } | Select-Object -First 10)
"mcp kinds: $($kinds -join ',')"
"mcp error: $(if ($tool -match '^tool error') { $tool } else { '' })"
$symbols = @(Select-String -Path (Join-Path $dir 'src\probes.rs') -Pattern 'pub fn quartz_probe_' -SimpleMatch).Count
"symbols with the word: $symbols"
$global:LASTEXITCODE = 0
'@).Replace('{{DIR}}', $dir).Replace('{{EXE}}', "$guestTarget\codelore.exe").Replace('{{MCP}}', "$guestTarget\codelore-mcp.exe").Replace('{{TOOLS}}', $script:Vm.GuestDir).Replace('{{ARGS}}', $arguments))
        $line = { param($key) if ($run.Output -match "(?m)^${key}: (.*)$") { $Matches[1].Trim() } else { "" } }
        $cli = @((& $line "cli kinds") -split ',' | Where-Object { $_ })
        $mcpKinds = @((& $line "mcp kinds") -split ',' | Where-Object { $_ })
        $symbols = [int]("0" + (& $line "symbols with the word"))
        $ok = $symbols -ge 60 -and ($cli -contains "note") -and ($mcpKinds -contains "note")
        Add-Result -Id "SK1" -Title "A search of every kind lists notes" -Expect "at least one note among the first 10 hits of 'codelore search quartz' and of search_codebase without a kind" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Output $run.Output `
            -Observed "$symbols symbols named for the word and 3 notes with it in their title; the command line's first $($cli.Count) hits by kind: $($cli -join ', '); search_codebase's first $($mcpKinds.Count): $($mcpKinds -join ', ')$(if (& $line 'mcp error') { '; the tool said: ' + (& $line 'mcp error') })"
    } finally {
        Remove-GuestProjects "sk-demo"
    }
}

# ---------------------------------------------------------------- SS1, a setting's help uses the room
# Until 0.9.0 the name and help of a settings row sat in a column fixed at 240 px: a switch row
# wrapped its help into five to eight lines beside empty room. Fix 60f3b32: the text takes what the
# control leaves (240 px at least), a switch sits flush right, in a narrow pane the control moves
# under the text, and Proposal review keeps in its help only what holds for every mode while a line
# under the select tells what the chosen mode does. The app shows no row geometry, so the script
# finds each lit switch in the picture by its track (blue, about 34 px wide) and measures how far
# the help text under its label reaches: more than 290 px where it was 240 at most. The caption is
# found by what differs between the page with the mode Ask me and with Auto review: before 0.9.1
# only the select's own text, a box about as high as the select; with the caption, the lines under
# it, and what stands below them moves. The window is 992 px wide and as wide as the screen allows
# up to 1400 (a screen of 1024 px has no wider window: the two then differ in nothing).
Test-Case "SS1" "A setting's help uses the room its control leaves" "in a narrow and in a wide window the help under a lit switch's label reaches over 290 px from it, and the Proposal review select has a caption under it that changes with its mode" {
    $kept = @{}
    foreach ($name in "agents-facts.txt", "agents-open.txt", "agents-close.txt", "proposal-review.txt", "auto-explain.txt") { $kept[$name] = Get-GuestSetting $name }
    $backdropBefore = Get-GuestSetting "backdrop.txt" prefs
    $themeBefore = Get-GuestSetting "theme.txt" prefs
    $taken = @()
    try {
        Set-GuestSetting "backdrop.txt" "off" prefs
        Set-GuestSetting "theme.txt" "(none)" prefs
        foreach ($name in "agents-facts.txt", "agents-open.txt", "agents-close.txt", "proposal-review.txt", "auto-explain.txt") { Set-GuestSetting $name "(none)" }
        $sizes = @()
        $measured = @()
        $wideSkipped = $false
        foreach ($case in @(@{ Name = "narrow"; Wide = $false }, @{ Name = "wide"; Wide = $true })) {
            Stop-GuestApp
            Start-GuestApp -Arguments $guestRepo, "settings:repositories"
            Wait-AppPage -TimeoutSec 15
            Hold-For 1.5 -Reason "the page's entrance animation"
            $screen = (Get-GuestWindowInfo "codelore-app").Screen
            $width = if ($case.Wide) { [math]::Max(992, [math]::Min(1400, $screen.Width - 32)) } else { 992 }
            # A screen of 1024 px has no window wider than the narrow one: the second picture would be
            # the first again (0.11.0, the pass without a card, pictures 162 and 163).
            if ($case.Wide -and $width -le 992) {
                $sizes += "wide window not tried: the screen is $($screen.Width) px wide, no wider than the narrow window allows"
                $wideSkipped = $true
                $width = 992
                continue
            }
            $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width $width -Height 688
            if (-not $info) { throw "the app has no window" }
            Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + [int]($info.Height / 2))
            Wait-ScreenSettled -TimeoutSec 1
            Send-Scroll -30; Wait-ScreenSettled -TimeoutSec 3
            Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + 17)
            Wait-ScreenSettled -TimeoutSec 2
            $shot = Shot "settings-room-$($case.Name)"; $taken += $shot
            $switches = @(Get-SwitchHelpExtent -Path (Join-Path $shots $shot) -Info $info)
            $widest = if ($switches) { ($switches | Measure-Object Extent -Maximum).Maximum } else { 0 }
            $sizes += "$($case.Name) window $width px: $($switches.Count) lit switches found$(if ($switches) { ', help reaching ' + (($switches | ForEach-Object { "$($_.Extent) px (label at $($_.TextLeft), switch at $($_.TrackLeft))" }) -join '; ') })"
            $measured += [pscustomobject]@{ Name = $case.Name; Widest = $widest; Count = $switches.Count }
        }
        # The select's caption: the page with each mode, scrolled the way PV1 scrolls it.
        $modes = @()
        foreach ($mode in @(@{ Name = "ask"; File = "(none)" }, @{ Name = "auto"; File = "auto" })) {
            Set-GuestSetting "proposal-review.txt" $mode.File
            Stop-GuestApp
            Start-GuestApp -Arguments $guestRepo, "settings:repositories"
            Wait-AppPage -TimeoutSec 15
            Hold-For 1.5 -Reason "the page's entrance animation"
            $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width $width -Height 688
            Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + [int]($info.Height / 2))
            Wait-ScreenSettled -TimeoutSec 1
            Send-Scroll (-$settingsNotches); Wait-ScreenSettled -TimeoutSec 3
            Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + 17)
            Wait-ScreenSettled -TimeoutSec 2
            $shot = Shot "proposal-review-mode-$($mode.Name)"; $taken += $shot
            $modes += $shot
        }
        $page = @(($info.Left + [int](280 * $info.Scale)), ($info.Top + [int](40 * $info.Scale)), [int](($info.Width - 300) * $info.Scale), [int](($info.Height - 40) * $info.Scale))
        $bounds = Get-ChangedBounds -A (Join-Path $shots $modes[0]) -B (Join-Path $shots $modes[1]) -Region $page
        $caption = $bounds -and $bounds.Height -ge [int](70 * $info.Scale)
        $room = $measured.Count -gt 0 -and @($measured | Where-Object { $_.Count -gt 0 -and $_.Widest -ge 290 }).Count -eq $measured.Count
        $none = @($measured | Where-Object { $_.Count -eq 0 })
        Add-Result -Id "SS1" -Title "A setting's help uses the room its control leaves" -Expect "the help text under a lit switch's label reaches over 290 px in both windows (240 at most before 0.9.1); the pages of Ask me and Auto review differ over more than the select's own box" `
            -Status $(if (-not ($room -and $caption)) { "fail" } elseif ($wideSkipped) { "note" } else { "pass" }) -Shots $taken `
            -Observed "$($sizes -join '; '); Proposal review, Ask me against Auto review at $width px: the changed box is $(if ($bounds) { "$($bounds.Width) x $($bounds.Height) px (a caption and what moves below it: 70 px or more high)" } else { 'empty' })$(if ($none) { '; a window in which no lit switch was found: ' + (($none | ForEach-Object Name) -join ', ') + ', read its picture' }); read the screenshots: the first two are Settings > Repositories scrolled to its end at 992 px and at the wide width: in the cards 'Agents and the project list' and 'Agents and edits' the help under each switch's label runs wide, in two or three lines, with the switch at the right edge of the card, never a narrow column of five to eight lines; the last two are the same page scrolled to Proposal review with the mode Ask me and Auto review: the select reads Ask me, then Auto review, with a caption under it ('Every proposal waits for you.' in the first, 'When a session with the CodeLore plugin starts, a reviewer agent approves what it can check ...' in the second) and the help above it holding only what is true for every mode"
    } finally {
        Stop-GuestApp
        foreach ($name in $kept.Keys) { Set-GuestSetting $name $kept[$name] }
        Set-GuestSetting "backdrop.txt" $backdropBefore prefs
        Set-GuestSetting "theme.txt" $themeBefore prefs
    }
}

# ---------------------------------------------------------------- SC1, a large TypeScript repository is scanned in time
# 4,000 files that import one barrel took 570 s to scan on 0.9.0 and about 1.3 s after the fix of
# the resolver's glob search (PR #21 and its follow-up: a glob index instead of a search for each
# import). The case makes $ScanFiles source files in folders of 50 (each importing two lower
# ones), a barrel src/index.ts that re-exports them all, and a quarter as many tests that import the
# barrel, and times `codelore update` from a wiki that does not exist yet. With
# $ScanBudgetSeconds 0 the time is only recorded (a note); above 0 it is the limit.
#
# SC4 is the same repository, larger, judged by memory. Every test reaches every file through the
# barrel, and up to 0.10.0 the map of tests kept a path for each test and file: 418 MB at 4,000
# files, 1.6 GB at 8,000, 5.5 GB at 16,000 (measured on the host), where the fixed build takes
# 114 MB at 8,000. The peak is the larger of the process's peak working set and peak private bytes,
# read every 100 ms while it runs.
function Invoke-ScanSizeCase {
    param(
        [Parameter(Mandatory)][string]$Id,
        [Parameter(Mandatory)][string]$Title,
        [Parameter(Mandatory)][int]$Files,
        [int]$BudgetSeconds = 0,
        [int]$BudgetMb = 0
    )
    $dir = "$guestHome\repos\scan-demo"
    try {
        $run = Invoke-GuestScript -TimeoutSec 3000 -Script ((Get-PvGuestScript) + (@'
$dir = '{{DIR}}'
$count = {{COUNT}}
Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force (Join-Path $dir 'src'), (Join-Path $dir 'tests') | Out-Null
Write-Text (Join-Path $dir 'package.json') "{ `"name`": `"scan-demo`", `"version`": `"1.0.0`", `"private`": true }`n"
Write-Text (Join-Path $dir 'tsconfig.json') "{ `"compilerOptions`": { `"target`": `"es2020`", `"module`": `"commonjs`", `"strict`": true } }`n"
function Rel($k) { 'd{0:d3}/m{1:d5}' -f [int][math]::Floor($k / 50), $k }
$barrel = New-Object System.Text.StringBuilder
$clock = [System.Diagnostics.Stopwatch]::StartNew()
for ($i = 0; $i -lt $count; $i++) {
    $imports = ''
    $body = "  return $i;"
    if ($i -ge 2) {
        $a = ($i * 13 + 1) % $i; $b = ($i * 29 + 5) % $i
        if ($b -eq $a) { $b = ($a + 1) % $i }
        $imports = "import { f$a } from `"../$(Rel $a)`";`nimport { f$b } from `"../$(Rel $b)`";`n`n"
        $body = "  return f$a(x) + f$b(x) + $i;"
    }
    $folder = Join-Path (Join-Path $dir 'src') ('d{0:d3}' -f [int][math]::Floor($i / 50))
    New-Item -ItemType Directory -Force $folder | Out-Null
    $file = Join-Path $folder ('m{0:d5}.ts' -f $i)
    [IO.File]::WriteAllText($file, "${imports}export function f$i(x: number): number {`n$body`n}`n", $plain)
    [void]$barrel.Append("export * from `"./$(Rel $i)`";`n")
}
[IO.File]::WriteAllText((Join-Path $dir 'src\index.ts'), $barrel.ToString(), $plain)
for ($t = 0; $t -lt [int][math]::Floor($count / 4); $t++) {
    $k = ($t * 4) % $count
    [IO.File]::WriteAllText((Join-Path $dir ('tests\t{0:d4}.test.ts' -f $t)), "import { f$k } from `"../src/index`";`n`ndescribe(`"t$t`", () => {`n  it(`"calls f$k`", () => {`n    expect(f$k(1)).toBeGreaterThan(0);`n  });`n});`n", $plain)
}
"files written: $(@(Get-ChildItem $dir -Recurse -File -Filter '*.ts').Count) in $([math]::Round($clock.Elapsed.TotalSeconds, 1)) s"
Invoke-Cli $dir @('init') | Out-Null
"init exit: $LASTEXITCODE"
$start = New-Object System.Diagnostics.ProcessStartInfo '{{EXE}}', 'update'
$start.WorkingDirectory = $dir
$start.UseShellExecute = $false
$start.CreateNoWindow = $true
$start.RedirectStandardOutput = $true
$start.RedirectStandardError = $true
$clock = [System.Diagnostics.Stopwatch]::StartNew()
$update = [System.Diagnostics.Process]::Start($start)
$said = $update.StandardOutput.ReadToEndAsync()
$warned = $update.StandardError.ReadToEndAsync()
$peak = 0
while (-not $update.WaitForExit(100)) {
    try {
        $update.Refresh()
        $peak = [Math]::Max($peak, [Math]::Max($update.PeakWorkingSet64, $update.PeakPagedMemorySize64))
    } catch { }
}
$seconds = [math]::Round($clock.Elapsed.TotalSeconds, 1)
"update exit: $($update.ExitCode)"
"update seconds: $seconds"
"update peak MB: $([int]($peak / 1MB))"
"notes: $(@(Get-ChildItem (Join-Path $dir 'obsidian') -Recurse -File -Filter '*.md' -ErrorAction SilentlyContinue).Count)"
$global:LASTEXITCODE = 0
'@).Replace('{{DIR}}', $dir).Replace('{{COUNT}}', "$Files").Replace('{{EXE}}', "$guestTarget\$($script:CliProgram).exe"))
        $line = { param($key) if ($run.Output -match "(?m)^${key}: (.*)$") { $Matches[1].Trim() } else { "" } }
        $seconds = if ((& $line "update seconds") -match '^[\d\.]+$') { [double](& $line "update seconds") } else { -1 }
        $peak = if ((& $line "update peak MB") -match '^\d+$') { [int](& $line "update peak MB") } else { -1 }
        $exit = & $line "update exit"
        $late = $BudgetSeconds -gt 0 -and $seconds -gt $BudgetSeconds
        # A peak that was not read fails a case that has a limit for it.
        $heavy = $BudgetMb -gt 0 -and ($peak -le 0 -or $peak -gt $BudgetMb)
        $status = if ($seconds -lt 0 -or $exit -ne "0" -or $late -or $heavy) { "fail" } elseif ($BudgetSeconds -gt 0 -or $BudgetMb -gt 0) { "pass" } else { "note" }
        $limits = @(@($(if ($BudgetSeconds -gt 0) { "within $BudgetSeconds s" }), $(if ($BudgetMb -gt 0) { "in at most $BudgetMb MB of memory" })) | Where-Object { $_ }) -join " and "
        # -PreviousPackage: the previous release is expected to fail this case, and the reader must see why
        # at once: the measured peak against the budget, in words (0.10.0: 1.6 GB at 8,000 files).
        $previousNote = if ($PreviousPackage) {
            $against = if ($BudgetMb -le 0) { "no memory budget is set" } elseif ($peak -le 0) { "the peak was not read, so it fails the budget of $BudgetMb MB" } elseif ($peak -gt $BudgetMb) { "$peak MB against the budget of $BudgetMb MB: $($peak - $BudgetMb) MB OVER it, the bug of the previous release (the test map grew with tests times files)" } else { "$peak MB against the budget of $BudgetMb MB: WITHIN it, so this case does not catch the bug on this package" }
            "PREVIOUS PACKAGE, a failure is expected: $against. "
        } else { "" }
        Add-Result -Id $Id -Title $Title -Expect "update of $Files files finishes with exit 0$(if ($limits) { " $limits" } else { ' (no budget set: the time and the memory are recorded)' })" `
            -Status $status -Output $run.Output `
            -Observed "${previousNote}$Files source files in folders of 50 (each importing two lower ones), src/index.ts re-exporting all of them and $([int][math]::Floor($Files / 4)) test files importing it; '$($script:CliProgram) update' exit $exit in $seconds s with a peak of $peak MB ($(& $line 'files written')); $(& $line 'notes') notes written; budget: $(if ($limits) { $limits } else { 'none: set -ScanBudgetSeconds from the time measured on the fixed build' })"
    } finally {
        Invoke-GuestScript -Script "Remove-Item -Recurse -Force '$dir' -ErrorAction SilentlyContinue" | Out-Null
    }
}

Test-Case "SC1" "A large TypeScript repository is scanned in time" "codelore update of $ScanFiles source files, a barrel and a quarter as many tests finishes, within the budget when there is one" {
    Invoke-ScanSizeCase -Id "SC1" -Title "A large TypeScript repository is scanned in time" -Files $ScanFiles -BudgetSeconds $ScanBudgetSeconds
}

Test-Case "SC4" "A repository whose tests all reach every file is synced in little memory" "codelore update of $ScanMemoryFiles source files, a barrel and a quarter as many tests that import it finishes in at most $ScanMemoryBudgetMb MB" {
    Invoke-ScanSizeCase -Id "SC4" -Title "A repository whose tests all reach every file is synced in little memory" -Files $ScanMemoryFiles -BudgetMb $ScanMemoryBudgetMb
}

# ---------------------------------------------------------------- SC2, a file deleted while a sync reads the repository
# Sentry CODEWIKI-Q (after 0.9.1, fixed in 323e1ad, crates\cl-parse\src\scan.rs): `codelore update` and
# the backend's update list the repository's files once and read them in sorted path order, which
# takes long on a big repository; a file deleted in between made the update fail with "I/O error at
# <path>: The system cannot find the file specified. (os error 2)". Now a listed file that is not
# found when it is read is left out, and the update succeeds.
#
# The case does not wait for luck. guest\scan-race.ps1 builds the repository (src\aa_slow with many
# mid-size files, read first; src\lib.rs; src\zz_late with 50 small files, read last), starts
# `codelore update` there, deletes src\zz_late once the update has run for three seconds (the listing is
# done within the first second, the reading of aa_slow is far from done), and waits for it to end. What
# the case decides: exit 0, no "I/O error" in the output, no note that names a zz_late file. A control
# repository of the zz_late files alone shows that such notes are made when the files are there. The
# update runs at the log level Info so that its line "<path> was removed while the repository was
# scanned; it is left out" shows that the scan really met the deletion.
#
# Two ways to be wrong, both said in words and both a failed case, never a pass by luck:
#   - the update had ended before the delete, or read the zz_late files before it (notes name them
#     and no line says one was left out): "inconclusive ... the fixture is too small for this guest";
#   - the update failed with the I/O error: the defect, seen on the 0.9.1 package.
#
# SC3 is the same race with another ending for the files: each file of src\zz_late is deleted and a
# folder takes its name (a module that becomes a folder of modules, a checkout of another branch).
# Windows answers the read of a folder with "Access is denied. (os error 5)", not with "not found", and
# the update of 0.10.0's first candidate failed on it (the hunt of 2026-12-18, steps 32 to 36).
function Invoke-ScanRaceCase {
    param(
        [Parameter(Mandatory)][string]$Id,
        [Parameter(Mandatory)][string]$Title,
        [Parameter(Mandatory)][string]$Expect,
        # What happened to the files, for the verdict: "deleted", "replaced by folders".
        [Parameter(Mandatory)][string]$Done,
        [switch]$ReplaceWithFolder
    )
    # Tune these after the first run on the 0.9.1 package, where the case must fail with the I/O error:
    # the update must still be reading src\aa_slow at three seconds, and its whole time (recorded) should
    # be 15 s or more in this guest. A file stays under the scanner's limit of 1 500 000 bytes
    # (MAX_SOURCE_BYTES in crates\cl-parse\src\scan.rs), or it is recorded and not parsed.
    $raceFiles = 400
    $raceKilobytes = 200
    $raceLate = 50
    $raceDeleteAfter = 3
    $dir = "$guestHome\repos\scan-race-$($Id.ToLowerInvariant())"
    try {
        Copy-ToGuest -Path (Join-Path $PSScriptRoot "guest\scan-race.ps1") -GuestDirectory $script:Vm.GuestDir
        $raceArguments = @("-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "$($script:Vm.GuestDir)\scan-race.ps1",
            "-Dir", $dir, "-Exe", "$guestTarget\codelore.exe", "-Files", "$raceFiles", "-Kilobytes", "$raceKilobytes", "-Late", "$raceLate", "-DeleteAfterSec", "$raceDeleteAfter")
        if ($ReplaceWithFolder) { $raceArguments += "-ReplaceWithFolder" }
        $run = Invoke-GuestExe -TimeoutSec 1800 -Exe $powershell -Arguments $raceArguments
        $text = "$($run.Stdout)`n$($run.Stderr)".Trim()
        $read = { param($key) if ($text -match "(?m)^${key}: (.*)$") { $Matches[1].Trim() } else { "" } }
        $exit = & $read "update exit"
        if (-not $exit) { throw "the guest script printed no result: $text" }
        $seconds = & $read "update seconds"
        $deletedAt = & $read "files deleted at"
        $endedBefore = (& $read "ended before the delete") -eq "True"
        $ioError = (& $read "I/O error in the output") -eq "True"
        $left = [int]("0" + (& $read "left out lines"))
        $lateNotes = [int]("0" + (& $read "zz_late notes after"))
        $control = [int]("0" + (& $read "control notes"))
        $facts = "$(& $read 'fixture'); update started in the folder, src\zz_late $Done at: $deletedAt; the update ended $seconds s after its start with exit $exit; 'I/O error' in its output: $ioError; Info lines saying a listed file was removed: $left; notes that name a zz_late file after the update: $lateNotes (a control repository of the zz_late files alone makes $control); notes written: $(& $read 'notes')"
        if ($control -eq 0) {
            $status = "fail"
            $verdict = "the fixture is wrong: its zz_late files make no note that names them, so no note for them would prove anything"
        } elseif ($endedBefore) {
            $status = "fail"
            $verdict = "INCONCLUSIVE, the update ended before the files were deleted: the fixture is too small for this guest (it took $seconds s and the delete was due at $raceDeleteAfter s; raise raceFiles or raceKilobytes at the top of the case)"
        } elseif ($ioError -or $exit -ne "0") {
            $status = "fail"
            $verdict = "the update failed after the files were $Done (exit $exit; an I/O error in its output: $ioError): a file that leaves during the scan fails the sync"
        } elseif ($lateNotes -gt 0 -and $left -eq 0) {
            $status = "fail"
            $verdict = "INCONCLUSIVE, the update had read the zz_late files before they were deleted (notes name them and no line says one was left out): the fixture is too small for this guest (raise raceFiles or raceKilobytes at the top of the case)"
        } else {
            $status = "pass"
            $verdict = "the update ended with exit 0 and no I/O error and no note names a file that was $Done$(if ($left -eq 0) { '; no Info line was seen saying a file was left out, so the log level of the command line is to be checked' })"
        }
        Add-Result -Id $Id -Title $Title -Expect $Expect `
            -Status $status -Output $text -Observed "${verdict}: $facts"
    } finally {
        Invoke-GuestScript -Script "Remove-Item -Recurse -Force '$dir', '$dir-control' -ErrorAction SilentlyContinue" | Out-Null
    }
}
Test-Case "SC2" "A file deleted while a sync reads the repository" "codelore update on a repository whose last files are deleted while it reads the first ones ends with exit 0, with no I/O error, and writes no note for the deleted files" {
    Invoke-ScanRaceCase -Id "SC2" -Title "A file deleted while a sync reads the repository" -Expect "exit 0, no I/O error, no note for the deleted zz_late files" -Done "deleted"
}
Test-Case "SC3" "A file replaced by a folder while a sync reads the repository" "codelore update on a repository whose last files each become a folder of the same name while it reads the first ones ends with exit 0, with no I/O error, and writes no note for those files" {
    Invoke-ScanRaceCase -Id "SC3" -Title "A file replaced by a folder while a sync reads the repository" -Expect "exit 0, no I/O error, no note for the zz_late files that folders replaced" -Done "replaced by folders" -ReplaceWithFolder
}

# ---------------------------------------------------------------- SY1 and SY2, a sync that someone else starts (after 0.9.1)
# The app was open on a repository; an agent's MCP bridge called POST /v1/repos/<id>/update on the
# app's backend and 334 notes went; three hours later the sidebar and the Ctrl+K palette still offered
# them, and opening one answered the banner "not found: note '05-Operations/CI Workflow (x.yml).md'"
# (the app's log: WARN ... Opening note: not found: note ...). Fixed in dc9285b and 5c952f8: the app's
# five-second status poll sees the backend's notes_rev move and reads the note list again, logging at
# Info "the note list was read again: N notes (M before)"; and the backend notices a vault written
# without it (`codelore update` on the command line) by the size and time of obsidian\.codelore\notes.jsonl.
# A re-read waits while the app is idle (efficiency mode: the window lost the focus for 30 s), and
# these cases keep the app in front with the focus.
#
# A small repository with three workflow files (alpha, beta, gamma: three notes "CI Workflow (x.yml)" in
# the sidebar's Operations folder), the app on the note of alpha. SY1 deletes beta.yml and syncs the
# way the bridge does, through the backend; SY2 deletes gamma.yml and runs the installed `codelore
# update` in the folder, with no backend involved. Each case builds a repository of its own.
# The script decides that (a) within 20 s of the sync's end the app's log has the new line, and (b)
# after the removed note's whole title is typed in the palette and Enter pressed, the log has no
# "not found: note" line since before the sync. Both fail on 0.9.1: it never reads the list again, offers
# the removed note first, and opens it. What each page looks like is for the pictures.
$syFixtureText = @'
=== Cargo.toml
[package]
name = "{{NAME}}"
version = "0.1.0"
edition = "2021"
=== src/lib.rs
//! Helpers for the cases of a sync that someone else starts.

/// Adds two numbers.
pub fn add(a: u32, b: u32) -> u32 { a + b }
=== .github/workflows/alpha.yml
name: alpha
on:
  push:
    branches: [main]
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - run: cargo build
=== .github/workflows/beta.yml
name: beta
on:
  pull_request:
jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - run: cargo test
=== .github/workflows/gamma.yml
name: gamma
on:
  push:
    tags: ['v*']
jobs:
  publish:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - run: cargo publish --dry-run
'@

# Make the repository of one of the cases in the guest, with its wiki, and say which workflow notes
# it has. Returns the guest script's result.
function New-SyRepo {
    param([Parameter(Mandatory)][string]$Name)
    $dir = "$guestHome\repos\$Name"
    $writer = "`$dir = '$dir'`n" + (Get-FixtureWriter (ConvertFrom-FixtureText $syFixtureText.Replace('{{NAME}}', $Name)))
    Invoke-GuestScript -TimeoutSec 600 -Script ((Get-PvGuestScript) + "`n" + $writer + "`n" + @'
Invoke-Cli $dir @('init') | Out-Null
Invoke-Cli $dir @('update') | Out-Null
$notes = @(Get-ChildItem (Join-Path $dir 'obsidian') -Recurse -File -Filter 'CI Workflow (*).md' | ForEach-Object { $_.BaseName } | Sort-Object)
"workflow notes: $($notes -join ' | ')"
"workflow note count: $($notes.Count)"
'built'
'@)
}

# The body of SY1 and SY2: -Way "bridge" syncs through the backend's route, "cli" with the installed
# command in the folder. -Removed is the workflow file (alpha is the one the app shows).
function Invoke-SyCase {
    param(
        [Parameter(Mandatory)][string]$Id, [Parameter(Mandatory)][string]$Title,
        [Parameter(Mandatory)][string]$Name, [Parameter(Mandatory)][string]$Removed,
        [Parameter(Mandatory)][ValidateSet("bridge", "cli")][string]$Way
    )
    $dir = "$guestHome\repos\$Name"
    $open = "CI Workflow (alpha.yml)"
    $gone = "CI Workflow (${Removed}.yml)"
    $expect = "within 20 s of the sync's end the app's log says 'the note list was read again'; the removed note's whole title typed in the palette and Enter pressed leaves no 'not found: note' line in the log"
    $panesBefore = Get-GuestPanes
    $taken = @()
    try {
        $made = New-SyRepo -Name $Name
        $count = if ($made.Output -match "(?m)^workflow note count: (\d+)") { [int]$Matches[1] } else { 0 }
        if ($made.Output -notmatch "(?m)^built" -or $count -ne 3) {
            Add-Result -Id $Id -Title $Title -Expect $expect -Status fail -Output "$($made.Output)`n$($made.Stderr)" `
                -Observed "the demo repository could not be made with three workflow notes (found $count); see the output"
            return
        }
        Stop-GuestApp
        Reset-GuestSidebarFolders
        Set-GuestSetting "backdrop.txt" "off" prefs
        Set-GuestSetting "sidebar.txt" "shown" prefs
        Set-GuestSetting "details.txt" "shown" prefs
        Start-GuestApp -Arguments $dir, $open
        [void](Wait-AppPage -Kind "note $open" -TimeoutSec 20)
        Hold-For 1.5 -Reason "the page's entrance animation"
        $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
        if (-not $info) { throw "the app has no window" }
        Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + 17)
        Wait-ScreenSettled -TimeoutSec 3
        $region = Get-SidebarRegion $info
        $before = Shot "sync-sidebar-before"; $taken += $before
        Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
        Send-Text "CI Workflow"; Wait-ScreenSettled -TimeoutSec 2
        $taken += Shot "sync-palette-before"
        Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 2
        # The mark comes before the sync, and both checks read from it.
        $mark = Get-AppLogMark
        $file = "$dir\.github\workflows\$Removed.yml"
        if ($Way -eq "bridge") {
            $sync = Invoke-GuestBackendScript -TimeoutSec 700 -Script (@'
$id = Get-RepoId '{{NAME}}'
"repo: $id"
Remove-Item -LiteralPath '{{FILE}}'
"update: " + ((Invoke-Backend POST "/v1/repos/$id/update" $null 600) -replace '\s+', ' ')
'@).Replace('{{NAME}}', $Name).Replace('{{FILE}}', $file)
            $synced = $sync.Output -notmatch "HTTP error" -and $sync.Output -match "(?m)^update: \S" -and $sync.Output -match "(?m)^repo: \S"
        } else {
            $sync = Invoke-GuestScript -TimeoutSec 700 -Script ((Get-PvGuestScript) + "`n" + (@'
Remove-Item -LiteralPath '{{FILE}}'
Push-Location '{{DIR}}'
$lines = @(& $exe update 2>&1 | ForEach-Object { "$_" })
$code = $LASTEXITCODE
Pop-Location
"update exit: $code"
$lines | Select-Object -Last 5
'@).Replace('{{FILE}}', $file).Replace('{{DIR}}', $dir))
            $synced = $sync.Output -match "(?m)^update exit: 0"
        }
        if (-not $synced) { throw "the sync did not run: $($sync.Output) $($sync.Stderr)" }
        $line = Wait-AppLog -Pattern "the note list was read again" -Since $mark -TimeoutSec 20 -What "the app reads the note list again after the sync (${Way})"
        $counts = if ($line -and $line -match "read again: (\d+) notes \((\d+) before\)") { "$($Matches[1]) notes ($($Matches[2]) before)" } else { "" }
        Wait-ScreenSettled -TimeoutSec 3
        $after = Shot "sync-sidebar-after"; $taken += $after
        $changed = Get-ImageChange (Join-Path $shots $before) (Join-Path $shots $after) -Region $region
        # The removed note's whole title: on 0.9.1 the palette still offers it first, and Enter opens it.
        Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
        Send-Text $gone; Wait-ScreenSettled -TimeoutSec 2
        $taken += Shot "sync-palette-removed-title"
        Send-Keys "enter"
        Hold-For 4 -Reason "${Id}: what Enter opens is drawn, or its 'not found' notice is written, within this time; the check is that no such notice comes"
        Wait-ScreenSettled -TimeoutSec 3
        $taken += Shot "sync-after-enter"
        $stale = @(Get-AppLogSince $mark "not found: note")
        # Whatever Enter opened, the next case starts clean.
        Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 1
        $ok = [bool]$line -and $stale.Count -eq 0
        $syncText = if ($Way -eq "bridge") { "POST /v1/repos/<id>/update with the token of backend.json, as the MCP bridge calls it" } else { "the installed 'codelore update' in the repository folder, no backend asked" }
        Add-Result -Id $Id -Title $Title -Expect $expect `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Shots $taken -Output ($sync.Output + "`n" + ($stale -join "`n")) `
            -Observed "repository '$Name' with the workflow notes alpha, beta and gamma, the app open on '$open' with the sidebar shown; $Removed.yml deleted and synced by ${syncText}; (a) the app's log had 'the note list was read again' within 20 s of the sync's end: $([bool]$line)$(if ($counts) { " ($counts)" }); (b) after '$gone' was typed in the palette and Enter pressed the log has $($stale.Count) lines 'not found: note' since before the sync$(if ($stale.Count) { " (the first: $($stale[0]))" }); the sidebar's part of the screen changed $(Format-Share $changed) between the first and third pictures (recorded, not judged); read the screenshots in order: 1 the sidebar before the sync, the Operations folder open with three rows 'CI Workflow' (alpha, beta, gamma); 2 the palette with 'CI Workflow' typed, three CI Workflow rows offered; 3 the sidebar after the sync, no row for $Removed.yml and the other two rows still there, the rows below it moved up; 4 the palette with the whole title '$gone' typed: the removed note is not offered (on 0.9.1 it is the first row); 5 what Enter opened, no banner saying the note was not found"
    } finally {
        Stop-GuestApp
        Set-GuestSetting "backdrop.txt" "(none)" prefs
        Restore-GuestPanes $panesBefore
        Remove-GuestProjects $Name
    }
}

Test-Case "SY1" "A sync through the backend while the app shows the repository" "after the MCP bridge's update route removes a note, the app reads its note list again within 20 s and the palette no longer opens the removed note" {
    Invoke-SyCase -Id "SY1" -Title "A sync through the backend while the app shows the repository" -Name "sync-bridge" -Removed "beta" -Way "bridge"
}

Test-Case "SY2" "A sync on the command line while the app shows the repository" "after 'codelore update' in the folder removes a note, the app reads its note list again within 20 s and the palette no longer opens the removed note" {
    Invoke-SyCase -Id "SY2" -Title "A sync on the command line while the app shows the repository" -Name "sync-cli" -Removed "gamma" -Way "cli"
}

# ---------------------------------------------------------------- mathlib, the repository of TN1, CN1, PF1, PF2 and GS11 to GS13
# A Rust crate with two modules and two integration test files, and two workflows: ci.yml has three
# jobs, two of which `needs` the first (a Jobs flowchart), release.yml starts on a tag. Its wiki is
# made with init and update, then two notes are explained through the bridge, as an agent does:
# "Math Module" with all its sections (the tests section too), "Text Module" with its first section
# only, so that it waits as `incomplete`. It is made once and taken away after the last of these
# cases that runs (the way PV1 to PV3 share their crate). The app registers it when it opens it.
$tnDir = "$guestHome\repos\mathlib"
$tnReady = $false
$tnNames = @{}
function Initialize-TnDemo {
    if ($script:tnReady) { return }
    Initialize-GuestBackend
    Copy-ToGuest -Path (Join-Path $PSScriptRoot "guest\mcp-flood.ps1") -GuestDirectory $script:Vm.GuestDir
    Copy-ToGuest -Path (Join-Path $PSScriptRoot "guest\mcp-tool.ps1") -GuestDirectory $script:Vm.GuestDir
    $made = Invoke-GuestScript -TimeoutSec 900 -Script ((Get-PvGuestScript) + (@'
$dir = '{{DIR}}'
Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue
Write-Text (Join-Path $dir 'Cargo.toml') "[package]`nname = `"mathlib`"`nversion = `"0.1.0`"`nedition = `"2021`"`ndescription = `"Math and text helpers with tests and CI`"`n"
Write-Text (Join-Path $dir 'src\lib.rs') "//! Math and text helpers with tests and CI.`npub mod math;`npub mod text;`n"
Write-Text (Join-Path $dir 'src\math.rs') "//! Arithmetic helpers.`n`n/// Doubles a number.`npub fn double(x: u64) -> u64 { x * 2 }`n`n/// Adds two numbers.`npub fn add(a: u64, b: u64) -> u64 { a + b }`n"
Write-Text (Join-Path $dir 'src\text.rs') "//! Text helpers.`n`n/// Shouts a word.`npub fn shout(word: &str) -> String { word.to_uppercase() }`n"
Write-Text (Join-Path $dir 'tests\math.rs') "use mathlib::math::{add, double};`n`n#[test]`nfn doubles() { assert_eq!(double(2), 4); }`n`n#[test]`nfn adds() { assert_eq!(add(1, 2), 3); }`n"
Write-Text (Join-Path $dir 'tests\text.rs') "use mathlib::text::shout;`n`n#[test]`nfn shouts() { assert_eq!(shout(`"a`"), `"A`"); }`n"
$ci = @(
    'name: ci', 'on:', '  push:', '    branches: [main]', '  pull_request:', 'jobs:',
    '  build:', '    runs-on: ubuntu-latest', '    steps:', '      - uses: actions/checkout@v4', '      - run: cargo build',
    '  test:', '    needs: build', '    runs-on: ubuntu-latest', '    steps:', '      - uses: actions/checkout@v4', '      - run: cargo test',
    '  lint:', '    needs: build', '    runs-on: ubuntu-latest', '    steps:', '      - uses: actions/checkout@v4', '      - run: cargo clippy'
) -join "`n"
Write-Text (Join-Path $dir '.github\workflows\ci.yml') ($ci + "`n")
$release = @(
    'name: release', 'on:', '  push:', '    tags: [''v*'']', 'jobs:',
    '  publish:', '    runs-on: ubuntu-latest', '    steps:', '      - uses: actions/checkout@v4', '      - run: cargo build --release'
) -join "`n"
Write-Text (Join-Path $dir '.github\workflows\release.yml') ($release + "`n")
Invoke-Cli $dir @('init') | Out-Null
Invoke-Cli $dir @('update') | Out-Null
$vault = Join-Path $dir 'obsidian'
$fence = [string][char]96 * 3 + 'mermaid'
$find = { param($filter) Get-ChildItem $vault -Recurse -File -Filter $filter | Sort-Object Name | Select-Object -First 1 }
$suite = & $find 'Tests of *.md'
$math = & $find 'Math Module.md'
$text = & $find 'Text Module.md'
$testing = & $find 'Testing.md'
$ciNote = & $find 'CI Workflow (ci.yml).md'
$releaseNote = & $find 'CI Workflow (release.yml).md'
$guide = & $find 'From Push to Release.md'
"suite note: $(if ($suite) { $suite.BaseName } else { 'none' })"
"code note: $(if ($math) { $math.BaseName } else { 'none' })"
"text note: $(if ($text) { $text.BaseName } else { 'none' })"
"testing note: $(if ($testing) { $testing.BaseName } else { 'none' })"
"workflow note: $(if ($ciNote) { $ciNote.BaseName } else { 'none' })"
"release note: $(if ($releaseNote) { $releaseNote.BaseName } else { 'none' })"
"guide note: $(if ($guide) { $guide.BaseName } else { 'none' })"
"math tested by: $(if ($math) { (Get-Content $math.FullName -Raw).Contains('## Tested by') } else { $false })"
"workflow jobs diagram: $(if ($ciNote) { (Get-Content $ciNote.FullName -Raw).Contains($fence) } else { $false })"
"guide diagram: $(if ($guide) { (Get-Content $guide.FullName -Raw).Contains($fence) } else { $false })"
$rel = { param($file) $file.FullName.Substring($vault.Length + 1).Replace('\', '/') }
if ($math) { Set-Content -LiteralPath '{{TOOLS}}\tn-math.txt' (& $rel $math) }
if ($text) { Set-Content -LiteralPath '{{TOOLS}}\tn-text.txt' (& $rel $text) }
'built'
'@).Replace('{{DIR}}', $tnDir).Replace('{{TOOLS}}', $script:Vm.GuestDir))
    if ($made.Output -notmatch "built") { throw "the demo repository could not be made: $($made.Output) $($made.Stderr)" }
    $explained = Invoke-GuestScript -TimeoutSec 900 -Script (@'
$flood = '{{TOOLS}}\mcp-flood.ps1'
foreach ($step in @(@('tn-math.txt', 'math', $true), @('tn-text.txt', 'text', $false))) {
    $list = Join-Path '{{TOOLS}}' $step[0]
    if (-not (Test-Path -LiteralPath $list)) { "explained $($step[1]): no list"; continue }
    $arguments = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $flood, '-Mcp', '{{MCP}}', '-Repo', '{{DIR}}', '-List', $list, '-Tag', $step[1])
    if ($step[2]) { $arguments += '-AllSections' }
    & powershell.exe @arguments 2>&1 | ForEach-Object { "explained $($step[1]): $_" }
}
$vault = '{{DIR}}\obsidian'
$math = Get-ChildItem $vault -Recurse -File -Filter 'Math Module.md' | Select-Object -First 1
$text = Get-ChildItem $vault -Recurse -File -Filter 'Text Module.md' | Select-Object -First 1
"math has the tests section: $(if ($math) { (Get-Content $math.FullName -Raw).Contains('## What the tests protect') } else { $false })"
"text has the tests section: $(if ($text) { (Get-Content $text.FullName -Raw).Contains('## What the tests protect') } else { $false })"
$global:LASTEXITCODE = 0
'@).Replace('{{DIR}}', $tnDir).Replace('{{TOOLS}}', $script:Vm.GuestDir).Replace('{{MCP}}', "$guestTarget\codelore-mcp.exe")
    $text = $made.Output + "`n" + $explained.Output
    $line = { param($key) if ($text -match "(?m)^${key}: (.*)$") { $Matches[1].Trim() } else { "" } }
    $script:tnNames = @{
        Suite = & $line "suite note"; Code = & $line "code note"; Text = & $line "text note"; Testing = & $line "testing note"
        Workflow = & $line "workflow note"; Release = & $line "release note"; Guide = & $line "guide note"
        MathTestedBy = (& $line "math tested by") -eq "True"; JobsDiagram = (& $line "workflow jobs diagram") -eq "True"; GuideDiagram = (& $line "guide diagram") -eq "True"
        MathTests = (& $line "math has the tests section") -eq "True"; TextTests = (& $line "text has the tests section") -eq "True"
        Output = $text
    }
    $script:tnReady = $true
}
function Complete-TnCase {
    param([string]$Id)
    $order = @("TN1", "CN1", "PF1", "PF2", "SN1")
    if ($GuideShots) { $order += @("GS11", "GS12", "GS13") }
    $later = @($order | Select-Object -Skip ([array]::IndexOf($order, $Id) + 1) | Where-Object { Test-Selected $_ })
    if ($later.Count -eq 0 -and $script:tnReady) {
        Stop-GuestApp
        Remove-GuestProjects "mathlib"
        $script:tnReady = $false
    }
}

# Start the app on a note or a view of a repository, wait for its page and place the window (992
# wide unless -Width says otherwise) with the pointer out of the way; returns the screenshot's
# name, whether the log said the page was drawn (and its diagrams, with -Diagrams) and the window.
function Show-DemoPage {
    param(
        [Parameter(Mandatory)][string]$Dir, [Parameter(Mandatory)][string]$View, [Parameter(Mandatory)][string]$Kind,
        [Parameter(Mandatory)][string]$Name, [switch]$Diagrams, [int]$Width = 992, [int]$Notches = 0,
        [switch]$NoShot
    )
    Stop-GuestApp
    Start-GuestApp -Arguments $Dir, $View
    $line = Wait-AppPage -Kind $Kind -TimeoutSec 25 -AndFilled $(if ($Diagrams) { "diagrams" } else { "" }) -PassThru
    Hold-For 1.5 -Reason "the page's entrance animation"
    $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width $Width -Height 688
    if (-not $info) { throw "the app has no window" }
    if ($Notches) {
        Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + [int]($info.Height / 2))
        Wait-ScreenSettled -TimeoutSec 1
        Send-Scroll (-$Notches); Wait-ScreenSettled -TimeoutSec 3
    }
    Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + 17)
    Wait-ScreenSettled -TimeoutSec 3
    # -NoShot: the caller takes its own picture once the page has stood still (PF1's fresh starts).
    [pscustomobject]@{ Shot = $(if ($NoShot) { $null } else { Shot $Name }); Drawn = [bool]$line; Info = $info }
}

# ---------------------------------------------------------------- TN1, the notes about tests
# 0.9.0 wrote them (a suite note for each folder of test files, "Tested by" and "What the tests
# protect" in the notes of tested code, the operations note "Testing", the Tests page with a link
# from each test file to its suite note, the stat "Without the section about their tests" on the
# page of notes that wait), and no case read them in the running app. The script decides that each
# page was drawn (the app's log), that the files hold the sections, that a click on a test file of
# the Tests page opens the suite note, and that the queue lists the note whose explanation lacks
# the tests section. What each page looks like is for the pictures.
# The first pixel of a link's color in a region of a screenshot (left, top, width, height, in screen
# pixels), scanned row by row from the top: @(x, y), or $null. A link of the dark default theme is
# violet, about (200,168,248); a stat tile's blue edge (74,130,206), grey text and the green of a
# count do not pass. Read off 276-tests-page.png of report\vm-test-2026-12-17-0.9.1.
function Find-LinkInk {
    param([Parameter(Mandatory)][string]$Path, [Parameter(Mandatory)][int[]]$Region)
    Add-Type -AssemblyName System.Drawing
    $bitmap = New-Object System.Drawing.Bitmap $Path
    try {
        $x0 = [math]::Max(0, $Region[0]); $y0 = [math]::Max(0, $Region[1])
        $x1 = [math]::Min($bitmap.Width, $Region[0] + $Region[2]); $y1 = [math]::Min($bitmap.Height, $Region[1] + $Region[3])
        for ($y = $y0; $y -lt $y1; $y++) {
            for ($x = $x0; $x -lt $x1; $x++) {
                $pixel = $bitmap.GetPixel($x, $y)
                if ($pixel.B -ge 200 -and $pixel.R -ge 140 -and ($pixel.B - $pixel.G) -ge 50) { return @($x, $y) }
            }
        }
        $null
    } finally {
        $bitmap.Dispose()
    }
}

Test-Case "TN1" "The notes about tests, in the app" "the suite note, a tested code note, the Testing note, the Tests page and the page of waiting notes are drawn; a click on a test file of the Tests page opens its suite note; a note explained without the tests section waits as incomplete" {
    Initialize-TnDemo
    $tn = $script:tnNames
    $panesBefore = Get-GuestPanes
    $taken = @(); $drawn = @()
    try {
        Set-GuestSetting "backdrop.txt" "off" prefs
        Set-GuestSetting "sidebar.txt" "shown" prefs
        Set-GuestSetting "details.txt" "shown" prefs
        if ($tn.Suite -eq "none" -or -not $tn.Suite) {
            Add-Result -Id "TN1" -Title "The notes about tests, in the app" -Expect "the demo wiki has a suite note" -Status fail -Output $tn.Output `
                -Observed "the wiki of the demo crate (two test files in tests/) has no note 'Tests of ...'; see the output for the notes it has"
            return
        }
        # The code note's "Tested by" and "What the tests protect" are its last sections, below the fold at
        # 992x688: its picture is taken scrolled to the page's end (10 notches, more than the page has;
        # 0.9.1's pictures stopped at the top and showed neither).
        foreach ($item in @(@{ Name = $tn.Suite; Slug = "suite-note"; Notches = 0 }, @{ Name = $tn.Code; Slug = "code-note-tested-by"; Notches = 10 }, @{ Name = $tn.Testing; Slug = "testing-note"; Notches = 0 })) {
            $page = Show-DemoPage -Dir $tnDir -View $item.Name -Kind "note $($item.Name)" -Name $item.Slug -Notches $item.Notches
            $taken += $page.Shot; $drawn += "$($item.Name): $($page.Drawn)"
        }
        # The Tests page; the first column of its table links each test file to its suite note.
        $page = Show-DemoPage -Dir $tnDir -View "tests:" -Kind "generated" -Name "tests-page"
        $taken += $page.Shot; $drawn += "Tests page: $($page.Drawn)"
        $info = $page.Info
        $mark = Get-AppLogMark
        $opened = $null; $clicked = $null
        # The link "tests/math.rs" is found by its color in the first column of the table: where it is
        # depends on how the columns share a narrow window (0.9.1 moved it twice). It is gpui
        # InteractiveText, which arms its mouse-up listener in a frame painted after the mouse-down, so
        # the button is held: Send-Click (down and up at once) loses the up. The press is tried twice.
        $ink = Find-LinkInk -Path (Join-Path $shots $page.Shot) -Region @(($info.Left + [int](300 * $info.Scale)), ($info.Top + [int](150 * $info.Scale)), [int](120 * $info.Scale), [int](($info.Height - 150) * $info.Scale))
        foreach ($attempt in 1, 2) {
            if (-not $ink) { break }
            Send-HeldClick -X ($ink[0] + 1) -Y ($ink[1] + [int](6 * $info.Scale))
            $opened = Wait-AppPage -Navigated -Kind "note $($tn.Suite)" -Since $mark -TimeoutSec 3 -PassThru
            if ($opened) { $clicked = "($($ink[0]),$($ink[1]))"; break }
        }
        Wait-ScreenSettled -TimeoutSec 3
        $taken += Shot "tests-link-opened"
        # The page of notes that wait, in a narrow window: the stat for notes without their tests section.
        $page = Show-DemoPage -Dir $tnDir -View "waiting:" -Kind "waiting" -Name "waiting-narrow"
        $taken += $page.Shot; $drawn += "To explain: $($page.Drawn)"
        $queue = Invoke-GuestScript -TimeoutSec 300 -Script (@'
(& powershell.exe -NoProfile -ExecutionPolicy Bypass -File '{{TOOLS}}\mcp-tool.ps1' -Mcp '{{MCP}}' -Repo '{{DIR}}' -Tool list_waiting_notes -Arguments '{{ARGS}}' 2>&1 | ForEach-Object { "$_" }) -join "`n"
'@).Replace('{{TOOLS}}', $script:Vm.GuestDir).Replace('{{MCP}}', "$guestTarget\codelore-mcp.exe").Replace('{{DIR}}', $tnDir).Replace('{{ARGS}}', [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes('{"files":["src/text.rs"],"limit":5}')))
        $incompleteListed = $queue.Output -match "What the tests protect"
        $ok = (-not ($drawn | Where-Object { $_ -match ": False$" })) -and $tn.MathTestedBy -and $tn.MathTests -and -not $tn.TextTests -and [bool]$opened -and $incompleteListed
        Add-Result -Id "TN1" -Title "The notes about tests, in the app" -Expect "every page drawn; the code note holds 'Tested by' and 'What the tests protect'; the Tests page's link opens the suite note; the queue names the note without its tests section" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Shots $taken -Output ($tn.Output + "`n" + $queue.Output) `
            -Observed "pages drawn by the app's log: $($drawn -join '; '); '$($tn.Code)' holds 'Tested by': $($tn.MathTestedBy) and 'What the tests protect' (explained with every section): $($tn.MathTests); '$($tn.Text)' (explained with its first section only) holds the tests section: $($tn.TextTests); a click on the link found by its color in the first column of the Tests page$(if ($ink) { " at $clicked" } else { ' (no link color found there: read the picture)' }) opened the suite note '$($tn.Suite)': $([bool]$opened); list_waiting_notes names the missing tests section: $incompleteListed; read the screenshots in order: 1 '$($tn.Suite)' is a note of the kind suite (title, Source listing the test files, the commands that run them, a link to Testing); 2 '$($tn.Code)' has 'Tested by' naming the test files with their suite and command, and 'What the tests protect' with its text; 3 'Testing' tells how the tests run; 4 the Tests page, its stat tiles then a table whose first column holds the test files as links in the code font, no name broken inside (a path breaks only after a '/'), the chip 'integration' inside its own column, the heads broken only between words and the command only between its words; 5 the suite note opened by that click; 6 'To explain' at 992 px: its stat tiles include 'Without the section about their tests' with the count 1 and no tile is cut or overlaps another"
    } finally {
        Stop-GuestApp
        Set-GuestSetting "backdrop.txt" "(none)" prefs
        Restore-GuestPanes $panesBefore
        Complete-TnCase "TN1"
    }
}

# ---------------------------------------------------------------- CN1, the notes about CI
# A workflow file has a note "CI Workflow (<file>)" whose Jobs section draws the jobs that `needs`
# another as a flowchart, and "From Push to Release" draws events and workflows. The palette
# and the sidebar's filter find a workflow's note by its whole name.
Test-Case "CN1" "The notes about CI, in the app" "the workflow note's Jobs flowchart and the From Push to Release diagram are drawn with no layout error; the palette and the sidebar's filter find 'CI Workflow (...)' by its whole name and open it" {
    Initialize-TnDemo
    $tn = $script:tnNames
    $panesBefore = Get-GuestPanes
    $taken = @(); $notes = @()
    try {
        Set-GuestSetting "backdrop.txt" "off" prefs
        Set-GuestSetting "sidebar.txt" "shown" prefs
        Set-GuestSetting "details.txt" "shown" prefs
        if ($tn.Workflow -eq "none" -or -not $tn.Workflow -or $tn.Guide -eq "none" -or -not $tn.Guide) {
            Add-Result -Id "CN1" -Title "The notes about CI, in the app" -Expect "the demo wiki has a workflow note and From Push to Release" -Status fail -Output $tn.Output `
                -Observed "the wiki of the demo crate has no note for .github/workflows/ci.yml or no From Push to Release; see the output"
            return
        }
        $mark = Get-AppLogMark
        $workflow = Show-DemoPage -Dir $tnDir -View $tn.Workflow -Kind "note $($tn.Workflow)" -Name "workflow-note" -Diagrams
        $taken += $workflow.Shot
        Move-Pointer -X ($workflow.Info.Left + [int]($workflow.Info.Width / 2)) -Y ($workflow.Info.Top + [int]($workflow.Info.Height / 2))
        Send-Scroll -5; Wait-ScreenSettled -TimeoutSec 3
        $taken += Shot "workflow-note-scrolled"
        $guide = Show-DemoPage -Dir $tnDir -View $tn.Guide -Kind "note $($tn.Guide)" -Name "push-to-release" -Diagrams
        $taken += $guide.Shot
        $layout = @(Get-AppLogSince $mark "capability layout|(diagram|mermaid).*(fail|error)")
        # The palette, by the whole name: from the wiki map, Enter opens the first row.
        Stop-GuestApp
        Start-GuestApp -Arguments $tnDir, "_HOME"
        Wait-AppPage -TimeoutSec 15
        Hold-For 1.5 -Reason "the page's entrance animation"
        $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
        Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + 17)
        Wait-ScreenSettled -TimeoutSec 3
        Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
        Send-Text $tn.Release; Wait-ScreenSettled -TimeoutSec 2
        $taken += Shot "palette-whole-name"
        $mark = Get-AppLogMark
        Send-Keys "enter"
        $byPalette = [bool](Wait-AppPage -Navigated -Kind "note $($tn.Release)" -Since $mark -TimeoutSec 5 -PassThru)
        Hold-For 1.5 -Reason "the page's entrance animation"
        $taken += Shot "palette-opened"
        # The sidebar's filter, by the whole name; a click on the filtered row opens the note.
        Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
        Send-Text "filter notes"; Wait-ScreenSettled -TimeoutSec 2
        Send-Keys "enter"; Wait-ScreenSettled -TimeoutSec 3
        Send-Text $tn.Workflow; Wait-ScreenSettled -TimeoutSec 3
        $taken += Shot "filter-whole-name"
        $mark = Get-AppLogMark
        $byFilter = $false; $rowY = $null
        # The one filtered row is at client y 212 while the field shows (30-filter-whole-name.png). A click
        # outside the field folds it on release and the tree moves up 48 px, so the row is then at 164
        # (31-filter-opened.png): click where the row is, and, when that did not open it, where it moved to.
        foreach ($rowClientY in 212, 164) {
            $rowY = $info.Top + [int]($rowClientY * $info.Scale)
            Send-RestedClick -X ($info.Left + [int](124 * $info.Scale)) -Y $rowY -RestSeconds 0.5
            if (Wait-AppPage -Navigated -Kind "note $($tn.Workflow)" -Since $mark -TimeoutSec 3 -PassThru) { $byFilter = $true; break }
        }
        Wait-ScreenSettled -TimeoutSec 3
        $taken += Shot "filter-opened"
        $ok = $workflow.Drawn -and $guide.Drawn -and $layout.Count -eq 0 -and $byPalette -and $byFilter -and $tn.JobsDiagram -and $tn.GuideDiagram
        Add-Result -Id "CN1" -Title "The notes about CI, in the app" -Expect "both diagrams drawn (the log says so, with no layout error); the palette and the filter open the workflow note by its whole name" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Shots $taken -Output ($tn.Output + "`n" + ($layout -join "`n")) `
            -Observed "'$($tn.Workflow)' drawn with its diagrams: $($workflow.Drawn) (its file holds a Mermaid flowchart of the jobs: $($tn.JobsDiagram)); '$($tn.Guide)' drawn with its diagram: $($guide.Drawn) (file holds one: $($tn.GuideDiagram)); log lines about a layout or diagram error since the start: $($layout.Count); the palette, typed '$($tn.Release)', Enter, opened it: $byPalette; the sidebar's filter, typed '$($tn.Workflow)', a click on a row (y=$rowY) opened it: $byFilter; read the screenshots in order: 1 the workflow note ci.yml with its Triggers (push to main, pull request) and the start of Jobs; 2 the same scrolled: the Jobs flowchart drawn, three boxes build, test and lint with arrows from build to test and to lint, then each job's text; 3 'From Push to Release' with a drawn diagram from the events (pull_request, push) to the workflows ci.yml and release.yml (release.yml may be cut at the fold: the page scrolls); 4 the palette with the whole name typed, the note as its first row; 5 the note it opened; 6 the sidebar filtered to the workflow notes; 7 the note a click on the row opened"
    } finally {
        Stop-GuestApp
        Set-GuestSetting "backdrop.txt" "(none)" prefs
        Restore-GuestPanes $panesBefore
        Complete-TnCase "CN1"
    }
}

# ---------------------------------------------------------------- PF1 to PF3, the findings of PR #21
# 0.9.0 drew a note's diagram at the app's zoom and the display's scale, freed replaced diagram
# pictures but kept the old one while a new scale draws, ranked a note named like the query first,
# opened "To explain" scrolled to its top, gave the Tests page's file path the widest column, and set a
# note's code blocks as large as inline code. The host check of 2026-12-10 did not see a theme change
# with a diagram open, nor a display scale other than 100%, and no case looked at any of them.
#
# PF1: a diagram stays drawn when the zoom changes and when the theme changes with the note open.
# The state after the live change is compared with the state of a fresh start at that zoom or in
# that theme (a region of the page, with the background graph off and the pointer out of the way):
# a diagram that went blank or kept the old size differs over a large part of it. A display scale of
# 125% cannot be set in the guest without a sign-out (Windows applies it to a running session only
# for apps that follow the change, and the rig has no sign-out step), so that part of the check is
# not made: the zoom of the app is the nearest thing, and the record says so.
Test-Case "PF1" "A diagram stays drawn after a zoom and after a theme change" "with a note's diagram open, Ctrl+wheel to a higher zoom and back, and a theme change from the palette, leave the diagram drawn: the page equals a fresh start at that zoom and in that theme" {
    Initialize-TnDemo
    $tn = $script:tnNames
    $panesBefore = Get-GuestPanes
    $themeBefore = Get-GuestSetting "theme.txt" prefs
    $taken = @()
    try {
        if ($tn.Guide -eq "none" -or -not $tn.Guide) { throw "the demo wiki has no From Push to Release: $($tn.Output)" }
        Set-GuestSetting "backdrop.txt" "off" prefs
        Set-GuestSetting "sidebar.txt" "hidden" prefs
        Set-GuestSetting "details.txt" "hidden" prefs
        Set-GuestSetting "theme.txt" "(none)" prefs
        Set-GuestZoom "100"
        $name = $tn.Guide
        # At 125% the diagram starts below the window's fold at the page's top, so every picture of the
        # case is taken at the page's end (the note is short: its end holds the diagram, and the end is
        # the same place live and on a fresh start). 10 notches is more than the page has.
        $first = Show-DemoPage -Dir $tnDir -View $name -Kind "note $name" -Name "diagram-100" -Diagrams -Notches 10
        $info = $first.Info
        $toEnd = { Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + [int]($info.Height / 2)); Send-Scroll -10 }
        $body = @(($info.Left + [int](0.1 * $info.Width)), ($info.Top + [int](60 * $info.Scale)), [int](0.8 * $info.Width), ($info.Height - [int](80 * $info.Scale)))
        $at = { param($file) Join-Path $shots $file }
        $park = { Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + 17) }
        $taken += $first.Shot
        $inkStart = Get-RegionInk (& $at $first.Shot) $body
        # Zoom in with Ctrl+wheel, the pointer over the page.
        Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + [int]($info.Height / 2))
        Wait-ScreenSettled -TimeoutSec 1
        Send-CtrlWheel 2
        & $toEnd
        & $park
        [void](Wait-ScreenStill -TimeoutSec 20 -MinSec 2 -QuietMs 1500 -What "the diagram is drawn again at the new zoom" -PassThru)
        $zoomed = Get-GuestSetting "zoom.txt" prefs
        $liveZoom = Shot "diagram-zoomed-live"; $taken += $liveZoom
        $inkZoom = Get-RegionInk (& $at $liveZoom) $body
        Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + [int]($info.Height / 2))
        Send-CtrlWheel -2
        & $toEnd
        & $park
        [void](Wait-ScreenStill -TimeoutSec 20 -MinSec 2 -QuietMs 1500 -What "the diagram is drawn again at 100%" -PassThru)
        $liveBack = Shot "diagram-back-live"; $taken += $liveBack
        # The theme, with the note open: the palette's entry for it.
        Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
        Send-Text "Theme: GitHub Light"; Wait-ScreenSettled -TimeoutSec 2
        Send-Keys "enter"
        $themed = [bool](Wait-Until -What "theme.txt holds GitHub Light after the palette's choice" -TimeoutSec 8 -IntervalMs 500 { (Get-GuestSetting "theme.txt" prefs) -eq "GitHub Light" })
        & $toEnd
        & $park
        [void](Wait-ScreenStill -TimeoutSec 20 -MinSec 2 -QuietMs 1500 -What "the diagram is drawn again in the new theme" -PassThru)
        $liveTheme = Shot "diagram-light-live"; $taken += $liveTheme
        $inkTheme = Get-RegionInk (& $at $liveTheme) $body
        # Fresh starts at that zoom and in that theme.
        $level = 0
        $zoomedUp = [int]::TryParse($zoomed, [ref]$level) -and $level -gt 100
        Stop-GuestApp
        Set-GuestSetting "theme.txt" "(none)" prefs
        Set-GuestZoom $(if ($zoomedUp) { "$level" } else { "125" })
        $zoomRef = Show-DemoPage -Dir $tnDir -View $name -Kind "note $name" -Name "diagram-zoom-fresh" -Diagrams -Notches 10 -NoShot
        [void](Wait-ScreenStill -TimeoutSec 20 -MinSec 2 -QuietMs 1500 -What "the fresh page at the zoom stands still" -PassThru)
        $refZoom = Shot "diagram-zoomed-fresh"; $taken += $refZoom
        Stop-GuestApp
        Set-GuestZoom "100"
        Set-GuestSetting "theme.txt" "GitHub Light" prefs
        $themeRef = Show-DemoPage -Dir $tnDir -View $name -Kind "note $name" -Name "diagram-light-fresh" -Diagrams -Notches 10 -NoShot
        [void](Wait-ScreenStill -TimeoutSec 20 -MinSec 2 -QuietMs 1500 -What "the fresh page in the theme stands still" -PassThru)
        $refTheme = Shot "diagram-light-fresh-still"; $taken += $refTheme
        $changeZoom = Get-ImageChange (& $at $liveZoom) (& $at $refZoom) -Region $body
        $changeBack = Get-ImageChange (& $at $first.Shot) (& $at $liveBack) -Region $body
        $changeTheme = Get-ImageChange (& $at $liveTheme) (& $at $refTheme) -Region $body
        $lightChanged = (Get-ImageChange (& $at $first.Shot) (& $at $liveTheme) -Region $body) -ge 0.2
        $ink = $inkZoom -ge 0.5 * $inkStart -and $inkTheme -ge 0.5 * $inkStart
        $ok = $first.Drawn -and $zoomedUp -and $themed -and $lightChanged -and $changeZoom -le 0.04 -and $changeBack -le 0.04 -and $changeTheme -le 0.04 -and $ink
        Add-Result -Id "PF1" -Title "A diagram stays drawn after a zoom and after a theme change" -Expect "after a live zoom the page equals a fresh start at that zoom; back at 100% it equals the first picture; after the palette's theme it equals a fresh start in that theme; none of them lost its diagram" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Shots $taken `
            -Observed "'$name' with both panes hidden, 992x688, the background graph off. Zoom by Ctrl+wheel two notches: zoom.txt '$zoomed' (above 100: $zoomedUp); the page differs from a fresh start at that zoom over $(Format-Share $changeZoom) of its body (at most 4 percent allowed); back at 100% it differs from the first picture over $(Format-Share $changeBack); theme by the palette's 'Theme: GitHub Light' written: $themed, the picture is clearly another theme: $lightChanged, it differs from a fresh start in that theme over $(Format-Share $changeTheme); ink of the body (share of drawn pixels) $([math]::Round($inkStart * 100, 1)) percent at the start, $([math]::Round($inkZoom * 100, 1)) zoomed, $([math]::Round($inkTheme * 100, 1)) in the light theme (at least half the start's is required). Not made: the same at a display scale of 125%, which needs a sign-out the rig cannot do. Read the screenshots in order: 1 the note at 100% with the diagram drawn from the events to the workflows; 2 the same after zooming in, the diagram larger and sharp, not blank, not the 100% picture scaled; 3 back at 100%, as the first; 4 the light theme with the note open, the diagram drawn in light colours with its text readable; 5 a fresh start at the zoom (as the second); 6 a fresh start in the light theme (as the fourth)"
    } finally {
        Stop-GuestApp
        Set-GuestZoom "100"
        Set-GuestSetting "theme.txt" $themeBefore prefs
        Set-GuestSetting "backdrop.txt" "(none)" prefs
        Restore-GuestPanes $panesBefore
        Complete-TnCase "PF1"
    }
}

# PF2: a note titled like the query is listed first, by the command line and by the toolbar's
# search (before PR #21 the exact title came behind other hits).
Test-Case "PF2" "A note titled like the query is listed first" "'codelore search' with a workflow note's whole title lists that note first, and the toolbar's search opens it with Down and Enter" {
    Initialize-TnDemo
    $tn = $script:tnNames
    $panesBefore = Get-GuestPanes
    try {
        if ($tn.Release -eq "none" -or -not $tn.Release) { throw "the demo wiki has no workflow note for release.yml: $($tn.Output)" }
        Set-GuestSetting "backdrop.txt" "off" prefs
        Set-GuestSetting "sidebar.txt" "shown" prefs
        Set-GuestSetting "details.txt" "shown" prefs
        $run = Invoke-GuestScript -TimeoutSec 300 -Script (@'
Set-Location '{{DIR}}'
foreach ($query in '{{RELEASE}}', '{{GUIDE}}') {
    $json = (& '{{EXE}}' --json search $query --limit 5 2>&1 | ForEach-Object { "$_" }) -join "`n"
    $keys = @([regex]::Matches($json, '"key"\s*:\s*"([^"]+)"') | ForEach-Object { $_.Groups[1].Value })
    "first hit of '$query': $(if ($keys) { $keys[0] } else { 'none' })"
    "hits of '$query': $($keys.Count)"
}
$global:LASTEXITCODE = 0
'@).Replace('{{DIR}}', $tnDir).Replace('{{EXE}}', "$guestTarget\codelore.exe").Replace('{{RELEASE}}', $tn.Release).Replace('{{GUIDE}}', $tn.Guide)
        $releaseFirst = $run.Output -match [regex]::Escape("first hit of '$($tn.Release)': ") + "[^\r\n]*" + [regex]::Escape($tn.Release)
        $guideFirst = $run.Output -match [regex]::Escape("first hit of '$($tn.Guide)': ") + "[^\r\n]*" + [regex]::Escape($tn.Guide)
        Stop-GuestApp
        Start-GuestApp -Arguments $tnDir, "_HOME"
        Wait-AppPage -TimeoutSec 15
        Hold-For 1.5 -Reason "the page's entrance animation"
        $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
        $x, $y = Get-LayoutPoint -Info $info -Name "searchField"
        Send-RestedClick -X $x -Y $y; Wait-ScreenSettled -TimeoutSec 1
        Send-Text $tn.Release; Wait-ScreenSettled -TimeoutSec 3
        $listed = Shot "search-whole-title"
        Send-Keys "down"; Wait-ScreenSettled -TimeoutSec 1
        $mark = Get-AppLogMark
        Send-Keys "enter"
        $opened = [bool](Wait-AppPage -Navigated -Kind "note $($tn.Release)" -Since $mark -TimeoutSec 6 -PassThru)
        Hold-For 1.5 -Reason "the page's entrance animation"
        $page = Shot "search-whole-title-opened"
        $ok = $releaseFirst -and $guideFirst -and $opened
        Add-Result -Id "PF2" -Title "A note titled like the query is listed first" -Expect "the command line's first hit is the note named like the query, for both titles; the toolbar's first suggestion opens it" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($listed, $page) -Output $run.Output `
            -Observed "the command line: first hit for '$($tn.Release)' is that note: $releaseFirst; for '$($tn.Guide)': $guideFirst; the toolbar's field typed '$($tn.Release)', Down, Enter opened that note: $opened; read the screenshots: 1 the suggestions under the field with the note '$($tn.Release)' as the first row under 'Notes', the other workflow note and the other hits behind it; 2 the note it opened"
    } finally {
        Stop-GuestApp
        Set-GuestSetting "backdrop.txt" "(none)" prefs
        Restore-GuestPanes $panesBefore
        Complete-TnCase "PF2"
    }
}

# SN1: a diagram's source is no search text (a defect older than 0.9.1, seen in the 0.10.0 full pass
# on the Search page of SY1: a hit's text read `alpha.yml"] w1["gamma.yml"] e0 w0 e0 w1`). The index
# held a note's raw text, so a search could answer from the lines between a note's ```mermaid fences.
# Now `index_notes` (crates\cl-wiki\src\service.rs) leaves those lines out. The demo wiki's guide
# note "From Push to Release" has a flowchart; the word "flowchart" stands nowhere else in that wiki,
# so on 0.9.1 the search for it answers with the diagram's source, and now with no such hit. The
# second query is a file name that the diagram's nodes hold too.
Test-Case "SN1" "A diagram's source is no search text" "'codelore search' in a wiki with a flowchart lists no hit whose text is the diagram's source, for 'flowchart' and for 'release.yml'" {
    Initialize-TnDemo
    try {
        $run = Invoke-GuestScript -TimeoutSec 300 -Script (@'
Set-Location '{{DIR}}'
$with = @(Get-ChildItem 'obsidian' -Recurse -Filter '*.md' | Where-Object { (Get-Content $_.FullName -Raw) -match '(?m)^```mermaid' })
"notes with a diagram: $($with.Count) ($(($with | ForEach-Object { $_.BaseName }) -join ', '))"
foreach ($query in 'flowchart', 'release.yml') {
    $json = (& '{{EXE}}' --json search $query --limit 10 2>&1 | ForEach-Object { "$_" }) -join "`n"
    $snippets = @([regex]::Matches($json, '"snippet"\s*:\s*"((?:[^"\\]|\\.)*)"') | ForEach-Object { $_.Groups[1].Value })
    $raw = @($snippets | Where-Object { $_ -match '-->|\[\\"|\\"\]|flowchart (LR|TD|TB)' })
    "hits of '$query': $($snippets.Count)"
    "diagram source in the hits of '$query': $($raw.Count)"
    $raw | Select-Object -First 2 | ForEach-Object { "raw text: $_" }
}
$global:LASTEXITCODE = 0
'@).Replace('{{DIR}}', $tnDir).Replace('{{EXE}}', "$guestTarget\codelore.exe")
        $read = { param($key) if ($run.Output -match "(?m)^$([regex]::Escape($key)): (\d+)") { [int]$Matches[1] } else { -1 } }
        $with = & $read "notes with a diagram"
        $rawFlow = & $read "diagram source in the hits of 'flowchart'"
        $rawFile = & $read "diagram source in the hits of 'release.yml'"
        $hitsFile = & $read "hits of 'release.yml'"
        $status = if ($with -lt 1 -or $rawFlow -lt 0 -or $rawFile -lt 0) { "fail" } elseif ($rawFlow -eq 0 -and $rawFile -eq 0 -and $hitsFile -ge 1) { "pass" } else { "fail" }
        $why = if ($with -lt 1) { "the demo wiki has no note with a diagram, so the case proves nothing: " } elseif ($rawFlow -lt 0 -or $rawFile -lt 0) { "the guest script printed no result: " } else { "" }
        Add-Result -Id "SN1" -Title "A diagram's source is no search text" -Expect "no hit's text holds diagram source (an arrow, a node's bracket and quote, 'flowchart LR'); 'release.yml' still has hits" `
            -Status $status -Output $run.Output `
            -Observed "${why}notes of the demo wiki with a mermaid diagram: $with; 'codelore --json search flowchart': $(& $read "hits of 'flowchart'") hits, $rawFlow with diagram source in their text; 'release.yml': $hitsFile hits, $rawFile with diagram source"
    } finally {
        Complete-TnCase "SN1"
    }
}

# PF3: "To explain" opens scrolled to its top; the Tests page's file column is the widest; a note's
# code block text is as large as inline code. The last two are for the eye; the first is decided by
# the picture not moving when the wheel turns up. On cl-core, whose list of waiting notes is long.
Test-Case "PF3" "To explain opens at its top; the Tests page and a code block" "'Show waiting notes' from a note scrolled down opens the page at its top; the Tests page and a note's code blocks are drawn for the eye" {
    if (-not $noteName) { throw "D2 produced no note to open" }
    $panesBefore = Get-GuestPanes
    try {
        Set-GuestSetting "backdrop.txt" "off" prefs
        Set-GuestSetting "sidebar.txt" "shown" prefs
        Set-GuestSetting "details.txt" "shown" prefs
        $at = { param($file) Join-Path $shots $file }
        $code = Show-DemoPage -Dir $guestRepo -View "Build and Test" -Kind "note Build and Test" -Name "code-blocks"
        $info = $code.Info
        $body = @(($info.Left + [int](300 * $info.Scale)), ($info.Top + [int](120 * $info.Scale)), [int](380 * $info.Scale), [int](400 * $info.Scale))
        # Down the long note, then the palette's page of waiting notes.
        Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + [int]($info.Height / 2))
        Wait-ScreenSettled -TimeoutSec 1
        Send-Scroll -12; Wait-ScreenSettled -TimeoutSec 3
        $scrolledDown = Shot "note-scrolled-down"
        Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
        Send-Text "show waiting notes"; Wait-ScreenSettled -TimeoutSec 2
        $mark = Get-AppLogMark
        Send-Keys "enter"
        $drawn = [bool](Wait-AppPage -Navigated -Kind "waiting" -Since $mark -TimeoutSec 10 -PassThru)
        Hold-For 1.5 -Reason "the page's entrance animation"
        Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + [int]($info.Height / 2))
        Wait-ScreenSettled -TimeoutSec 3
        $opened = Shot "waiting-opened"
        Send-Scroll 20; Wait-ScreenSettled -TimeoutSec 3
        $top = Shot "waiting-wheel-up"
        $stayed = (Get-ImageChange (& $at $opened) (& $at $top) -Region $body) -le 0.005
        Send-Scroll -6; Wait-ScreenSettled -TimeoutSec 3
        $down = Shot "waiting-wheel-down"
        $scrolls = (Get-ImageChange (& $at $top) (& $at $down) -Region $body) -ge 0.01
        # The Tests page, from the palette.
        Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
        Send-Text "show tests"; Wait-ScreenSettled -TimeoutSec 2
        $mark = Get-AppLogMark
        Send-Keys "enter"
        $testsDrawn = [bool](Wait-AppPage -Navigated -Kind "generated" -Since $mark -TimeoutSec 10 -PassThru)
        Hold-For 1.5 -Reason "the page's entrance animation"
        Wait-ScreenSettled -TimeoutSec 3
        $tests = Shot "tests-page-columns"
        $status = if ($drawn -and $testsDrawn -and $stayed -and $scrolls) { "pass" } elseif ($drawn -and $testsDrawn -and $stayed) { "note" } else { "fail" }
        Add-Result -Id "PF3" -Title "To explain opens at its top; the Tests page and a code block" -Expect "the page of waiting notes opens at its top after the note was scrolled down: a turn of the wheel up changes nothing; the Tests page and the code blocks are drawn" `
            -Status $status -Shots @($code.Shot, $scrolledDown, $opened, $top, $down, $tests) `
            -Observed "palette 'show waiting notes' from 'Build and Test' scrolled down 12 notches: the page was drawn $drawn; a turn of the wheel up (20 notches) left the page as it opened: $stayed; the list scrolls (6 notches down changed it): $scrolls$(if (-not $scrolls) { ' (it is not long enough to scroll here, so the check is weaker: the status is note)' }); the Tests page drawn: $testsDrawn; read the screenshots in order: 1 'Build and Test' at its top, its code blocks in a monospace text as large as the inline code of the sentences around them (the same height of letter, not smaller); 2 the note scrolled down; 3 the page of waiting notes just opened, its heading and stat tiles in view (the top of the page, not the middle of the list); 4 the same after the wheel up, the same picture as the third; 5 the list scrolled a little; 6 the Tests page: the first column (the test file's path, in the code font), no name broken inside (a path breaks only after a '/'), then Kind, Tests and Run with; a table wider than the pane scrolls sideways, so the last column may be cut"
    } finally {
        Stop-GuestApp
        Set-GuestSetting "backdrop.txt" "(none)" prefs
        Restore-GuestPanes $panesBefore
    }
}

# ---------------------------------------------------------------- KY1, keys: tabs and typeahead
# 0.9.0 keeps one tab stop for the tab bar and the keys Ctrl+Tab and Ctrl+Shift+Tab walk through the
# tabs; a closed select whose choices apply at once (Theme, Zoom, App log level, Notes per session)
# picks the choice that the typed letters start. G2 only sent Ctrl+Tab and left it to the eye. The keys
# are the VM's own keyboard, as a hand's. The tabs differ in what they hold (the wiki map in the
# first, the page of code health in the second), so a switch shows in the picture.
Test-Case "KY1" "Ctrl+Tab between tabs, and typeahead in a select" "Ctrl+Tab and Ctrl+Shift+Tab switch between two tabs; typing 'Ayu Mi' and then 'GitHub L' on the closed Theme select picks Ayu Mirage and GitHub Light" {
    $themeBefore = Get-GuestSetting "theme.txt" prefs
    $tabsBefore = Get-GuestSetting "tabs.txt" prefs
    $panesBefore = Get-GuestPanes
    $taken = @()
    try {
        Set-GuestSetting "backdrop.txt" "off" prefs
        Set-GuestSetting "tabs.txt" "(none)" prefs
        Set-GuestSetting "theme.txt" "(none)" prefs
        Set-GuestSetting "sidebar.txt" "shown" prefs
        Set-GuestSetting "details.txt" "shown" prefs
        Stop-GuestApp
        Start-GuestApp -Arguments $guestRepo, "_HOME"
        Wait-AppPage -TimeoutSec 15
        Hold-For 1.5 -Reason "the page's entrance animation"
        $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
        $body = @(($info.Left + [int](300 * $info.Scale)), ($info.Top + [int](130 * $info.Scale)), [int](($info.Width - 580) * $info.Scale), [int](($info.Height - 150) * $info.Scale))
        $at = { param($file) Join-Path $shots $file }
        $park = { Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + 17) }
        # A second tab holding another page.
        Send-Keys "ctrl+t"; Wait-ScreenSettled -TimeoutSec 3
        Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
        Send-Text "show code health"; Wait-ScreenSettled -TimeoutSec 2
        $mark = Get-AppLogMark
        Send-Keys "enter"
        [void](Wait-AppPage -Navigated -Kind "generated" -Since $mark -TimeoutSec 10 -PassThru)
        Hold-For 1.5 -Reason "the page's entrance animation"
        & $park; Wait-ScreenSettled -TimeoutSec 3
        $second = Shot "tabs-second"; $taken += $second
        Send-Keys "ctrl+tab"; Wait-ScreenSettled -TimeoutSec 3
        & $park; Wait-ScreenSettled -TimeoutSec 2
        $first = Shot "tabs-ctrl-tab"; $taken += $first
        Send-Keys "ctrl+shift+tab"; Wait-ScreenSettled -TimeoutSec 3
        & $park; Wait-ScreenSettled -TimeoutSec 2
        $backTo = Shot "tabs-ctrl-shift-tab"; $taken += $backTo
        $moved = (Get-ImageChange (& $at $second) (& $at $first) -Region $body) -ge 0.03
        $returned = (Get-ImageChange (& $at $second) (& $at $backTo) -Region $body) -le 0.01
        # Typeahead on the closed Theme select of Settings > Appearance (its list opens at the
        # select's middle: the card ends 47 px inside a narrow window and the select is 360 wide).
        Stop-GuestApp
        Start-GuestApp -Arguments $guestRepo, "settings:appearance"
        Wait-AppPage -TimeoutSec 15
        Hold-For 1.5 -Reason "the page's entrance animation"
        $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
        $cardRight = [math]::Min(1040, $info.Width / $info.Scale - 47)
        $selectX = $info.Left + [int](($cardRight - 17 - 180) * $info.Scale); $selectY = $info.Top + [int](198 * $info.Scale)
        & $park; Wait-ScreenSettled -TimeoutSec 2
        $closed = Shot "theme-select-closed"; $taken += $closed
        Send-RestedClick -X $selectX -Y $selectY; Wait-ScreenSettled -TimeoutSec 2
        $listed = Shot "theme-select-open"; $taken += $listed
        $opens = (Get-ImageChange (& $at $closed) (& $at $listed)) -ge 0.01
        $picked = @()
        foreach ($typed in @(@("Ayu Mi", "Ayu Mirage"), @("GitHub L", "GitHub Light"))) {
            if (-not $opens) { break }
            # The list is open after the first click; shut it, then type on the closed select.
            if ($typed[0] -ne "Ayu Mi") { Send-RestedClick -X $selectX -Y $selectY; Wait-ScreenSettled -TimeoutSec 2 }
            Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 2
            # As key presses: Send-Text's letters reach a text input but no key-down listener (Send-KeyText).
            Send-KeyText $typed[0]
            $got = [bool](Wait-Until -What "theme.txt holds '$($typed[1])' after typing '$($typed[0])' on the closed select" -TimeoutSec 5 -IntervalMs 500 { (Get-GuestSetting "theme.txt" prefs) -eq $typed[1] })
            Wait-ScreenSettled -TimeoutSec 2
            $taken += Shot ("theme-typeahead-" + ($typed[1] -replace ' ', '-').ToLower())
            $picked += "'$($typed[0])' -> $(if ($got) { $typed[1] } else { Get-GuestSetting 'theme.txt' prefs })"
        }
        $typeahead = $opens -and @($picked | Where-Object { $_ -match "-> (Ayu Mirage|GitHub Light)$" }).Count -eq 2
        $ok = $moved -and $returned -and $typeahead
        Add-Result -Id "KY1" -Title "Ctrl+Tab between tabs, and typeahead in a select" -Expect "Ctrl+Tab shows the other tab, Ctrl+Shift+Tab the first again; typing a theme's first letters on the closed select writes that theme" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Shots $taken `
            -Observed "two tabs (the wiki map, and the code health page opened in the second): Ctrl+Tab changed the page body: $moved; Ctrl+Shift+Tab brought the second tab's page back: $returned; the Theme select opened by a click at ($selectX,$selectY): $opens$(if (-not $opens) { ' (it did not: read the picture for where the select is now)' }); typed on the closed select (after Escape): $($picked -join '; '); read the screenshots in order: 1 the second tab's page (code health table); 2 after Ctrl+Tab the first tab (the wiki map), its tab lit; 3 after Ctrl+Shift+Tab the second tab again, as the first picture; 4 Settings > Appearance with the Theme select closed; 5 the select's list open; 6 the theme Ayu Mirage applied after typing 'Ayu Mi' (a dark blue-grey window), the select reading Ayu Mirage; 7 GitHub Light applied after 'GitHub L'"
    } finally {
        Stop-GuestApp
        Set-GuestSetting "theme.txt" $themeBefore prefs
        Set-GuestSetting "tabs.txt" $tabsBefore prefs
        Set-GuestSetting "backdrop.txt" "(none)" prefs
        Restore-GuestPanes $panesBefore
    }
}

# ---------------------------------------------------------------- FC1, the find card in a narrow pane
# In Edit mode the find card floats over the preview, and the preview is narrow while both side panes
# are open (at 992 px) or the editor has half the window: the card must stay inside the preview and
# hold the field and the close button only; as the pane widens, the counter comes back first and then
# the step buttons. The card is found as the topmost thing that differs between the page with the card
# open and with it closed (a band 40 px high from its top edge), so that its width can be measured
# and compared; FB1 left all of it to the eye. The wide state is a window of 1400 px where the
# screen has room, else both panes hidden, as FB1 does it. Enter and Shift+Enter step.
Test-Case "FC1" "The find card in a narrow pane" "at 992 px in Edit mode the card stays inside the preview and is narrower than when the pane is wide, where the counter and the step buttons are back; Enter and Shift+Enter step" {
    if (-not $noteName) { throw "D2 produced no note to open" }
    $panesBefore = Get-GuestPanes
    $taken = @()
    $at = { param($file) Join-Path $shots $file }
    try {
        Stop-GuestApp
        Set-GuestSetting "backdrop.txt" "off" prefs
        Set-GuestSetting "sidebar.txt" "shown" prefs
        Set-GuestSetting "details.txt" "shown" prefs
        Start-GuestApp -Arguments $guestRepo, "edit:$noteName"
        Wait-AppPage -TimeoutSec 15
        Hold-For 1.5 -Reason "the page's entrance animation"
        $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
        if (-not $info) { throw "the app has no window" }
        $screenWidth = $info.Screen.Width
        $measure = {
            param($label)
            $info = Get-GuestWindowInfo "codelore-app"
            Send-Click -X ($info.Left + [int]($info.Width - 120 * $info.Scale)) -Y ($info.Top + [int](300 * $info.Scale))
            Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + 17)
            Wait-ScreenSettled -TimeoutSec 2
            $closed = Shot "find-$label-closed"
            Send-Keys "ctrl+f"; Wait-ScreenSettled -TimeoutSec 2
            $open = Shot "find-$label-open"
            $region = @(($info.Left + [int](280 * $info.Scale)), ($info.Top + [int](34 * $info.Scale)), [int](($info.Width - 280) * $info.Scale), [int](($info.Height - 34) * $info.Scale))
            $box = Get-ChangedBounds -A (& $at $closed) -B (& $at $open) -Region $region -Band ([int](40 * $info.Scale))
            Send-Text "the"; Wait-ScreenSettled -TimeoutSec 2
            $typed = Shot "find-$label-typed"
            Send-Keys "enter"; Wait-ScreenSettled -TimeoutSec 2
            $next = Shot "find-$label-enter"
            Send-Keys "shift+enter"; Wait-ScreenSettled -TimeoutSec 2
            $previous = Shot "find-$label-shift-enter"
            # Each key must move the current mark. Shift+Enter is not compared with the
            # picture before Enter: when Enter scrolls the next mark into view, the view
            # stays there after Shift+Enter (both marks are visible), so only the mark's
            # colour changes back.
            $steps = (Get-ImageChange (& $at $typed) (& $at $next) -Region $region) -ge 0.0005
            $steps = $steps -and (Get-ImageChange (& $at $next) (& $at $previous) -Region $region) -ge 0.0005
            Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 1
            [pscustomobject]@{ Shots = @($open, $typed, $next, $previous); Box = $box; Steps = $steps; Info = $info }
        }
        $narrow = & $measure "narrow"
        $taken += $narrow.Shots
        $wideBy = "a window of 1400 px"
        if ($screenWidth -ge 1432) {
            $info = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 1400 -Height 688
            Wait-ScreenSettled -TimeoutSec 3
        } else {
            # A screen of 1024 px has no room for a wider window: hide both panes instead.
            $wideBy = "both panes hidden (the screen is $screenWidth px wide)"
            Send-Keys "ctrl+alt+b"; Wait-ScreenSettled -TimeoutSec 3
            Send-Keys "ctrl+b"; Wait-ScreenSettled -TimeoutSec 3
        }
        $wide = & $measure "wide"
        $taken += $wide.Shots
        $s = $narrow.Info.Scale
        $inside = $narrow.Box -and $narrow.Box.Right -le ($narrow.Info.Left + $narrow.Info.Width - [int](260 * $s) + [int](4 * $s))
        $grows = $narrow.Box -and $wide.Box -and $wide.Box.Width -ge $narrow.Box.Width + [int](50 * $s)
        $ok = $inside -and $grows -and $narrow.Steps -and $wide.Steps
        Add-Result -Id "FC1" -Title "The find card in a narrow pane" -Expect "narrow: the card ends before the details pane; wide: the card is at least 50 px wider; Enter and Shift+Enter step in both" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Shots $taken `
            -Observed "'$noteName' in Edit mode; narrow (992 px, both panes open): the card is $(if ($narrow.Box) { "$($narrow.Box.Width) px wide, its right edge $($narrow.Box.Right - $narrow.Info.Left) px from the client's left (the details pane starts $([int]($narrow.Info.Width - 260 * $s)) px)" } else { 'not found' }), inside the preview: $inside; wide ($wideBy): $(if ($wide.Box) { "$($wide.Box.Width) px wide" } else { 'not found' }), wider by at least 50 px: $grows; Enter and Shift+Enter stepped the marks: narrow $($narrow.Steps), wide $($wide.Steps); read the screenshots, four of each state (open: empty at 992 px, and in the wide state holding the last query 'the', selected, because the bar keeps it; typed 'the'; Enter; Shift+Enter): at 992 px the card is the field and the close button only, at the preview's top right, inside the preview, never over the editor or the details pane; in the wide state it also holds the counter (such as 3/12) and then the step buttons; Enter lights the next mark, Shift+Enter the one before"
    } finally {
        Stop-GuestApp
        Set-GuestSetting "backdrop.txt" "(none)" prefs
        Restore-GuestPanes $panesBefore
    }
}

# ---------------------------------------------------------------- EF1 to EF3, the app's efficiency mode (0.10.0, a755ce3)
# While the app is idle, its own process gets what Task Manager's "Efficiency mode" (the green leaf)
# sets: idle priority and EcoQoS (win32::set_efficiency_mode), and its animations stand still
# (motion::refresh). Idle is: the window minimized or hidden in the tray, at once; or on screen
# without the focus, and with no pointer over it, for 30 s (UNFOCUSED_GRACE in efficiency.rs). The
# focus, the window back on screen, the pointer over the window, or a press of a button on the tray
# icon wake it at once; a press on the tray icon keeps it awake for 10 s (TRAY_GRACE). The backend,
# codelore.exe, keeps Normal priority, also when the app starts it while idle (a child inherits the
# idle priority, so the app names NORMAL_PRIORITY_CLASS for it) and after an update's relaunch.
#
# What the script decides is what a program can read: the priority class and EcoQoS of the app and
# of the backend, through guest\efficiency.ps1 (one JSON line for the processes of the names given:
# GetPriorityClass, and GetProcessInformation with ProcessPowerThrottling, EcoQoS being the flag
# PROCESS_POWER_THROTTLING_EXECUTION_SPEED in its control and state masks). That the animations stand
# still is not checked here: a page at rest does not move while awake either, so no picture shows it
# (the pictures of the idle window show that it stays drawn whole). The rig does not set CODELORE_BACKDROP_DRIFT, which keeps
# the animations running while idle (motion.rs) and changes nothing else (priority and EcoQoS are
# set either way): in these cases the animations stand still while the app is idle, as for a user.
#
# Where the deadlines come from: the minimize, the close button and the pointer act at once (a few
# seconds cover a slow guest and the click's own wait); the focus lost to the taskbar turns the app
# idle 30 s later, so it must still be awake at 20 s and idle by 41 s (the 30 s are held, not
# waited for); a press on the tray icon wakes it for 10 s, so it is awake after the press and idle
# again within 16 s of the menu being closed. The holds are exact: they time a 30 s grace and must
# not stretch with -Pace.
function Get-GuestEfficiency {
    param(
        [string[]]$Name = @("codelore-app", "codelore"),
        # Wait until the first process named -Of is "idle" (Idle priority and EcoQoS) or "normal".
        [ValidateSet("", "idle", "normal")][string]$Until = "",
        [string]$Of = "codelore-app",
        [double]$TimeoutSec = 0,
        [string]$What = ""
    )
    # The script travels as text through the helper's in-process lane (no new powershell.exe for each
    # look); its parameters are filled in the call.
    $source = [System.IO.File]::ReadAllText((Join-Path $PSScriptRoot "guest\efficiency.ps1"))
    $encoded = [Convert]::ToBase64String([System.Text.Encoding]::UTF8.GetBytes($source))
    $limit = $TimeoutSec * $Pace
    $seconds = $limit.ToString([System.Globalization.CultureInfo]::InvariantCulture)
    $call = "& ([scriptblock]::Create([System.Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('$encoded')))) -Names '$($Name -join ',')' -Until '$Until' -Of '$Of' -TimeoutSec $seconds"
    $run = Invoke-GuestScript -InProcess -TimeoutSec ([int][math]::Ceiling($limit) + 60) -Script $call
    if ($run.Output -notmatch '(?m)^efficiency=(.*)$') { throw "the guest's efficiency helper printed no result: $($run.Output) $($run.Stderr)" }
    $state = $Matches[1] | ConvertFrom-Json
    $programs = @($state.programs)
    if ($Until) { Write-Timing -Kind wait -What $(if ($What) { $What } else { "$Of is $Until" }) -Sec $state.seconds -Deadline $limit -Met $state.reached }
    [pscustomobject]@{
        Reached = [bool]$state.reached; Seconds = [double]$state.seconds; Programs = $programs
        App = @($programs | Where-Object { $_.name -eq "codelore-app" } | Select-Object -First 1)[0]
        Backends = @($programs | Where-Object { $_.name -eq "codelore" })
    }
}

# A program's state in words: "Idle priority, EcoQoS on (control 1, state 1)".
function Format-Efficiency {
    param($Program)
    if (-not $Program) { return "not running" }
    "$($Program.priority) priority, EcoQoS $(if ($Program.eco) { 'on' } else { 'off' }) (control $($Program.control), state $($Program.state))$(if ($Program.error) { ", Windows said: $($Program.error)" })"
}

# Whether every backend process listed (the one with the process id -ProcessId when given) has Normal
# priority and no EcoQoS, and at least one is listed.
function Test-EfficiencyBackend {
    param($State, [int]$ProcessId = 0)
    $backends = @($State.Backends | Where-Object { -not $ProcessId -or $_.pid -eq $ProcessId })
    if ($backends.Count -eq 0) { return $false }
    -not @($backends | Where-Object { $_.priority -ne "Normal" -or $_.eco }).Count
}

# The checks of an efficiency case, in the order made: -What says what was checked, -Detail what was read.
function Get-EfficiencyVerdict {
    param($Checks)
    $failed = @($Checks | Where-Object { -not $_.Ok })
    [pscustomobject]@{
        Status = $(if ($failed.Count -eq 0) { "pass" } else { "fail" })
        Text = (@($Checks | ForEach-Object { "$($_.What): $(if ($_.Ok) { 'ok' } else { 'FAILED' }) ($($_.Detail))" }) -join "; ")
    }
}

# What each of EF1 to EF3 needs from the others: the install (C1, C5; with -Hardened S1, C1, C5, S3, D1).
# Each starts the app on Home of the guest's copy of cl-core, which needs no wiki.
Test-Case "EF1" "Efficiency mode: in front, minimized, restored" "in front with the focus the app is at Normal priority without EcoQoS; minimized it is Idle with EcoQoS within seconds and its backend keeps Normal; restored the app is Normal again" {
    $checks = [System.Collections.Generic.List[object]]::new()
    $check = { param($what, $ok, $detail) $checks.Add([pscustomobject]@{ What = $what; Ok = [bool]$ok; Detail = $detail }) }
    $taken = @()
    try {
        Stop-GuestApp
        Start-GuestApp -Arguments $guestRepo, "home:"
        [void](Wait-AppPage -TimeoutSec 20)
        Hold-For 1.5 -Reason "the page's entrance animation"
        # a. In front, with the focus (Start-GuestApp gave it): awake. The backend the app started: Normal.
        $front = Get-GuestEfficiency -Until normal -TimeoutSec 5 -What "the app in front is at Normal priority"
        $taken += Shot "efficiency-in-front"
        & $check "in front: the app is Normal without EcoQoS" $front.Reached (Format-Efficiency $front.App)
        & $check "in front: the backend is Normal without EcoQoS" (Test-EfficiencyBackend $front) "$(@($front.Backends).Count) backend process(es): $(($front.Backends | ForEach-Object { "pid $($_.pid) " + (Format-Efficiency $_) }) -join ' / ')"
        # b. Minimized with the title bar's button: idle at once. The pointer goes to the screen's corner,
        # away from the window, so that nothing over it wakes the app while it is minimized.
        $at = Send-TitleBarClick "minimize"
        $screen = Get-GuestScreenSize
        Move-Pointer -X ($screen.Width - 4) -Y ($screen.Height - 4)
        $minimized = Get-GuestWindowInfo "codelore-app"
        $min = Get-GuestEfficiency -Until idle -TimeoutSec 5 -What "the minimized app is Idle with EcoQoS"
        $taken += Shot "efficiency-minimized"
        & $check "minimized: the click on the title bar's button at $at minimized the window" ($minimized -and $minimized.Minimized) (Format-Window $minimized)
        & $check "minimized: the app is Idle with EcoQoS within 5 s" $min.Reached "after $($min.Seconds) s of looking: $(Format-Efficiency $min.App)"
        & $check "minimized: the backend keeps Normal without EcoQoS" (Test-EfficiencyBackend $min) "$(($min.Backends | ForEach-Object { "pid $($_.pid) " + (Format-Efficiency $_) }) -join ' / ')"
        # The backend that ends while the app is idle is EF3's: with the window minimized or hidden the
        # app tells its "Reconnected" through Windows, and that notification lies over the tray's
        # flyout for the next seconds (in the 0.10.0 full pass EF2's clicks on the tray icon hit it).
        # Back: Alt+Tab, as W2 does it, and again when the first one did not bring it.
        Send-Keys "alt+tab"; Wait-ScreenSettled -TimeoutSec 4
        $restored = Get-GuestWindowInfo "codelore-app"
        if ($restored -and $restored.Minimized) {
            Send-Keys "alt+tab"; Wait-ScreenSettled -TimeoutSec 4
            $restored = Get-GuestWindowInfo "codelore-app"
        }
        $woke = Get-GuestEfficiency -Until normal -TimeoutSec 5 -What "the restored app is at Normal priority"
        Move-PointerToPage $restored
        $taken += Shot "efficiency-restored"
        & $check "restored: the window is back on screen" ($restored -and -not $restored.Minimized) (Format-Window $restored)
        & $check "restored: the app is Normal without EcoQoS within 5 s" $woke.Reached "after $($woke.Seconds) s of looking: $(Format-Efficiency $woke.App)"
        $verdict = Get-EfficiencyVerdict $checks
        Add-Result -Id "EF1" -Title "Efficiency mode: in front, minimized, restored" -Expect "Normal in front; Idle with EcoQoS minimized; the backend always Normal; Normal again restored" `
            -Status $verdict.Status -Shots $taken -Output $verdict.Text `
            -Observed "$($verdict.Text); read the screenshots in order: 1 the app in front on Home with its page drawn; 2 the app minimized: no CodeLore window on the screen, its button in the taskbar; 3 the window back where it was, the page drawn and not frozen half way through an entrance (the animations stood still while it was minimized and run again); no CODELORE_BACKDROP_DRIFT is set, so the animations are still while idle"
    } finally {
        Stop-GuestApp
    }
}

# A press of a button on the tray icon wakes the app for 10 s (TRAY_GRACE), also with the window
# hidden; the left button also shows the window. The menu of the right button is the app's own, so it
# is photographed and closed with Escape, as TR4 does.
Test-Case "EF2" "Efficiency mode: closed to the tray, woken by the tray icon" "with the window hidden in the tray the app is Idle with EcoQoS and its backend Normal; a right click on the tray icon wakes it for about 10 s; a left click shows the window and keeps it awake" {
    $checks = [System.Collections.Generic.List[object]]::new()
    $check = { param($what, $ok, $detail) $checks.Add([pscustomobject]@{ What = $what; Ok = [bool]$ok; Detail = $detail }) }
    $taken = @()
    try {
        Stop-GuestApp
        Start-GuestApp -Arguments $guestRepo, "home:"
        [void](Wait-AppPage -TimeoutSec 20)
        Hold-For 1.5 -Reason "the page's entrance animation"
        $front = Get-GuestEfficiency -Until normal -TimeoutSec 5 -What "the app in front is at Normal priority"
        & $check "in front: the app is Normal without EcoQoS" $front.Reached (Format-Efficiency $front.App)
        # c. The title bar's close button hides the window; the app stays in the tray.
        $at = Send-TitleBarClick "close"
        $hiddenWindow = Get-GuestWindowInfo "codelore-app"
        $hidden = Get-GuestEfficiency -Until idle -TimeoutSec 5 -What "the app hidden in the tray is Idle with EcoQoS"
        $taken += Shot "efficiency-hidden-in-tray"
        & $check "hidden: the click on the close button at $at left no window on screen" (-not $hiddenWindow) $(if ($hiddenWindow) { Format-Window $hiddenWindow } else { "no window on screen" })
        & $check "hidden: the app is Idle with EcoQoS within 5 s" $hidden.Reached "after $($hidden.Seconds) s of looking: $(Format-Efficiency $hidden.App)"
        & $check "hidden: the backend keeps Normal without EcoQoS" (Test-EfficiencyBackend $hidden) "$(($hidden.Backends | ForEach-Object { "pid $($_.pid) " + (Format-Efficiency $_) }) -join ' / ')"
        # A right click: a button goes down on the icon, the menu opens, the window stays hidden. The app
        # is awake for 10 s (the documented grace), and idle again once nothing else happens.
        $icon = Send-GuestTrayClick -Button right
        $pressedAt = Get-Date
        $menuAwake = Get-GuestEfficiency -Until normal -TimeoutSec 5 -What "a right click on the tray icon wakes the app"
        $taken += Shot "efficiency-tray-menu-awake"
        Send-Keys "esc"; Wait-ScreenSettled -TimeoutSec 1
        $stillHidden = -not (Get-GuestWindowInfo "codelore-app")
        $again = Get-GuestEfficiency -Until idle -TimeoutSec 16 -What "the app is idle again after the tray's 10 s"
        $afterPress = [math]::Round(((Get-Date) - $pressedAt).TotalSeconds, 1)
        & $check "tray: the right click at ($($icon.X),$($icon.Y)) woke the app (Normal without EcoQoS) within 5 s" $menuAwake.Reached "after $($menuAwake.Seconds) s of looking: $(Format-Efficiency $menuAwake.App)"
        & $check "tray: the window stayed hidden (the right button only opens the menu)" $stillHidden $(if ($stillHidden) { "no window on screen" } else { "a window is on screen" })
        & $check "tray: the app is Idle again within 16 s of the menu being closed" $again.Reached "$afterPress s after the press, $(Format-Efficiency $again.App)"
        # A left click shows the window: awake, in front.
        $icon = Send-GuestTrayClick -Button left
        $shown = Get-GuestEfficiency -Until normal -TimeoutSec 5 -What "a left click on the tray icon wakes the app"
        $info = Get-GuestWindowInfo "codelore-app"
        Move-PointerToPage $info
        $taken += Shot "efficiency-tray-click-shown"
        & $check "tray: the left click at ($($icon.X),$($icon.Y)) showed the window" ($info -and -not $info.Minimized) (Format-Window $info)
        & $check "tray: the app is Normal without EcoQoS within 5 s of the left click" $shown.Reached "after $($shown.Seconds) s of looking: $(Format-Efficiency $shown.App)"
        $verdict = Get-EfficiencyVerdict $checks
        Add-Result -Id "EF2" -Title "Efficiency mode: closed to the tray, woken by the tray icon" -Expect "Idle with EcoQoS in the tray; Normal after a press on the tray icon, Idle again within 16 s; Normal with the window shown by a left click" `
            -Status $verdict.Status -Shots $taken -Output $verdict.Text `
            -Observed "$($verdict.Text); read the screenshots in order: 1 no CodeLore window on the screen (the app is in the tray; the first time, Windows' notification 'CodeLore is still running' may show); 2 the app's tray menu open over the taskbar's corner, its rows from the greyed status lines down to Quit, the window still hidden; 3 the window back in front after the left click, the page drawn"
    } finally {
        Stop-GuestApp
        try { Close-GuestTrayFlyout } catch { }
    }
}

# The window stays on screen but another window has the focus (a click on the empty taskbar, as RV3 and
# SF1 do it), and the pointer is away from it: 30 s later the app turns idle. The pointer over the window,
# without a click, wakes it. The holds are exact: they time the 30 s grace.
Test-Case "EF3" "Efficiency mode: no focus for 30 s, a backend started while idle, woken by the pointer" "a window on screen that lost the focus is awake at 20 s and Idle with EcoQoS after 30 s; a backend it starts while idle has Normal priority; the pointer moved over it, with no click, makes it Normal again within seconds" {
    $checks = [System.Collections.Generic.List[object]]::new()
    $check = { param($what, $ok, $detail) $checks.Add([pscustomobject]@{ What = $what; Ok = [bool]$ok; Detail = $detail }) }
    $taken = @()
    try {
        Stop-GuestApp
        Start-GuestApp -Arguments $guestRepo, "home:"
        [void](Wait-AppPage -TimeoutSec 20)
        Hold-For 1.5 -Reason "the page's entrance animation"
        $window = Set-GuestWindowClient -ProcessName "codelore-app" -Left 16 -Top 12 -Width 992 -Height 688
        if (-not $window) { throw "the app has no window" }
        $front = Get-GuestEfficiency -Until normal -TimeoutSec 5 -What "the app in front is at Normal priority"
        & $check "in front: the app is Normal without EcoQoS" $front.Reached (Format-Efficiency $front.App)
        # d. The taskbar takes the focus; the pointer stays on the taskbar, away from the app's window.
        Send-Click -X 60 -Y ([int](($window.Free.Bottom + $window.Screen.Height) / 2))
        $lostAt = Get-Date
        $info = Get-GuestWindowInfo "codelore-app"
        & $check "unfocused: the click on the taskbar took the focus and left the window on screen" ($info -and -not $info.Minimized -and -not $info.Foreground) $(if ($info) { "on screen, minimized $($info.Minimized), in front $($info.Foreground)" } else { "no window on screen" })
        Hold-For 20 -Exact -Reason "EF3: the window has been without the focus and the pointer for 20 s; the grace is 30 s (UNFOCUSED_GRACE in efficiency.rs), so the app must still be awake"
        $awake = Get-GuestEfficiency
        $awakeAt = [math]::Round(((Get-Date) - $lostAt).TotalSeconds, 1)
        $taken += Shot "efficiency-unfocused-awake"
        & $check "unfocused: the app is still Normal $awakeAt s after the focus was lost" ($awake.App -and $awake.App.priority -eq "Normal" -and -not $awake.App.eco) (Format-Efficiency $awake.App)
        $more = 31 - ((Get-Date) - $lostAt).TotalSeconds
        Hold-For ([math]::Max($more, 1)) -Exact -Reason "EF3: the 30 s of the grace end here (efficiency.rs, UNFOCUSED_GRACE)"
        $idle = Get-GuestEfficiency -Until idle -TimeoutSec 10 -What "the unfocused app is Idle with EcoQoS after its 30 s"
        $idleAt = [math]::Round(((Get-Date) - $lostAt).TotalSeconds, 1)
        $taken += Shot "efficiency-unfocused-idle"
        Hold-For 4 -Exact -Reason "EF3: a second picture of the idle window, 4 s after the first, for the reader to see that nothing moves"
        $taken += Shot "efficiency-unfocused-idle-later"
        & $check "unfocused: the app is Idle with EcoQoS by $idleAt s after the focus was lost (30 s grace plus 10 s)" $idle.Reached "$(Format-Efficiency $idle.App)"
        & $check "unfocused: the backend keeps Normal without EcoQoS" (Test-EfficiencyBackend $idle) "$(($idle.Backends | ForEach-Object { "pid $($_.pid) " + (Format-Efficiency $_) }) -join ' / ')"
        # The backend ends while the app is idle; the app starts a new one at Normal priority (a child
        # inherits the idle priority unless the app names another). The window is on screen here, so
        # the app says "Reconnected" in its own window and sends no Windows notification.
        $backendBefore = Get-GuestBackendState
        if (-not $backendBefore) { throw "no backend.json while the app is open" }
        Stop-GuestBackend
        $backendAfter = Wait-NewBackend -Not $backendBefore.Pid
        $relaunched = Get-GuestEfficiency
        $newPid = if ($backendAfter) { $backendAfter.Pid } else { 0 }
        & $check "relaunch: the app started a new backend after the old one ended" ($backendAfter -and $backendAfter.Pid -ne $backendBefore.Pid -and $backendAfter.Health -eq 200) "backend $($backendBefore.Pid) ended by force; then $($backendAfter.Pid), health $($backendAfter.Health)"
        & $check "relaunch: the app was still idle when the new backend answered (else this proves nothing about a child of an idle app)" ($relaunched.App -and $relaunched.App.priority -eq "Idle" -and $relaunched.App.eco) (Format-Efficiency $relaunched.App)
        & $check "relaunch: the new backend has Normal priority without EcoQoS" (Test-EfficiencyBackend $relaunched $newPid) "pid ${newPid}: $(Format-Efficiency (@($relaunched.Backends | Where-Object { $_.pid -eq $newPid })[0]))"
        # The pointer over the window, no click: awake at once.
        Move-Pointer -X ($window.Left + [int]($window.Width / 2)) -Y ($window.Top + [int]($window.Height / 2))
        $woke = Get-GuestEfficiency -Until normal -TimeoutSec 5 -What "the pointer over the window wakes the app"
        $taken += Shot "efficiency-pointer-woken"
        $after = Get-GuestWindowInfo "codelore-app"
        & $check "pointer: the app is Normal without EcoQoS within 5 s of the pointer moving over its window (no click)" $woke.Reached "after $($woke.Seconds) s of looking: $(Format-Efficiency $woke.App)"
        & $check "pointer: the window still has no focus (the pointer woke it, not the focus)" ($after -and -not $after.Foreground) $(if ($after) { "in front $($after.Foreground)" } else { "no window on screen" })
        $verdict = Get-EfficiencyVerdict $checks
        Add-Result -Id "EF3" -Title "Efficiency mode: no focus for 30 s, a backend started while idle, woken by the pointer" -Expect "Normal at 20 s without the focus; Idle with EcoQoS by 41 s; a backend started while idle is Normal; Normal within 5 s of the pointer over the window" `
            -Status $verdict.Status -Shots $taken -Output $verdict.Text `
            -Observed "$($verdict.Text); read the screenshots in order: 1 the window on screen 20 s after the click on the taskbar, page drawn (that it has no focus is the script's check; the title bar does not show it); 2 the same window after 30 s and 3 four seconds later, both drawn whole as in 1 (a page at rest does not move while awake either, so they do not show that animations stand still; they show that the idle window stays drawn); 4 the pointer in the middle of the window, still without the focus, the page drawn"
    } finally {
        Stop-GuestApp
    }
}

# ---------------------------------------------------------------- GS11 to GS13, pictures for the guide (0.9.1)
# The guide's new pages: a suite note, a workflow note with its Jobs list, a note with a diagram. Each
# is taken at 1536x820 like the others, from the demo repository of TN1; the workflow note is taken
# at its top and scrolled to Jobs.
if ($GuideShots) {
    Test-Case "GS11" "Guide picture: a suite note" "suite-note.png shows a suite note" {
        Initialize-TnDemo
        try {
            $tn = $script:tnNames
            if (-not $tn.Suite -or $tn.Suite -eq "none") { throw "the demo wiki has no suite note: $($tn.Output)" }
            $info = Start-GuidePage -Arguments $tnDir, $tn.Suite
            $shot = Shot "guide-suite-note"
            Save-GuideShot -Name "suite-note.png" -Frame (Join-Path $shots $shot) -Info $info
            Stop-GuestApp
            Add-Result -Id "GS11" -Title "Guide picture: a suite note" -Expect "screenshots\guide\suite-note.png" -Status note -Shots @($shot) `
                -Observed "the note '$($tn.Suite)' of the demo crate at 1536x820; read the picture: the suite note's title, the test files it covers, the commands that run them and what they protect; the See also list continues below the fold, so its last link may be cut"
        } finally {
            Complete-TnCase "GS11"
        }
    }

    Test-Case "GS12" "Guide picture: a workflow note with its Jobs list" "workflow-note.png and workflow-note-jobs.png show a workflow note at its top and scrolled to its Jobs" {
        Initialize-TnDemo
        try {
            $tn = $script:tnNames
            if (-not $tn.Workflow -or $tn.Workflow -eq "none") { throw "the demo wiki has no workflow note: $($tn.Output)" }
            $info = Start-GuidePage -Arguments $tnDir, $tn.Workflow
            [void](Wait-AppPage -Filled diagrams -Since $script:appMark -TimeoutSec 15 -PassThru)
            Wait-ScreenSettled -TimeoutSec 3
            $top = Shot "guide-workflow-top"
            Save-GuideShot -Name "workflow-note.png" -Frame (Join-Path $shots $top) -Info $info
            Move-Pointer -X ($info.Left + [int]($info.Width / 2)) -Y ($info.Top + [int]($info.Height / 2))
            Wait-ScreenSettled -TimeoutSec 1
            Send-Scroll -5; Wait-ScreenSettled -TimeoutSec 3
            $jobs = Shot "guide-workflow-jobs"
            Save-GuideShot -Name "workflow-note-jobs.png" -Frame (Join-Path $shots $jobs) -Info $info
            Stop-GuestApp
            Add-Result -Id "GS12" -Title "Guide picture: a workflow note with its Jobs list" -Expect "screenshots\guide\workflow-note.png, workflow-note-jobs.png" -Status note -Shots @($top, $jobs) `
                -Observed "the note '$($tn.Workflow)' at 1536x820, at its top and after five notches down; read the pictures: the first holds the workflow's Source and Triggers; the second has the Jobs flowchart drawn (build, then test and lint) and the jobs' list under it; use the one that shows the Jobs list whole, and say in the record if neither does"
        } finally {
            Complete-TnCase "GS12"
        }
    }

    Test-Case "GS13" "Guide picture: a note with a diagram" "note-diagram.png shows the note From Push to Release with its diagram drawn" {
        Initialize-TnDemo
        try {
            $tn = $script:tnNames
            if (-not $tn.Guide -or $tn.Guide -eq "none") { throw "the demo wiki has no From Push to Release: $($tn.Output)" }
            $info = Start-GuidePage -Arguments $tnDir, $tn.Guide
            [void](Wait-AppPage -Filled diagrams -Since $script:appMark -TimeoutSec 15 -PassThru)
            Wait-ScreenSettled -TimeoutSec 3
            $shot = Shot "guide-note-diagram"
            Save-GuideShot -Name "note-diagram.png" -Frame (Join-Path $shots $shot) -Info $info
            Stop-GuestApp
            Add-Result -Id "GS13" -Title "Guide picture: a note with a diagram" -Expect "screenshots\guide\note-diagram.png" -Status note -Shots @($shot) `
                -Observed "the note '$($tn.Guide)' at 1536x820; read the picture: the diagram from the events to the workflows is drawn, sharp, its labels readable"
        } finally {
            Complete-TnCase "GS13"
        }
    }
}


# ---------------------------------------------------------------- SE, a stand-in embedding server
# CodeLore runs no model: it asks a server for vectors (README, Search). The
# stand-in is guest\embed-server.ps1, which lists one model and answers
# POST /v1/embeddings with small deterministic vectors. It is chosen as the
# llama.cpp server (llamacpp.url), because that is the embedder that refuses a
# model its list does not hold (cl-embed, check_listed). The settings are
# changed through PUT /v1/settings, the call the Settings page makes; the page
# is photographed with them in force.
$stubPort = 9931
# A model name a user of llama.cpp would see: the guide's picture of the page shows it.
$stubModel = "nomic-embed-text-v1.5"
$stubUrl = "http://localhost:$stubPort"
$stubFolder = "$($script:Vm.GuestDir)\embed"
$stubUp = $false

function Start-EmbedStub {
    New-GuestDirectory $stubFolder
    Copy-ToGuest -Path (Join-Path $PSScriptRoot "guest\embed-server.ps1") -GuestDirectory $script:Vm.GuestDir
    Invoke-GuestScript -Script "Remove-Item '$stubFolder\requests.log' -ErrorAction SilentlyContinue" | Out-Null
    Start-GuestExe -Exe "C:\Windows\System32\conhost.exe" -Arguments "--headless", $powershell, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "$($script:Vm.GuestDir)\embed-server.ps1", "-Folder", $stubFolder, "-Port", "$stubPort", "-Model", $stubModel
    [void](Wait-GuestPort -Port $stubPort -TimeoutSec 6 -What "the stand-in embedding server listens")
    $script:stubUp = $true
    (Invoke-GuestScript -Script "try { (Invoke-WebRequest -UseBasicParsing '$stubUrl/v1/models').Content } catch { 'no answer: ' + `$_.Exception.Message }").Output
}

function Stop-EmbedStub {
    Invoke-GuestScript -Script "try { Invoke-WebRequest -UseBasicParsing '$stubUrl/stop' | Out-Null } catch { }" | Out-Null
    $script:stubUp = $false
}

# How many embeddings requests the stand-in has answered, and with how many texts.
function Get-EmbedStubCount {
    $run = Invoke-GuestScript -Script "`$lines = @(Get-Content '$stubFolder\requests.log' -ErrorAction SilentlyContinue | Where-Object { `$_ -match 'POST /v1/embeddings -> 200' }); `$texts = 0; foreach (`$l in `$lines) { if (`$l -match 'texts=(\d+)') { `$texts += [int]`$Matches[1] } }; `"posts=`$(`$lines.Count) texts=`$texts`""
    if ($run.Output -match "posts=(\d+) texts=(\d+)") { [pscustomobject]@{ Posts = [int]$Matches[1]; Texts = [int]$Matches[2] } } else { throw "could not read the stand-in's log: $($run.Output)" }
}

# Choose an embedder through the backend, as the Settings page does, and
# leave the app open on Settings > Semantic search with it in force. The app
# is started first, to have a backend that knows cl-core; it is started again
# afterwards so that its page is drawn from the new settings. Returns the
# backend's answer to the change.
function Set-GuestEmbedder {
    param([Parameter(Mandatory)][string]$Provider, [string]$Model, [string]$Url)
    Stop-GuestApp
    Start-GuestApp -Arguments $guestRepo, "settings:search"
    Wait-AppPage -TimeoutSec 20
    Hold-For 1.5 -Reason "the page's entrance animation"
    $body = @{ embed = @{ provider = $Provider } }
    if ($Model) { $body.embed.model = $Model }
    if ($Url) { $body[$Provider] = @{ url = $Url } }
    $encoded = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes(($body | ConvertTo-Json -Depth 5 -Compress)))
    $set = Invoke-GuestBackendScript -Script (@'
$body = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{{BODY}}')) | ConvertFrom-Json
Invoke-Backend PUT '/v1/settings' $body
'@).Replace('{{BODY}}', $encoded)
    Stop-GuestApp
    Start-GuestApp -Arguments $guestRepo, "settings:search"
    # The page lists the server's models once they arrive, after the page.
    Wait-AppPage -TimeoutSec 20 -AndFilled models
    Hold-For 1.5 -Reason "the page's entrance animation"
    $set.Output
}

# Guest text for a job that is waited for: starts nothing, only polls.
$jobWait = @'
$deadline = (Get-Date).AddSeconds({{SECONDS}})
do {
    Start-Sleep -Seconds 3
    $job = (Invoke-Backend GET '/v1/embed/job' | ConvertFrom-Json).job
} while ($job -and $job.phase -eq 'embedding' -and (Get-Date) -lt $deadline)
'job: ' + ($job | ConvertTo-Json -Compress)
'@

# The job object of a "job: {...}" line.
function Get-JobLine {
    param([string]$Output)
    if ($Output -match "(?m)^job: (\{.*\})\s*$") { $Matches[1] | ConvertFrom-Json } else { $null }
}

Test-Case "SE1" "A stand-in embedding server: models and vectors" "Settings shows the server's model, a test answers, a reembed stores vectors for every document, and a search embeds the query" {
    $listing = Start-EmbedStub
    $set = Set-GuestEmbedder -Provider "llamacpp" -Model $stubModel -Url $stubUrl
    $shot = Shot "settings-search-stand-in"
    $run = Invoke-GuestBackendScript -TimeoutSec 600 -Script (@'
'models: ' + (Invoke-Backend GET '/v1/settings/embed/models')
'test: ' + (Invoke-Backend POST '/v1/settings/test/embed')
'reembed: ' + (Invoke-Backend POST '/v1/embed/reembed')
'@ + "`n" + $jobWait.Replace('{{SECONDS}}', "300"))
    $job = Get-JobLine $run.Output
    $before = Get-EmbedStubCount
    $search = Invoke-GuestBackendScript -Script @'
$id = Get-RepoId 'cl-core'
$answer = Invoke-Backend GET "/v1/repos/$id/search?q=settings&limit=5"
if ($answer.StartsWith('HTTP error')) { "search: $answer" }
$parsed = if ($answer.StartsWith('[')) { $answer | ConvertFrom-Json } else { @() }
$hits = @($parsed)
"hits: $($hits.Count)"
'@
    $after = Get-EmbedStubCount
    $listed = $run.Output -match '"reachable":\s*true' -and $run.Output -match [regex]::Escape($stubModel)
    $tested = $run.Output -match '"ok":\s*true' -and $run.Output -match '"dimensions":\s*16'
    $stored = $job -and $job.phase -eq "done" -and $job.docs_total -gt 0 -and $job.docs_done -eq $job.docs_total -and $before.Texts -ge $job.docs_done
    $hits = if ($search.Output -match "hits: (\d+)") { [int]$Matches[1] } else { 0 }
    $queried = $after.Posts -gt $before.Posts
    $ok = $listed -and $tested -and $stored -and $hits -gt 0 -and $queried
    Add-Result -Id "SE1" -Title "A stand-in embedding server: models and vectors" -Expect "the model is listed; the test answers with 16 dimensions; the job is done with every document embedded; a search sends the query to the server" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($shot) -Output ("stand-in's /v1/models: $listing`nsettings change: $set`n" + $run.Output + "`n" + $search.Output) `
        -Observed "llama.cpp chosen with the model '$stubModel' at $stubUrl; the server's list shows the model: $listed; Test answered: $tested; job $(if ($job) { "$($job.phase), $($job.docs_done) of $($job.docs_total) documents" } else { 'not read' }), the stand-in answered $($before.Posts) requests with $($before.Texts) texts; a search for 'settings' gave $hits hits and the stand-in then had $($after.Posts) requests (a query is embedded): $queried; read the screenshot: Settings > Semantic search names llama.cpp and $stubModel with no warning"
    if ($GuideShots) {
        # A Test result under the model list, taken after the case has judged what it needs (a Test click
        # before it left the reembed nothing to do). The provider is Llama / llama.cpp, served by the
        # stand-in guest\embed-server.ps1: no real model server runs in this pass.
        $info = Get-GuestWindowInfo "codelore-app"
        if ($info) {
            # The Test button spans about y 710-744 (its centre is 727) in this build, and the page now
            # fits the window: no scroll and no thumb drag (0.9.1's click at y 746 hit the card below
            # the button, and the picture had no result). The click is judged by the stand-in's own
            # log: a Test posts to /v1/embeddings, and the picture is taken after that post.
            $postsBefore = (Get-EmbedStubCount).Posts
            $x, $y = Get-AppPoint -Info $info -X 320 -Y 727
            Send-RestedClick -X $x -Y $y
            $answered = [bool](Wait-Until -What "the stand-in answers the Test click" -TimeoutSec 10 -IntervalMs 500 { (Get-EmbedStubCount).Posts -gt $postsBefore })
            if (-not $answered) { $guideLog.Add("not taken: settings-search.png (the Test click at ($x,$y) sent nothing to the stand-in)") }
            Wait-ScreenSettled -TimeoutSec 8
            # The pointer rests on empty space right of the card: on a control it lights its border.
            $px, $py = Get-AppPoint -Info $info -X 1250 -Y 400
            Move-Pointer -X $px -Y $py
            Wait-ScreenSettled -TimeoutSec 2
            if ($answered) { Save-GuideShot -Name "settings-search.png" -Info $info }
            $guideLog.Add("note: settings-search.png shows the provider Llama / llama.cpp, answered by the stand-in server guest\embed-server.ps1 (model $stubModel); no real model server")
        }
    }
    if ($Only -and $Only -notcontains "SE2") {
        Set-GuestEmbedder -Provider "local" | Out-Null
        Stop-EmbedStub
        Stop-GuestApp
    }
}

# While Settings > Semantic search is on screen and the chosen server does not
# answer, the page says so and asks again by itself, every 3 s at first and
# then less often (settings_view.rs). When the server is back, the page lists
# its models and a toast says "Connected to llama.cpp".
Test-Case "SR1" "The embedding server comes back by itself" "with the stand-in stopped the page says it does not answer; once the stand-in runs again the page lists its model and a toast says 'Connected to llama.cpp'" {
    if (-not $stubUp) { Start-EmbedStub | Out-Null }
    Set-GuestEmbedder -Provider "llamacpp" -Model $stubModel -Url $stubUrl | Out-Null
    Stop-EmbedStub
    Stop-GuestApp
    Start-GuestApp -Arguments $guestRepo, "settings:search"
    Wait-AppPage -TimeoutSec 12
    Hold-For 1.5 -Reason "the page's entrance animation"
    # Windows tells a refused connection after about two seconds, and the page warns
    # only once its question to the backend has that answer: 0.9.1's picture came
    # before it. The backend's own answer here comes after the page's.
    $whileDown = Invoke-GuestBackendScript -Script "'models: ' + (Invoke-Backend GET '/v1/settings/embed/models')"
    $toldDown = $whileDown.Output -match '"reachable":\s*false'
    Wait-ScreenSettled -TimeoutSec 3
    $down = Shot "settings-search-server-down"
    $mark = Get-AppLogMark
    $listing = Start-EmbedStub
    $sheet = Save-ShotBurst "settings-search-server-back" -Seconds 40 -Every 2 -Until { [bool](Get-AppLogSince $mark "toast embed-server") }
    $lines = Get-AppLogSince $mark "toast|Windows notification"
    $toast = [bool]($lines | Where-Object { $_ -match "toast embed-server" })
    $models = Invoke-GuestBackendScript -Script "'models: ' + (Invoke-Backend GET '/v1/settings/embed/models')"
    $reachable = $models.Output -match '"reachable":\s*true'
    Add-Result -Id "SR1" -Title "The embedding server comes back by itself" -Expect "the backend says the stopped server does not answer; the log says 'toast embed-server' after the stand-in starts; the server answers again" `
        -Status $(if ($toldDown -and $toast -and $reachable) { "pass" } else { "fail" }) -Shots @($down, $sheet) -Output ("stand-in's /v1/models: $listing`n" + $models.Output + "`n" + ($lines -join "`n")) `
        -Observed "the stand-in stopped and the app started on Settings > Semantic search; the backend then said the server does not answer: $toldDown; the stand-in started again: the app's log says toast 'embed-server' $toast; the backend reaches the server: $reachable; read the first screenshot: a warning that ends 'CodeLore tries again on its own.' with Refresh; the contact sheet: the toast 'Connected to llama.cpp' and a Model list instead of the text field"
    Stop-GuestApp
    if ($Only -and $Only -notcontains "SE2") {
        Set-GuestEmbedder -Provider "local" | Out-Null
        Stop-EmbedStub
        Stop-GuestApp
    }
}

Test-Case "SE2" "A model the server does not list is refused" "llama.cpp does not list the chosen model: the test, the job and the page say so, and no embeddings request is sent" {
    if (-not $stubUp) { Start-EmbedStub | Out-Null }
    $missing = "vm-embed-missing"
    $set = Set-GuestEmbedder -Provider "llamacpp" -Model $missing -Url $stubUrl
    $shot = Shot "settings-search-model-not-listed"
    $before = Get-EmbedStubCount
    $run = Invoke-GuestBackendScript -TimeoutSec 300 -Script (@'
'test: ' + (Invoke-Backend POST '/v1/settings/test/embed')
'reembed: ' + (Invoke-Backend POST '/v1/embed/reembed')
'@ + "`n" + $jobWait.Replace('{{SECONDS}}', "120"))
    $after = Get-EmbedStubCount
    $job = Get-JobLine $run.Output
    $message = "llama.cpp does not list $missing; choose a model it serves"
    $tested = $run.Output -match '"ok":\s*false' -and $run.Output.Contains($message)
    $failed = $job -and $job.phase -eq "failed" -and "$($job.error)".Contains($message)
    $quiet = $after.Posts -eq $before.Posts
    Add-Result -Id "SE2" -Title "A model the server does not list is refused" -Expect "'$message' from the test and the job; no embeddings request reaches the server" `
        -Status $(if ($tested -and $failed -and $quiet) { "pass" } else { "fail" }) -Shots @($shot) -Output ("settings change: $set`n" + $run.Output) `
        -Observed "chose '$missing', which the stand-in does not list; Test refused with the message: $tested; the job ended $(if ($job) { $job.phase } else { 'unread' }) with it: $failed; embeddings requests at the stand-in before $($before.Posts), after $($after.Posts); read the screenshot: the page shows a warning that llama.cpp does not list $missing, and keeps it selected"
    Set-GuestEmbedder -Provider "local" | Out-Null
    Stop-EmbedStub
    Stop-GuestApp
}

# ---------------------------------------------------------------- real embedding servers, shared helpers
# Every real server (Ollama, llama.cpp, LM Studio, Lemonade, mistral.rs) is
# judged the same way by Measure-RealEmbedder, so that the report can compare
# them: the same five searches, the same repository (cl-core), the same
# samples of memory, processor and graphics card, the same units. One record
# per server is appended to logs\embedders.json.
#
# The searches are phrased by meaning, not by the words of cl-core's code
# (secret.rs, logs.rs and paths.rs, settings.rs, hash.rs), so that vectors have
# something to find that word forms do not.
$embedQueries = @(
    "protecting stored credentials",
    "where log files are kept",
    "reading user settings from disk",
    "hashing text into a vector",
    "what happens when a setting is missing"
)
# What the install and pull cases learned, by "<provider>" and
# "<provider>/<model>": version, installMb, downloadS, installS, modelMb, pullS.
$embedFacts = @{}
$embedRecords = [System.Collections.Generic.List[object]]::new()
$embedLocalRecorded = $false
$embedSamples = "$($script:Vm.GuestDir)\embed-samples"
$embedLogs = "$($script:Vm.GuestDir)\embed-logs"
$embedModels = "$($script:Vm.GuestDir)\models"

function Set-EmbedFact {
    param([string]$Key, [string]$Name, $Value)
    if (-not $script:embedFacts.ContainsKey($Key)) { $script:embedFacts[$Key] = @{} }
    $script:embedFacts[$Key][$Name] = $Value
}
function Get-EmbedFact {
    param([string]$Key, [string]$Name)
    if ($script:embedFacts.ContainsKey($Key) -and $script:embedFacts[$Key].ContainsKey($Name)) { $script:embedFacts[$Key][$Name] } else { $null }
}

# The number in the first "<label> N" of a guest output, or $null.
function Get-OutputNumber {
    param([string]$Output, [string]$Pattern)
    if ($Output -match $Pattern) { [double]::Parse($Matches[1], [Globalization.CultureInfo]::InvariantCulture) } else { $null }
}

# Guest text that stops a case when the disk is nearly full. A case's own
# installer is deleted when it has installed, to keep the guest's disk free.
function Get-GuestFreeDiskText {
    param([double]$MinGb)
    (@'
$free = [math]::Round((Get-PSDrive C).Free / 1GB, 1)
"free disk GB: $free"
if ($free -lt {{MIN}}) { 'result: not enough disk'; return }
'@).Replace('{{MIN}}', "$MinGb")
}

# Guest text that downloads a file and says how big it was and how long it took.
function Get-GuestDownloadText {
    param([string]$Url, [string]$Path)
    (@'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
New-Item -ItemType Directory -Force (Split-Path -Parent '{{PATH}}') | Out-Null
$watch = Get-Date
Invoke-WebRequest -UseBasicParsing '{{URL}}' -OutFile '{{PATH}}'
"downloaded: $([math]::Round((Get-Item '{{PATH}}').Length / 1MB, 1)) MB in $([int]((Get-Date) - $watch).TotalSeconds) s"
'@).Replace('{{PATH}}', $Path).Replace('{{URL}}', $Url)
}

# Guest text that lists what Defender stopped or reported with a word in it.
function Get-GuestDefenderText {
    param([string]$Word)
    (@'
$events = @(Get-WinEvent -FilterHashtable @{ LogName = 'Microsoft-Windows-Windows Defender/Operational'; Id = 1121, 1122, 1116, 1117 } -ErrorAction SilentlyContinue | Where-Object { $_.Message -match '{{WORD}}' })
"Defender events naming {{WORD}}: $($events.Count)"
foreach ($event in $events | Select-Object -First 4) { "  event $($event.Id): $(($event.Message -split "`r?`n" | Where-Object { $_ -match '^\s*(ID|Path|Name):' } | ForEach-Object { $_.Trim() }) -join ' | ')" }
# Smart App Control and application control policies block in Code Integrity's log, not Defender's.
$blocks = @(Get-WinEvent -FilterHashtable @{ LogName = 'Microsoft-Windows-CodeIntegrity/Operational'; Id = 3033, 3077, 3089 } -ErrorAction SilentlyContinue | Where-Object { $_.Message -match '{{WORD}}' })
"Code Integrity events naming {{WORD}}: $($blocks.Count)"
foreach ($event in $blocks | Select-Object -First 2) { "  event $($event.Id): $(($event.Message -split "`r?`n" | Select-Object -First 1).Trim())" }
'@).Replace('{{WORD}}', $Word)
}

# Size of folders in the guest, in MB (0 for one that is not there).
function Get-GuestFolderMb {
    param([string[]]$Path)
    $list = (($Path | ForEach-Object { "'$_'" }) -join ", ")
    $run = Invoke-GuestScript -TimeoutSec 180 -Script ("`$total = 0; foreach (`$p in @($list)) { `$total += (Get-ChildItem `$p -Recurse -File -Force -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum }; `"mb: `$([math]::Round(`$total / 1MB, 1))`"")
    Get-OutputNumber $run.Output "mb: ([\d\.]+)"
}

# A server that stays up for the cases after its own: started behind
# conhost --headless by guest\serve-logged.ps1, which keeps its output in
# <Log>.out and <Log>.err.
function Start-LoggedServer {
    param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Log, [string]$ArgLine = "")
    New-GuestDirectory $embedLogs
    Copy-ToGuest -Path (Join-Path $PSScriptRoot "guest\serve-logged.ps1") -GuestDirectory $script:Vm.GuestDir
    Invoke-GuestScript -Script "Remove-Item '$Log.out', '$Log.err' -ErrorAction SilentlyContinue" | Out-Null
    Start-GuestExe -Exe "C:\Windows\System32\conhost.exe" -Arguments "--headless", $powershell, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "$($script:Vm.GuestDir)\serve-logged.ps1", "-Exe", $Exe, "-Log", $Log, "-ArgLine", $ArgLine
}

# Wait for a URL in the guest to answer; gives up early when no process whose
# program path matches -ServerProcess runs any more. Returns the guest's text:
# "answered after N s: ..." or "no answer ...", then the end of the server's log.
function Wait-GuestServer {
    param([Parameter(Mandatory)][string]$Url, [Parameter(Mandatory)][string]$ServerProcess, [int]$Seconds = 120, [string]$Log = "")
    (Invoke-GuestScript -TimeoutSec ($Seconds + 120) -Script (@'
$watch = Get-Date
$deadline = $watch.AddSeconds({{SECONDS}})
$answered = $false
while ((Get-Date) -lt $deadline) {
    try {
        $text = (Invoke-WebRequest -UseBasicParsing -TimeoutSec 5 '{{URL}}').Content
        "answered after $([int]((Get-Date) - $watch).TotalSeconds) s: $($text.Substring(0, [math]::Min(300, $text.Length)))"
        $answered = $true
        break
    } catch { }
    $running = @(Get-CimInstance Win32_Process | Where-Object { $(if ($_.ExecutablePath) { $_.ExecutablePath } else { $_.Name }) -match '{{PATTERN}}' }).Count
    if (-not $running -and ((Get-Date) - $watch).TotalSeconds -gt 20) { "the server is not running after $([int]((Get-Date) - $watch).TotalSeconds) s"; break }
    Start-Sleep -Seconds 3
}
if (-not $answered) { "no answer after $([int]((Get-Date) - $watch).TotalSeconds) s" }
if ('{{LOG}}') { foreach ($file in '{{LOG}}.out', '{{LOG}}.err') { if (Test-Path $file) { "--- $file (last lines)"; Get-Content $file -Tail 12 } } }
'@).Replace('{{SECONDS}}', "$Seconds").Replace('{{URL}}', $Url).Replace('{{PATTERN}}', $ServerProcess).Replace('{{LOG}}', $Log)).Output
}

# The id a server lists for a model whose id is not known beforehand (llama.cpp
# names it after the file, LM Studio after its own catalog). Reads each URL as
# OpenAI's /v1/models (data[].id), or Ollama's and Lemonade's variants, and
# returns the first id that matches -Match, with the guest's text.
function Resolve-GuestModelId {
    param([Parameter(Mandatory)][string[]]$Url, [Parameter(Mandatory)][string]$Match)
    $list = (($Url | ForEach-Object { "'$_'" }) -join ", ")
    $run = Invoke-GuestScript -TimeoutSec 120 -Script (@'
foreach ($url in @({{URLS}})) {
    try {
        $answer = Invoke-RestMethod -TimeoutSec 20 $url
        $ids = @()
        if ($answer.data) { $ids = @($answer.data | ForEach-Object { $_.id }) }
        elseif ($answer.models) { $ids = @($answer.models | ForEach-Object { if ($_.id) { $_.id } else { $_.name } }) }
        "ids from ${url}: $($ids -join ' ; ')"
    } catch { "no answer from ${url}: $($_.Exception.Message)" }
}
'@).Replace('{{URLS}}', $list)
    $id = $null
    foreach ($line in $run.Output -split "`n") {
        if ($line -match "^ids from \S+?: (.*)$") {
            $found = @($Matches[1] -split " ; " | Where-Object { $_ -match $Match })
            if ($found.Count) { $id = $found[0].Trim(); break }
        }
    }
    [pscustomobject]@{ Id = $id; Output = $run.Output }
}

# The part of a measuring script that runs the five searches; fills $searches.
$guestSearchText = @'
$queries = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{{QUERIES}}')) | ConvertFrom-Json
$repo = Get-RepoId 'cl-core'
$searches = @()
foreach ($q in $queries) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $answer = Invoke-Backend GET ("/v1/repos/$repo/search?q=" + [uri]::EscapeDataString($q) + '&limit=5')
    $ms = [int]$watch.ElapsedMilliseconds
    $failed = $answer.StartsWith('HTTP error')
    $parsed = if ($answer.StartsWith('[')) { $answer | ConvertFrom-Json } else { @() }
    $keys = [string[]]@($parsed | ForEach-Object { $_.key })
    $searches += [pscustomobject]@{ q = $q; ms = $ms; keys = $keys; error = $(if ($failed) { $answer } else { '' }) }
}
'@

# Guest text that prints $out as RESULT64 lines (base64, in pieces, so that no
# line is cut by the width of the guest's output file).
$guestResultText = @'
$json = $out | ConvertTo-Json -Depth 6 -Compress
$b64 = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($json))
for ($i = 0; $i -lt $b64.Length; $i += 3000) { 'RESULT64: ' + $b64.Substring($i, [math]::Min(3000, $b64.Length - $i)) }
'@

function Read-GuestResult {
    param([string]$Output)
    $b64 = (($Output -split "`n") | ForEach-Object { if ($_ -match '^RESULT64: (\S+)') { $Matches[1] } }) -join ""
    if (-not $b64) { return $null }
    [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($b64)) | ConvertFrom-Json
}

function Get-MedianValue {
    param($Values)
    $sorted = @($Values | Where-Object { $null -ne $_ } | Sort-Object)
    if (-not $sorted.Count) { return $null }
    $middle = [int][math]::Floor($sorted.Count / 2)
    if ($sorted.Count % 2) { $sorted[$middle] } else { ($sorted[$middle - 1] + $sorted[$middle]) / 2 }
}

# What the sampler (guest\sampler.ps1) wrote, as figures: the server's memory
# at its highest and when idle, the guest's processor load while the model
# loaded and the job ran, its least free memory, and whether a graphics engine
# worked.
function Get-SampleStats {
    param([string[]]$Lines)
    $invariant = [Globalization.CultureInfo]::InvariantCulture
    $number = { param($text) if ($text -eq "na") { $null } else { [double]::Parse($text, $invariant) } }
    $rows = @()
    foreach ($line in $Lines) {
        $f = $line.Trim() -split ","
        if ($f.Count -ge 7) {
            $rows += [pscustomobject]@{ Phase = $f[0]; Ws = (& $number $f[2]); Cpu = (& $number $f[3]); Free = (& $number $f[4]); Gpu3d = (& $number $f[5]); GpuCompute = (& $number $f[6]) }
        }
    }
    $working = @($rows | Where-Object { $_.Phase -in "load", "job" })
    $idle = @($rows | Where-Object { $_.Phase -eq "idle" } | Select-Object -Last 5)
    $bench = @($rows | Where-Object { $_.Phase -eq "bench" })
    $benchCpu = @($bench | ForEach-Object { $_.Cpu } | Where-Object { $null -ne $_ })
    $gpuValues = @(@($working) + @($bench) | ForEach-Object { $_.Gpu3d; $_.GpuCompute } | Where-Object { $null -ne $_ })
    $gpuPeak = if ($gpuValues.Count) { ($gpuValues | Measure-Object -Maximum).Maximum } else { $null }
    $cpuValues = @($working | ForEach-Object { $_.Cpu } | Where-Object { $null -ne $_ })
    $freeValues = @($rows | ForEach-Object { $_.Free } | Where-Object { $null -ne $_ })
    [pscustomobject]@{
        Samples      = $rows.Count
        MemoryPeakMb = if ($rows.Count) { [math]::Round(($rows | Measure-Object Ws -Maximum).Maximum, 0) } else { $null }
        MemoryIdleMb = if ($idle.Count) { [math]::Round(($idle | Measure-Object Ws -Average).Average, 0) } else { $null }
        CpuAvg       = if ($cpuValues.Count) { [math]::Round(($cpuValues | Measure-Object -Average).Average, 1) } else { $null }
        CpuPeak      = if ($cpuValues.Count) { [math]::Round(($cpuValues | Measure-Object -Maximum).Maximum, 1) } else { $null }
        FreeMinMb    = if ($freeValues.Count) { [math]::Round(($freeValues | Measure-Object -Minimum).Minimum, 0) } else { $null }
        CpuBenchAvg  = if ($benchCpu.Count) { [math]::Round(($benchCpu | Measure-Object -Average).Average, 1) } else { $null }
        CpuBenchPeak = if ($benchCpu.Count) { [math]::Round(($benchCpu | Measure-Object -Maximum).Maximum, 1) } else { $null }
        MemoryBenchPeakMb = if ($bench.Count) { [math]::Round(($bench | Measure-Object Ws -Maximum).Maximum, 0) } else { $null }
        Gpu          = if ($null -eq $gpuPeak) { "not available" } elseif ($gpuPeak -ge 5) { "yes (busiest engine $([math]::Round($gpuPeak, 0)) %)" } else { "no (busiest engine $([math]::Round($gpuPeak, 0)) %)" }
    }
}

# Choose the server and its model through Set-GuestEmbedder (and photograph
# Settings > Semantic search), then judge it: the model list, the test call
# (its "ms" is the first call, which loads the model), the embedding job of
# cl-core from the test to done, five searches by meaning with the vectors in
# use and again with the word-form embedder "local", and, from a sampler in the
# guest, the server's memory, the guest's processor load, its free memory and
# whether a graphics engine worked. It then resets the embedder to "local",
# stops the server and checks that nothing of it runs. A record is appended
# to logs\embedders.json and a result to the report.
#   -ServerProcess  a regular expression for the program path (or name) of the
#                   server's processes, for the samples and for stopping them.
#   -Model          what Settings is given; -ModelFamily and -Quantisation say
#                   what it is, for the table's "same model" columns.
#   -InstallFolder  guest folders whose size is "install MB".
#   -StopScript     guest text that ends the server politely before it is killed.
function Measure-RealEmbedder {
    param(
        [Parameter(Mandatory)][string]$Id,
        [Parameter(Mandatory)][ValidateSet("ollama", "lmstudio", "llamacpp", "lemonade", "mistralrs")][string]$Provider,
        [Parameter(Mandatory)][string]$Model,
        [string]$Url,
        [Parameter(Mandatory)][string]$ServerProcess,
        [Parameter(Mandatory)][int]$Port,
        [string]$Title = "Semantic search through $Provider",
        [string]$ModelFamily = $Model,
        [string]$Quantisation = "unknown",
        [string]$ServerVersion,
        [string[]]$InstallFolder = @(),
        [string]$StopScript = "",
        [string]$Note = "",
        [int]$JobSeconds = 1800
    )
    $factKey = "$Provider/$Model"
    $set = Set-GuestEmbedder -Provider $Provider -Model $Model -Url $Url
    $shot = Shot "settings-search-$Id"

    # The sampler runs beside the work, in its own task.
    New-GuestDirectory $embedSamples
    Copy-ToGuest -Path (Join-Path $PSScriptRoot "guest\sampler.ps1") -GuestDirectory $script:Vm.GuestDir
    Invoke-GuestScript -Script "Remove-Item '$embedSamples\*' -Force -ErrorAction SilentlyContinue" | Out-Null
    Start-GuestExe -Exe "C:\Windows\System32\conhost.exe" -Arguments "--headless", $powershell, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "$($script:Vm.GuestDir)\sampler.ps1", "-Folder", $embedSamples, "-Pattern", $ServerProcess
    Wait-ScreenSettled -TimeoutSec 4

    $queriesB64 = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes((ConvertTo-Json -InputObject ([string[]]$embedQueries) -Compress)))
    # Each server's own embeddings route, as cl-embed calls it: Ollama's
    # /api/embed, every other server's OpenAI-style /v1/embeddings.
    $benchUrl = if ($Provider -eq "ollama") { "http://127.0.0.1:11434/api/embed" } else { "http://127.0.0.1:$Port/v1/embeddings" }
    $measure = Invoke-GuestBackendScript -TimeoutSec ($JobSeconds + 1800) -Script ((@'
$folder = '{{FOLDER}}'
function Set-Phase { param([string]$Name) Set-Content (Join-Path $folder 'phase.txt') $Name -NoNewline }
$out = [ordered]@{}
Set-Phase 'load'
$models = Invoke-Backend GET '/v1/settings/embed/models'
$out.models = $models.Substring(0, [math]::Min(1500, $models.Length))
$watch = [Diagnostics.Stopwatch]::StartNew()
$test = Invoke-Backend POST '/v1/settings/test/embed' $null 900
$out.testWallMs = [int]$watch.ElapsedMilliseconds
$out.test = $test.Substring(0, [math]::Min(1500, $test.Length))
Set-Phase 'job'
$jobWatch = [Diagnostics.Stopwatch]::StartNew()
# A good test starts the job by itself. When none runs, ask for one.
$job = (Invoke-Backend GET '/v1/embed/job' | ConvertFrom-Json).job
$out.reembed = ''
if (-not ($job -and $job.phase -eq 'embedding')) { $out.reembed = Invoke-Backend POST '/v1/embed/reembed'; Start-Sleep -Seconds 2 }
$deadline = (Get-Date).AddSeconds({{JOBSECONDS}})
do {
    Start-Sleep -Seconds 2
    $job = (Invoke-Backend GET '/v1/embed/job' | ConvertFrom-Json).job
} while ($job -and $job.phase -eq 'embedding' -and (Get-Date) -lt $deadline)
$out.jobSeconds = [math]::Round($jobWatch.Elapsed.TotalSeconds, 1)
$out.job = $job
Set-Phase 'idle'
Start-Sleep -Seconds 20
# The server alone, the same work for every server: 64 fixed texts of about
# 500 characters in batches of 16 straight to its own embeddings route, once
# to warm up and then three timed rounds; then ten single short queries. The
# job above starts when the embedder is chosen, before any clock here, so its
# documents per second are not comparable; these are.
Set-Phase 'bench'
$benchUrl = '{{BENCHURL}}'
$benchModel = '{{BENCHMODEL}}'
$words = 'index', 'vector', 'module', 'parser', 'backend', 'settings', 'search', 'note', 'graph', 'token', 'cache', 'server', 'client', 'update', 'window', 'theme', 'secret', 'log'
$texts = New-Object 'string[]' 64
for ($i = 0; $i -lt 64; $i++) {
    $picked = New-Object 'string[]' 70
    for ($k = 0; $k -lt 70; $k++) { $picked[$k] = $words[($i * 7 + $k * 3) % $words.Count] }
    $texts[$i] = "Paragraph $i. " + ($picked -join ' ') + '.'
}
function Send-Batch {
    param([string[]]$Batch)
    $json = (New-Object PSObject -Property @{ model = $benchModel; input = $Batch }) | ConvertTo-Json -Compress -Depth 4
    Invoke-RestMethod -UseBasicParsing -Method Post -Uri $benchUrl -ContentType 'application/json' -Body ([Text.Encoding]::UTF8.GetBytes($json)) -TimeoutSec 900 | Out-Null
}
$roundsMs = @()
$queryMs = @()
$benchError = ''
try {
    Send-Batch $texts[0..15]
    for ($r = 0; $r -lt 3; $r++) {
        $watch = [Diagnostics.Stopwatch]::StartNew()
        for ($b = 0; $b -lt 64; $b += 16) { Send-Batch $texts[$b..($b + 15)] }
        $roundsMs += [int]$watch.ElapsedMilliseconds
    }
    for ($q = 0; $q -lt 10; $q++) {
        $watch = [Diagnostics.Stopwatch]::StartNew()
        Send-Batch @("where are the settings of query $q stored")
        $queryMs += [int]$watch.ElapsedMilliseconds
    }
} catch { $benchError = $_.Exception.Message }
$out.bench = [ordered]@{ url = $benchUrl; texts = 64; batch = 16; roundsMs = [int[]]$roundsMs; queryMs = [int[]]$queryMs; error = $benchError }
Set-Phase 'search'
'@ + "`n" + $guestSearchText + @'

$out.searches = $searches
'@ + "`n" + $guestResultText).Replace('{{FOLDER}}', $embedSamples).Replace('{{JOBSECONDS}}', "$JobSeconds").Replace('{{QUERIES}}', $queriesB64).Replace('{{BENCHURL}}', $benchUrl).Replace('{{BENCHMODEL}}', $Model))
    $data = Read-GuestResult $measure.Output
    $samples = Invoke-GuestScript -TimeoutSec 120 -Script "New-Item -ItemType File -Force '$embedSamples\stop.flag' | Out-Null; Start-Sleep 4; Get-Content '$embedSamples\samples.csv' -ErrorAction SilentlyContinue"
    $stats = Get-SampleStats ($samples.Output -split "`n")

    # The same five searches with the word-form embedder, for comparison.
    Set-GuestEmbedder -Provider "local" | Out-Null
    $localRun = Invoke-GuestBackendScript -TimeoutSec 600 -Script (($guestSearchText + "`n" + '$out = [ordered]@{ searches = $searches }' + "`n" + $guestResultText).Replace('{{QUERIES}}', $queriesB64))
    $local = Read-GuestResult $localRun.Output
    Stop-GuestApp

    # Stop the server and everything it started, and check that it is gone.
    $stopped = (Invoke-GuestScript -TimeoutSec 300 -Script ($StopScript + "`n" + @'
Start-Sleep 2
$pattern = '{{PATTERN}}'
function Get-Server { @(Get-CimInstance Win32_Process | Where-Object { $(if ($_.ExecutablePath) { $_.ExecutablePath } else { $_.Name }) -match $pattern }) }
foreach ($p in Get-Server) { Stop-Process -Id $p.ProcessId -Force -ErrorAction SilentlyContinue }
Start-Sleep 4
$left = Get-Server
"left: $($left.Count) $(($left | ForEach-Object { $_.Name }) -join ', ')"
"listening on {{PORT}}: $(@(Get-NetTCPConnection -State Listen -LocalPort {{PORT}} -ErrorAction SilentlyContinue).Count)"
'@.Replace('{{PATTERN}}', $ServerProcess).Replace('{{PORT}}', "$Port"))).Output

    if (-not $data) {
        Add-Result -Id $Id -Title $Title -Expect "the measuring script answers" -Status fail -Shots @($shot) -Output ("settings change: $set`n" + $measure.Output + "`n--- after stopping`n$stopped") `
            -Observed "the guest's measuring script printed no result (it did not parse, or ran out of time): $(($measure.Output -split "`n" | Select-Object -Last 2) -join '; ')"
        return
    }
    $test = try { $data.test | ConvertFrom-Json } catch { $null }
    $job = $data.job
    $listed = "$($data.models)" -match '"reachable":\s*true' -and "$($data.models)".Contains($Model.Split(":")[0])
    $tested = $test -and $test.ok -eq $true
    $stored = $job -and $job.phase -eq "done" -and $job.docs_total -gt 0 -and $job.docs_done -eq $job.docs_total
    $searches = @($data.searches)
    $localSearches = if ($local) { @($local.searches) } else { @() }
    $found = 0; $onlyVectors = 0; $withHits = 0
    foreach ($search in $searches) {
        $keys = @($search.keys)
        $baseline = @($localSearches | Where-Object { $_.q -eq $search.q } | ForEach-Object { $_.keys })
        $found += $keys.Count
        if ($keys.Count) { $withHits += 1 }
        $onlyVectors += @($keys | Where-Object { $baseline -notcontains $_ }).Count
    }
    $medianVectors = Get-MedianValue ($searches | ForEach-Object { $_.ms })
    $medianLocal = Get-MedianValue ($localSearches | ForEach-Object { $_.ms })
    $jobSeconds = [double]$data.jobSeconds
    $docs = if ($job) { [int]$job.docs_done } else { $null }
    $bench = $data.bench
    $benchRoundMs = if ($bench) { Get-MedianValue @($bench.roundsMs) } else { $null }
    $benchTextsPerS = if ($benchRoundMs -gt 0) { [math]::Round(64 / ($benchRoundMs / 1000), 1) } else { $null }
    $benchQueryMs = if ($bench) { Get-MedianValue @($bench.queryMs) } else { $null }
    $benchText = if ($benchTextsPerS) { "bench $benchTextsPerS texts/s (64 texts of ~500 characters, batches of 16, warm, median of 3 rounds: $(@($bench.roundsMs) -join '/') ms), single query median $benchQueryMs ms, guest CPU during it avg $($stats.CpuBenchAvg) %, peak $($stats.CpuBenchPeak) %" } else { "bench failed: $(if ($bench) { $bench.error } else { 'no result' })" }
    $installMb = if ($InstallFolder.Count) { Get-GuestFolderMb $InstallFolder } else { Get-EmbedFact $Provider "installMb" }
    $version = if ($ServerVersion) { $ServerVersion } else { Get-EmbedFact $Provider "version" }
    $gone = $stopped -match "left: 0" -and $stopped -match "listening on ${Port}: 0"
    $status = if ($listed -and $tested -and $stored -and $withHits -eq $searches.Count) { "pass" } elseif ($listed -and $tested -and $stored) { "note" } else { "fail" }

    # The word-form baseline is recorded once per run, before the first server.
    if (-not $script:embedLocalRecorded -and $local) {
        $embedRecords.Add([ordered]@{
                provider = "local"; model = "word forms (no model)"; status = "baseline"
                searchMedianMs = $medianLocal; queries = @($localSearches | ForEach-Object { [ordered]@{ q = $_.q; ms = $_.ms; keys = @($_.keys) } })
            })
        $script:embedLocalRecorded = $true
    }
    $embedRecords.Add([ordered]@{
            case                  = $Id
            provider              = $Provider
            serverVersion         = $version
            model                 = $Model
            modelFamily           = $ModelFamily
            quantisation          = $Quantisation
            installMb             = $installMb
            modelMb               = Get-EmbedFact $factKey "modelMb"
            downloadS             = Get-EmbedFact $Provider "downloadS"
            installS              = Get-EmbedFact $Provider "installS"
            pullS                 = Get-EmbedFact $factKey "pullS"
            firstCallMs           = if ($test) { $test.ms } else { $null }
            dimensions            = if ($test) { $test.dimensions } else { $null }
            docs                  = $docs
            jobS                  = $jobSeconds
            docsPerS              = if ($jobSeconds -gt 0 -and $docs) { [math]::Round($docs / $jobSeconds, 2) } else { $null }
            benchTextsPerS        = $benchTextsPerS
            benchRoundMs          = @($(if ($bench) { $bench.roundsMs }))
            benchQueryMedianMs    = $benchQueryMs
            benchError            = if ($bench) { $bench.error } else { "no result" }
            cpuBenchAvgPercent    = $stats.CpuBenchAvg
            cpuBenchPeakPercent   = $stats.CpuBenchPeak
            serverMemoryBenchPeakMb = $stats.MemoryBenchPeakMb
            searchMedianMs        = $medianVectors
            searchMedianMsLocal   = $medianLocal
            hitsFound             = $found
            hitsNotInLocal        = $onlyVectors
            serverMemoryPeakMb    = $stats.MemoryPeakMb
            serverMemoryIdleMb    = $stats.MemoryIdleMb
            cpuAvgPercent         = $stats.CpuAvg
            cpuPeakPercent        = $stats.CpuPeak
            gpuUsed               = $stats.Gpu
            guestFreeMemoryMinMb  = $stats.FreeMinMb
            queries               = @($searches | ForEach-Object { [ordered]@{ q = $_.q; ms = $_.ms; keys = @($_.keys) } })
            serverGone            = [bool]$gone
            status                = $status
            notes                 = (@($Note, "samples: $($stats.Samples)") | Where-Object { $_ }) -join "; "
        })
    ConvertTo-Json -InputObject ([object[]]$embedRecords.ToArray()) -Depth 8 | Set-Content (Join-Path $logs "embedders.json")

    $lines = @($searches | ForEach-Object { "  $($_.q): $($_.ms) ms, top $(@($_.keys).Count): $(@($_.keys) -join ' ; ')$(if ($_.error) { ' ERROR ' + $_.error })" })
    $localLines = @($localSearches | ForEach-Object { "  $($_.q): $($_.ms) ms, top $(@($_.keys).Count): $(@($_.keys) -join ' ; ')" })
    Add-Result -Id $Id -Title $Title -Expect "the model is listed; the test answers; the job is done with every document embedded; the five searches find hits" `
        -Status $status -Shots @($shot) -Output ("settings change: $set`n" + "models: $($data.models)`ntest: $($data.test)`njob: $($job | ConvertTo-Json -Compress)`nreembed asked for: '$($data.reembed)'`n--- searches with $Provider`n$($lines -join "`n")`n--- searches with local`n$($localLines -join "`n")`n--- samples`n$($samples.Output)`n--- after stopping the server`n$stopped") `
        -Observed ("$Provider ($version) with $Model ($Quantisation); listed: $listed; test answered: $tested, first call $(if ($test) { "$($test.ms) ms, $($test.dimensions) dimensions" } else { 'none' }); job $(if ($job) { "$($job.phase), $($job.docs_done) of $($job.docs_total) documents" } else { 'not read' }) $jobSeconds s after the test (the job starts when the embedder is chosen, so this is no speed); search median $medianVectors ms with vectors, $medianLocal ms with local; $withHits of $($searches.Count) searches had hits, $onlyVectors of $found hits are not in local's top 5; server memory peak $($stats.MemoryPeakMb) MB, idle $($stats.MemoryIdleMb) MB; guest CPU avg $($stats.CpuAvg) %, peak $($stats.CpuPeak) %; GPU: $($stats.Gpu); guest free memory min $($stats.FreeMinMb) MB; $benchText; server gone after stopping: $gone. $Note Read the screenshot: Settings > Semantic search names $Provider and $Model")
}

# ---------------------------------------------------------------- OL, a real Ollama
# README names Ollama and `ollama pull embeddinggemma` as one way to serve
# embeddings. These cases do exactly that in the guest, which has a network.
$ollamaExe = "$guestHome\AppData\Local\Programs\Ollama\ollama.exe"
$ollamaDownload = "https://ollama.com/download/OllamaSetup.exe"

# Ask the guest which Ollama version answers on its port; empty when none does.
function Get-OllamaVersion {
    (Invoke-GuestScript -TimeoutSec 60 -Script "try { (Invoke-RestMethod -TimeoutSec 5 'http://localhost:11434/api/version').version } catch { }").Output.Trim()
}

# Start `ollama serve` when no server answers (the tray app did not start, or
# the guest was restored since OL1, or an earlier case stopped Ollama).
function Start-OllamaServe {
    if (-not (Get-OllamaVersion)) {
        Start-GuestExe -Exe "C:\Windows\System32\conhost.exe" -Arguments "--headless", $ollamaExe, "serve"
        Hold-For 15 -Reason "Ollama's server starts"
    }
}

# OllamaSetup.exe is an Inno Setup installer that needs no administrator
# (github.com/ollama/ollama, app/ollama.iss: PrivilegesRequired=lowest,
# DefaultDirName={localappdata}\Programs\Ollama; docs/windows.mdx: "The Ollama
# install does not require Administrator, and installs in your home directory
# by default", and the installer takes /DIR). The download is
# https://ollama.com/download/OllamaSetup.exe, which redirects to the newest
# release's asset on GitHub (about 1.8 GB). Inno Setup's own switches make it
# silent: /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP-. The docs name no
# silent switch of Ollama's own. When the installer ends it starts the tray
# app, which serves on http://localhost:11434.
Test-Case "OL1" "Install Ollama silently" "OllamaSetup.exe from ollama.com installs for the user, and the server answers on port 11434" {
    $download = Invoke-GuestScript -Background -TimeoutSec 2400 -Script (@'
$ProgressPreference = 'SilentlyContinue'
$free = [math]::Round((Get-PSDrive C).Free / 1GB, 1)
"free disk GB: $free"
if ($free -lt 8) { 'result: not enough disk'; return }
$folder = '{{HOME}}\Downloads\ollama'
New-Item -ItemType Directory -Force $folder | Out-Null
$setup = Join-Path $folder 'OllamaSetup.exe'
$watch = Get-Date
Invoke-WebRequest -UseBasicParsing '{{URL}}' -OutFile $setup
"downloaded: $([math]::Round((Get-Item $setup).Length / 1MB)) MB in $([int]((Get-Date) - $watch).TotalSeconds) s"
$signature = Get-AuthenticodeSignature $setup
"signature: $($signature.Status) $($signature.SignerCertificate.Subject)"
'result: downloaded'
'@).Replace('{{HOME}}', $guestHome).Replace('{{URL}}', $ollamaDownload)
    if ($download.Output -notmatch "result: downloaded") {
        Add-Result -Id "OL1" -Title "Install Ollama silently" -Expect "the installer downloads" -Status fail -Output $download.Output `
            -Observed "the installer was not downloaded: $(($download.Output -split "`n" | Select-Object -Last 2) -join '; ')"
        return
    }
    $setup = "$guestHome\Downloads\ollama\OllamaSetup.exe"
    $watch = Get-Date
    # Not Invoke-GuestExe: the installer starts the tray app, which would keep
    # the output pipe it waits on open for as long as the app runs.
    Start-GuestExe -Exe $setup -Arguments "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-"
    $installed = $false
    $deadline = (Get-Date).AddMinutes(15)
    while ((Get-Date) -lt $deadline -and -not $installed) {
        Start-Sleep -Seconds 10
        $state = (Invoke-GuestScript -TimeoutSec 60 -Script "`"setup running: `$(@(Get-Process 'OllamaSetup*' -ErrorAction SilentlyContinue).Count)`"; `"exe: `$(Test-Path '$ollamaExe')`"").Output
        $installed = $state -match "setup running: 0" -and $state -match "exe: True"
    }
    $seconds = [int]((Get-Date) - $watch).TotalSeconds
    # The tray app is up a few seconds after the install, but its server took
    # longer than 15 s to answer in the first run.
    $version = ""
    $deadline = (Get-Date).AddSeconds(120)
    while (-not $version -and (Get-Date) -lt $deadline) {
        Hold-For 10 -Reason "the Ollama installer is still at work"
        $version = Get-OllamaVersion
    }
    $facts = (Invoke-GuestScript -TimeoutSec 120 -Script (@'
$exe = '{{EXE}}'
"file version: $((Get-Item $exe -ErrorAction SilentlyContinue).VersionInfo.ProductVersion)"
"on user PATH: $(([Environment]::GetEnvironmentVariable('Path', 'User') -split ';') -contains (Split-Path $exe))"
"processes: $((Get-Process | Where-Object { $_.ProcessName -like '*ollama*' } | ForEach-Object { $_.ProcessName }) -join ', ')"
$events = @(Get-WinEvent -FilterHashtable @{ LogName = 'Microsoft-Windows-Windows Defender/Operational'; Id = 1121, 1122, 1116, 1117 } -ErrorAction SilentlyContinue | Where-Object { $_.Message -match 'ollama' })
"Defender events naming Ollama: $($events.Count)"
foreach ($event in $events | Select-Object -First 4) { "  event $($event.Id): $(($event.Message -split "`r?`n" | Where-Object { $_ -match '^\s*(ID|Path|Name):' } | ForEach-Object { $_.Trim() }) -join ' | ')" }
'@).Replace('{{EXE}}', $ollamaExe)).Output
    $shot = Shot "ollama-installed"
    Set-EmbedFact "ollama" "version" $version
    Set-EmbedFact "ollama" "downloadS" (Get-OutputNumber $download.Output "downloaded: \d+ MB in (\d+) s")
    Set-EmbedFact "ollama" "installS" $seconds
    Add-Result -Id "OL1" -Title "Install Ollama silently" -Expect "the installer runs with /VERYSILENT as the user, ollama.exe is in place and the server answers on 11434" `
        -Status $(if ($installed -and $version) { "pass" } elseif ($installed) { "note" } else { "fail" }) -Shots @($shot) -Output ($download.Output + "`n--- after the install`n" + $facts) `
        -Observed "$ollamaDownload; $(($download.Output -split "`n" | Where-Object { $_ -match '^(downloaded|signature)' }) -join '; '); /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- ended after $seconds s with ollama.exe in place: $installed; the server answers on 11434 with version '$version' (empty: it did not start by itself; see the output for what runs and for any Defender event that names Ollama)"
}

Test-Case "OL2" "ollama pull embeddinggemma" "the model is pulled as README says and the server lists it" {
    Start-OllamaServe
    if (-not (Get-OllamaVersion)) { throw "no Ollama answers on port 11434; run OL1 first" }
    $run = Invoke-GuestScript -Background -TimeoutSec 2700 -Script (@'
$watch = Get-Date
$text = & '{{EXE}}' pull embeddinggemma 2>&1 | Out-String
$seconds = [int]((Get-Date) - $watch).TotalSeconds
"pull exit: $LASTEXITCODE after $seconds s"
$clean = ($text -replace '[^\x20-\x7E\r\n]', '') -split "`r?`n|`r" | Where-Object { $_.Trim() } | Select-Object -Last 4
"pull output ends: $($clean -join ' | ')"
$tags = (Invoke-RestMethod -TimeoutSec 20 'http://localhost:11434/api/tags').models | Where-Object { $_.name -like 'embeddinggemma*' }
foreach ($tag in $tags) { "model: $($tag.name), $([math]::Round($tag.size / 1MB)) MB" }
$folder = Join-Path $env:USERPROFILE '.ollama\models'
"models folder: $([math]::Round(((Get-ChildItem $folder -Recurse -File -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum) / 1MB)) MB"
$global:LASTEXITCODE = 0
'@).Replace('{{EXE}}', $ollamaExe)
    $ok = $run.Output -match "pull exit: 0" -and $run.Output -match "model: embeddinggemma"
    Set-EmbedFact "ollama/embeddinggemma" "pullS" (Get-OutputNumber $run.Output "pull exit: \d+ after (\d+) s")
    Set-EmbedFact "ollama/embeddinggemma" "modelMb" (Get-OutputNumber $run.Output "model: embeddinggemma\S*, (\d+) MB")
    Add-Result -Id "OL2" -Title "ollama pull embeddinggemma" -Expect "pull exits 0 and /api/tags lists embeddinggemma" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Output $run.Output `
        -Observed "$(($run.Output -split "`n" | Where-Object { $_ -match '^(pull exit|model:|models folder)' }) -join '; ')"
}

Test-Case "OL3" "Semantic search through Ollama" "Ollama and embeddinggemma chosen: the page lists the model, a reembed stores every document's vector, and the five searches by meaning answer" {
    $version = Get-OllamaVersion
    if (-not $version) { throw "no Ollama answers on port 11434; run OL1 and OL2 first" }
    # embeddinggemma is the model README names for Ollama. Quantisation: the
    # library's default tag; Ollama's page for it states none.
    Measure-RealEmbedder -Id "OL3" -Title "Semantic search through Ollama" -Provider ollama -Model "embeddinggemma" -ServerVersion $version `
        -ServerProcess '\\Ollama\\|\\ollama[^\\]*\.exe$' -Port 11434 -ModelFamily "embeddinggemma" -Quantisation "library default (Ollama's page names none)" `
        -InstallFolder @("$guestHome\AppData\Local\Programs\Ollama") `
        -Note "README's model for Ollama; not the same model as the nomic-embed-text cases."
}

# The same model as llama.cpp and LM Studio run (nomic-embed-text v1.5), so
# that the figures compare servers. https://ollama.com/library/nomic-embed-text:
# `ollama pull nomic-embed-text`, 274 MB, the default tag is v1.5 and the same
# size as the tag 137m-v1.5-fp16, that is 16-bit floats, not a quantisation.
Test-Case "OL4" "ollama pull nomic-embed-text" "the model is pulled and the server lists it" {
    Start-OllamaServe
    if (-not (Get-OllamaVersion)) { throw "no Ollama answers on port 11434; run OL1 first" }
    $run = Invoke-GuestScript -Background -TimeoutSec 2700 -Script (@'
$watch = Get-Date
$text = & '{{EXE}}' pull nomic-embed-text 2>&1 | Out-String
$seconds = [int]((Get-Date) - $watch).TotalSeconds
"pull exit: $LASTEXITCODE after $seconds s"
$clean = ($text -replace '[^\x20-\x7E\r\n]', '') -split "`r?`n|`r" | Where-Object { $_.Trim() } | Select-Object -Last 4
"pull output ends: $($clean -join ' | ')"
$tags = (Invoke-RestMethod -TimeoutSec 20 'http://localhost:11434/api/tags').models | Where-Object { $_.name -like 'nomic-embed-text*' }
foreach ($tag in $tags) { "model: $($tag.name), $([math]::Round($tag.size / 1MB)) MB" }
$global:LASTEXITCODE = 0
'@).Replace('{{EXE}}', $ollamaExe)
    $ok = $run.Output -match "pull exit: 0" -and $run.Output -match "model: nomic-embed-text"
    Set-EmbedFact "ollama/nomic-embed-text" "pullS" (Get-OutputNumber $run.Output "pull exit: \d+ after (\d+) s")
    Set-EmbedFact "ollama/nomic-embed-text" "modelMb" (Get-OutputNumber $run.Output "model: nomic-embed-text\S*, (\d+) MB")
    Add-Result -Id "OL4" -Title "ollama pull nomic-embed-text" -Expect "pull exits 0 and /api/tags lists nomic-embed-text" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Output $run.Output `
        -Observed "$(($run.Output -split "`n" | Where-Object { $_ -match '^(pull exit|model:)' }) -join '; ')"
}

Test-Case "OL5" "Semantic search through Ollama with nomic-embed-text" "Ollama and nomic-embed-text chosen: the model is listed, a reembed stores every document's vector, and the five searches answer" {
    Start-OllamaServe
    $version = Get-OllamaVersion
    if (-not $version) { throw "no Ollama answers on port 11434; run OL1 and OL4 first" }
    Measure-RealEmbedder -Id "OL5" -Title "Semantic search through Ollama with nomic-embed-text" -Provider ollama -Model "nomic-embed-text" -ServerVersion $version `
        -ServerProcess '\\Ollama\\|\\ollama[^\\]*\.exe$' -Port 11434 -ModelFamily "nomic-embed-text v1.5" -Quantisation "F16 (the default tag is 137m-v1.5-fp16)" `
        -InstallFolder @("$guestHome\AppData\Local\Programs\Ollama") `
        -Note "Same model family as the llama.cpp and LM Studio cases (v1.5)."
}

# ---------------------------------------------------------------- LC, llama.cpp's llama-server
# README: "start `llama-server` with [a GGUF embedding model]. For long texts,
# start `llama-server` with `-ub 2048 -b 2048`". Run `-Only D2,LC1,LC2,LC3`.
# Sources (read 2026-11-21):
#  - https://github.com/ggml-org/llama.cpp/releases: each build is a release
#    tagged b<number>, with the asset llama-b<number>-bin-win-cpu-x64.zip (the
#    "latest" release of the repository is a different tag, v1.0.0, with one
#    asset, so the newest releases are listed and the first with that asset is
#    taken).
#  - https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md:
#    --embedding ("restrict to only support embedding use case; use only with
#    dedicated embedding models"), --port (default 9931), -ub and -b.
#  - https://huggingface.co/nomic-ai/nomic-embed-text-v1.5-GGUF: not gated,
#    nomic-embed-text-v1.5.Q8_0.gguf is 146,146,432 bytes (Apache-2.0).
# The zip needs the Visual C++ runtime, which a clean Windows lacks: in the
# first run of these cases (2026-11-21) `llama-server --version` ended with
# 0xC0000135 (a DLL not found), and Lemonade's own llama-server failed to start
# the same way. Install-GuestVcRuntime installs Microsoft's redistributable
# first, as a user of llama.cpp on such a machine must.
$script:vcRuntime = $null
function Install-GuestVcRuntime {
    if ($script:vcRuntime) { return $script:vcRuntime }
    # https://learn.microsoft.com/cpp/windows/latest-supported-vc-redist: the
    # permanent link to the newest x64 redistributable. A Burn bundle: /install
    # /quiet /norestart; it needs an administrator, so it runs in the elevated
    # PowerShell Direct session. Exit 3010 means installed, restart wanted;
    # 1638 means a newer one is already there.
    $run = Invoke-GuestScript -Background -TimeoutSec 900 -Script @'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$before = Test-Path "$env:SystemRoot\System32\vcruntime140.dll"
"vcruntime140.dll before: $before"
$setup = Join-Path $env:TEMP 'vc_redist.x64.exe'
$watch = Get-Date
Invoke-WebRequest -UseBasicParsing 'https://aka.ms/vs/17/release/vc_redist.x64.exe' -OutFile $setup
"downloaded: $([math]::Round((Get-Item $setup).Length / 1MB, 1)) MB in $([int]((Get-Date) - $watch).TotalSeconds) s"
$watch = Get-Date
$process = Start-Process $setup -ArgumentList '/install', '/quiet', '/norestart' -Wait -PassThru
"install exit: $($process.ExitCode) after $([int]((Get-Date) - $watch).TotalSeconds) s"
Remove-Item $setup -Force -ErrorAction SilentlyContinue
"vcruntime140.dll after: $(Test-Path "$env:SystemRoot\System32\vcruntime140.dll")"
'@
    $script:vcRuntime = "Visual C++ runtime: " + (($run.Output -split "`n" | Where-Object { $_ -match '^(vcruntime140.dll|downloaded|install exit)' } | ForEach-Object { $_.Trim() }) -join '; ')
    $script:vcRuntime
}
$llamaFolder = "$guestHome\llama.cpp"
$llamaServer = "$llamaFolder\llama-server.exe"
$llamaModelId = $null
# Set by LC1 when the hardened guest refuses llama-server; LC2 and LC3 then say so instead of failing.
$llamaBlocked = ""
$nomicUrl = "https://huggingface.co/nomic-ai/nomic-embed-text-v1.5-GGUF/resolve/main/nomic-embed-text-v1.5.Q8_0.gguf"
$nomicFile = "$embedModels\nomic-embed-text-v1.5.Q8_0.gguf"
$llamaPattern = '\\llama\.cpp\\|\\llama-server\.exe$'

Test-Case "LC1" "Install llama.cpp's llama-server" "the newest Windows CPU build of llama.cpp unpacks and llama-server.exe reports its version" {
    $vc = Install-GuestVcRuntime
    $run = Invoke-GuestScript -Background -TimeoutSec 1800 -Script ((Get-GuestFreeDiskText 3) + "`n" + (@'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$folder = '{{FOLDER}}'
$downloads = '{{HOME}}\Downloads\llamacpp'
$releases = Invoke-RestMethod -UseBasicParsing -Headers @{ 'User-Agent' = 'codelore-vm-test' } 'https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=10'
$asset = $null
$tag = ''
foreach ($release in $releases) {
    $found = @($release.assets | Where-Object { $_.name -match '^llama-b\d+-bin-win-cpu-x64\.zip$' })
    if ($found.Count) { $asset = $found[0]; $tag = $release.tag_name; break }
}
if (-not $asset) { 'result: no Windows CPU asset in the newest 10 releases'; return }
"release: $tag, asset: $($asset.name), $([math]::Round($asset.size / 1MB, 1)) MB"
New-Item -ItemType Directory -Force $downloads, $folder | Out-Null
$zip = Join-Path $downloads $asset.name
$watch = Get-Date
Invoke-WebRequest -UseBasicParsing $asset.browser_download_url -OutFile $zip
"downloaded: $([math]::Round((Get-Item $zip).Length / 1MB, 1)) MB in $([int]((Get-Date) - $watch).TotalSeconds) s"
$watch = Get-Date
Expand-Archive -Path $zip -DestinationPath $folder -Force
"extracted in $([int]((Get-Date) - $watch).TotalSeconds) s"
Remove-Item $zip -Force
$exe = Get-ChildItem $folder -Recurse -Filter llama-server.exe | Select-Object -First 1
if (-not $exe) { 'result: no llama-server.exe in the archive'; return }
"exe: $($exe.FullName)"
$signature = Get-AuthenticodeSignature $exe.FullName
"signature: $($signature.Status) $($signature.SignerCertificate.Subject)"
# A program Windows refuses to start throws here; say so, and let the Defender lines below name the rule.
try {
    $version = @(& $exe.FullName --version 2>&1 | ForEach-Object { "$_" })
    "version exit: $LASTEXITCODE"
    "version output: $($version -join ' | ')"
} catch {
    "version failed: $($_.Exception.Message)"
}
"installed MB: $([math]::Round(((Get-ChildItem $folder -Recurse -File | Measure-Object Length -Sum).Sum) / 1MB, 1))"
'@).Replace('{{FOLDER}}', $llamaFolder).Replace('{{HOME}}', $guestHome) + "`n" + (Get-GuestDefenderText "llama") + "`n" + "'result: installed'")
    $exePath = if ($run.Output -match "(?m)^exe: (.+)$") { $Matches[1].Trim() } else { $null }
    if ($exePath) { $script:llamaServer = $exePath }
    $version = if ($run.Output -match "version: (\d+) \((\w+)\)") { "b$($Matches[1]) ($($Matches[2]))" } elseif ($run.Output -match "release: (b\d+)") { $Matches[1] } else { $null }
    Set-EmbedFact "llamacpp" "version" $version
    Set-EmbedFact "llamacpp" "installMb" (Get-OutputNumber $run.Output "installed MB: ([\d\.]+)")
    Set-EmbedFact "llamacpp" "downloadS" (Get-OutputNumber $run.Output "downloaded: [\d\.]+ MB in (\d+) s")
    Set-EmbedFact "llamacpp" "installS" (Get-OutputNumber $run.Output "extracted in (\d+) s")
    $ok = $run.Output -match "result: installed" -and $run.Output -match "version exit: 0"
    # Under -Hardened, Defender's attack surface reduction rules may refuse a llama.cpp build that is a
    # few hours old and unsigned (rule 01443614, "prevalence, age or trusted list"). Event 1121 naming
    # llama-server shows it: the guest's policy, which LC2 and LC3 then cannot get past.
    $rules = @([regex]::Matches($run.Output, "event 1121: ID: ([0-9A-Fa-f-]{36})[^\r\n]*llama") | ForEach-Object { $_.Groups[1].Value.ToUpperInvariant() } | Select-Object -Unique)
    $status = if ($ok) { "pass" } elseif ($run.Output -match "version failed" -and $rules) { "note" } else { "fail" }
    $blocked = if ($status -eq "note") { "Defender's attack surface reduction rules $($rules -join ', ') refused llama-server.exe (event 1121): the hardened guest's policy against a new unsigned build, not CodeLore; " } else { "" }
    if ($blocked) { $script:llamaBlocked = $blocked }
    Add-Result -Id "LC1" -Title "Install llama.cpp's llama-server" -Expect "the Windows CPU zip downloads, unpacks, and llama-server.exe --version exits 0" `
        -Status $status -Output ("$vc`n" + $run.Output) `
        -Observed "$blocked$vc; $(($run.Output -split "`n" | Where-Object { $_ -match '^(release|downloaded|extracted|signature|version exit|version failed|installed MB|Defender|Code Integrity|  event)' }) -join '; ')"
}

Test-Case "LC2" "llama-server with nomic-embed-text v1.5" "README's flags start llama-server on port 9931 and it lists the model" {
    if ($script:llamaBlocked) {
        Add-Result -Id "LC2" -Title "llama-server with nomic-embed-text v1.5" -Expect "README's flags start llama-server on port 9931 and it lists the model" -Status note -Observed "not run: LC1 found $($script:llamaBlocked)"
        return
    }
    if (-not (Test-Path (Join-Path $PSScriptRoot "guest\serve-logged.ps1"))) { throw "guest\serve-logged.ps1 is missing" }
    $download = Invoke-GuestScript -Background -TimeoutSec 1800 -Script ((Get-GuestFreeDiskText 2) + "`n" + (@'
$file = '{{FILE}}'
if ((Test-Path $file) -and (Get-Item $file).Length -gt 100MB) { 'downloaded: already there in 0 s' } else {
{{DOWNLOAD}}
}
"model MB: $([math]::Round((Get-Item $file).Length / 1MB, 1))"
'@).Replace('{{FILE}}', $nomicFile).Replace('{{DOWNLOAD}}', (Get-GuestDownloadText $nomicUrl $nomicFile)))
    $log = "$embedLogs\llama-server"
    # README's flags: --embedding for an embedding model, -ub 2048 -b 2048 for long texts.
    Start-LoggedServer -Exe $llamaServer -Log $log -ArgLine "-m $nomicFile --embedding --port 9931 -ub 2048 -b 2048"
    $wait = Wait-GuestServer -Url "http://127.0.0.1:9931/v1/models" -ServerProcess $llamaPattern -Seconds 180 -Log $log
    $resolved = Resolve-GuestModelId -Url "http://127.0.0.1:9931/v1/models" -Match "nomic"
    $script:llamaModelId = $resolved.Id
    Set-EmbedFact "llamacpp/$($resolved.Id)" "modelMb" (Get-OutputNumber $download.Output "model MB: ([\d\.]+)")
    Set-EmbedFact "llamacpp/$($resolved.Id)" "pullS" (Get-OutputNumber $download.Output "downloaded: .* in (\d+) s")
    # No picture: llama-server has no window, the desktop would be empty (0.11.0, picture 366).
    Add-Result -Id "LC2" -Title "llama-server with nomic-embed-text v1.5" -Expect "llama-server -m <Q8_0 GGUF> --embedding --port 9931 -ub 2048 -b 2048 answers and lists the model" `
        -Status $(if ($wait -match "answered after" -and $resolved.Id) { "pass" } else { "fail" }) -Output ($download.Output + "`n" + $wait + "`n" + $resolved.Output) `
        -Observed "No picture: llama-server runs without a window. $nomicUrl; $(($download.Output -split "`n" | Where-Object { $_ -match '^(downloaded|model MB)' }) -join '; '); $(($wait -split "`n" | Select-Object -First 1)); the server lists the model as '$($resolved.Id)'"
}

Test-Case "LC3" "Semantic search through llama.cpp" "llama-server and nomic-embed-text chosen: the model is listed, a reembed stores every document's vector, and the five searches answer" {
    if ($script:llamaBlocked) {
        Add-Result -Id "LC3" -Title "Semantic search through llama.cpp" -Expect "llama-server and nomic-embed-text chosen: the model is listed, a reembed stores every document's vector, and the five searches answer" -Status note -Observed "not run: LC1 found $($script:llamaBlocked)"
        return
    }
    if (-not $llamaModelId) { $llamaModelId = (Resolve-GuestModelId -Url "http://127.0.0.1:9931/v1/models" -Match "nomic").Id }
    if (-not $llamaModelId) { throw "llama-server lists no model on port 9931; run LC1 and LC2 first" }
    Measure-RealEmbedder -Id "LC3" -Title "Semantic search through llama.cpp" -Provider llamacpp -Model $llamaModelId `
        -ServerProcess $llamaPattern -Port 9931 -ModelFamily "nomic-embed-text v1.5" -Quantisation "Q8_0 (GGUF)" -InstallFolder @($llamaFolder) `
        -Note "CPU build; -ub 2048 -b 2048 as README says."
}

# ---------------------------------------------------------------- Llama for Windows
# README names "Llama for Windows" beside llama-server (port 9931, "custom serve
# arguments"). github.com/ggml-org/Llama-Windows is a WinUI tray app that runs
# `llama serve`, a router (docs\superpowers\specs\2026-11-21-local-embedders-design.md).
# No case: see the report. Its serving is llama-server with a different front,
# which LC1 to LC3 test, and its window cannot be driven reliably by this rig.

# ---------------------------------------------------------------- LS, LM Studio
# Run `-Only D2,LS1,LS2,LS3`. Sources (read 2026-11-21):
#  - https://lmstudio.ai/docs/developer/core/headless: "irm https://lmstudio.ai/install.ps1 | iex"
#    installs llmster, the daemon, and `lms`; `lms daemon up`, `lms server start`.
#    The script itself (https://lmstudio.ai/install.ps1) installs to
#    $HOME/.lmstudio/bin and runs `lms bootstrap -y` to add it to the user's PATH.
#  - https://lmstudio.ai/docs/cli/serve/server-start: `lms server start --port <n>`
#    (port 1234 by default, "last used" otherwise).
#  - https://lmstudio.ai/docs/cli/local-models/get: `lms get <model>[@<quantization>]`,
#    `--gguf`; /load: `lms load <model_key>`, `--identifier`; /import:
#    `lms import <file> --user-repo <user>/<repo> -y --copy`.
# Not verified: the catalog name LM Studio gives the nomic-embed-text v1.5
# model to `lms get` (the docs show no embedding example), `-y` on `lms get`
# and `lms load`, and which quantization it picks. LS2 therefore tries three
# names, with and without -y, logs `lms get --help` and `lms ls`, and falls
# back to `lms import` of the same Q8_0 file that llama.cpp uses; it says which
# way worked, and the quantization LM Studio lists.
$lmsExe = "$guestHome\.lmstudio\bin\lms.exe"
$lmsPattern = '\\\.lmstudio\\|\\llmster[^\\]*\.exe$|\\lms\.exe$'

Test-Case "LS1" "Install LM Studio's llmster" "the install script from lmstudio.ai installs lms for the user" {
    $run = Invoke-GuestScript -TimeoutSec 1800 -Script ((Get-GuestFreeDiskText 4) + "`n" + (@'
$watch = Get-Date
# The command as the docs give it, in its own PowerShell: the script calls exit when it fails.
$child = @(& powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; irm https://lmstudio.ai/install.ps1 | iex" 2>&1 | ForEach-Object { "$_" })
$code = $LASTEXITCODE
"as written exit: $code"
"as written output ends: $((($child | Where-Object { $_.Trim() }) | Select-Object -Last 10) -join ' | ')"
$lms = @("$env:USERPROFILE\.lmstudio\bin\lms.exe", "$env:LOCALAPPDATA\lm-studio\bin\lms.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $lms) {
    # The script unpacks into %TEMP%\llmster-install-<32 hex digits> with .NET's
    # ZipFile, which takes no path longer than 260 characters. Under a profile
    # such as "C:\Users\Software Tester" that failed on 2026-11-21 with a
    # DirectoryNotFoundException for a file deep in the archive. Once more,
    # with a short TEMP.
    New-Item -ItemType Directory -Force 'C:\t' | Out-Null
    $child = @(& powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "`$env:TEMP = 'C:\t'; `$env:TMP = 'C:\t'; [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; irm https://lmstudio.ai/install.ps1 | iex" 2>&1 | ForEach-Object { "$_" })
    $code = $LASTEXITCODE
    "with TEMP=C:\t exit: $code"
    "with TEMP=C:\t output ends: $((($child | Where-Object { $_.Trim() }) | Select-Object -Last 10) -join ' | ')"
}
"installer exit: $code"
"installed in $([int]((Get-Date) - $watch).TotalSeconds) s"
$lms = @("$env:USERPROFILE\.lmstudio\bin\lms.exe", "$env:LOCALAPPDATA\lm-studio\bin\lms.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
"lms: $lms"
if (-not $lms) { 'result: no lms'; return }
"version: $((@(& $lms --version 2>&1 | ForEach-Object { "$_" })) -join ' | ')"
$home1 = Split-Path -Parent (Split-Path -Parent $lms)
"installed MB: $([math]::Round(((Get-ChildItem $home1 -Recurse -File -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum) / 1MB, 1))"
"on user PATH: $(([Environment]::GetEnvironmentVariable('Path', 'User') -split ';') -contains (Split-Path $lms))"
'@) + "`n" + (Get-GuestDefenderText "lmstudio|llmster|lms.exe") + "`n" + "'result: installed'")
    if ($run.Output -match "(?m)^lms: (.+)$") { $script:lmsExe = $Matches[1].Trim() }
    Set-EmbedFact "lmstudio" "version" $(if ($run.Output -match "(?m)^version: (.+)$") { $Matches[1].Trim() } else { $null })
    Set-EmbedFact "lmstudio" "installMb" (Get-OutputNumber $run.Output "installed MB: ([\d\.]+)")
    Set-EmbedFact "lmstudio" "installS" (Get-OutputNumber $run.Output "installed in (\d+) s")
    $ok = $run.Output -match "result: installed" -and $run.Output -match "installer exit: 0"
    Add-Result -Id "LS1" -Title "Install LM Studio's llmster" -Expect "irm https://lmstudio.ai/install.ps1 | iex exits 0 and lms.exe is in place" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Output $run.Output `
        -Observed "$(($run.Output -split "`n" | Where-Object { $_ -match '^(as written exit|with TEMP=C:\\t exit|installer exit|installed in|lms:|version:|installed MB|on user PATH|Defender)' }) -join '; ') (the script downloads and unpacks in one step: no separate download time)"
}

Test-Case "LS2" "lms get and load nomic-embed-text" "lms downloads an embedding model and loads it" {
    if (-not (Test-Path (Join-Path $PSScriptRoot "guest\serve-logged.ps1"))) { throw "guest\serve-logged.ps1 is missing" }
    # Without a console window: LM Studio's own node.exe consoles and a Game Bar protocol dialog
    # covered the picture of the 0.11.0 pass (368).
    Start-GuestExe -Exe "C:\Windows\System32\conhost.exe" -Arguments "--headless", $lmsExe, "daemon", "up"
    Hold-For 20 -Reason "LM Studio's daemon starts"
    $run = Invoke-GuestScript -TimeoutSec 3600 -Script ((Get-GuestFreeDiskText 3) + "`n" + (@'
$lms = '{{LMS}}'
$log = '{{LOG}}'
New-Item -ItemType Directory -Force (Split-Path -Parent $log) | Out-Null
# One lms call with a time limit, so that a prompt nobody answers cannot hang the run.
function Invoke-Lms {
    param([string[]]$Arguments, [int]$Seconds = 240)
    Remove-Item "$log.out", "$log.err" -ErrorAction SilentlyContinue
    $p = Start-Process -FilePath $lms -ArgumentList $Arguments -NoNewWindow -PassThru -RedirectStandardOutput "$log.out" -RedirectStandardError "$log.err"
    if (-not $p.WaitForExit($Seconds * 1000)) { $p.Kill(); "  timed out after $Seconds s" } else { "  exit: $($p.ExitCode)" }
    foreach ($file in "$log.out", "$log.err") { if (Test-Path $file) { Get-Content $file -Tail 8 | ForEach-Object { '  | ' + ($_ -replace '[^\x20-\x7E]', '') } } }
}
function Get-Listing { (@(& $lms ls 2>&1 | ForEach-Object { "$_" }) -join "`n") }
"--- lms get --help"
Invoke-Lms @('get', '--help') 30
$route = 'none'
$watch = Get-Date
foreach ($name in 'nomic-ai/nomic-embed-text-v1.5-GGUF@Q8_0', 'nomic-embed-text-v1.5@q8_0', 'nomic-embed-text-v1.5') {
    foreach ($yes in @('-y', '')) {
        if ((Get-Listing) -match '(?i)nomic') { break }
        $arguments = @('get', $name, '--gguf'); if ($yes) { $arguments += $yes }
        "--- lms $($arguments -join ' ')"
        Invoke-Lms $arguments 300
    }
    if ((Get-Listing) -match '(?i)nomic') { $route = "lms get $name"; break }
}
$getSeconds = [int]((Get-Date) - $watch).TotalSeconds
if ($route -eq 'none') {
    "--- falling back to lms import of the Q8_0 file"
    $file = '{{FILE}}'
    if (-not ((Test-Path $file) -and (Get-Item $file).Length -gt 100MB)) {
{{DOWNLOAD}}
    }
    Invoke-Lms @('import', $file, '--user-repo', 'nomic-ai/nomic-embed-text-v1.5-GGUF', '-y', '--copy') 300
    if ((Get-Listing) -match '(?i)nomic') { $route = 'lms import' }
}
"get seconds: $getSeconds"
"route: $route"
$listing = Get-Listing
"--- lms ls"
$listing
$key = ($listing -split "`n" | ForEach-Object { if ($_ -match '^\s*(\S*nomic\S*)') { $Matches[1] } } | Select-Object -First 1)
"key: $key"
$quant = ($listing -split "`n" | Where-Object { $_ -match '(?i)nomic' } | ForEach-Object { if ($_ -match '(?i)\b(Q\d\w*|F16|F32|BF16)\b') { $Matches[1] } } | Select-Object -First 1)
"quantization: $quant"
if ($key) {
    "--- lms load $key"
    $watch = Get-Date
    Invoke-Lms @('load', $key) 600
    "load seconds: $([int]((Get-Date) - $watch).TotalSeconds)"
}
"--- lms ps"
Invoke-Lms @('ps') 60
$models = Join-Path (Split-Path -Parent (Split-Path -Parent $lms)) 'models'
"model MB: $([math]::Round(((Get-ChildItem $models -Recurse -File -ErrorAction SilentlyContinue | Where-Object { $_.FullName -match 'nomic' } | Measure-Object Length -Sum).Sum) / 1MB, 1))"
'@).Replace('{{LMS}}', $lmsExe).Replace('{{LOG}}', "$embedLogs\lms").Replace('{{FILE}}', $nomicFile).Replace('{{DOWNLOAD}}', (Get-GuestDownloadText $nomicUrl $nomicFile)))
    $key = if ($run.Output -match "(?m)^key: (\S+)") { $Matches[1] } else { $null }
    $route = if ($run.Output -match "(?m)^route: (.+)$") { $Matches[1].Trim() } else { "unknown" }
    $quant = if ($run.Output -match "(?m)^quantization: (\S+)") { $Matches[1] } else { "not shown by lms ls" }
    $script:lmsQuantisation = $quant
    Set-EmbedFact "lmstudio/nomic" "modelMb" (Get-OutputNumber $run.Output "model MB: ([\d\.]+)")
    Set-EmbedFact "lmstudio/nomic" "pullS" (Get-OutputNumber $run.Output "get seconds: (\d+)")
    $loaded = $run.Output -match "(?s)--- lms ps.*nomic"
    # No picture: lms and its daemon have no window of the app under test to show.
    Add-Result -Id "LS2" -Title "lms get and load nomic-embed-text" -Expect "lms get downloads nomic-embed-text v1.5, lms load loads it and lms ps lists it" `
        -Status $(if ($route -like "lms get*" -and $loaded) { "pass" } elseif ($key -and $loaded) { "note" } else { "fail" }) -Output $run.Output `
        -Observed "No picture: the daemon runs without a window and lms prints to the guest's output. Model reached the machine by: $route (anything but 'lms get ...' means the catalog name or the -y flag was not accepted, see the output); model key '$key', quantization $quant, loaded: $loaded; $(($run.Output -split "`n" | Where-Object { $_ -match '^(get seconds|load seconds|model MB)' }) -join '; ')"
}

Test-Case "LS3" "Semantic search through LM Studio" "LM Studio's server and nomic-embed-text chosen: the model is listed, a reembed stores every document's vector, and the five searches answer" {
    Start-GuestExe -Exe $lmsExe -Arguments "server", "start", "--port", "1234"
    $wait = Wait-GuestServer -Url "http://127.0.0.1:1234/v1/models" -ServerProcess $lmsPattern -Seconds 120
    $resolved = Resolve-GuestModelId -Url "http://127.0.0.1:1234/v1/models" -Match "nomic"
    if (-not $resolved.Id) { throw "LM Studio lists no nomic model on port 1234; run LS1 and LS2 first. $($resolved.Output) $wait" }
    Set-EmbedFact "lmstudio/$($resolved.Id)" "modelMb" (Get-EmbedFact "lmstudio/nomic" "modelMb")
    Set-EmbedFact "lmstudio/$($resolved.Id)" "pullS" (Get-EmbedFact "lmstudio/nomic" "pullS")
    $quant = if ($script:lmsQuantisation) { $script:lmsQuantisation } else { "unknown (run LS2)" }
    Measure-RealEmbedder -Id "LS3" -Title "Semantic search through LM Studio" -Provider lmstudio -Model $resolved.Id `
        -ServerProcess $lmsPattern -Port 1234 -ModelFamily "nomic-embed-text v1.5" -Quantisation $quant `
        -StopScript ("& '$lmsExe' server stop 2>&1 | Out-Null; & '$lmsExe' daemon down 2>&1 | Out-Null") `
        -Note "llmster headless; runtime as LM Studio chose it. The model's quantization is what lms get picked, see LS2."
}

# ---------------------------------------------------------------- LM, Lemonade Server
# Run `-Only D2,LM1,LM2,LM3`. Sources (read 2026-11-21):
#  - https://github.com/lemonade-sdk/lemonade/blob/main/docs/guide/install/windows.md:
#    "Download and run the latest Lemonade MSI installer",
#    https://github.com/lemonade-sdk/lemonade/releases/latest/download/lemonade.msi (11 MB).
#  - src/cpp/installer/Product.wxs.in and .github/actions/install-lemonade-server-msi/action.yml
#    in that repository: `msiexec /i <msi> /qn /norestart` installs per user to
#    %LOCALAPPDATA%\lemonade_server (bin\lemonade.exe, bin\LemonadeServer.exe,
#    which embeds the server and a tray icon), adds bin to the user's PATH, and
#    the installer starts LemonadeServer.exe when it ends (AutoLaunchLemonade).
#  - docs/guide/cli.md: the CLI is `lemonade` (README's `lemonade-server pull` is the
#    older name), `lemonade pull <model>`, `lemonade load <model>`, `lemonade status`,
#    `lemonade unload`, port 13305 by default.
#  - src/cpp/resources/server_models.json: "nomic-embed-text-v1-GGUF" is
#    nomic-ai/nomic-embed-text-v1-GGUF:Q4_K_S, recipe llamacpp, about 80 MB. It is
#    v1, not v1.5: another model than the llama.cpp, LM Studio and Ollama cases.
# Not verified: that LemonadeServer.exe answers without a click after the
# install (LM2 starts it when `lemonade status` fails), the folder Lemonade
# keeps models in (LM2 looks for the file), and that loading the model fetches
# a llama.cpp backend (it is timed as "load" in LM2's output).
$lemonadeExe = "$guestHome\AppData\Local\lemonade_server\bin\lemonade.exe"
$lemonadeServerExe = "$guestHome\AppData\Local\lemonade_server\bin\LemonadeServer.exe"
$lemonadePattern = 'lemonade|lemond|\\llama-server\.exe$'

Test-Case "LM1" "Install Lemonade Server silently" "lemonade.msi installs for the user with /qn, and lemonade.exe reports its version" {
    $download = Invoke-GuestScript -Background -TimeoutSec 1200 -Script ((Get-GuestFreeDiskText 2) + "`n" + (Get-GuestDownloadText "https://github.com/lemonade-sdk/lemonade/releases/latest/download/lemonade.msi" "$guestHome\Downloads\lemonade\lemonade.msi") + @'

$signature = Get-AuthenticodeSignature '{{HOME}}\Downloads\lemonade\lemonade.msi'
"signature: $($signature.Status) $($signature.SignerCertificate.Subject)"
'result: downloaded'
'@.Replace('{{HOME}}', $guestHome))
    if ($download.Output -notmatch "result: downloaded") {
        Add-Result -Id "LM1" -Title "Install Lemonade Server silently" -Expect "the installer downloads" -Status fail -Output $download.Output `
            -Observed "the installer was not downloaded: $(($download.Output -split "`n" | Select-Object -Last 2) -join '; ')"
        return
    }
    $msi = "$guestHome\Downloads\lemonade\lemonade.msi"
    $watch = Get-Date
    # Not Invoke-GuestExe: the installer starts the server, which would keep the output pipe open.
    Start-GuestExe -Exe "C:\Windows\System32\msiexec.exe" -Arguments "/i", $msi, "/qn", "/norestart", "/L*V", "$guestHome\Downloads\lemonade\install.log"
    $installed = $false
    $deadline = (Get-Date).AddMinutes(10)
    while ((Get-Date) -lt $deadline -and -not $installed) {
        Start-Sleep -Seconds 10
        $state = (Invoke-GuestScript -TimeoutSec 60 -Script "`"msi running: `$(@(Get-CimInstance Win32_Process -Filter `"Name = 'msiexec.exe'`" | Where-Object { `$_.CommandLine -match 'lemonade.msi' }).Count)`"; `"exe: `$(Test-Path '$lemonadeExe')`"").Output
        $installed = $state -match "msi running: 0" -and $state -match "exe: True"
    }
    $seconds = [int]((Get-Date) - $watch).TotalSeconds
    Hold-For 10 -Reason "the server settles before its facts are read"
    $facts = (Invoke-GuestScript -TimeoutSec 180 -Script (@'
$exe = '{{EXE}}'
$ErrorActionPreference = 'Continue'
"version: $((@(& $exe --version 2>&1 | ForEach-Object { "$_" })) -join ' | ')"
"installed MB: $([math]::Round(((Get-ChildItem (Split-Path -Parent (Split-Path -Parent $exe)) -Recurse -File -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum) / 1MB, 1))"
"on user PATH: $(([Environment]::GetEnvironmentVariable('Path', 'User') -split ';') -contains (Split-Path $exe))"
"status: $((@(& $exe status 2>&1 | ForEach-Object { "$_" }) | Select-Object -First 3) -join ' | ')"
"processes: $((Get-Process | Where-Object { $_.ProcessName -match 'lemon' } | ForEach-Object { $_.ProcessName }) -join ', ')"
Remove-Item '{{HOME}}\Downloads\lemonade\lemonade.msi' -Force -ErrorAction SilentlyContinue
"msi deleted: $(-not (Test-Path '{{HOME}}\Downloads\lemonade\lemonade.msi'))"
'@.Replace('{{EXE}}', $lemonadeExe).Replace('{{HOME}}', $guestHome) + "`n" + (Get-GuestDefenderText "lemonade"))).Output
    $shot = Shot "lemonade-installed"
    Set-EmbedFact "lemonade" "version" $(if ($facts -match "(?m)^version: (.+)$") { $Matches[1].Trim() } else { $null })
    Set-EmbedFact "lemonade" "installMb" (Get-OutputNumber $facts "installed MB: ([\d\.]+)")
    Set-EmbedFact "lemonade" "downloadS" (Get-OutputNumber $download.Output "downloaded: [\d\.]+ MB in (\d+) s")
    Set-EmbedFact "lemonade" "installS" $seconds
    Add-Result -Id "LM1" -Title "Install Lemonade Server silently" -Expect "msiexec /i lemonade.msi /qn /norestart ends with lemonade.exe in place and a version" `
        -Status $(if ($installed -and $facts -match "version: \S") { "pass" } elseif ($installed) { "note" } else { "fail" }) -Shots @($shot) -Output ($download.Output + "`n--- after the install`n" + $facts) `
        -Observed "https://github.com/lemonade-sdk/lemonade/releases/latest/download/lemonade.msi; $(($download.Output -split "`n" | Where-Object { $_ -match '^(downloaded|signature)' }) -join '; '); msiexec /qn ended after $seconds s with lemonade.exe in place: $installed; $(($facts -split "`n" | Where-Object { $_ -match '^(version|installed MB|on user PATH|status|processes|msi deleted|Defender)' }) -join '; ')"
}

Test-Case "LM2" "lemonade pull nomic-embed-text-v1-GGUF" "the model is pulled as README says and loaded" {
    # Lemonade's llama-server needs the Visual C++ runtime as well (see LC1).
    $vc = Install-GuestVcRuntime
    $up =(Invoke-GuestScript -TimeoutSec 120 -Script "`$ErrorActionPreference = 'Continue'; (@(& '$lemonadeExe' status 2>&1 | ForEach-Object { `"`$_`" }) -join ' | '); `"status exit: `$LASTEXITCODE`"; `$global:LASTEXITCODE = 0").Output
    if ($up -notmatch "status exit: 0") {
        # The installer's own start did not happen or did not last.
        Start-GuestExe -Exe $lemonadeServerExe
        Hold-For 25 -Reason "Lemonade's server starts"
    }
    $run = Invoke-GuestScript -Background -TimeoutSec 3000 -Script (@'
$ErrorActionPreference = 'Continue'
$lemonade = '{{EXE}}'
$watch = Get-Date
$text = @(& $lemonade pull nomic-embed-text-v1-GGUF 2>&1 | ForEach-Object { "$_" })
"pull exit: $LASTEXITCODE after $([int]((Get-Date) - $watch).TotalSeconds) s"
"pull output ends: $((($text | Where-Object { $_.Trim() }) | Select-Object -Last 4) -join ' | ')"
$watch = Get-Date
$text = @(& $lemonade load nomic-embed-text-v1-GGUF 2>&1 | ForEach-Object { "$_" })
"load exit: $LASTEXITCODE after $([int]((Get-Date) - $watch).TotalSeconds) s"
"load output ends: $((($text | Where-Object { $_.Trim() }) | Select-Object -Last 4) -join ' | ')"
"--- lemonade list (nomic lines)"
@(& $lemonade list 2>&1 | ForEach-Object { "$_" }) | Where-Object { $_ -match 'nomic' }
"--- lemonade backends"
@(& $lemonade backends 2>&1 | ForEach-Object { "$_" }) | Select-Object -First 12
foreach ($root in '{{HOME}}\.cache', '{{HOME}}\AppData\Local\lemonade_server', '{{HOME}}\.lemonade') {
    foreach ($file in Get-ChildItem $root -Recurse -File -Filter '*nomic-embed-text-v1*.gguf' -ErrorAction SilentlyContinue) { "model file: $($file.FullName), $([math]::Round($file.Length / 1MB, 1)) MB" }
}
$global:LASTEXITCODE = 0
'@.Replace('{{EXE}}', $lemonadeExe).Replace('{{HOME}}', $guestHome))
    Set-EmbedFact "lemonade/nomic-embed-text-v1-GGUF" "pullS" (Get-OutputNumber $run.Output "pull exit: \d+ after (\d+) s")
    Set-EmbedFact "lemonade/nomic-embed-text-v1-GGUF" "modelMb" (Get-OutputNumber $run.Output "model file: [^\n]*, ([\d\.]+) MB")
    $ok = $run.Output -match "pull exit: 0" -and $run.Output -match "load exit: 0"
    Add-Result -Id "LM2" -Title "lemonade pull nomic-embed-text-v1-GGUF" -Expect "pull and load exit 0" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Output ("$vc`nstatus before: $up`n" + $run.Output) `
        -Observed "$vc; $(($run.Output -split "`n" | Where-Object { $_ -match '^(pull exit|load exit|model file)' }) -join '; ') (the load may fetch a llama.cpp backend: its time is in the load figure)"
}

Test-Case "LM3" "Semantic search through Lemonade" "Lemonade and nomic-embed-text-v1-GGUF chosen: the model is listed, a reembed stores every document's vector, and the five searches answer" {
    $resolved = Resolve-GuestModelId -Url "http://127.0.0.1:13305/v1/models", "http://127.0.0.1:13305/api/v1/models" -Match "nomic"
    if (-not $resolved.Id) { throw "Lemonade lists no nomic model on port 13305; run LM1 and LM2 first. $($resolved.Output)" }
    Set-EmbedFact "lemonade/$($resolved.Id)" "modelMb" (Get-EmbedFact "lemonade/nomic-embed-text-v1-GGUF" "modelMb")
    Set-EmbedFact "lemonade/$($resolved.Id)" "pullS" (Get-EmbedFact "lemonade/nomic-embed-text-v1-GGUF" "pullS")
    Measure-RealEmbedder -Id "LM3" -Title "Semantic search through Lemonade" -Provider lemonade -Model $resolved.Id `
        -ServerProcess $lemonadePattern -Port 13305 -ModelFamily "nomic-embed-text v1 (not v1.5)" -Quantisation "Q4_K_S (GGUF)" `
        -InstallFolder @("$guestHome\AppData\Local\lemonade_server") `
        -StopScript ("& '$lemonadeExe' unload 2>&1 | Out-Null") `
        -Note "README's model for Lemonade: v1, Q4_K_S, not the model of the llama.cpp, LM Studio and Ollama cases."
}

# ---------------------------------------------------------------- MR, mistral.rs
# Run `-Only D2,MR1,MR2,MR3`. Sources (read 2026-11-21):
#  - https://github.com/EricLBuehler/mistral.rs README, Quick Start, Windows:
#    `irm https://mistralrs.dev/install.ps1 | iex`; `mistralrs serve -m <model>`
#    (port 1234, web UI at /ui). Its `--host` is 0.0.0.0 by default ("127.0.0.1
#    accepts local connections only", guides/serve/openai-compatible-apis.md):
#    on 0.0.0.0 Windows Firewall asks the user to allow it, and in the 0.11.0
#    full pass that prompt covered the screen and caught the clicks of every
#    later case. Our docs name `--host 127.0.0.1`; MR2 runs that and fails
#    when a firewall prompt opens all the same, and closes it.
#  - https://mistralrs.dev/install.ps1: `-Yes` or the environment variable
#    MISTRALRS_INSTALL_YES=1 skips the menu; the prebuilt zip
#    mistralrs-cpu-x86_64-pc-windows-msvc.zip (32 MB, a GitHub release asset) is
#    unpacked to %USERPROFILE%\.mistralrs\mistralrs.exe, with a launcher
#    mistralrs.cmd in %USERPROFILE%\.local\bin.
#  - https://huggingface.co/Qwen/Qwen3-Embedding-0.6B: not gated, model.safetensors
#    1,191,586,416 bytes (BF16), Apache-2.0; listed in mistral.rs's supported models.
# Not verified: whether a processor-only guest of 3072 MB holds it (peak memory is
# what the case measures) and how long the first load takes; MR2 waits up to 25
# minutes and MR3 up to 40 for the job, and both report rather than hang.
$mistralExe = "$guestHome\.mistralrs\mistralrs.exe"
$mistralPattern = '\\\.mistralrs\\|\\mistralrs[^\\]*\.exe$'
$mistralModel = "Qwen/Qwen3-Embedding-0.6B"
$mistralModelId = $null

Test-Case "MR1" "Install mistral.rs" "README's installer command installs mistralrs.exe for the user" {
    # The installer checks the program it unpacked; without the Visual C++
    # runtime that check ended with 0xC0000135 on 2026-11-21 (see LC1).
    $vc = Install-GuestVcRuntime
    $run = Invoke-GuestScript -TimeoutSec 1800 -Script ((Get-GuestFreeDiskText 5) + "`n" + (@'
$watch = Get-Date
# README's command in its own PowerShell, with the installer's switch for "no menu".
$child = @(& powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; `$env:MISTRALRS_INSTALL_YES = '1'; irm https://mistralrs.dev/install.ps1 | iex" 2>&1 | ForEach-Object { "$_" })
"installer exit: $LASTEXITCODE"
"installed in $([int]((Get-Date) - $watch).TotalSeconds) s"
"installer output ends: $((($child | Where-Object { $_.Trim() }) | Select-Object -Last 8) -join ' | ')"
$exe = '{{EXE}}'
"exe: $(Test-Path $exe)"
if (-not (Test-Path $exe)) { 'result: no mistralrs.exe'; return }
"version: $((@(& $exe --version 2>&1 | ForEach-Object { "$_" })) -join ' | ')"
"installed MB: $([math]::Round(((Get-ChildItem (Split-Path -Parent $exe) -Recurse -File | Measure-Object Length -Sum).Sum) / 1MB, 1))"
$signature = Get-AuthenticodeSignature $exe
"signature: $($signature.Status) $($signature.SignerCertificate.Subject)"
'@).Replace('{{EXE}}', $mistralExe) + "`n" + (Get-GuestDefenderText "mistralrs") + "`n" + "'result: installed'")
    Set-EmbedFact "mistralrs" "version" $(if ($run.Output -match "(?m)^version: (.+)$") { $Matches[1].Trim() } else { $null })
    Set-EmbedFact "mistralrs" "installMb" (Get-OutputNumber $run.Output "installed MB: ([\d\.]+)")
    Set-EmbedFact "mistralrs" "installS" (Get-OutputNumber $run.Output "installed in (\d+) s")
    $ok = $run.Output -match "result: installed" -and $run.Output -match "exe: True"
    Add-Result -Id "MR1" -Title "Install mistral.rs" -Expect "irm https://mistralrs.dev/install.ps1 | iex installs mistralrs.exe" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Output ("$vc`n" + $run.Output) `
        -Observed "$vc; $(($run.Output -split "`n" | Where-Object { $_ -match '^(installer exit|installed in|exe:|version:|installed MB|signature|Defender)' }) -join '; ') (the script downloads and unpacks in one step: no separate download time)"
}

Test-Case "MR2" "mistralrs serve --host 127.0.0.1 -m Qwen/Qwen3-Embedding-0.6B" "README's command starts the server on port 1234 and it lists the model" {
    if (-not (Test-Path (Join-Path $PSScriptRoot "guest\serve-logged.ps1"))) { throw "guest\serve-logged.ps1 is missing" }
    $log = "$embedLogs\mistralrs"
    $watch = Get-Date
    Start-LoggedServer -Exe $mistralExe -Log $log -ArgLine "serve --host 127.0.0.1 -m $mistralModel"
    # The first start downloads the model (about 1.2 GB) and loads it.
    $wait = Wait-GuestServer -Url "http://127.0.0.1:1234/v1/models" -ServerProcess $mistralPattern -Seconds 1500 -Log $log
    $script:mistralQuant = "F32 (mistral.rs's choice on the processor)"
    $asWritten = "as written: $(($wait -split "`n" | Select-Object -First 1))"
    # mistral.rs of 2026-12 says it otherwise: "Primary device cpu needs 656
    # MiB (...), but only 561 MiB is usable under the memory goal."
    $tooBig = "does not fit|is usable under the memory goal"
    if ($wait -notmatch "answered after" -and $wait -match $tooBig) {
        # On 2026-11-22 README's command loaded the model as F32 (2272 MiB) and
        # refused: "This model does not fit on the devices [cpu (avail:
        # 1037MB)]". Its docs (reference/cli/serve.md) name --isq: "Quantize
        # the weights at load time (in-situ quantization, ISQ): a bit width".
        # Once more, 8-bit, which a machine with little free memory needs.
        $asWritten += " ($(($wait -split "`n" | Where-Object { $_ -match $tooBig } | Select-Object -First 1).Trim()))"
        $watch = Get-Date
        Start-LoggedServer -Exe $mistralExe -Log $log -ArgLine "serve --host 127.0.0.1 -m $mistralModel --isq 8"
        $wait = Wait-GuestServer -Url "http://127.0.0.1:1234/v1/models" -ServerProcess $mistralPattern -Seconds 1500 -Log $log
        $script:mistralQuant = "8-bit ISQ (--isq 8): README's command did not fit"
        $asWritten += "; with --isq 8: $(($wait -split "`n" | Select-Object -First 1))"
    }
    $seconds = [int]((Get-Date) - $watch).TotalSeconds
    $resolved = Resolve-GuestModelId -Url "http://127.0.0.1:1234/v1/models" -Match "Qwen3-Embedding"
    $script:mistralModelId = $resolved.Id
    $modelMb = Get-GuestFolderMb @("$guestHome\.cache\huggingface\hub\models--Qwen--Qwen3-Embedding-0.6B")
    Set-EmbedFact "mistralrs/$($resolved.Id)" "modelMb" $modelMb
    Set-EmbedFact "mistralrs/$($resolved.Id)" "pullS" $seconds
    $memory = (Invoke-GuestScript -TimeoutSec 60 -Script "`$free = [math]::Round((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory / 1KB); `"guest free memory MB: `$free`"").Output
    $shot = Shot "mistralrs-running"
    # The documented command keeps the server on 127.0.0.1, so Windows asks nothing.
    $prompt = Close-GuestFirewallPrompt
    Add-Result -Id "MR2" -Title "mistralrs serve --host 127.0.0.1 -m Qwen/Qwen3-Embedding-0.6B" -Expect "the server answers on 1234 and lists the model, within 25 minutes, and no Windows Firewall prompt opens" `
        -Status $(if ($prompt) { "fail" } elseif ($wait -match "answered after" -and $resolved.Id) { if ($script:mistralQuant -match "ISQ") { "note" } else { "pass" } } else { "fail" }) -Shots @($shot) -Output ($asWritten + "`n" + $wait + "`n" + $resolved.Output + "`n" + $memory) `
        -Observed "$asWritten (load, $seconds s from the last start; model on disk $modelMb MB); serving as $($script:mistralQuant); the server lists the model as '$($resolved.Id)'; $memory; $(if ($prompt) { "a Windows Firewall prompt opened ($prompt), closed with Cancel" } else { 'no Windows Firewall prompt' }); read the screenshot: the guest's desktop with no 'Windows Security' prompt"
}

Test-Case "MR3" "Semantic search through mistral.rs" "mistral.rs and Qwen3-Embedding-0.6B chosen: the model is listed, a reembed stores every document's vector, and the five searches answer" {
    if (-not $mistralModelId) { $mistralModelId = (Resolve-GuestModelId -Url "http://127.0.0.1:1234/v1/models" -Match "Qwen3-Embedding").Id }
    if (-not $mistralModelId) { throw "mistral.rs lists no Qwen3-Embedding model on port 1234; run MR1 and MR2 first" }
    Measure-RealEmbedder -Id "MR3" -Title "Semantic search through mistral.rs" -Provider mistralrs -Model $mistralModelId `
        -ServerProcess $mistralPattern -Port 1234 -ModelFamily "Qwen3-Embedding-0.6B" -Quantisation $(if ($script:mistralQuant) { $script:mistralQuant } else { "unknown" }) `
        -InstallFolder @("$guestHome\.mistralrs") -JobSeconds 2400 `
        -Note "README's model for mistral.rs, 0.6B parameters, 1024 dimensions: not the model of the llama.cpp, LM Studio and Ollama cases. Processor build; 3072 MB guest."
}

# ---------------------------------------------------------------- K, uninstall
# uninstall.cmd, as a double-click runs it, while the app and backend run and
# the start with Windows is on (AS3).
Test-Case "K1" "Uninstall while the app runs" "processes stopped; programs, PATH entry and shortcut removed" {
    $before = Get-Probe "before-uninstall" -Quick
    $exe = Invoke-GuestExe -Exe "C:\Windows\System32\cmd.exe" -TimeoutSec 120 -Arguments "/c", "$guestTarget\uninstall.cmd"
    $run = [pscustomobject]@{ ExitCode = $exe.ExitCode; Output = ($exe.Stdout + "`n" + $exe.Stderr).Trim() }
    Wait-ScreenSettled -TimeoutSec 3
    $shot = Shot "after-uninstall"
    $probe = Get-Probe "uninstalled"
    $left = @($probe.install.files | Where-Object { $_ } | ForEach-Object { $_.path })
    $problems = @()
    if ($probe.processes.Count) { $problems += "$($probe.processes.Count) CodeLore processes still run" }
    if ($left | Where-Object { $_ -like "*.exe" }) { $problems += "programs left behind" }
    if ($probe.userPath.targetCount) { $problems += "PATH entry left" }
    if ($probe.shortcut) { $problems += "shortcut left" }
    if ($probe.registry.autostart) { $problems += "the start with Windows is left: $($probe.registry.autostart)" }
    if ($probe.registry.appIdentity) { $problems += "the app's name for notifications is left in the registry" }
    if ($probe.registry.notificationIcon) { $problems += "notification-icon.png is left in the data folder" }
    Add-Result -Id "K1" -Title "Uninstall while the app runs" -Expect "processes stopped; programs, PATH entry, shortcut, start with Windows, notification name and its icon file removed" `
        -Status $(if ($problems -or $run.ExitCode -ne 0) { "fail" } else { "pass" }) -Shots @($shot) -Output $run.Output `
        -Observed "exit $($run.ExitCode); running before: $($before.processes.Count) processes; start with Windows before: '$($before.registry.autostart)', notification name before: $($before.registry.appIdentity), its icon file before: $($before.registry.notificationIcon);$(if ($problems) { $problems -join '; ' } else { 'removed' }); left in the install folder: $(if ($left) { $left -join ', ' } else { 'nothing' }); data folder files: $(Get-FileCount $probe.dataDir.files); settings folder files: $(Get-FileCount $probe.prefsDir.files)"
}

Test-Case "K2" "Reinstall, then uninstall with -PurgeData" "the data and settings folders are removed" {
    $cmd = "C:\Windows\System32\cmd.exe"
    $install = Invoke-GuestExe -Exe $cmd -TimeoutSec 120 -Arguments "/c", "$guestUnpacked\install.cmd"
    $run = Invoke-GuestExe -Exe $cmd -TimeoutSec 120 -Arguments "/c", "$guestTarget\uninstall.cmd", "-PurgeData"
    $probe = Get-Probe "purged"
    $dataLeft = Get-FileCount $probe.dataDir.files
    $prefsLeft = @($probe.prefsDir.files | Where-Object { $_ } | ForEach-Object { $_.path })
    $ok = $dataLeft -eq 0 -and $prefsLeft.Count -eq 0 -and $run.ExitCode -eq 0 -and $install.ExitCode -eq 0
    Add-Result -Id "K2" -Title "Reinstall, then uninstall with -PurgeData" -Expect "the data and settings folders are removed" `
        -Status $(if ($ok) { "pass" } else { "fail" }) -Output ($install.Stdout + "`n" + $install.Stderr + "`n" + $run.Stdout + "`n" + $run.Stderr).Trim() `
        -Observed "install exit $($install.ExitCode), uninstall exit $($run.ExitCode); files left in %LOCALAPPDATA%\CodeLore: $dataLeft; left in %APPDATA%\CodeLore: $(if ($prefsLeft) { $prefsLeft -join ', ' } else { 'nothing' })"
}

# ---------------------------------------------------------------- IS, the setup program
# The setup program (scripts\setup\codelore.iss) installs per user, runs
# install.ps1 from the package it carries, and uninstalls through the
# uninstall.ps1 it installed. Each case starts from no installation and puts
# the guest back to none, so that the next case, and U2 after them, find what
# they expect. They need the guest only, not the zip's unpacked folder, except
# IS5 and IS6, which make an install.cmd installation first.
$setupEntryKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{7DEA7959-917F-46EC-80A8-625E2A9B24F5}_is1'
$setupHold = "$($script:Vm.GuestDir)\hold"
$setupShortcut = "$guestHome\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\CodeLore.lnk"

# What is in the guest of the installation the setup program makes, one
# "name=value" line each, as a table. Lower-case names; the Apps entry's
# values are e_DisplayName and so on.
# Everything under both names is read: "lnk", "run", "datadir", "prefsdir", "aumid" are CodeLore's, the
# same with "old" at the end (lnkold, runold, datadirold, prefsdirold, aumidold) are CodeWiki's. The
# folder is $guestTarget, which is Programs\CodeWiki while a case runs over an older install.
function Get-SetupState {
    $run = Invoke-GuestScript -TimeoutSec 180 -Script (@'
$t = '{{TARGET}}'
$key = '{{KEY}}'
"folder=$(Test-Path -LiteralPath $t)"
"folderold=$(Test-Path -LiteralPath (Join-Path $env:LOCALAPPDATA 'Programs\CodeWiki'))"
"foldernew=$(Test-Path -LiteralPath (Join-Path $env:LOCALAPPDATA 'Programs\CodeLore'))"
$names = @()
if (Test-Path -LiteralPath $t) { $names = @(Get-ChildItem -LiteralPath $t -Force | ForEach-Object { $_.Name }) }
"names=$($names -join '|')"
$user = [Environment]::GetEnvironmentVariable('Path', 'User')
$same = @($user -split ';' | Where-Object { $_ -and $_.Trim().TrimEnd('\').ToLowerInvariant() -eq $t.TrimEnd('\').ToLowerInvariant() })
"pathcount=$($same.Count)"
$startMenu = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'
"lnk=$(Test-Path -LiteralPath (Join-Path $startMenu 'CodeLore.lnk'))"
"lnkold=$(Test-Path -LiteralPath (Join-Path $startMenu 'CodeWiki.lnk'))"
$lnkTarget = ''
foreach ($n in 'CodeLore', 'CodeWiki') {
    $file = Join-Path $startMenu "$n.lnk"
    if (Test-Path -LiteralPath $file) { $lnkTarget += "$n.lnk -> " + (New-Object -ComObject WScript.Shell).CreateShortcut($file).TargetPath + '; ' }
}
"lnktarget=$lnkTarget"
$entry = $null
if (Test-Path -LiteralPath $key) { $entry = Get-ItemProperty -LiteralPath $key }
"entry=$([bool]$entry)"
if ($entry) {
    foreach ($n in 'DisplayName', 'DisplayVersion', 'DisplayIcon', 'Publisher', 'UninstallString', 'QuietUninstallString') { "e_$n=$($entry.$n)" }
}
$runKey = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -ErrorAction SilentlyContinue
"run=$($runKey.CodeLore)"
"runold=$($runKey.CodeWiki)"
$data = Join-Path $env:LOCALAPPDATA 'CodeLore'
$prefs = Join-Path $env:APPDATA 'CodeLore'
$dataOld = Join-Path $env:LOCALAPPDATA 'CodeWiki'
$prefsOld = Join-Path $env:APPDATA 'CodeWiki'
"datadir=$(Test-Path -LiteralPath $data)"
"prefsdir=$(Test-Path -LiteralPath $prefs)"
"datadirold=$(Test-Path -LiteralPath $dataOld)"
"prefsdirold=$(Test-Path -LiteralPath $prefsOld)"
"datamarker=$(Test-Path -LiteralPath (Join-Path $data 'marker.txt'))"
"prefsmarker=$(Test-Path -LiteralPath (Join-Path $prefs 'marker.txt'))"
"datamarkerold=$(Test-Path -LiteralPath (Join-Path $dataOld 'marker.txt'))"
"prefsmarkerold=$(Test-Path -LiteralPath (Join-Path $prefsOld 'marker.txt'))"
$zoomFile = Join-Path $prefs 'zoom.txt'
"zoomkept=$(if (Test-Path -LiteralPath $zoomFile) { (Get-Content -LiteralPath $zoomFile -Raw).Trim() } else { '(none)' })"
"aumid=$(Test-Path -LiteralPath 'HKCU:\Software\Classes\AppUserModelId\CodeLore.App')"
"aumidold=$(Test-Path -LiteralPath 'HKCU:\Software\Classes\AppUserModelId\CodeWiki.App')"
"notifyicon=$(Test-Path -LiteralPath (Join-Path $data 'notification-icon.png'))"
"procs=$(@(Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -like 'codelore*' -or $_.ProcessName -like 'codewiki*' }).Count)"
# Every user PATH entry of either install folder, whichever folder $t is.
$pathBoth = @($user -split ';' | Where-Object { $_ -and ($_.Trim().TrimEnd('\').ToLowerInvariant() -like '*\programs\codelore' -or $_.Trim().TrimEnd('\').ToLowerInvariant() -like '*\programs\codewiki') })
"pathboth=$($pathBoth.Count)"
# What a new shell would find: the machine PATH and the user PATH as stored.
$env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + $user
$found = Get-Command codelore -ErrorAction SilentlyContinue
"command=$($found.Source)"
if ($found) { "version=$((& $found.Source --version 2>&1 | Out-String).Trim() -replace '\s+', ' ')" }
$shim = Get-Command codewiki -ErrorAction SilentlyContinue
"shimcommand=$($shim.Source)"
if ($shim) { "shimversion=$((& $shim.Source --version 2>&1 | Out-String).Trim() -replace '\s+', ' ')" }
'@).Replace('{{TARGET}}', $guestTarget).Replace('{{KEY}}', $setupEntryKey)
    $state = @{}
    foreach ($line in @($run.Output -split "`r?`n")) {
        if ($line -match '^([A-Za-z_]+)=(.*)$') { $state[$Matches[1]] = $Matches[2] }
    }
    # Empty output is a script that did not run, never "nothing installed".
    if (-not $state.ContainsKey("folder")) { throw "could not read the guest's installation: $($run.Output) $($run.Stderr)" }
    $state["names"] = @($state["names"] -split '\|' | Where-Object { $_ })
    $state
}

# What a setup-installed CodeLore must look like. Returns the problems.
function Test-SetupInstalled {
    param($State, [string]$Version)
    $problems = @()
    foreach ($need in "codelore.exe", "codelore-mcp.exe", "codelore-app.exe", "codewiki.exe", "codewiki-mcp.exe", "codewiki-app.exe", "plugins", "uninstall.ps1", "unins000.exe") {
        if ($State.names -notcontains $need) { $problems += "missing $need" }
    }
    if ($State.names -contains "install.ps1") { $problems += "install.ps1 is in the folder" }
    if ($State.pathcount -ne "1") { $problems += "user PATH holds the folder $($State.pathcount) times" }
    if ($State.lnk -ne "True") { $problems += "no Start menu shortcut CodeLore.lnk" }
    if ($State.entry -ne "True") {
        $problems += "no Apps entry"
    } else {
        if ($State.e_DisplayVersion -ne $Version) { $problems += "DisplayVersion is '$($State.e_DisplayVersion)'" }
        if ($State.e_DisplayName -ne "CodeLore") { $problems += "DisplayName is '$($State.e_DisplayName)'" }
        if ($State.e_Publisher -ne "CodeLore") { $problems += "Publisher is '$($State.e_Publisher)'" }
        if ($State.e_QuietUninstallString -ne "`"$guestTarget\unins000.exe`" /SILENT") { $problems += "QuietUninstallString is '$($State.e_QuietUninstallString)'" }
    }
    if ($State.version -notmatch [regex]::Escape($Version)) { $problems += "codelore --version said '$($State.version)' (found as '$($State.command)')" }
    $problems
}

# One line of what the guest holds, for a result.
function Format-SetupState {
    param($State)
    "folder $($State.folder) [$($State.names -join ', ')], user PATH entries $($State.pathcount), shortcut $($State.lnk) (CodeWiki.lnk $($State.lnkold)), Apps entry $($State.entry)$(if ($State.entry -eq 'True') { " (name '$($State.e_DisplayName)', version '$($State.e_DisplayVersion)', publisher '$($State.e_Publisher)')" }), Run value '$($State.run)' (CodeWiki's '$($State.runold)'), data folder $($State.datadir) (CodeWiki's $($State.datadirold)), settings folder $($State.prefsdir) (CodeWiki's $($State.prefsdirold)), notification identity $($State.aumid) (CodeWiki.App $($State.aumidold)), CodeLore and CodeWiki processes $($State.procs)"
}

# Run the setup program with switches and wait for it; the exit code is Setup's.
function Invoke-GuestSetup {
    param([string[]]$Arguments, [int]$TimeoutSec = 240)
    Invoke-GuestExe -Exe $guestSetup -TimeoutSec $TimeoutSec -Arguments $Arguments
}

# The uninstaller starts a copy of itself and may return before that copy has
# finished; wait until no uninstaller process is left.
function Wait-GuestUninstaller {
    Invoke-GuestScript -TimeoutSec 240 -Script @'
Start-Sleep -Seconds 3
$deadline = (Get-Date).AddSeconds(150)
do {
    $left = @(Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -match '^_?unins' })
    if ($left.Count) { Start-Sleep -Seconds 1 }
} while ($left.Count -and (Get-Date) -lt $deadline)
"uninstallers left: $($left.Count)"
'@ | Out-Null
}

# Uninstall through the Apps entry, as Settings > Apps does, and wait for it.
# -Quiet runs QuietUninstallString (/SILENT), else UninstallString with
# /VERYSILENT. Returns the run (ExitCode) and the log's text.
function Invoke-GuestUninstall {
    param([string]$Log, [switch]$Quiet, [string[]]$Extra = @())
    $state = Get-SetupState
    $command = if ($Quiet) { $state.e_QuietUninstallString } else { $state.e_UninstallString }
    if ($command -notmatch '^"([^"]+)"\s*(.*)$') { throw "the Apps entry has no usable uninstall command: '$command'" }
    $exe = $Matches[1]
    $arguments = @($Matches[2] -split '\s+' | Where-Object { $_ }) + $Extra
    if (-not $Quiet) { $arguments += "/VERYSILENT" }
    $arguments += "/SUPPRESSMSGBOXES", "/NORESTART", "/LOG=$Log"
    $run = Invoke-GuestExe -Exe $exe -TimeoutSec 240 -Arguments $arguments
    Wait-GuestUninstaller
    $text = (Invoke-GuestScript -Script "Get-Content -LiteralPath '$Log' -ErrorAction SilentlyContinue").Output
    [pscustomobject]@{ ExitCode = $run.ExitCode; Command = $command; Arguments = ($arguments -join " "); Stdout = $run.Stdout; Stderr = $run.Stderr; Log = $text }
}

# The guest's own text of a setup log.
function Get-GuestLog {
    param([string]$Log)
    (Invoke-GuestScript -Script "Get-Content -LiteralPath '$Log' -ErrorAction SilentlyContinue").Output
}

# Every Apps entry named CodeLore, the user's and the machine's: the path of
# each one's registry key, as PowerShell writes it ($setupEntryKey for the
# setup program's).
function Get-SetupEntryKey {
    $run = Invoke-GuestScript -Script @'
foreach ($root in 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall', 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall', 'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall') {
    Get-ChildItem -LiteralPath $root -ErrorAction SilentlyContinue | ForEach-Object {
        if ((Get-ItemProperty -LiteralPath $_.PSPath -ErrorAction SilentlyContinue).DisplayName -in 'CodeLore', 'CodeWiki') { "entry=$root\$($_.PSChildName)" }
    }
}
"entries read"
'@
    # Empty output is a script that did not run, never "no entry".
    if ($run.Output -notmatch 'entries read') { throw "could not read the guest's Apps entries: $($run.Output) $($run.Stderr)" }
    @($run.Output -split "`r?`n" | Where-Object { $_ -match '^entry=' } | ForEach-Object { $_.Substring(6).Trim() })
}

# Back to no installation, by whatever means: end the programs and the file
# holder, uninstall with the installed script, delete what is left, the data
# and settings folders, the Run value, the Apps entry and the PATH entry.
# True while the guest is known to hold no installation: a case's reset at its
# end set it, and nothing has installed since. The next case then need not
# reset again at its start; a case run alone still does (-IfDirty).
$script:setupClean = $false
function Reset-SetupGuest {
    param([switch]$IfDirty, [switch]$Final)
    if ($IfDirty -and $script:setupClean) {
        $script:setupClean = $false
        return
    }
    $run = Invoke-GuestScript -TimeoutSec 280 -Script (@'
$t = '{{TARGET}}'
$key = '{{KEY}}'
[System.IO.File]::WriteAllText('{{HOLD}}.release', 'release')
Get-CimInstance Win32_Process -ErrorAction SilentlyContinue | Where-Object { $_.CommandLine -like '*hold-file.ps1*' } |
    ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -like 'codelore*' -or $_.ProcessName -like 'codewiki*' } | Stop-Process -Force -ErrorAction SilentlyContinue
# An uninstaller a case left waiting on one of its questions (IS9).
Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -match '^_?unins|^_iu' } | Stop-Process -Force -ErrorAction SilentlyContinue
# Until what was ended has ended, at most two seconds.
$until = (Get-Date).AddSeconds(2)
while ((Get-Date) -lt $until -and @(Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -like 'codelore*' -or $_.ProcessName -like 'codewiki*' -or $_.ProcessName -match '^_?unins|^_iu' }).Count) { Start-Sleep -Milliseconds 100 }
# Both install folders, whichever one a case used: the package's own uninstaller where there is one.
$folders = @($t, (Join-Path $env:LOCALAPPDATA 'Programs\CodeLore'), (Join-Path $env:LOCALAPPDATA 'Programs\CodeWiki')) | Select-Object -Unique
foreach ($folder in $folders) {
    if (Test-Path -LiteralPath (Join-Path $folder 'uninstall.cmd')) {
        & "$env:SystemRoot\System32\cmd.exe" /c (Join-Path $folder 'uninstall.cmd') -PurgeData | Out-Null
    }
}
if (Test-Path -LiteralPath $key) { Remove-Item -LiteralPath $key -Recurse -Force -ErrorAction SilentlyContinue }
foreach ($identity in 'CodeLore.App', 'CodeWiki.App') {
    Remove-Item -LiteralPath "HKCU:\Software\Classes\AppUserModelId\$identity" -Recurse -Force -ErrorAction SilentlyContinue
}
foreach ($folder in $folders) {
    if (Test-Path -LiteralPath $folder) { Remove-Item -LiteralPath $folder -Recurse -Force -ErrorAction SilentlyContinue }
}
foreach ($folder in (Join-Path $env:LOCALAPPDATA 'CodeLore'), (Join-Path $env:APPDATA 'CodeLore'), (Join-Path $env:LOCALAPPDATA 'CodeWiki'), (Join-Path $env:APPDATA 'CodeWiki')) {
    if (Test-Path -LiteralPath $folder) { Remove-Item -LiteralPath $folder -Recurse -Force -ErrorAction SilentlyContinue }
}
foreach ($name in 'CodeLore', 'CodeWiki') {
    Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name $name -ErrorAction SilentlyContinue
}
$user = [Environment]::GetEnvironmentVariable('Path', 'User')
$gone = @($folders | ForEach-Object { $_.TrimEnd('\').ToLowerInvariant() })
$kept = @($user -split ';' | Where-Object { $_ -and $gone -notcontains $_.Trim().TrimEnd('\').ToLowerInvariant() })
[Environment]::SetEnvironmentVariable('Path', ($kept -join ';'), 'User')
foreach ($name in 'CodeLore', 'CodeWiki') {
    Remove-Item -LiteralPath (Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\$name.lnk") -Force -ErrorAction SilentlyContinue
}
"left: folder $(Test-Path -LiteralPath $t), entry $(Test-Path -LiteralPath $key)"
'@).Replace('{{TARGET}}', $guestTarget).Replace('{{KEY}}', $setupEntryKey).Replace('{{HOLD}}', $setupHold)
    # A reset that leaves CodeLore or CodeWiki behind would show up as a failure of the next case.
    if ($run.Output -notmatch 'left: folder (True|False), entry (True|False)') { throw "could not reset the guest's installation: $($run.Output) $($run.Stderr)" }
    if ($Matches[1] -eq 'True' -or $Matches[2] -eq 'True') { throw "the guest was not put back to no installation; left: $($Matches[0]) ($($run.Output))" }
    # Only the reset that ends a case (-Final) says the guest is clean for the next.
    $script:setupClean = [bool]$Final
}

# Hold a file open with no sharing, in a PowerShell that stays alive until a
# marker file appears: the file can then be neither replaced nor deleted.
$holdScript = @'
param([string]$Path, [string]$Marker)
$stream = [System.IO.File]::Open($Path, 'Open', 'Read', 'None')
try {
    [System.IO.File]::WriteAllText("$Marker.ready", "held")
    $deadline = (Get-Date).AddMinutes(20)
    while (-not (Test-Path -LiteralPath "$Marker.release") -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 300 }
} finally {
    $stream.Close()
}
'@
function Start-GuestFileHold {
    param([string]$GuestPath)
    $encoded = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($holdScript))
    Invoke-GuestScript -Script (@'
$file = '{{DIR}}\hold-file.ps1'
[System.IO.File]::WriteAllText($file, [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{{BODY}}')), (New-Object System.Text.UTF8Encoding $false))
Remove-Item -LiteralPath '{{HOLD}}.ready', '{{HOLD}}.release' -Force -ErrorAction SilentlyContinue
'@).Replace('{{DIR}}', $script:Vm.GuestDir).Replace('{{BODY}}', $encoded).Replace('{{HOLD}}', $setupHold) | Out-Null
    Start-GuestExe -Exe "C:\Windows\System32\conhost.exe" -Arguments "--headless", $powershell, "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
        "-File", "$($script:Vm.GuestDir)\hold-file.ps1", "-Path", $GuestPath, "-Marker", $setupHold
    $run = Invoke-GuestScript -TimeoutSec 90 -Script (@'
$deadline = (Get-Date).AddSeconds(45)
while (-not (Test-Path -LiteralPath '{{HOLD}}.ready') -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 500 }
"held: $(Test-Path -LiteralPath '{{HOLD}}.ready')"
'@).Replace('{{HOLD}}', $setupHold)
    if ($run.Output -notmatch 'held: True') { throw "the file $GuestPath was not held open: $($run.Output) $($run.Stderr)" }
}
function Stop-GuestFileHold {
    Invoke-GuestScript -TimeoutSec 90 -Script (@'
[System.IO.File]::WriteAllText('{{HOLD}}.release', 'release')
$deadline = (Get-Date).AddSeconds(30)
do {
    $left = @(Get-CimInstance Win32_Process -ErrorAction SilentlyContinue | Where-Object { $_.CommandLine -like '*hold-file.ps1*' })
    if ($left.Count) { Start-Sleep -Milliseconds 500 }
} while ($left.Count -and (Get-Date) -lt $deadline)
"holders left: $($left.Count)"
'@).Replace('{{HOLD}}', $setupHold) | Out-Null
}

# The installation install.cmd makes from the unpacked zip, which C1 unpacks;
# unpack it here when C1 did not run.
function Install-GuestWithCmd {
    $have = (Invoke-GuestScript -Script "Test-Path -LiteralPath '$guestUnpacked\install.cmd'").Output
    if ($have -notmatch 'True') {
        Invoke-GuestScript -Script "Expand-Archive -Path '$guestZip' -DestinationPath '$guestUnpacked' -Force" | Out-Null
    }
    Invoke-GuestExe -Exe "C:\Windows\System32\cmd.exe" -TimeoutSec 120 -Arguments "/c", "$guestUnpacked\install.cmd"
}

# The setup wizard's windows as Windows itself lists them. UI Automation found
# no button in the wizard on the first run (a "TWizardForm" window, buttons
# "Install" and "Finish" assumed), although the screenshot shows the Ready
# page with its Install button; so the wizard is read through the window
# tree instead: every visible top-level window with a title ("top=class;
# process;title"), and every child window of the wizard (title "Setup -
# CodeLore ..." or class TWizardForm) with its class, visible, enabled, place
# in screen pixels and text, asked with WM_GETTEXT because GetWindowText
# does not read another program's controls.
$setupWizardScript = @'
Add-Type -Namespace VmTest -Name Wizard -MemberDefinition '
[StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
public delegate bool EachWindow(IntPtr window, IntPtr data);
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
[DllImport("user32.dll")] public static extern bool EnumWindows(EachWindow each, IntPtr data);
[DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr parent, EachWindow each, IntPtr data);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
[DllImport("user32.dll")] public static extern bool IsWindowEnabled(IntPtr window);
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr window, System.Text.StringBuilder name, int size);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessageTimeout(IntPtr window, uint message, IntPtr wParam, System.Text.StringBuilder lParam, uint flags, uint timeout, out IntPtr result);
public static string ClassOf(IntPtr w) { System.Text.StringBuilder s = new System.Text.StringBuilder(256); GetClassName(w, s, 256); return s.ToString(); }
public static string TextOf(IntPtr w) { System.Text.StringBuilder s = new System.Text.StringBuilder(1024); IntPtr r; SendMessageTimeout(w, 0x000D, (IntPtr)1024, s, 0x0002, 2000, out r); return s.ToString(); }
public static uint ProcessOf(IntPtr w) { uint p; GetWindowThreadProcessId(w, out p); return p; }
public static string Place(IntPtr w) { Rect r; GetWindowRect(w, out r); return r.Left + "," + r.Top + "," + r.Right + "," + r.Bottom; }
[DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr window, int attribute, out Rect value, int size);
public static string Frame(IntPtr w) { Rect r; if (DwmGetWindowAttribute(w, 9, out r, 16) != 0) { GetWindowRect(w, out r); } return r.Left + "," + r.Top + "," + r.Right + "," + r.Bottom; }
public static System.Collections.Generic.List<IntPtr> Tops() { System.Collections.Generic.List<IntPtr> all = new System.Collections.Generic.List<IntPtr>(); EnumWindows(delegate(IntPtr w, IntPtr d) { if (IsWindowVisible(w)) { all.Add(w); } return true; }, IntPtr.Zero); return all; }
public static System.Collections.Generic.List<IntPtr> Children(IntPtr parent) { System.Collections.Generic.List<IntPtr> all = new System.Collections.Generic.List<IntPtr>(); EnumChildWindows(parent, delegate(IntPtr w, IntPtr d) { all.Add(w); return true; }, IntPtr.Zero); return all; }
'
# Without this, a scaled screen gives scaled numbers, and clicks miss.
[void][VmTest.Wizard]::SetProcessDPIAware()
foreach ($top in [VmTest.Wizard]::Tops()) {
    $class = [VmTest.Wizard]::ClassOf($top)
    $title = [VmTest.Wizard]::TextOf($top) -replace '\s+', ' '
    $process = (Get-Process -Id ([VmTest.Wizard]::ProcessOf($top)) -ErrorAction SilentlyContinue).ProcessName
    if ($title) { "top=$class;$process;$title" }
    # The wizard, and the uninstaller's message boxes: Inno's own is titled
    # "CodeLore Uninstall", the [Code] section's MsgBox only "Uninstall" (seen
    # 2026-11-26), and both belong to the uninstaller's process.
    $ofUninstaller = $class -eq '#32770' -and ($title -like '*CodeLore*' -or $title -eq 'Uninstall' -or $process -match '^_?unins|^_iu')
    if ($class -ne 'TWizardForm' -and $title -notlike 'Setup - CodeLore*' -and -not $ofUninstaller) { continue }
    # The wizard's visible frame (DWM's bounds, without the unseen resize border), for its picture.
    if ($class -eq 'TWizardForm') { "frame=$([VmTest.Wizard]::Frame($top))" }
    foreach ($child in [VmTest.Wizard]::Children($top)) {
        "control=$([VmTest.Wizard]::ClassOf($child));$([int][VmTest.Wizard]::IsWindowVisible($child));$([int][VmTest.Wizard]::IsWindowEnabled($child));$([VmTest.Wizard]::Place($child));$([VmTest.Wizard]::TextOf($child) -replace '\s+', ' ')"
    }
}
'@

# What the guest shows of the setup wizard: Tops (one "class;process;title"
# text per top-level window with a title) and Controls (the wizard's child
# windows, each with Class, Visible, Enabled, Text and the point in its
# middle, X and Y, where a click lands).
function Get-SetupWizard {
    $run = Invoke-GuestScript -TimeoutSec 90 -Script $setupWizardScript
    $tops = @()
    $controls = @()
    $frame = $null
    foreach ($line in @($run.Output -split "`r?`n")) {
        if ($line -match '^frame=(-?\d+),(-?\d+),(-?\d+),(-?\d+)$') {
            $frame = [pscustomobject]@{ Left = [int]$Matches[1]; Top = [int]$Matches[2]; Right = [int]$Matches[3]; Bottom = [int]$Matches[4] }
        } elseif ($line -match '^top=(.*)$') {
            $tops += $Matches[1].Trim()
        } elseif ($line -match '^control=([^;]*);(\d);(\d);(-?\d+),(-?\d+),(-?\d+),(-?\d+);(.*)$') {
            $controls += [pscustomobject]@{
                Class = $Matches[1]; Visible = $Matches[2] -eq "1"; Enabled = $Matches[3] -eq "1"
                Left = [int]$Matches[4]; Top = [int]$Matches[5]; Right = [int]$Matches[6]; Bottom = [int]$Matches[7]
                X = [int](([int]$Matches[4] + [int]$Matches[6]) / 2); Y = [int](([int]$Matches[5] + [int]$Matches[7]) / 2)
                Text = $Matches[8].Trim()
            }
        }
    }
    [pscustomobject]@{ Tops = $tops; Controls = $controls; Frame = $frame; Raw = $run.Output }
}

# One line of what the wizard showed, for a result or an error.
function Format-SetupWizard {
    param($Wizard)
    if (-not $Wizard) { return "nothing read" }
    "top-level windows: $($Wizard.Tops -join ' | '); wizard controls shown: $((@($Wizard.Controls | Where-Object { $_.Visible -and $_.Text }) | ForEach-Object { "$($_.Class) '$($_.Text)'$(if (-not $_.Enabled) { ' (disabled)' })" }) -join ', ')"
}

# A button of the setup wizard by its text (an & before the access key is
# left out); null while the wizard shows none. What was read last stays in
# $script:setupWizardSeen.
function Find-SetupButton {
    param([string]$Pattern)
    $wizard = Get-SetupWizard
    $script:setupWizardSeen = $wizard
    @($wizard.Controls | Where-Object {
            $_.Class -match 'Button' -and $_.Visible -and $_.Enabled -and $_.Right -gt $_.Left -and ($_.Text -replace '&', '') -match $Pattern
        }) | Select-Object -First 1
}

if ($Setup) {
    $setupVersion = Get-ZipVersion $Zip
    $setupSilent = "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"

    Test-Case "IS1" "Silent install with the setup program" "exit 0; the three programs, plugins, uninstall.ps1 and unins000.exe in the folder, no install.ps1; the PATH entry once; the shortcut; the Apps entry (CodeLore, the package's version, CodeLore); codelore --version answers; the shortcut starts one window" {
        Reset-SetupGuest -IfDirty
        try {
            $log = "C:\Users\Public\clvm-is1.log"
            $run = Invoke-GuestSetup -Arguments ($setupSilent + "/LOG=$log")
            $state = Get-SetupState
            $problems = @(Test-SetupInstalled $state $setupVersion)
            if ($run.ExitCode -ne 0) { $problems += "setup exited with $($run.ExitCode)" }
            $setupLog = Get-GuestLog $log
            # The shortcut, as the Start menu would run it.
            $script:appMark = Get-AppLogMark
            $script:appAsked = "default"
            Start-GuestExe -Exe "C:\Windows\explorer.exe" -Arguments $setupShortcut
            $window = Show-GuestWindow -ProcessName "codelore-app"
            Wait-AppPage -TimeoutSec 8
            Hold-For 1.5 -Reason "the page's entrance animation"
            $shot = Shot "setup-silent-app"
            $probe = Get-Probe "setup-silent" -Quick
            $windows = @(Get-App $probe | Where-Object { $_.hasWindow })
            if (@(Get-App $probe).Count -ne 1 -or $windows.Count -ne 1) { $problems += "the shortcut started $(@(Get-App $probe).Count) app processes, $($windows.Count) with a window" }
            Add-Result -Id "IS1" -Title "Silent install with the setup program" -Expect "exit 0, the files, PATH entry, shortcut and Apps entry in place, the version answers, the shortcut starts one window" `
                -Status $(if ($problems) { "fail" } else { "pass" }) -Shots @($shot) -Output ("setup log $log`n" + $setupLog + "`n--- stdout/stderr`n" + ($run.Stdout + "`n" + $run.Stderr).Trim()).Trim() `
                -Observed "setup.exe $($setupSilent -join ' ') /LOG: exit $($run.ExitCode); $(Format-SetupState $state); codelore --version: '$($state.version)'; $(if ($problems) { $problems -join '; ' } else { 'all in place' }); app started from the shortcut: $(@(Get-App $probe).Count) app process, $($windows.Count) window"
        } finally {
            Reset-SetupGuest -Final
        }
    }

    Test-Case "IS2" "Uninstall from the Apps entry" "exit 0 with the app running; the folder, PATH entry, shortcut, Run value and Apps entry gone; the data and settings folders stay" {
        Reset-SetupGuest -IfDirty
        try {
            $install = Invoke-GuestSetup -Arguments ($setupSilent + "/LOG=C:\Users\Public\clvm-is2-install.log")
            if ($install.ExitCode -ne 0) { throw "the silent install failed first: exit $($install.ExitCode)" }
            # What a user has by then: the start with Windows on (what AS1 turns on),
            # the app's name and logo for notifications (what its first Windows
            # notification writes, NI1), the app running, and data and settings
            # to keep.
            Invoke-GuestScript -Script (@'
New-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'CodeLore' -Value '{{RUN}}' -PropertyType String -Force | Out-Null
New-Item -ItemType Directory -Force (Join-Path $env:LOCALAPPDATA 'CodeLore'), (Join-Path $env:APPDATA 'CodeLore') | Out-Null
Set-Content -Path (Join-Path $env:LOCALAPPDATA 'CodeLore\marker.txt') -Value 'data'
Set-Content -Path (Join-Path $env:APPDATA 'CodeLore\marker.txt') -Value 'settings'
$icon = Join-Path $env:LOCALAPPDATA 'CodeLore\notification-icon.png'
Copy-Item -LiteralPath '{{TARGET}}\codelore-app.exe' -Destination $icon -Force
$key = 'HKCU:\Software\Classes\AppUserModelId\CodeLore.App'
New-Item -Path $key -Force | Out-Null
New-ItemProperty -Path $key -Name 'DisplayName' -Value 'CodeLore' -PropertyType String -Force | Out-Null
New-ItemProperty -Path $key -Name 'IconUri' -Value $icon -PropertyType ExpandString -Force | Out-Null
'@).Replace('{{RUN}}', $autostartCommand).Replace('{{TARGET}}', $guestTarget) | Out-Null
            Start-GuestApp -Arguments $guestRepo
            Wait-AppPage -TimeoutSec 15
            Hold-For 1.5 -Reason "the page's entrance animation"
            $before = Get-SetupState
            # The app's window, so that the record says what the picture shows: the pre-pass picture was the
            # bare desktop while the case said the app ran (2 processes).
            $isWindow = Get-GuestWindowInfo -ProcessName $script:AppProgram
            $windowText = if (-not $isWindow) { "the app has no window (it runs hidden, in the tray)" } elseif ($isWindow.Minimized) { "the app's window is minimized" } elseif (-not $isWindow.Foreground) { "the app's window is open but not in front" } else { "the app's window is open and in front" }
            $running = Shot "setup-uninstall-app-running"
            $log = "C:\Users\Public\clvm-is2.log"
            $run = Invoke-GuestUninstall -Log $log -Quiet
            Wait-ScreenSettled -TimeoutSec 3
            $shot = Shot "setup-uninstalled"
            $after = Get-SetupState
            $problems = @()
            if ($before.procs -eq "0") { $problems += "the app was not running before the uninstall" }
            if ($before.run -ne $autostartCommand) { $problems += "the Run value was not in place before ('$($before.run)')" }
            if ($before.aumid -ne "True" -or $before.notifyicon -ne "True") { $problems += "the notification name or icon was not in place before (key $($before.aumid), icon $($before.notifyicon))" }
            if ($after.aumid -eq "True") { $problems += "the notification name is left in the registry" }
            if ($after.notifyicon -eq "True") { $problems += "notification-icon.png is left in the data folder" }
            if ($run.ExitCode -ne 0) { $problems += "uninstall exited with $($run.ExitCode)" }
            if ($after.folder -eq "True") { $problems += "the folder is left: $($after.names -join ', ')" }
            if ($after.pathcount -ne "0") { $problems += "PATH entry left" }
            if ($after.lnk -eq "True") { $problems += "shortcut left" }
            if ($after.run) { $problems += "Run value left: $($after.run)" }
            if ($after.entry -eq "True") { $problems += "Apps entry left" }
            if ($after.procs -ne "0") { $problems += "$($after.procs) CodeLore processes still run" }
            if ($after.datamarker -ne "True" -or $after.prefsmarker -ne "True") { $problems += "data or settings were deleted (data marker $($after.datamarker), settings marker $($after.prefsmarker))" }
            Add-Result -Id "IS2" -Title "Uninstall from the Apps entry" -Expect "exit 0; programs, folder, PATH entry, shortcut, Run value and Apps entry gone; data and settings stay" `
                -Status $(if ($problems) { "fail" } else { "pass" }) -Shots @($running, $shot) -Output ("$($run.Command) $($run.Arguments)`n" + $run.Log).Trim() `
                -Observed "ran QuietUninstallString '$($run.Command)' plus $($run.Arguments) with the app running (processes before: $($before.procs)): exit $($run.ExitCode); after: $(Format-SetupState $after); $(if ($problems) { $problems -join '; ' } else { 'removed, data and settings kept' }); read the screenshots: 1 the guest before the uninstall, where $windowText (the script's answer from the window list, so the picture shows the app's window only when that says it is open), 2 the guest after it, with no CodeLore window and no uninstall error on the desktop"
        } finally {
            Reset-SetupGuest -Final
        }
    }

    Test-Case "IS3" "Uninstall refused while a program is held" "a non-zero exit, and the entry, PATH entry, shortcut and programs stay; after the file is released the uninstall succeeds" {
        Reset-SetupGuest -IfDirty
        try {
            $install = Invoke-GuestSetup -Arguments ($setupSilent + "/LOG=C:\Users\Public\clvm-is3-install.log")
            if ($install.ExitCode -ne 0) { throw "the silent install failed first: exit $($install.ExitCode)" }
            Start-GuestFileHold "$guestTarget\codelore-app.exe"
            $refusedRun = Invoke-GuestUninstall -Log "C:\Users\Public\clvm-is3-refused.log"
            Wait-ScreenSettled -TimeoutSec 2
            $refusedShot = Shot "setup-uninstall-refused"
            $kept = Get-SetupState
            $problems = @()
            if ($refusedRun.ExitCode -eq 0) { $problems += "the uninstall exited with 0 while codelore-app.exe was held" }
            if ($kept.entry -ne "True") { $problems += "the Apps entry is gone" }
            if ($kept.pathcount -ne "1") { $problems += "PATH entries $($kept.pathcount)" }
            if ($kept.lnk -ne "True") { $problems += "the shortcut is gone" }
            foreach ($need in "codelore.exe", "codelore-mcp.exe", "codelore-app.exe") {
                if ($kept.names -notcontains $need) { $problems += "$need is gone" }
            }
            # Let go; the same command must now work.
            Stop-GuestFileHold
            $doneRun = Invoke-GuestUninstall -Log "C:\Users\Public\clvm-is3-done.log"
            Wait-ScreenSettled -TimeoutSec 3
            $gone = Get-SetupState
            if ($doneRun.ExitCode -ne 0) { $problems += "the uninstall after the release exited with $($doneRun.ExitCode)" }
            if ($gone.folder -eq "True" -or $gone.entry -eq "True" -or $gone.pathcount -ne "0" -or $gone.lnk -eq "True") { $problems += "after the release: $(Format-SetupState $gone)" }
            Add-Result -Id "IS3" -Title "Uninstall refused while a program is held" -Expect "non-zero exit and everything kept while held; exit 0 and everything gone after" `
                -Status $(if ($problems) { "fail" } else { "pass" }) -Shots @($refusedShot) `
                -Output ("--- while held: $($refusedRun.Command) $($refusedRun.Arguments)`n" + $refusedRun.Log + "`n--- after the release`n" + $doneRun.Log).Trim() `
                -Observed "codelore-app.exe held open with no sharing: uninstall exit $($refusedRun.ExitCode); then $(Format-SetupState $kept); released, uninstall exit $($doneRun.ExitCode); then $(Format-SetupState $gone); $(if ($problems) { $problems -join '; ' } else { 'refused and kept while held, removed after' }); read the screenshot for what, if anything, the uninstaller showed"
        } finally {
            Reset-SetupGuest -Final
        }
    }

    Test-Case "IS4" "The setup wizard by mouse" "Ready to Install, a click on Install, the progress, the finish page with Start CodeLore, a click on Finish; the app's window appears and the folder is as after a silent install" {
        Reset-SetupGuest -IfDirty
        try {
            Start-GuestExe -Exe $guestSetup
            $install = $null
            for ($try = 0; $try -lt 15 -and -not $install; $try++) {
                Wait-ScreenSettled -TimeoutSec 4
                $install = Find-SetupButton '^&?Install$'
            }
            $ready = Shot "setup-wizard-ready"
            if ($GuideShots) {
                # The wizard's own visible frame, as the guest read it for its Install button; without
                # it, the middle of the screen, where the wizard opens (0.9.1's crop, with desktop round it).
                $frame = if ($script:setupWizardSeen) { $script:setupWizardSeen.Frame } else { $null }
                $rect = if ($frame -and $frame.Right -gt $frame.Left -and $frame.Bottom -gt $frame.Top) {
                    @($frame.Left, $frame.Top, ($frame.Right - $frame.Left), ($frame.Bottom - $frame.Top))
                } else {
                    $screen = Get-GuestScreenSize
                    @([int]($screen.Width * 0.30), [int]($screen.Height * 0.19), [int]($screen.Width * 0.40), [int]($screen.Height * 0.56))
                }
                Save-GuideShot -Name "setup-wizard.png" -Frame (Join-Path $shots $ready) -Rect $rect
            }
            if (-not $install) { throw "the wizard showed no Install button within a minute; read the screenshot; $(Format-SetupWizard $script:setupWizardSeen)" }
            $readyText = Format-SetupWizard $script:setupWizardSeen
            # What UI Automation sees of the same window, by the class Windows
            # gives it: recorded, to explain the first run's failure.
            $wizardClass = @($script:setupWizardSeen.Tops | Where-Object { $_ -match ';Setup - CodeLore' } | ForEach-Object { ($_ -split ';')[0] }) | Select-Object -First 1
            if (-not $wizardClass) { $wizardClass = "TWizardForm" }
            $readyUia = @(Get-GuestElements -Class $wizardClass | Where-Object { $_.Name })
            $readyText += "`nUI Automation under class '$wizardClass': $($readyUia.Count) named elements: $(($readyUia | ForEach-Object { "$($_.Kind) '$($_.Name)'$(if (-not $_.OnScreen) { ' (off screen)' })" }) -join ', ')"
            Send-RestedClick -X $install.X -Y $install.Y
            # Inno Setup shows "Preparing to Install", then the Installing page with its progress bar,
            # then Finish, all in a few seconds, and one read of the wizard takes about as long: the
            # pages are caught as frames, one every 0.4 s for 8 s, in one contact sheet (0.9.1's single
            # picture showed the Preparing page in pass 4 and the Finish page in pass 5).
            $progress = Save-ShotBurst "setup-wizard-progress" -Seconds 8 -Every 0.4
            $finish = $null
            for ($try = 0; $try -lt 40 -and -not $finish; $try++) {
                Wait-ScreenSettled -TimeoutSec 4
                $finish = Find-SetupButton '^&?Finish$'
            }
            $done = Shot "setup-wizard-finish"
            if (-not $finish) { throw "the wizard showed no Finish button within three minutes; read the screenshots; $(Format-SetupWizard $script:setupWizardSeen)" }
            $finishText = Format-SetupWizard $script:setupWizardSeen
            # The Start CodeLore box is an item of a check list, not a window
            # of its own: only UI Automation names it. Recorded, not judged; the
            # app's window appearing after Finish is what shows it was checked.
            $finishElements = @(Get-GuestElements -Class $wizardClass | Where-Object { $_.OnScreen -and $_.Name })
            $finishText += "`nUI Automation under class '$wizardClass': $(($finishElements | ForEach-Object { "$($_.Kind) '$($_.Name)'" }) -join ', ')"
            $startBox = @($finishElements | Where-Object { $_.Name -like "*Start CodeLore*" }).Count
            $script:appMark = Get-AppLogMark
            $script:appAsked = "default"
            Send-RestedClick -X $finish.X -Y $finish.Y
            $problems = @()
            try {
                [void](Show-GuestWindow -ProcessName "codelore-app" -TimeoutSec 90)
            } catch {
                $problems += "no app window appeared after Finish"
            }
            Wait-AppPage -TimeoutSec 8
            Hold-For 1.5 -Reason "the page's entrance animation"
            $shot = Shot "setup-wizard-app"
            $state = Get-SetupState
            $problems += @(Test-SetupInstalled $state $setupVersion)
            $probe = Get-Probe "setup-wizard" -Quick
            if (@(Get-App $probe | Where-Object { $_.hasWindow }).Count -ne 1) { $problems += "the app has $(@(Get-App $probe | Where-Object { $_.hasWindow }).Count) windows" }
            Add-Result -Id "IS4" -Title "The setup wizard by mouse" -Expect "Install and Finish by click; the app starts by itself from the checked Start CodeLore; the install is complete" `
                -Status $(if ($problems) { "fail" } else { "pass" }) -Shots @($ready, $progress, $done, $shot) `
                -Output ("ready page: $readyText`nfinish page: $finishText") `
                -Observed "run with no switches; clicked Install at $($install.X),$($install.Y) and Finish at $($finish.X),$($finish.Y); Start CodeLore box named by UI Automation on the finish page: $($startBox -gt 0) (it was left as it came: the app's window appearing shows it was checked); $(Format-SetupState $state); $(if ($problems) { $problems -join '; ' } else { 'all in place' }); read the four screenshots for the page order, the wording and the box (the second is a contact sheet of frames after the Install click: Preparing, the Installing page with its bar when the install lasts long enough to show it, then Finish)"
        } finally {
            Reset-SetupGuest -Final
        }
    }

    Test-Case "IS5" "Silent install over an install.cmd installation, app running" "exit 0 within 120 s with no prompt; the PATH entry once; the settings folder's marker and the Run value stay; the Apps entry appears; codelore --version answers" {
        Reset-SetupGuest -IfDirty
        try {
            $first = Install-GuestWithCmd
            if ($first.ExitCode -ne 0) { throw "install.cmd failed first: exit $($first.ExitCode)" }
            Invoke-GuestScript -Script (@'
New-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'CodeLore' -Value '{{RUN}}' -PropertyType String -Force | Out-Null
New-Item -ItemType Directory -Force (Join-Path $env:APPDATA 'CodeLore') | Out-Null
Set-Content -Path (Join-Path $env:APPDATA 'CodeLore\marker.txt') -Value 'settings'
'@).Replace('{{RUN}}', $autostartCommand) | Out-Null
            Start-GuestApp -Arguments $guestRepo
            Wait-AppPage -TimeoutSec 15
            Hold-For 1.5 -Reason "the page's entrance animation"
            $before = Get-SetupState
            $log = "C:\Users\Public\clvm-is5.log"
            $clock = [System.Diagnostics.Stopwatch]::StartNew()
            $run = Invoke-GuestSetup -Arguments ($setupSilent + "/LOG=$log") -TimeoutSec 150
            $seconds = [math]::Round($clock.Elapsed.TotalSeconds, 1)
            $shot = Shot "setup-over-install-cmd"
            $state = Get-SetupState
            $problems = @()
            if ($before.procs -eq "0") { $problems += "the app was not running before the setup" }
            if ($before.entry -eq "True") { $problems += "an Apps entry existed before the setup" }
            if ($run.ExitCode -ne 0) { $problems += "setup exited with $($run.ExitCode)" }
            if ($seconds -ge 120) { $problems += "setup took $seconds s" }
            if ($state.prefsmarker -ne "True") { $problems += "the settings folder's marker is gone" }
            if ($state.run -ne $autostartCommand) { $problems += "the Run value is '$($state.run)'" }
            $problems += @(Test-SetupInstalled $state $setupVersion)
            Add-Result -Id "IS5" -Title "Silent install over an install.cmd installation, app running" -Expect "exit 0 in under 120 s; PATH once; marker and Run value kept; Apps entry present; the version answers" `
                -Status $(if ($problems) { "fail" } else { "pass" }) -Shots @($shot) -Output ("setup log $log`n" + (Get-GuestLog $log) + "`n--- stdout/stderr`n" + ($run.Stdout + "`n" + $run.Stderr).Trim()).Trim() `
                -Observed "install.cmd first (exit $($first.ExitCode)), the app running ($($before.procs) processes), no Apps entry ($($before.entry)); then setup silent: exit $($run.ExitCode) after $seconds s; $(Format-SetupState $state); app processes after: $($state.procs); codelore --version: '$($state.version)'; $(if ($problems) { $problems -join '; ' } else { 'all in place' })"
        } finally {
            Reset-SetupGuest -Final
        }
    }

    Test-Case "IS6" "A failing install says why" "exit 7; the setup log holds 'CodeLore could not be installed'; no Apps entry is written" {
        Reset-SetupGuest -IfDirty
        try {
            $first = Install-GuestWithCmd
            if ($first.ExitCode -ne 0) { throw "install.cmd failed first: exit $($first.ExitCode)" }
            # A copy over a file that is held open with no sharing fails.
            Start-GuestFileHold "$guestTarget\codelore.exe"
            $log = "C:\Users\Public\clvm-is6.log"
            $run = Invoke-GuestSetup -Arguments ($setupSilent + "/LOG=$log")
            $shot = Shot "setup-failed"
            $state = Get-SetupState
            $text = Get-GuestLog $log
            $problems = @()
            if ($run.ExitCode -ne 7) { $problems += "setup exited with $($run.ExitCode), not 7" }
            if ($text -notmatch "CodeLore could not be installed") { $problems += "the setup log does not say 'CodeLore could not be installed'" }
            if ($state.entry -eq "True") { $problems += "an Apps entry was written" }
            Add-Result -Id "IS6" -Title "A failing install says why" -Expect "exit 7, the reason in the log, no Apps entry" `
                -Status $(if ($problems) { "fail" } else { "pass" }) -Shots @($shot) -Output ("setup log $log`n" + $text + "`n--- stdout/stderr`n" + ($run.Stdout + "`n" + $run.Stderr).Trim()).Trim() `
                -Observed "install.cmd first (exit $($first.ExitCode)), codelore.exe held open with no sharing, then setup silent: exit $($run.ExitCode); log says 'could not be installed': $($text -match 'CodeLore could not be installed'); Apps entry: $($state.entry); $(if ($problems) { $problems -join '; ' } else { 'failed as it should' })"
        } finally {
            Reset-SetupGuest -Final
        }
    }

    Test-Case "IS7" "Another folder is refused" "exit 7; the setup log holds 'CodeLore installs only to'; no CodeLore programs in the other folder, nothing in the default one, no Apps entry" {
        Reset-SetupGuest
        $elsewhere = "C:\Users\Public\clvm-elsewhere"
        try {
            $log = "C:\Users\Public\clvm-is7.log"
            # The folder has no space, so it needs no quotes; the harness would
            # hand Setup a quote inside an argument as \".
            $run = Invoke-GuestSetup -Arguments ($setupSilent + "/DIR=$elsewhere" + "/LOG=$log")
            $shot = Shot "setup-elsewhere-refused"
            $state = Get-SetupState
            $text = Get-GuestLog $log
            $other = (Invoke-GuestScript -Script (@'
$d = '{{DIR}}'
"exists=$(Test-Path -LiteralPath $d)"
$names = @()
if (Test-Path -LiteralPath $d) { $names = @(Get-ChildItem -LiteralPath $d -Force | ForEach-Object { $_.Name }) }
"names=$($names -join '|')"
$user = [Environment]::GetEnvironmentVariable('Path', 'User')
"inpath=$(@($user -split ';' | Where-Object { $_ -and $_.Trim().TrimEnd('\') -ieq $d }).Count)"
'@).Replace('{{DIR}}', $elsewhere)).Output
            if ($other -notmatch '(?m)^exists=(True|False)') { throw "could not read $elsewhere in the guest: $other" }
            $otherExists = $Matches[1]
            $otherNames = @(if ($other -match '(?m)^names=(.*)$') { $Matches[1].Trim() -split '\|' | Where-Object { $_ } })
            $otherInPath = if ($other -match '(?m)^inpath=(\d+)') { $Matches[1] } else { "?" }
            $problems = @()
            if ($run.ExitCode -ne 7) { $problems += "setup exited with $($run.ExitCode), not 7" }
            if ($text -notmatch "CodeLore installs only to") { $problems += "the setup log does not say 'CodeLore installs only to'" }
            $programs = @($otherNames | Where-Object { "codelore.exe", "codelore-mcp.exe", "codelore-app.exe", "plugins", "uninstall.ps1", "unins000.exe" -contains $_ })
            if ($programs) { $problems += "$elsewhere holds $($programs -join ', ')" }
            if ($otherInPath -ne "0") { $problems += "the user PATH holds $elsewhere $otherInPath times" }
            if ($state.entry -eq "True") { $problems += "an Apps entry was written" }
            if ($state.folder -eq "True" -and $state.names.Count) { $problems += "the default folder holds $($state.names -join ', ')" }
            if ($state.pathcount -ne "0") { $problems += "the user PATH holds the default folder $($state.pathcount) times" }
            Add-Result -Id "IS7" -Title "Another folder is refused" -Expect "exit 7, the reason in the log, nothing installed in either folder, no Apps entry" `
                -Status $(if ($problems) { "fail" } else { "pass" }) -Shots @($shot) -Output ("setup log $log`n" + $text + "`n--- stdout/stderr`n" + ($run.Stdout + "`n" + $run.Stderr).Trim()).Trim() `
                -Observed "setup silent with /DIR=$elsewhere`: exit $($run.ExitCode); log says 'installs only to': $($text -match 'CodeLore installs only to'); $elsewhere exists: $otherExists [$($otherNames -join ', ')], in the user PATH $otherInPath times; default folder: $(Format-SetupState $state); $(if ($problems) { $problems -join '; ' } else { 'refused, nothing written' })"
        } finally {
            Invoke-GuestScript -Script "Remove-Item -LiteralPath '$elsewhere' -Recurse -Force -ErrorAction SilentlyContinue" | Out-Null
            Reset-SetupGuest
        }
    }

    Test-Case "IS8" "Setup over a setup installation" "the second silent run exits 0; the PATH entry once; one Apps entry, with the version; codelore --version answers; then the uninstall from the entry exits 0 and leaves nothing" {
        Reset-SetupGuest -IfDirty
        try {
            $first = Invoke-GuestSetup -Arguments ($setupSilent + "/LOG=C:\Users\Public\clvm-is8-first.log")
            if ($first.ExitCode -ne 0) { throw "the first silent install failed: exit $($first.ExitCode)" }
            $log = "C:\Users\Public\clvm-is8.log"
            $run = Invoke-GuestSetup -Arguments ($setupSilent + "/LOG=$log")
            $shot = Shot "setup-over-setup"
            $state = Get-SetupState
            $entries = @(Get-SetupEntryKey)
            $problems = @()
            if ($run.ExitCode -ne 0) { $problems += "the second setup exited with $($run.ExitCode)" }
            $problems += @(Test-SetupInstalled $state $setupVersion)
            if ($entries.Count -ne 1 -or $entries[0] -ne $setupEntryKey) { $problems += "Apps entries named CodeLore: $($entries.Count) ($($entries -join ', '))" }
            $uninstall = Invoke-GuestUninstall -Log "C:\Users\Public\clvm-is8-uninstall.log" -Quiet
            Wait-ScreenSettled -TimeoutSec 3
            $gone = Get-SetupState
            $left = @(Get-SetupEntryKey)
            if ($uninstall.ExitCode -ne 0) { $problems += "the uninstall exited with $($uninstall.ExitCode)" }
            if ($gone.folder -eq "True") { $problems += "the folder is left: $($gone.names -join ', ')" }
            if ($gone.pathcount -ne "0") { $problems += "PATH entry left" }
            if ($gone.lnk -eq "True") { $problems += "shortcut left" }
            if ($left.Count) { $problems += "Apps entries left: $($left -join ', ')" }
            if ($gone.procs -ne "0") { $problems += "$($gone.procs) CodeLore processes still run" }
            Add-Result -Id "IS8" -Title "Setup over a setup installation" -Expect "second exit 0; PATH once; one Apps entry with the version; the version answers; then uninstall exit 0 and nothing left" `
                -Status $(if ($problems) { "fail" } else { "pass" }) -Shots @($shot) `
                -Output ("setup log $log`n" + (Get-GuestLog $log) + "`n--- stdout/stderr`n" + ($run.Stdout + "`n" + $run.Stderr).Trim() + "`n--- uninstall: $($uninstall.Command) $($uninstall.Arguments)`n" + $uninstall.Log).Trim() `
                -Observed "setup silent twice: exit $($first.ExitCode), then $($run.ExitCode); then $(Format-SetupState $state); Apps entries named CodeLore: $($entries.Count); codelore --version: '$($state.version)'; uninstall from QuietUninstallString: exit $($uninstall.ExitCode); then $(Format-SetupState $gone), Apps entries $($left.Count); $(if ($problems) { $problems -join '; ' } else { 'one installation, removed' })"
        } finally {
            Reset-SetupGuest -Final
        }
    }

    # Since 0.4.0 an uninstall the user watches asks whether to delete the
    # data and settings too (No is the default), and /PURGEDATA says Yes for a
    # silent one. Both start from a setup installation with data and settings
    # to delete (marker files) and the app's notification key.
    function Initialize-PurgeCase {
        param([string]$Name)
        Reset-SetupGuest
        $install = Invoke-GuestSetup -Arguments ($setupSilent + "/LOG=C:\Users\Public\clvm-$Name-install.log")
        if ($install.ExitCode -ne 0) { throw "the silent install failed first: exit $($install.ExitCode)" }
        Invoke-GuestScript -Script @'
New-Item -ItemType Directory -Force (Join-Path $env:LOCALAPPDATA 'CodeLore'), (Join-Path $env:APPDATA 'CodeLore') | Out-Null
Set-Content -Path (Join-Path $env:LOCALAPPDATA 'CodeLore\marker.txt') -Value 'data'
Set-Content -Path (Join-Path $env:APPDATA 'CodeLore\marker.txt') -Value 'settings'
'@ | Out-Null
    }

    Test-Case "IS9" "Uninstall from Settings > Apps, deleting data and settings" "the uninstall asks whether to delete the data and settings; Yes deletes both folders with the program" {
        Initialize-PurgeCase "is9"
        try {
            $before = Get-SetupState
            # UninstallString as Settings > Apps runs it: no switches, so the
            # uninstaller shows its questions.
            $command = $before.e_UninstallString
            if ($command -notmatch '^"([^"]+)"\s*(.*)$') { throw "the Apps entry has no usable uninstall command: '$command'" }
            Start-GuestExe -Exe $Matches[1] -Arguments @($Matches[2] -split '\s+' | Where-Object { $_ })
            $answered = @()
            # Not $shots: Shot reads the screenshots folder by that name.
            $pictures = @()
            # Inno's own "Are you sure ...", then CodeLore's question, then
            # "... was successfully removed": Yes, Yes, OK.
            foreach ($step in @(@{ Name = "confirm"; Button = '^Yes$' }, @{ Name = "purge-question"; Button = '^Yes$' }, @{ Name = "removed"; Button = '^OK$' })) {
                $button = $null
                $deadline = (Get-Date).AddSeconds(90 * $Pace)
                while (-not $button -and (Get-Date) -lt $deadline) {
                    Start-Sleep -Seconds 2
                    $button = Find-SetupButton $step.Button
                }
                $pictures += Shot "setup-uninstall-$($step.Name)"
                $texts = @($script:setupWizardSeen.Controls | Where-Object { $_.Visible -and $_.Text -and $_.Class -notmatch 'Button' } | ForEach-Object { $_.Text })
                $answered += "$($step.Name): $(if ($button) { "'$($button.Text -replace '&', '')' clicked" } else { 'no button' }); text '$(($texts -join ' ') -replace '\s+', ' ')'"
                if (-not $button) { break }
                Send-RestedClick -X $button.X -Y $button.Y
            }
            Wait-GuestUninstaller
            $after = Get-SetupState
            $asked = [bool]($answered | Where-Object { $_ -match "^purge-question: 'Yes' clicked; text '.*Delete your CodeLore data and settings" })
            $problems = @()
            if (-not $asked) { $problems += "the question about data and settings was not seen or not answered" }
            if ($before.datamarker -ne "True" -or $before.prefsmarker -ne "True") { $problems += "no data and settings before the uninstall" }
            if ($after.datadir -eq "True") { $problems += "the data folder is left" }
            if ($after.prefsdir -eq "True") { $problems += "the settings folder is left" }
            if ($after.folder -eq "True") { $problems += "the install folder is left: $($after.names -join ', ')" }
            if ($after.entry -eq "True") { $problems += "Apps entry left" }
            Add-Result -Id "IS9" -Title "Uninstall from Settings > Apps, deleting data and settings" -Expect "the question about data and settings; after Yes, no install folder, no Apps entry, no data folder, no settings folder" `
                -Status $(if ($problems) { "fail" } else { "pass" }) -Shots $pictures `
                -Observed "ran UninstallString '$command' as Settings > Apps does; $($answered -join '; '); after: $(Format-SetupState $after), data folder $($after.datadir), settings folder $($after.prefsdir); $(if ($problems) { $problems -join '; ' } else { 'all removed' })"
        } finally {
            Reset-SetupGuest -Final
        }
    }

    Test-Case "IS10" "Silent uninstall with /PURGEDATA" "QuietUninstallString plus /PURGEDATA exits 0 and deletes the data and settings folders with the program" {
        Initialize-PurgeCase "is10"
        try {
            $before = Get-SetupState
            $run = Invoke-GuestUninstall -Log "C:\Users\Public\clvm-is10.log" -Quiet -Extra "/PURGEDATA"
            $after = Get-SetupState
            $problems = @()
            if ($before.datamarker -ne "True" -or $before.prefsmarker -ne "True") { $problems += "no data and settings before the uninstall" }
            if ($run.ExitCode -ne 0) { $problems += "uninstall exited with $($run.ExitCode)" }
            if ($after.datadir -eq "True") { $problems += "the data folder is left" }
            if ($after.prefsdir -eq "True") { $problems += "the settings folder is left" }
            if ($after.folder -eq "True") { $problems += "the install folder is left: $($after.names -join ', ')" }
            if ($after.entry -eq "True") { $problems += "Apps entry left" }
            Add-Result -Id "IS10" -Title "Silent uninstall with /PURGEDATA" -Expect "exit 0; no install folder, no Apps entry, no data folder, no settings folder" `
                -Status $(if ($problems) { "fail" } else { "pass" }) -Output ("$($run.Command) $($run.Arguments)`n" + $run.Log).Trim() `
                -Observed "ran QuietUninstallString plus $($run.Arguments): exit $($run.ExitCode); after: $(Format-SetupState $after), data folder $($after.datadir), settings folder $($after.prefsdir); $(if ($problems) { $problems -join '; ' } else { 'all removed' })"
        } finally {
            Reset-SetupGuest -Final
        }
    }
}

# ---------------------------------------------------------------- RB1 to RB4, CodeWiki becomes CodeLore
# CodeLore was called CodeWiki. An installed CodeWiki 0.10.x is moved to CodeLore in two ways: its own
# in-app updater (which only swaps the files of the package and starts codewiki-app.exe, a shim in the
# package that starts codelore-app.exe) and the new setup program over the old one. Either way the install
# stays in Programs\CodeWiki, and the new app's first start moves the data folders, the Start menu
# shortcut, the Run value and the Apps entry to the CodeLore names. Each of RB1, RB2 and RB4 starts from
# no installation and puts the guest back to none, as the IS cases do; they need the older version
# (-OldZip, and for RB2 -OldSetup) and say so in a note when it is not given. RB3 needs only the package.

# CodeWiki 0.10.x as its README installs it: install.cmd of -OldZip, into Programs\CodeWiki. From here the
# helpers use the old names (Use-OldNames); the case ends with Reset-SetupGuest -Final and Use-NewNames
# -Fresh. Under -Hardened it also asks what Windows makes of the older programs. Returns the install's
# exit code, that answer (or null) and the output.
function Install-OldCodeWiki {
    Use-OldNames
    $guestOld = "$guestHome\Downloads\old"
    New-GuestDirectory $guestOld
    Copy-ToGuest -Path $OldZip -GuestDirectory $guestOld
    Invoke-GuestScript -Script "Expand-Archive -Path '$guestOld\$(Split-Path -Leaf $OldZip)' -DestinationPath '$guestOld\package' -Force" | Out-Null
    $install = Invoke-GuestExe -Exe "C:\Windows\System32\cmd.exe" -TimeoutSec 120 -Arguments "/c", "$guestOld\package\install.cmd"
    $start = if ($Hardened) { Resolve-GuestRefusal -Name codewiki } else { $null }
    [pscustomobject]@{ ExitCode = $install.ExitCode; Start = $start; Output = ($install.Stdout + "`n" + $install.Stderr).Trim() }
}

# What a user of the old CodeWiki has when it is updated, in the old names: the start with Windows on (the
# value the old app writes, "<install>\codewiki-app.exe" --tray; written here, since the case does not
# click the old window's switch), the app's name for Windows notifications and its icon file (what its first
# notification writes), data and settings to keep (a marker in each folder, and a zoom setting), and with
# -AppsEntry the Apps entry that the old setup program writes (install.cmd writes none).
function Initialize-OldUserState {
    param([string]$OldVersion, [switch]$AppsEntry)
    Invoke-GuestScript -Script (@'
$run = '"{{TARGET}}\codewiki-app.exe" --tray'
New-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'CodeWiki' -Value $run -PropertyType String -Force | Out-Null
$data = Join-Path $env:LOCALAPPDATA 'CodeWiki'
$prefs = Join-Path $env:APPDATA 'CodeWiki'
New-Item -ItemType Directory -Force $data, $prefs | Out-Null
Set-Content -Path (Join-Path $data 'marker.txt') -Value 'data'
Set-Content -Path (Join-Path $prefs 'marker.txt') -Value 'settings'
Set-Content -Path (Join-Path $prefs 'zoom.txt') -Value '110' -NoNewline
$icon = Join-Path $data 'notification-icon.png'
Copy-Item -LiteralPath '{{TARGET}}\codewiki-app.exe' -Destination $icon -Force
$identity = 'HKCU:\Software\Classes\AppUserModelId\CodeWiki.App'
New-Item -Path $identity -Force | Out-Null
New-ItemProperty -Path $identity -Name 'DisplayName' -Value 'CodeWiki' -PropertyType String -Force | Out-Null
New-ItemProperty -Path $identity -Name 'IconUri' -Value $icon -PropertyType ExpandString -Force | Out-Null
if ('{{ENTRY}}' -eq 'yes') {
    $key = '{{KEY}}'
    New-Item -Path $key -Force | Out-Null
    New-ItemProperty -LiteralPath $key -Name 'DisplayName' -Value 'CodeWiki' -PropertyType String -Force | Out-Null
    New-ItemProperty -LiteralPath $key -Name 'DisplayVersion' -Value '{{OLD}}' -PropertyType String -Force | Out-Null
    New-ItemProperty -LiteralPath $key -Name 'DisplayIcon' -Value '{{TARGET}}\codewiki-app.exe' -PropertyType String -Force | Out-Null
    New-ItemProperty -LiteralPath $key -Name 'Publisher' -Value 'CodeWiki' -PropertyType String -Force | Out-Null
    # What Inno Setup always writes besides (0.10.0's scripts/setup/codewiki.iss sets no more than
    # AppName, AppVersion, AppPublisher, UninstallDisplayName/Icon): InstallLocation is the install
    # folder WITH a trailing backslash (the app leaves an entry without it alone), "Inno Setup: App
    # Path" the same without it, and the two uninstall commands that the other cases run.
    New-ItemProperty -LiteralPath $key -Name 'InstallLocation' -Value '{{TARGET}}\' -PropertyType String -Force | Out-Null
    New-ItemProperty -LiteralPath $key -Name 'Inno Setup: App Path' -Value '{{TARGET}}' -PropertyType String -Force | Out-Null
    New-ItemProperty -LiteralPath $key -Name 'UninstallString' -Value '"{{TARGET}}\unins000.exe"' -PropertyType String -Force | Out-Null
    New-ItemProperty -LiteralPath $key -Name 'QuietUninstallString' -Value '"{{TARGET}}\unins000.exe" /SILENT' -PropertyType String -Force | Out-Null
    New-ItemProperty -LiteralPath $key -Name 'NoModify' -Value 1 -PropertyType DWord -Force | Out-Null
    New-ItemProperty -LiteralPath $key -Name 'NoRepair' -Value 1 -PropertyType DWord -Force | Out-Null
}
'@).Replace('{{TARGET}}', $guestTarget).Replace('{{ENTRY}}',$(if ($AppsEntry) { 'yes' } else { 'no' })).Replace('{{KEY}}', $setupEntryKey).Replace('{{OLD}}', $OldVersion) | Out-Null
}

# What must hold once an install over CodeWiki 0.10.x has been started as CodeLore (the app's first start
# moved the entries): the problems, none when all is as it should be. The install folder is
# $guestTarget, which is Programs\CodeWiki here. -AppsEntry also judges the Apps entry.
function Test-RenameMigrated {
    param($State, [Parameter(Mandatory)][string]$Version, [switch]$AppsEntry)
    $problems = @()
    if ($State.folder -ne "True" -or $State.folderold -ne "True") { $problems += "the install is not in Programs\CodeWiki" }
    if ($State.foldernew -eq "True") { $problems += "Programs\CodeLore exists beside it" }
    foreach ($need in "codelore.exe", "codelore-mcp.exe", "codelore-app.exe", "codewiki.exe", "codewiki-mcp.exe", "codewiki-app.exe", "uninstall.ps1") {
        if ($State.names -notcontains $need) { $problems += "missing $need" }
    }
    if ($State.datadir -ne "True" -or $State.datamarker -ne "True") { $problems += "%LOCALAPPDATA%\CodeLore does not hold the old data (folder $($State.datadir), marker $($State.datamarker))" }
    if ($State.prefsdir -ne "True" -or $State.prefsmarker -ne "True") { $problems += "%APPDATA%\CodeLore does not hold the old settings (folder $($State.prefsdir), marker $($State.prefsmarker))" }
    if ($State.zoomkept -ne "110") { $problems += "the zoom setting is '$($State.zoomkept)', not 110" }
    if ($State.datadirold -eq "True") { $problems += "%LOCALAPPDATA%\CodeWiki still exists" }
    if ($State.prefsdirold -eq "True") { $problems += "%APPDATA%\CodeWiki still exists" }
    if ($State.lnk -ne "True") { $problems += "CodeLore.lnk is missing" }
    elseif ($State.lnktarget -notlike "*CodeLore.lnk -> $guestTarget\codelore-app.exe*") { $problems += "CodeLore.lnk starts '$($State.lnktarget)'" }
    if ($State.lnkold -eq "True") { $problems += "CodeWiki.lnk is left" }
    $wantRun = "`"$guestTarget\codelore-app.exe`" --tray"
    if ($State.run -ne $wantRun) { $problems += "the Run value CodeLore is '$($State.run)', not '$wantRun'" }
    if ($State.runold) { $problems += "the Run value CodeWiki is left: '$($State.runold)'" }
    if ($State.aumidold -eq "True") { $problems += "the notification identity CodeWiki.App is left" }
    if ($State.pathcount -ne "1") { $problems += "user PATH holds the folder $($State.pathcount) times" }
    if ($AppsEntry) {
        if ($State.entry -ne "True") {
            $problems += "no Apps entry"
        } else {
            if ($State.e_DisplayName -ne "CodeLore") { $problems += "the Apps entry's DisplayName is '$($State.e_DisplayName)'" }
            if ($State.e_DisplayVersion -ne $Version) { $problems += "the Apps entry's DisplayVersion is '$($State.e_DisplayVersion)'" }
            if ($State.e_DisplayIcon -notlike "*codelore-app.exe*") { $problems += "the Apps entry's DisplayIcon is '$($State.e_DisplayIcon)'" }
            if ($State.e_Publisher -ne "CodeLore") { $problems += "the Apps entry's Publisher is '$($State.e_Publisher)'" }
        }
    }
    if ("$($State.command)" -ne "$guestTarget\codelore.exe") { $problems += "codelore on PATH is '$($State.command)'" }
    if ($State.version -notmatch [regex]::Escape($Version)) { $problems += "codelore --version said '$($State.version)'" }
    if ($State.shimversion -notmatch "^codewiki\s+$([regex]::Escape($Version))") { $problems += "codewiki --version said '$($State.shimversion)', not 'codewiki $Version'" }
    $problems
}

# Wait for the new app's first start to have moved the entries, which it does on a thread of its own,
# and return the state then.
function Wait-RenameMoved {
    $state = Wait-Until -What "the app has moved CodeWiki's entries to CodeLore" -TimeoutSec 60 -IntervalMs 2000 {
        $read = Get-SetupState
        if ($read.lnk -eq "True" -and $read.lnkold -ne "True" -and -not $read.runold -and $read.datadir -eq "True") { $read }
    }
    if ($state) { $state } else { Get-SetupState }
}

# The lines of the app's log that name CodeWiki's entries, for a case's output.
function Get-MovedEntriesLog {
    (Invoke-GuestScript -Script "Get-Content `"`$env:LOCALAPPDATA\CodeLore\logs\app.log`" -ErrorAction SilentlyContinue | Select-String 'entries|data folder|CodeWiki' | Select-Object -Last 12 | ForEach-Object { `$_.Line }").Output
}

$rbSilent = "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"

# RB1: the old in-app updater. CodeWiki 0.10.x, installed by install.cmd, with the start with Windows on
# and a repository registered, is offered the new release by the stand-in for GitHub (which serves the
# CodeWiki-named copy of the package), installs it, and comes back as CodeLore.
Test-Case "RB1" "CodeWiki 0.10 updates itself into CodeLore" "the old in-app updater swaps in the new package; the app comes back as CodeLore, in Programs\CodeWiki, with the repository and settings kept, the data folders, shortcut, Run value and Apps entry moved to CodeLore, and CodeWiki.App gone; codewiki --version says 'codewiki <version>' and codelore --version works from PATH" {
    if (-not $OldZip) {
        Add-Result -Id "RB1" -Title "CodeWiki 0.10 updates itself into CodeLore" -Expect "needs -OldZip" -Status note -Observed "skipped: no -OldZip (CodeWiki 0.10.x), which this case updates"
        return
    }
    Reset-SetupGuest -IfDirty
    $oldVersion = Get-ZipVersion $OldZip
    $newVersion = Get-ZipVersion $Zip
    try {
        $installed = Install-OldCodeWiki
        if ($installed.ExitCode -ne 0) { throw "the older version's install.cmd exited with $($installed.ExitCode): $($installed.Output)" }
        Initialize-OldUserState -OldVersion $oldVersion -AppsEntry
        # The repository: the old app opens a folder and registers it.
        $repo = Register-GuestProject "rb-repo"
        $before = Get-SetupState
        $serve = Start-UpdateStandIn
        Invoke-GuestScript -Script 'Remove-Item "$env:APPDATA\CodeWiki\update_checked.txt" -ErrorAction SilentlyContinue' | Out-Null
        Start-GuestApp -Arguments $repo
        Wait-AppPage -Legacy -TimeoutSec 25
        Hold-For 1.5 -Reason "the page's entrance animation"
        $a = Shot "rb1-old-app-offered"
        Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
        Send-Text "update codewiki"; Wait-ScreenSettled -TimeoutSec 3
        $b = Shot "rb1-update-in-palette"
        $mark = Get-AppLogMark
        Send-Keys "enter"
        # The new app moves the data folders at its first start: its log is the one in %LOCALAPPDATA%\CodeLore.
        Use-NewNames
        $budget = [System.Diagnostics.Stopwatch]::StartNew()
        [void](Wait-AppLog -Pattern "codelore-app $([regex]::Escape($newVersion)) started with" -Since $mark -TimeoutSec 75 -What "the updated app starts as codelore-app")
        [void](Wait-AppLog -Pattern "page drawn:" -Since $mark -TimeoutSec ([math]::Max(3, 75 - $budget.Elapsed.TotalSeconds / $Pace)) -What "the updated app draws its page")
        Hold-For 1.5 -Reason "the page's entrance animation"
        $c = Shot "rb1-after-update"
        $state = Wait-RenameMoved
        $probe = Get-Probe "rb1-after" -Quick
        $windows = @(Get-App $probe | Where-Object { $_.hasWindow })
        $titled = @($windows | Where-Object { $_.title -like "*CodeLore*" })
        $registered = @(Get-Registered $probe | Where-Object { $_.name -eq "rb-repo" })
        $asked = (Invoke-GuestScript -Script "Get-Content '$serve\requests.log' -ErrorAction SilentlyContinue | Select-Object -Last 8").Output
        $problems = @(Test-RenameMigrated $state $newVersion -AppsEntry)
        if ($installed.ExitCode -ne 0) { $problems += "install.cmd exit $($installed.ExitCode)" }
        if ((Get-App $probe).Count -ne 1 -or $windows.Count -ne 1) { $problems += "app processes named codelore-app: $((Get-App $probe).Count), with a window: $($windows.Count)" }
        if ($windows.Count -eq 1 -and $titled.Count -ne 1) { $problems += "the window's title is '$($windows[0].title)', not CodeLore" }
        if ($registered.Count -ne 1) { $problems += "rb-repo is not registered after the update" }
        Add-Result -Id "RB1" -Title "CodeWiki 0.10 updates itself into CodeLore" -Expect "after the update through the old updater: one codelore-app with a CodeLore window; rb-repo registered; settings (zoom, marker files) in the CodeLore folders and none in the CodeWiki ones; Programs\CodeWiki holds both sets of programs and Programs\CodeLore does not exist; CodeLore.lnk only; Run value CodeLore (codelore-app.exe --tray), none named CodeWiki; CodeWiki.App gone; the Apps entry (seeded as Inno Setup writes it, InstallLocation with a trailing backslash) named CodeLore at $newVersion with codelore-app.exe as icon and the publisher CodeLore; codewiki --version says 'codewiki $newVersion'; codelore --version answers" `
            -Status $(if ($problems) { "fail" } else { "pass" }) -Shots @($a, $b, $c) `
            -Output ("requests the stand-in saw:`n$asked`n--- before the update`n$(Format-SetupState $before)`n--- app.log`n$(Get-MovedEntriesLog)").Trim() `
            -Observed "installed $oldVersion by install.cmd (exit $($installed.ExitCode)); update through the old in-app updater (palette 'update codewiki', Enter), stand-in for GitHub serving CodeWiki-$newVersion-windows-x64.zip; then $(Format-SetupState $state); zoom setting '$($state.zoomkept)'; codewiki --version '$($state.shimversion)'; codelore --version '$($state.version)'; window title '$(($windows | ForEach-Object { $_.title }) -join ',')'; rb-repo registered: $($registered.Count); $(if ($problems) { $problems -join '; ' } else { 'all moved' }); read the screenshots: 1 the old CodeWiki app on rb-repo, before the update; 2 its palette typed 'update codewiki' with the update command listed; 3 the new window, drawn, on the same repository, branded CodeLore"
    } finally {
        Stop-UpdateStandIn
        Reset-SetupGuest -Final
        Use-NewNames -Fresh
    }
}

# RB2: the new setup program over the old one. The old setup program installs CodeWiki 0.10.x (an Apps
# entry, Programs\CodeWiki); the new one is run over it. It upgrades in the same folder (UsePreviousAppDir).
# Then the uninstall from the Apps entry leaves nothing of either name but the data folders.
Test-Case "RB2" "The new setup over the old CodeWiki setup" "the new setup upgrades in Programs\CodeWiki, the app starts as CodeLore and moves its entries as in RB1, and the uninstall leaves no file, shortcut, Run value, notification identity or PATH entry of either name, only the data folders" {
    if (-not $Setup) {
        Add-Result -Id "RB2" -Title "The new setup over the old CodeWiki setup" -Expect "needs the setup program" -Status note -Observed "skipped: no setup program of the package under test (-Setup)"
        return
    }
    if (-not $OldSetup) {
        Add-Result -Id "RB2" -Title "The new setup over the old CodeWiki setup" -Expect "needs -OldSetup" -Status note -Observed "skipped: no setup program of the older version (-OldSetup, default dist\old\CodeWiki-<previous>-windows-x64-setup.exe) was found"
        return
    }
    Reset-SetupGuest -IfDirty
    $newVersion = Get-ZipVersion $Zip
    $oldVersion = if ((Split-Path -Leaf $OldSetup) -match '^CodeWiki-(.+)-windows-x64-setup\.exe$') { $Matches[1] } else { "the older version" }
    try {
        Use-OldNames
        Copy-ToGuest -Path $OldSetup -GuestDirectory "$guestHome\Downloads"
        $guestOldSetup = "$guestHome\Downloads\$(Split-Path -Leaf $OldSetup)"
        $oldLog = "C:\Users\Public\clvm-rb2-old.log"
        $old = Invoke-GuestExe -Exe $guestOldSetup -TimeoutSec 240 -Arguments ($rbSilent + "/LOG=$oldLog")
        $oldStart = if ($Hardened) { Resolve-GuestRefusal -Name codewiki } else { $null }
        $oldState = Get-SetupState
        if ($old.ExitCode -ne 0) { throw "the older setup program exited with $($old.ExitCode): $($old.Stdout) $($old.Stderr)" }
        Initialize-OldUserState -OldVersion $oldVersion
        $repo = Register-GuestProject "rb-repo"
        # Over it: the new setup program.
        $log = "C:\Users\Public\clvm-rb2.log"
        $run = Invoke-GuestSetup -Arguments ($rbSilent + "/LOG=$log")
        Use-NewNames
        # The first start of the new app, from the shortcut the setup made, as the Start menu would run it.
        $script:appMark = Get-AppLogMark
        $script:appAsked = "default"
        $startedAt = Get-Date
        Start-GuestExe -Exe "C:\Windows\explorer.exe" -Arguments $setupShortcut
        [void](Show-GuestWindow -ProcessName "codelore-app")
        # The first start after an upgrade over 0.10 moves the data folders before it draws, and the
        # 0.11.0 pre-pass took its picture half drawn (the title, a progress bar, the heading: no icon,
        # no recent list) while the log line had been waited for only up to 25 s and a timeout went on
        # silently. So: the page's line, then the backend's answer (the recent list comes from it),
        # then a screen that stands still; a start that does not get there fails the case.
        $pageLine = Wait-AppPage -TimeoutSec 90 -PassThru
        $drawnAfter = [math]::Round(((Get-Date) - $startedAt).TotalSeconds, 1)
        $answered = Wait-Until -What "the new app's backend answers after the upgrade" -TimeoutSec 60 -IntervalMs 1000 {
            $backend = Get-GuestBackendState
            $backend -and $backend.Alive -and $backend.Health -eq 200
        }
        Hold-For 1.5 -Reason "the page's entrance animation"
        $still = Wait-ScreenStill -TimeoutSec 20 -QuietMs 1500 -MinSec 2 -What "the new app's page stands still after the upgrade" -PassThru
        $settledAfter = [math]::Round(((Get-Date) - $startedAt).TotalSeconds, 1)
        $a = Shot "rb2-new-app-after-setup"
        $state = Wait-RenameMoved
        $probe = Get-Probe "rb2-after" -Quick
        $windows = @(Get-App $probe | Where-Object { $_.hasWindow -and $_.title -like "*CodeLore*" })
        $registered = @(Get-Registered $probe | Where-Object { $_.name -eq "rb-repo" })
        $problems = @(Test-RenameMigrated $state $newVersion -AppsEntry)
        if ($run.ExitCode -ne 0) { $problems += "the new setup exited with $($run.ExitCode)" }
        if ($oldState.e_DisplayName -ne "CodeWiki") { $problems += "the older setup made no Apps entry named CodeWiki ('$($oldState.e_DisplayName)')" }
        if ($windows.Count -ne 1) { $problems += "CodeLore windows after the start from the shortcut: $($windows.Count)" }
        if ($registered.Count -ne 1) { $problems += "rb-repo is not registered after the upgrade" }
        if (-not $pageLine) { $problems += "the app's log did not say the page was drawn within 90 s of the start from the shortcut" }
        if (-not $answered) { $problems += "the new app's backend did not answer within 60 s more" }
        if (-not $still) { $problems += "the screen did not stand still within 20 s more: the picture may be half drawn" }
        $setupLog = Get-GuestLog $log
        # The uninstall, from the Apps entry, with the app running and no purge: it must leave the data and
        # settings folders and nothing else of either name.
        $uninstallLog = "C:\Users\Public\clvm-rb2-uninstall.log"
        $gone = Invoke-GuestUninstall -Log $uninstallLog -Quiet
        $after = Get-SetupState
        $leftOver = @()
        if ($gone.ExitCode -ne 0) { $leftOver += "the uninstall exited with $($gone.ExitCode)" }
        if ($after.folder -eq "True" -or $after.folderold -eq "True" -or $after.foldernew -eq "True") { $leftOver += "an install folder is left" }
        if ($after.entry -eq "True") { $leftOver += "the Apps entry is left" }
        if ($after.pathboth -ne "0") { $leftOver += "$($after.pathboth) user PATH entries of either folder are left" }
        if ($after.lnk -eq "True" -or $after.lnkold -eq "True") { $leftOver += "a Start menu shortcut is left (CodeLore.lnk $($after.lnk), CodeWiki.lnk $($after.lnkold))" }
        if ($after.run -or $after.runold) { $leftOver += "a Run value is left ('$($after.run)', '$($after.runold)')" }
        if ($after.aumid -eq "True" -or $after.aumidold -eq "True") { $leftOver += "a notification identity is left (CodeLore.App $($after.aumid), CodeWiki.App $($after.aumidold))" }
        if ($after.procs -ne "0") { $leftOver += "$($after.procs) CodeLore or CodeWiki processes still run" }
        if ($after.datadirold -eq "True" -or $after.prefsdirold -eq "True") { $leftOver += "a CodeWiki data folder is left" }
        if ($after.datamarker -ne "True" -or $after.prefsmarker -ne "True") { $leftOver += "the data and settings folders were deleted without a purge" }
        $problems += $leftOver
        Add-Result -Id "RB2" -Title "The new setup over the old CodeWiki setup" -Expect "after the new setup over $oldVersion's: Programs\CodeWiki still the install folder, the app as CodeLore with everything moved (as RB1), the Apps entry CodeLore at $newVersion; after the uninstall without a purge no file, shortcut, Run value, AppUserModelId key or PATH entry of either name is left, and the data folders are" `
            -Status $(if ($problems) { "fail" } else { "pass" }) -Shots @($a) `
            -Output ("older setup log $oldLog`n$((Get-GuestLog $oldLog))`n--- new setup log $log`n$setupLog`n--- uninstall log $uninstallLog`n$($gone.Log)`n--- app.log`n$(Get-MovedEntriesLog)").Trim() `
            -Observed "older setup: exit $($old.ExitCode)$(if ($oldStart -and $oldStart.Status -ne 'started') { ", which Windows refused to start until the rules $($oldStart.Rules -join '; ') were in audit" }), then $(Format-SetupState $oldState); new setup over it: exit $($run.ExitCode); the app started from CodeLore.lnk (the log's page-drawn line $(if ($pageLine) { "$drawnAfter s after the start" } else { 'never came' }), backend answered: $([bool]$answered), screen still: $([bool]$still), picture taken $settledAfter s after the start); then $(Format-SetupState $state); codewiki --version '$($state.shimversion)'; codelore --version '$($state.version)'; Apps entry '$($state.e_DisplayName)' $($state.e_DisplayVersion), icon '$($state.e_DisplayIcon)'; uninstall: exit $($gone.ExitCode), then $(Format-SetupState $after); $(if ($problems) { $problems -join '; ' } else { 'all moved, and all removed but the data folders' }); read the screenshot: the CodeLore window, taken once the page's line, the backend's answer and a still screen were seen, so Home should show its heading, subtitle, icon, Open folder card and a recent list; whether rb-repo is in that list is for the reader (the probe says it is registered: $($registered.Count)); a half-drawn page (a progress bar and the heading only) is a failure that only the reader of the picture can report"
    } finally {
        Reset-SetupGuest -Final
        Use-NewNames -Fresh
    }
}

# RB3: a fresh install of the package under test names nothing CodeWiki: in the Start menu, the Run
# values, the Apps entry, the notification identities, nor in the folders under %LOCALAPPDATA% and
# %APPDATA%. It is made by the setup program when there is one (which also writes the Apps entry), else
# by install.cmd; the app runs, with the start with Windows turned on, so that every one of those
# places holds what CodeLore writes. The shims of the old names are in the folder and answer.
Test-Case "RB3" "A fresh install names nothing CodeWiki" "no CodeWiki in the Start menu names, the Run values, the Apps entry, the notification identities or the folders under %LOCALAPPDATA% and %APPDATA%; CodeLore in each; the three shims are in the install folder and codewiki --version answers" {
    Reset-SetupGuest -IfDirty
    $newVersion = Get-ZipVersion $Zip
    try {
        Use-NewNames -Fresh
        $by = if ($guestSetup) { "the setup program" } else { "install.cmd" }
        if ($guestSetup) {
            $install = Invoke-GuestSetup -Arguments ($rbSilent + "/LOG=C:\Users\Public\clvm-rb3.log")
            $installOut = ($install.Stdout + "`n" + $install.Stderr).Trim()
        } else {
            $install = Install-GuestWithCmd
            $installOut = ($install.Stdout + "`n" + $install.Stderr).Trim()
        }
        Start-GuestApp -Arguments $guestRepo
        Wait-AppPage -TimeoutSec 25
        Hold-For 1.5 -Reason "the page's entrance animation"
        $a = Set-GuestAutostart
        $b = Shot "rb3-autostart-on"
        $state = Get-SetupState
        $names = (Invoke-GuestScript -TimeoutSec 120 -Script @'
$start = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'
"startmenu=" + ((Get-ChildItem -LiteralPath $start -Filter '*.lnk' -ErrorAction SilentlyContinue | ForEach-Object { $_.Name }) -join '|')
"run=" + (((Get-Item 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -ErrorAction SilentlyContinue).Property) -join '|')
"identities=" + ((Get-ChildItem 'HKCU:\Software\Classes\AppUserModelId' -ErrorAction SilentlyContinue | ForEach-Object { $_.PSChildName }) -join '|')
$apps = foreach ($root in 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall', 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall', 'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall') {
    Get-ChildItem -LiteralPath $root -ErrorAction SilentlyContinue | ForEach-Object { $p = Get-ItemProperty -LiteralPath $_.PSPath -ErrorAction SilentlyContinue; "$($p.DisplayName) ($($p.Publisher))" }
}
"apps=" + (@($apps | Where-Object { $_ -match 'Code(Lore|Wiki)' }) -join '|')
"local=" + ((Get-ChildItem -LiteralPath $env:LOCALAPPDATA -Directory -ErrorAction SilentlyContinue | ForEach-Object { $_.Name }) -join '|')
"roaming=" + ((Get-ChildItem -LiteralPath $env:APPDATA -Directory -ErrorAction SilentlyContinue | ForEach-Object { $_.Name }) -join '|')
"programs=" + ((Get-ChildItem -LiteralPath (Join-Path $env:LOCALAPPDATA 'Programs') -Directory -ErrorAction SilentlyContinue | ForEach-Object { $_.Name }) -join '|')
'@).Output
        $read = { param($key) if ($names -match "(?m)^${key}=(.*)$") { @($Matches[1].Trim() -split '\|' | Where-Object { $_ }) } else { @() } }
        $problems = @()
        foreach ($place in @(
                @{ Key = "startmenu"; Text = "Start menu shortcuts" }, @{ Key = "run"; Text = "Run values" },
                @{ Key = "identities"; Text = "notification identities" }, @{ Key = "local"; Text = "folders under %LOCALAPPDATA%" },
                @{ Key = "roaming"; Text = "folders under %APPDATA%" }, @{ Key = "programs"; Text = "folders under %LOCALAPPDATA%\Programs" })) {
            $found = @(& $read $place.Key)
            $old = @($found | Where-Object { $_ -match "CodeWiki" })
            if ($old) { $problems += "$($place.Text) named CodeWiki: $($old -join ', ')" }
        }
        $apps = @(& $read "apps")
        if ($apps | Where-Object { $_ -match "CodeWiki" }) { $problems += "an Apps entry names CodeWiki: $($apps -join ', ')" }
        if ($guestSetup -and -not ($apps | Where-Object { $_ -match "^CodeLore" })) { $problems += "the setup program wrote no Apps entry named CodeLore" }
        if (@(& $read "startmenu") -notcontains "CodeLore.lnk") { $problems += "CodeLore.lnk is not in the Start menu" }
        if (@(& $read "run") -notcontains "CodeLore") { $problems += "the Run value CodeLore is not there after turning the start with Windows on" }
        if (@(& $read "local") -notcontains "CodeLore") { $problems += "%LOCALAPPDATA%\CodeLore does not exist" }
        if (@(& $read "roaming") -notcontains "CodeLore") { $problems += "%APPDATA%\CodeLore does not exist" }
        foreach ($shim in "codewiki.exe", "codewiki-mcp.exe", "codewiki-app.exe") {
            if ($state.names -notcontains $shim) { $problems += "the shim $shim is not in the install folder" }
        }
        if ($state.shimversion -notmatch "^codewiki\s+$([regex]::Escape($newVersion))") { $problems += "codewiki --version said '$($state.shimversion)', not 'codewiki $newVersion'" }
        if ($state.version -notmatch [regex]::Escape($newVersion)) { $problems += "codelore --version said '$($state.version)'" }
        if ($install.ExitCode -ne 0) { $problems += "$by exited with $($install.ExitCode)" }
        Add-Result -Id "RB3" -Title "A fresh install names nothing CodeWiki" -Expect "installed by $by on a guest with no CodeWiki: no CodeWiki in the Start menu names, the Run values, the Apps entries, the notification identities, the folders under %LOCALAPPDATA%, %LOCALAPPDATA%\Programs and %APPDATA%; CodeLore.lnk, the Run value CodeLore and the CodeLore folders there; the shims codewiki.exe, codewiki-mcp.exe and codewiki-app.exe in the folder, and codewiki --version says 'codewiki $newVersion'" `
            -Status $(if ($problems) { "fail" } else { "pass" }) -Shots @($a, $b) -Output ($installOut + "`n--- names`n" + $names).Trim() `
            -Observed "$by (exit $($install.ExitCode)), the app started on cl-core and the start with Windows turned on; Start menu: $((& $read 'startmenu') -join ', '); Run values: $((& $read 'run') -join ', '); notification identities: $((& $read 'identities') -join ', '); Apps entries: $(if ($apps) { $apps -join ', ' } else { 'none' }); folders in %LOCALAPPDATA%\Programs: $((& $read 'programs') -join ', '); the folder holds $($state.names -join ', '); codewiki --version '$($state.shimversion)'; $(if ($problems) { $problems -join '; ' } else { 'nothing is named CodeWiki' }); read the screenshots: 1 the palette typed 'start with windows' with the command listed; 2 Settings > Appearance at its Startup card with 'Start with Windows' on"
    } finally {
        Reset-SetupGuest -Final
        Use-NewNames -Fresh
    }
}

# RB4: a repository whose wiki CodeWiki 0.10.x made keeps its notes in obsidian\.codewiki\. CodeLore reads
# that folder where it is (the app opens the repository and registers it, `codelore update` syncs it, and
# neither makes a .codelore folder), and `codelore migrate-vault <repo>` renames it to .codelore, after
# which a sync works again. The wiki is made by the older version's own command line, in a small
# repository, and the older version is then uninstalled, so that the candidate is the only CodeLore or
# CodeWiki on the guest when it reads the wiki.
Test-Case "RB4" "A wiki made by CodeWiki is read in place and migrated" "the app opens the repository with its .codewiki wiki and registers it; codelore update syncs it in place and makes no .codelore; codelore migrate-vault renames it to .codelore with every note unchanged; a second update works and makes no .codewiki" {
    if (-not $OldZip) {
        Add-Result -Id "RB4" -Title "A wiki made by CodeWiki is read in place and migrated" -Expect "needs -OldZip" -Status note -Observed "skipped: no -OldZip (CodeWiki 0.10.x), which makes the old wiki"
        return
    }
    Reset-SetupGuest -IfDirty
    try {
        $installed = Install-OldCodeWiki
        if ($installed.ExitCode -ne 0) { throw "the older version's install.cmd exited with $($installed.ExitCode): $($installed.Output)" }
        $repo = "$guestHome\repos\rb-wiki"
        $made = Invoke-GuestScript -TimeoutSec 600 -Script (@'
$repo = '{{REPO}}'
Remove-Item -Recurse -Force $repo -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force "$repo\src" | Out-Null
Set-Content -Path "$repo\src\lib.rs" -Value "pub fn add(a: i32, b: i32) -> i32 { a + b }`npub fn double(a: i32) -> i32 { add(a, a) }`n"
Set-Content -Path "$repo\src\main.rs" -Value "fn main() { println!(`"{}`", double(2)); }`nfn double(a: i32) -> i32 { a * 2 }`n"
Set-Content -Path "$repo\README.md" -Value "# rb-wiki`n`nA small repository for the old wiki.`n"
Set-Location $repo
& '{{OLD}}\codewiki.exe' init 2>&1
"init exit: $LASTEXITCODE"
& '{{OLD}}\codewiki.exe' update 2>&1
"update exit: $LASTEXITCODE"
"old meta: $(Test-Path (Join-Path $repo 'obsidian\.codewiki\notes.jsonl'))"
"new meta: $(Test-Path (Join-Path $repo 'obsidian\.codelore'))"
$mdFiles = @(Get-ChildItem (Join-Path $repo 'obsidian') -Recurse -File -Filter *.md)
"md files in obsidian: $($mdFiles.Count) ($(($mdFiles | ForEach-Object { $_.Name }) -join ', '))"
$global:LASTEXITCODE = 0
'@).Replace('{{REPO}}', $repo).Replace('{{OLD}}', $guestTarget)
        # The count of every .md file in the folder, the measure the checks below use in every step. (The
        # first run read "notes: (\d+)" here, which is the older version's own summary line "notes: 1 total"
        # (the notes the sync counts), not the files in the folder: 1 against the folder's 2.)
        $notesMade = if ($made.Output -match "md files in obsidian: (\d+)") { [int]$Matches[1] } else { 0 }
        $oldMade = $made.Output -match "init exit: 0" -and $made.Output -match "(?m)^update exit: 0" -and $made.Output -match "old meta: True" -and $made.Output -match "new meta: False" -and $notesMade -gt 0
        if (-not $oldMade) { throw "the older version did not make an old wiki: $($made.Output)" }
        # The older version goes; the candidate takes its place.
        Reset-SetupGuest
        Use-NewNames -Fresh
        $install = Install-GuestWithCmd
        $problems = @()
        if ($install.ExitCode -ne 0) { $problems += "install.cmd exited with $($install.ExitCode)" }
        # 1. The app opens the repository.
        Start-GuestApp -Arguments $repo
        Wait-AppPage -TimeoutSec 25
        Hold-For 1.5 -Reason "the page's entrance animation"
        $a = Shot "rb4-old-wiki-opened"
        $probe = Get-Probe "rb4-opened" -Quick
        $registered = @(Get-Registered $probe | Where-Object { $_.name -eq "rb-wiki" })
        if ($registered.Count -ne 1) { $problems += "rb-wiki is not registered after the app opened it" }
        Stop-GuestApp
        # 2. A sync in place, 3. the migration, 4. a sync of the migrated wiki.
        $run = Invoke-GuestScript -TimeoutSec 600 -Script (@'
$repo = '{{REPO}}'
$exe = '{{EXE}}'
Set-Location $repo
function Get-Notes { @(Get-ChildItem (Join-Path $repo 'obsidian') -Recurse -File -Filter *.md | Get-FileHash | ForEach-Object { "$($_.Path.Substring($repo.Length)) $($_.Hash)" }) }
function Get-Meta { "codewiki=$(Test-Path (Join-Path $repo 'obsidian\.codewiki\notes.jsonl')) codelore=$(Test-Path (Join-Path $repo 'obsidian\.codelore'))" }
$before = Get-Notes
"before: $(Get-Meta); notes $($before.Count)"
& $exe update 2>&1
"update in place exit: $LASTEXITCODE"
$synced = Get-Notes
"after update in place: $(Get-Meta); notes $($synced.Count); changed $(@(Compare-Object $before $synced).Count)"
& $exe migrate-vault $repo 2>&1
"migrate exit: $LASTEXITCODE"
$migrated = Get-Notes
"after migrate: $(Get-Meta); notes $($migrated.Count); changed $(@(Compare-Object $synced $migrated).Count); notes.jsonl $(Test-Path (Join-Path $repo 'obsidian\.codelore\notes.jsonl'))"
& $exe update 2>&1
"update after migrate exit: $LASTEXITCODE"
$last = Get-Notes
"after update: $(Get-Meta); notes $($last.Count); changed $(@(Compare-Object $migrated $last).Count)"
& $exe migrate-vault $repo 2>&1
"migrate again exit: $LASTEXITCODE"
$global:LASTEXITCODE = 0
'@).Replace('{{REPO}}', $repo).Replace('{{EXE}}', "$guestTarget\codelore.exe")
        $out = $run.Output
        if ($out -notmatch "update in place exit: 0") { $problems += "codelore update on the old wiki did not exit 0" }
        if ($out -notmatch "after update in place: codewiki=True codelore=False") { $problems += "the update in place changed the metadata folder" }
        if ($out -notmatch "migrate exit: 0") { $problems += "codelore migrate-vault did not exit 0" }
        # The files in the folder at each step, all counted the same way (the guest script's Get-Notes).
        $notesAt = {
            param($Step)
            $line = [regex]::Match($out, "(?m)^" + [regex]::Escape($Step) + ": [^\r\n]*?\bnotes (\d+)")
            if ($line.Success) { [int]$line.Groups[1].Value } else { -1 }
        }
        $nBefore = & $notesAt "before"
        $nSynced = & $notesAt "after update in place"
        $nMigrated = & $notesAt "after migrate"
        $nLast = & $notesAt "after update"
        if ($nBefore -ne $notesMade) { $problems += "codelore found $nBefore notes in the folder, the older version left $notesMade" }
        if ($nSynced -lt $notesMade) { $problems += "the update in place left $nSynced notes of the $notesMade the older version made" }
        if ($out -notmatch "after migrate: codewiki=False codelore=True; notes $nSynced; changed 0; notes.jsonl True" -or $nSynced -lt 0) { $problems += "migrate-vault did not leave .codelore with every note unchanged (notes before it $nSynced, after it $nMigrated)" }
        if ($out -notmatch "update after migrate exit: 0") { $problems += "codelore update after the migration did not exit 0" }
        if ($out -notmatch "after update: codewiki=False codelore=True") { $problems += "the update after the migration brought back .codewiki or lost .codelore" }
        if ($nLast -ne $nMigrated) { $problems += "the update after the migration left $nLast notes, the migrated wiki had $nMigrated" }
        if ($out -notmatch "migrate again exit: 0") { $problems += "migrate-vault of an already migrated wiki did not exit 0" }
        # What migrate-vault printed (its two runs), for the paths in it: a verbatim prefix \\?\ is what the 0.11.0
        # hunt found in every message, a path that Explorer and cmd do not take.
        $migrateText = ""
        foreach ($pattern in '(?s)after update in place: [^\r\n]*\r?\n(.*?)migrate exit: \d+', '(?s)after update: [^\r\n]*\r?\n(.*?)migrate again exit: \d+') {
            $found = [regex]::Match($out, $pattern)
            if ($found.Success) { $migrateText += $found.Groups[1].Value + "`n" }
        }
        $verbatim = $migrateText.Contains('\\?\')
        if (-not $migrateText.Trim()) { $problems += "migrate-vault printed nothing that the case could read, so its paths were not checked" }
        if ($verbatim) { $problems += "migrate-vault printed a verbatim path prefix \\?\ in: $((($migrateText -split "`n" | Where-Object { $_.Contains('\\?\') } | Select-Object -First 2) -join ' | ').Trim())" }
        Add-Result -Id "RB4" -Title "A wiki made by CodeWiki is read in place and migrated" -Expect "an old wiki of $notesMade note files (.md in the folder, counted the same way at every step) with only obsidian\.codewiki: opened by the app and registered; synced in place without a .codelore and without losing a note; migrate-vault renames the folder and leaves the same files with the same content (changed 0); the next sync works and keeps their number" `
            -Status $(if ($problems) { "fail" } else { "pass" }) -Shots @($a) -Output ("made by the older version:`n" + $made.Output + "`n--- CodeLore`n" + $out).Trim() `
            -Observed "the older version made $notesMade note files with init and update (exit 0, .codewiki only; its own summary line says 'notes: N total', a different count); note files by step: older $notesMade, codelore first read $nBefore, in place $nSynced, migrated $nMigrated, synced again $nLast; the app then opened the folder (registered: $($registered.Count)); $(($out -split "`n" | Where-Object { $_ -match '^(before|after|update|migrate)' }) -join ' | '); migrate-vault's output holds a \\?\ prefix: $verbatim; $(if ($problems) { $problems -join '; ' } else { 'read in place, migrated, synced again' }); read the screenshot: the CodeLore window on rb-wiki's home note, with its notes in the sidebar and no error banner"
    } finally {
        Reset-SetupGuest -Final
        Use-NewNames -Fresh
    }
}

# ---------------------------------------------------------------- U2, self-update
# Ends the app and removes the installation U2 made, data included, and the
# Apps entry U2 made to stand for a setup-installed old copy.
function Remove-UpdateTestInstall {
    # The purge below deletes the logs: take their Error lines first. In
    # 0.8.1 Sentry held an event of U2's old bridge that the rig's list did
    # not, because the case had removed the log before its end.
    Sync-GuestErrorReporting -Case $script:Timing.Case
    Stop-GuestApp
    Invoke-GuestExe -Exe "C:\Windows\System32\cmd.exe" -TimeoutSec 120 -Arguments "/c", "$guestTarget\uninstall.cmd", "-PurgeData" | Out-Null
    Invoke-GuestScript -Script "Remove-Item -LiteralPath '$setupEntryKey' -Recurse -Force -ErrorAction SilentlyContinue" | Out-Null
    # The cases after this one install the package under test into its own folder.
    Use-NewNames -Fresh
}

if ($OldZip) {
    Test-Case "U2" "The app updates itself" "an older installed version is offered the newer one, installs it and comes back as it" {
        $oldVersion = Get-ZipVersion $OldZip
        $newVersion = Get-ZipVersion $Zip
        # The older version is CodeWiki: it installs to Programs\CodeWiki, runs as codewiki-app and keeps
        # its data in the CodeWiki folders. The update brings the CodeLore package, which keeps the folder
        # and moves the rest at its first start. `codewiki.exe --version` answers in both: the old
        # program, then the shim of the package (it says "codewiki <version>").
        Use-OldNames
        $guestOld = "$guestHome\Downloads\old"
        $cmd = "C:\Windows\System32\cmd.exe"
        $version = "(& '$guestTarget\codewiki.exe' --version 2>&1 | Out-String).Trim()"
        New-GuestDirectory $guestOld
        Copy-ToGuest -Path $OldZip -GuestDirectory $guestOld
        Invoke-GuestScript -Script "Expand-Archive -Path '$guestOld\$(Split-Path -Leaf $OldZip)' -DestinationPath '$guestOld\package' -Force" | Out-Null
        $install = Invoke-GuestExe -Exe $cmd -TimeoutSec 120 -Arguments "/c", "$guestOld\package\install.cmd"
        # The older build is other files than the one under test, and Defender
        # judges each file by itself.
        $oldStart = if ($Hardened) { Resolve-GuestRefusal -Name codewiki } else { $null }
        $was = (Invoke-GuestScript -Script $version).Output.Trim()
        # What 0.2.0 left in the data folder of a user of its AI writer and of its
        # built-in model: the sections `llm`, `anthropic` and `cliproxy` of
        # settings.json (a secret is {dpapi, hint}; these two are not keys), other
        # settings, a section no version knows, and the `cuda` folder of the
        # built-in model's worker. The 0.3.0 backend and updater must clean the
        # first and last and leave the rest (case U3).
        # (The old app reads and writes the CodeWiki folders; the new one moves them at its first start.)
        $legacy = @'
{
  "version": 1,
  "llm": { "provider": "anthropic", "model": "vm-test-model" },
  "anthropic": { "api_key": { "dpapi": "dm10ZXN0LW5vdC1hLWtleQ==", "hint": "-key" } },
  "cliproxy": { "url": "http://127.0.0.1:8317", "api_key": { "dpapi": "dm10ZXN0LW5vdC1hLWtleQ==", "hint": "-key" } },
  "embed": { "provider": "local" },
  "ollama": { "host": "http://127.0.0.1:11999" },
  "future": { "kept": true }
}
'@
        $encodedLegacy = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($legacy))
        Invoke-GuestScript -Script (@'
$data = Join-Path $env:LOCALAPPDATA 'CodeWiki'
New-Item -ItemType Directory -Force $data | Out-Null
[System.IO.File]::WriteAllText((Join-Path $data 'settings.json'), [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{{JSON}}')))
New-Item -ItemType Directory -Force '{{TARGET}}\cuda' | Out-Null
# The worker is what marks the folder as the app's own: recover_and_clean in
# cl-update leaves a cuda folder without it alone. It is the old name's worker, which the
# update must still recognise.
Set-Content '{{TARGET}}\cuda\codewiki-embed-cuda.exe' 'not a program'
Set-Content '{{TARGET}}\cuda\vmtest.dll' 'not a library'
'@).Replace('{{JSON}}', $encodedLegacy).Replace('{{TARGET}}', $guestTarget) | Out-Null
        $script:legacySeeded = $true
        # The Apps entry a setup-installed old copy would have; the update must
        # move its DisplayVersion to the new version, and never creates it.
        Invoke-GuestScript -Script (@'
New-Item -Path '{{KEY}}' -Force | Out-Null
New-ItemProperty -LiteralPath '{{KEY}}' -Name 'DisplayVersion' -Value '{{OLD}}' -PropertyType String -Force | Out-Null
'@).Replace('{{KEY}}', $setupEntryKey).Replace('{{OLD}}', $oldVersion) | Out-Null
        $serve = "$($script:Vm.GuestDir)\update"
        # The stand-in for GitHub (Start-UpdateStandIn): it serves the CodeWiki-named copy of the package
        # under test, which is the file the old updater asks for.
        if (-not $RealRelease) { Start-UpdateStandIn | Out-Null }
        # The check runs once a day (update_checked.txt), and the app of an
        # earlier case may have run it today: the old app then asks nobody
        # and offers nothing. A full pass uninstalls before this case, which
        # clears the file; a short case list does not (0.8.1).
        Invoke-GuestScript -Script 'Remove-Item "$env:APPDATA\CodeWiki\update_checked.txt" -ErrorAction SilentlyContinue' | Out-Null
        # The app checks when it starts; Home then offers the update. (The guide's picture of
        # the offer is GS17's: this is the previous release, named CodeWiki.)
        Start-GuestApp -Arguments $guestRepo
        # The old package writes no ready line: the screen standing still.
        Wait-AppPage -Legacy -TimeoutSec 25
        Hold-For 1.5 -Reason "the page's entrance animation"
        $a = Shot "update-offered"
        Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
        Send-Text "update codewiki"; Wait-ScreenSettled -TimeoutSec 3
        $b = Shot "update-in-palette"
        $mark = Get-AppLogMark
        Send-Keys "enter"
        # From here the app is CodeLore's: its first start moves the data folders, so its log is in the
        # CodeLore folder, and the mark above (lines of the old log) is valid there too.
        Use-NewNames
        # The new app writes its start into the log, then its first page.
        $budget = [System.Diagnostics.Stopwatch]::StartNew()
        [void](Wait-AppLog -Pattern "codelore-app $([regex]::Escape($newVersion)) started with" -Since $mark -TimeoutSec 75 -What "the updated app starts")
        [void](Wait-AppLog -Pattern "page drawn:" -Since $mark -TimeoutSec ([math]::Max(3, 75 - $budget.Elapsed.TotalSeconds / $Pace)) -What "the updated app draws its page")
        Hold-For 1.5 -Reason "the page's entrance animation"
        $c = Shot "update-done"
        $now = (Invoke-GuestScript -Script $version).Output.Trim()
        $probe = Get-Probe "updated" -Quick
        $window = @(Get-App $probe | Where-Object { $_.hasWindow })
        $left = (Invoke-GuestScript -Script "(Get-ChildItem '$guestTarget' -Recurse -Force | Where-Object { `$_.Name -match '\.old\d*$' -or `$_.Name -eq '.update' } | ForEach-Object { `$_.Name }) -join ', '").Output.Trim()
        $asked = ""
        if (-not $RealRelease) {
            $asked = (Invoke-GuestScript -Script "Get-Content '$serve\requests.log' -ErrorAction SilentlyContinue | Select-Object -Last 12").Output
            Stop-UpdateStandIn
        }
        $log = (Invoke-GuestScript -Script "Get-Content `"`$env:LOCALAPPDATA\CodeLore\logs\app.log`" -ErrorAction SilentlyContinue | Select-String 'update|ERROR|WARN' | Select-Object -Last 12 | ForEach-Object { `$_.Line }").Output
        # One app: the new one must take the place of the one it replaced,
        # not hand over to it while it ends.
        # Only an updater from 0.3.1 on writes the entry (cl-update apps_entry); an older
        # old app leaves it as seeded, which is recorded and not judged.
        $entryChecked = [version]($oldVersion -split '[-+]')[0] -ge [version]'0.3.1'
        $entryNow = (Invoke-GuestScript -Script "(Get-ItemProperty -LiteralPath '$setupEntryKey' -ErrorAction SilentlyContinue).DisplayVersion").Output.Trim()
        $ok = $install.ExitCode -eq 0 -and $was -match [regex]::Escape($oldVersion) -and $now -match [regex]::Escape($newVersion) -and $window.Count -eq 1 -and (Get-App $probe).Count -eq 1 -and -not $left -and (-not $entryChecked -or $entryNow -eq $newVersion)
        Add-Result -Id "U2" -Title "The app updates itself" -Expect "codewiki --version changes from $oldVersion to $newVersion (the install stays in Programs\CodeWiki, and the shim answers after the update); the app is running again, as codelore-app; no .old file or .update folder is left; the Apps entry's DisplayVersion changes to $newVersion (checked only when the old version is 0.3.1 or later)" `
            -Status $(if ($ok) { "pass" } else { "fail" }) -Shots @($a, $b, $c) -Output ("requests the stand-in saw:`n" + $asked + "`n--- app.log`n" + $log).Trim() `
            -Observed "installed $oldVersion (exit $($install.ExitCode))$(if ($oldStart -and $oldStart.Status -ne 'started') { ", which Windows refused to start until the rules $($oldStart.Rules -join '; ') were in audit" }), codewiki --version said '$was'; update source: $(if ($RealRelease) { 'GitHub' } else { 'the stand-in in the guest' }); palette: 'update codewiki', Enter; 75 s later codewiki --version said '$now', app processes: $((Get-App $probe).Count), app windows: $($window.Count), left over in the install folder: $(if ($left) { $left } else { 'nothing' }); the Apps entry made before the update held DisplayVersion '$oldVersion' and holds '$entryNow' now $(if ($entryChecked) { '(checked)' } else { '(not checked: the old app''s updater predates the version write)' })"
        $script:updatedInstall = $ok
        # U3 looks at what the update left, then clears up.
        if ($Only -and $Only -notcontains "U3") { Remove-UpdateTestInstall }
    }

    # What 0.3.0 did to the data folder and the install folder that 0.2.0 left
    # (commits 9b57fc9 and b2744d9: retired writer settings and the built-in
    # model). Two parts. The update has just started the new backend on the
    # seeded settings.json: the writer's sections must be gone, the rest kept.
    # Then the app is quit, a built-in embedder choice as 0.2.0 saved it and
    # downloaded model files are put in place, and the next start must move the
    # choice to `local` and delete the models.
    Test-Case "U3" "The update cleans up what the old version left" "the retired writer settings, the cuda folder and the built-in model are gone; other settings stay; the app runs" {
        if (-not $script:legacySeeded) { throw "U2 did not seed the old settings; run U2 and U3 together" }
        try {
            $read = (Invoke-GuestScript -Script (@'
$data = Join-Path $env:LOCALAPPDATA 'CodeLore'
'cuda folder: ' + (Test-Path '{{TARGET}}\cuda')
'settings.json: ' + (Test-Path (Join-Path $data 'settings.json'))
'--- file'
Get-Content (Join-Path $data 'settings.json') -Raw -ErrorAction SilentlyContinue
'--- backend.log'
Get-Content (Join-Path $env:LOCALAPPDATA 'CodeLore\logs\backend.log') -ErrorAction SilentlyContinue | Select-String 'retired|settings|built-in|embedder' | Select-Object -Last 6 | ForEach-Object { $_.Line }
'@).Replace('{{TARGET}}', $guestTarget)).Output
            $file = if ($read -match "(?s)--- file\r?\n(.*?)\r?\n--- backend\.log") { $Matches[1] } else { "" }
            $doc = try { $file | ConvertFrom-Json } catch { $null }
            $names = if ($doc) { @($doc.PSObject.Properties.Name) } else { @() }
            $retiredLeft = @("llm", "anthropic", "cliproxy" | Where-Object { $names -contains $_ })
            $keyLeft = $file -match "dm10ZXN0|vm-test-model|8317"
            $kept = $doc -and $doc.ollama.host -eq "http://127.0.0.1:11999" -and $doc.embed.provider -eq "local" -and $doc.future.kept -eq $true
            $cudaGone = $read -match "cuda folder: False"
            $probe = Get-Probe "after-update" -Quick
            $running = (Get-App $probe).Count -eq 1 -and [bool]($probe.backend -and $probe.backend.health -eq 200)
            $first = $doc -and -not $retiredLeft -and -not $keyLeft -and $kept -and $cudaGone -and $running

            # Part two: the built-in model's choice and files.
            [void](Show-GuestWindow -ProcessName "codelore-app")
            $quit = Exit-GuestApp
            $builtin = '{ "version": 1, "embed": { "provider": "builtin", "model": "gte-modernbert-base", "device": "cuda" }, "ollama": { "host": "http://127.0.0.1:11999" } }'
            $encodedBuiltin = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($builtin))
            Invoke-GuestScript -Script (@'
$data = Join-Path $env:LOCALAPPDATA 'CodeLore'
[System.IO.File]::WriteAllText((Join-Path $data 'settings.json'), [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{{JSON}}')))
New-Item -ItemType Directory -Force (Join-Path $data 'models\vmtest-model'), (Join-Path $data 'models\.partial') | Out-Null
Set-Content (Join-Path $data 'models\vmtest-model\manifest.json') '{}'
Set-Content (Join-Path $data 'models\vmtest-model\weights.bin') 'not a model'
Set-Content (Join-Path $data 'models\.partial\download.bin') 'not a model'
Set-Content (Join-Path $data 'models\keep.txt') 'a file the built-in store did not write'
'@).Replace('{{JSON}}', $encodedBuiltin) | Out-Null
            Start-GuestApp -Arguments $guestRepo
            Wait-AppPage -TimeoutSec 25
            Hold-For 1.5 -Reason "the page's entrance animation"
            $shot = Shot "after-builtin-migration"
            $after = (Invoke-GuestScript -Script @'
$data = Join-Path $env:LOCALAPPDATA 'CodeLore'
'--- file'
Get-Content (Join-Path $data 'settings.json') -Raw -ErrorAction SilentlyContinue
'--- models'
(Get-ChildItem (Join-Path $data 'models') -Force -ErrorAction SilentlyContinue | ForEach-Object { $_.Name }) -join ', '
'--- backend.log'
Get-Content (Join-Path $data 'logs\backend.log') -ErrorAction SilentlyContinue | Select-String 'built-in|embedder' | Select-Object -Last 4 | ForEach-Object { $_.Line }
'@).Output
            $file2 = if ($after -match "(?s)--- file\r?\n(.*?)\r?\n--- models") { $Matches[1] } else { "" }
            $doc2 = try { $file2 | ConvertFrom-Json } catch { $null }
            $models = if ($after -match "(?m)^--- models\r?\n(.*)$") { $Matches[1].Trim() } else { "?" }
            $moved = $doc2 -and $doc2.embed.provider -eq "local" -and $null -eq $doc2.embed.model -and $null -eq $doc2.embed.device -and $doc2.ollama.host -eq "http://127.0.0.1:11999"
            $deleted = $models -notmatch "vmtest-model|\.partial" -and $models -match "keep\.txt"
            $ok2 = $quit -and $moved -and $deleted
            Add-Result -Id "U3" -Title "The update cleans up what the old version left" -Expect "writer sections, cuda folder, built-in choice and models are gone; other settings stay; the app runs" `
                -Status $(if ($first -and $ok2) { "pass" } else { "fail" }) -Shots @($shot) -Output ($read + "`n=== after the built-in choice`n" + $after) `
                -Observed "after the update from 0.2.0: sections left of llm/anthropic/cliproxy: $(if ($retiredLeft) { $retiredLeft -join ', ' } else { 'none' }); seeded values left in the file: $([bool]$keyLeft); ollama.host, embed.provider and the unknown section kept: $([bool]$kept); cuda folder removed: $([bool]$cudaGone); app running with a healthy backend: $running. Then Quit (ended by itself: $quit), a saved built-in choice (provider builtin, model, device cuda) and model files written, and a plain start: embed.provider is '$($doc2.embed.provider)', model '$($doc2.embed.model)', device '$($doc2.embed.device)', ollama.host kept: $([bool]($doc2.ollama.host)); files left in models: '$models' (keep.txt is not the built-in store's and stays)"
        } finally {
            Remove-UpdateTestInstall
        }
    }
}

# ---------------------------------------------------------------- U4, CodeLore updates itself
# The previous release under the new names (-PreviousZip), installed by install.cmd as README says, is
# offered the package under test by the stand-in for GitHub (or with -RealRelease by GitHub), installs it
# and comes back. The release the stand-in describes holds the CodeLore-named package and the CodeWiki-
# named copy, as a published one does: CodeLore's updater must take the first. U2 is the same for
# CodeWiki 0.10.x. The case starts from no installation and puts the guest back to none.
Test-Case "U4" "CodeLore updates itself" "the previous CodeLore is offered the newer one, installs it and comes back as it, in Programs\CodeLore, with settings and repositories kept" {
    if (-not $PreviousZip) {
        Add-Result -Id "U4" -Title "CodeLore updates itself" -Expect "needs -PreviousZip" -Status note -Observed "skipped: no -PreviousZip (the previous release's CodeLore-<version>-windows-x64.zip), which this case updates"
        return
    }
    Reset-SetupGuest -IfDirty
    # The reset deleted the logs: the marks into them are of files that are gone.
    $script:ErrorMarks = @{}
    $oldVersion = Get-ZipVersion $PreviousZip
    $newVersion = Get-ZipVersion $Zip
    try {
        Use-NewNames -Fresh
        $guestPrevious = "$guestHome\Downloads\previous"
        New-GuestDirectory $guestPrevious
        Copy-ToGuest -Path $PreviousZip -GuestDirectory $guestPrevious
        Invoke-GuestScript -Script "Expand-Archive -Path '$guestPrevious\$(Split-Path -Leaf $PreviousZip)' -DestinationPath '$guestPrevious\package' -Force" | Out-Null
        $install = Invoke-GuestExe -Exe "C:\Windows\System32\cmd.exe" -TimeoutSec 120 -Arguments "/c", "$guestPrevious\package\install.cmd"
        if ($install.ExitCode -ne 0) { throw "the previous version's install.cmd exited with $($install.ExitCode): $($install.Stdout) $($install.Stderr)" }
        # The previous build is other files than the one under test, and Defender judges each file by itself.
        $oldStart = if ($Hardened) { Resolve-GuestRefusal -Name codelore } else { $null }
        $version = "(& '$guestTarget\codelore.exe' --version 2>&1 | Out-String).Trim()"
        $was = (Invoke-GuestScript -Script $version).Output.Trim()
        # What a user has and the update must keep: a zoom, the switch for error reports, a setting of
        # the backend and a section no version knows, a file of their own in each data folder; and the
        # Apps entry a setup-installed copy would have, whose DisplayVersion the updater moves.
        Invoke-GuestScript -Script (@'
$data = Join-Path $env:LOCALAPPDATA 'CodeLore'
$prefs = Join-Path $env:APPDATA 'CodeLore'
New-Item -ItemType Directory -Force $data, $prefs | Out-Null
[System.IO.File]::WriteAllText((Join-Path $data 'settings.json'), '{ "version": 1, "ollama": { "host": "http://127.0.0.1:11999" }, "future": { "kept": true } }')
Set-Content -Path (Join-Path $data 'marker.txt') -Value 'data'
Set-Content -Path (Join-Path $prefs 'marker.txt') -Value 'settings'
Set-Content -Path (Join-Path $prefs 'zoom.txt') -Value '110' -NoNewline
Set-Content -Path (Join-Path $prefs 'error_reports.txt') -Value 'on' -NoNewline
New-Item -Path '{{KEY}}' -Force | Out-Null
New-ItemProperty -LiteralPath '{{KEY}}' -Name 'DisplayName' -Value 'CodeLore' -PropertyType String -Force | Out-Null
New-ItemProperty -LiteralPath '{{KEY}}' -Name 'DisplayVersion' -Value '{{OLD}}' -PropertyType String -Force | Out-Null
New-ItemProperty -LiteralPath '{{KEY}}' -Name 'InstallLocation' -Value '{{TARGET}}\' -PropertyType String -Force | Out-Null
'@).Replace('{{KEY}}', $setupEntryKey).Replace('{{OLD}}', $oldVersion).Replace('{{TARGET}}', $guestTarget) | Out-Null
        # Before the first start, so that the previous version never asks GitHub from this test.
        $serve = if (-not $RealRelease) { Start-UpdateStandIn -NewName }
        $repo = Register-GuestProject "u4-repo"
        # The check runs once a day, and the start that registered the repository has made it.
        Invoke-GuestScript -Script "Remove-Item `"`$env:APPDATA\CodeLore\update_checked.txt`"$(if ($serve) { ", '$serve\requests.log'" }) -ErrorAction SilentlyContinue" | Out-Null
        Start-GuestApp -Arguments $repo
        Wait-AppPage -TimeoutSec 25
        if ($serve) {
            [void](Wait-Until -What "the previous version asks the stand-in for the latest release" -TimeoutSec 30 -IntervalMs 1000 {
                    (Invoke-GuestScript -InProcess -Script "Get-Content '$serve\requests.log' -ErrorAction SilentlyContinue").Output -match "releases/latest"
                })
        } else {
            Hold-For 8 -Reason "the previous version asks GitHub for the latest release"
        }
        Wait-ScreenSettled -TimeoutSec 4 -MinSec 1.5
        $before = Get-Probe "u4-before" -Quick
        $listedBefore = @(Get-Registered $before | ForEach-Object { $_.name } | Sort-Object) -join ", "
        $a = Shot "u4-previous-offers"
        Send-Keys "ctrl+k"; Wait-ScreenSettled -TimeoutSec 2
        Send-Text "Update CodeLore to $newVersion and restart"; Wait-ScreenSettled -TimeoutSec 3
        $b = Shot "u4-update-in-palette"
        $mark = Get-AppLogMark
        Send-Keys "enter"
        $budget = [System.Diagnostics.Stopwatch]::StartNew()
        $started = Wait-AppLog -Pattern "codelore-app $([regex]::Escape($newVersion)) started with" -Since $mark -TimeoutSec 90 -What "the updated app starts"
        [void](Wait-AppLog -Pattern "page drawn:" -Since $mark -TimeoutSec ([math]::Max(3, 90 - $budget.Elapsed.TotalSeconds / $Pace)) -What "the updated app draws its page")
        Hold-For 1.5 -Reason "the page's entrance animation"
        $c = Shot "u4-updated"
        $now = (Invoke-GuestScript -Script $version).Output.Trim()
        $probe = Get-Probe "u4-after" -Quick
        $window = @(Get-App $probe | Where-Object { $_.hasWindow })
        $listedAfter = @(Get-Registered $probe | ForEach-Object { $_.name } | Sort-Object) -join ", "
        $state = (Invoke-GuestScript -Script (@'
$data = Join-Path $env:LOCALAPPDATA 'CodeLore'
$prefs = Join-Path $env:APPDATA 'CodeLore'
$settings = try { Get-Content (Join-Path $data 'settings.json') -Raw | ConvertFrom-Json } catch { $null }
"zoom=$(Get-Content (Join-Path $prefs 'zoom.txt') -ErrorAction SilentlyContinue)"
"reports=$(Get-Content (Join-Path $prefs 'error_reports.txt') -ErrorAction SilentlyContinue)"
"markers=$(Test-Path (Join-Path $data 'marker.txt')),$(Test-Path (Join-Path $prefs 'marker.txt'))"
"ollama=$($settings.ollama.host)"
"future=$($settings.future.kept)"
"entry=$((Get-ItemProperty -LiteralPath '{{KEY}}' -ErrorAction SilentlyContinue).DisplayVersion)"
"programs=$((Get-ChildItem (Join-Path $env:LOCALAPPDATA 'Programs') -Directory -ErrorAction SilentlyContinue | Where-Object { $_.Name -match '^Code(Lore|Wiki)' } | ForEach-Object { $_.Name }) -join ',')"
"running=$((Get-Process codelore-app -ErrorAction SilentlyContinue | ForEach-Object { $_.Path }) -join ',')"
"left=$((Get-ChildItem '{{TARGET}}' -Recurse -Force | Where-Object { $_.Name -match '\.old\d*$' -or $_.Name -eq '.update' } | ForEach-Object { $_.Name }) -join ',')"
"state read"
'@).Replace('{{KEY}}', $setupEntryKey).Replace('{{TARGET}}', $guestTarget)).Output
        if ($state -notmatch "state read") { throw "the guest did not tell what the update left: $state" }
        $value = { param($key) if ($state -match "(?m)^${key}=(.*)$") { $Matches[1].Trim() } else { "" } }
        $asked = if ($serve) { (Invoke-GuestScript -Script "Get-Content '$serve\requests.log' -ErrorAction SilentlyContinue | Select-Object -Last 12").Output } else { "" }
        $log = (Invoke-GuestScript -Script "Get-Content `"`$env:LOCALAPPDATA\CodeLore\logs\app.log`" -ErrorAction SilentlyContinue | Select-String 'update|ERROR|WARN' | Select-Object -Last 12 | ForEach-Object { `$_.Line }").Output
        $problems = @()
        if ($was -notmatch [regex]::Escape($oldVersion)) { $problems += "the installed previous version said '$was'" }
        if (-not $started) { $problems += "no start of codelore-app $newVersion in the app's log within 90 s" }
        if ($now -notmatch [regex]::Escape($newVersion)) { $problems += "codelore --version said '$now' after the update" }
        if ((Get-App $probe).Count -ne 1 -or $window.Count -ne 1) { $problems += "app processes: $((Get-App $probe).Count), with a window: $($window.Count)" }
        if ((& $value "running") -ne "$guestTarget\codelore-app.exe") { $problems += "the running app is '$(& $value 'running')'" }
        if ((& $value "programs") -ne "CodeLore") { $problems += "folders in Programs: '$(& $value 'programs')', not CodeLore alone" }
        if ((& $value "left")) { $problems += "left in the install folder: $(& $value 'left')" }
        if ((& $value "entry") -ne $newVersion) { $problems += "the Apps entry's DisplayVersion is '$(& $value 'entry')', not $newVersion" }
        if ((& $value "zoom") -ne "110") { $problems += "the zoom setting is '$(& $value 'zoom')', not 110" }
        if ((& $value "reports") -ne "on") { $problems += "the error-report switch is '$(& $value 'reports')', not on" }
        if ((& $value "markers") -ne "True,True") { $problems += "a file in the data or settings folder is gone ($(& $value 'markers'))" }
        if ((& $value "ollama") -ne "http://127.0.0.1:11999" -or (& $value "future") -ne "True") { $problems += "settings.json lost a value (ollama.host '$(& $value 'ollama')', future.kept '$(& $value 'future')')" }
        if ($listedBefore -notmatch "u4-repo" -or $listedAfter -ne $listedBefore) { $problems += "the repository list was '$listedBefore' and is '$listedAfter'" }
        if ($serve -and ($asked -notmatch "/download/CodeLore-$([regex]::Escape($newVersion))-windows-x64\.zip " -or $asked -match "/download/CodeWiki-")) { $problems += "the updater did not download the CodeLore-named package alone" }
        Add-Result -Id "U4" -Title "CodeLore updates itself" -Expect "codelore --version changes from $oldVersion to $newVersion; one app, with one window, from Programs\CodeLore, and no folder Programs\CodeWiki; no .old file or .update folder; the Apps entry's DisplayVersion is $newVersion; zoom, the report switch, settings.json's values, the data folders' files and the repository list are kept" `
            -Status $(if ($problems) { "fail" } else { "pass" }) -Shots @($a, $b, $c) -Output ("requests the stand-in saw:`n" + $asked + "`n--- after`n" + $state + "`n--- app.log`n" + $log).Trim() `
            -Observed "installed $oldVersion by install.cmd$(if ($oldStart -and $oldStart.Status -ne 'started') { ", which Windows refused to start until the rules $($oldStart.Rules -join '; ') were in audit" }), codelore --version '$was'; update source: $(if ($RealRelease) { 'GitHub' } else { 'the stand-in in the guest' }); palette 'Update CodeLore to $newVersion and restart', Enter; afterwards codelore --version '$now', app processes $((Get-App $probe).Count), windows $($window.Count), repositories '$listedAfter', Apps entry '$(& $value 'entry')', left over: $(if (& $value 'left') { & $value 'left' } else { 'nothing' }); $(if ($problems) { $problems -join '; ' } else { 'updated, everything kept' }); read the screenshots: 1 the previous version on u4-repo with the button 'Update to $newVersion' in its toolbar; 2 its palette with 'Update CodeLore to $newVersion and restart' listed first; 3 the new version's window on the same repository, drawn, at the same zoom"
    } finally {
        # Before the purge deletes the logs.
        Sync-GuestErrorReporting -Case "U4"
        if (-not $RealRelease) { Stop-UpdateStandIn }
        Reset-SetupGuest -Final
        $script:ErrorMarks = @{}
        Use-NewNames -Fresh
    }
}

# Defender writes down each thing it stops: a detection (1116, 1117), an
# attack surface reduction rule (1121), controlled folder access (1123, 1127),
# network protection (1126). Read at the end, for the whole run.
if ($Hardened) {
    Test-Case "S2" "What Windows protection stopped" "nothing of CodeLore" {
        $run = Invoke-GuestScript -Background -TimeoutSec 180 -Script @'
$ids = 1006, 1007, 1008, 1015, 1116, 1117, 1118, 1119, 1121, 1122, 1123, 1126, 1127
$events = @(Get-WinEvent -FilterHashtable @{ LogName = "Microsoft-Windows-Windows Defender/Operational"; Id = $ids } -ErrorAction SilentlyContinue)
"recorded: $($events.Count)"
# The same block is written down every time it happens: one line for each
# kind, with how often.
$kinds = [ordered]@{}
foreach ($event in $events | Sort-Object TimeCreated) {
    $what = ($event.Message -split "`r?`n" | ForEach-Object { $_.Trim() } | Where-Object { $_ -match "^(ID|Path|Name|Process Name|Threat|Destination):" }) -join " | "
    $kind = "event $($event.Id): $what"
    if ($kinds.Contains($kind)) { $kinds[$kind] += 1 } else { $kinds[$kind] = 1 }
}
foreach ($kind in $kinds.Keys) { "$($kinds[$kind])x $kind" }
'@
        if ($run.Output -notmatch "recorded: (\d+)") { throw "the guest did not answer: $($run.Stderr)" }
        $count = [int]$Matches[1]
        # 1122 is a rule in audit: it says what the rule would have stopped.
        $ours = @($run.Output -split "`n" | Where-Object { $_ -match "event \d+:" -and $_ -match "codelore|codewiki" })
        $audited = @($ours | Where-Object { $_ -match "event 1122:" })
        # A block of CodeLore that S3 did not already record is new.
        $new = @($ours | Where-Object { $line = $_; $line -notmatch "event 1122:" -and -not ($auditedRules | Where-Object { $line -match [regex]::Escape($_) }) })
        # The rig's own helper in the guest (guest\agent.ps1) runs under the same
        # protection and is excluded from nothing. A line that names it says what
        # Defender made of it.
        $helperLines = @($run.Output -split "`n" | Where-Object { $_ -match "event \d+:" -and $_ -match "agent\.ps1|vmtest-agent" })
        $judged = Resolve-HardenedResult -Status $(if ($new) { "fail" } elseif ($count) { "note" } else { "pass" }) `
            -Observed "Defender recorded $count events in this run. Kinds that name CodeLore: $($ours.Count), of which $($audited.Count) are rules in audit (what they would have stopped) and $($new.Count) are blocks that S3 did not record. See the output for each. Events that name the rig's helper in the guest (agent.ps1): $($helperLines.Count)$(if ($helperLines) { ', see the output' })"
        Add-Result -Id "S2" -Title "What Windows protection stopped" -Expect "nothing of CodeLore beyond what S3 recorded" `
            -Status $judged.Status -Output $run.Output -Observed $judged.Observed
    }
}

Test-Case "M1" "Windows event log" "no crash of a CodeLore program was logged" {
    $probe = Get-Probe "final"
    $events = @($probe.events)
    Add-Result -Id "M1" -Title "Windows event log" -Expect "no crash of a CodeLore program was logged" `
        -Status $(if ($events.Count) { "fail" } else { "pass" }) -Shots @(Shot "final") `
        -Observed "$($events.Count) Application-log entries name CodeLore" -Output (($events | ForEach-Object { "$($_.time) $($_.provider) $($_.id): $($_.message)" }) -join "`n`n")
}

# Every Error line the guest's logs gained during the pass, held against
# $ExpectedReports. With a DSN in the package each of them is also a report
# in Sentry; logs\error-reports.json names the environment, the release and
# the time to read there.
Test-Case "ER9" "Error lines of the whole pass" "no program logged an Error that no case expects" {
    Sync-GuestErrorReporting -Case "ER9"
    $version = Get-ZipVersion $Zip
    $expected = [System.Collections.Generic.List[object]]::new()
    $unexpected = [System.Collections.Generic.List[object]]::new()
    $otherVersion = [System.Collections.Generic.List[object]]::new()
    foreach ($line in $script:ErrorLines) {
        if ($line.version -and $line.version -ne $version) { $otherVersion.Add($line); continue }
        $entry = $ExpectedReports | Where-Object { $line.case -like $_.Case -and $line.program -like $_.Program -and $line.text -match $_.Message } | Select-Object -First 1
        if ($entry) {
            $expected.Add(($line | Select-Object *, @{ n = "reason"; e = { $entry.Reason } }))
        } else {
            $unexpected.Add($line)
        }
    }
    # 0.9.0: what the read-back in Sentry holds each event against. A log-record event carries the
    # fingerprint ["{{ default }}", <the message with its digits as N>], so each line gets that shape;
    # and a Windows path in the text must reach Sentry as <path> whole, a file name with spaces
    # included ("<path> Some Name.md" must not occur), so each line lists the paths it holds.
    $describe = {
        param($line)
        $line | Select-Object *, @{ n = "shape"; e = { ($_.text -replace '\d+', 'N') } },
        @{ n = "paths"; e = { @([regex]::Matches([string]$_.text, '[A-Za-z]:\\[^"''<>|]*?\.[A-Za-z0-9]{1,6}\b') | ForEach-Object { $_.Value }) } }
    }
    [ordered]@{
        environment  = $ReportsEnvironment
        release      = "codelore@$version"
        carriesDsn   = $carriesDsn
        started      = $reportsStarted.ToString("o")
        ended        = [DateTime]::UtcNow.ToString("o")
        missedReads  = $script:ErrorMisses
        unexpected   = @($unexpected | ForEach-Object { & $describe $_ })
        expected     = @($expected | ForEach-Object { & $describe $_ })
        otherVersion = @($otherVersion)
    } | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $logs "error-reports.json")
    $where = if ($carriesDsn) { "each is a report in Sentry: environment $ReportsEnvironment, release codelore@$version, see logs\error-reports.json" } else { "the package carries no DSN, so none was sent" }
    Add-Result -Id "ER9" -Title "Error lines of the whole pass" -Expect "no program logged an Error that no case expects" `
        -Status $(if ($unexpected.Count) { "fail" } else { "pass" }) `
        -Output (($unexpected | ForEach-Object { "$($_.case) $($_.program) $($_.time) $($_.text)" }) -join "`n") `
        -Observed "$($script:ErrorLines.Count) Error lines in the guest's logs: $($unexpected.Count) that no case expects, $($expected.Count) expected, $($otherVersion.Count) of another version of CodeLore (the older package of U2, U4 or an RB case); $where$(if ($script:ErrorMisses) { "; the guest did not answer $($script:ErrorMisses) of the reads after a case" })"
}

# The last case: what the guide cases took, and what they could not.
if ($GuideShots) {
    Test-Case "GS99" "Guide pictures: what was taken" "every picture of the guide's list is taken or says why not" {
        Add-Result -Id "GS99" -Title "Guide pictures: what was taken" -Expect "the list below" -Status note -Output ($guideLog -join "`n") `
            -Observed "$(if ($guideLog.Count) { $guideLog -join '; ' } else { 'no picture was taken: the cases that take them were not run' }); the pictures are under screenshots\guide\"
    }
}

# ---------------------------------------------------------------- wrap up
Stop-Recording
Get-VM -Name $VmName | Select-Object Name, Generation, ProcessorCount, @{ n = "MemoryMb"; e = { $_.MemoryStartup / 1MB } }, Version |
    ConvertTo-Json | Set-Content (Join-Path $logs "vm.json")
if (-not $KeepRunning) { Stop-Guest }
Write-TimingSummary -Report $Report -Previous $Previous

$counts = $results | Group-Object status | ForEach-Object { "$($_.Count) $($_.Name)" }
"done: $($counts -join ', '); evidence in $Report"
