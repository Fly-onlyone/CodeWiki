//! Scans of Go modules.

use super::*;

#[test]
fn scans_go_modules() {
    let facts = go_modules_facts();
    go_symbols(&facts);
    go_edges(&facts);
    go_external_uses(&facts);
}

/// The scan of a repository of Go modules, with a vendored copy of one.
fn go_modules_facts() -> RepoFacts {
    let facts = scan_files(&[
        (
            "go.mod",
            "module example.com/app\n\ngo 1.22\n\nrequire (\n\tgithub.com/spf13/cobra v1.8.0\n\tgolang.org/x/sync v0.7.0\n)\n",
        ),
        (
            "internal/store/doc.go",
            "// Package store keeps things.\npackage store\n",
        ),
        (
            "internal/store/store.go",
            "package store\n\nimport (\n\t\"fmt\"\n\t\"example.com/app/internal/words\"\n\t\"golang.org/x/sync/errgroup\"\n\t\"github.com/spf13/cobra\"\n\t\"github.com/unknown/lib/v2/sub\"\n)\n\ntype Reader interface {\n\tRead(key string) string\n}\n\ntype Store struct {\n\ttext.Base\n\titems map[string]string\n}\n\nvar _ Reader = (*Store)(nil)\n\nfunc New() *Store { return &Store{} }\n\nfunc (s *Store) Read(key string) string {\n\tfmt.Println(key)\n\tvar g errgroup.Group\n\t_ = g\n\tcobra.Execute()\n\treturn text.Shout(s.items[key]) + s.pad(key) + helper()\n}\n\nfunc (s *Store) pad(key string) string { return key }\n\nfunc helper() string { return \"\" }\n",
        ),
        (
            "internal/store/store_test.go",
            "package store\n\nimport \"testing\"\n\nfunc TestRead(t *testing.T) {\n\ts := New()\n\ts.Read(\"a\")\n}\n",
        ),
        (
            "internal/store/api_test.go",
            "package store_test\n\nimport (\n\t\"testing\"\n\t\"example.com/app/internal/store\"\n)\n\nfunc TestApi(t *testing.T) { _ = store.New() }\n",
        ),
        // The package is called `text`, whatever its folder says.
        (
            "internal/words/words.go",
            "package text\n\nimport \"strings\"\n\ntype Base struct{}\n\nfunc Shout(s string) string { return strings.ToUpper(s) }\n",
        ),
        (
            "cmd/app/main.go",
            "package main\n\nimport (\n\t\"example.com/app/internal/store\"\n\t\"example.com/app/internal/words\"\n\t. \"example.com/app/internal/words\"\n\t_ \"embed\"\n)\n\nfunc main() {\n\ts := store.New()\n\t_ = text.Shout(\"x\")\n\t_ = s\n}\n",
        ),
        // A second module of the repository, with its own path.
        (
            "tools/gen/go.mod",
            "module example.com/gen\n\nrequire example.com/app v0.0.0\n",
        ),
        (
            "tools/gen/main.go",
            "package main\n\nimport \"example.com/app/internal/words\"\n\nfunc main() { text.Shout(\"gen\") }\n",
        ),
        // The vendored copy is not the repository's code.
        ("vendor/modules.txt", "# github.com/spf13/cobra v1.8.0\n"),
        (
            "vendor/github.com/spf13/cobra/cobra.go",
            "package cobra\n\nfunc Execute() {}\n",
        ),
    ]);
    assert!(
        facts.files_with_errors.is_empty(),
        "{:?}",
        facts.files_with_errors
    );
    assert!(
        facts.files.iter().all(|f| !f.path.starts_with("vendor/")),
        "vendor is skipped"
    );
    facts
}

/// The packages, the types and the methods of the Go modules.
fn go_symbols(facts: &RepoFacts) {
    let store = "example_com::app::internal::store";
    assert_eq!(kind_of(facts, store), Some(SymbolKind::Module));
    assert_eq!(
        kind_of(facts, "example_com::app::cmd::app"),
        Some(SymbolKind::Module)
    );
    assert_eq!(kind_of(facts, "example_com::gen"), Some(SymbolKind::Module));
    assert_eq!(
        kind_of(facts, &format!("{store}::Store")),
        Some(SymbolKind::Struct)
    );
    assert_eq!(
        kind_of(facts, &format!("{store}::Store::Read")),
        Some(SymbolKind::Method)
    );
    // The package stands for its non-test file, with the first doc.
    let package = facts.symbols.iter().find(|s| s.qualified == store).unwrap();
    assert_eq!(package.file, "internal/store/doc.go");
    assert_eq!(package.doc, "Package store keeps things.");
    assert_eq!(
        facts
            .symbols
            .iter()
            .filter(|s| s.kind == SymbolKind::Module && s.file.ends_with("_test.go"))
            .count(),
        1,
        "only the external test package is a module of its own"
    );
    assert_eq!(
        kind_of(facts, &format!("{store}_test")),
        Some(SymbolKind::Module)
    );
}

