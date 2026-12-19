# Renders the PNG frames of the CodeLore icon into <Out>\frames as <size>.png, each downscaled straight from a 1024 px master (bicubic).
# Takes -Out (default target\icon), -Sizes (all frame sizes), -SmallSizes (sizes drawn from the small art; the rest from the full art),
# -Full and -Small (candidate names, default a3i-ocean and a3g-small-ocean; a missing small art falls back to the full art).
# Writes frames\frames.json listing each size and the art it came from.
param([string]$Out = (Join-Path $PSScriptRoot '..\..\target\icon'),
      [int[]]$Sizes = @(16, 20, 24, 32, 40, 48, 64, 256),
      [int[]]$SmallSizes = @(16, 20, 24, 32),
      [string]$Full = 'a3i-ocean',
      [string]$Small = 'a3g-small-ocean')
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$Out = (Resolve-Path $Out).Path
$frames = Join-Path $Out 'frames'
New-Item -ItemType Directory -Force $frames | Out-Null
$fullImage = [System.Drawing.Image]::FromFile((Join-Path $Out "candidate-$Full.png"))
$smallPath = Join-Path $Out "candidate-$Small.png"
$smallImage = if (Test-Path $smallPath) { [System.Drawing.Image]::FromFile($smallPath) } else { $fullImage }
$list = foreach ($size in $Sizes) {
    $isSmall = $SmallSizes -contains $size
    $source = if ($isSmall) { $smallImage } else { $fullImage }
    $bitmap = New-Object System.Drawing.Bitmap $size, $size, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bitmap)
    $g.InterpolationMode = 'HighQualityBicubic'; $g.PixelOffsetMode = 'HighQuality'; $g.SmoothingMode = 'HighQuality'; $g.CompositingQuality = 'HighQuality'
    $attributes = New-Object System.Drawing.Imaging.ImageAttributes
    $attributes.SetWrapMode([System.Drawing.Drawing2D.WrapMode]::TileFlipXY)
    $g.DrawImage($source, (New-Object System.Drawing.Rectangle 0, 0, $size, $size), 0, 0, $source.Width, $source.Height, [System.Drawing.GraphicsUnit]::Pixel, $attributes)
    $g.Dispose(); $attributes.Dispose()
    $bitmap.Save((Join-Path $frames "$size.png"), [System.Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
    [pscustomobject]@{ size = $size; art = $(if ($isSmall) { 'small' } else { 'full' }) }
}
$fullImage.Dispose(); if ($smallImage -ne $fullImage) { $smallImage.Dispose() }
ConvertTo-Json -InputObject @($list) | Set-Content (Join-Path $frames 'frames.json')
