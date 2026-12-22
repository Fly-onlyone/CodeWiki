use super::*;
use cw_core::Symbol;

fn parse(file: &str, source: &str) -> ParsedFile {
    parse_go(file, source, "example_com::app::store", &|_| None).unwrap()
}

fn symbol<'a>(p: &'a ParsedFile, q: &str) -> &'a Symbol {
    p.symbols
        .iter()
        .find(|s| s.qualified == q)
        .unwrap_or_else(|| {
            let all: Vec<&str> = p.symbols.iter().map(|s| s.qualified.as_str()).collect();
            panic!("missing symbol {q} in {all:?}")
        })
}

const M: &str = "example_com::app::store";
const SOURCE: &str = r#"// Package store keeps things.
//
// Second paragraph.
package store

import (
	"fmt"
	str "strings"
	_ "embed"
	. "math"
	"example.com/app/internal/text"
	"github.com/spf13/cobra"
)

// MaxItems is the most a store holds.
const MaxItems = 10

const (
	// Active means the item counts.
	Active Status = iota
	Idle
)

var ErrMissing = errors.New("missing")
var cache, backup map[string]Item

var _ Reader = (*Store)(nil)
var _ Writer = &Store{}

//go:generate stringer -type=Status
type Status int

type Alias = text.Label

// Store is a keyed store.
type Store struct {
	Base
	*text.Label
	items map[string]Item `json:"items"`
}

// Reader reads.
type Reader interface {
	io.Reader
	Sizer
	// Read reads one item.
	Read(key string) (Item, error)
	size() int
}

type Number interface {
	~int | ~float64
}

type Set[T comparable] struct {
	items map[T]struct{}
}

// New makes a store.
func New(name string) *Store {
	s := &Store{items: map[string]Item{}}
	s.init()
	fmt.Println(text.Shout(name), MaxItems)
	return s
}

// Get reads one item.
func (s *Store) Get(key string) (Item, error) {
	s.items[key] = helper(key)
	return s.read(key)
}

func (s Store) read(key string) (Item, error) {
	other := cache
	other.Get(key)
	return Item{}, ErrMissing
}

func (s *Set[T]) Add(x T) { Map[int](x) }

func helper(key string) Item {
	handler := func(x int) { helper2(x) }
	handler(1)
	str.ToUpper(key)
	cobra.Execute()
	return Item{}
}
"#;

#[test]
fn extracts_symbols() {
    let p = parse("internal/store/store.go", SOURCE);
    assert!(!p.has_errors);

    let package = symbol(&p, M);
    assert_eq!(package.kind, SymbolKind::Module);
    assert_eq!(package.signature, "package store");
    assert_eq!(
        package.doc,
        "Package store keeps things.\n\nSecond paragraph."
    );
    assert_eq!((package.start_line, package.end_line), (4, 4));
    assert_eq!(package.parent.as_deref(), Some("example_com::app"));

    let max = symbol(&p, &format!("{M}::MaxItems"));
    assert_eq!(max.kind, SymbolKind::Const);
    assert_eq!(max.visibility, Visibility::Public);
    assert_eq!(max.signature, "const MaxItems = 10");
    assert_eq!(max.doc, "MaxItems is the most a store holds.");

    // A group of constants takes the comment of each spec.
    let active = symbol(&p, &format!("{M}::Active"));
    assert_eq!(active.signature, "const Active Status");
    assert_eq!(active.doc, "Active means the item counts.");
    assert_eq!(symbol(&p, &format!("{M}::Idle")).kind, SymbolKind::Const);

    let missing = symbol(&p, &format!("{M}::ErrMissing"));
    assert_eq!(missing.kind, SymbolKind::Static);
    assert_eq!(missing.signature, "var ErrMissing");
    assert_eq!(
        symbol(&p, &format!("{M}::cache")).visibility,
        Visibility::Crate
    );
    assert_eq!(symbol(&p, &format!("{M}::backup")).kind, SymbolKind::Static);
    // The blank names declare nothing.
    assert!(p.symbols.iter().all(|s| s.name != "_"));

    // A directive is no documentation.
    let status = symbol(&p, &format!("{M}::Status"));
    assert_eq!(status.kind, SymbolKind::TypeAlias);
    assert_eq!(status.signature, "type Status int");
    assert_eq!(status.doc, "");
    let alias = symbol(&p, &format!("{M}::Alias"));
    assert_eq!(alias.kind, SymbolKind::TypeAlias);
    assert_eq!(alias.signature, "type Alias = text.Label");

    let store = symbol(&p, &format!("{M}::Store"));
    assert_eq!(store.kind, SymbolKind::Struct);
    assert_eq!(store.signature, "type Store struct");
    assert_eq!(store.doc, "Store is a keyed store.");
    // Fields are no symbols.
    assert!(p.symbols.iter().all(|s| s.name != "items"));

    let reader = symbol(&p, &format!("{M}::Reader"));
    assert_eq!(reader.kind, SymbolKind::Interface);
    assert_eq!(reader.signature, "type Reader interface");
    let read = symbol(&p, &format!("{M}::Reader::Read"));
    assert_eq!(read.kind, SymbolKind::Method);
    assert_eq!(read.signature, "Read(key string) (Item, error)");
    assert_eq!(read.doc, "Read reads one item.");
    assert_eq!(
        symbol(&p, &format!("{M}::Reader::size")).visibility,
        Visibility::Crate
    );

    let set = symbol(&p, &format!("{M}::Set"));
    assert_eq!(set.signature, "type Set[T comparable] struct");

    let new = symbol(&p, &format!("{M}::New"));
    assert_eq!(new.kind, SymbolKind::Function);
    assert_eq!(new.signature, "func New(name string) *Store");
    assert_eq!(new.doc, "New makes a store.");
    assert_eq!(new.parent.as_deref(), Some(M));
    assert_eq!(
        symbol(&p, &format!("{M}::helper")).visibility,
        Visibility::Crate
    );
}

