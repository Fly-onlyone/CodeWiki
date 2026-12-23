use super::*;

/// A repository with a build file of every kind the operations note reads:
/// a Cargo workspace with a license policy, a Python project, a package.json
/// with scripts, a Go module, a .NET solution, CMake with tests, Maven and
/// Gradle.
fn every_build_file() -> (tempfile::TempDir, std::path::PathBuf) {
    named_repo(
        "polyglot",
        &[
            ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n"),
            ("deny.toml", "[advisories]\n"),
            (
                ".github/workflows/ci.yml",
                "on: push\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - run: cargo test\n",
            ),
            (
                "crates/core/Cargo.toml",
                "[package]\nname = \"core\"\ndescription = \"Shared types\"\n",
            ),
            (
                "crates/core/src/lib.rs",
                "//! Shared types.\n\n/// Add two numbers.\npub fn add(a: u8, b: u8) -> u8 { a + b }\n",
            ),
            (
                "crates/app/Cargo.toml",
                "[package]\nname = \"app\"\n[dependencies]\ncore = { path = \"../core\" }\n",
            ),
            (
                "crates/app/src/main.rs",
                "//! The command line.\n\nfn main() {\n    println!(\"{}\", core::add(1, 2));\n}\n",
            ),
            ("py/requirements.txt", "requests>=2\n"),
            (
                "py/pyproject.toml",
                "[project]\nname = \"shop\"\ndependencies = [\"requests\"]\n",
            ),
            ("py/shop/__init__.py", "\"\"\"The shop.\"\"\"\n"),
            (
                "py/shop/__main__.py",
                "\"\"\"Runs the shop.\"\"\"\n\n\ndef main():\n    return 1\n\n\nif __name__ == \"__main__\":\n    main()\n",
            ),
            (
                "py/tests/test_shop.py",
                "from shop.__main__ import main\n\n\ndef test_main():\n    assert main()\n",
            ),
            (
                "web/package.json",
                "{ \"name\": \"web\", \"scripts\": { \"build\": \"tsc\", \"test\": \"jest\", \"lint\": \"eslint .\", \"start\": \"node dist\" } }\n",
            ),
            ("web/package-lock.json", "{ \"lockfileVersion\": 3 }\n"),
            (
                "web/src/index.ts",
                "/** Start the server. */\nexport function serve(): number {\n  return 1;\n}\n",
            ),
            ("svc/go.mod", "module example.com/svc\n\ngo 1.22\n"),
            (
                "svc/main.go",
                "package main\n\nimport \"example.com/svc/store\"\n\nfunc main() {\n\tstore.Open()\n}\n",
            ),
            (
                "svc/store/store.go",
                "// Package store keeps rows.\npackage store\n\n// Open opens the store.\nfunc Open() int { return 1 }\n",
            ),
            (
                "svc/store/store_test.go",
                "package store\n\nimport \"testing\"\n\nfunc TestOpen(t *testing.T) {\n\tif Open() != 1 {\n\t\tt.Fail()\n\t}\n}\n",
            ),
            (
                "dotnet/Shop.sln",
                "Microsoft Visual Studio Solution File, Format Version 12.00\n",
            ),
            (
                "dotnet/App/App.csproj",
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <OutputType>Exe</OutputType>\n  </PropertyGroup>\n</Project>\n",
            ),
            (
                "dotnet/App/Program.cs",
                "namespace App;\n\n/// <summary>The entry point.</summary>\npublic static class Program\n{\n    public static void Main() { }\n}\n",
            ),
            (
                "dotnet/App.Tests/App.Tests.csproj",
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <ItemGroup>\n    <PackageReference Include=\"xunit\" Version=\"2.9.0\" />\n  </ItemGroup>\n</Project>\n",
            ),
            (
                "dotnet/App.Tests/ProgramTests.cs",
                "using Xunit;\n\nnamespace App.Tests;\n\npublic class ProgramTests\n{\n    [Fact]\n    public void Runs() { App.Program.Main(); }\n}\n",
            ),
            (
                "CMakeLists.txt",
                "cmake_minimum_required(VERSION 3.20)\nproject(tool C)\nadd_executable(tool native/main.c)\nenable_testing()\nadd_executable(tool_test native/tests/tool_test.c)\nadd_test(NAME tool_test COMMAND tool_test)\n",
            ),
            (
                "native/main.c",
                "/* The tool. */\nint main(void) { return 0; }\n",
            ),
            ("native/tests/tool_test.c", "int main(void) { return 0; }\n"),
            (
                "java/pom.xml",
                "<project><groupId>com.acme</groupId><artifactId>billing</artifactId><version>1</version></project>\n",
            ),
            (
                "java/src/main/java/com/acme/Billing.java",
                "package com.acme;\n\n/** Bills customers. */\npublic class Billing {\n    public static void main(String[] args) { }\n}\n",
            ),
            (
                "kt/build.gradle.kts",
                "plugins { kotlin(\"jvm\") version \"2.0.0\" }\n",
            ),
            (
                "kt/src/main/kotlin/com/acme/report/Report.kt",
                "package com.acme.report\n\n/** Prints a report. */\nfun main() {\n    println(\"report\")\n}\n",
            ),
        ],
    )
}

