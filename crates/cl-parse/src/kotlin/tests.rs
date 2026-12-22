use super::*;

const SOURCE: &str = r#"@file:JvmName("AppKt")
package com.acme.app

import com.acme.text.Label
import com.acme.text.*
import com.acme.text.Words as W
import com.acme.text.Words.Companion.pad
import com.acme.util.shout
import kotlinx.coroutines.launch
import java.util.Locale

/**
 * The application.
 *
 * Second paragraph.
 */
@Deprecated("old")
data class App(val label: Label, private var count: Int = LIMIT) : Base(label), Named<String>, Runnable {
    companion object Factory {
        const val MAX = 3
        val names = listOf("a")

        /** Makes one. */
        fun create(): App = App(Label("x"))
    }

    private val inner: Inner = Inner()

    constructor(count: Int) : this(Label("n"), count)

    override fun run() {
        val text = shout(name())
        val made = Label(text)
        this.helper(made, MAX)
        made.show()
        W.pad(text, count = 2)
        create()
        App.create()
        items.map { it.trim() }.forEach { launch { show2(it) } }
        text.loud()
        ArrayList<String>(10)
        val f = ::helper
    }

    protected fun name(): String = "app"

    internal fun helper(l: Label, n: Int) {}

    private class Inner : Label("i") {
        fun make(): Inner = Inner()
    }
}

sealed interface Shape

fun interface Handler {
    fun handle(x: Int): Int
}

enum class Color(val rgb: Int) : Named<String> {
    RED(1),
    GREEN(2) {
        override fun name() = "g"
    };

    override fun name() = "c"
}

object Registry : Base() {
    val all = mutableListOf<Label>()
    var last: Label? = null

    @JvmStatic
    fun main(args: Array<String>) {
        Color.RED.name()
    }
}

typealias Names = List<String>

/** Shouts. */
fun String.loud(): String = this.uppercase(Locale.ROOT)

fun <T : Comparable<T>> List<T>.second(): T = this[1]

val LIMIT = 5
private var counter: Int = 0
const val GREETING = "hi"

fun main() {
    println("hi")
}

annotation class Marker
"#;

fn parsed() -> ParsedFile {
    parse_kotlin("src/main/kotlin/com/acme/app/App.kt", SOURCE).unwrap()
}

fn symbol<'a>(p: &'a ParsedFile, q: &str) -> &'a cw_core::Symbol {
    p.symbols
        .iter()
        .find(|s| s.qualified == q)
        .unwrap_or_else(|| panic!("missing symbol {q}"))
}

