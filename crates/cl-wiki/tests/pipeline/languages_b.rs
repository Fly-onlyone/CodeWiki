use super::*;

fn the_csharp_home_and_a_partial_class(vault: &Path) {
    let home = read(vault, "_HOME.md");
    assert!(
        home.contains(
            "**ledger** is a C# codebase of 3 projects and 6 source files.",
            "{home}"
        ),
        "{home}"
    );
    assert!(
        home.contains("C# project `Ledger` with 1 module.")
            || home.contains("Double-entry bookkeeping."),
        "{home}"
    );

    // A partial class is one type, with the comment of the part that has one.
    let account = read(vault, "01-Core/ledger/Account.md");
    assert!(
        account.contains("> A place where money is kept.")
            && account.contains("`public partial class Account : INamed`")
            && account.contains("`public decimal Total()`"),
        "{account}"
    );
    assert_eq!(account.matches("# Account\n").count(), 1);
}

fn the_csharp_project_its_package_and_its_pattern(vault: &Path) {
    // The project's description, its package with the version it asked for
    // and the version the lock file pins, and its test project told apart.
    let ledger = read(vault, "01-Core/ledger/Ledger.md");
    assert!(ledger.contains("> Double-entry bookkeeping."), "{ledger}");
    assert!(
        ledger.contains("- `src/Ledger/Ledger.csproj` — C# project")
            && ledger.contains("- `Directory.Packages.props` — central NuGet package versions"),
        "{ledger}"
    );
    let tests = read(vault, "01-Core/ledger-tests/Ledger.Tests.md");
    assert!(
        tests.contains("> C# test project `Ledger.Tests` with"),
        "{tests}"
    );
    let serilog = read(vault, "03-Integrations/Serilog.md");
    assert!(
        serilog.contains("version `4.2.0`, locked `4.2.1`")
            && serilog.contains("`src/Ledger/Ledger.csproj`"),
        "{serilog}"
    );
    assert!(serilog.contains("imported by 2 source files"), "{serilog}");

    // The pattern stub is C#, an interface member made public.
    let pattern = read(vault, "04-Patterns/Implementing INamed Pattern.md");
    assert!(
        pattern.contains(
            "```csharp\nclass NewType : INamed {\n    public string Name() {\n        throw new NotImplementedException();\n    }\n}\n```"
        ),
        "{pattern}"
    );
}

fn the_csharp_commands_and_the_flow(vault: &Path, meta: &VaultMeta) {
    // The commands of the solution, and the entry that runs.
    let ops = read(vault, "05-Operations/Build and Test.md");
    assert!(
        ops.contains("- `Ledger.slnx` — solution")
            && ops.contains("- `global.json` — .NET SDK version")
            && ops.contains("- `src/Ledger/Ledger.csproj` — C# project"),
        "{ops}"
    );
    assert!(
        ops.contains(
            "```sh\ndotnet build Ledger.slnx\ndotnet test Ledger.slnx\ndotnet run --project src/Ledger.Cli/Ledger.Cli.csproj\n```"
        ),
        "{ops}"
    );
    assert!(
        ops.contains("[[Ledger.Cli]] — runs from `Program.Main`"),
        "{ops}"
    );

    // Code of a test project has no note of its own.
    assert!(
        !meta
            .notes
            .contains_key("type:Acme::Ledger::Tests::AccountTests")
    );
    let flow = read(vault, "00-Architecture/Package Dependency Flow.md");
    assert!(
        flow.contains("Rust crates and C# projects declare their dependencies"),
        "{flow}"
    );
}