/// The operations note prints the commands of every build file, in an order
/// and a wording other tools read: this pins its whole text.
#[test]
fn the_build_and_test_note_keeps_its_text() {
    let (_dir, root) = every_build_file();
    run(&root);
    let ops = read(&root.join("obsidian"), "05-Operations/Build and Test.md");
    assert_eq!(
        ops,
        "---\ntags: [operations]\n---\n\n# Build and Test\n\n> Commands and automation that build, check and test the repository.\n\n## Source\n\n- `.github/workflows/ci.yml` — CI workflow\n- `CMakeLists.txt` — CMake build\n- `Cargo.toml` — workspace manifest\n- `deny.toml` — license and advisory policy\n- `dotnet/App.Tests/App.Tests.csproj` — C# project\n- `dotnet/App/App.csproj` — C# project\n- `dotnet/Shop.sln` — solution\n- `java/pom.xml` — Maven build\n- `kt/build.gradle.kts` — Gradle build\n- `py/pyproject.toml` — Python project manifest\n- `py/requirements.txt` — Python dependencies\n- `svc/go.mod` — Go module\n- `web/package.json` — package manifest\n\n## How it works\n\nThe repository holds 1 Go module, 1 Python package, 2 crates, 1 C project, 2 C# projects, 1 Java module, 1 Kotlin module, and 1 TypeScript package. Run every command from the repository root.\n\n```sh\ncargo build --workspace\ncargo test --workspace\ncargo fmt --all\ncargo clippy --workspace --all-targets -- -D warnings\ncargo deny check\npython -m pip install -r py/requirements.txt\npython -m pip install -e py\npython -m shop\npython -m pytest\nnpm --prefix web ci\nnpm --prefix web run build\nnpm --prefix web run test\nnpm --prefix web run lint\nnpm --prefix web run start\nmvn -f java/pom.xml package\ngradle -p kt build\ndotnet build dotnet/Shop.sln\ndotnet test dotnet/Shop.sln\ndotnet run --project dotnet/App/App.csproj\ngo build -C svc ./...\ngo test -C svc ./...\ngo run -C svc .\ncmake -S . -B build\ncmake --build build\nctest --test-dir build\n```\n\nContinuous integration runs the same checks from `.github/workflows/ci.yml`.\n\n## Depends on\n\n- [[app]] — builds a binary\n- [[shop]] — runs from `__main__.py`\n- [[java]] — runs from `Billing.main`\n- [[kt]] — runs from `Report.kt`\n- [[App (app-csharp)]] — runs from `Program.Main`\n- [[svc]] — runs from `main.go`\n- [[tool]] — runs from `main.c`\n\n## See also\n\n- [[_index]]\n- [[Package Dependency Flow]]\n",
        "{ops}"
    );

    let (_dir, root) = named_repo(
        "workspace",
        &[
            ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n"),
            ("deny.toml", "[advisories]\n"),
            ("crates/core/Cargo.toml", "[package]\nname = \"core\"\n"),
            (
                "crates/core/src/lib.rs",
                "//! Shared types.\n\n/// Add two numbers.\npub fn add(a: u8, b: u8) -> u8 { a + b }\n",
            ),
            (
                "crates/app/Cargo.toml",
                "[package]\nname = \"app\"\n[dependencies]\ncore = { path = \"../core\" }\n",
            ),
            (
                "crates/app/src/main.rs",
                "//! The command line.\n\nfn main() {\n    println!(\"{}\", core::add(1, 2));\n}\n",
            ),
        ],
    );
    run(&root);
    let ops = read(&root.join("obsidian"), "05-Operations/Build and Test.md");
    assert_eq!(
        ops,
        "---\ntags: [operations]\n---\n\n# Build and Test\n\n> Commands and automation that build, check and test the repository.\n\n## Source\n\n- `Cargo.toml` — workspace manifest\n- `deny.toml` — license and advisory policy\n\n## How it works\n\nThe repository is a Cargo workspace of 2 packages. Run every command from the repository root.\n\n```sh\ncargo build --workspace\ncargo test --workspace\ncargo fmt --all\ncargo clippy --workspace --all-targets -- -D warnings\ncargo deny check\n```\n\n## Depends on\n\n- [[app]] — builds a binary\n\n## See also\n\n- [[_index]]\n- [[Crate Dependency Flow]]\n",
        "{ops}"
    );
}

