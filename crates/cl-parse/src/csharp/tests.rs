use super::*;

const SOURCE: &str = r#"using System;
using System.Collections.Generic;
using Acme.Text;
using static Acme.Text.Words;
using Pad = Acme.Text.Padding;
global using Xunit;

namespace Acme.App;

/// <summary>
/// The application.
/// </summary>
/// <remarks>Second paragraph.</remarks>
[Obsolete("old")]
public sealed class App : Base, IRunnable, INamed<string>
{
    public const int Limit = 3;
    private static readonly string Name = "app";
    private Label _label;

    public Label Label { get; set; }

    /// <summary>Creates the app.</summary>
    /// <param name="label">The label.</param>
    public App(Label label)
    {
        _label = label;
    }

    /// <summary>Runs <see cref="Helper"/> once.</summary>
    /// <returns>Nothing useful.</returns>
    /// <exception cref="T:System.InvalidOperationException">When it is running.</exception>
    public void Run()
    {
        var text = Shout(Describe());
        var made = new Label(text);
        this.Helper(made, Limit);
        made.Show();
        Words.Pad(text, Color.Red);
        Inner.Make();
        Console.WriteLine(string.Join(",", text));
    }

    protected string Describe() => "app";

    internal void Helper(Label l, int n) { }

    private class Inner : Label
    {
        public static Inner Make() => new Inner();
    }

    public static string Shorten(this string value, int n) => value;
}

interface INamed<T> : IShape
{
    int Max { get; }
    T Name();
}

public enum Color { Red, Green }

public readonly record struct Point(int X, int Y);

public record Person(string Name, Label Label) : Base(Name);

public struct Pair { public int A; }

public delegate void Handler(object sender);
"#;

fn parsed() -> ParsedFile {
    parse_csharp("src/App/App.cs", SOURCE).unwrap()
}

fn symbol<'a>(p: &'a ParsedFile, q: &str) -> &'a cw_core::Symbol {
    p.symbols
        .iter()
        .find(|s| s.qualified == q)
        .unwrap_or_else(|| panic!("missing symbol {q}"))
}

#[test]
fn extracts_symbols() {
    let p = parsed();
    assert!(!p.has_errors);
    let a = "Acme::App";

    let namespace = symbol(&p, a);
    assert_eq!(namespace.kind, SymbolKind::Module);
    assert_eq!(namespace.signature, "namespace Acme.App");
    assert_eq!((namespace.start_line, namespace.end_line), (8, 8));

    let app = symbol(&p, &format!("{a}::App"));
    assert_eq!(app.kind, SymbolKind::Class);
    assert_eq!(app.visibility, Visibility::Public);
    assert_eq!(app.doc, "The application.\n\nSecond paragraph.");
    assert_eq!(app.attrs, ["Obsolete"]);
    assert_eq!(
        app.signature,
        "public sealed class App : Base, IRunnable, INamed<string>"
    );
    assert_eq!(app.parent.as_deref(), Some(a));

    let limit = symbol(&p, &format!("{a}::App::Limit"));
    assert_eq!(limit.kind, SymbolKind::Const);
    assert_eq!(limit.signature, "public const int Limit");
    assert_eq!(
        symbol(&p, &format!("{a}::App::Name")).signature,
        "private static readonly string Name"
    );
    // Plain fields and properties are no symbols.
    assert!(
        p.symbols.iter().all(
            |s| s.name != "_label" && s.name != "Label" || s.qualified == format!("{a}::Label")
        )
    );

    let ctor = symbol(&p, &format!("{a}::App::App"));
    assert_eq!(ctor.kind, SymbolKind::Method);
    assert_eq!(ctor.doc, "Creates the app.\n\n@param label The label.");
    assert_eq!(ctor.signature, "public App(Label label)");

    let run = symbol(&p, &format!("{a}::App::Run"));
    assert_eq!(run.signature, "public void Run()");
    assert_eq!(
        run.doc,
        "Runs `Helper` once.\n\n@returns Nothing useful.\n@throws InvalidOperationException When it is running."
    );
    assert_eq!(run.end_line - run.start_line, 9);
    assert_eq!(
        symbol(&p, &format!("{a}::App::Describe")).visibility,
        Visibility::Crate
    );
    assert_eq!(
        symbol(&p, &format!("{a}::App::Helper")).visibility,
        Visibility::Crate
    );
    assert_eq!(
        symbol(&p, &format!("{a}::App::Shorten")).signature,
        "public static string Shorten(this string value, int n)"
    );

    let inner = symbol(&p, &format!("{a}::App::Inner"));
    assert_eq!(inner.visibility, Visibility::Private);
    assert_eq!(
        symbol(&p, &format!("{a}::App::Inner::Make")).kind,
        SymbolKind::Method
    );

    let named_iface = symbol(&p, &format!("{a}::INamed"));
    assert_eq!(named_iface.kind, SymbolKind::Interface);
    assert_eq!(named_iface.visibility, Visibility::Crate);
    assert_eq!(named_iface.signature, "interface INamed<T> : IShape");
    // Interface members are public without saying so.
    let method = symbol(&p, &format!("{a}::INamed::Name"));
    assert_eq!(method.visibility, Visibility::Public);
    assert_eq!(method.signature, "T Name()");

    assert_eq!(symbol(&p, &format!("{a}::Color")).kind, SymbolKind::Enum);
    assert_eq!(
        symbol(&p, &format!("{a}::Color::Red")).kind,
        SymbolKind::Const
    );
    let point = symbol(&p, &format!("{a}::Point"));
    assert_eq!(point.kind, SymbolKind::Struct);
    assert_eq!(
        point.signature,
        "public readonly record struct Point(int X, int Y)"
    );
    let person = symbol(&p, &format!("{a}::Person"));
    assert_eq!(person.kind, SymbolKind::Class);
    assert_eq!(
        person.signature,
        "public record Person(string Name, Label Label) : Base(Name)"
    );
    assert_eq!(symbol(&p, &format!("{a}::Pair")).kind, SymbolKind::Struct);
    let handler = symbol(&p, &format!("{a}::Handler"));
    assert_eq!(handler.kind, SymbolKind::TypeAlias);
    assert_eq!(
        handler.signature,
        "public delegate void Handler(object sender)"
    );
}