#[test]
fn extracts_declarations() {
    let p = parsed();
    assert!(!p.has_errors);
    let a = "com::acme::app";

    let package = symbol(&p, a);
    assert_eq!(package.kind, SymbolKind::Module);
    assert_eq!(package.signature, "package com.acme.app");
    assert_eq!((package.start_line, package.end_line), (2, 2));

    let app = symbol(&p, &format!("{a}::App"));
    assert_eq!(app.kind, SymbolKind::Class);
    assert_eq!(app.visibility, Visibility::Public);
    assert_eq!(app.doc, "The application.\n\nSecond paragraph.");
    assert_eq!(app.attrs, ["Deprecated"]);
    assert_eq!(
        app.signature,
        "data class App(val label: Label, private var count: Int = LIMIT) : Base(label), Named<String>, Runnable"
    );
    assert_eq!(app.parent.as_deref(), Some(a));
    // A property of a class is no symbol, the constructor's included.
    assert!(
        p.symbols
            .iter()
            .all(|s| s.name != "label" && s.name != "count" && s.name != "inner")
    );

    // The companion's members belong to the class around it.
    let max = symbol(&p, &format!("{a}::App::MAX"));
    assert_eq!(max.kind, SymbolKind::Const);
    assert_eq!(max.signature, "const val MAX");
    assert_eq!(
        symbol(&p, &format!("{a}::App::names")).kind,
        SymbolKind::Const
    );
    let create = symbol(&p, &format!("{a}::App::create"));
    assert_eq!(create.kind, SymbolKind::Method);
    assert_eq!(create.doc, "Makes one.");
    assert_eq!(create.signature, "fun create(): App");
    assert!(p.symbols.iter().all(|s| s.name != "Factory"));

    let secondary = symbol(&p, &format!("{a}::App::App"));
    assert_eq!(secondary.kind, SymbolKind::Method);
    assert_eq!(secondary.signature, "constructor(count: Int)");

    let run = symbol(&p, &format!("{a}::App::run"));
    assert_eq!(run.signature, "override fun run()");
    assert_eq!(
        symbol(&p, &format!("{a}::App::name")).visibility,
        Visibility::Crate
    );
    assert_eq!(
        symbol(&p, &format!("{a}::App::helper")).visibility,
        Visibility::Crate
    );
    let inner = symbol(&p, &format!("{a}::App::Inner"));
    assert_eq!(
        (inner.kind, inner.visibility),
        (SymbolKind::Class, Visibility::Private)
    );
    assert_eq!(
        symbol(&p, &format!("{a}::App::Inner::make")).kind,
        SymbolKind::Method
    );

    assert_eq!(
        symbol(&p, &format!("{a}::Shape")).kind,
        SymbolKind::Interface
    );
    // `fun interface` is an interface, and the file stays whole.
    let handler = symbol(&p, &format!("{a}::Handler"));
    assert_eq!(handler.kind, SymbolKind::Interface);
    assert_eq!(handler.signature, "fun interface Handler");
    assert_eq!(
        symbol(&p, &format!("{a}::Handler::handle")).kind,
        SymbolKind::Method
    );

    assert_eq!(symbol(&p, &format!("{a}::Color")).kind, SymbolKind::Enum);
    assert_eq!(
        symbol(&p, &format!("{a}::Color::RED")).kind,
        SymbolKind::Const
    );
    assert_eq!(
        symbol(&p, &format!("{a}::Color::GREEN")).kind,
        SymbolKind::Const
    );
    assert_eq!(
        symbol(&p, &format!("{a}::Color::name")).kind,
        SymbolKind::Method
    );

    // An object is a class; its properties are symbols, `var` a static.
    let registry = symbol(&p, &format!("{a}::Registry"));
    assert_eq!(registry.kind, SymbolKind::Class);
    assert_eq!(registry.signature, "object Registry : Base()");
    assert_eq!(
        symbol(&p, &format!("{a}::Registry::all")).kind,
        SymbolKind::Const
    );
    let last = symbol(&p, &format!("{a}::Registry::last"));
    assert_eq!(last.kind, SymbolKind::Static);
    assert_eq!(last.signature, "var last: Label?");
    let main = symbol(&p, &format!("{a}::Registry::main"));
    assert_eq!(main.kind, SymbolKind::Method);
    assert_eq!(main.attrs, ["JvmStatic"]);

    let alias = symbol(&p, &format!("{a}::Names"));
    assert_eq!(alias.kind, SymbolKind::TypeAlias);
    assert_eq!(alias.signature, "typealias Names = List<String>");

    // Top-level functions and properties belong to the package.
    let loud = symbol(&p, &format!("{a}::loud"));
    assert_eq!(loud.kind, SymbolKind::Function);
    assert_eq!(loud.doc, "Shouts.");
    assert_eq!(loud.signature, "fun String.loud(): String");
    assert_eq!(loud.attrs, [EXTENSION_ATTR]);
    let second = symbol(&p, &format!("{a}::second"));
    assert_eq!(
        second.signature,
        "fun <T : Comparable<T>> List<T>.second(): T"
    );
    assert_eq!(second.attrs, [EXTENSION_ATTR]);
    assert_eq!(symbol(&p, &format!("{a}::LIMIT")).kind, SymbolKind::Const);
    let counter = symbol(&p, &format!("{a}::counter"));
    assert_eq!(
        (counter.kind, counter.visibility),
        (SymbolKind::Static, Visibility::Private)
    );
    assert_eq!(
        symbol(&p, &format!("{a}::GREETING")).signature,
        "const val GREETING"
    );
    let entry = symbol(&p, &format!("{a}::main"));
    assert_eq!(entry.kind, SymbolKind::Function);
    assert_eq!(entry.signature, "fun main()");
    let marker = symbol(&p, &format!("{a}::Marker"));
    assert_eq!(marker.kind, SymbolKind::Interface);
    assert_eq!(marker.signature, "annotation class Marker");
}