#[test]
fn a_workspace_of_one_package_is_counted_in_the_singular() {
    let (_dir, root) = named_repo(
        "single",
        &[
            ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n"),
            ("crates/core/Cargo.toml", "[package]\nname = \"core\"\n"),
            (
                "crates/core/src/lib.rs",
                "//! Shared types.\n\n/// Add two numbers.\npub fn add(a: u8, b: u8) -> u8 { a + b }\n",
            ),
        ],
    );
    run(&root);
    let ops = read(&root.join("obsidian"), "05-Operations/Build and Test.md");
    assert!(
        ops.contains("The repository is a Cargo workspace of 1 package. Run"),
        "{ops}"
    );
}

const BIG_SUITE: &str = "01-Core/engine/Tests of engine (big.rs).md";

#[test]
fn a_folder_of_tests_gets_a_suite_note_beside_its_unit() {
    let dir = tested_fixture();
    run_settled(dir.path());
    let vault = dir.path().join("obsidian");

    let suite = read(&vault, SUITE);
    assert!(
        suite.starts_with(
            "---\ntags: [core, engine, test-suite]\n---\n\n# Tests of engine\n\n> Tests of the `engine` crate in `crates/engine/tests`: 2 files, 3 tests.\n"
        ),
        "{suite}"
    );
    assert!(
        suite.contains(
            "## Source\n\n- `crates/engine/tests/book.rs` — test file\n- `crates/engine/tests/pricing.rs` — test file\n"
        ),
        "{suite}"
    );
    assert!(
        suite.contains(
            "## Tests\n\n- `crates/engine/tests/book.rs` — 2 tests: `inserts`, `best`. Run: `cargo test -p engine --test book`.\n- `crates/engine/tests/pricing.rs` — 1 test: `zero`. Run: `cargo test -p engine --test pricing`.\n"
        ),
        "{suite}"
    );
    assert!(
        suite.contains(
            "## Protects\n\n- [[Book Module]]\n- [[OrderBook]]\n- [[Price]]\n- [[Pricing Module]]\n"
        ),
        "{suite}"
    );
    assert!(
        suite.contains("## See also\n\n- [[_index]]\n- [[engine]]\n- [[Testing]]\n"),
        "{suite}"
    );

    // The file of 40 tests stands alone, with every name listed.
    let big = read(&vault, BIG_SUITE);
    assert!(
        big.contains("> Tests of the `engine` crate in `crates/engine/tests/big.rs`: 40 tests.\n"),
        "{big}"
    );
    assert!(
        big.contains("- `crates/engine/tests/big.rs` — 40 tests: `zero_0`, `zero_1`,"),
        "{big}"
    );
    assert!(big.contains("`zero_39`. Run:"), "{big}");
    let entry = entry_of(dir.path(), SUITE);
    assert_eq!(entry.kind, cl_vault::NoteKind::Suite);
    assert_eq!(entry.id, "suite:dir:crates/engine/tests");
    let sources: Vec<&str> = entry.sources.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(
        sources,
        [
            "crates/engine/tests/book.rs",
            "crates/engine/tests/pricing.rs"
        ]
    );
    // The map of the unit's folder lists them.
    let map = read(&vault, "01-Core/engine/_index.md");
    assert!(
        map.contains("- [[Tests of engine]] — tests of the `engine` crate"),
        "{map}"
    );
}

