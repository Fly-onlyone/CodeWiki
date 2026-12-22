use super::*;
use cw_core::Symbol;

fn repo_include(spec: &str, quoted: bool) -> Include {
    match (spec, quoted) {
        ("util.h", true) => Include::Repo(vec!["util".into()]),
        ("fmt/core.h", false) => Include::Library {
            package: "fmt".into(),
            name: "core.h".into(),
        },
        _ => Include::Unknown,
    }
}

fn parse(file: &str, source: &str) -> ParsedFile {
    let cpp = !file.ends_with(".c");
    let module = file
        .rsplit_once('.')
        .map_or(file, |(m, _)| m)
        .replace('/', "::");
    let input = CInput {
        module: &module,
        cpp,
        include: &repo_include,
    };
    parse_c(file, source, &input).unwrap()
}

fn sym<'a>(parsed: &'a ParsedFile, qualified: &str) -> &'a Symbol {
    parsed
        .symbols
        .iter()
        .find(|s| s.qualified == qualified)
        .unwrap_or_else(|| {
            let all: Vec<_> = parsed
                .symbols
                .iter()
                .map(|s| format!("{} {:?}", s.qualified, s.kind))
                .collect();
            panic!("no {qualified} in {all:#?}")
        })
}

fn kinds(parsed: &ParsedFile) -> Vec<String> {
    parsed
        .symbols
        .iter()
        .map(|s| format!("{} {:?}", s.qualified, s.kind))
        .collect()
}

fn has_attr(symbol: &Symbol, attr: &str) -> bool {
    symbol.attrs.iter().any(|a| a == attr)
}

fn calls(parsed: &ParsedFile, caller: &str) -> Vec<(Vec<String>, bool)> {
    let mut found: Vec<_> = parsed
        .calls
        .iter()
        .filter(|c| c.caller == caller)
        .map(|c| (c.path.clone(), c.method))
        .collect();
    found.sort();
    found
}

fn path(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|p| p.to_string()).collect()
}

#[test]
fn maps_the_declarations_of_c() {
    let p = parse(
        "src/buf.c",
        r#"#include <stdio.h>
#define BUF_MAX 64
#define BUF_SQ(x) ((x) * (x))
#define BUF_H
#define BUF_FLAG

/* A buffer. */
struct buf { int len; char *data; };
union value { int i; float f; };
enum color { RED, GREEN = 2 };
typedef struct { int x; } point_t;
typedef struct node { struct node *next; } node;
typedef struct opaque opaque_t;
typedef int (*callback_t)(int);
typedef unsigned long ulong_t;

int counter;
static int hidden = 1;
const int LIMIT = 10;
extern int shared;
int (*handler)(int) = 0;

int add(int a, int b);
/** Add two numbers. */
int add(int a, int b) { return a + b; }
static void local(void) {}
struct buf *buf_new(void);
"#,
    );
    assert!(!p.has_errors);
    let k = kinds(&p);
    for expected in [
        "src::buf Module",
        "src::buf::BUF_MAX Const",
        "src::buf::BUF_SQ Macro",
        "src::buf::buf Struct",
        "src::buf::value Union",
        "src::buf::color Enum",
        "src::buf::color::RED Const",
        "src::buf::color::GREEN Const",
        // An anonymous struct takes the name of its typedef.
        "src::buf::point_t Struct",
        // `typedef struct node {} node;` is one name.
        "src::buf::node Struct",
        "src::buf::opaque_t TypeAlias",
        "src::buf::callback_t TypeAlias",
        "src::buf::ulong_t TypeAlias",
        "src::buf::counter Static",
        "src::buf::hidden Static",
        "src::buf::LIMIT Const",
        "src::buf::shared Static",
        "src::buf::handler Static",
        "src::buf::add Function",
        "src::buf::local Function",
        "src::buf::buf_new Function",
    ] {
        assert!(k.contains(&expected.to_string()), "{expected} in {k:#?}");
    }
    // An include guard and a flag are no symbols.
    assert!(
        !k.iter()
            .any(|s| s.contains("BUF_H") || s.contains("BUF_FLAG"))
    );
    assert_eq!(sym(&p, "src::buf::hidden").visibility, Visibility::Private);
    assert_eq!(sym(&p, "src::buf::counter").visibility, Visibility::Public);
    assert!(has_attr(sym(&p, "src::buf::shared"), DECLARATION_ATTR));
    assert!(!has_attr(sym(&p, "src::buf::counter"), DECLARATION_ATTR));
    assert!(has_attr(sym(&p, "src::buf::opaque_t"), DECLARATION_ATTR));
    // A function prototype and its definition: both are parsed, the
    // scan makes one of them.
    let adds: Vec<_> = p
        .symbols
        .iter()
        .filter(|s| s.qualified == "src::buf::add")
        .collect();
    assert_eq!(adds.len(), 2);
    assert!(has_attr(adds[0], DECLARATION_ATTR) && !has_attr(adds[1], DECLARATION_ATTR));
    assert_eq!(adds[1].doc, "Add two numbers.");
    assert_eq!(adds[1].signature, "int add(int a, int b)");
    assert_eq!(sym(&p, "src::buf::buf").doc, "A buffer.");
    assert_eq!(sym(&p, "src::buf::BUF_MAX").signature, "#define BUF_MAX 64");
    assert_eq!(
        sym(&p, "src::buf::BUF_SQ").signature,
        "#define BUF_SQ(x) ((x) * (x))"
    );
    assert_eq!(sym(&p, "src::buf::local").visibility, Visibility::Private);
}

