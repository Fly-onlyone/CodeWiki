# Draws the pictures of the setup wizard (scripts\setup\codelore.iss) from the CodeLore icon art: PNG files, one per display scale,
# which Inno Setup 6.6+ accepts for WizardImageFile and WizardSmallImageFile and picks from by the size of the image area.
#   wizard-small-<n>.png   n x n, the icon on its own on a transparent ground (top right of inner pages)
#   wizard-large-<w>.png   w x h at the aspect 164:314, the ocean-blue tile gradient (#1F6FB2 to #0A2550) with a sky glow (#6EC8FF)
#                          and the icon centred in its upper part (left of the Finish page)
# The sizes are the image areas at 100, 125, 150, 200 and 250 percent (Inno Setup help, WizardImageFile and WizardSmallImageFile).
# Takes -Source (default crates\codelore-app\resources\codelore.png; a larger master is sharper in the big images) and -Out
# (default scripts\setup).
param([string]$Source = (Join-Path $PSScriptRoot '..\..\crates\codelore-app\resources\codelore.png'),
      [string]$Out = (Join-Path $PSScriptRoot '..\setup'),
      [int[]]$SmallSizes = @(58, 77, 97, 124, 159),
      [int[]]$LargeWidths = @(202, 269, 336, 430, 534),
      [int[]]$LargeHeights = @(386, 515, 643, 824, 1022))
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$Out = (Resolve-Path $Out).Path
$icon = [System.Drawing.Image]::FromFile((Resolve-Path $Source).Path)
function New-Canvas([int]$w, [int]$h) {
    $bitmap = New-Object System.Drawing.Bitmap $w, $h, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bitmap)
    $g.InterpolationMode = 'HighQualityBicubic'; $g.PixelOffsetMode = 'HighQuality'; $g.SmoothingMode = 'HighQuality'; $g.CompositingQuality = 'HighQuality'
    [pscustomobject]@{ Bitmap = $bitmap; G = $g }
}
function Add-Icon($g, [float]$x, [float]$y, [float]$size) {
    $attributes = New-Object System.Drawing.Imaging.ImageAttributes
    $attributes.SetWrapMode([System.Drawing.Drawing2D.WrapMode]::TileFlipXY)
    $g.DrawImage($icon, (New-Object System.Drawing.Rectangle ([int]$x), ([int]$y), ([int]$size), ([int]$size)), 0, 0, $icon.Width, $icon.Height, [System.Drawing.GraphicsUnit]::Pixel, $attributes)
    $attributes.Dispose()
}
foreach ($size in $SmallSizes) {
    $c = New-Canvas $size $size
    Add-Icon $c.G 0 0 $size
    $c.G.Dispose(); $c.Bitmap.Save((Join-Path $Out "wizard-small-$size.png"), [System.Drawing.Imaging.ImageFormat]::Png); $c.Bitmap.Dispose()
}
for ($i = 0; $i -lt $LargeWidths.Count; $i++) {
    $w = $LargeWidths[$i]; $h = $LargeHeights[$i]
    $c = New-Canvas $w $h
    $rect = New-Object System.Drawing.Rectangle 0, 0, $w, $h
    $bg = New-Object System.Drawing.Drawing2D.LinearGradientBrush $rect, ([System.Drawing.ColorTranslator]::FromHtml('#1F6FB2')), ([System.Drawing.ColorTranslator]::FromHtml('#0A2550')), 90
    $c.G.FillRectangle($bg, $rect); $bg.Dispose()
    # Sky glow behind the icon: a radial fade from #6EC8FF (alpha 90) to nothing.
    $iconSize = $w * 0.68
    $cx = $w / 2; $cy = $h * 0.27
    $r = $w * 0.95
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $path.AddEllipse([float]($cx - $r), [float]($cy - $r), [float](2 * $r), [float](2 * $r))
    $glow = New-Object System.Drawing.Drawing2D.PathGradientBrush $path
    $glow.CenterColor = [System.Drawing.Color]::FromArgb(90, 110, 200, 255)
    $glow.SurroundColors = @([System.Drawing.Color]::FromArgb(0, 110, 200, 255))
    $c.G.SetClip($rect); $c.G.FillRectangle($glow, $rect); $glow.Dispose(); $path.Dispose()
    Add-Icon $c.G ($cx - $iconSize / 2) ($cy - $iconSize / 2) $iconSize
    $c.G.Dispose(); $c.Bitmap.Save((Join-Path $Out "wizard-large-$w.png"), [System.Drawing.Imaging.ImageFormat]::Png); $c.Bitmap.Dispose()
}
$icon.Dispose()
"wrote $($SmallSizes.Count) small and $($LargeWidths.Count) large wizard images to $Out"