#[test]
fn extracts_imports() {
    let p = parsed();
    let has = |path: &[&str], alias: &str, glob: bool| {
        p.uses
            .iter()
            .any(|u| u.path == path && u.alias == alias && u.glob == glob)
    };
    assert!(has(&["com", "acme", "text", "Label"], "Label", false));
    assert!(has(&["com", "acme", "text"], "", true));
    assert!(has(&["com", "acme", "text", "Words"], "W", false));
    // The companion is no symbol: `pad` is a member of `Words`.
    assert!(has(&["com", "acme", "text", "Words", "pad"], "pad", false));
    assert!(has(&["com", "acme", "util", "shout"], "shout", false));
    assert!(has(&["kotlinx", "coroutines", "launch"], "launch", false));
    assert!(has(&["java", "util", "Locale"], "Locale", false));
    assert!(p.uses.iter().all(|u| u.scope == "com::acme::app"));
}

#[test]
fn extracts_calls_and_inheritance() {
    let p = parsed();
    let run = "com::acme::app::App::run";
    let call = |caller: &str, path: &[&str]| {
        p.calls
            .iter()
            .find(|c| c.caller == caller && c.path == path)
            .unwrap_or_else(|| panic!("missing call {caller} -> {path:?}"))
    };
    // A function the file imports stays a bare name.
    assert!(!call(run, &["shout"]).method);
    // A member of the enclosing class, or of its companion, is in full.
    assert!(!call(run, &["com", "acme", "app", "App", "name"]).method);
    assert!(!call(run, &["com", "acme", "app", "App", "create"]).method);
    // A name that is a type is a construction.
    assert!(!call(run, &["Label", "Label"]).method);
    let on_this = call(run, &["helper"]);
    assert!(on_this.method);
    assert_eq!(on_this.self_type.as_deref(), Some("com::acme::app::App"));
    let on_local = call(run, &["show"]);
    assert!(on_local.method && on_local.self_type.is_none());
    // Through an import alias, with a named argument.
    assert!(!call(run, &["W", "pad"]).method);
    assert!(!call(run, &["App", "create"]).method);
    // A trailing lambda does not change the callee; its body is walked.
    assert!(call(run, &["map"]).method);
    assert!(call(run, &["forEach"]).method);
    assert!(!call(run, &["launch"]).method);
    assert!(call(run, &["trim"]).method);
    // An extension function on a receiver of unknown type.
    assert!(call(run, &["loud"]).method);
    // A generic constructor call the grammar reads as comparisons.
    assert!(!call(run, &["ArrayList", "ArrayList"]).method);
    // Default imports are bare names a repository does not answer to.
    assert!(!call("com::acme::app::main", &["println"]).method);
    // A nested type's constructor.
    assert!(
        !call(
            "com::acme::app::App::Inner::make",
            &["com", "acme", "app", "App", "Inner", "Inner"]
        )
        .method
    );

    let value = |path: &[&str]| p.value_refs.iter().any(|v| v.from == run && v.path == path);
    assert!(value(&["com", "acme", "app", "App", "MAX"]));
    assert!(value(&["com", "acme", "app", "App", "helper"]));
    assert!(!value(&["text"]) && !value(&["made"]) && !value(&["it"]));
    assert!(
        p.value_refs
            .iter()
            .any(|v| v.from == "com::acme::app::Registry::main" && v.path == ["Color", "RED"])
    );

    let supers = |ty: &[&str]| -> Vec<Vec<String>> {
        p.impls
            .iter()
            .filter(|i| i.type_path == ty)
            .filter_map(|i| i.trait_path.clone())
            .collect()
    };
    assert_eq!(
        supers(&["App"]),
        [vec!["Base"], vec!["Named"], vec!["Runnable"]]
    );
    assert_eq!(supers(&["App", "Inner"]), [vec!["Label"]]);
    assert_eq!(supers(&["Color"]), [vec!["Named"]]);
    assert_eq!(supers(&["Registry"]), [vec!["Base"]]);

    let type_ref =
        |from: &str, path: &[&str]| p.type_refs.iter().any(|t| t.from == from && t.path == path);
    assert!(type_ref(run, &["Label"]));
    assert!(type_ref("com::acme::app::App", &["Label"]));
    assert!(type_ref(
        "com::acme::app::App",
        &["com", "acme", "app", "App", "Inner"]
    ));
    // A construction refers to its type.
    assert!(type_ref(run, &["ArrayList"]));
}

#[test]
fn a_signature_is_one_line() {
    let source = "package p

class Many(
    private val a: Int,
    val b: String,
) : Base()

fun call(
    x: Int,
    y: Int,
): Int = x + y
";
    let p = parse_kotlin("p/Many.kt", source).unwrap();
    assert_eq!(
        symbol(&p, "p::Many").signature,
        "class Many(private val a: Int, val b: String) : Base()"
    );
    assert_eq!(
        symbol(&p, "p::call").signature,
        "fun call(x: Int, y: Int): Int"
    );
}

