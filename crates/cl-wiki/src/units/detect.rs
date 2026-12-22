//! Telling test code and entry points from the rest, in the languages other
//! than Rust.

use std::collections::HashMap;

use cw_core::{Symbol, SymbolKind};
use cw_parse::{ENTRY_NAMES, TEST_ATTR};

use super::xml::{xml_attribute, xml_elements};

/// Attributes that make a C# method a test, under any test framework.
const CSHARP_TEST_ATTRIBUTES: [&str; 11] = [
    "Fact",
    "Theory",
    "Test",
    "TestCase",
    "TestCaseSource",
    "TestMethod",
    "DataTestMethod",
    "TestFixture",
    "TestClass",
    "SkippableFact",
    "SkippableTheory",
];
/// Packages whose reference makes a C# project a test project.
const CSHARP_TEST_PACKAGES: [&str; 5] = [
    "xunit",
    "nunit",
    "mstest",
    "microsoft.net.test.sdk",
    "tunit",
];

/// True for a test file of a language other than Rust.
pub fn is_test_file(path: &str) -> bool {
    let mut dirs: Vec<&str> = path.split('/').collect();
    let file = dirs.pop().unwrap_or("");
    if dirs.iter().any(|d| {
        matches!(
            *d,
            "tests" | "test" | "__tests__" | "spec" | "e2e" | "testing"
        )
    }) {
        return true;
    }
    // The Go tool ignores `testdata`: what lies there is fixtures of tests.
    if file.ends_with(".go") && dirs.contains(&"testdata") {
        return true;
    }
    let stem = file.split('.').next().unwrap_or(file);
    // A C# test project is a folder named for what it tests: `Core.Tests`.
    if file.ends_with(".cs")
        && dirs.iter().any(|d| {
            ["Tests", "Test", "UnitTests", "IntegrationTests"]
                .iter()
                .any(|suffix| d.len() > suffix.len() && d.ends_with(&format!(".{suffix}")))
        })
    {
        return true;
    }
    file.starts_with("test_")
        || is_c_test_name(file, stem)
        || file == "conftest.py"
        || file.contains(".test.")
        || file.contains(".spec.")
        || stem.ends_with("_test")
        || (file.ends_with(".java")
            && (stem.ends_with("Test") || stem.ends_with("Tests") || stem.ends_with("IT")))
        || (file.ends_with(".cs") && (stem.ends_with("Test") || stem.ends_with("Tests")))
        // `Spec` is the name Kotest and Spek give a test class.
        || (file.ends_with(".kt")
            && (stem.ends_with("Test")
                || stem.ends_with("Tests")
                || stem.ends_with("IT")
                || stem.ends_with("Spec")
                || in_jvm_test_set(&dirs)))
}

/// A C or C++ file named like a test: `list_test.c`, `test_list.cpp`,
/// `list_tests.cc`, `ListTest.cpp`, `ListTests.cpp`. A file in a `test` or
/// `tests` folder is caught by its folder.
fn is_c_test_name(file: &str, stem: &str) -> bool {
    let ext = file.rsplit_once('.').map_or("", |(_, e)| e);
    matches!(ext, "c" | "cc" | "cpp" | "cxx" | "c++")
        && (stem.ends_with("_tests")
            || (stem.len() > 4 && (stem.ends_with("Test") || stem.ends_with("Tests"))))
}

/// A C or C++ program's way in: `main`, `wmain`, `WinMain` or `wWinMain` in
/// a source file. `DllMain` is not one: a library calls it, not a program.
pub(super) fn is_c_entry(symbol: &Symbol) -> bool {
    symbol.kind == SymbolKind::Function
        && ENTRY_NAMES.contains(&symbol.name.as_str())
        && symbol.parent.as_deref().is_some_and(|p| {
            // A free function: its parent is the module, which is no class.
            symbol.qualified == format!("{p}::{}", symbol.name)
        })
        && !cw_parse::is_c_header(&symbol.file)
        && !is_test_file(&symbol.file)
        && !symbol.attrs.iter().any(|a| a == TEST_ATTR)
}

/// Libraries a CMake target links to run tests with.
const C_TEST_LIBRARIES: [&str; 12] = [
    "gtest",
    "gtest_main",
    "gmock",
    "gmock_main",
    "catch2",
    "catch2withmain",
    "doctest",
    "unit_test_framework",
    "cmocka",
    "criterion",
    "check",
    "unity",
];

/// True when a target links a test framework: `GTest::gtest_main`,
/// `Catch2::Catch2WithMain`, `doctest::doctest`.
pub(crate) fn links_a_test_framework(links: &[String]) -> bool {
    links.iter().any(|l| {
        let name = l
            .rsplit("::")
            .next()
            .unwrap_or(l)
            .to_ascii_lowercase()
            .replace(['-', '_'], "");
        C_TEST_LIBRARIES
            .iter()
            .any(|t| name == t.replace('_', "") || name == format!("{}main", t.replace('_', "")))
    })
}

