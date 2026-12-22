use super::*;

const SOURCE: &str = r#"import React, { useState as useS } from "react";
import fs from "node:fs";
import * as text from "./util/text";
import { Label, shout as yell } from "./util/text";
import type { Shape } from "../shapes";
import Base from "./base";
import "./missing";

export * from "./util/text";
export { helper as aid } from "./util/text";

/**
 * Greets someone.
 * Twice.
 */
export function greet(name: string, label: Label): string {
  function local(x: string) {
    return x.trim();
  }
  const text = local(name);
  return yell(text) + helper(label);
}

// Internal helper.
// Not exported here.
function helper(l: Label): string {
  return text.pad(l.toString());
}

export const LIMIT: number = 3;
let counter = 0;

export const twice = (n: number): number => {
  return n * LIMIT;
};

export interface Named extends Shape {
  name(): string;
  size: number;
}

export type Pair<T> = [T, Named];

export enum Color {
  Red,
  Green = "green",
}

@sealed
export abstract class Widget extends Base implements Named, text.Printable {
  private secret = 1;
  handle = (e: Event) => {
    this.render();
  };

  constructor(private readonly label: Label) {
    super();
  }

  /** Renders the widget. */
  render(): string {
    const made = new Label("x");
    return this.name() + made.show();
  }

  name(): string {
    return Widget.create().toString();
  }

  static create(): Widget {
    return twice(2) as unknown as Widget;
  }

  private hidden(): void {}
  abstract area(): number;
}

namespace Internal {
  export function inner(): void {
    helper(null as unknown as Label);
  }
}

export { helper, counter as count };
export default greet;
"#;

fn resolver(spec: &str) -> Option<String> {
    match spec {
        "./util/text" => Some("src::util::text".to_string()),
        "../shapes" => Some("shapes".to_string()),
        "./base" => Some("src::base".to_string()),
        _ => None,
    }
}

fn parsed() -> ParsedFile {
    parse_typescript("src/app.ts", "src::app", SOURCE, &resolver).unwrap()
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
    assert_eq!(symbol(&p, "src::app").kind, SymbolKind::Module);

    let greet = symbol(&p, "src::app::greet");
    assert_eq!(greet.kind, SymbolKind::Function);
    assert_eq!(greet.visibility, Visibility::Public);
    assert_eq!(
        greet.signature,
        "function greet(name: string, label: Label): string"
    );
    assert_eq!(greet.doc, "Greets someone.\nTwice.");
    assert_eq!(greet.end_line - greet.start_line, 6);
    assert_eq!(
        symbol(&p, "src::app::greet::local").visibility,
        Visibility::Private
    );

    // Exported by the trailing `export { helper }` clause.
    let helper = symbol(&p, "src::app::helper");
    assert_eq!(helper.visibility, Visibility::Public);
    assert_eq!(helper.doc, "Internal helper.\nNot exported here.");

    let limit = symbol(&p, "src::app::LIMIT");
    assert_eq!(limit.kind, SymbolKind::Const);
    assert_eq!(limit.signature, "const LIMIT: number");
    let counter = symbol(&p, "src::app::counter");
    assert_eq!(counter.kind, SymbolKind::Static);
    assert_eq!(counter.visibility, Visibility::Public);

    let twice = symbol(&p, "src::app::twice");
    assert_eq!(twice.kind, SymbolKind::Function);
    assert_eq!(twice.signature, "const twice = (n: number): number =>");

    let named_iface = symbol(&p, "src::app::Named");
    assert_eq!(named_iface.kind, SymbolKind::Interface);
    assert_eq!(named_iface.signature, "interface Named extends Shape");
    assert_eq!(symbol(&p, "src::app::Named::name").kind, SymbolKind::Method);

    let pair = symbol(&p, "src::app::Pair");
    assert_eq!(pair.kind, SymbolKind::TypeAlias);
    assert_eq!(pair.signature, "type Pair<T>");

    assert_eq!(symbol(&p, "src::app::Color").kind, SymbolKind::Enum);
    assert_eq!(symbol(&p, "src::app::Color::Red").kind, SymbolKind::Const);
    assert_eq!(
        symbol(&p, "src::app::Color::Green").signature,
        "Green = \"green\""
    );

    let widget = symbol(&p, "src::app::Widget");
    assert_eq!(widget.kind, SymbolKind::Class);
    assert_eq!(widget.attrs, ["sealed"]);
    assert_eq!(
        widget.signature,
        "abstract class Widget extends Base implements Named, text.Printable"
    );
    let render = symbol(&p, "src::app::Widget::render");
    assert_eq!(render.kind, SymbolKind::Method);
    assert_eq!(render.doc, "Renders the widget.");
    assert_eq!(render.signature, "render(): string");
    assert_eq!(render.visibility, Visibility::Public);
    assert_eq!(
        symbol(&p, "src::app::Widget::hidden").visibility,
        Visibility::Private
    );
    assert_eq!(
        symbol(&p, "src::app::Widget::handle").kind,
        SymbolKind::Method
    );
    assert_eq!(
        symbol(&p, "src::app::Widget::area").kind,
        SymbolKind::Method
    );
    assert!(p.symbols.iter().all(|s| s.name != "secret"));

    let ns = symbol(&p, "src::app::Internal");
    assert_eq!(ns.kind, SymbolKind::Module);
    // Exported from a namespace that is itself not exported.
    assert_eq!(
        symbol(&p, "src::app::Internal::inner").visibility,
        Visibility::Private
    );
}

