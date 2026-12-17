# Run the unit tests of the vendored gpui-base. It is outside the workspace, so
# `cargo test --workspace` and CI never build them, and its Cargo.toml, as
# published, has no dev-dependencies. For one run this script copies the
# workspace's Cargo.lock beside it, adds the two dev-dependencies the tests
# use, and stubs the one test helper that calls `Window::rendered_scene`, which
# gpui 0.3 does not have (the gutter-icon tests that use it then fail; the
# default filter leaves them out). Every file is put back at the end, also
# after a failure. Run it after any change under vendor/gpui-base.
#
#   pwsh scripts\test-gpui-base.ps1              the text tests (text::), where the patches are
#   pwsh scripts\test-gpui-base.ps1 -Filter ''   every test
#   pwsh scripts\test-gpui-base.ps1 -Keep        keep the build (about 6 GB) for a quick rerun
param(
    [string]$Filter = 'text::',
    [switch]$Keep
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$crate = Join-Path $root 'vendor\gpui-base'
$manifest = Join-Path $crate 'Cargo.toml'
$element = Join-Path $crate 'src\input\base\element.rs'
$lock = Join-Path $crate 'Cargo.lock'
$targetDir = Join-Path $root 'target\gpui-base-tests'
$saved = @{
    $manifest = [IO.File]::ReadAllBytes($manifest)
    $element  = [IO.File]::ReadAllBytes($element)
}
$helper = 'fn painted_gutter_icons(window: &Window) -> Vec<Bounds<Pixels>> {'
$stub = "fn painted_gutter_icons(_window: &Window) -> Vec<Bounds<Pixels>> {`n" +
    "        unimplemented!(`"gpui 0.3 has no Window::rendered_scene`")`n" +
    "    }`n    #[cfg(any())]`n" +
    "    fn painted_gutter_icons_off(window: &Window) -> Vec<Bounds<Pixels>> {"
$exit = 1
try {
    $workspaceLock = Get-Content (Join-Path $root 'Cargo.lock') -Raw
    if ($workspaceLock -notmatch 'name = "gpui_platform"\r?\nversion = "([^"]+)"') {
        throw 'the workspace Cargo.lock has no gpui_platform'
    }
    $platform = $Matches[1]
    Set-Content -Path $lock -Value $workspaceLock -NoNewline
    $text = [IO.File]::ReadAllText($element)
    if (-not $text.Contains($helper)) {
        throw "element.rs no longer has '$helper': update this script"
    }
    [IO.File]::WriteAllText($element, $text.Replace($helper, $stub))
    Add-Content -Path $manifest -Value "`n[dev-dependencies]`nindoc = `"2`"`ngpui_platform = `"$platform`""
    $cargoArgs = @('test', '--lib', '--features', 'test-support', '--target-dir', $targetDir)
    if ($Filter) { $cargoArgs += $Filter }
    Push-Location $crate
    try {
        cargo @cargoArgs
        $exit = $LASTEXITCODE
    } finally {
        Pop-Location
    }
} finally {
    foreach ($file in $saved.Keys) { [IO.File]::WriteAllBytes($file, $saved[$file]) }
    Remove-Item $lock -Force -ErrorAction SilentlyContinue
    if (-not $Keep) { Remove-Item $targetDir -Recurse -Force -ErrorAction SilentlyContinue }
}
exit $exit