#[test]
fn extracts_usings() {
    let p = parsed();
    let has = |path: &[&str], alias: &str, glob: bool, scope: &str| {
        p.uses
            .iter()
            .any(|u| u.path == path && u.alias == alias && u.glob == glob && u.scope == scope)
    };
    let ns = "Acme::App";
    assert!(has(&["System"], "", true, ns));
    assert!(has(&["System", "Collections", "Generic"], "", true, ns));
    assert!(has(&["Acme", "Text"], "", true, ns));
    // `using static` opens the members of a type.
    assert!(has(&["Acme", "Text", "Words"], "", true, ns));
    assert!(has(&["Acme", "Text", "Padding"], "Pad", false, ns));
    // A global using belongs to no namespace in particular.
    assert!(has(&["Xunit"], "", true, ""));
}

/// The names `caller` calls, in the order they stand in `source`.
fn call_order(p: &ParsedFile, caller: &str, source: &str) -> Vec<String> {
    let mut calls: Vec<(u32, &str)> = p
        .calls
        .iter()
        .filter(|c| c.caller == caller)
        .map(|c| (c.at, c.path[c.path.len() - 1].as_str()))
        .collect();
    calls.sort();
    for (at, name) in &calls {
        assert!(source[*at as usize..].starts_with(name), "{name} at {at}");
    }
    calls
        .into_iter()
        .map(|(_, name)| name.to_string())
        .collect()
}

#[test]
fn a_call_knows_where_it_stands() {
    let source = "namespace P;
class A {
  void Run(B x) {
    Third(Second(First()));
    x.Alpha().Beta();
    x?.Gamma();
  }
}
";
    let p = parse_csharp("src/P/A.cs", source).unwrap();
    // The outer call of a chain is recorded first and stands last.
    assert_eq!(
        call_order(&p, "P::A::Run", source),
        ["Third", "Second", "First", "Alpha", "Beta", "Gamma"]
    );
}