#[test]
fn a_csharp_solution_gets_a_full_vault() {
    let (_dir, root) = named_repo(
        "ledger",
        &[
            ("Ledger.slnx", "<Solution />\n"),
            (
                "global.json",
                "{ \"sdk\": { \"version\": \"10.0.100\" } }\n",
            ),
            (
                "Directory.Packages.props",
                "<Project><ItemGroup>\n  <PackageVersion Include=\"Serilog\" Version=\"4.2.0\" />\n  <PackageVersion Include=\"xunit.v3\" Version=\"3.2.2\" />\n  <PackageVersion Include=\"Microsoft.NET.Test.Sdk\" Version=\"18.0.0\" />\n</ItemGroup></Project>\n",
            ),
            (
                "src/Ledger/Ledger.csproj",
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup><Description>Double-entry bookkeeping.</Description></PropertyGroup>\n  <ItemGroup><PackageReference Include=\"Serilog\" /></ItemGroup>\n</Project>\n",
            ),
            (
                "src/Ledger/packages.lock.json",
                "{\"version\": 2, \"dependencies\": {\"net10.0\": {\"Serilog\": {\"type\": \"Direct\", \"resolved\": \"4.2.1\"}}}}\n",
            ),
            (
                "src/Ledger/Accounts/INamed.cs",
                "namespace Acme.Ledger.Accounts;\n\n/// <summary>Anything with a display name.</summary>\npublic interface INamed\n{\n    /// <summary>The name shown to people.</summary>\n    string Name();\n}\n",
            ),
            (
                "src/Ledger/Accounts/Account.cs",
                "using Serilog;\n\nnamespace Acme.Ledger.Accounts;\n\n/// <summary>A place where money is kept.</summary>\npublic partial class Account : INamed\n{\n    private readonly string _name;\n\n    public Account(string name)\n    {\n        _name = name;\n    }\n\n    public string Name() => _name;\n\n    public string Describe()\n    {\n        Log.Information(\"describing\");\n        return Name().ToUpperInvariant();\n    }\n}\n",
            ),
            (
                "src/Ledger/Accounts/Account.Totals.cs",
                "namespace Acme.Ledger.Accounts;\n\npublic partial class Account\n{\n    public decimal Total() => 0m;\n}\n",
            ),
            (
                "src/Ledger/Accounts/Vault.cs",
                "using Serilog;\n\nnamespace Acme.Ledger.Accounts;\n\npublic class Vault : INamed\n{\n    public string Name() => \"vault\";\n\n    public void Open()\n    {\n        Log.Information(\"open\");\n    }\n}\n",
            ),
            (
                "src/Ledger.Cli/Ledger.Cli.csproj",
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup><OutputType>Exe</OutputType></PropertyGroup>\n  <ItemGroup><ProjectReference Include=\"..\\Ledger\\Ledger.csproj\" /></ItemGroup>\n</Project>\n",
            ),
            (
                "src/Ledger.Cli/Program.cs",
                "using Acme.Ledger.Accounts;\n\nnamespace Acme.Ledger.Cli;\n\ninternal static class Program\n{\n    public static int Main(string[] args)\n    {\n        var account = new Account(\"cash\");\n        System.Console.WriteLine(account.Describe());\n        new Vault().Open();\n        return 0;\n    }\n}\n",
            ),
            (
                "tests/Ledger.Tests/Ledger.Tests.csproj",
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <ItemGroup>\n    <ProjectReference Include=\"..\\..\\src\\Ledger\\Ledger.csproj\" />\n    <PackageReference Include=\"Microsoft.NET.Test.Sdk\" />\n    <PackageReference Include=\"xunit.v3\" />\n  </ItemGroup>\n</Project>\n",
            ),
            (
                "tests/Ledger.Tests/AccountTests.cs",
                "using Acme.Ledger.Accounts;\nusing Xunit;\n\nnamespace Acme.Ledger.Tests;\n\npublic class AccountTests\n{\n    [Fact]\n    public void Describes() => Assert.Equal(\"CASH\", new Account(\"cash\").Describe());\n}\n",
            ),
        ],
    );
    run_settled(&root);
    assert_notes(
        &root,
        &[
            "01-Core/ledger/Ledger.md",
            "01-Core/ledger-cli/Ledger.Cli.md",
            "01-Core/ledger-tests/Ledger.Tests.md",
            "01-Core/ledger/Account.md",
            "03-Integrations/Serilog.md",
            "04-Patterns/Implementing INamed Pattern.md",
            "05-Operations/Build and Test.md",
        ],
    );
    let vault = root.join("obsidian");
    let meta = VaultMeta::load(&vault).unwrap();

    the_csharp_home_and_a_partial_class(&vault);

    the_csharp_project_its_package_and_its_pattern(&vault);

    the_csharp_commands_and_the_flow(&vault, &meta);
}