/// True for a folder of a Gradle source set of tests: `src/test`, and the
/// ones that name their target, such as Kotlin Multiplatform's
/// `src/commonTest`, `src/jvmTest` and Android's `src/androidTest`.
fn in_jvm_test_set(dirs: &[&str]) -> bool {
    dirs.windows(2).any(|pair| {
        pair[0] == "src"
            && (pair[1] == "test"
                || (pair[1].len() > "Test".len()
                    && (pair[1].ends_with("Test") || pair[1].ends_with("Tests"))))
    })
}

/// True for a Java or Kotlin file of test code, the source sets of tests
/// included. [`is_test_file`] leaves the sets of a Java file alone, since a
/// Java repository's notes must not change; the test map looks further.
pub(crate) fn is_jvm_test_file(path: &str) -> bool {
    let dirs: Vec<&str> = path.split('/').collect();
    is_test_file(path) || in_jvm_test_set(&dirs[..dirs.len().saturating_sub(1)])
}

/// A Kotlin program's `main`: a function at the top of a file, or an
/// `@JvmStatic` one of an `object` or a companion, taking no parameter or
/// the arguments (`Array<String>`, or `vararg String`).
pub(crate) fn is_kotlin_entry(symbol: &Symbol) -> bool {
    if symbol.name != "main"
        || !symbol.file.ends_with(".kt")
        || is_test_file(&symbol.file)
        || symbol.visibility == cw_core::Visibility::Private
    {
        return false;
    }
    let placed = match symbol.kind {
        SymbolKind::Function => true,
        SymbolKind::Method => symbol.attrs.iter().any(|a| a == "JvmStatic"),
        _ => false,
    };
    let parameters = symbol
        .signature
        .split_once("main(")
        .and_then(|(_, rest)| rest.split_once(')'))
        .map_or("", |(parameters, _)| parameters.trim());
    placed
        && (parameters.is_empty()
            || parameters.contains("Array<String>")
            || parameters.starts_with("vararg"))
}

/// True when `attribute` (as written: `Fact`, `Xunit.Fact`, `FactAttribute`)
/// marks a C# test.
pub(crate) fn is_csharp_test_attribute(attribute: &str) -> bool {
    let name = attribute.rsplit('.').next().unwrap_or(attribute);
    let name = name.strip_suffix("Attribute").unwrap_or(name);
    CSHARP_TEST_ATTRIBUTES.contains(&name)
}

/// True for a C# project or folder named for its tests: `Core.Tests`.
pub(super) fn is_test_name(name: &str) -> bool {
    ["Tests", "Test", "UnitTests", "IntegrationTests", "Specs"]
        .iter()
        .any(|suffix| name.len() > suffix.len() && name.ends_with(&format!(".{suffix}")))
}

/// True when a project file references a test framework or says it is a test
/// project.
pub(crate) fn references_a_test_framework(project: &str) -> bool {
    project.to_lowercase().contains("<istestproject>true")
        || xml_elements(project, "PackageReference")
            .iter()
            .filter_map(|(attributes, _)| xml_attribute(attributes, "Include"))
            .any(|id| {
                let id = id.to_lowercase();
                CSHARP_TEST_PACKAGES.iter().any(|p| id.starts_with(p))
            })
}

/// True for a C# program's way in: a static `Main` method that takes no
/// arguments or the command line, or the top-level statements of a file.
pub(super) fn is_csharp_entry(symbol: &Symbol) -> bool {
    match symbol.kind {
        SymbolKind::Function => symbol.name == "Main" && symbol.signature == "top-level statements",
        SymbolKind::Method => {
            if symbol.name != "Main" || !symbol.signature.split_whitespace().any(|w| w == "static")
            {
                return false;
            }
            let params = symbol
                .signature
                .split_once("Main(")
                .and_then(|(_, rest)| rest.split_once(')'))
                .map_or("", |(inside, _)| inside)
                .trim();
            params.is_empty()
                || !params.contains(',')
                    && params
                        .strip_prefix("string")
                        .or_else(|| params.strip_prefix("String"))
                        .is_some_and(|rest| rest.trim_start().starts_with("[]"))
        }
        _ => false,
    }
}

/// True for a Go program's way in: `func main()` of a package called `main`.
pub(super) fn is_go_entry(symbol: &Symbol, symbols: &HashMap<&str, &Symbol>) -> bool {
    symbol.kind == SymbolKind::Function
        && symbol.name == "main"
        && !is_test_file(&symbol.file)
        && symbol
            .parent
            .as_deref()
            .and_then(|parent| symbols.get(parent))
            .is_some_and(|module| module.signature == "package main")
}