#[test]
fn a_method_belongs_to_its_receiver_type() {
    let p = parse("internal/store/store.go", SOURCE);
    // Pointer and value receivers alike, and a generic one.
    let get = symbol(&p, &format!("{M}::Store::Get"));
    assert_eq!(get.kind, SymbolKind::Method);
    assert_eq!(get.parent.as_deref(), Some(format!("{M}::Store").as_str()));
    assert_eq!(
        get.signature,
        "func (s *Store) Get(key string) (Item, error)"
    );
    assert_eq!(get.visibility, Visibility::Public);
    assert_eq!(get.doc, "Get reads one item.");
    let read = symbol(&p, &format!("{M}::Store::read"));
    assert_eq!(
        read.signature,
        "func (s Store) read(key string) (Item, error)"
    );
    assert_eq!(read.visibility, Visibility::Crate);
    let add = symbol(&p, &format!("{M}::Set::Add"));
    assert_eq!(add.signature, "func (s *Set[T]) Add(x T)");
}

#[test]
fn extracts_imports() {
    let p = parse("internal/store/store.go", SOURCE);
    let has = |path: &[&str], alias: &str, glob: bool| {
        p.uses
            .iter()
            .any(|u| u.path == path && u.alias == alias && u.glob == glob)
    };
    assert!(has(&["fmt"], "fmt", false));
    // An alias is the name the file uses.
    assert!(has(&["strings"], "str", false));
    // A blank import binds nothing; a dot import opens the package.
    assert!(has(&["embed"], "", false));
    assert!(has(&["math"], "", true));
    assert!(has(
        &["example.com", "app", "internal", "text"],
        "text",
        false
    ));
    assert!(has(&["github.com", "spf13", "cobra"], "cobra", false));
    assert!(p.uses.iter().all(|u| u.scope == M));
}

#[test]
fn an_import_goes_by_the_name_its_package_declares() {
    let names = |path: &str| (path == "example.com/app/db").then(|| "sqlstore".to_string());
    let p = parse_go(
            "a.go",
            "package a\nimport \"example.com/app/db\"\nimport \"github.com/go-chi/chi/v5\"\nfunc f() { sqlstore.Open(); chi.NewRouter() }\n",
            "a",
            &names,
        )
        .unwrap();
    let aliases: Vec<&str> = p.uses.iter().map(|u| u.alias.as_str()).collect();
    assert_eq!(aliases, ["sqlstore", "chi"]);
    let call = |path: &[&str]| p.calls.iter().find(|c| c.path == path);
    assert!(!call(&["sqlstore", "Open"]).unwrap().method);
    assert!(!call(&["chi", "NewRouter"]).unwrap().method);
}

