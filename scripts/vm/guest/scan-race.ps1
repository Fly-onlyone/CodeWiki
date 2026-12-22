# Cases SC2 and SC3: a file deleted, or replaced by a folder of its name (-ReplaceWithFolder),
# while `codelore update` reads the repository. Runs in
# the test guest under Windows PowerShell 5.1, started by the case with -File.
#
# The scan lists the repository's files once and then reads them in sorted
# path order. The fixture makes the reading long and puts a folder that is read
# LAST in the listing, and the script deletes that folder while the update is
# still reading the earlier files:
#   src\aa_slow\   -Files source files of about -Kilobytes each (read first)
#   src\lib.rs     the crate root
#   src\zz_late\   -Late small files with one documented function each (read last)
# A repository's listing is sorted by path (list_files in crates\cl-parse\src\
# scan.rs), so "aa_slow" comes before "lib.rs" and "zz_late" after it. On the 0.9.1 package the
# update then fails with "I/O error at ...\src\zz_late\f00.rs: The system cannot find the path
# specified. (os error 3)" (the folder is gone; os error 2 when one file is), which Rust reads as
# ErrorKind::NotFound, the kind the fix leaves out.
#
# One file of aa_slow is one long function: the parser walks every statement of
# it, which costs time, while the few names it uses keep the symbols and the
# references few (a function with many different names would make the later
# resolving, not the reading, the slow part). Each file must stay under
# MAX_SOURCE_BYTES (1 500 000, the same file): a larger one is recorded and not
# parsed, and costs no time.
#
# Prints "key: value" lines for the case to read; see the end of the script.
param(
    [Parameter(Mandatory)][string]$Dir,
    [Parameter(Mandatory)][string]$Exe,
    [int]$Files = 400,
    [int]$Kilobytes = 200,
    [int]$Late = 50,
    # Seconds after the start of the update at which zz_late is deleted.
    [double]$DeleteAfterSec = 3,
    # Seconds the update may take at most; it is ended by force after that.
    [int]$TimeoutSec = 900,
    # Case SC3: do not delete src\zz_late; delete each of its files and put a folder of the same
    # name in its place. The read of a folder answers "Access is denied. (os error 5)" on Windows.
    [switch]$ReplaceWithFolder
)
$ErrorActionPreference = "Stop"
$plain = New-Object System.Text.UTF8Encoding $false
$sourceLimit = 1500000
if ($Kilobytes * 1024 + 4096 -ge $sourceLimit) { throw "a file of $Kilobytes KB is over the scanner's limit of $sourceLimit bytes" }

function Write-Text($path, $text) {
    New-Item -ItemType Directory -Force (Split-Path $path) | Out-Null
    [IO.File]::WriteAllText($path, $text, $plain)
}

# The crate: its manifest, its root, and the folder zz_late with a mod.rs that names its files.
function Write-Late($root) {
    for ($n = 0; $n -lt $Late; $n++) {
        Write-Text (Join-Path $root ('src\zz_late\f{0:d2}.rs' -f $n)) ("//! Late file {0}.`n`n/// Documented function {0}.`npub fn late_{0}() -> u32 {{ {0} }}`n" -f $n)
    }
    $declarations = (0..($Late - 1) | ForEach-Object { 'pub mod f{0:d2};' -f $_ }) -join "`n"
    Write-Text (Join-Path $root 'src\zz_late\mod.rs') ("//! The files that are read last.`n$declarations`n")
}
function Write-Crate($root, [string]$modules) {
    Write-Text (Join-Path $root 'Cargo.toml') "[package]`nname = `"scan-race`"`nversion = `"0.1.0`"`nedition = `"2021`"`n"
    Write-Text (Join-Path $root 'src\lib.rs') ("//! A fixture for a file deleted during a scan.`n$modules`n")
}

# Notes of a repository's vault that name a file of zz_late (a module note lists its source).
function Get-LateNotes($root) {
    $vault = Join-Path $root 'obsidian'
    if (-not (Test-Path -LiteralPath $vault)) { return 0 }
    $count = 0
    foreach ($file in Get-ChildItem -LiteralPath $vault -Recurse -File -Filter '*.md') {
        if ([IO.File]::ReadAllText($file.FullName).Contains('src/zz_late/')) { $count += 1 }
    }
    $count
}

# A command whose messages are not wanted. Windows PowerShell 5.1 turns what a program writes to
# standard error into an error under "Stop" when it is redirected, so the preference is lowered here.
function Invoke-Quiet($root, [string[]]$arguments) {
    $was = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    Push-Location $root
    try { & $Exe @arguments 2>&1 | Out-Null } finally { Pop-Location; $ErrorActionPreference = $was }
}