#[test]
fn what_the_grammar_reads_as_comparisons_is_still_a_call() {
    let source = "package p

fun run() {
    val a = ArrayList<String>(10)
    emit<Foo>(x)
    val b = mutableMapOf<String, Int>(\"k\" to 1)
}
";
    let p = parse_kotlin("p/Run.kt", source).unwrap();
    let called = |path: &[&str]| {
        p.calls
            .iter()
            .any(|c| c.caller == "p::run" && c.path == path)
    };
    assert!(called(&["ArrayList", "ArrayList"]));
    assert!(called(&["emit"]));
    assert!(called(&["mutableMapOf"]));
    assert!(p.type_refs.iter().any(|t| t.path == ["ArrayList"]));
}

#[test]
fn a_call_knows_where_it_stands() {
    let source = "package p

class A {
    fun run(x: B) {
        third(second(first()))
        x.alpha().beta()
    }
}
";
    let p = parse_kotlin("src/main/kotlin/p/A.kt", source).unwrap();
    let mut calls: Vec<(u32, &str)> = p
        .calls
        .iter()
        .filter(|c| c.caller == "p::A::run")
        .map(|c| (c.at, c.path[c.path.len() - 1].as_str()))
        .collect();
    calls.sort();
    for (at, name) in &calls {
        assert!(source[*at as usize..].starts_with(name), "{name} at {at}");
    }
    let names: Vec<&str> = calls.into_iter().map(|(_, name)| name).collect();
    assert_eq!(names, ["third", "second", "first", "alpha", "beta"]);
}

#[test]
fn names_a_file_without_a_package_by_its_directory() {
    let p = parse_kotlin("tools/Gen.kt", "class Gen { fun run() {} }\nfun top() {}").unwrap();
    assert_eq!(symbol(&p, "tools::Gen").kind, SymbolKind::Class);
    assert_eq!(symbol(&p, "tools::Gen::run").kind, SymbolKind::Method);
    assert_eq!(symbol(&p, "tools::top").kind, SymbolKind::Function);
    let root = parse_kotlin("Main.kt", "fun main() {}").unwrap();
    assert_eq!(
        symbol(&root, "default_package::main").kind,
        SymbolKind::Function
    );
    // The folder says nothing when the file names its package.
    let elsewhere = parse_kotlin("a/b/C.kt", "package x.y\nclass C").unwrap();
    assert_eq!(symbol(&elsewhere, "x::y::C").kind, SymbolKind::Class);
}

#[test]
fn tests_are_annotations_and_kotest_specs() {
    let source = "package t

import org.junit.jupiter.api.Test
import io.kotest.core.spec.style.StringSpec

class UserTest {
    @Test
    fun `finds a user by name`() {}

    @org.junit.Test fun plain() {}
}

class UserSpec : StringSpec({
    \"a user\" { check() }
})
";
    let p = parse_kotlin("src/test/kotlin/t/UserTest.kt", source).unwrap();
    assert!(!p.has_errors);
    let named_test = symbol(&p, "t::UserTest::finds_a_user_by_name");
    assert_eq!(named_test.kind, SymbolKind::Method);
    assert_eq!(named_test.attrs, ["Test"]);
    assert_eq!(symbol(&p, "t::UserTest::plain").attrs, ["org.junit.Test"]);
    let spec = symbol(&p, "t::UserSpec");
    assert_eq!(spec.attrs, [KOTEST_ATTR]);
    assert_eq!(spec.signature, "class UserSpec : StringSpec");
    assert!(symbol(&p, "t::UserTest").attrs.is_empty());
}

#[test]
fn a_script_is_parsed_and_error_nodes_keep_their_parts() {
    let script = parse_kotlin("tools/gen.kts", "println(\"x\")\nfun helper() = 1\n").unwrap();
    assert_eq!(symbol(&script, "tools::helper").kind, SymbolKind::Function);
    // Whatever the grammar cannot read is flagged, and what it could is kept.
    let bad = parse_kotlin(
        "a/Bad.kt",
        "package a\nfun ok() {}\nfun broken( {\nclass After\n",
    )
    .unwrap();
    assert!(bad.has_errors);
    assert_eq!(symbol(&bad, "a::ok").kind, SymbolKind::Function);
}
