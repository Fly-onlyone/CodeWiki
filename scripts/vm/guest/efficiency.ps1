# Cases EF1 to EF3: what Windows says of the CodeLore programs' efficiency mode. Runs in the
# test guest under Windows PowerShell 5.1: the host sends it as text through the helper's
# in-process lane (Get-GuestEfficiency in test-release.ps1), and it also runs with -File.
#
# For each running process of the named programs it reads, with a handle opened for
# PROCESS_QUERY_LIMITED_INFORMATION only:
#   priority  the priority class (GetPriorityClass): "Idle" or "Normal" here
#   eco       whether EcoQoS is on: GetProcessInformation with ProcessPowerThrottling, and the
#             flag PROCESS_POWER_THROTTLING_EXECUTION_SPEED in both ControlMask and StateMask,
#             as Task Manager's "Efficiency mode" (the green leaf) and the app's win32.rs set it
# and prints ONE line, "efficiency=<json>":
#   {"at":..., "until":..., "of":..., "reached":true, "seconds":1.2,
#    "programs":[{"name":"codelore-app","pid":4321,"priority":"Idle","eco":true,"control":1,"state":1,"error":""}]}
# A program with no process has no entry. With -Until the script looks again every 100 ms until
# the first process named -Of is in the wanted state ("idle": Idle priority and EcoQoS; "normal":
# Normal priority and no EcoQoS) or -TimeoutSec has passed; "seconds" is how long that took.
param(
    # Process names without .exe, separated by commas ("-File" cannot pass an array).
    [string]$Names = "codelore-app,codelore",
    [ValidateSet("", "idle", "normal")][string]$Until = "",
    [string]$Of = "",
    [double]$TimeoutSec = 0
)
$ErrorActionPreference = "Stop"
if (-not ('VmTest.Efficiency' -as [type])) {
    Add-Type -Namespace VmTest -Name Efficiency -MemberDefinition @'
[StructLayout(LayoutKind.Sequential)] public struct ThrottlingState { public uint Version; public uint ControlMask; public uint StateMask; }
[DllImport("kernel32.dll", SetLastError = true)] static extern IntPtr OpenProcess(uint access, bool inherit, int pid);
[DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
[DllImport("kernel32.dll")] static extern uint GetPriorityClass(IntPtr process);
[DllImport("kernel32.dll", SetLastError = true)] static extern bool GetProcessInformation(IntPtr process, int information, ref ThrottlingState state, int size);
// "priority|control|state|error": the numbers as Windows gives them, error "" when none.
public static string Read(int pid) {
    IntPtr handle = OpenProcess(0x1000, false, pid);
    if (handle == IntPtr.Zero) { return "0|0|0|open " + Marshal.GetLastWin32Error(); }
    try {
        uint priority = GetPriorityClass(handle);
        ThrottlingState state = new ThrottlingState();
        state.Version = 1;
        bool ok = GetProcessInformation(handle, 4, ref state, 12);
        int error = Marshal.GetLastWin32Error();
        return priority + "|" + state.ControlMask + "|" + state.StateMask + "|" + (ok ? "" : "info " + error);
    } finally { CloseHandle(handle); }
}
'@
}

$classes = @{ 0x40 = "Idle"; 0x4000 = "BelowNormal"; 0x20 = "Normal"; 0x8000 = "AboveNormal"; 0x80 = "High"; 0x100 = "RealTime" }

function Get-Programs {
    $found = @()
    foreach ($name in ($Names -split ",")) {
        $name = $name.Trim()
        if (-not $name) { continue }
        foreach ($process in @(Get-Process -Name $name -ErrorAction SilentlyContinue)) {
            $parts = ([VmTest.Efficiency]::Read($process.Id)) -split "\|"
            $control = [uint32]$parts[1]
            $state = [uint32]$parts[2]
            $priority = $classes[[int]$parts[0]]
            if (-not $priority) { $priority = "unknown ($($parts[0]))" }
            $found += [ordered]@{
                name = $name; pid = $process.Id; priority = $priority
                eco = [bool]((($control -band $state) -band 1) -eq 1)
                control = [int]$control; state = [int]$state; error = $parts[3]
            }
        }
    }
    , $found
}

function Test-State($programs) {
    if (-not $Until) { return $true }
    $mine = @($programs | Where-Object { $_.name -eq $Of })
    if ($mine.Count -eq 0) { return $false }
    foreach ($program in $mine) {
        if ($Until -eq "idle" -and -not ($program.priority -eq "Idle" -and $program.eco)) { return $false }
        if ($Until -eq "normal" -and -not ($program.priority -eq "Normal" -and -not $program.eco)) { return $false }
    }
    $true
}

if ($Until -and -not $Of) { $Of = ($Names -split ",")[0].Trim() }
$clock = [System.Diagnostics.Stopwatch]::StartNew()
do {
    $programs = Get-Programs
    $reached = Test-State $programs
    if ($reached -or $clock.Elapsed.TotalSeconds -ge $TimeoutSec) { break }
    Start-Sleep -Milliseconds 100
} while ($true)
$result = [ordered]@{
    at = (Get-Date).ToUniversalTime().ToString("o")
    until = $Until
    of = $Of
    reached = [bool]$reached
    seconds = [math]::Round($clock.Elapsed.TotalSeconds, 2)
    programs = [object[]]$programs
}
"efficiency=" + (ConvertTo-Json -InputObject $result -Depth 5 -Compress)
$global:LASTEXITCODE = 0