# Start `codelore update` in a repository, delete src\zz_late once the update has run for
# -DeleteAfterSec seconds (not when it has ended by then), and wait for it to end.
function Invoke-Update($root) {
    $info = New-Object System.Diagnostics.ProcessStartInfo
    $info.FileName = $Exe
    $info.Arguments = 'update'
    $info.WorkingDirectory = $root
    $info.UseShellExecute = $false
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $info.CreateNoWindow = $true
    # A command prints only warnings and errors unless told otherwise: the Info line that says a
    # listed file was removed is what shows that the scan met the deletion.
    $info.EnvironmentVariables['CODELORE_LOG'] = 'info'
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $process = [System.Diagnostics.Process]::Start($info)
    $out = $process.StandardOutput.ReadToEndAsync()
    $err = $process.StandardError.ReadToEndAsync()
    $endedBefore = $false
    $deletedAt = -1.0
    # The listing is done in the first second; the reading of aa_slow is far from done.
    while (-not $process.HasExited -and $clock.Elapsed.TotalSeconds -lt $DeleteAfterSec) { Start-Sleep -Milliseconds 50 }
    $endedBefore = $process.HasExited
    if (-not $endedBefore) {
        $late = Join-Path $root 'src\zz_late'
        if ($ReplaceWithFolder) {
            foreach ($file in @(Get-ChildItem -LiteralPath $late -File)) {
                Remove-Item -LiteralPath $file.FullName -Force
                New-Item -ItemType Directory -Path $file.FullName | Out-Null
            }
        } else {
            Remove-Item -LiteralPath $late -Recurse -Force
        }
        $deletedAt = [math]::Round($clock.Elapsed.TotalSeconds, 2)
    }
    $finished = $process.WaitForExit($TimeoutSec * 1000)
    if (-not $finished) { try { $process.Kill() } catch { } ; $process.WaitForExit() }
    $seconds = [math]::Round($clock.Elapsed.TotalSeconds, 1)
    $text = ($out.Result + "`n" + $err.Result)
    [pscustomobject]@{ Exit = $(if ($finished) { $process.ExitCode } else { 'timeout' }); Seconds = $seconds; DeletedAt = $deletedAt; EndedBefore = $endedBefore; Text = $text }
}

# 1. A control: a repository of the zz_late files alone, to see that the fixture makes notes that
#    name them. Without that, "no note names a zz_late file" would prove nothing.
$control = "$Dir-control"
Remove-Item -LiteralPath $control, $Dir -Recurse -Force -ErrorAction SilentlyContinue
Write-Crate $control "pub mod zz_late;"
Write-Late $control
Invoke-Quiet $control @('init')
Invoke-Quiet $control @('update')
"control notes: $(Get-LateNotes $control)"
Remove-Item -LiteralPath $control -Recurse -Force -ErrorAction SilentlyContinue

# 2. The repository. `codelore init` makes the wiki with a scan of its own, so it runs on the crate
#    alone, before the files exist: the update below is then the first scan that sees zz_late, and
#    "no note names a zz_late file" can come only from the scan leaving those files out, not from the
#    update retiring notes that init wrote. Then aa_slow (read first), lib.rs, zz_late (read last).
Write-Crate $Dir "pub mod aa_slow;`npub mod zz_late;"
Invoke-Quiet $Dir @('init')
$clock = [System.Diagnostics.Stopwatch]::StartNew()
$block = @(
    '    a = a.wrapping_mul(31).wrapping_add(7) ^ (a >> 3);',
    '    b = b.wrapping_add(a).rotate_left(5);',
    '    if a > b { a -= b } else { b -= a }',
    '    c = c.wrapping_mul(a | 1).wrapping_add(b);',
    '    if c % 3 == 0 { a = a.wrapping_add(c) } else { b = b.wrapping_sub(c >> 1) }',
    '    c ^= a.wrapping_mul(b | 1);',
    '    a = (a ^ b).wrapping_mul(0x9E37_79B9).rotate_right(7);',
    '    b = b.wrapping_mul(17).wrapping_add(c % 11);',
    ''
) -join "`n"
$repeats = [int][math]::Ceiling($Kilobytes * 1024 / $block.Length)
$body = $block * $repeats
for ($i = 0; $i -lt $Files; $i++) {
    $head = "//! Slow file {0}.`n`n/// Runs step {0}.`npub fn run(mut a: u64, mut b: u64, mut c: u64) -> u64 {{`n" -f $i
    Write-Text (Join-Path $Dir ('src\aa_slow\f{0:d4}.rs' -f $i)) ($head + $body + "    c`n}`n")
}
$declarations = (0..($Files - 1) | ForEach-Object { 'pub mod f{0:d4};' -f $_ }) -join "`n"
Write-Text (Join-Path $Dir 'src\aa_slow\mod.rs') ("//! The slow files, read first.`n$declarations`n")
Write-Late $Dir
$size = [math]::Round((Get-ChildItem -LiteralPath (Join-Path $Dir 'src\aa_slow') -File | Measure-Object Length -Sum).Sum / 1MB, 1)
"fixture: $Files files of $Kilobytes KB ($size MB) in aa_slow, $Late in zz_late, written in $([math]::Round($clock.Elapsed.TotalSeconds, 1)) s"

# 3. The update, and the deletion while it reads.
$run = Invoke-Update $Dir
"files deleted at: $($run.DeletedAt) s after the update started"
"ended before the delete: $($run.EndedBefore)"
"update exit: $($run.Exit)"
"update seconds: $($run.Seconds)"
"I/O error in the output: $([bool]($run.Text -match 'I/O error|os error [235]|cannot find the (file|path)|Access is denied'))"
"left out lines: $(@($run.Text -split "`r?`n" | Where-Object { $_ -match 'was removed while the repository was scanned' }).Count)"
"zz_late notes after: $(Get-LateNotes $Dir)"
"notes: $(@(Get-ChildItem -LiteralPath (Join-Path $Dir 'obsidian') -Recurse -File -Filter '*.md' -ErrorAction SilentlyContinue).Count)"
"output:"
@($run.Text -split "`r?`n" | Where-Object { $_.Trim() } | Select-Object -First 12) | ForEach-Object { "  $_" }
$global:LASTEXITCODE = 0
