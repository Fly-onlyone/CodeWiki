# Parses <Out>\codelore.ico back, lists its frames, loads it with System.Drawing.Icon at 16, 32 and 256 px,
# and draws every frame 1:1 on dark and light into <Out>\ico-sheet.png, plus the full and small art side by side at 24 and 32 px.
# Takes -Out (default target\icon), -Full and -Small (candidate names, default a3i-ocean and a3g-small-ocean).
param([string]$Out = (Join-Path $PSScriptRoot '..\..\target\icon'),
      [string]$Full = 'a3i-ocean',
      [string]$Small = 'a3g-small-ocean')
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$Out = (Resolve-Path $Out).Path
$bytes = [System.IO.File]::ReadAllBytes((Join-Path $Out 'codelore.ico'))
$count = [BitConverter]::ToUInt16($bytes, 4)
$frames = foreach ($i in 0..($count - 1)) {
    $o = 6 + 16 * $i
    $length = [BitConverter]::ToUInt32($bytes, $o + 8); $at = [BitConverter]::ToUInt32($bytes, $o + 12)
    $size = if ($bytes[$o] -eq 0) { 256 } else { $bytes[$o] }
    $ms = New-Object System.IO.MemoryStream (, $bytes[$at..($at + $length - 1)])
    $image = [System.Drawing.Image]::FromStream($ms)
    if ($image.Width -ne $size) { throw "frame $i claims $size but holds $($image.Width)" }
    Write-Host "frame $size px, $length bytes, png=$($bytes[$at] -eq 0x89)"
    [pscustomobject]@{ size = $size; image = $image }
}
foreach ($size in 16, 32, 256) {
    $icon = New-Object System.Drawing.Icon (Join-Path $Out 'codelore.ico'), $size, $size
    Write-Host "System.Drawing.Icon $size -> $($icon.Width)x$($icon.Height)"; $icon.Dispose()
}
$font = New-Object System.Drawing.Font 'Segoe UI', 9
$total = [int](($frames | Measure-Object -Property size -Sum).Sum + 20 * ($count + 1)); $total = [math]::Max($total, 700)
$sheet = New-Object System.Drawing.Bitmap $total, 700
$g = [System.Drawing.Graphics]::FromImage($sheet)
$g.InterpolationMode = 'HighQualityBicubic'; $g.TextRenderingHint = 'AntiAlias'
$dark = [System.Drawing.ColorTranslator]::FromHtml('#1E1E1E'); $light = [System.Drawing.ColorTranslator]::FromHtml('#F3F3F3')
$g.FillRectangle((New-Object System.Drawing.SolidBrush $dark), 0, 0, $total, 350)
$g.FillRectangle((New-Object System.Drawing.SolidBrush $light), 0, 350, $total, 350)
$x = 20
foreach ($f in $frames) {
    $g.DrawImageUnscaled($f.image, $x, 30); $g.DrawImageUnscaled($f.image, $x, 380)
    $g.DrawString("$($f.size)", $font, [System.Drawing.Brushes]::White, $x, 8)
    $g.DrawString("$($f.size)", $font, [System.Drawing.Brushes]::Black, $x, 358)
    $x += $f.size + 20
}
# Full and small art side by side at 24 and 32 px (row 1 on dark, row 2 on light).
$smallName = if (Test-Path (Join-Path $Out "candidate-$Small.png")) { $Small } else { $Full }
$arts = foreach ($n in $Full, $smallName) { [System.Drawing.Image]::FromFile((Join-Path $Out "candidate-$n.png")) }
foreach ($row in 0, 1) {
    $y = 300 + 350 * $row - 40 * (1 - $row) * 0
    $brush = if ($row -eq 0) { [System.Drawing.Brushes]::White } else { [System.Drawing.Brushes]::Black }
    $px = 20
    foreach ($size in 24, 32) {
        foreach ($k in 0, 1) {
            $bitmap = New-Object System.Drawing.Bitmap $size, $size
            $bg = [System.Drawing.Graphics]::FromImage($bitmap)
            $bg.InterpolationMode = 'HighQualityBicubic'; $bg.PixelOffsetMode = 'HighQuality'
            $bg.DrawImage($arts[$k], 0, 0, $size, $size); $bg.Dispose()
            $g.DrawImageUnscaled($bitmap, $px, 270 + 350 * $row)
            $g.DrawString("$size $(@('full','small')[$k])", $font, $brush, $px, 250 + 350 * $row)
            $px += 80; $bitmap.Dispose()
        }
    }
}
$sheet.Save((Join-Path $Out 'ico-sheet.png'))
$g.Dispose(); $sheet.Dispose()
