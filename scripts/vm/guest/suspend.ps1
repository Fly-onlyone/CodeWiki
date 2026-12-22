# Cases BK1 and BK2: stops one process of the guest for a while and puts it back, the way a starved
# machine, a debugger or an antivirus scan does: the program is alive and its port stays open, but it
# answers nothing. Runs in the test guest under Windows PowerShell 5.1, started detached by the host
# (conhost --headless), because it outlasts the call that starts it.
#
# It calls NtSuspendProcess and NtResumeProcess of ntdll.dll through Add-Type, on a handle opened with
# PROCESS_SUSPEND_RESUME only. Only a process named codelore or codewiki is touched; anything else is
# refused, so that the helper in the guest can never be the one that stops.
#
# While it holds the process it samples, every half second, the backends of the guest (the processes
# `codelore.exe serve`, and `codewiki.exe serve` of an older install) into -Log, one line each:
#   2026-12-19T10:00:00.500Z sample serve=1234,5678
# and writes the steps as lines of their own: "suspended pid=1234 status=0", "resumed pid=1234 status=0"
# or "gone pid=1234" (the process ended while it was held: an app that replaced it), "released",
# and last "done". The host reads the file; nothing is printed.
#
#   -ProcessId   the process to hold (the backend's, from backend.json)
#   -Seconds     how long to hold it, at least
#   -UntilFile   with it, hold longer, until this file exists, but never past -MaxSeconds in all (BK1: the
#                host writes the file once the app has shown that the backend is busy)
#   -TailSeconds keep sampling this long after the process was put back or has gone, to see what the app
#                does next (BK2: the replacement backend starting)
param(
    [Parameter(Mandatory)][int]$ProcessId,
    [double]$Seconds = 10,
    [string]$UntilFile = "",
    [double]$MaxSeconds = 0,
    [double]$TailSeconds = 0,
    [Parameter(Mandatory)][string]$Log
)
$ErrorActionPreference = "Stop"
if ($MaxSeconds -lt $Seconds) { $MaxSeconds = $Seconds }
if (-not ('VmTest.Suspend' -as [type])) {
    Add-Type -Namespace VmTest -Name Suspend -MemberDefinition @'
[DllImport("ntdll.dll")] public static extern int NtSuspendProcess(IntPtr process);
[DllImport("ntdll.dll")] public static extern int NtResumeProcess(IntPtr process);
[DllImport("kernel32.dll", SetLastError = true)] public static extern IntPtr OpenProcess(uint access, bool inherit, int pid);
[DllImport("kernel32.dll")] public static extern bool CloseHandle(IntPtr handle);
'@
}

# The host reads the log while it grows. A read at the moment of a write makes the write fail ("used by
# another process"): it is tried again, and a line that cannot be written is dropped. It never ends the
# hold: an error here once did, through the finally below, and BK5 and SG2 then tested a backend that was
# not held (0.11.1).
function Write-Line {
    param([string]$Text)
    $bytes = [System.Text.Encoding]::ASCII.GetBytes(("{0} {1}`r`n" -f (Get-Date).ToUniversalTime().ToString("o"), $Text))
    foreach ($try in 1..100) {
        try {
            $file = [System.IO.File]::Open($Log, 'Append', 'Write', 'ReadWrite, Delete')
            try { $file.Write($bytes, 0, $bytes.Length) } finally { $file.Dispose() }
            return
        } catch { Start-Sleep -Milliseconds 20 }
    }
}

# The pids of the backends now running, as "1234,5678".
function Get-ServePids {
    $serve = @(Get-CimInstance Win32_Process -Filter "Name = 'codelore.exe' OR Name = 'codewiki.exe'" -ErrorAction SilentlyContinue |
            Where-Object { $_.CommandLine -match '\sserve(\s|$)' } | ForEach-Object { $_.ProcessId } | Sort-Object)
    $serve -join ","
}

$process = Get-Process -Id $ProcessId -ErrorAction SilentlyContinue
if (-not $process) { Write-Line "gone pid=$ProcessId (not running when asked)"; Write-Line "done"; return }
if ($process.ProcessName -notin "codelore", "codewiki") {
    Write-Line "refused pid=$ProcessId name=$($process.ProcessName)"; Write-Line "done"; return
}
$handle = [VmTest.Suspend]::OpenProcess(0x0800, $false, $ProcessId)
if ($handle -eq [IntPtr]::Zero) { Write-Line "refused pid=$ProcessId open failed"; Write-Line "done"; return }
$held = $false
try {
    $status = [VmTest.Suspend]::NtSuspendProcess($handle)
    Write-Line "suspended pid=$ProcessId status=$status"
    $held = $status -eq 0
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $gone = $false
    while ($true) {
        Write-Line "sample serve=$(Get-ServePids)"
        if (-not (Get-Process -Id $ProcessId -ErrorAction SilentlyContinue)) { $gone = $true; break }
        # (Not "$seconds": PowerShell names are not case-sensitive, and that is the parameter.)
        $elapsed = $clock.Elapsed.TotalSeconds
        if ($elapsed -ge $MaxSeconds) { break }
        if ($elapsed -ge $Seconds -and (-not $UntilFile -or (Test-Path -LiteralPath $UntilFile))) { break }
        Start-Sleep -Milliseconds 500
    }
    if ($gone) {
        Write-Line "gone pid=$ProcessId"
    } else {
        $status = [VmTest.Suspend]::NtResumeProcess($handle)
        Write-Line "resumed pid=$ProcessId status=$status after $([math]::Round($clock.Elapsed.TotalSeconds, 1)) s"
    }
    $held = $false
} finally {
    # Never leave the process stopped, whatever went wrong.
    if ($held) { [void][VmTest.Suspend]::NtResumeProcess($handle) }
    [void][VmTest.Suspend]::CloseHandle($handle)
}
Write-Line "released"
$tail = [System.Diagnostics.Stopwatch]::StartNew()
while ($tail.Elapsed.TotalSeconds -lt $TailSeconds) {
    Write-Line "sample serve=$(Get-ServePids)"
    Start-Sleep -Milliseconds 500
}
Write-Line "done"
