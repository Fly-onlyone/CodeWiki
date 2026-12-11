# Goes through open_project and close_project of the MCP bridge over stdio, as a
# coding agent does, with no agent involved: a folder is added to CodeWiki's project
# list and taken off again, under the two switches of Settings > Repositories
# ("Agents may open new projects", agents-open.txt; "Agents may close projects",
# agents-close.txt, off unless the owner turned it on). The switch files are written
# here and put back. Prints one "key: value" line per fact; the host reads them.
#   -Mcp     codewiki-mcp.exe
#   -Repo    a repository, the bridge's working folder
#   -Target  an existing folder that is not in the project list
#   -Missing a path that is no folder
param(
    [Parameter(Mandatory)][string]$Mcp,
    [Parameter(Mandatory)][string]$Repo,
    [Parameter(Mandatory)][string]$Target,
    [Parameter(Mandatory)][string]$Missing
)
$ErrorActionPreference = "Stop"
$data = Join-Path $env:LOCALAPPDATA "CodeWiki"
$files = @{ open = (Join-Path $data "agents-open.txt"); close = (Join-Path $data "agents-close.txt") }
$was = @{}
foreach ($key in $files.Keys) { $was[$key] = if (Test-Path -LiteralPath $files[$key]) { [System.IO.File]::ReadAllText($files[$key]) } else { $null } }
function Set-Switch([string]$key, [string]$value) {
    New-Item -ItemType Directory -Force $data | Out-Null
    [System.IO.File]::WriteAllText($files[$key], $value)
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
$leaf = Split-Path -Leaf $Target

try {
    [void](Invoke-Rpc "initialize" @{ protocolVersion = "2024-11-05"; capabilities = @{}; clientInfo = @{ name = "vm-test"; version = "0" } })
    $bridge.StandardInput.WriteLine('{"jsonrpc":"2.0","method":"notifications/initialized"}')
    $bridge.StandardInput.Flush()
    $names = @((Invoke-Rpc "tools/list" $null).result.tools | ForEach-Object { $_.name })
    "has open_project: $($names -contains 'open_project')"
    "has close_project: $($names -contains 'close_project')"

    Set-Switch "open" "on"
    Set-Switch "close" "off"
    "open: $(Flat (Invoke-Tool 'open_project' @{ repo = $Target }))"
    "listed after open: $((Invoke-Tool 'list_repos' @{}) -match [regex]::Escape($leaf))"
    "close with the switch off: $(Flat (Invoke-Tool 'close_project' @{ repo = $Target }))"
    "listed after the refused close: $((Invoke-Tool 'list_repos' @{}) -match [regex]::Escape($leaf))"
    Set-Switch "close" "on"
    "close: $(Flat (Invoke-Tool 'close_project' @{ repo = $Target }))"
    "listed after close: $((Invoke-Tool 'list_repos' @{}) -match [regex]::Escape($leaf))"
    "folder kept on disk: $(Test-Path -LiteralPath $Target)"
    "close of a project that is not listed: $(Flat (Invoke-Tool 'close_project' @{ repo = $Target }))"
    "close without a name: $(Flat (Invoke-Tool 'close_project' @{}))"
    "open of a path that is no folder: $(Flat (Invoke-Tool 'open_project' @{ repo = $Missing }))"
    Set-Switch "open" "off"
    "open with the switch off: $(Flat (Invoke-Tool 'open_project' @{ repo = $Target }))"
    "listed after the refused open: $((Invoke-Tool 'list_repos' @{}) -match [regex]::Escape($leaf))"
} finally {
    $bridge.StandardInput.Close()
    if (-not $bridge.WaitForExit(10000)) { $bridge.Kill() }
    foreach ($key in $files.Keys) {
        if ($null -eq $was[$key]) { Remove-Item -LiteralPath $files[$key] -ErrorAction SilentlyContinue } else { [System.IO.File]::WriteAllText($files[$key], $was[$key]) }
    }
}
