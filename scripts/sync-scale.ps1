#Requires -Version 7
<#
.SYNOPSIS
Measures how the time and the memory of a sync grow with the size of a repository.

.DESCRIPTION
For each shape of repository the script generates it at growing sizes, and at each size runs
`codelore init`, `codelore update` with nothing changed, `codelore update` after one file
changed, `codelore tests`, `codelore impacted-tests <file>` and `codelore check`. It records the
processor time and the peak memory of each command.

A measure that doubles when the repository doubles is in step with it. One that grows four
times grows with the square of the repository, and is what ships as "fine here, unusable on a
large repository". The run fails (exit 1) when a measure grows by more than -MaxGrowth for a
doubling of the size, when a stage of the sync does (the program logs how long each took: a stage
that grows with the square can hide in a total that does not), when the first sync scans the
repository more than once, or when a command fails. Measures too small to judge (under
-MinSeconds, -MinMb or -MinStageMs at the larger size) are shown and not judged.

A shape over the limit is measured once more (-Retries), and the lower value of each measure
counts: other work on the machine only ever adds to a time. Run the sweep on a quiet machine all
the same.

The time judged is processor time in user mode: the wall clock and the kernel time of a run on
freshly written files depend on the antivirus and on free memory, and vary several times over
between identical runs. The memory is the higher of the peak working set and the peak commit.

Everything is written under <Work>\cl-sync-scale and deleted at the end. The settings and the
index of the runs go there too (CODELORE_DATA_DIR, APPDATA, LOCALAPPDATA; the CODEWIKI_* twins are cleared), never to the user's own.
The two roots matter: every program renames CodeWiki's folders under them to CodeLore's when it starts, and the
CodeWiki an owner has installed would lose its live folders to a run that used the real ones.

.PARAMETER Exe
The program to measure. Default: target\release\codelore.exe of this repository
(`cargo build --release -p codelore`). A debug build is several times slower and proves little.

.PARAMETER Shape
The shapes to run. Default: all of them. -List prints them.

.PARAMETER Sizes
The sizes, smallest first: source files, or functions for the shape ts-dense.

.EXAMPLE
pwsh scripts\sync-scale.ps1 -Report report\sync-scale.md

