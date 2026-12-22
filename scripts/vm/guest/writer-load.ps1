# Many note writers at once, for case MW1 (GitHub issue 36). Writers call a running backend as the
# MCP bridge does: POST /v1/repos (the project lookup the bridge makes before every tool call), then
# the call itself. Each lists waiting notes, reads each note's brief and submits a text for every
# section that is its own. One reader beside them reads the overview once a second. Every call is
# timed, and the figures are written to -Out as one JSON object. The file -Out + ".started" says the
# writers are running.
#
# Windows PowerShell 5.1, one process, a runspace pool: nothing else is needed in the guest.
param(
    # backend.json of the data folder: the backend's url and token.
    [Parameter(Mandatory)][string]$Backend,
    # The folder of the repository the writers work in.
    [Parameter(Mandatory)][string]$Repo,
    [Parameter(Mandatory)][string]$Out,
    [int]$Writers = 32,
    # How long writers take new work. Calls already made are waited for.
    [int]$Seconds = 40,
    [int]$Limit = 20,
    # A call with no answer after this long counts as a connection error.
    [int]$TimeoutSec = 120
)
$ErrorActionPreference = "Stop"

# What each runspace defines: one call, timed, never thrown.
$callText = @'
function Invoke-Call {
    param([string]$Kind, [string]$Method, [string]$Path, [string]$Body)
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $status = 0
    $text = ""
    try {
        $request = [System.Net.HttpWebRequest]::Create($info.url + $Path)
        $request.Method = $Method
        $request.Proxy = $null
        $request.Timeout = $timeoutMs
        $request.ReadWriteTimeout = $timeoutMs
        $request.ServicePoint.Expect100Continue = $false
        $request.Headers.Add("Authorization", "Bearer " + $info.token)
        $request.Headers.Add("x-codelore-client", "mcp")
        if ($Body) {
            $bytes = [System.Text.Encoding]::UTF8.GetBytes($Body)
            $request.ContentType = "application/json"
            $request.ContentLength = $bytes.Length
            $stream = $request.GetRequestStream()
            try { $stream.Write($bytes, 0, $bytes.Length) } finally { $stream.Dispose() }
        }
        $response = $request.GetResponse()
        try {
            $reader = New-Object System.IO.StreamReader($response.GetResponseStream(), [System.Text.Encoding]::UTF8)
            $text = $reader.ReadToEnd()
            $status = [int]$response.StatusCode
        } finally { $response.Close() }
    } catch {
        # A refusal is a WebException with a response, inside the one PowerShell raises.
        $failure = $_.Exception
        while ($failure -and -not ($failure -is [System.Net.WebException])) { $failure = $failure.InnerException }
        if ($failure -and $failure.Response) {
            $status = [int]$failure.Response.StatusCode
            try { $text = (New-Object System.IO.StreamReader($failure.Response.GetResponseStream(), [System.Text.Encoding]::UTF8)).ReadToEnd() } catch { $text = $_.Exception.Message }
            $failure.Response.Close()
        } else {
            $text = $_.Exception.Message
        }
    }
    $kept = ""
    if ($status -ne 200) { $kept = $text; if ($kept.Length -gt 300) { $kept = $kept.Substring(0, 300) } }
    $records.Enqueue([pscustomobject]@{ kind = $Kind; ms = [int]$clock.Elapsed.TotalMilliseconds; status = $status; text = $kept })
    [pscustomobject]@{ status = $status; text = $text }
}
# The bridge's lookup before a tool call; returns the repository's id, or "".
function Find-Repo {
    $answer = Invoke-Call "lookup" "POST" "/v1/repos" $lookupBody
    if ($answer.status -eq 200) { ($answer.text | ConvertFrom-Json).id } else { "" }
}
'@

