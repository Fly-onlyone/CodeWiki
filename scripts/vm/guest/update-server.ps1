# Stands in for GitHub's release API inside the guest, so that the app's
# self-update can be driven before a release exists. The app is pointed at it
# with CODEWIKI_UPDATE_URL=http://localhost:<port>: the update of CodeWiki 0.10.x
# reads only that name (CodeLore reads CODELORE_UPDATE_URL first, then this one).
#
# It serves every package in the folder, each with its .sha256 file, as the assets of one
# release. For the old in-app updater of CodeWiki 0.10.x (cases U2, RB1) the folder holds only
# the CodeWiki-named copy, CodeWiki-<version>-windows-x64.zip, the file that updater asks for.
# For CodeLore's updater (case U4) it holds CodeLore-<version>-windows-x64.zip and that copy, as
# a published release does. package.ps1 writes the copy beside the CodeLore zip with the same bytes.
#
# It answers three things:
#   /repos/<owner>/<repo>/releases/latest   the release, as GitHub describes one
#   /download/<file>                        the package and its .sha256 file
#   /stop                                   ends the server
# Every request is written to requests.log beside the package.
param(
    # Folder with CodeLore- and/or CodeWiki-<version>-windows-x64.zip and their .sha256 files.
    [Parameter(Mandatory)][string]$Folder,
    [int]$Port = 8765
)
$ErrorActionPreference = "Stop"
$zips = @(Get-ChildItem $Folder -Filter "Code*-windows-x64.zip" | Where-Object { $_.Name -match '^Code(Lore|Wiki)-.+-windows-x64\.zip$' } | Sort-Object Name)
if (-not $zips) { throw "no package in $Folder" }
if ($zips[0].Name -notmatch '^Code(?:Lore|Wiki)-(.+)-windows-x64\.zip$') { throw "cannot read the version from $($zips[0].Name)" }
$version = $Matches[1]
$base = "http://localhost:$Port"
$log = Join-Path $Folder "requests.log"
$assets = [object[]]@(foreach ($zip in $zips) {
        foreach ($name in $zip.Name, "$($zip.Name).sha256") { [ordered]@{ name = $name; browser_download_url = "$base/download/$name" } }
    })
$release = [ordered]@{
    tag_name   = "v$version"
    draft      = $false
    prerelease = $false
    assets     = $assets
} | ConvertTo-Json -Depth 4

$listener = [System.Net.HttpListener]::new()
$listener.Prefixes.Add("$base/")
$listener.Start()
Add-Content $log "$(Get-Date -Format o) listening on $base, serving $(($zips | ForEach-Object { $_.Name }) -join ', ')"
try {
    while ($listener.IsListening) {
        $context = $listener.GetContext()
        $path = $context.Request.Url.AbsolutePath
        $status = 200
        $body = $null
        if ($path -eq "/stop") {
            $body = [System.Text.Encoding]::UTF8.GetBytes("stopping")
        } elseif ($path -like "/repos/*/releases/latest") {
            $context.Response.ContentType = "application/json"
            $body = [System.Text.Encoding]::UTF8.GetBytes($release)
        } elseif ($path -like "/download/*") {
            $file = Join-Path $Folder ([System.IO.Path]::GetFileName($path))
            if (Test-Path $file -PathType Leaf) {
                $context.Response.ContentType = "application/octet-stream"
                $body = [System.IO.File]::ReadAllBytes($file)
            } else { $status = 404 }
        } else { $status = 404 }
        if ($null -eq $body) { $body = [System.Text.Encoding]::UTF8.GetBytes("not found") }
        $context.Response.StatusCode = $status
        $context.Response.ContentLength64 = $body.Length
        $context.Response.OutputStream.Write($body, 0, $body.Length)
        $context.Response.Close()
        Add-Content $log "$(Get-Date -Format o) $($context.Request.HttpMethod) $path -> $status, $($body.Length) bytes, agent '$($context.Request.UserAgent)'"
        if ($path -eq "/stop") { break }
    }
} finally {
    $listener.Stop()
    Add-Content $log "$(Get-Date -Format o) stopped"
}