#[test]
fn extracts_imports() {
    let p = parsed();
    let has = |path: &[&str], alias: &str, glob: bool| {
        p.uses
            .iter()
            .any(|u| u.path == path && u.alias == alias && u.glob == glob)
    };
    // Packages keep one segment; builtins and unresolved paths vanish.
    assert!(has(&["react"], "", false));
    assert!(!p.uses.iter().any(|u| u.path[0].contains("fs")));
    assert!(!p.uses.iter().any(|u| u.path[0].contains("missing")));

    assert!(has(&["src", "util", "text"], "text", false));
    assert!(has(&["src", "util", "text"], "", false));
    assert!(has(&["src", "util", "text", "Label"], "Label", false));
    assert!(has(&["src", "util", "text", "shout"], "yell", false));
    assert!(has(&["shapes", "Shape"], "Shape", false));
    assert!(has(&["src", "base", "default"], "Base", false));
    // Re-exports.
    assert!(has(&["src", "util", "text"], "", true));
    assert!(has(&["src", "util", "text", "helper"], "aid", false));
    // Local export aliases, including the default export.
    assert!(has(&["src", "app", "counter"], "count", false));
    assert!(has(&["src", "app", "greet"], "default", false));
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
    let source = "function run(x: any) {
  third(second(first()));
  x.alpha().beta();
}
";
    let p = parse_typescript("src/m.ts", "src::m", source, &|_| None).unwrap();
    // The outer call of a chain is recorded first and stands last.
    assert_eq!(
        call_order(&p, "src::m::run", source),
        ["third", "second", "first", "alpha", "beta"]
    );
}

#[test]
fn extracts_calls_and_inheritance() {
    let p = parsed();
    let call = |caller: &str, path: &[&str]| {
        p.calls
            .iter()
            .find(|c| c.caller == caller && c.path == path)
            .unwrap_or_else(|| panic!("missing call {caller} -> {path:?}"))
    };
    assert!(!call("src::app::greet", &["local"]).method);
    assert!(!call("src::app::greet", &["yell"]).method);
    assert!(!call("src::app::greet", &["helper"]).method);
    // `text` is an import in `helper` but a local in `greet`.
    assert!(!call("src::app::helper", &["text", "pad"]).method);
    assert!(call("src::app::helper", &["toString"]).method);
    assert!(
        !p.value_refs
            .iter()
            .any(|v| v.from == "src::app::greet" && v.path == ["text"])
    );

    let on_this = call("src::app::Widget::render", &["name"]);
    assert!(on_this.method);
    assert_eq!(on_this.self_type.as_deref(), Some("src::app::Widget"));
    let on_local = call("src::app::Widget::render", &["show"]);
    assert!(on_local.method && on_local.self_type.is_none());
    assert!(!call("src::app::Widget::render", &["Label", "constructor"]).method);
    assert!(!call("src::app::Widget::name", &["Widget", "create"]).method);
    assert!(!call("src::app::Widget::create", &["twice"]).method);
    // An arrow-function field keeps `this`.
    assert!(
        call("src::app::Widget::handle", &["render"])
            .self_type
            .is_some()
    );
    assert!(!call("src::app::Internal::inner", &["helper"]).method);

    let supers: Vec<Vec<String>> = p
        .impls
        .iter()
        .filter(|i| i.type_path == ["Widget"])
        .filter_map(|i| i.trait_path.clone())
        .collect();
    assert_eq!(
        supers,
        [vec!["Base"], vec!["Named"], vec!["text", "Printable"]]
    );
    assert!(
        p.impls
            .iter()
            .any(|i| i.type_path == ["Named"] && i.trait_path == Some(vec!["Shape".into()]))
    );

    let type_ref = |from: &str, name: &str| {
        p.type_refs
            .iter()
            .any(|t| t.from == from && t.path == [name])
    };
    assert!(type_ref("src::app::greet", "Label"));
    assert!(type_ref("src::app::Pair", "Named"));
    assert!(!type_ref("src::app::Pair", "T"));
    assert!(
        p.value_refs
            .iter()
            .any(|v| v.from == "src::app::twice" && v.path == ["LIMIT"])
    );
}

#[test]
fn parses_tsx() {
    let source = "import { Label } from \"./label\";\nexport function App(props: { title: string }) {\n  return <Label text={props.title} />;\n}\n";
    let p = parse_typescript("src/App.tsx", "src::App", source, &|_| {
        Some("src::label".to_string())
    })
    .unwrap();
    assert!(!p.has_errors);
    assert_eq!(symbol(&p, "src::App::App").kind, SymbolKind::Function);
    // A component used as an element is a reference to it.
    assert!(
        p.value_refs
            .iter()
            .any(|v| v.from == "src::App::App" && v.path == ["Label"])
    );
}