$writerText = @'
param($info, $repoPath, $records, $outcomes, $deadline, $limit, $timeoutMs, $name)
$ErrorActionPreference = "Stop"
$lookupBody = @{ path = $repoPath } | ConvertTo-Json -Compress
{{CALL}}
$written = New-Object System.Collections.Generic.List[string]
while ((Get-Date) -lt $deadline) {
    $id = Find-Repo
    if (-not $id) { Start-Sleep -Milliseconds 500; continue }
    $answer = Invoke-Call "list" "GET" "/v1/repos/$id/explanations?limit=$limit&agent=$name" ""
    if ($answer.status -ne 200) { Start-Sleep -Milliseconds 500; continue }
    $queue = $answer.text | ConvertFrom-Json
    $paths = @($queue.notes | ForEach-Object { $_.path } | Where-Object { $_ })
    # Every waiting note written or held: write again what this writer wrote, so the load stays.
    if (-not $paths) { $paths = @($written.ToArray()) }
    if (-not $paths) { Start-Sleep -Milliseconds 500; continue }
    foreach ($path in $paths) {
        if ((Get-Date) -ge $deadline) { break }
        $encoded = [uri]::EscapeDataString($path)
        $id = Find-Repo
        if (-not $id) { continue }
        $answer = Invoke-Call "brief" "GET" "/v1/repos/$id/explanation?path=$encoded" ""
        if ($answer.status -ne 200) { Start-Sleep -Milliseconds 500; continue }
        $brief = $answer.text | ConvertFrom-Json
        $sections = [object[]]@($brief.yours | ForEach-Object { @{ heading = $_.heading; text = "This part belongs to the load test and says one plain thing." } })
        $body = @{ base = $brief.base; sections = $sections; model = "load" } | ConvertTo-Json -Depth 4 -Compress
        $id = Find-Repo
        if (-not $id) { continue }
        $answer = Invoke-Call "put" "PUT" "/v1/repos/$id/explanation?path=$encoded&agent=$name" $body
        if ($answer.status -ne 200) { Start-Sleep -Milliseconds 500; continue }
        $outcome = $answer.text | ConvertFrom-Json
        $said = ""
        if ($outcome.outcome -ne "saved") { $said = "$($outcome.issues) $($outcome.message)" }
        $outcomes.Enqueue([pscustomobject]@{ outcome = $outcome.outcome; path = $path; said = $said })
        if ($outcome.outcome -eq "saved" -and -not $written.Contains($path)) { $written.Add($path) }
    }
}
'@

$readerText = @'
param($info, $repoPath, $records, $done, $timeoutMs)
$ErrorActionPreference = "Stop"
$lookupBody = @{ path = $repoPath } | ConvertTo-Json -Compress
{{CALL}}
while (-not $done.stop) {
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $id = Find-Repo
    if ($id) { [void](Invoke-Call "overview" "GET" "/v1/repos/$id/overview" "") }
    $wait = 1000 - [int]$clock.Elapsed.TotalMilliseconds
    if ($wait -gt 0) { Start-Sleep -Milliseconds $wait }
}
'@

# The median and the 95th percentile (nearest rank) and the maximum of some times.
function Get-Figures {
    param([object[]]$Calls)
    $times = @($Calls | ForEach-Object { $_.ms } | Sort-Object)
    if (-not $times.Count) { return [ordered]@{ count = 0; median = -1; p95 = -1; max = -1 } }
    [ordered]@{
        count  = $times.Count
        median = $times[[int][math]::Floor(($times.Count - 1) / 2)]
        p95    = $times[[int][math]::Ceiling($times.Count * 0.95) - 1]
        max    = $times[-1]
    }
}

