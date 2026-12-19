# Calls one MCP tool through the bridge over stdio, as a coding agent does, and
# prints the text of its answer (or "tool error: ..."). Used by the release
# test for tools that need no state of the script's own: get_proposals,
# list_waiting_notes, search_codebase.
#   -Mcp        codelore-mcp.exe
#   -Repo       the repository, the bridge's working folder
#   -Tool       the tool's name
#   -Arguments  the tool's arguments as JSON text, base64 encoded (no quote has
#               to be escaped twice); empty means no arguments
param(
    [Parameter(Mandatory)][string]$Mcp,
    [Parameter(Mandatory)][string]$Repo,
    [Parameter(Mandatory)][string]$Tool,
    [string]$Arguments = ""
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
    $deadline = (Get-Date).AddSeconds(120)
    while ((Get-Date) -lt $deadline) {
        $reading = $bridge.StandardOutput.ReadLineAsync()
        if (-not $reading.Wait(120000) -or $null -eq $reading.Result) { break }
        try { $message = $reading.Result | ConvertFrom-Json } catch { continue }
        if ($message.id -eq $id) { return $message }
    }
    throw "no answer to $Method"
}

try {
    [void](Invoke-Rpc "initialize" @{ protocolVersion = "2024-11-05"; capabilities = @{}; clientInfo = @{ name = "vm-test"; version = "0" } })
    $bridge.StandardInput.WriteLine('{"jsonrpc":"2.0","method":"notifications/initialized"}')
    $bridge.StandardInput.Flush()
    $toolArguments = @{}
    if ($Arguments) {
        $json = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($Arguments))
        # Windows PowerShell 5.1 has no -AsHashtable: the object's properties become the hashtable.
        $parsed = $json | ConvertFrom-Json
        foreach ($property in $parsed.PSObject.Properties) { $toolArguments[$property.Name] = $property.Value }
    }
    $answer = Invoke-Rpc "tools/call" @{ name = $Tool; arguments = $toolArguments }
    if ($answer.error) { "tool error: $($answer.error.message)" }
    else { (@($answer.result.content) | ForEach-Object { $_.text }) -join "`n" }
} finally {
    $bridge.StandardInput.Close()
    if (-not $bridge.WaitForExit(10000)) { $bridge.Kill() }
}