const BOOK_MODULE: &str = "01-Core/engine/Book Module.md";

const LEDGER: &str = "01-Core/engine/Ledger Module.md";

/// The first paragraph of the `Tested by` section of `note`.
fn own_tests_of(note: &str) -> &str {
    let section = section(note, cl_vault::TESTED_BY_SECTION);
    section.split("\n\n").next().unwrap_or("")
}

#[test]
fn a_code_note_names_the_file_its_tests_are_in() {
    let dir = tested_fixture();
    let r = dir.path();
    // The tests of `pricing` stand in a module of their own beside it, one of
    // them a folder deeper; `book` has some of each kind.
    let declare = |file: &str| {
        let text = read(r, file);
        write(r, file, &format!("{text}\n#[cfg(test)]\nmod tests;\n"));
    };
    declare("crates/engine/src/pricing.rs");
    write(
        r,
        "crates/engine/src/pricing/tests.rs",
        "mod ticks;\n\n#[test]\nfn a() {}\n\n#[test]\nfn b() {}\n",
    );
    write(
        r,
        "crates/engine/src/pricing/tests/ticks.rs",
        "#[test]\nfn c() {}\n",
    );
    let book = read(r, "crates/engine/src/book.rs");
    write(
        r,
        "crates/engine/src/book.rs",
        &format!("{book}\n#[cfg(test)]\n#[path = \"book/tests.rs\"]\nmod more;\n"),
    );
    write(r, "crates/engine/src/book/tests.rs", "#[test]\nfn d() {}\n");
    run_settled(r);
    let vault = r.join("obsidian");
    let own = |note: &str| own_tests_of(&read(&vault, note)).to_string();
    assert_eq!(
        own("01-Core/engine/Pricing Module.md"),
        "3 tests in `crates/engine/src/pricing/tests.rs` and `crates/engine/src/pricing/tests/ticks.rs`."
    );
    assert_eq!(
        own(BOOK_MODULE),
        "1 test inline in `crates/engine/src/book.rs`, and 1 in `crates/engine/src/book/tests.rs`."
    );
    assert_eq!(
        own("01-Core/engine/engine.md"),
        "1 test inline in the crate's source files, and 4 in test files beside them."
    );
}

#[test]
fn a_code_note_lists_the_tests_that_reach_it() {
    let dir = tested_fixture();
    run_settled(dir.path());
    let vault = dir.path().join("obsidian");

    let book = read(&vault, BOOK_MODULE);
    assert_eq!(
        section(&book, cl_vault::TESTED_BY_SECTION),
        "1 test inline in `crates/engine/src/book.rs`.\n\n- [[Tests of engine]] — `crates/engine/tests/book.rs`\n\n```sh\ncargo test -p engine --lib book::\ncargo test -p engine --test book\n```",
        "{book}"
    );
    // After what the module is, before the links.
    let at = |heading: &str| book.find(&format!("## {heading}\n")).unwrap();
    assert!(at("Items") < at("Tested by") && at("Tested by") < at("See also"));
    let ledger = read(&vault, LEDGER);
    assert_eq!(
        section(&ledger, cl_vault::TESTED_BY_SECTION),
        "No test reaches this code."
    );

    // The note of a crate links its suites and runs them all.
    let engine = read(&vault, "01-Core/engine/engine.md");
    assert_eq!(
        section(&engine, cl_vault::TESTED_BY_SECTION),
        "1 test inline in the crate's source files.\n\n- [[Tests of engine]]\n- [[Tests of engine (big.rs)]]\n\n```sh\ncargo test -p engine\n```",
        "{engine}"
    );
    let cli = read(&vault, "01-Core/cli/cli.md");
    assert_eq!(
        section(&cli, cl_vault::TESTED_BY_SECTION),
        "No test reaches this code."
    );

    // The listed test file is a source of the note; the manifest says which
    // notes name a test.
    let entry = entry_of(dir.path(), BOOK_MODULE);
    let sources: Vec<&str> = entry.sources.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(
        sources,
        ["crates/engine/src/book.rs", "crates/engine/tests/book.rs"]
    );
    assert!(entry.tested);
    assert!(!entry_of(dir.path(), LEDGER).tested);
    assert!(entry_of(dir.path(), "01-Core/engine/engine.md").tested);
    assert!(!entry_of(dir.path(), "01-Core/cli/cli.md").tested);
    assert!(!entry_of(dir.path(), SUITE).tested);
}

