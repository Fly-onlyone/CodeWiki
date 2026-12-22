//! Scans of JavaScript and TypeScript modules and workspaces.

use super::*;

#[test]
fn scans_javascript_modules() {
    let facts = scan_files(&[
        (
            "site/lib/text.js",
            "/** Make it loud. */\nexport function shout(s) {\n  return s.toUpperCase();\n}\nexport class Label {\n  show() {\n    return shout(this.text);\n  }\n}\n",
        ),
        (
            "site/app.jsx",
            "import { shout } from \"./lib/text.js\";\n\nexport function App() {\n  return <b>{shout(\"hi\")}</b>;\n}\n",
        ),
        (
            "site/mixed.ts",
            "import { shout } from \"./lib/text\";\nexport function loud(): string {\n  return shout(\"x\");\n}\n",
        ),
    ]);
    assert!(facts.files_with_errors.is_empty());
    let t = "site::lib::text";
    assert_eq!(
        kind_of(&facts, &format!("{t}::shout")),
        Some(SymbolKind::Function)
    );
    assert_eq!(
        kind_of(&facts, &format!("{t}::Label")),
        Some(SymbolKind::Class)
    );
    assert_eq!(
        kind_of(&facts, &format!("{t}::Label::show")),
        Some(SymbolKind::Method)
    );
    // A JSX file calling into a JavaScript module by its `.js` name.
    assert_eq!(
        edge_of(
            &facts,
            "site::app::App",
            &format!("{t}::shout"),
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    // TypeScript importing JavaScript without an extension.
    assert_eq!(
        edge_of(
            &facts,
            "site::mixed::loud",
            &format!("{t}::shout"),
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
}

#[test]
fn scans_typescript_modules() {
    let facts = scan_files(&[
        (
            "web/src/util/text.ts",
            "export function shout(s: string): string {\n  return s.toUpperCase();\n}\nexport class Label {\n  constructor(public text: string) {}\n  show(): string {\n    return shout(this.text);\n  }\n}\nexport interface Named {\n  name(): string;\n}\nexport const LIMIT = 3;\n",
        ),
        ("web/src/util/index.ts", "export * from \"./text\";\n"),
        (
            "web/src/app.tsx",
            "import express from \"express\";\nimport { readFile } from \"node:fs\";\nimport { Label, Named, shout, LIMIT } from \"./util\";\nimport * as text from \"./util/text\";\n\nexport class App implements Named {\n  name(): string {\n    return shout(\"app\") + LIMIT;\n  }\n  view() {\n    const l = new Label(this.name());\n    return <b>{text.shout(l.show())}</b>;\n  }\n}\n",
        ),
    ]);
    assert!(facts.files_with_errors.is_empty());

    let t = "web::src::util::text";
    assert_eq!(kind_of(&facts, t), Some(SymbolKind::Module));
    assert_eq!(
        kind_of(&facts, &format!("{t}::shout")),
        Some(SymbolKind::Function)
    );
    assert_eq!(
        kind_of(&facts, &format!("{t}::Label")),
        Some(SymbolKind::Class)
    );
    assert_eq!(
        kind_of(&facts, &format!("{t}::Named")),
        Some(SymbolKind::Interface)
    );
    assert_eq!(
        kind_of(&facts, &format!("{t}::LIMIT")),
        Some(SymbolKind::Const)
    );
    assert_eq!(
        kind_of(&facts, "web::src::app::App::view"),
        Some(SymbolKind::Method)
    );

    let edge = |src: &str, dst: &str, kind| edge_of(&facts, src, dst, kind);
    // Through `export *` in the directory's index file.
    assert_eq!(
        edge(
            "web::src::app::App::name",
            &format!("{t}::shout"),
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    // Through the namespace import.
    assert_eq!(
        edge(
            "web::src::app::App::view",
            &format!("{t}::shout"),
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    assert_eq!(
        edge(
            "web::src::app::App::view",
            &format!("{t}::Label::constructor"),
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    assert_eq!(
        edge(
            "web::src::app::App::view",
            "web::src::app::App::name",
            EdgeKind::Calls
        ),
        Some(Confidence::Medium)
    );
    assert_eq!(
        edge(
            "web::src::app::App::view",
            &format!("{t}::Label::show"),
            EdgeKind::Calls
        ),
        Some(Confidence::Low)
    );
    assert_eq!(
        edge(
            "web::src::app::App",
            &format!("{t}::Named"),
            EdgeKind::Implements
        ),
        Some(Confidence::High)
    );
    assert_eq!(
        edge(
            "web::src::app::App::name",
            &format!("{t}::LIMIT"),
            EdgeKind::References
        ),
        Some(Confidence::High)
    );
    for target in ["web/src/util/text.ts", "web/src/util/index.ts"] {
        assert!(
            edge(
                "file:web/src/app.tsx",
                &format!("file:{target}"),
                EdgeKind::Imports
            )
            .is_some()
        );
    }

    // Node's own modules are not an integration.
    assert_eq!(
        facts.external_uses,
        vec![ExternalUse {
            file: "web/src/app.tsx".into(),
            krate: "express".into(),
            names: vec!["default".into()],
        }]
    );
}

#[test]
fn typescript_path_aliases_resolve_through_tsconfig_and_extends() {
    let facts = scan_files(&[
        (
            "app/tsconfig.base.json",
            "{ \"compilerOptions\": { \"baseUrl\": \".\", \"strict\": true, }, }\n",
        ),
        (
            "app/tsconfig.json",
            "{\n  // paths are relative to baseUrl\n  \"extends\": \"./tsconfig.base.json\",\n  \"compilerOptions\": {\n    /* aliases */\n    \"paths\": {\n      \"@/*\": [\"./src/*\"],\n      \"~lib/*\": [\"./nowhere/*\", \"./src/lib/*\"],\n    },\n  },\n}\n",
        ),
        ("app/package.json", "{ \"name\": \"shop-web\" }\n"),
        (
            "app/src/store/cart.ts",
            "export function addItem(): void {}\n",
        ),
        (
            "app/src/lib/format.ts",
            "export function money(): string { return \"\"; }\n",
        ),
        (
            "app/src/components/Cart.tsx",
            "import React from \"react\";\nimport { addItem } from \"@/store/cart\";\nimport { money } from \"~lib/format\";\nimport { missing } from \"@/store/gone\";\nimport { money as again } from \"src/lib/format\";\n\nexport function view() {\n  addItem();\n  again();\n  return money();\n}\n",
        ),
        (
            "scripts/tool.ts",
            "import { addItem } from \"@/store/cart\";\nimport { x } from \"~/y\";\nexport function run() { addItem(); }\n",
        ),
    ]);
    assert!(facts.files_with_errors.is_empty());
    let view = "app::src::components::Cart::view";
    assert_eq!(
        edge_of(
            &facts,
            view,
            "app::src::store::cart::addItem",
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    // The second target of `~lib/*` is the one that exists.
    assert_eq!(
        edge_of(
            &facts,
            view,
            "app::src::lib::format::money",
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    for target in ["app/src/store/cart.ts", "app/src/lib/format.ts"] {
        assert!(
            edge_of(
                &facts,
                "file:app/src/components/Cart.tsx",
                &format!("file:{target}"),
                EdgeKind::Imports
            )
            .is_some(),
            "{target}"
        );
    }
    // A file outside any config resolves nothing, and an alias prefix is
    // no package: only `react` is an integration.
    assert!(
        edge_of(
            &facts,
            "file:scripts/tool.ts",
            "file:app/src/store/cart.ts",
            EdgeKind::Imports
        )
        .is_none()
    );
    let packages: Vec<(&str, &str)> = facts
        .external_uses
        .iter()
        .map(|u| (u.file.as_str(), u.krate.as_str()))
        .collect();
    assert_eq!(packages, [("app/src/components/Cart.tsx", "react")]);
}

#[test]
fn a_pnpm_workspace_package_is_imported_by_its_name() {
    let facts = scan_files(&[
        ("pnpm-workspace.yaml", "packages:\n  - 'packages/*'\n"),
        (
            "packages/ui/package.json",
            "{ \"name\": \"@acme/ui\", \"main\": \"dist/index.js\" }\n",
        ),
        (
            "packages/ui/src/index.ts",
            "export function Button(): string { return \"b\"; }\n",
        ),
        (
            "packages/ui/src/icon.ts",
            "export function Icon(): string { return \"i\"; }\n",
        ),
        (
            "packages/web/package.json",
            "{ \"name\": \"web\", \"dependencies\": { \"@acme/ui\": \"workspace:*\" } }\n",
        ),
        (
            "packages/web/src/app.ts",
            "import { Button } from \"@acme/ui\";\nimport { Icon } from \"@acme/ui/src/icon\";\nimport { other } from \"@acme/other\";\n\nexport function app() {\n  Icon();\n  return Button();\n}\n",
        ),
        ("tools/package.json", "{ \"name\": \"@acme/other\" }\n"),
    ]);
    let app = "packages::web::src::app::app";
    assert_eq!(
        edge_of(
            &facts,
            app,
            "packages::ui::src::index::Button",
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    assert_eq!(
        edge_of(
            &facts,
            app,
            "packages::ui::src::icon::Icon",
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    // A package that no workspace lists is an outside package.
    let packages: Vec<&str> = facts
        .external_uses
        .iter()
        .map(|u| u.krate.as_str())
        .collect();
    assert_eq!(packages, ["@acme/other"]);
}
