# Packs the PNG frames in <Out>\frames (named <size>.png) into <Out>\codelore.ico as PNG-compressed entries.
# Takes -Out (default target\icon) and -OutFile (default <Out>\codelore.ico). A 256 px frame is stored as width/height 0, as the ICO format says.
param([string]$Out = (Join-Path $PSScriptRoot '..\..\target\icon'),
      [string]$OutFile)
$ErrorActionPreference = 'Stop'
$Out = (Resolve-Path $Out).Path
if (-not $OutFile) { $OutFile = Join-Path $Out 'codelore.ico' }
$files = Get-ChildItem (Join-Path $Out 'frames') -Filter '*.png' | Sort-Object { [int]$_.BaseName }
if (-not $files) { throw 'no frames found; run make-frames.ps1 first' }
$stream = New-Object System.IO.MemoryStream
$writer = New-Object System.IO.BinaryWriter $stream
$writer.Write([uint16]0); $writer.Write([uint16]1); $writer.Write([uint16]$files.Count)   # ICONDIR
$offset = 6 + 16 * $files.Count
$data = @()
foreach ($file in $files) {
    $bytes = [System.IO.File]::ReadAllBytes($file.FullName)
    $size = [int]$file.BaseName
    $dimension = if ($size -ge 256) { 0 } else { $size }
    $writer.Write([byte]$dimension); $writer.Write([byte]$dimension); $writer.Write([byte]0); $writer.Write([byte]0)   # ICONDIRENTRY
    $writer.Write([uint16]1); $writer.Write([uint16]32); $writer.Write([uint32]$bytes.Length); $writer.Write([uint32]$offset)
    $offset += $bytes.Length
    $data += , $bytes
}
foreach ($bytes in $data) { $writer.Write($bytes) }
$writer.Flush()
[System.IO.File]::WriteAllBytes($OutFile, $stream.ToArray())
$writer.Dispose()
Write-Output "wrote $OutFile ($($files.Count) frames)"