#[test]
fn what_the_tests_protect_goes_with_the_tests() {
    let dir = tested_fixture();
    run(dir.path());
    assert!(entry_of(dir.path(), PRICING_MODULE).tested);
    explain(
        dir.path(),
        PRICING_MODULE,
        &[
            ("How it works", PRICE_WORKS),
            (cl_vault::TESTS_SECTION, PROTECTS),
            ("Gotchas", PRICE_GOTCHA),
        ],
        "",
    );
    let vault = dir.path().join("obsidian");
    assert!(read(&vault, PRICING_MODULE).contains(PROTECTS));
    for test in ["book", "pricing", "big"] {
        fs::remove_file(dir.path().join(format!("crates/engine/tests/{test}.rs"))).unwrap();
    }

    let report = run(dir.path());
    let note = read(&vault, PRICING_MODULE);
    assert!(!note.contains(PROTECTS), "{note}");
    assert!(
        !note.contains(&format!("## {}", cl_vault::TESTS_SECTION)),
        "{note}"
    );
    assert!(
        note.contains(PRICE_WORKS) && note.contains(PRICE_GOTCHA),
        "{note}"
    );
    // Only the inline tests of `book.rs` still reach it, from a step away.
    assert_eq!(
        section(&note, cl_vault::TESTED_BY_SECTION),
        "No test file reaches this code within three steps."
    );
    let entry = entry_of(dir.path(), PRICING_MODULE);
    assert!(!entry.tested);
    assert_eq!(
        entry.explained.as_ref().unwrap().sections,
        ["How it works", "Gotchas"]
    );
    // The tests it described are gone: nothing for an agent to look at.
    assert!(entry.behind.is_empty(), "{:?}", entry.behind);
    assert!(
        !report.behind.iter().any(|p| p == PRICING_MODULE),
        "{report:?}"
    );
    assert!(
        report.merged.iter().any(|p| p == PRICING_MODULE),
        "{report:?}"
    );
}

#[test]
fn a_change_to_a_listed_test_file_puts_the_explanation_behind() {
    let dir = tested_fixture();
    run(dir.path());
    explain(
        dir.path(),
        BOOK_MODULE,
        &[(cl_vault::TESTS_SECTION, PROTECTS)],
        "",
    );
    let vault = dir.path().join("obsidian");
    let before = read(&vault, BOOK_MODULE);
    let test = read(dir.path(), "crates/engine/tests/book.rs");
    write(
        dir.path(),
        "crates/engine/tests/book.rs",
        &format!("{test}\n#[test]\nfn empty() {{\n    let _ = OrderBook::new();\n}}\n"),
    );

    let report = run(dir.path());
    assert_eq!(report.behind, [BOOK_MODULE], "{report:?}");
    let entry = entry_of(dir.path(), BOOK_MODULE);
    assert_eq!(entry.behind, ["crates/engine/tests/book.rs changed"]);
    // The note names no count of the file's tests: it is not rewritten.
    assert_eq!(read(&vault, BOOK_MODULE), before);
    assert!(
        read(&vault, SUITE).contains("- `crates/engine/tests/book.rs` — 3 tests:"),
        "the suite note lists the new test"
    );
}

const BUILD_AND_TEST: &str = "05-Operations/Build and Test.md";

const EXTRA: &str = "01-Core/extra/extra.md";