#[test]
fn maps_the_declarations_of_cpp() {
    let p = parse(
        "src/shape.hpp",
        r#"#pragma once
#include <vector>

namespace geo::detail {

/// Anything with an area.
class Shape : public Base, protected Other<int> {
public:
    Shape(int id);
    virtual ~Shape();
    virtual double area() const = 0;
    bool operator==(const Shape& other) const;
    static const int kMax = 3;
    int id() const { return id_; }
protected:
    void touch();
private:
    int id_;
};

struct Point { int x, y; void move(); };
enum class Mode { On, Off };
using Points = std::vector<Point>;
typedef Point P2;

template <typename T>
class Box {
public:
    T get() const;
};

template <typename T>
T clamp(T v, T lo, T hi);

template <>
class Box<int> { public: int get() const { return 1; } };

namespace { int hidden = 3; void helper() {} }
inline namespace v2 { void api(); }

}  // namespace geo::detail
"#,
    );
    assert!(!p.has_errors, "{:?}", kinds(&p));
    let k = kinds(&p);
    for expected in [
        "src::shape::Shape Class",
        "src::shape::Shape::Shape Method",
        "src::shape::Shape::~Shape Method",
        "src::shape::Shape::area Method",
        "src::shape::Shape::operator== Method",
        "src::shape::Shape::kMax Const",
        "src::shape::Shape::id Method",
        "src::shape::Shape::touch Method",
        "src::shape::Point Struct",
        "src::shape::Point::move Method",
        "src::shape::Mode Enum",
        "src::shape::Mode::On Const",
        "src::shape::Points TypeAlias",
        "src::shape::P2 TypeAlias",
        "src::shape::Box Class",
        "src::shape::Box::get Method",
        "src::shape::clamp Function",
        "src::shape::hidden Static",
        "src::shape::helper Function",
        "src::shape::api Function",
    ] {
        assert!(k.contains(&expected.to_string()), "{expected} in {k:#?}");
    }
    // A specialization is no new symbol.
    assert_eq!(
        p.symbols.iter().filter(|s| s.name == "Box").count(),
        1,
        "{k:#?}"
    );
    // The namespace is an attribute; the anonymous one is private.
    let shape = sym(&p, "src::shape::Shape");
    assert!(has_attr(shape, "namespace:geo::detail"));
    assert_eq!(shape.doc, "Anything with an area.");
    assert_eq!(
        shape.signature,
        "class Shape : public Base, protected Other<int>"
    );
    assert_eq!(
        sym(&p, "src::shape::hidden").visibility,
        Visibility::Private
    );
    assert_eq!(
        sym(&p, "src::shape::helper").visibility,
        Visibility::Private
    );
    assert_eq!(sym(&p, "src::shape::api").visibility, Visibility::Public);
    // Access specifiers: a class is private by default, a struct public.
    assert_eq!(
        sym(&p, "src::shape::Shape::area").visibility,
        Visibility::Public
    );
    assert_eq!(
        sym(&p, "src::shape::Shape::touch").visibility,
        Visibility::Crate
    );
    assert_eq!(
        sym(&p, "src::shape::Point::move").visibility,
        Visibility::Public
    );
    assert!(has_attr(sym(&p, "src::shape::Shape::~Shape"), "destructor"));
    assert!(has_attr(sym(&p, "src::shape::Shape::area"), "virtual"));
    assert!(has_attr(sym(&p, "src::shape::clamp"), "template"));
    // Base classes are the edge inheritance is.
    let bases: Vec<_> = p
        .impls
        .iter()
        .filter(|i| i.type_path == ["Shape"])
        .map(|i| i.trait_path.clone().unwrap())
        .collect();
    assert_eq!(bases, [path(&["Base"]), path(&["Other"])]);
}