.EXAMPLE
pwsh scripts\sync-scale.ps1 -Shape ts-barrel,go-flat -Sizes 2000,4000,8000
#>
[CmdletBinding()]
param(
    [string]$Exe,
    [string[]]$Shape,
    [string[]]$Sizes = @("1000", "2000", "4000"),
    [double]$MaxGrowth = 2.8,
    [double]$MinSeconds = 2.0,
    [int]$MinMb = 150,
    [int]$MinStageMs = 400,
    [int]$Retries = 1,
    [string]$Work = [IO.Path]::GetTempPath(),
    [string]$Report,
    [switch]$NoGit,
    [switch]$Keep,
    [switch]$List
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$repo = Split-Path -Parent $PSScriptRoot
$plain = [System.Text.UTF8Encoding]::new($false)
$made = [System.Collections.Generic.HashSet[string]]::new()

function Write-Source([string]$Path, [string]$Text) {
    $folder = [IO.Path]::GetDirectoryName($Path)
    if ($made.Add($folder)) { [void][IO.Directory]::CreateDirectory($folder) }
    [IO.File]::WriteAllText($Path, $Text, $plain)
}

# The group of `$By` that number `$I` falls into.
function Get-Group([int]$I, [int]$By) { [int](($I - ($I % $By)) / $By) }

# Two numbers below `$I` (which is 2 or more), spread over all the lower ones.
function Get-Lower([int]$I) {
    # The fractional parts of the multiples of an irrational number fall evenly between 0 and 1.
    $a = [int][math]::Floor($I * (($I * 0.6180339887) % 1))
    $b = [int][math]::Floor($I * (($I * 0.7548776662) % 1))
    if ($b -eq $a) { $b = ($a + 1) % $I }
    $a, $b
}

# Six different numbers below `` (which is 12 or more), the first of them 0.
function Get-Picks([int]$Count) { 0..5 | ForEach-Object { [int][math]::Floor($_ * $Count / 6) } }

# ---------------------------------------------------------------- the shapes
# Each builder writes the repository into $Dir and returns:
#   Sources  six source files (relative paths): the small commits change them, the first one is
#            the file the "one file changed" step appends to and `impacted-tests` asks about
#   Comment  the start of a line comment in the language
#   Append   a new function for the first source file

function Get-TsPath([int]$I) { "d{0:d3}/m{1:d5}" -f (Get-Group $I 50), $I }

function New-TypeScript([string]$Dir, [int]$N, [string]$Kind) {
    Write-Source "$Dir\package.json" "{ `"name`": `"scale`", `"version`": `"1.0.0`", `"private`": true }`n"
    Write-Source "$Dir\tsconfig.json" "{ `"compilerOptions`": { `"target`": `"es2020`", `"module`": `"commonjs`", `"strict`": true } }`n"
    $barrel = [System.Text.StringBuilder]::new()
    for ($i = 0; $i -lt $N; $i++) {
        $imports = ""
        $body = "  return $i;"
        if ($Kind -eq "chain") {
            if ($i -ge 1) {
                $a = $i - 1
                $imports = "import { f$a } from `"../$(Get-TsPath $a)`";`n`n"
                $body = "  return f$a(x) + $i;"
            }
        } elseif ($i -ge 2) {
            $a, $b = Get-Lower $i
            $imports = "import { f$a } from `"../$(Get-TsPath $a)`";`nimport { f$b } from `"../$(Get-TsPath $b)`";`n`n"
            $body = "  return f$a(x) + f$b(x) + $i;"
        }
        Write-Source "$Dir\src\$((Get-TsPath $i).Replace('/', '\')).ts" "${imports}export function f$i(x: number): number {`n$body`n}`n"
        [void]$barrel.Append("export * from `"./$(Get-TsPath $i)`";`n")
    }
    if ($Kind -eq "barrel") { Write-Source "$Dir\src\index.ts" $barrel.ToString() }
    $step = if ($Kind -eq "chain") { 10 } else { 4 }
    for ($t = 0; $t * $step -lt $N; $t++) {
        $k = $t * $step
        $from = if ($Kind -eq "barrel") { "../src/index" } else { "../src/$(Get-TsPath $k)" }
        Write-Source ("$Dir\tests\t{0:d5}.test.ts" -f $t) "import { f$k } from `"$from`";`n`ndescribe(`"t$t`", () => {`n  it(`"calls f$k`", () => {`n    expect(f$k(1)).toBeGreaterThan(0);`n  });`n});`n"
    }
    @{
        Sources = @(Get-Picks $N | ForEach-Object { "src/$(Get-TsPath $_).ts" })
        Comment = "//"
        Append  = "`nexport function extra(x: number): number {`n  return x + 1;`n}`n"
    }
}

function New-TsDense([string]$Dir, [int]$N) {
    Write-Source "$Dir\package.json" "{ `"name`": `"scale`", `"version`": `"1.0.0`", `"private`": true }`n"
    $perFile = 150
    $files = [math]::Max(6, [int][math]::Ceiling($N / $perFile))
    for ($g = 0; $g -lt $files; $g++) {
        $text = [System.Text.StringBuilder]::new()
        if ($g -ge 1) { [void]$text.Append(("import {{ f{0}_0 }} from `"./g{0:d3}`";`n`n" -f ($g - 1))) }
        for ($j = 0; $j -lt $perFile; $j++) {
            $body = if ($j -ge 2) {
                $a, $b = Get-Lower $j
                "f${g}_$a(x) + f${g}_$b(x) + $j"
            } elseif ($g -ge 1 -and $j -eq 0) {
                "f$($g - 1)_0(x) + 1"
            } else { "x + $j" }
            [void]$text.Append("export function f${g}_$j(x: number): number {`n  return $body;`n}`n`n")
        }
        Write-Source ("$Dir\src\g{0:d3}.ts" -f $g) $text.ToString()
        Write-Source ("$Dir\tests\g{0:d3}.test.ts" -f $g) ("import {{ f{0}_7 }} from `"../src/g{0:d3}`";`n`ntest(`"g{0}`", () => {{`n  expect(f{0}_7(1)).toBeGreaterThan(0);`n}});`n" -f $g)
    }
    @{
        Sources = @(0..5 | ForEach-Object { "src/g{0:d3}.ts" -f $_ })
        Comment = "//"
        Append  = "`nexport function extra(x: number): number {`n  return x + 1;`n}`n"
    }
}

function New-TsMonorepo([string]$Dir, [int]$N) {
    Write-Source "$Dir\package.json" "{ `"name`": `"scale`", `"version`": `"1.0.0`", `"private`": true, `"workspaces`": [`"packages/*`"] }`n"
    $perPackage = 10
    $packages = [math]::Max(2, [int][math]::Ceiling($N / $perPackage))
    for ($g = 0; $g -lt $packages; $g++) {
        $package = "$Dir\packages\p{0:d4}" -f $g
        Write-Source "$package\package.json" ("{{ `"name`": `"@scale/p{0:d4}`", `"version`": `"1.0.0`" }}`n" -f $g)
        for ($j = 0; $j -lt $perPackage; $j++) {
            $imports = ""
            $body = "x + $j"
            if ($j -ge 2) {
                $a, $b = Get-Lower $j
                $imports = "import { f${g}_$a } from `"./m$a`";`nimport { f${g}_$b } from `"./m$b`";`n`n"
                $body = "f${g}_$a(x) + f${g}_$b(x) + $j"
            } elseif ($j -eq 0 -and $g -ge 1) {
                $imports = ("import {{ f{0}_0 }} from `"../../p{0:d4}/src/m0`";`n`n" -f ($g - 1))
                $body = "f$($g - 1)_0(x) + 1"
            }
            Write-Source "$package\src\m$j.ts" "${imports}export function f${g}_$j(x: number): number {`n  return $body;`n}`n"
        }
        Write-Source "$package\tests\p.test.ts" "import { f${g}_7 } from `"../src/m7`";`n`ntest(`"p$g`", () => {`n  expect(f${g}_7(1)).toBeGreaterThan(0);`n});`n"
    }
    @{
        Sources = @(0..5 | ForEach-Object { "packages/p0000/src/m$_.ts" })
        Comment = "//"
        Append  = "`nexport function extra(x: number): number {`n  return x + 1;`n}`n"
    }
}

# With -UnitFiles each manifest names its library's root file, every fourth
# module has its tests in a file of its own, and there is no tests/ folder.
function New-RustWorkspace([string]$Dir, [int]$N, [switch]$UnitFiles) {
    $perCrate = 100
    $crates = [int][math]::Ceiling($N / $perCrate)
    Write-Source "$Dir\Cargo.toml" "[workspace]`nresolver = `"2`"`nmembers = [`"crates/*`"]`n"
    for ($c = 0; $c -lt $crates; $c++) {
        $name = "c{0:d3}" -f $c
        $crate = "$Dir\crates\$name"
        $manifest = "[package]`nname = `"$name`"`nversion = `"0.1.0`"`nedition = `"2021`"`n`n[dependencies]`n"
        if ($c -ge 1) { $manifest += ("c{0:d3} = {{ path = `"../c{0:d3}`" }}`n" -f ($c - 1)) }
        if ($UnitFiles) { $manifest += "`n[lib]`npath = `"src/$name.rs`"`n" }
        Write-Source "$crate\Cargo.toml" $manifest
        $lib = [System.Text.StringBuilder]::new()
        for ($j = 0; $j -lt $perCrate; $j++) {
            [void]$lib.Append(("pub mod m{0:d3};`n" -f $j))
        }
        for ($j = 0; $j -lt $perCrate; $j++) {
            [void]$lib.Append(("pub use m{0:d3}::*;`n" -f $j))
        }
        $rootFile = if ($UnitFiles) { "$name.rs" } else { "lib.rs" }
        Write-Source "$crate\src\$rootFile" $lib.ToString()
        for ($j = 0; $j -lt $perCrate; $j++) {
            $uses = ""
            $total = "self.value + $j"
            $call = "S${c}x${j}::new(x).total()"
            if ($j -ge 2) {
                $a, $b = Get-Lower $j
                $uses = ("use crate::m{0:d3}::f{2}x{0};`nuse crate::m{1:d3}::S{2}x{1};`n`n" -f $a, $b, $c)
                $total = "self.value + f${c}x$a(self.value)"
                $call = "S${c}x${b}::new(x).total() + S${c}x${j}::new(x).total()"
            } elseif ($c -ge 1 -and $j -eq 0) {
                $uses = ("use c{0:d3}::f{0}x0;`n`n" -f ($c - 1))
                $total = "self.value + f$($c - 1)x0(self.value)"
            }
            $tests = "    use super::*;`n`n    #[test]`n    fn adds() {`n        assert!(f${c}x$j(1) > 0);`n    }`n"
            if (-not $UnitFiles) {
                $testModule = "#[cfg(test)]`nmod tests {`n$tests}`n"
            } elseif ($j % 4 -eq 0) {
                $testModule = "#[cfg(test)]`nmod tests;`n"
                Write-Source ("$crate\src\m{0:d3}\tests.rs" -f $j) ($tests -replace '(?m)^    ', '')
            } else {
                $testModule = ""
            }
            Write-Source ("$crate\src\m{0:d3}.rs" -f $j) (
                "${uses}pub struct S${c}x$j {`n    pub value: u32,`n}`n`n" +
                "impl S${c}x$j {`n    pub fn new(value: u32) -> Self {`n        Self { value }`n    }`n`n" +
                "    pub fn total(&self) -> u32 {`n        $total`n    }`n}`n`n" +
                "pub fn f${c}x$j(x: u32) -> u32 {`n    $call`n}`n`n" +
                $testModule)
        }
        for ($t = 0; -not $UnitFiles -and $t -lt 10; $t++) {
            $k = $t * 10
            Write-Source ("$crate\tests\it_{0:d2}.rs" -f $t) "use ${name}::f${c}x$k;`n`n#[test]`nfn calls() {`n    assert!(f${c}x$k(1) > 0);`n}`n"
        }
    }
    @{
        Sources = @(Get-Picks $perCrate | ForEach-Object { "crates/c000/src/m{0:d3}.rs" -f $_ })
        Comment = "//"
        Append  = "`npub fn extra(x: u32) -> u32 {`n    x + 1`n}`n"
    }
}

function New-PythonPackage([string]$Dir, [int]$N) {
    Write-Source "$Dir\pyproject.toml" "[project]`nname = `"scale`"`nversion = `"0.1.0`"`n"
    $top = [System.Text.StringBuilder]::new()
    $groups = [int][math]::Ceiling($N / 50)
    for ($g = 0; $g -lt $groups; $g++) {
        [void]$top.Append(("from .s{0:d3} import *`n" -f $g))
        $init = [System.Text.StringBuilder]::new()
        for ($i = $g * 50; $i -lt [math]::Min($N, ($g + 1) * 50); $i++) {
            [void]$init.Append(("from .m{0:d5} import *`n" -f $i))
        }
        Write-Source ("$Dir\scale\s{0:d3}\__init__.py" -f $g) $init.ToString()
    }
    Write-Source "$Dir\scale\__init__.py" $top.ToString()
    for ($i = 0; $i -lt $N; $i++) {
        $imports = ""
        $body = "    return $i"
        if ($i -ge 2) {
            $a, $b = Get-Lower $i
            $imports = ("from scale.s{0:d3}.m{1:d5} import f{1}`nfrom ..s{2:d3}.m{3:d5} import f{3}`n`n`n" -f (Get-Group $a 50), $a, (Get-Group $b 50), $b)
            $body = "    return f$a(x) + f$b(x) + $i"
        }
        Write-Source ("$Dir\scale\s{0:d3}\m{1:d5}.py" -f (Get-Group $i 50), $i) "${imports}def f$i(x):`n$body`n`n`nclass C${i}:`n    def total(self, x):`n        return f$i(x)`n"
    }
    for ($t = 0; $t * 4 -lt $N; $t++) {
        $k = $t * 4
        Write-Source ("$Dir\tests\test_t{0:d5}.py" -f $t) "from scale import f$k`n`n`ndef test_f${k}():`n    assert f$k(1) > 0`n"
    }
    @{
        Sources = @(Get-Picks $N | ForEach-Object { "scale/s{0:d3}/m{1:d5}.py" -f (Get-Group $_ 50), $_ })
        Comment = "#"
        Append  = "`n`ndef extra(x):`n    return x + 1`n"
    }
}

function New-Go([string]$Dir, [int]$N, [int]$PerPackage, [switch]$Methods) {
    Write-Source "$Dir\go.mod" "module example.com/scale`n`ngo 1.22`n"
    # A call of the function, or of the method `Run`, of file `$k`.
    $call = { param($k, $prefix) if ($Methods) { "${prefix}T${k}{}.Run(x)" } else { "${prefix}F${k}(x)" } }
    $sources = @()
    for ($i = 0; $i -lt $N; $i++) {
        $p = Get-Group $i $PerPackage
        $package = "p{0:d3}" -f $p
        $first = $p * $PerPackage
        $import = ""
        $body = "x + $i"
        if ($i -eq $first -and $p -ge 1) {
            $import = ("import `"example.com/scale/pkg/p{0:d3}`"`n`n" -f ($p - 1))
            $body = "$(& $call (($p - 1) * $PerPackage) ("p{0:d3}." -f ($p - 1))) + $i"
        } elseif ($i - $first -ge 2) {
            $a, $b = Get-Lower ($i - $first)
            $body = "$(& $call ($first + $a) '') + $(& $call ($first + $b) '') + $i"
        }
        $declared = if ($Methods) {
            "// T$i adds.`ntype T$i struct{}`n`n// Run adds.`nfunc (t T$i) Run(x int) int {`n`treturn $body`n}`n"
        } else {
            "// F$i adds.`nfunc F$i(x int) int {`n`treturn $body`n}`n"
        }
        Write-Source ("$Dir\pkg\$package\f{0:d5}.go" -f $i) "package $package`n`n${import}$declared"
        if ($sources.Count -lt 6 -and $i % 7 -eq 0) { $sources += ("pkg/$package/f{0:d5}.go" -f $i) }
        if ($i % 4 -eq 0) {
            $probe = if ($Methods) { "(T${i}{}).Run(1)" } else { "F$i(1)" }
            Write-Source ("$Dir\pkg\$package\f{0:d5}_test.go" -f $i) "package $package`n`nimport `"testing`"`n`nfunc TestF$i(t *testing.T) {`n`tif $probe < 0 {`n`t`tt.Fatal(`"negative`")`n`t}`n}`n"
        }
    }
    @{
        Sources = $sources
        Comment = "//"
        Append  = "`n// Extra adds one.`nfunc Extra(x int) int {`n`treturn x + 1`n}`n"
    }
}

function New-CHeaders([string]$Dir, [int]$N, [switch]$Umbrella, [switch]$Foreign) {
    $pairs = [int][math]::Ceiling($N / 2)
    $path = { param($k) "d{0:d3}/h{1:d5}" -f (Get-Group $k 50), $k }
    $all = [System.Text.StringBuilder]::new("#ifndef SCALE_ALL`n#define SCALE_ALL`n")
    for ($i = 0; $i -lt $pairs; $i++) {
        $includes = ""
        $body = "x + $i"
        if ($i -ge 2) {
            $a, $b = Get-Lower $i
            if (-not $Umbrella) { $includes = "#include `"../$(& $path $a).h`"`n#include `"../$(& $path $b).h`"`n" }
            $body = "f$a(x) + f$b(x) + $i"
        }
        # A header includes only lower ones, so the next one's function is in no header this file sees.
        if ($Foreign -and $i + 1 -lt $pairs) { $body += " + f$($i + 1)(x)" }
        $rel = (& $path $i).Replace('/', '\')
        [void]$all.Append("#include `"$(& $path $i).h`"`n")
        $own = if ($Umbrella) { "all" } else { & $path $i }
        Write-Source "$Dir\include\$rel.h" "#ifndef SCALE_H${i}`n#define SCALE_H${i}`n${includes}`nint f$i(int x);`n`n#endif`n"
        Write-Source ("$Dir\src\d{0:d3}\s{1:d5}.c" -f (Get-Group $i 50), $i) "#include `"../../include/$own.h`"`n`nint f$i(int x) {`n    return $body;`n}`n"
    }
    if ($Umbrella) { Write-Source "$Dir\include\all.h" ($all.ToString() + "`n#endif`n") }
    for ($t = 0; $t * 4 -lt $pairs; $t++) {
        $k = $t * 4
        Write-Source ("$Dir\tests\test_{0:d5}.c" -f $t) "#include `"../include/$(if ($Umbrella) { 'all' } else { & $path $k }).h`"`n`nint main(void) {`n    return f$k(1) > 0 ? 0 : 1;`n}`n"
    }
    @{
        Sources = @(Get-Picks $pairs | ForEach-Object { "src/d{0:d3}/s{1:d5}.c" -f (Get-Group $_ 50), $_ })
        Comment = "//"
        Append  = "`nint extra(int x) {`n    return x + 1;`n}`n"
    }
}

function New-CSharp([string]$Dir, [int]$N) {
    Write-Source "$Dir\src\App\App.csproj" "<Project Sdk=`"Microsoft.NET.Sdk`">`n  <PropertyGroup>`n    <TargetFramework>net8.0</TargetFramework>`n  </PropertyGroup>`n</Project>`n"
    Write-Source "$Dir\tests\App.Tests\App.Tests.csproj" "<Project Sdk=`"Microsoft.NET.Sdk`">`n  <PropertyGroup>`n    <TargetFramework>net8.0</TargetFramework>`n  </PropertyGroup>`n  <ItemGroup>`n    <PackageReference Include=`"xunit`" Version=`"2.9.0`" />`n    <ProjectReference Include=`"..\..\src\App\App.csproj`" />`n  </ItemGroup>`n</Project>`n"
    for ($i = 0; $i -lt $N; $i++) {
        $space = Get-Group $i 50
        $usings = ""
        $body = "x + $i"
        if ($i -ge 2) {
            $a, $b = Get-Lower $i
            $usings = (@((Get-Group $a 50), (Get-Group $b 50)) | Where-Object { $_ -ne $space } | Sort-Object -Unique | ForEach-Object { "using App.N{0:d3};`n" -f $_ }) -join ""
            if ($usings) { $usings += "`n" }
            $body = "new C$a().Total(x) + new C$b().Total(x) + $i"
        }
        Write-Source ("$Dir\src\App\N{0:d3}\C{1:d5}.cs" -f $space, $i) ("${usings}namespace App.N{0:d3};`n`npublic class C$i`n{{`n    public int Total(int x) => $body;`n}}`n" -f $space)
    }
    for ($t = 0; $t * 4 -lt $N; $t++) {
        $k = $t * 4
        Write-Source ("$Dir\tests\App.Tests\C{0:d5}Tests.cs" -f $k) ("using App.N{0:d3};`nusing Xunit;`n`nnamespace App.Tests;`n`npublic class C${k}Tests`n{{`n    [Fact]`n    public void Totals() => Assert.True(new C$k().Total(1) > 0);`n}}`n" -f (Get-Group $k 50))
    }
    @{
        Sources = @(Get-Picks $N | ForEach-Object { "src/App/N{0:d3}/C{1:d5}.cs" -f (Get-Group $_ 50), $_ })
        Comment = "//"
        Append  = "`npublic class Extra`n{`n    public int Total(int x) => x + 1;`n}`n"
    }
}

function New-Java([string]$Dir, [int]$N) {
    Write-Source "$Dir\build.gradle" "plugins {`n    id 'java'`n}`n`ndependencies {`n    testImplementation 'org.junit.jupiter:junit-jupiter:5.10.0'`n}`n"
    Write-Source "$Dir\settings.gradle" "rootProject.name = 'scale'`n"
    for ($i = 0; $i -lt $N; $i++) {
        $p = Get-Group $i 50
        $imports = ""
        $body = "x + $i"
        if ($i -ge 2) {
            $a, $b = Get-Lower $i
            $imports = (@($a, $b) | Where-Object { (Get-Group $_ 50) -ne $p } | ForEach-Object { "import com.scale.p{0:d3}.C{1:d5};`n" -f (Get-Group $_ 50), $_ }) -join ""
            if ($imports) { $imports += "`n" }
            $body = ("new C{0:d5}().total(x) + new C{1:d5}().total(x) + {2}" -f $a, $b, $i)
        }
        Write-Source ("$Dir\src\main\java\com\scale\p{0:d3}\C{1:d5}.java" -f $p, $i) ("package com.scale.p{0:d3};`n`n${imports}public class C{1:d5} {{`n    public int total(int x) {{`n        return $body;`n    }}`n}}`n" -f $p, $i)
        if ($i % 4 -eq 0) {
            Write-Source ("$Dir\src\test\java\com\scale\p{0:d3}\C{1:d5}Test.java" -f $p, $i) ("package com.scale.p{0:d3};`n`nimport static org.junit.jupiter.api.Assertions.assertTrue;`n`nimport org.junit.jupiter.api.Test;`n`nclass C{1:d5}Test {{`n    @Test`n    void totals() {{`n        assertTrue(new C{1:d5}().total(1) > 0);`n    }}`n}}`n" -f $p, $i)
        }
    }
    @{
        Sources = @(Get-Picks $N | ForEach-Object { "src/main/java/com/scale/p{0:d3}/C{1:d5}.java" -f (Get-Group $_ 50), $_ })
        Comment = "//"
        Append  = "`nclass Extra {`n    int total(int x) {`n        return x + 1;`n    }`n}`n"
    }
}

function New-Kotlin([string]$Dir, [int]$N) {
    Write-Source "$Dir\build.gradle.kts" "plugins {`n    kotlin(`"jvm`") version `"2.0.0`"`n}`n`ndependencies {`n    testImplementation(kotlin(`"test`"))`n}`n"
    Write-Source "$Dir\settings.gradle.kts" "rootProject.name = `"scale`"`n"
    $class = { param($k) "C{0:d5}" -f $k }
    $package = { param($k) "p{0:d3}" -f (Get-Group $k 50) }
    for ($i = 0; $i -lt $N; $i++) {
        $own = & $package $i
        $name = & $class $i
        $imports = ""
        $body = "x + $i"
        if ($i -ge 2) {
            $a, $b = Get-Lower $i
            $imports = (@($a, $b) | Where-Object { (& $package $_) -ne $own } | ForEach-Object { "import com.scale.$(& $package $_).$(& $class $_)`n" }) -join ""
            if ($imports) { $imports += "`n" }
            $body = "$(& $class $a)().total(x) + $(& $class $b)().total(x) + $i"
        }
        Write-Source "$Dir\src\main\kotlin\com\scale\$own\$name.kt" "package com.scale.$own`n`n${imports}class $name {`n    fun total(x: Int): Int {`n        return $body`n    }`n}`n"
        if ($i % 4 -eq 0) {
            Write-Source "$Dir\src\test\kotlin\com\scale\$own\${name}Test.kt" "package com.scale.$own`n`nimport kotlin.test.Test`nimport kotlin.test.assertTrue`n`nclass ${name}Test {`n    @Test`n    fun totals() {`n        assertTrue($name().total(1) > 0)`n    }`n}`n"
        }
    }
    @{
        Sources = @(Get-Picks $N | ForEach-Object { "src/main/kotlin/com/scale/$(& $package $_)/$(& $class $_).kt" })
        Comment = "//"
        Append  = "`nclass Extra {`n    fun total(x: Int): Int {`n        return x + 1`n    }`n}`n"
    }
}

function New-Cpp([string]$Dir, [int]$N) {
    $pairs = [int][math]::Ceiling($N / 2)
    $path = { param($k) "d{0:d3}/c{1:d5}" -f (Get-Group $k 50), $k }
    for ($i = 0; $i -lt $pairs; $i++) {
        $includes = ""
        $locals = ""
        $body = "x + $i"
        if ($i -ge 2) {
            $a, $b = Get-Lower $i
            $includes = "#include `"../$(& $path $a).hpp`"`n#include `"../$(& $path $b).hpp`"`n"
            $locals = "    C$a first;`n    C$b second;`n"
            $body = "first.total(x) + second.total(x) + $i"
        }
        $rel = (& $path $i).Replace('/', '\')
        Write-Source "$Dir\include\$rel.hpp" "#ifndef SCALE_C${i}`n#define SCALE_C${i}`n${includes}`nnamespace scale {`n`nclass C$i {`npublic:`n    int total(int x) const;`n};`n`n}`n`n#endif`n"
        Write-Source "$Dir\src\$rel.cpp" "#include `"../../include/$(& $path $i).hpp`"`n`nnamespace scale {`n`nint C${i}::total(int x) const {`n${locals}    return $body;`n}`n`n}`n"
    }
    for ($t = 0; $t * 4 -lt $pairs; $t++) {
        $k = $t * 4
        Write-Source ("$Dir\tests\test_{0:d5}.cpp" -f $t) "#include `"../include/$(& $path $k).hpp`"`n`nint main() {`n    scale::C$k subject;`n    return subject.total(1) > 0 ? 0 : 1;`n}`n"
    }
    @{
        Sources = @(Get-Picks $pairs | ForEach-Object { "src/$(& $path $_).cpp" })
        Comment = "//"
        Append  = "`nint extra(int x) {`n    return x + 1;`n}`n"
    }
}

function New-TsNames([string]$Dir, [int]$N) {
    Write-Source "$Dir\package.json" "{ `"name`": `"scale`", `"version`": `"1.0.0`", `"private`": true }`n"
    Write-Source "$Dir\tsconfig.json" "{ `"compilerOptions`": { `"target`": `"es2020`", `"module`": `"commonjs`", `"strict`": true } }`n"
    for ($i = 0; $i -lt $N; $i++) {
        $imports = ""
        $body = "  return $i;"
        if ($i -ge 2) {
            $a, $b = Get-Lower $i
            $imports = "import { handle as handle$a } from `"../$(Get-TsPath $a)`";`nimport { Service as Service$b } from `"../$(Get-TsPath $b)`";`n`n"
            $body = "  return handle$a(x) + new Service$b().run(x) + $i;"
        }
        Write-Source "$Dir\src\$((Get-TsPath $i).Replace('/', '\')).ts" "${imports}export function handle(x: number): number {`n$body`n}`n`nexport class Service {`n  run(x: number): number {`n    return handle(x);`n  }`n}`n"
    }
    for ($t = 0; $t * 4 -lt $N; $t++) {
        $k = $t * 4
        Write-Source ("$Dir\tests\t{0:d5}.test.ts" -f $t) "import { handle } from `"../src/$(Get-TsPath $k)`";`n`ndescribe(`"t$t`", () => {`n  it(`"calls handle`", () => {`n    expect(handle(1)).toBeGreaterThan(0);`n  });`n});`n"
    }
    @{
        Sources = @(Get-Picks $N | ForEach-Object { "src/$(Get-TsPath $_).ts" })
        Comment = "//"
        Append  = "`nexport function extra(x: number): number {`n  return x + 1;`n}`n"
    }
}

function New-PythonNames([string]$Dir, [int]$N) {
    Write-Source "$Dir\pyproject.toml" "[project]`nname = `"scale`"`nversion = `"0.1.0`"`n"
    Write-Source "$Dir\scale\__init__.py" ""
    $groups = [int][math]::Ceiling($N / 50)
    for ($g = 0; $g -lt $groups; $g++) {
        Write-Source ("$Dir\scale\s{0:d3}\__init__.py" -f $g) ""
    }
    for ($i = 0; $i -lt $N; $i++) {
        $imports = ""
        $body = "    return $i"
        if ($i -ge 2) {
            $a, $b = Get-Lower $i
            $imports = ("from scale.s{0:d3} import m{1:d5}`nfrom ..s{2:d3} import m{3:d5}`n`n`n" -f (Get-Group $a 50), $a, (Get-Group $b 50), $b)
            $body = ("    return m{0:d5}.handle(x) + m{1:d5}.Service().run(x) + {2}" -f $a, $b, $i)
        }
        Write-Source ("$Dir\scale\s{0:d3}\m{1:d5}.py" -f (Get-Group $i 50), $i) "${imports}def handle(x):`n$body`n`n`nclass Service:`n    def run(self, x):`n        return handle(x)`n"
    }
    for ($t = 0; $t * 4 -lt $N; $t++) {
        $k = $t * 4
        Write-Source ("$Dir\tests\test_t{0:d5}.py" -f $t) ("from scale.s{0:d3} import m{1:d5}`n`n`ndef test_handle():`n    assert m{1:d5}.handle(1) > 0`n" -f (Get-Group $k 50), $k)
    }
    @{
        Sources = @(Get-Picks $N | ForEach-Object { "scale/s{0:d3}/m{1:d5}.py" -f (Get-Group $_ 50), $_ })
        Comment = "#"
        Append  = "`n`ndef extra(x):`n    return x + 1`n"
    }
}

$shapes = [ordered]@{
    "ts-barrel"  = @{ About = "TypeScript: every file imports two lower ones, src/index.ts re-exports all, a quarter as many tests import the barrel"; Build = { param($d, $n) New-TypeScript $d $n "barrel" } }
    "ts-plain"   = @{ About = "TypeScript: the same files without a barrel, each test imports one module"; Build = { param($d, $n) New-TypeScript $d $n "plain" } }
    "ts-chain"   = @{ About = "TypeScript: each file imports the one before it, a chain as long as the repository"; Build = { param($d, $n) New-TypeScript $d $n "chain" } }
    "ts-dense"   = @{ About = "TypeScript: files of 150 functions that call each other (the size counts functions)"; Build = { param($d, $n) New-TsDense $d $n } }
    "ts-monorepo" = @{ About = "TypeScript: packages of 10 files and a test, each package imports the one before it"; Build = { param($d, $n) New-TsMonorepo $d $n } }
    "rust"       = @{ About = "Rust workspace: crates of 100 modules re-exported with pub use, a test module in each file, 10 files in tests/ per crate"; Build = { param($d, $n) New-RustWorkspace $d $n } }
    "rust-unit-files" = @{ About = "Rust workspace: the same crates with a root file the manifest names, and tests in files beside every fourth module instead of tests/"; Build = { param($d, $n) New-RustWorkspace $d $n -UnitFiles } }
    "python"     = @{ About = "Python: packages of 50 modules, each __init__ re-exports its modules, pytest files import from the top package"; Build = { param($d, $n) New-PythonPackage $d $n } }
    "go-pkgs"    = @{ About = "Go: packages of 40 files, a _test.go file for every fourth"; Build = { param($d, $n) New-Go $d $n 40 } }
    "go-flat"    = @{ About = "Go: one package that holds every file and every test"; Build = { param($d, $n) New-Go $d $n 1000000 } }
    "c-headers"  = @{ About = "C: each header includes two lower ones, a source file per header, a test for every fourth"; Build = { param($d, $n) New-CHeaders $d $n } }
    "c-umbrella" = @{ About = "C: one header includes all the others and every source file includes it"; Build = { param($d, $n) New-CHeaders $d $n -Umbrella } }
    "csharp"     = @{ About = "C#: a project of classes in namespaces of 50 and a test project that refers to it"; Build = { param($d, $n) New-CSharp $d $n } }
    "java"       = @{ About = "Java: packages of 50 classes, a JUnit test for every fourth"; Build = { param($d, $n) New-Java $d $n } }
    "kotlin"     = @{ About = "Kotlin: packages of 50 classes, a test for every fourth"; Build = { param($d, $n) New-Kotlin $d $n } }
    "cpp"        = @{ About = "C++: a class per header with a method of one name, a source file per class, a test for every fourth"; Build = { param($d, $n) New-Cpp $d $n } }
    "c-foreign"  = @{ About = "C: as c-headers, and each source file also calls a function of a header it does not include"; Build = { param($d, $n) New-CHeaders $d $n -Foreign } }
    "ts-names"   = @{ About = "TypeScript: every file exports a function and a class of the same two names, imported under other names"; Build = { param($d, $n) New-TsNames $d $n } }
    "python-names" = @{ About = "Python: every module defines a function and a class of the same two names, called through the module"; Build = { param($d, $n) New-PythonNames $d $n } }
    "go-methods" = @{ About = "Go: packages of 40 files, each a type with a method of one name"; Build = { param($d, $n) New-Go $d $n 40 -Methods } }
}

if ($List) {
    $shapes.GetEnumerator() | ForEach-Object { "{0,-12} {1}" -f $_.Key, $_.Value.About }
    return
}

# ---------------------------------------------------------------- set-up
if (-not $Exe) { $Exe = Join-Path $repo "target\release\codelore.exe" }
if (-not (Test-Path $Exe)) { throw "no program at ${Exe}: build it with 'cargo build --release -p codelore', or pass -Exe" }
$Exe = (Resolve-Path $Exe).Path
# `pwsh -File` hands a list over as one text, "a,b": split it here.
$wanted = if ($Shape) { @($Shape | ForEach-Object { $_ -split "," } | ForEach-Object { $_.Trim() } | Where-Object { $_ }) } else { @($shapes.Keys) }
foreach ($name in $wanted) { if (-not $shapes.Contains($name)) { throw "no shape '$name'; -List prints them" } }
[int[]]$sizeList = @($Sizes | ForEach-Object { $_ -split "," } | ForEach-Object { $_.Trim() } | Where-Object { $_ } | ForEach-Object { [int]$_ } | Sort-Object)
if ($sizeList.Count -lt 2) { throw "growth needs two sizes or more" }

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class SyncScaleMemory
{
    [StructLayout(LayoutKind.Sequential)]
    struct Counters
    {
        public uint Size;
        public uint PageFaultCount;
        public UIntPtr PeakWorkingSetSize;
        public UIntPtr WorkingSetSize;
        public UIntPtr QuotaPeakPagedPoolUsage;
        public UIntPtr QuotaPagedPoolUsage;
        public UIntPtr QuotaPeakNonPagedPoolUsage;
        public UIntPtr QuotaNonPagedPoolUsage;
        public UIntPtr PagefileUsage;
        public UIntPtr PeakPagefileUsage;
    }

    [DllImport("psapi.dll", SetLastError = true)]
    static extern bool GetProcessMemoryInfo(IntPtr process, out Counters counters, uint size);

    // The higher of the peak working set and the peak commit of a process, in bytes; -1 when
    // Windows did not say. It answers for a process that has ended while its handle is open.
    public static long Peak(IntPtr process)
    {
        Counters counters;
        if (!GetProcessMemoryInfo(process, out counters, (uint)Marshal.SizeOf(typeof(Counters)))) return -1;
        return (long)Math.Max(counters.PeakWorkingSetSize.ToUInt64(), counters.PeakPagefileUsage.ToUInt64());
    }
}
'@

$root = Join-Path $Work "cl-sync-scale"

function Remove-Tree([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path)) { return }
    # git writes its objects read-only, and a read-only file stops the delete.
    # A run that was stopped may still be ending in there: a file can vanish under the walk, or
    # be held for a moment. Try a few times before giving up.
    for ($try = 1; ; $try++) {
        try {
            foreach ($file in [IO.Directory]::EnumerateFiles($Path, "*", [IO.SearchOption]::AllDirectories)) {
                try {
                    $attributes = [IO.File]::GetAttributes($file)
                    if ($attributes -band [IO.FileAttributes]::ReadOnly) { [IO.File]::SetAttributes($file, [IO.FileAttributes]::Normal) }
                } catch [IO.IOException] { }
            }
            [IO.Directory]::Delete($Path, $true)
            return
        } catch {
            if ($try -ge 5 -or -not (Test-Path -LiteralPath $Path)) { if (Test-Path -LiteralPath $Path) { throw }; return }
            Start-Sleep -Seconds 2
        }
    }
}

Remove-Tree $root
[void][IO.Directory]::CreateDirectory("$root\data")
[void][IO.Directory]::CreateDirectory("$root\appdata")
[void][IO.Directory]::CreateDirectory("$root\localappdata")

# Runs the program in `$Dir` and returns its exit code, times, peak memory and output.
function Invoke-Measured([string]$Dir, [string[]]$Arguments) {
    $start = [System.Diagnostics.ProcessStartInfo]::new($Exe)
    foreach ($argument in $Arguments) { $start.ArgumentList.Add($argument) }
    $start.WorkingDirectory = $Dir
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.Environment["CODELORE_DATA_DIR"] = "$root\data"
    $start.Environment["APPDATA"] = "$root\appdata"
    $start.Environment["LOCALAPPDATA"] = "$root\localappdata"
    $start.Environment["CODELORE_LOG"] = "info"
    [void]$start.Environment.Remove("SENTRY_DSN")
    [void]$start.Environment.Remove("CODELORE_LOG_DIR")
    foreach ($twin in "CODEWIKI_DATA_DIR", "CODEWIKI_LOG", "CODEWIKI_LOG_DIR") { [void]$start.Environment.Remove($twin) }
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $process = [System.Diagnostics.Process]::Start($start)
    $handle = $process.Handle
    $said = $process.StandardOutput.ReadToEndAsync()
    $logged = $process.StandardError.ReadToEndAsync()
    $process.WaitForExit()
    $wall = $clock.Elapsed.TotalSeconds
    $peak = [SyncScaleMemory]::Peak($handle)
    $result = [pscustomobject]@{
        Exit    = $process.ExitCode
        User    = [math]::Round($process.UserProcessorTime.TotalSeconds, 2)
        Cpu     = [math]::Round($process.TotalProcessorTime.TotalSeconds, 2)
        Wall    = [math]::Round($wall, 1)
        Mb      = if ($peak -lt 0) { -1 } else { [int]($peak / 1MB) }
        Output  = $said.Result
        Log     = $logged.Result
    }
    $process.Dispose()
    $result
}

function Invoke-Git([string]$Dir, [string[]]$Arguments) {
    & git -C $Dir -c core.autocrlf=false -c user.name=sweep -c user.email=sweep@example.invalid -c commit.gpgsign=false @Arguments 2>&1 | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "git $($Arguments -join ' ') failed in $Dir" }
}

$version = (Invoke-Measured $root @("--version")).Output.Trim()
$steps = @("init", "update", "changed", "tests", "impacted", "check")
$stageNames = @("build files", "parsing", "linking imports", "resolving names", "graph", "storing", "search text", "search by meaning",
    "git history", "planning notes", "naming notes", "rendering notes", "writing notes", "indexing notes")
$rows = [System.Collections.Generic.List[object]]::new()
$failures = [System.Collections.Generic.List[string]]::new()
$whole = [System.Diagnostics.Stopwatch]::StartNew()

# Generates the shape `$Name` at `$Size`, runs the commands on it and returns what was measured.
function Measure-Fixture([string]$Name, [int]$Size) {
    $dir = Join-Path $root "$Name-$Size"
    Remove-Tree $dir
    $made.Clear()
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $fixture = & $shapes[$Name].Build $dir $Size
    $files = @([IO.Directory]::EnumerateFiles($dir, "*", [IO.SearchOption]::AllDirectories)).Count
    if (-not $NoGit) {
        Invoke-Git $dir @("init", "-q")
        Invoke-Git $dir @("add", "-A")
        Invoke-Git $dir @("commit", "-q", "-m", "add the fixture")
        for ($c = 0; $c -lt 3; $c++) {
            foreach ($source in $fixture.Sources[($c * 2)..($c * 2 + 1)]) {
                [IO.File]::AppendAllText((Join-Path $dir $source), "$($fixture.Comment) change $c`n", $plain)
            }
            Invoke-Git $dir @("commit", "-q", "-a", "-m", "change $c")
        }
    }
    $written = [math]::Round($clock.Elapsed.TotalSeconds, 1)
    $first = $fixture.Sources[0]
    $row = [ordered]@{ Shape = $Name; Size = $Size; Files = $files; Notes = 0; Symbols = $null; Stages = $null; Problems = @() }
    $runs = [ordered]@{}
    $runs.init = Invoke-Measured $dir @("init")
    $runs.update = Invoke-Measured $dir @("update")
    [IO.File]::AppendAllText((Join-Path $dir $first), $fixture.Append, $plain)
    $runs.changed = Invoke-Measured $dir @("update")
    $runs.tests = Invoke-Measured $dir @("tests")
    $runs.impacted = Invoke-Measured $dir @("impacted-tests", $first)
    $runs.check = Invoke-Measured $dir @("check", "--fail-on", "never", "--output", "$root\check-$Name-$Size.txt")
    $problems = @()
    foreach ($step in $steps) {
        $run = $runs[$step]
        $row[$step] = $run
        if ($run.Exit -ne 0) {
            $problems += "$Name at ${Size}: '$step' ended with exit $($run.Exit): $(($run.Log.Trim() -split "`n" | Select-Object -Last 1))"
        }
        if ($run.Mb -lt 0) { $problems += "$Name at ${Size}: the peak memory of '$step' was not read" }
    }
    $notes = Join-Path $dir "obsidian"
    if (Test-Path $notes) { $row.Notes = @([IO.Directory]::EnumerateFiles($notes, "*.md", [IO.SearchOption]::AllDirectories)).Count }
    if ($row.Notes -eq 0) { $problems += "$Name at ${Size}: the sync wrote no notes" }
    # The stages of a sync, in milliseconds by the wall clock, from the program's own log
    # lines. Reading and indexing come from the update with nothing changed: the first sync
    # reads freshly written files and waits on the antivirus. The notes come from the first
    # sync, the only one that writes them all. A program older than these lines gives none.
    $stages = [ordered]@{}
    $read = $runs.update.Log
    if ($read -match '(\d+) ms on the build files, (\d+) ms parsing, (\d+) ms linking imports, (\d+) ms resolving names') {
        $stages["build files"] = [int]$Matches[1]; $stages["parsing"] = [int]$Matches[2]
        $stages["linking imports"] = [int]$Matches[3]; $stages["resolving names"] = [int]$Matches[4]
    }
    if ($read -match "(\d+) ms on the graph, (\d+) ms storing, (\d+) ms on the search text, (\d+) ms on the search by meaning, (\d+) ms on git's history") {
        $stages["graph"] = [int]$Matches[1]; $stages["storing"] = [int]$Matches[2]; $stages["search text"] = [int]$Matches[3]
        $stages["search by meaning"] = [int]$Matches[4]; $stages["git history"] = [int]$Matches[5]
    }
    $wrote = $runs.init.Log
    if ($wrote -match 'took (\d+) ms to plan, (\d+) ms to name, (\d+) ms to render and (\d+) ms to write') {
        $stages["planning notes"] = [int]$Matches[1]; $stages["naming notes"] = [int]$Matches[2]
        $stages["rendering notes"] = [int]$Matches[3]; $stages["writing notes"] = [int]$Matches[4]
    }
    if ($wrote -match 'indexed \d+ notes of .* in (\d+) ms') { $stages["indexing notes"] = [int]$Matches[1] }
    $row.Stages = $stages
    $row.Symbols = if ($read -match 'indexed \d+ files and (\d+) symbols') { [int]$Matches[1] } else { $null }
    $scans = @($wrote -split "`n" | Where-Object { $_ -match 'scanned \d+ files in' }).Count
    if ($scans -gt 1) { $problems += "$Name at ${Size}: the first sync scanned the repository $scans times" }
    $row.Problems = $problems
    Write-Host ("{0,-12} {1,6}: {2} files written in {3} s, {4} notes; init {5} s {6} MB, update {7} s {8} MB, changed {9} s {10} MB, tests {11} s, impacted {12} s, check {13} s" -f `
        $Name, $Size, $files, $written, $row.Notes, $runs.init.User, $runs.init.Mb, $runs.update.User, $runs.update.Mb, $runs.changed.User, $runs.changed.Mb, $runs.tests.User, $runs.impacted.User, $runs.check.User)
    if (-not $Keep) { Remove-Tree $dir }
    [pscustomobject]$row
}

# Two measurements of one fixture as one: the lower value of each measure. Other work on the
# machine only ever adds to a time, so the lower one is nearer to what the program needs.
function Join-Rows($One, $Other) {
    $row = [ordered]@{ Shape = $One.Shape; Size = $One.Size; Files = $One.Files; Notes = $Other.Notes; Symbols = $Other.Symbols; Stages = [ordered]@{}; Problems = $Other.Problems }
    foreach ($step in $steps) {
        $a = $One.$step
        $b = $Other.$step
        $row[$step] = [pscustomobject]@{
            Exit = $b.Exit
            User = [math]::Min($a.User, $b.User)
            Cpu  = [math]::Min($a.Cpu, $b.Cpu)
            Wall = [math]::Min($a.Wall, $b.Wall)
            Mb   = [math]::Min($a.Mb, $b.Mb)
        }
    }
    foreach ($stage in $Other.Stages.Keys) {
        $row.Stages[$stage] = if ($One.Stages.Contains($stage)) { [math]::Min($One.Stages[$stage], $Other.Stages[$stage]) } else { $Other.Stages[$stage] }
    }
    [pscustomobject]$row
}

# The growth of a measure for a doubling of the size, between two sizes that need not be a
# doubling apart: 2 is in step with the repository, 4 is its square.
function Get-Growth([double]$Small, [double]$Big, [int]$SmallSize, [int]$BigSize) {
    if ($Small -le 0 -or $Big -le 0) { return $null }
    $order = [math]::Log($Big / $Small) / [math]::Log($BigSize / $SmallSize)
    [math]::Round([math]::Pow(2, $order), 1)
}

# Judges the rows of one shape, smallest size first: its line of the growth table, its line of
# the stage table, and what is over the limit. A stage that grows with the square can hide in
# a total that does not, so each stage is judged as well.
function Get-Verdict([object[]]$Mine) {
    $name = $Mine[0].Shape
    $findings = @()
    $line = [ordered]@{ Shape = $name }
    $stageLine = [ordered]@{ Shape = $name }
    $columns = @(foreach ($step in $steps) {
            @{ Title = "$step User"; Unit = "s of processor time"; Floor = $MinSeconds; What = "'$step'"; Read = { param($row) $row.$step.User }.GetNewClosure(); Stage = $false }
            @{ Title = "$step Mb"; Unit = "MB"; Floor = $MinMb; What = "'$step'"; Read = { param($row) $row.$step.Mb }.GetNewClosure(); Stage = $false }
        }
        foreach ($stage in $stageNames) {
            @{ Title = $stage; Unit = "ms"; Floor = $MinStageMs; What = "the stage '$stage'"; Read = { param($row) if ($row.Stages.Contains($stage)) { $row.Stages[$stage] } else { 0 } }.GetNewClosure(); Stage = $true }
        })
    foreach ($column in $columns) {
        $worst = $null
        $judged = $false
        for ($k = 1; $k -lt $Mine.Count; $k++) {
            $small = & $column.Read $Mine[$k - 1]
            $big = & $column.Read $Mine[$k]
            $rate = Get-Growth $small $big $Mine[$k - 1].Size $Mine[$k].Size
            if ($null -eq $rate) { continue }
            $counts = $big -ge $column.Floor
            if ($counts -and $rate -gt $MaxGrowth) {
                $findings += "${name}: $($column.What) grows $rate times for a doubling ($small to $big $($column.Unit) from $($Mine[$k - 1].Size) to $($Mine[$k].Size))"
            }
            if ($null -eq $worst -or ($counts -and -not $judged) -or ($counts -eq $judged -and $rate -gt $worst)) {
                $worst = $rate
                $judged = $counts
            }
        }
        $cell = if ($null -eq $worst) { "-" } elseif (-not $judged) { "($worst)" } elseif ($worst -gt $MaxGrowth) { "**$worst**" } else { "$worst" }
        if ($column.Stage) { $stageLine[$column.Title] = $cell } else { $line[$column.Title] = $cell }
    }
    @{ Line = [pscustomobject]$line; StageLine = [pscustomobject]$stageLine; Findings = $findings }
}

$growth = [System.Collections.Generic.List[object]]::new()
$stageGrowth = [System.Collections.Generic.List[object]]::new()
foreach ($name in $wanted) {
    $mine = @(foreach ($size in $sizeList) { Measure-Fixture $name $size })
    $verdict = Get-Verdict $mine
    for ($try = 0; $try -lt $Retries -and $verdict.Findings.Count -gt 0; $try++) {
        Write-Host "${name}: over the limit; measuring it again, the lower value of each measure counts"
        $again = @(foreach ($size in $sizeList) { Measure-Fixture $name $size })
        $mine = @(for ($k = 0; $k -lt $mine.Count; $k++) { Join-Rows $mine[$k] $again[$k] })
        $verdict = Get-Verdict $mine
    }
    foreach ($row in $mine) {
        $rows.Add($row)
        foreach ($problem in $row.Problems) { $failures.Add($problem) }
    }
    foreach ($finding in $verdict.Findings) { $failures.Add($finding) }
    $growth.Add($verdict.Line)
    $stageGrowth.Add($verdict.StageLine)
}
$stageNames = @($stageNames | Where-Object { $stage = $_; @($rows | Where-Object { $_.Stages.Contains($stage) }).Count -gt 0 })

# ---------------------------------------------------------------- report
$text = [System.Text.StringBuilder]::new()
$say = { param($line) [void]$text.AppendLine($line) }
& $say "# Sync scale sweep"
& $say ""
& $say "- Program: ``$Exe`` ($version)"
& $say "- Sizes: $($sizeList -join ', '); limit: $MaxGrowth times for a doubling; judged from $MinSeconds s and $MinMb MB"
& $say "- Ran $(Get-Date -Format 'yyyy-MM-dd HH:mm') in $([math]::Round($whole.Elapsed.TotalMinutes, 1)) minutes"
& $say ""
if ($failures.Count -eq 0) {
    & $say "**Pass.** No measure grows faster than the limit, and every command ended with exit 0."
} else {
    & $say "**Fail.**"
    & $say ""
    foreach ($failure in $failures) { & $say "- $failure" }
}
& $say ""
& $say "## Growth for a doubling of the size"
& $say ""
& $say "The largest step between two sizes. 2 is in step with the repository, 4 is its square. In brackets: too small to judge. Bold: over the limit."
& $say ""
& $say "| Shape | init time | init memory | update time | update memory | changed time | changed memory | tests time | tests memory | impacted time | impacted memory | check time | check memory |"
& $say "|---|---|---|---|---|---|---|---|---|---|---|---|---|"
foreach ($line in $growth) {
    & $say ("| " + (@($line.PSObject.Properties | ForEach-Object { $_.Value }) -join " | ") + " |")
}
& $say ""
& $say "## Measurements"
& $say ""
& $say "Processor time in user mode (s) and peak memory (MB) of each command."
& $say ""
& $say "| Shape | Size | Files | Notes | init | update | changed | tests | impacted | check |"
& $say "|---|---|---|---|---|---|---|---|---|---|"
foreach ($row in $rows) {
    $cells = foreach ($step in $steps) { "$($row.$step.User) s, $($row.$step.Mb) MB" }
    & $say "| $($row.Shape) | $($row.Size) | $($row.Files) | $($row.Notes) | $($cells -join ' | ') |"
}
& $say ""
if ($stageNames.Count -gt 0) {
    & $say "## Growth of each stage for a doubling of the size"
    & $say ""
    & $say "From the program's own log lines. Judged from $MinStageMs ms at the larger size."
    & $say ""
    & $say "| Shape | $($stageNames -join ' | ') |"
    & $say "|---|$('---|' * $stageNames.Count)"
    foreach ($line in $stageGrowth) {
        $cells = foreach ($stage in $stageNames) { $line.$stage }
        & $say "| $($line.Shape) | $($cells -join ' | ') |"
    }
    & $say ""
    & $say "## Stages"
    & $say ""
    & $say "Milliseconds by the wall clock. Reading and indexing are those of the update with nothing changed (the first sync reads freshly written files and waits on the antivirus); the notes are those of the first sync."
    & $say ""
    & $say "| Shape | Size | Symbols | $($stageNames -join ' | ') |"
    & $say "|---|---|---|$('---|' * $stageNames.Count)"
    foreach ($row in $rows) {
        $cells = foreach ($stage in $stageNames) { if ($row.Stages.Contains($stage)) { $row.Stages[$stage] } else { "-" } }
        & $say "| $($row.Shape) | $($row.Size) | $($row.Symbols) | $($cells -join ' | ') |"
    }
    & $say ""
}
& $say "## Shapes"
& $say ""
foreach ($name in $wanted) { & $say "- ``$name``: $($shapes[$name].About)" }

if (-not $Keep) { Remove-Tree $root }
if ($Report) {
    $target = if ([IO.Path]::IsPathRooted($Report)) { $Report } else { Join-Path (Get-Location) $Report }
    [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($target))
    [IO.File]::WriteAllText($target, $text.ToString(), $plain)
    Write-Host "report: $target"
} else {
    Write-Host ""
    Write-Host $text.ToString()
}
if ($failures.Count -gt 0) {
    Write-Host "FAIL: $($failures.Count) finding(s)"
    $failures | ForEach-Object { Write-Host "  $_" }
    exit 1
}
Write-Host "PASS"
exit 0
