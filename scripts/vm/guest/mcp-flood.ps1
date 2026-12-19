# Writes the explanation of each note of a list through the MCP bridge over
# stdio, as a coding agent does, with no agent involved: get_note_brief, then
# submit_note. Several copies of this script run side by side in the release
# test (VM1), each with a bridge of its own, to write notes at the same time
# while git reads the vault's metadata files. Prints one line for each
# submission, "<kind>: <note> => <the tool's answer on one line>", where kind is
# submit, resubmit or brief.
#   -Mcp       codelore-mcp.exe
#   -Repo      the repository, the bridge's working folder
#   -List      a text file with one note path (as in the vault, with /) a line
#   -Tag       a word for the text of this run; the text holds it
#   -Again     after a note is saved, read its brief again and submit once more
#   -AllSections  write every section the brief gives the agent, not the first only
param(
    [Parameter(Mandatory)][string]$Mcp,
    [Parameter(Mandatory)][string]$Repo,
    [Parameter(Mandatory)][string]$List,
    [string]$Tag = "w0",
    [switch]$Again,
    [switch]$AllSections
)
$ErrorActionPreference = "Stop"
$start = New-Object System.Diagnostics.ProcessStartInfo $Mcp
$start.RedirectStandardInput = $true
$start.RedirectStandardOutput = $true
$start.RedirectStandardError = $true
$start.UseShellExecute = $false
$start.CreateNoWindow = $true
$start.WorkingDirectory = $Repo
$bridge = [System.Diagnostics.Process]::Start($start)
# Nothing reads standard error, so a full pipe must not stop the bridge.
[void]$bridge.StandardError.ReadToEndAsync()
$script:next = 1

# Send one request and return the message that answers it.
function Invoke-Rpc {
    param([string]$Method, $Params)
    $id = $script:next
    $script:next += 1
    $request = [ordered]@{ jsonrpc = "2.0"; id = $id; method = $Method }
    if ($null -ne $Params) { $request.params = $Params }
    $bridge.StandardInput.WriteLine(($request | ConvertTo-Json -Depth 10 -Compress))
    $bridge.StandardInput.Flush()
    $deadline = (Get-Date).AddSeconds(180)
    while ((Get-Date) -lt $deadline) {
        $reading = $bridge.StandardOutput.ReadLineAsync()
        if (-not $reading.Wait(180000) -or $null -eq $reading.Result) { break }
        try { $message = $reading.Result | ConvertFrom-Json } catch { continue }
        if ($message.id -eq $id) { return $message }
    }
    throw "no answer to $Method"
}

# The text of a tool call's answer.
function Invoke-Tool {
    param([string]$Name, $Arguments)
    $answer = Invoke-Rpc "tools/call" @{ name = $Name; arguments = $Arguments }
    if ($answer.error) { return "tool error: $($answer.error.message)" }
    (@($answer.result.content) | ForEach-Object { $_.text }) -join "`n"
}

function Format-Answer { param([string]$Text) ($Text -replace '\s+', ' ').Trim() }

# A line of this script's output. Not Write-Output: a function's answer is its output, and Save-Note's is a yes or no.
function Say { param([string]$Text) [Console]::Out.WriteLine($Text) }

# The sections the brief gives the agent: the lines between "Your sections" and the next empty line.
function Get-Sections {
    param([string]$Brief)
    $found = @()
    $inside = $false
    foreach ($line in ($Brief -split "`r?`n")) {
        if ($line -match '^Your sections \(write these') { $inside = $true; continue }
        if (-not $inside) { continue }
        if ($line -notmatch '^- (.+?): (an agent wrote it|holds text|not in the note yet)') { break }
        $found += $Matches[1].Trim()
    }
    , @($found)
}

function Save-Note {
    param([string]$Path, [string]$Kind, [string]$Word)
    $brief = Invoke-Tool "get_note_brief" @{ note = $Path }
    if ($brief -notmatch '(?m)^base: (\S+)') { Say "brief: $Path => no base: $(Format-Answer ($brief.Substring(0, [math]::Min(200, $brief.Length))))"; return $false }
    $base = $Matches[1]
    $sections = Get-Sections $brief
    if (-not $sections) { Say "brief: $Path => no section of the agent's"; return $false }
    if (-not $AllSections) { $sections = @($sections[0]) }
    $written = @($sections | ForEach-Object {
            @{ heading = $_; text = "$Word was written through the MCP bridge by the release test. It says in plain words what this part is for, and nothing more." }
        })
    $saved = Invoke-Tool "submit_note" @{ note = $Path; base = $base; sections = $written; model = "vm-test" }
    Say "${Kind}: $Path => $(Format-Answer $saved)"
    return ($saved -match '^Saved ')
}

try {
    [void](Invoke-Rpc "initialize" @{ protocolVersion = "2024-11-05"; capabilities = @{}; clientInfo = @{ name = "vm-test"; version = "0" } })
    $bridge.StandardInput.WriteLine('{"jsonrpc":"2.0","method":"notifications/initialized"}')
    $bridge.StandardInput.Flush()
    $number = 0
    foreach ($path in @(Get-Content -LiteralPath $List | Where-Object { $_.Trim() })) {
        $number += 1
        $saved = Save-Note -Path $path.Trim() -Kind "submit" -Word "vmflood-$Tag-$number"
        if ($saved -and $Again) { [void](Save-Note -Path $path.Trim() -Kind "resubmit" -Word "vmagain-$Tag-$number") }
    }
    Say "done: $Tag"
} finally {
    $bridge.StandardInput.Close()
    if (-not $bridge.WaitForExit(10000)) { $bridge.Kill() }
}