#[test]
fn extracts_calls() {
    let p = parse("internal/store/store.go", SOURCE);
    let call = |caller: &str, path: &[&str]| {
        p.calls
            .iter()
            .find(|c| c.caller == format!("{M}::{caller}") && c.path == path)
            .unwrap_or_else(|| panic!("missing call {caller} -> {path:?}"))
    };
    // Through an import name, standard library and repository alike.
    assert!(!call("New", &["text", "Shout"]).method);
    assert!(!call("New", &["fmt", "Println"]).method);
    // A call on the receiver of the method is a call on its type.
    let on_receiver = call("New", &["init"]);
    assert!(on_receiver.method && on_receiver.self_type.is_none());
    let read = call("Store::Get", &["read"]);
    assert!(read.method);
    assert_eq!(
        read.self_type.as_deref(),
        Some(format!("{M}::Store").as_str())
    );
    // A bare name is a package-level function.
    assert!(!call("Store::Get", &["helper"]).method);
    // A variable of unknown type: a method on an unknown receiver.
    let unknown = call("Store::read", &["Get"]);
    assert!(unknown.method && unknown.self_type.is_none());
    // A generic function, with its type arguments.
    assert!(!call("Set::Add", &["Map"]).method);
    // A closure called through its variable is no call of the package.
    assert!(
        !p.calls
            .iter()
            .any(|c| c.caller == format!("{M}::helper") && c.path == ["handler"])
    );
    assert!(!call("helper", &["str", "ToUpper"]).method);
    assert!(!call("helper", &["cobra", "Execute"]).method);
    // What a closure calls belongs to the function around it.
    assert!(!call("helper", &["helper2"]).method);
    // A builtin is no call.
    assert!(
        p.calls
            .iter()
            .all(|c| c.path != ["make"] && c.path != ["len"])
    );
}

#[test]
fn a_call_knows_where_it_stands() {
    let source = "package p\nfunc run() {\n\tthird(second(first()))\n\tx.alpha().beta()\n}\n";
    let p = parse_go("p/a.go", source, "p", &|_| None).unwrap();
    let mut calls: Vec<(u32, &str)> = p
        .calls
        .iter()
        .map(|c| (c.at, c.path[c.path.len() - 1].as_str()))
        .collect();
    calls.sort();
    for (at, name) in &calls {
        assert!(source[*at as usize..].starts_with(name), "{name} at {at}");
    }
    let names: Vec<&str> = calls.iter().map(|(_, n)| *n).collect();
    assert_eq!(names, ["third", "second", "first", "alpha", "beta"]);
}

#[test]
fn names_bound_in_a_function_are_not_package_names() {
    let source = "package p\nvar limit = 3\nfunc run(cache int) int {\n\tlimit := 1\n\tfor i, v := range xs { use(i, v) }\n\treturn cache + limit + total\n}\n";
    let p = parse_go("p/a.go", source, "p", &|_| None).unwrap();
    let values: Vec<Vec<&str>> = p
        .value_refs
        .iter()
        .filter(|v| v.from == "p::run")
        .map(|v| v.path.iter().map(String::as_str).collect())
        .collect();
    // `total` is the one name nothing binds; `xs` is read too.
    assert!(values.contains(&vec!["total"]));
    assert!(values.contains(&vec!["xs"]));
    assert!(!values.contains(&vec!["limit"]));
    assert!(!values.contains(&vec!["cache"]));
    assert!(!values.contains(&vec!["i"]) && !values.contains(&vec!["v"]));
}

#[test]
fn a_value_through_an_import_is_a_path() {
    let source =
        "package p\nimport \"example.com/cfg\"\nfunc run() int { return cfg.Limit + x.field }\n";
    let p = parse_go("p/a.go", source, "p", &|_| None).unwrap();
    assert!(
        p.value_refs
            .iter()
            .any(|v| v.from == "p::run" && v.path == ["cfg", "Limit"])
    );
    assert!(p.value_refs.iter().all(|v| v.path != ["field"]));
}

#[test]
fn extracts_embedding_as_inheritance() {
    let p = parse("internal/store/store.go", SOURCE);
    let supers = |ty: &[&str]| -> Vec<Vec<String>> {
        p.impls
            .iter()
            .filter(|i| i.type_path == ty)
            .filter_map(|i| i.trait_path.clone())
            .collect()
    };
    // A struct embeds a type of the package and a pointer to another's.
    assert_eq!(
        supers(&["Store"]),
        [
            vec!["Reader"],
            vec!["Writer"],
            vec!["Base"],
            vec!["text", "Label"]
        ]
    );
    // An interface embeds interfaces; a union is a constraint.
    assert_eq!(supers(&["Reader"]), [vec!["io", "Reader"], vec!["Sizer"]]);
    assert!(supers(&["Number"]).is_empty());
    assert!(
        p.type_refs
            .iter()
            .any(|t| t.from == format!("{M}::Store") && t.path == ["text", "Label"])
    );
    assert!(
        p.type_refs
            .iter()
            .any(|t| t.from == format!("{M}::Store") && t.path == ["Item"])
    );
    // A type parameter and a predeclared type are no references.
    assert!(
        !p.type_refs
            .iter()
            .any(|t| t.from == format!("{M}::Set") && t.path == ["T"])
    );
    assert!(
        p.type_refs
            .iter()
            .all(|t| t.path != ["string"] && t.path != ["error"])
    );
}