try {
    [System.Net.ServicePointManager]::DefaultConnectionLimit = ($Writers + 4) * 2
    $info = Get-Content -LiteralPath $Backend -Raw | ConvertFrom-Json
    $records = New-Object 'System.Collections.Concurrent.ConcurrentQueue[object]'
    $outcomes = New-Object 'System.Collections.Concurrent.ConcurrentQueue[object]'
    $done = [hashtable]::Synchronized(@{ stop = $false })
    $pool = [runspacefactory]::CreateRunspacePool(1, $Writers + 1)
    $pool.Open()
    $start = {
        param([string]$Text, [object[]]$Arguments)
        $shell = [powershell]::Create()
        $shell.RunspacePool = $pool
        [void]$shell.AddScript($Text.Replace('{{CALL}}', $callText))
        foreach ($argument in $Arguments) { [void]$shell.AddArgument($argument) }
        [pscustomobject]@{ Shell = $shell; Run = $shell.BeginInvoke() }
    }
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $reader = & $start $readerText @($info, $Repo, $records, $done, ($TimeoutSec * 1000))
    $deadline = (Get-Date).AddSeconds($Seconds)
    $running = @(foreach ($n in 1..$Writers) {
            & $start $writerText @($info, $Repo, $records, $outcomes, $deadline, $Limit, ($TimeoutSec * 1000), ("load-{0:d2}" -f $n))
        })
    Set-Content -LiteralPath "$Out.started" -Value "started"
    $faults = New-Object System.Collections.Generic.List[string]
    $finish = {
        param($Job)
        try { [void]$Job.Shell.EndInvoke($Job.Run) } catch { $faults.Add($_.Exception.Message) }
        foreach ($record in $Job.Shell.Streams.Error) { $faults.Add("$record") }
        $Job.Shell.Dispose()
    }
    foreach ($job in $running) { & $finish $job }
    $done.stop = $true
    & $finish $reader
    $elapsed = [math]::Round($clock.Elapsed.TotalSeconds, 1)
    $pool.Close()

    $calls = @($records.ToArray())
    $results = @($outcomes.ToArray())
    $saved = @($results | Where-Object { $_.outcome -eq "saved" })
    $limited = @($calls | Where-Object { $_.status -eq 429 })
    # The backend's words for a call it did not run; anything else with 429 is not allowed.
    $busy = @($limited | Where-Object { $_.text -match '^\s*(\{\s*"error"\s*:\s*")?CodeLore is busy' })
    $connection = @($calls | Where-Object { $_.status -eq 0 })
    $server = @($calls | Where-Object { $_.status -ge 500 })
    $other = @($calls | Where-Object { $_.status -ne 200 -and $_.status -ne 0 -and $_.status -lt 500 -and $_.status -ne 429 })
    $bad = @($connection) + @($server) + @($limited | Where-Object { $busy -notcontains $_ }) + @($other)
    $report = [ordered]@{
        writers        = $Writers
        seconds        = $Seconds
        elapsed        = $elapsed
        saved          = @($saved | ForEach-Object { $_.path } | Sort-Object -Unique).Count
        writes         = $saved.Count
        lookup         = Get-Figures @($calls | Where-Object { $_.kind -eq "lookup" })
        list           = Get-Figures @($calls | Where-Object { $_.kind -eq "list" })
        brief          = Get-Figures @($calls | Where-Object { $_.kind -eq "brief" })
        put            = Get-Figures @($calls | Where-Object { $_.kind -eq "put" })
        overview       = Get-Figures @($calls | Where-Object { $_.kind -eq "overview" })
        busy429        = $busy.Count
        other429       = $limited.Count - $busy.Count
        connection     = $connection.Count
        server         = $server.Count
        other          = $other.Count
        outcomes       = [string[]]@($results | Group-Object outcome | ForEach-Object { "$($_.Count) $($_.Name)" })
        refused        = [string[]]@($results | Where-Object { $_.outcome -ne "saved" } | Select-Object -First 3 | ForEach-Object { "$($_.outcome) $($_.path): $($_.said)" })
        examples       = [string[]]@($bad | Select-Object -First 12 | ForEach-Object { "$($_.kind) status $($_.status) after $($_.ms) ms: $($_.text)" })
        faults         = [string[]]@($faults | Select-Object -First 5)
    }
    $json = $report | ConvertTo-Json -Depth 4 -Compress
} catch {
    $json = @{ error = "$($_.Exception.Message) (line $($_.InvocationInfo.ScriptLineNumber))" } | ConvertTo-Json -Compress
}
# Written beside and moved, so that the reader never sees half of it.
[System.IO.File]::WriteAllText("$Out.tmp", $json)
Move-Item -LiteralPath "$Out.tmp" -Destination $Out -Force