#[test]
fn extracts_calls_and_inheritance() {
    let p = parsed();
    let run = "Acme::App::App::Run";
    let call = |caller: &str, path: &[&str]| {
        p.calls
            .iter()
            .find(|c| c.caller == caller && c.path == path)
            .unwrap_or_else(|| panic!("missing call {caller} -> {path:?}"))
    };
    // A bare call names a member of the enclosing class.
    assert!(!call(run, &["Acme", "App", "App", "Describe"]).method);
    // A name from `using static` stays a bare name.
    assert!(!call(run, &["Shout"]).method);
    assert!(!call(run, &["Label", "Label"]).method);
    let on_this = call(run, &["Helper"]);
    assert!(on_this.method);
    assert_eq!(on_this.self_type.as_deref(), Some("Acme::App::App"));
    let on_local = call(run, &["Show"]);
    assert!(on_local.method && on_local.self_type.is_none());
    assert!(!call(run, &["Words", "Pad"]).method);
    // A nested type is a member too.
    assert!(!call(run, &["Acme", "App", "App", "Inner", "Make"]).method);
    assert!(
        !call(
            "Acme::App::App::Inner::Make",
            &["Acme", "App", "App", "Inner", "Inner"]
        )
        .method
    );
    // `string.Join` belongs to the platform.
    assert!(
        !p.calls
            .iter()
            .any(|c| c.path.last().is_some_and(|n| n == "Join"))
    );
    assert!(!call(run, &["Console", "WriteLine"]).method);

    let value = |path: &[&str]| p.value_refs.iter().any(|v| v.from == run && v.path == path);
    assert!(value(&["Color", "Red"]));
    assert!(value(&["Acme", "App", "App", "Limit"]));
    assert!(!value(&["text"]) && !value(&["made"]));

    let supers = |ty: &[&str]| -> Vec<Vec<String>> {
        p.impls
            .iter()
            .filter(|i| i.type_path == ty)
            .filter_map(|i| i.trait_path.clone())
            .collect()
    };
    assert_eq!(
        supers(&["App"]),
        [vec!["Base"], vec!["IRunnable"], vec!["INamed"]]
    );
    assert_eq!(supers(&["App", "Inner"]), [vec!["Label"]]);
    assert_eq!(supers(&["INamed"]), [vec!["IShape"]]);
    assert_eq!(supers(&["Person"]), [vec!["Base"]]);

    let type_ref =
        |from: &str, path: &[&str]| p.type_refs.iter().any(|t| t.from == from && t.path == path);
    assert!(type_ref(run, &["Label"]));
    // A primary constructor's parameters and a property's type.
    assert!(type_ref("Acme::App::Person", &["Label"]));
    assert!(type_ref("Acme::App::App", &["Label"]));
    assert!(type_ref("Acme::App::App", &["ObsoleteAttribute"]));
}

#[test]
fn names_a_file_without_a_namespace_by_its_directory() {
    let p = parse_csharp("tools/Gen.cs", "class Gen { void Run() {} }").unwrap();
    assert_eq!(symbol(&p, "tools").kind, SymbolKind::Module);
    assert_eq!(symbol(&p, "tools::Gen").kind, SymbolKind::Class);
    assert_eq!(symbol(&p, "tools::Gen::Run").kind, SymbolKind::Method);
    assert_eq!(
        symbol(&p, "tools::Gen").visibility,
        Visibility::Crate,
        "a top-level type is internal"
    );
}

#[test]
fn reads_block_and_nested_namespaces() {
    let source = "using System;
namespace Acme.Core
{
    namespace Models
    {
        public class Order { }
    }
    public class Engine { public void Go() { Models.Order.Create(); } }
}
namespace Other { class Thing { } }
";
    let p = parse_csharp("src/Multi.cs", source).unwrap();
    assert_eq!(symbol(&p, "Acme::Core").kind, SymbolKind::Module);
    assert_eq!(symbol(&p, "Acme::Core::Models").kind, SymbolKind::Module);
    assert_eq!(
        symbol(&p, "Acme::Core::Models::Order").kind,
        SymbolKind::Class
    );
    assert_eq!(
        symbol(&p, "Acme::Core::Engine::Go").kind,
        SymbolKind::Method
    );
    assert_eq!(symbol(&p, "Other::Thing").kind, SymbolKind::Class);
    // A call keeps the module of the namespace it is written in.
    let call = p
        .calls
        .iter()
        .find(|c| c.caller == "Acme::Core::Engine::Go")
        .unwrap();
    assert_eq!(call.module, "Acme::Core");
    assert_eq!(call.path, ["Models", "Order", "Create"]);
    // A using before the namespaces belongs to the first of them.
    assert!(p.uses.iter().all(|u| u.scope == "Acme::Core"));
}