#[test]
fn a_source_gone_from_an_untested_note_still_puts_its_explanation_behind() {
    // `deny.toml` is a source of the Build and Test note, which lists no test.
    let dir = tested_fixture();
    write(dir.path(), "deny.toml", "[advisories]\n");
    run(dir.path());
    let entry = entry_of(dir.path(), BUILD_AND_TEST);
    assert!(!entry.tested);
    assert!(entry.sources.iter().any(|s| s.path == "deny.toml"));
    explain(
        dir.path(),
        BUILD_AND_TEST,
        &[("How it works", "Run every command from the root.")],
        "",
    );
    fs::remove_file(dir.path().join("deny.toml")).unwrap();

    let report = run(dir.path());
    let entry = entry_of(dir.path(), BUILD_AND_TEST);
    assert_eq!(entry.behind, ["deny.toml is gone"], "{entry:?}");
    assert!(
        report.behind.iter().any(|p| p == BUILD_AND_TEST),
        "{report:?}"
    );
}

#[test]
fn a_source_file_gone_from_an_untested_crate_note_puts_its_explanation_behind() {
    let dir = tested_fixture();
    write(
        dir.path(),
        "crates/extra/Cargo.toml",
        "[package]\nname = \"extra\"\n",
    );
    write(
        dir.path(),
        "crates/extra/src/lib.rs",
        "pub fn helper() {}\n",
    );
    write(dir.path(), "crates/extra/src/main.rs", "fn main() {}\n");
    run(dir.path());
    let entry = entry_of(dir.path(), EXTRA);
    assert!(!entry.tested);
    assert!(
        entry
            .sources
            .iter()
            .any(|s| s.path == "crates/extra/src/lib.rs"),
        "{:?}",
        entry.sources
    );
    explain(
        dir.path(),
        EXTRA,
        &[("How it works", "The binary calls nothing.")],
        "",
    );
    fs::remove_file(dir.path().join("crates/extra/src/lib.rs")).unwrap();

    run(dir.path());
    let entry = entry_of(dir.path(), EXTRA);
    assert_eq!(
        entry.behind,
        ["crates/extra/src/lib.rs is gone"],
        "{entry:?}"
    );
}

#[test]
fn a_test_file_the_note_stops_listing_leaves_what_its_explanation_is_written_from() {
    let dir = tested_fixture();
    run(dir.path());
    explain(
        dir.path(),
        PRICING_MODULE,
        &[(cl_vault::TESTS_SECTION, PROTECTS)],
        "",
    );
    let listed = |root: &Path| -> Vec<String> {
        entry_of(root, PRICING_MODULE)
            .explained
            .unwrap()
            .sources
            .into_iter()
            .map(|s| s.path)
            .collect()
    };
    assert!(listed(dir.path()).contains(&"crates/engine/tests/big.rs".to_string()));

    // The file is gone; the note stays tested through the other two.
    fs::remove_file(dir.path().join("crates/engine/tests/big.rs")).unwrap();
    run(dir.path());
    let entry = entry_of(dir.path(), PRICING_MODULE);
    assert!(entry.tested);
    assert!(entry.behind.is_empty(), "{:?}", entry.behind);
    assert!(!listed(dir.path()).contains(&"crates/engine/tests/big.rs".to_string()));

    // Its later edits are no reason either way: it is not listed again.
    write(
        dir.path(),
        "crates/engine/tests/big.rs",
        "fn unrelated() {}\n",
    );
    run(dir.path());
    let entry = entry_of(dir.path(), PRICING_MODULE);
    assert!(entry.behind.is_empty(), "{:?}", entry.behind);

    // A test file that is listed and changes still puts it behind.
    let test = read(dir.path(), "crates/engine/tests/pricing.rs");
    write(
        dir.path(),
        "crates/engine/tests/pricing.rs",
        &format!("{test}\n#[test]\nfn again() {{\n    let _ = Price::zero();\n}}\n"),
    );
    run(dir.path());
    let entry = entry_of(dir.path(), PRICING_MODULE);
    assert_eq!(entry.behind, ["crates/engine/tests/pricing.rs changed"]);
}

/// A test file of the engine that reaches `Price` directly.
fn add_more_tests(root: &Path) {
    write(
        root,
        "crates/engine/tests/more.rs",
        "use engine::pricing::Price;\n\n#[test]\nfn more() {\n    let _ = Price::zero();\n}\n",
    );
}

/// The waiting reason of `note` in the agents' queue, if it waits.
fn why_of(root: &Path, note: &str) -> Option<cl_wiki::explanations::Why> {
    cl_wiki::explanations::every(root, &[])
        .unwrap()
        .notes
        .into_iter()
        .find(|n| n.path == note)
        .map(|n| n.why)
}