/// The edges between the Go packages, types and files.
fn go_edges(facts: &RepoFacts) {
    let store = "example_com::app::internal::store";
    let words = "example_com::app::internal::words";
    let edge = |src: &str, dst: &str, kind| edge_of(&facts, src, dst, kind);
    // Through an import whose package calls itself `text`.
    assert_eq!(
        edge(
            &format!("{store}::Store::Read"),
            &format!("{words}::Shout"),
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    assert_eq!(
        edge(
            "example_com::app::cmd::app::main",
            &format!("{store}::New"),
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    // `text.Shout` there: the package is called `text`, its folder `words`.
    assert_eq!(
        edge(
            "example_com::app::cmd::app::main",
            &format!("{words}::Shout"),
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    // The module of another `go.mod` of the repository, by its path.
    assert_eq!(
        edge(
            "example_com::gen::main",
            &format!("{words}::Shout"),
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    // The receiver's own method, a package function.
    assert_eq!(
        edge(
            &format!("{store}::Store::Read"),
            &format!("{store}::Store::pad"),
            EdgeKind::Calls
        ),
        Some(Confidence::Medium)
    );
    assert_eq!(
        edge(
            &format!("{store}::Store::Read"),
            &format!("{store}::helper"),
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    // Embedding and the compile-time assertion are the inheritance.
    assert_eq!(
        edge(
            &format!("{store}::Store"),
            &format!("{words}::Base"),
            EdgeKind::Implements
        ),
        Some(Confidence::High)
    );
    assert_eq!(
        edge(
            &format!("{store}::Store"),
            &format!("{store}::Reader"),
            EdgeKind::Implements
        ),
        Some(Confidence::High)
    );
    // `s.Read` on a variable: the name alone, and a common one at that.
    assert!(
        edge(
            &format!("{store}::TestRead"),
            &format!("{store}::Store::Read"),
            EdgeKind::Calls
        )
        .is_none()
    );
    // Files: an import of a package reaches its file.
    assert!(
        edge(
            "file:cmd/app/main.go",
            "file:internal/store/doc.go",
            EdgeKind::Imports
        )
        .is_some()
    );
}

/// The packages the Go files take from outside the repository.
fn go_external_uses(facts: &RepoFacts) {
    // The standard library is no integration; a module is named by the
    // requirement that holds the import, else by its host.
    let uses: Vec<(&str, &str, Vec<&str>)> = facts
        .external_uses
        .iter()
        .map(|u| {
            (
                u.file.as_str(),
                u.krate.as_str(),
                u.names.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    assert_eq!(
        uses,
        vec![
            ("internal/store/store.go", "github.com/spf13/cobra", vec![]),
            (
                "internal/store/store.go",
                "github.com/unknown/lib/v2",
                vec!["sub"]
            ),
            (
                "internal/store/store.go",
                "golang.org/x/sync",
                vec!["errgroup"]
            ),
        ]
    );
}

#[test]
fn a_dot_import_opens_a_package_to_bare_names() {
    let facts = scan_files(&[
        (
            "go.mod",
            "module example.com/app
",
        ),
        (
            "words/words.go",
            "package words

func Shout() {}
",
        ),
        (
            "main.go",
            "package main

import . \"example.com/app/words\"

func main() { Shout() }
",
        ),
    ]);
    assert_eq!(
        edge_of(
            &facts,
            "example_com::app::main",
            "example_com::app::words::Shout",
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
}

#[test]
fn a_go_file_without_a_module_is_named_by_its_folder() {
    let facts = scan_files(&[
        (
            "tools/gen/main.go",
            "package main\n\nfunc main() { helper() }\n",
        ),
        ("tools/gen/helper.go", "package main\n\nfunc helper() {}\n"),
    ]);
    assert_eq!(kind_of(&facts, "tools::gen"), Some(SymbolKind::Module));
    assert_eq!(
        edge_of(
            &facts,
            "tools::gen::main",
            "tools::gen::helper",
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
}