#[test]
fn a_class_of_pure_virtual_members_is_an_interface() {
    let p = parse(
        "src/api.hpp",
        "class Reader { public: virtual ~Reader() = default; virtual int read() = 0; virtual void close() = 0; };\n\
             class Partial { public: virtual int a() = 0; int b() { return 1; } };\n\
             class Plain { public: int a(); int n; };\n\
             struct Stateful { virtual void f() = 0; int count; };\n",
    );
    assert_eq!(sym(&p, "src::api::Reader").kind, SymbolKind::Interface);
    // Abstract, but with a body: still a class, marked abstract.
    let partial = sym(&p, "src::api::Partial");
    assert_eq!(partial.kind, SymbolKind::Class);
    assert!(has_attr(partial, "abstract"));
    assert_eq!(sym(&p, "src::api::Plain").kind, SymbolKind::Class);
    assert_eq!(sym(&p, "src::api::Stateful").kind, SymbolKind::Struct);
}

#[test]
fn out_of_line_definitions_name_their_class() {
    let p = parse(
        "src/shape.cpp",
        r#"#include "util.h"
namespace geo {
Shape::Shape(int id) : id_(id) { util_init(); }
Shape::~Shape() {}
double Shape::area() const { return helper(); }
bool Shape::operator==(const Shape& o) const { return id_ == o.id_; }
template <typename T>
T Box<T>::get() const { return value_; }
Outer::Inner::Inner() {}
void ns::free_fn() {}
int Shape::count = 0;
}
"#,
    );
    for (name, class) in [
        ("Shape", "Shape"),
        ("~Shape", "Shape"),
        ("area", "Shape"),
        ("operator==", "Shape"),
        ("get", "Box"),
        ("Inner", "Inner"),
        ("free_fn", "ns"),
    ] {
        let q = format!("src::shape::{class}::{name}");
        let symbol = sym(&p, &q);
        assert_eq!(symbol.kind, SymbolKind::Method, "{q}");
        assert!(has_attr(symbol, &format!("{OUTLINE_ATTR}{class}")), "{q}");
        assert!(!has_attr(symbol, DECLARATION_ATTR), "{q}");
    }
    let count = sym(&p, "src::shape::Shape::count");
    assert_eq!(count.kind, SymbolKind::Static);
    // What the bodies call belongs to the method.
    assert_eq!(
        calls(&p, "src::shape::Shape::Shape"),
        [(path(&["util_init"]), false)]
    );
    assert_eq!(
        calls(&p, "src::shape::Shape::area"),
        [(path(&["helper"]), false)]
    );
}

#[test]
fn reads_includes_as_modules_and_libraries() {
    let p = parse(
        "lib/net.c",
        "#include \"util.h\"\n#include <fmt/core.h>\n#include <vector>\n#include \"missing.h\"\n#include MACRO_HEADER\n",
    );
    assert_eq!(p.uses.len(), 2);
    assert_eq!(p.uses[0].path, ["util"]);
    assert!(p.uses[0].glob);
    assert_eq!(p.uses[0].scope, "lib::net");
    assert_eq!(p.uses[1].path, ["fmt"]);
    assert_eq!(p.uses[1].external, "core.h");
}