#[test]
fn a_struct_literal_key_is_no_value() {
    let source = "package p\nvar db = 1\nfunc New() *Store { return &Store{db: 2, other: db} }\n";
    let p = parse_go("p/a.go", source, "p", &|_| None).unwrap();
    let names: Vec<&str> = p
        .value_refs
        .iter()
        .filter(|v| v.from == "p::New")
        .map(|v| v.path[0].as_str())
        .collect();
    // Only the value `db`, never the key.
    assert_eq!(names, ["db"]);
    assert!(
        p.type_refs
            .iter()
            .any(|t| t.from == "p::New" && t.path == ["Store"])
    );
}

#[test]
fn marks_generated_files() {
    let source = "// Code generated by protoc-gen-go. DO NOT EDIT.\n// source: a.proto\n\npackage pb\n\ntype Msg struct{}\n\nfunc (m *Msg) Reset() {}\n";
    let p = parse_go("pb/a.pb.go", source, "pb", &|_| None).unwrap();
    assert_eq!(symbol(&p, "pb::Msg").attrs, [GENERATED_ATTR]);
    assert_eq!(symbol(&p, "pb::Msg::Reset").attrs, [GENERATED_ATTR]);
    // The package itself belongs to every file of the folder.
    assert!(symbol(&p, "pb").attrs.is_empty());
    let plain = parse_go(
        "pb/b.go",
        "package pb\n\ntype Other struct{}\n",
        "pb",
        &|_| None,
    )
    .unwrap();
    assert!(symbol(&plain, "pb::Other").attrs.is_empty());
    let late = parse_go(
        "pb/c.go",
        "package pb\n\n// Code generated by hand. DO NOT EDIT.\ntype X struct{}\n",
        "pb",
        &|_| None,
    )
    .unwrap();
    assert!(symbol(&late, "pb::X").attrs.is_empty());
}

#[test]
fn an_external_test_package_is_a_module_of_its_own() {
    let source = "package store_test\n\nimport \"testing\"\n\nfunc TestNew(t *testing.T) {}\n";
    let p = parse_go("internal/store/store_test.go", source, M, &|_| None).unwrap();
    let module = symbol(&p, &format!("{M}_test"));
    assert_eq!(module.signature, "package store_test");
    assert_eq!(
        symbol(&p, &format!("{M}_test::TestNew")).kind,
        SymbolKind::Function
    );
    // An in-package test file stays in the package.
    let inside = parse_go(
        "internal/store/a_test.go",
        "package store\nfunc TestA(t *testing.T) {}\n",
        M,
        &|_| None,
    )
    .unwrap();
    assert_eq!(
        symbol(&inside, &format!("{M}::TestA")).kind,
        SymbolKind::Function
    );
}

#[test]
fn names_a_file_with_no_module_by_its_package_clause() {
    let p = parse_go("main.go", "package tool\nfunc main() {}\n", "", &|_| None).unwrap();
    assert_eq!(symbol(&p, "tool::main").kind, SymbolKind::Function);
    assert_eq!(symbol(&p, "tool").signature, "package tool");
}

#[test]
fn reads_the_package_clause_without_a_parser() {
    assert_eq!(package_name("package store\n"), Some("store"));
    assert_eq!(
        package_name("// Copyright\n/* block\n package x */\n\npackage db // d\n"),
        Some("db")
    );
    assert_eq!(package_name("import \"x\"\n"), None);
    assert_eq!(package_name(""), None);
}

#[test]
fn leaves_documentation_of_a_neighbour_alone() {
    let source = "package p\n\nconst A = 1 // about A\nconst B = 2\n\n// stray\n\n// Doc of C.\nfunc C() {}\n";
    let p = parse_go("p/a.go", source, "p", &|_| None).unwrap();
    assert_eq!(symbol(&p, "p::B").doc, "");
    assert_eq!(symbol(&p, "p::C").doc, "Doc of C.");
}

#[test]
fn a_syntax_error_is_reported() {
    let p = parse_go("p/a.go", "package p\nfunc (", "p", &|_| None).unwrap();
    assert!(p.has_errors);
}
