# Builds the 1024 px PNG and .pcraft master of each named candidate from candidate-<name>.json with PhotoCraft's CLI (run gen_commands.py first to rewrite the JSON).
# Takes -Out (default target\icon) and -Names, such as a3i-ocean,a3g-small-ocean; left out, it builds every candidate-*.json in this folder.
param([string]$Out = (Join-Path $PSScriptRoot '..\..\target\icon'),
      [string[]]$Names = @())
$ErrorActionPreference = 'Stop'
$cli = 'C:\Program Files\ArtCraft\PhotoCraft\photocraft-cli.exe'
New-Item -ItemType Directory -Force $Out | Out-Null
$Names = @($Names -split ',' | Where-Object { $_ })
if (-not $Names) {
    $Names = @(Get-ChildItem (Join-Path $PSScriptRoot 'candidate-*.json') | ForEach-Object { $_.BaseName -replace '^candidate-', '' })
}
foreach ($name in $Names) {
    $steps = Get-Content (Join-Path $PSScriptRoot "candidate-$name.json") -Raw | ConvertFrom-Json
    # Windows PowerShell 5.1 and PowerShell before 7.3 drop embedded double quotes when passing arguments to native programs.
    $quote = { param($json) if ($PSVersionTable.PSVersion -lt [version]'7.3') { $json -replace '"', '\"' } else { $json } }
    $arguments = @('run', '--new', (& $quote '{"width":1024,"height":1024,"background":"transparent"}'))
    foreach ($step in $steps) {
        $arguments += '--cmd', $step.cmd, '--params', (& $quote ($step.params | ConvertTo-Json -Depth 20 -Compress))
    }
    foreach ($ext in 'png', 'pcraft') {
        & $cli @arguments --out (Join-Path $Out "candidate-$name.$ext") | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "photocraft-cli failed for candidate-$name.$ext" }
    }
}