#[test]
fn csharp_notes_of_a_repository_with_a_global_namespace_file_name_it_by_its_folder() {
    let (_dir, root) = named_repo(
        "tool",
        &[
            ("Tool.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\" />\n"),
            (
                "Program.cs",
                "var greeting = Greeter.Hello(\"world\");\nSystem.Console.WriteLine(greeting);\n",
            ),
            (
                "Greeter.cs",
                "public static class Greeter\n{\n    public static string Hello(string who) => $\"hello {who}\";\n}\n",
            ),
        ],
    );
    run_settled(&root);
    let vault = root.join("obsidian");
    let meta = VaultMeta::load(&vault).unwrap();
    assert!(
        meta.notes.contains_key("crate:tool"),
        "{:?}",
        meta.notes.keys().collect::<Vec<_>>()
    );
    let unit = read(&vault, "01-Core/tool/Tool.md");
    assert!(unit.contains("Runs from `Program.cs`"), "{unit}");
}

fn go_ledger() -> (tempfile::TempDir, std::path::PathBuf) {
    named_repo(
        "ledger",
        &[
            (
                "go.mod",
                "module github.com/acme/ledger\n\ngo 1.22\n\nrequire (\n\tgithub.com/spf13/cobra v1.8.0\n\tgolang.org/x/sync v0.7.0 // indirect\n)\n",
            ),
            (
                "go.sum",
                "github.com/spf13/cobra v1.8.0 h1:abc=\ngithub.com/spf13/cobra v1.8.0/go.mod h1:def=\n",
            ),
            (
                "ledger.go",
                "// Package ledger keeps double-entry books.\npackage ledger\n\nimport \"github.com/acme/ledger/internal/accounts\"\n\n// Open starts a book with one account.\nfunc Open(name string) *accounts.Account {\n\treturn accounts.New(name)\n}\n",
            ),
            (
                "internal/accounts/accounts.go",
                "// Package accounts holds the places money is kept.\npackage accounts\n\nimport (\n\t\"fmt\"\n\n\t\"github.com/spf13/cobra\"\n)\n\n// Named is anything with a display name.\ntype Named interface {\n\t// Name is the name shown to people.\n\tName() string\n}\n\n// Account is a place where money is kept.\ntype Account struct {\n\tname string\n}\n\nvar _ Named = (*Account)(nil)\n\n// New makes an account.\nfunc New(name string) *Account { return &Account{name: name} }\n\n// Name returns the account's name.\nfunc (a *Account) Name() string { return a.name }\n\n// Describe says what the account is.\nfunc (a *Account) Describe() string {\n\tcmd := &cobra.Command{Use: a.Name()}\n\treturn fmt.Sprintf(\"%s %s\", cmd.Use, a.Name())\n}\n",
            ),
            (
                "internal/accounts/vault.go",
                "package accounts\n\nimport \"github.com/spf13/cobra\"\n\n// Vault is a locked account.\ntype Vault struct{ Account }\n\nvar _ Named = Vault{}\n\n// Open unlocks the vault.\nfunc (v *Vault) Open() string {\n\t_ = cobra.Command{}\n\treturn v.Describe()\n}\n",
            ),
            (
                "internal/accounts/accounts_test.go",
                "package accounts\n\nimport \"testing\"\n\nfunc TestDescribe(t *testing.T) {\n\tif New(\"cash\").Describe() == \"\" {\n\t\tt.Fatal(\"empty\")\n\t}\n}\n\nfunc BenchmarkNew(b *testing.B) { New(\"x\") }\n",
            ),
            (
                "internal/accounts/external_test.go",
                "package accounts_test\n\nimport (\n\t\"testing\"\n\n\t\"github.com/acme/ledger/internal/accounts\"\n)\n\nfunc TestName(t *testing.T) { _ = accounts.New(\"a\").Name() }\n",
            ),
            (
                "internal/pb/ledger.pb.go",
                "// Code generated by protoc-gen-go. DO NOT EDIT.\n\npackage pb\n\n// Entry is a ledger line.\ntype Entry struct{ Amount int }\n\nfunc (e *Entry) Reset() {}\n",
            ),
            (
                "cmd/ledger/main.go",
                "package main\n\nimport (\n\t\"fmt\"\n\n\t\"github.com/acme/ledger\"\n)\n\nfunc main() {\n\taccount := ledger.Open(\"cash\")\n\tfmt.Println(account.Describe())\n}\n",
            ),
            (
                "cmd/seed/main.go",
                "package main\n\nimport \"github.com/acme/ledger/internal/accounts\"\n\nfunc main() {\n\taccounts.New(\"seed\")\n}\n",
            ),
            ("vendor/modules.txt", "# github.com/spf13/cobra v1.8.0\n"),
            (
                "vendor/github.com/spf13/cobra/cobra.go",
                "package cobra\n\ntype Command struct{ Use string }\n",
            ),
        ],
    )
}