#[test]
fn reads_calls_in_c_and_cpp() {
    let p = parse(
        "src/run.cpp",
        r#"
struct Job { int n; };
void Job::go() {
    helper(1);
    ns::util(2);
    Job::make();
    this->step();
    other.size();
    ptr->push_back(3);
    Job j(4);
    Job k{5};
    auto* q = new Job(6);
    Widget::create<int>(7);
    LOG("x", MAX_SIZE);
    auto f = [](int x) { return inner(x); };
}
"#,
    );
    let owner = "src::run::Job::go";
    let found = calls(&p, owner);
    for expected in [
        (path(&["helper"]), false),
        (path(&["ns", "util"]), false),
        (path(&["Job", "make"]), false),
        (path(&["step"]), true),
        (path(&["size"]), true),
        (path(&["push_back"]), true),
        (path(&["Job", "Job"]), false),
        (path(&["Widget", "create"]), false),
        (path(&["LOG"]), false),
        (path(&["inner"]), false),
    ] {
        assert!(found.contains(&expected), "{expected:?} in {found:#?}");
    }
    // `this->step()` knows its class.
    let step = p.calls.iter().find(|c| c.path == ["step"]).unwrap();
    assert_eq!(step.self_type.as_deref(), Some("src::run::Job"));
    // A constant used in a call's arguments is a value reference.
    assert!(
        p.value_refs
            .iter()
            .any(|v| v.from == owner && v.path == ["MAX_SIZE"])
    );
    assert!(
        p.type_refs
            .iter()
            .any(|t| t.from == owner && t.path == ["Job"])
    );
}

#[test]
fn reads_every_branch_of_the_preprocessor() {
    let p = parse(
        "src/plat.c",
        "#ifdef _WIN32\nint plat(void) { return 1; }\n#define NAME \"win\"\n#elif defined(__linux__)\nint plat(void) { return 2; }\n#else\nint plat(void) { return 3; }\nstatic int other;\n#endif\n#if 0\nint dead_branch(void);\n#endif\n",
    );
    let plats = p
        .symbols
        .iter()
        .filter(|s| s.qualified == "src::plat::plat")
        .count();
    // Every branch is parsed; the scan keeps one.
    assert_eq!(plats, 3);
    assert_eq!(sym(&p, "src::plat::NAME").kind, SymbolKind::Const);
    assert_eq!(sym(&p, "src::plat::other").kind, SymbolKind::Static);
    assert_eq!(sym(&p, "src::plat::dead_branch").kind, SymbolKind::Function);
}

