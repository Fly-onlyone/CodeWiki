# Rebuilds the CodeLore icon set with PhotoCraft (C:\Program Files\ArtCraft\PhotoCraft\photocraft-cli.exe) and System.Drawing: runs
# gen_commands.py (writes the step JSON), draws the 1024 px masters of the full art (-Full) and the small art (-Small, used for the
# 16 to 32 px frames; the full art when its step file does not exist), then writes into -Out the frames, codelore.ico, codelore.png
# (at the size of the app's resources\codelore.png), codelore-256.png and ico-sheet.png.
# Takes -Out (default target\icon), -Full (default a3i-ocean) and -Small (default a3g-small-ocean), names of candidate-<name>.json files.
# To use the result, copy codelore.ico and codelore.png over crates\codelore-app\resources\ and codelore-256.png over plugins\codex\assets\codelore.png.
param([string]$Out = (Join-Path $PSScriptRoot '..\..\target\icon'),
      [string]$Full = 'a3i-ocean',
      [string]$Small = 'a3g-small-ocean')
$ErrorActionPreference = 'Stop'
function Invoke-Step([scriptblock]$Block) { & $Block; if ($LASTEXITCODE) { throw "step failed ($LASTEXITCODE): $Block" } }
Invoke-Step { python (Join-Path $PSScriptRoot 'gen_commands.py') }
$hasSmall = Test-Path (Join-Path $PSScriptRoot "candidate-$Small.json")
$names = if ($hasSmall) { "$Full,$Small" } else { $Full }
Invoke-Step { & (Join-Path $PSScriptRoot 'build-icon.ps1') -Out $Out -Names $names }
$Out = (Resolve-Path $Out).Path
Invoke-Step { & (Join-Path $PSScriptRoot 'make-frames.ps1') -Out $Out -Full $Full -Small $Small }
Invoke-Step { & (Join-Path $PSScriptRoot 'make-ico.ps1') -Out $Out }
Add-Type -AssemblyName System.Drawing
$source = [System.Drawing.Image]::FromFile((Join-Path $Out "candidate-$Full.png"))
$logo = [System.Drawing.Image]::FromFile((Join-Path $PSScriptRoot '..\..\crates\codelore-app\resources\codelore.png'))
$logoSize = $logo.Width; $logo.Dispose()
foreach ($pair in @(@('codelore.png', $logoSize), @('codelore-256.png', 256))) {
    $bitmap = New-Object System.Drawing.Bitmap $pair[1], $pair[1], ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bitmap)
    $g.InterpolationMode = 'HighQualityBicubic'; $g.PixelOffsetMode = 'HighQuality'; $g.SmoothingMode = 'HighQuality'
    $attributes = New-Object System.Drawing.Imaging.ImageAttributes
    $attributes.SetWrapMode([System.Drawing.Drawing2D.WrapMode]::TileFlipXY)
    $g.DrawImage($source, (New-Object System.Drawing.Rectangle 0, 0, $pair[1], $pair[1]), 0, 0, $source.Width, $source.Height, [System.Drawing.GraphicsUnit]::Pixel, $attributes)
    $g.Dispose(); $bitmap.Save((Join-Path $Out $pair[0]), [System.Drawing.Imaging.ImageFormat]::Png); $bitmap.Dispose()
}
$source.Dispose()
Invoke-Step { & (Join-Path $PSScriptRoot 'ico-sheet.ps1') -Out $Out -Full $Full -Small $Small }