#[test]
fn a_go_module_gets_a_full_vault() {
    let (_dir, root) = go_ledger();
    run_settled(&root);
    assert_notes(
        &root,
        &[
            "00-Architecture/Ledger Startup Flow.md",
            "01-Core/ledger/ledger.md",
            "01-Core/ledger/internal/Account.md",
            "01-Core/ledger/internal/Accounts Module.md",
            "01-Core/ledger/internal/Named.md",
            "03-Integrations/github.com spf13 cobra.md",
            "04-Patterns/Implementing Named Pattern.md",
            "05-Operations/Build and Test.md",
        ],
    );
    let vault = root.join("obsidian");
    let meta = VaultMeta::load(&vault).unwrap();

    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains(
            "**ledger** is a Go codebase of 1 module and 8 source files.",
            "{home}"
        ),
        "{home}"
    );

    // The unit is the module, named from its path; the package at its root
    // gives the comment, and the `go.mod` is its build file.
    let unit = read(&vault, "01-Core/ledger/ledger.md");
    assert!(
        unit.contains("> Package ledger keeps double-entry books.")
            && unit.contains("- `go.mod` — Go module")
            && unit.contains(
                "Holds 5 packages at the repository root. Runs from `cmd/ledger` and `cmd/seed`."
            ),
        "{unit}"
    );
    // A struct, its methods, the interface it implements by assertion and by
    // embedding.
    let account = read(&vault, "01-Core/ledger/internal/Account.md");
    assert!(
        account.contains("Declared as `type Account struct`.")
            && account
                .contains("- `func (a *Account) Name() string` — Name returns the account's name.")
            && account.contains("Implemented by `Vault`."),
        "{account}"
    );
    let named = read(&vault, "01-Core/ledger/internal/Named.md");
    assert!(
        named.contains("Declared as `type Named interface`.")
            && named.contains("Implemented by [[Account]] and `Vault`."),
        "{named}"
    );

    // The module a package comes from, with the version asked for and the
    // one go.sum holds; the standard library is no integration.
    let cobra = read(&vault, "03-Integrations/github.com spf13 cobra.md");
    assert!(
        cobra.contains("> External package `github.com/spf13/cobra`, imported by 2 source files.")
            && cobra
                .contains("`go.mod` — declares the dependency: version `v1.8.0`, locked `v1.8.0`"),
        "{cobra}"
    );
    assert!(
        !meta
            .notes
            .keys()
            .any(|id| id.starts_with("integration:fmt"))
    );

    // The pattern stub is Go.
    let pattern = read(&vault, "04-Patterns/Implementing Named Pattern.md");
    assert!(
        pattern.contains(
            "```go\ntype NewType struct{}\n\nfunc (t *NewType) Name() string {\n\tpanic(\"not implemented\")\n}\n```"
        ),
        "{pattern}"
    );

    // The commands: the module, its tests, and each program.
    let ops = read(&vault, "05-Operations/Build and Test.md");
    assert!(
        ops.contains("- `go.mod` — Go module")
            && ops.contains(
                "```sh\ngo build ./...\ngo test ./...\ngo run ./cmd/ledger\ngo run ./cmd/seed\n```"
            )
            && ops.contains("[[ledger]] — runs from `cmd/ledger`"),
        "{ops}"
    );
    // A program that calls across packages gets a startup flow.
    let flow = read(&vault, "00-Architecture/Ledger Startup Flow.md");
    assert!(
        flow.contains("Call sequence from the `cmd/ledger` entry point of `ledger`")
            && flow.contains("p0->>p1: Describe()"),
        "{flow}"
    );

    // Tests, generated code and the vendored copy have no note of their own.
    let ids: Vec<&String> = meta.notes.keys().collect();
    for gone in ["TestDescribe", "Entry", "pb", "vendor", "cobra::Command"] {
        assert!(
            !ids.iter().any(|id| id.contains(&format!("::{gone}"))
                && (id.starts_with("type:") || id.starts_with("mod:"))),
            "{gone} in {ids:?}"
        );
    }
    assert!(
        !meta.notes.values().any(|e| e.path.contains("vendor")),
        "{ids:?}"
    );
}