#[test]
fn a_test_file_that_becomes_listed_puts_a_written_tests_section_behind() {
    let dir = tested_fixture();
    let root = dir.path();
    run(root);
    explain(
        root,
        PRICING_MODULE,
        &[(cl_vault::TESTS_SECTION, PROTECTS)],
        "",
    );
    add_more_tests(root);
    let report = run(root);
    let vault = root.join("obsidian");
    let note = read(&vault, PRICING_MODULE);
    assert!(note.contains("crates/engine/tests/more.rs"), "{note}");
    // What the agent wrote of the tests may miss what the new file covers.
    let entry = entry_of(root, PRICING_MODULE);
    assert_eq!(
        entry.behind,
        ["crates/engine/tests/more.rs now tests this code"]
    );
    assert!(
        report.behind.iter().any(|p| p == PRICING_MODULE),
        "{report:?}"
    );
    assert_eq!(
        why_of(root, PRICING_MODULE),
        Some(cl_wiki::explanations::Why::Behind)
    );

    // The agent writes the section again, from the files the note lists now.
    let brief = cl_wiki::explanations::brief(root, PRICING_MODULE).unwrap();
    let sent = cl_wiki::explanations::Submission {
        base: brief.base,
        sections: vec![cl_wiki::explanations::Written {
            heading: cl_vault::TESTS_SECTION.into(),
            text: PROTECTS.into(),
        }],
        ..Default::default()
    };
    let outcome = cl_wiki::explanations::submit(root, PRICING_MODULE, &sent).unwrap();
    assert!(
        matches!(outcome, cl_wiki::explanations::Outcome::Saved { .. }),
        "{outcome:?}"
    );
    let report = run(root);
    assert!(entry_of(root, PRICING_MODULE).behind.is_empty());
    assert!(
        !report.behind.iter().any(|p| p == PRICING_MODULE),
        "{report:?}"
    );
}

#[test]
fn a_test_file_that_becomes_listed_leaves_an_explanation_without_the_tests_section_incomplete() {
    let dir = tested_fixture();
    let root = dir.path();
    run(root);
    explain(root, PRICING_MODULE, &[("How it works", PRICE_WORKS)], "");
    add_more_tests(root);
    let report = run(root);
    assert!(read(&root.join("obsidian"), PRICING_MODULE).contains("crates/engine/tests/more.rs"));
    // The explanation says nothing of the tests, so a new one is no reason
    // for it to be behind: the note waits, last, for that section.
    let entry = entry_of(root, PRICING_MODULE);
    assert!(entry.behind.is_empty(), "{:?}", entry.behind);
    assert!(
        !report.behind.iter().any(|p| p == PRICING_MODULE),
        "{report:?}"
    );
    // It is the only explained note.
    assert_eq!(report.incomplete, 1, "{report:?}");
    assert_eq!(
        why_of(root, PRICING_MODULE),
        Some(cl_wiki::explanations::Why::Incomplete)
    );

    // The explanation was never written from the new file, so a later edit
    // of it is no reason either.
    write(
        root,
        "crates/engine/tests/more.rs",
        "use engine::pricing::Price;\n\n#[test]\nfn other() {\n    let _ = Price::zero();\n}\n",
    );
    let report = run(root);
    let entry = entry_of(root, PRICING_MODULE);
    assert!(entry.behind.is_empty(), "{:?}", entry.behind);
    assert_eq!(report.incomplete, 1, "{report:?}");
    assert_eq!(
        why_of(root, PRICING_MODULE),
        Some(cl_wiki::explanations::Why::Incomplete)
    );
}

#[test]
fn suite_notes_and_the_testing_note_wait_as_never_explained() {
    let dir = tested_fixture();
    let root = dir.path();
    run(root);
    for note in [SUITE, BIG_SUITE, TESTING] {
        assert!(root.join("obsidian").join(note).is_file(), "{note}");
        let entry = entry_of(root, note);
        assert!(entry.kind.explainable(), "{note}");
        assert_eq!(entry.explained, None, "{note}");
        assert_eq!(
            why_of(root, note),
            Some(cl_wiki::explanations::Why::Unexplained),
            "{note}"
        );
    }
}