#[test]
fn finds_the_test_macros_of_each_framework() {
    let gtest = parse(
        "tests/list_test.cc",
        "TEST(List, Push) { List l; l.push(1); EXPECT_EQ(l.size(), 1); }\n\
             TEST_F(Fixture, Reads) { run(); }\n\
             TEST_P(Params, Cases) {}\n\
             TYPED_TEST(Typed, Works) {}\n",
    );
    let push = sym(&gtest, "tests::list_test::List_Push");
    assert_eq!(push.kind, SymbolKind::Function);
    assert!(has_attr(push, TEST_ATTR));
    assert!(has_attr(push, "test-framework:gtest"));
    assert!(has_attr(push, "test-name:List.Push"));
    assert!(has_attr(push, "test-suite:List"));
    // What the body calls belongs to the test.
    assert!(
        calls(&gtest, "tests::list_test::List_Push")
            .iter()
            .any(|(path, _)| path == &["EXPECT_EQ"])
    );
    assert!(has_attr(
        sym(&gtest, "tests::list_test::Fixture_Reads"),
        "test-name:Fixture.Reads"
    ));
    assert!(has_attr(
        sym(&gtest, "tests::list_test::Params_Cases"),
        "test-name:Params.Cases"
    ));
    assert!(has_attr(
        sym(&gtest, "tests::list_test::Typed_Works"),
        "test-name:Typed.Works"
    ));
    // The names of the test are no types the code uses.
    for name in [
        "Suite", "Fixture", "Params", "Cases", "Typed", "Works", "Reads",
    ] {
        assert!(
            !gtest.type_refs.iter().any(|t| t.path == [name]),
            "{:?}",
            gtest.type_refs
        );
    }

    let catch = parse(
        "tests/map_test.cpp",
        "TEST_CASE(\"map inserts\", \"[map]\") { insert(); }\n\
             SCENARIO(\"a map is read\") { GIVEN(\"a map\") { } }\n\
             TEST_CASE_METHOD(Fixture, \"fixture case\") { run(); }\n",
    );
    let inserts = sym(&catch, "tests::map_test::map_inserts");
    assert!(has_attr(inserts, "test-framework:catch"));
    assert!(has_attr(inserts, "test-name:map inserts"));
    assert!(calls(&catch, "tests::map_test::map_inserts").contains(&(path(&["insert"]), false)));
    assert!(has_attr(
        sym(&catch, "tests::map_test::a_map_is_read"),
        "test-name:a map is read"
    ));
    assert!(has_attr(
        sym(&catch, "tests::map_test::fixture_case"),
        "test-suite:Fixture"
    ));

    let boost = parse(
        "test/b.cpp",
        "BOOST_AUTO_TEST_CASE(adds_up) { BOOST_CHECK(1); }\nBOOST_FIXTURE_TEST_CASE(with_fixture, Fix) {}\n",
    );
    let adds = sym(&boost, "test::b::adds_up");
    assert!(has_attr(adds, "test-framework:boost"));
    assert!(has_attr(adds, "test-name:adds_up"));
    assert!(has_attr(sym(&boost, "test::b::with_fixture"), TEST_ATTR));

    // The C grammar reads the same macros.
    let c = parse("tests/t.c", "TEST(Suite, Case) { check(); }\n");
    assert!(has_attr(
        sym(&c, "tests::t::Suite_Case"),
        "test-name:Suite.Case"
    ));
}

#[test]
fn reads_the_comment_above_a_declaration() {
    let p = parse(
        "src/doc.c",
        "// First line.\n// Second line.\nint a(void);\n\n// Detached.\n\nint b(void);\n/** Block doc. */\nint c(void);\n/// Triple.\nint d(void);\nint e(void); // trailing\nint f(void);\n/* Copyright 2020 Someone. License: MIT. */\nint g(void);\n//////////\nint h(void);\n",
    );
    assert_eq!(sym(&p, "src::doc::a").doc, "First line.\nSecond line.");
    assert_eq!(sym(&p, "src::doc::b").doc, "");
    assert_eq!(sym(&p, "src::doc::c").doc, "Block doc.");
    assert_eq!(sym(&p, "src::doc::d").doc, "Triple.");
    // A comment on the line of the declaration before belongs to that one.
    assert_eq!(sym(&p, "src::doc::f").doc, "");
    // A license and a line of slashes describe nothing.
    assert_eq!(sym(&p, "src::doc::g").doc, "");
    assert_eq!(sym(&p, "src::doc::h").doc, "");
    // The documentation of a file is what says so.
    let file = parse("src/f.h", "//! The f module.\n//! More.\nint a(void);\n");
    assert_eq!(sym(&file, "src::f").doc, "The f module.\nMore.");
    let license = parse("src/g.h", "/* Copyright (c) 2020 */\nint a(void);\n");
    assert_eq!(sym(&license, "src::g").doc, "");
    let tagged = parse(
        "src/h.h",
        "/**\n * @file h.h\n * Helpers.\n */\nint a(void);\n",
    );
    assert!(sym(&tagged, "src::h").doc.contains("Helpers."));
}