#[test]
fn a_go_workspace_has_a_flow_between_its_modules() {
    let (_dir, root) = named_repo(
        "shop",
        &[
            ("go.work", "go 1.22\n\nuse (\n\t./api\n\t./shared\n)\n"),
            ("shared/go.mod", "module example.com/shared\n\ngo 1.22\n"),
            (
                "shared/shared.go",
                "// Package shared holds what the services have in common.\npackage shared\n\n// Greet says hello.\nfunc Greet(who string) string { return \"hello \" + who }\n",
            ),
            (
                "api/go.mod",
                "module example.com/api\n\ngo 1.22\n\nrequire example.com/shared v0.0.0\n\nreplace example.com/shared => ../shared\n",
            ),
            (
                "api/main.go",
                "package main\n\nimport (\n\t\"fmt\"\n\n\t\"example.com/shared\"\n)\n\nfunc main() {\n\tfmt.Println(shared.Greet(\"world\"))\n}\n",
            ),
            (
                "api/main_test.go",
                "package main\n\nimport \"testing\"\n\nfunc TestMain2(t *testing.T) { main() }\n",
            ),
        ],
    );
    run_settled(&root);
    let vault = root.join("obsidian");
    let meta = VaultMeta::load(&vault).unwrap();
    assert!(meta.notes.contains_key("crate:api") && meta.notes.contains_key("crate:shared"));
    let flow = read(&vault, "00-Architecture/Package Dependency Flow.md");
    assert!(
        flow.contains("Go modules declare their dependencies") && flow.contains("n0 --> n1"),
        "{flow}"
    );
    let api = read(&vault, "01-Core/api/api.md");
    assert!(
        api.contains("- `api/go.mod` — Go module") && api.contains("- `go.work` — Go workspace"),
        "{api}"
    );
    let ops = read(&vault, "05-Operations/Build and Test.md");
    assert!(
        ops.contains(
            "```sh\ngo build -C api ./...\ngo test -C api ./...\ngo run -C api .\ngo build -C shared ./...\n```"
        ),
        "{ops}"
    );
}

