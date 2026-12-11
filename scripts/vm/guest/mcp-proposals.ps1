# Goes through the proposal tools of the MCP bridge over stdio, as a coding agent
# does, with no agent involved: tools/list (the count and the two proposal tools),
# get_proposals (the list and one proposal), and decide_proposal under each mode of
# "Who decides proposals" (proposal-review.txt in the data folder, which this script
# writes and puts back). Prints one "key: value" line per fact; the host reads them.
#   -Mcp   codewiki-mcp.exe
#   -Repo  a repository with a wiki that has a pending sync proposal and a pending
#          retire proposal (the bridge's working folder)
#   -Model the model id decide_proposal records
param(
    [Parameter(Mandatory)][string]$Mcp,
    [Parameter(Mandatory)][string]$Repo,
    [string]$Model = "vm-test-model"
)
$ErrorActionPreference = "Stop"
$modeFile = Join-Path $env:LOCALAPPDATA "CodeWiki\proposal-review.txt"
$was = if (Test-Path -LiteralPath $modeFile) { [System.IO.File]::ReadAllText($modeFile) } else { $null }
function Set-Mode([string]$mode) {
    New-Item -ItemType Directory -Force (Split-Path $modeFile) | Out-Null
    [System.IO.File]::WriteAllText($modeFile, $mode)
}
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
    $deadline = (Get-Date).AddSeconds(120)
    while ((Get-Date) -lt $deadline) {
        $reading = $bridge.StandardOutput.ReadLineAsync()
        if (-not $reading.Wait(120000) -or $null -eq $reading.Result) { break }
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
function Flat([string]$text) { ($text -replace '\s+', ' ').Trim() }

try {
    [void](Invoke-Rpc "initialize" @{ protocolVersion = "2024-11-05"; capabilities = @{}; clientInfo = @{ name = "vm-test"; version = "0" } })
    $bridge.StandardInput.WriteLine('{"jsonrpc":"2.0","method":"notifications/initialized"}')
    $bridge.StandardInput.Flush()

    $tools = @((Invoke-Rpc "tools/list" $null).result.tools)
    $names = @($tools | ForEach-Object { $_.name })
    "tools: $($tools.Count)"
    "has get_proposals: $($names -contains 'get_proposals')"
    "has decide_proposal: $($names -contains 'decide_proposal')"

    Set-Mode "ask"
    $list = Invoke-Tool "get_proposals" @{}
    "list: $(Flat (($list -split "`n" | Select-Object -First 4) -join ' | '))"
    $syncId = if ($list -match '(?m)^(\S+) \[sync\]') { $Matches[1] } else { "" }
    $retireId = if ($list -match '(?m)^(\S+) \[retire\]') { $Matches[1] } else { "" }
    "sync id: $syncId"
    "retire id: $retireId"
    if (-not $syncId -or -not $retireId) { "result: the repository has not both kinds of proposal"; return }
    $detail = Invoke-Tool "get_proposals" @{ id = $syncId }
    "detail names the proposal: $($detail -match [regex]::Escape("Proposal $syncId"))"
    "detail has a diff: $($detail -match 'Diff, the note as it is')"
    $retireDetail = Invoke-Tool "get_proposals" @{ id = $retireId }
    "retire detail lists the notes it deletes: $($retireDetail -match 'It would delete these notes')"

    # Under ask and all the reviewer is refused: the user decides.
    foreach ($mode in "ask", "all") {
        Set-Mode $mode
        $answer = Invoke-Tool "decide_proposal" @{ id = $syncId; decision = "approve"; model = $Model }
        "decide under ${mode}: $(Flat $answer)"
    }

    Set-Mode "auto"
    "retire approve: $(Flat (Invoke-Tool 'decide_proposal' @{ id = $retireId; decision = 'approve'; model = $Model }))"
    "retire hold: $(Flat (Invoke-Tool 'decide_proposal' @{ id = $retireId; decision = 'hold'; reason = 'Deleting notes is for the user to decide.'; model = $Model }))"
    "hold without a reason: $(Flat (Invoke-Tool 'decide_proposal' @{ id = $syncId; decision = 'hold'; model = $Model }))"
    "hold: $(Flat (Invoke-Tool 'decide_proposal' @{ id = $syncId; decision = 'hold'; reason = 'The release test holds this one for you.'; model = $Model }))"
    $after = Invoke-Tool "get_proposals" @{}
    "list after the hold: $(Flat (($after -split "`n" | Select-Object -First 4) -join ' | '))"
    "list marks the held ones: $(($after -match '\(held: skip\)'))"
    "approve: $(Flat (Invoke-Tool 'decide_proposal' @{ id = $syncId; decision = 'approve'; model = $Model }))"
    $file = Join-Path $Repo "obsidian\.codewiki\proposals\$syncId.json"
    $json = if (Test-Path -LiteralPath $file) { Get-Content -LiteralPath $file -Raw | ConvertFrom-Json } else { $null }
    "decided_by: $(if ($json) { $json.decided_by } else { '(no proposal file)' })"
    "status: $(if ($json) { $json.status } else { '' })"
    $retireFile = Join-Path $Repo "obsidian\.codewiki\proposals\$retireId.json"
    $retireJson = if (Test-Path -LiteralPath $retireFile) { Get-Content -LiteralPath $retireFile -Raw | ConvertFrom-Json } else { $null }
    "retire status: $(if ($retireJson) { $retireJson.status } else { '(no proposal file)' })"
    "retire held by: $(if ($retireJson -and $retireJson.held) { $retireJson.held.by } else { '' })"
    "unknown decision: $(Flat (Invoke-Tool 'decide_proposal' @{ id = $retireId; decision = 'reject'; model = $Model }))"
} finally {
    $bridge.StandardInput.Close()
    if (-not $bridge.WaitForExit(10000)) { $bridge.Kill() }
    if ($null -eq $was) { Remove-Item -LiteralPath $modeFile -ErrorAction SilentlyContinue } else { [System.IO.File]::WriteAllText($modeFile, $was) }
}