#[test]
fn top_level_statements_are_the_function_main() {
    let source = "using Acme;
var app = new App();
app.Run();
Helper();
void Helper() { Log(); }
";
    let p = parse_csharp("src/App/Program.cs", source).unwrap();
    let main = symbol(&p, "src::App::Main");
    assert_eq!(main.kind, SymbolKind::Function);
    assert_eq!(main.signature, "top-level statements");
    assert_eq!((main.start_line, main.end_line), (2, 5));
    assert!(
        p.calls
            .iter()
            .any(|c| c.caller == "src::App::Main" && c.path == ["App", "App"])
    );
    assert!(
        p.calls
            .iter()
            .any(|c| c.caller == "src::App::Main" && c.path == ["Run"] && c.method)
    );
}

#[test]
fn keeps_every_branch_of_conditional_compilation() {
    let source = "namespace P;
public class A {
#if DEBUG
    public void Debug() { }
#else
    public void Release() { }
#endif
}
";
    let p = parse_csharp("src/A.cs", source).unwrap();
    assert!(!p.has_errors);
    symbol(&p, "P::A::Debug");
    symbol(&p, "P::A::Release");
}

#[test]
fn reads_extension_blocks_and_explicit_interface_members() {
    let source = "namespace P;
public static class Ext {
    extension(string s) {
        public int Twice() => s.Length * 2;
    }
}
class C : IDisposable {
    void IDisposable.Dispose() { }
}
";
    let p = parse_csharp("src/E.cs", source).unwrap();
    assert!(!p.has_errors);
    symbol(&p, "P::Ext::Twice");
    let dispose = symbol(&p, "P::C::Dispose");
    assert_eq!(dispose.visibility, Visibility::Public);
}

#[test]
fn reads_doc_comments_of_every_form() {
    let source = "namespace P;
/** Block doc. */
class A { }
/// Plain text doc.
class B { }
// not documentation
class C { }
/// <summary>Detached.</summary>

class D { }
/// <summary>
/// Uses <c>x</c> and <paramref name=\"y\"/> &amp; <see langword=\"null\"/>.
/// </summary>
class E { }
";
    let p = parse_csharp("src/D.cs", source).unwrap();
    assert_eq!(symbol(&p, "P::A").doc, "Block doc.");
    assert_eq!(symbol(&p, "P::B").doc, "Plain text doc.");
    assert_eq!(symbol(&p, "P::C").doc, "");
    assert_eq!(symbol(&p, "P::D").doc, "");
    assert_eq!(symbol(&p, "P::E").doc, "Uses `x` and `y` & `null`.");
}

#[test]
fn a_property_named_like_its_type_still_mentions_the_type() {
    let source = "namespace P;
public class Holder {
    public Order Order { get; set; }
    public void Use() { var o = Order.Create(); }
}
";
    let p = parse_csharp("src/H.cs", source).unwrap();
    assert!(
        p.type_refs
            .iter()
            .any(|t| t.from == "P::Holder" && t.path == ["Order"])
    );
    // The property is not a symbol, so `Order.Create` stays `Order`.
    assert!(p.calls.iter().any(|c| c.path == ["Order", "Create"]));
}

#[test]
fn reads_generic_and_attribute_syntax() {
    let source = "namespace P;
public class Repo<T> where T : Entity, new() {
    [Fact]
    [Theory(Skip = \"x\")]
    public async Task<List<Item>> Load<TKey>(Dictionary<TKey, Item> by) {
        return await Fetch<Item>(by);
    }
    private Item Fetch<TItem>(object o) => null;
}
";
    let p = parse_csharp("src/R.cs", source).unwrap();
    assert!(!p.has_errors);
    let load = symbol(&p, "P::Repo::Load");
    assert_eq!(load.attrs, ["Fact", "Theory"]);
    assert_eq!(
        load.signature,
        "public async Task<List<Item>> Load<TKey>(Dictionary<TKey, Item> by)"
    );
    let refs = |path: &[&str]| {
        p.type_refs
            .iter()
            .any(|t| t.from == "P::Repo::Load" && t.path == path)
    };
    assert!(refs(&["Item"]) && refs(&["Task"]) && refs(&["List"]) && refs(&["Dictionary"]));
    assert!(
        p.type_refs
            .iter()
            .any(|t| t.from == "P::Repo" && t.path == ["Entity"])
    );
    assert!(
        p.calls
            .iter()
            .any(|c| c.caller == "P::Repo::Load" && c.path == ["P", "Repo", "Fetch"])
    );
}