fn c_project() -> (tempfile::TempDir, std::path::PathBuf) {
    named_repo(
        "tinyc",
        &[
            (
                "CMakeLists.txt",
                "cmake_minimum_required(VERSION 3.20)\nproject(tinyc)\nfind_package(ZLIB 1.2 REQUIRED)\nadd_library(tiny src/buf.c src/util.c)\ntarget_include_directories(tiny PUBLIC include)\nadd_executable(tinyc src/main.c)\ntarget_link_libraries(tinyc tiny)\nenable_testing()\nadd_test(NAME smoke COMMAND tinyc)\n",
            ),
            (
                "include/tiny/buf.h",
                "#ifndef TINY_BUF_H\n#define TINY_BUF_H\n\n#include <stddef.h>\n\n/** The most a buffer holds. */\n#define BUF_MAX 4096\n\n/* A growable byte buffer. */\ntypedef struct buf {\n    char *data;\n    size_t len;\n} buf_t;\n\n/* Make an empty buffer. */\nbuf_t *buf_new(void);\n/* Append bytes; returns how many were kept. */\nsize_t buf_push(buf_t *b, const char *bytes, size_t n);\n\n#endif\n",
            ),
            (
                "include/tiny/util.h",
                "#ifndef TINY_UTIL_H\n#define TINY_UTIL_H\n\n/* The smaller of two numbers. */\nint util_min(int a, int b);\n\n#endif\n",
            ),
            (
                "src/buf.c",
                "#include \"tiny/buf.h\"\n#include \"tiny/util.h\"\n#include <stdlib.h>\n#include <zlib.h>\n\nbuf_t *buf_new(void) {\n    buf_t *b = malloc(sizeof *b);\n    b->len = 0;\n    return b;\n}\n\nsize_t buf_push(buf_t *b, const char *bytes, size_t n) {\n    size_t kept = util_min((int)n, BUF_MAX);\n    b->len += kept;\n    (void)crc32(0L, 0, 0);\n    return kept;\n}\n",
            ),
            (
                "src/util.c",
                "#include \"tiny/util.h\"\n\nint util_min(int a, int b) { return a < b ? a : b; }\n",
            ),
            (
                "src/main.c",
                "#include \"tiny/buf.h\"\n\nint main(int argc, char **argv) {\n    buf_t *b = buf_new();\n    buf_push(b, \"hi\", 2);\n    return 0;\n}\n",
            ),
        ],
    )
}

#[test]
fn a_c_project_gets_a_full_vault() {
    let (_dir, root) = c_project();
    run_settled(&root);
    assert_notes(
        &root,
        &[
            "00-Architecture/tinyc Startup Flow.md",
            "01-Core/tiny/tiny.md",
            "01-Core/tiny/Buf Module.md",
            "01-Core/tiny/buf_t.md",
            "01-Core/tinyc/tinyc.md",
            "05-Operations/Build and Test.md",
        ],
    );
    let vault = root.join("obsidian");
    let meta = VaultMeta::load(&vault).unwrap();

    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains(
            "**tinyc** is a C codebase of 2 projects and 5 source files.",
            "{home}"
        ),
        "{home}"
    );
    assert!(
        home.contains("- [[01-Core/tiny/_index|tiny/]] — C project `tiny` with 2 modules."),
        "{home}"
    );

    // A header and its source are one module; what the header documents is
    // listed, and the source is named as the implementation.
    let module = read(&vault, "01-Core/tiny/Buf Module.md");
    assert!(
        module.contains("- `include/tiny/buf.h` — module `tiny::buf`")
            && module.contains("- `src/buf.c` — implementation of module `tiny::buf`")
            && module.contains("- `#define BUF_MAX 4096` — the most a buffer holds.")
            && module.contains(
                "- `size_t buf_push(buf_t *b, const char *bytes, size_t n)` — append bytes; returns how many were kept."
            )
            && module.contains("`buf_push` calls `util_min` in [[tiny]]."),
        "{module}"
    );
    // The typedef'd struct is one type.
    let buf = read(&vault, "01-Core/tiny/buf_t.md");
    assert!(
        buf.contains("> A growable byte buffer.")
            && buf.contains("Declared as `typedef struct buf { ... } buf_t`."),
        "{buf}"
    );
    // The program, the library it links, and where each runs from.
    let unit = read(&vault, "01-Core/tinyc/tinyc.md");
    assert!(
        unit.contains("> C project `tinyc` with 1 module.")
            && unit.contains("- `CMakeLists.txt` — CMake build")
            && unit.contains("Runs from `main.c`."),
        "{unit}"
    );
    let flow = read(&vault, "00-Architecture/tinyc Startup Flow.md");
    assert!(
        flow.contains("Call sequence from the `main.c` entry point of `tinyc`")
            && flow.contains("p1->>p2: util_min()"),
        "{flow}"
    );
    let ops = read(&vault, "05-Operations/Build and Test.md");
    assert!(
        ops.contains("- `CMakeLists.txt` — CMake build")
            && ops.contains(
                "```sh\ncmake -S . -B build\ncmake --build build\nctest --test-dir build\n```"
            )
            && ops.contains("[[tinyc]] — runs from `main.c`"),
        "{ops}"
    );
    // The standard library is no integration.
    assert!(
        !meta
            .notes
            .keys()
            .any(|id| id.starts_with("integration:stdlib") || id.starts_with("integration:stdio")),
    );
}