#[test]
fn code_the_grammar_cannot_read_still_gives_what_stands() {
    // Macros that wrap a declaration are no C: the grammar recovers.
    let p = parse(
        "src/macro.h",
        "FT_BEGIN_HEADER\nFT_EXPORT( int ) api_call( int a );\nstatic inline int ok(void) { return 0; }\nFT_END_HEADER\n",
    );
    // The lone macros are set aside and the one around the type is
    // unwrapped, so that the grammar reads what stands.
    assert!(!p.has_errors);
    assert_eq!(sym(&p, "src::macro::api_call").kind, SymbolKind::Function);
    assert_eq!(
        sym(&p, "src::macro::api_call").signature,
        "int api_call( int a )"
    );
    assert_eq!(sym(&p, "src::macro::ok").kind, SymbolKind::Function);
    // A name in a list is no macro on a line of its own.
    let list = parse(
        "src/list.h",
        "enum e {\n    FIRST_ONE,\n    LAST_ONE\n};\nint x[] = {\n    ONE_CONST,\n    TWO_CONST\n};\n",
    );
    assert!(!list.has_errors);
    assert!(
        list.symbols
            .iter()
            .any(|s| s.qualified == "src::list::e::LAST_ONE")
    );
    // Namespace macros around declarations of a class.
    let namespaced = parse(
        "src/ns.cc",
        "#include \"ns.h\"\n\nBSSL_NAMESPACE_BEGIN\n\nCERT::CERT(int a) : m(a) {}\n\nBSSL_NAMESPACE_END\n",
    );
    assert_eq!(
        sym(&namespaced, "src::ns::CERT::CERT").kind,
        SymbolKind::Method
    );
    assert!(!namespaced.symbols.iter().any(|s| s.name == "m"));
}

/// A header whose include guard holds `count` includes, as an umbrella
/// header does.
fn umbrella(count: usize) -> String {
    let mut text = String::from("#ifndef ALL_H\n#define ALL_H\n");
    for i in 0..count {
        text.push_str(&format!("#include \"h{i}.h\"\n"));
    }
    text.push_str("int last(int x);\n#endif\n");
    text
}

#[test]
fn a_branch_of_many_lines_lists_its_lines_once() {
    for count in [1_000, 2_000] {
        SIBLINGS_LISTED.with(|n| n.set(0));
        let parsed = parse("src/all.h", &umbrella(count));
        assert!(!parsed.has_errors);
        assert_eq!(sym(&parsed, "src::all::last").kind, SymbolKind::Function);
        // Listing the branch for each of its lines lists it `count` times.
        let listed = SIBLINGS_LISTED.with(std::cell::Cell::get);
        assert!(
            listed <= 2 * count + 10,
            "{listed} nodes listed for {count} lines"
        );
    }
}

/// What a test file declares and calls, without the places.
fn tests_seen(parsed: &ParsedFile) -> (Vec<String>, Vec<String>) {
    let mut symbols: Vec<String> = parsed
        .symbols
        .iter()
        .filter(|s| s.kind != SymbolKind::Module)
        .map(|s| format!("{} {:?} {:?}", s.qualified, s.kind, s.attrs))
        .collect();
    symbols.sort();
    let mut called: Vec<String> = parsed
        .calls
        .iter()
        .map(|c| format!("{} -> {:?}", c.caller, c.path))
        .collect();
    called.sort();
    (symbols, called)
}

#[test]
fn a_test_macro_in_a_branch_keeps_its_block() {
    let body = "TEST_CASE(\"map inserts\", \"[map]\") { insert(); }\n\
                SCENARIO(\"a map is read\") { read(); }\n\
                TEST(List, Push) { push(); }\n";
    let plain = parse("tests/map_test.cpp", body);
    let inserts = sym(&plain, "tests::map_test::map_inserts");
    assert!(has_attr(inserts, "test-framework:catch"));
    assert!(calls(&plain, "tests::map_test::map_inserts").contains(&(path(&["insert"]), false)));
    let wrapped = [
        format!("#ifdef WITH_TESTS\n{body}#endif\n"),
        format!("#ifndef MAP_TEST_H\n#define MAP_TEST_H\n{body}#endif\n"),
        format!("#if 0\nint skipped(void);\n#else\n{body}#endif\n"),
        format!("#ifndef G\n#define G\n#ifdef WITH_TESTS\n{body}#endif\n#endif\n"),
    ];
    let wanted = tests_seen(&plain);
    for text in &wrapped {
        let parsed = parse("tests/map_test.cpp", text);
        let (mut symbols, called) = tests_seen(&parsed);
        symbols.retain(|s| !s.starts_with("tests::map_test::skipped "));
        assert_eq!((symbols, called), wanted, "{text}");
    }
}