fn cpp_project() -> (tempfile::TempDir, std::path::PathBuf) {
    named_repo(
        "shapes",
        &[
            (
                "CMakeLists.txt",
                "cmake_minimum_required(VERSION 3.20)\nproject(shapes CXX)\nfind_package(GTest REQUIRED)\nadd_library(geometry src/geo/shape.cpp src/geo/circle.cpp)\ntarget_include_directories(geometry PUBLIC src)\nadd_executable(draw src/app/main.cpp)\ntarget_link_libraries(draw geometry)\nadd_executable(geometry_tests tests/circle_test.cpp)\ntarget_link_libraries(geometry_tests geometry GTest::gtest_main)\ninclude(GoogleTest)\ngtest_discover_tests(geometry_tests)\n",
            ),
            (
                "vcpkg.json",
                "{\"name\": \"shapes\", \"dependencies\": [{\"name\": \"gtest\", \"version>=\": \"1.14.0\"}]}",
            ),
            (
                "src/geo/shape.hpp",
                "#pragma once\n\nnamespace geo {\n\n/// Anything with an area that can be drawn.\nclass Shape {\npublic:\n    virtual ~Shape() = default;\n    virtual double area() const = 0;\n    virtual const char* name() const = 0;\n};\n\n}  // namespace geo\n",
            ),
            (
                "src/geo/shape.cpp",
                "#include \"geo/shape.hpp\"\n\nnamespace geo {}\n",
            ),
            (
                "src/geo/circle.hpp",
                "#pragma once\n\n#include \"geo/shape.hpp\"\n\nnamespace geo {\n\n/// A circle of a given radius.\nclass Circle : public Shape {\npublic:\n    explicit Circle(double radius);\n    double area() const override;\n    const char* name() const override { return \"circle\"; }\n    static Circle unit();\n\nprivate:\n    double radius_;\n};\n\ntemplate <typename T>\nT square(T x) { return x * x; }\n\n}  // namespace geo\n",
            ),
            (
                "src/geo/circle.cpp",
                "#include \"geo/circle.hpp\"\n\nnamespace geo {\n\nCircle::Circle(double radius) : radius_(radius) {}\n\ndouble Circle::area() const { return 3.14159 * square(radius_); }\n\nCircle Circle::unit() { return Circle(1.0); }\n\n}  // namespace geo\n",
            ),
            (
                "src/app/main.cpp",
                "#include \"geo/circle.hpp\"\n#include <iostream>\n\nint main() {\n    auto c = geo::Circle::unit();\n    std::cout << c.area() << \"\\n\";\n    return 0;\n}\n",
            ),
            (
                "tests/circle_test.cpp",
                "#include <gtest/gtest.h>\n#include \"geo/circle.hpp\"\n\nTEST(Circle, Area) {\n    geo::Circle c(2.0);\n    EXPECT_GT(c.area(), 12.0);\n}\n\nTEST(Circle, Unit) {\n    EXPECT_EQ(geo::Circle::unit().area(), geo::square(1.0) * 3.14159);\n}\n",
            ),
        ],
    )
}

#[test]
fn a_cpp_project_gets_a_full_vault() {
    let (_dir, root) = cpp_project();
    run_settled(&root);
    assert_notes(
        &root,
        &[
            "01-Core/geometry/geometry.md",
            "01-Core/geometry/Circle Module.md",
            "01-Core/geometry/Circle.md",
            "01-Core/geometry/Shape.md",
            "01-Core/draw/draw.md",
            "05-Operations/Build and Test.md",
        ],
    );
    let vault = root.join("obsidian");
    let meta = VaultMeta::load(&vault).unwrap();

    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains(
            "**shapes** is a C++ codebase of 2 projects and 6 source files.",
            "{home}"
        ),
        "{home}"
    );
    assert!(
        home.contains(
            "- [[01-Core/geometry/_index|geometry/]] — C++ project `geometry` with 2 modules."
        ),
        "{home}"
    );

    // A class declared in a header and defined in a source: one type, with
    // the methods of both, and the files it stands in.
    let circle = read(&vault, "01-Core/geometry/Circle.md");
    assert!(
        circle.contains("> A circle of a given radius.")
            && circle.contains("- `src/geo/circle.hpp` — definition of `Circle`")
            && circle.contains("- `src/geo/circle.cpp` — implementation of `Circle`")
            && circle.contains("Declared as `class Circle : public Shape`.")
            && circle
                .contains("- `double area() const override` — public method, returns `double`.")
            && circle.contains(
                "- `static Circle unit()` — public method, returns `Circle`; called by `main`."
            ),
        "{circle}"
    );
    // Pure virtual members make an interface, implemented by the subclass.
    let shape = read(&vault, "01-Core/geometry/Shape.md");
    assert!(
        shape.contains("> Anything with an area that can be drawn.")
            && shape.contains("Required and provided methods:")
            && shape
                .contains("- `virtual double area() const = 0` — public method, returns `double`.")
            && shape.contains("Implemented by [[Circle]]."),
        "{shape}"
    );
    // A template function of the header, and the call that finds it.
    let module = read(&vault, "01-Core/geometry/Circle Module.md");
    assert!(
        module.contains("- `src/geo/circle.cpp` — implementation of module `geo::circle`")
            && module.contains("`template <typename T> T square(T x)` — public function, returns `T`; called by `Circle::area`."),
        "{module}"
    );
    // The program's way in, across the units.
    let draw = read(&vault, "01-Core/draw/draw.md");
    assert!(
        draw.contains("> C++ project `draw` with 1 module.")
            && draw.contains("Runs from `main.cpp`.")
            && draw.contains("`main` calls `Circle::unit` in [[Circle]]."),
        "{draw}"
    );
    // The test executable is no unit and has no notes; CTest runs it.
    assert!(!meta.notes.keys().any(|id| id.contains("circle_test")));
    assert!(!meta.notes.keys().any(|id| id == "crate:geometry_tests"));
    let ops = read(&vault, "05-Operations/Build and Test.md");
    assert!(
        ops.contains("- `vcpkg.json` — vcpkg dependencies")
            && ops.contains(
                "```sh\ncmake -S . -B build\ncmake --build build\nctest --test-dir build\n```"
            )
            && ops.contains("[[draw]] — runs from `main.cpp`"),
        "{ops}"
    );
}
