//! Scans of Python packages.

use super::*;

#[test]
fn scans_python_packages() {
    let facts = scan_files(&[
        (
            "src/pkg/__init__.py",
            "\"\"\"Demo package.\"\"\"\nfrom .text import shout\n",
        ),
        (
            "src/pkg/text.py",
            "import os\nimport requests\n\n\nclass Base:\n    def render(self):\n        return self.name()\n\n    def name(self):\n        return os.sep\n\n\ndef shout(s):\n    return s.upper()\n",
        ),
        (
            "src/pkg/app.py",
            "from pkg import shout\nfrom pkg.text import Base\nfrom . import text\n\n\nclass App(Base):\n    def run(self):\n        obj = make()\n        obj.render()\n        return text.shout(self.title())\n\n    def title(self):\n        return shout(\"x\")\n\n\ndef make():\n    return App()\n",
        ),
        (
            "tools/gen.py",
            "import helper\n\n\ndef main():\n    helper.emit()\n",
        ),
        ("tools/helper.py", "def emit():\n    pass\n"),
    ]);
    assert!(facts.files_with_errors.is_empty());

    assert_eq!(kind_of(&facts, "pkg"), Some(SymbolKind::Module));
    assert_eq!(kind_of(&facts, "pkg::text"), Some(SymbolKind::Module));
    assert_eq!(
        kind_of(&facts, "pkg::text::shout"),
        Some(SymbolKind::Function)
    );
    assert_eq!(kind_of(&facts, "pkg::app::App"), Some(SymbolKind::Class));
    assert_eq!(
        kind_of(&facts, "pkg::app::App::run"),
        Some(SymbolKind::Method)
    );
    assert_eq!(
        kind_of(&facts, "tools::gen::main"),
        Some(SymbolKind::Function)
    );
    let package = facts.symbols.iter().find(|s| s.qualified == "pkg").unwrap();
    assert_eq!(package.doc, "Demo package.");
    assert_eq!(package.file, "src/pkg/__init__.py");

    let edge = |src: &str, dst: &str, kind| edge_of(&facts, src, dst, kind);
    // Through the re-export in `__init__.py`.
    assert_eq!(
        edge("pkg::app::App::title", "pkg::text::shout", EdgeKind::Calls),
        Some(Confidence::High)
    );
    // Through the imported module.
    assert_eq!(
        edge("pkg::app::App::run", "pkg::text::shout", EdgeKind::Calls),
        Some(Confidence::High)
    );
    assert_eq!(
        edge("pkg::app::App::run", "pkg::app::make", EdgeKind::Calls),
        Some(Confidence::High)
    );
    // `self.title()` is dynamic dispatch on a known class.
    assert_eq!(
        edge(
            "pkg::app::App::run",
            "pkg::app::App::title",
            EdgeKind::Calls
        ),
        Some(Confidence::Medium)
    );
    // `obj.render()` has a receiver of unknown type: a name match only.
    assert_eq!(
        edge(
            "pkg::app::App::run",
            "pkg::text::Base::render",
            EdgeKind::Calls
        ),
        Some(Confidence::Low)
    );
    assert_eq!(
        edge("pkg::app::App", "pkg::text::Base", EdgeKind::Implements),
        Some(Confidence::High)
    );
    assert_eq!(
        edge("pkg::app::make", "pkg::app::App", EdgeKind::References),
        Some(Confidence::High)
    );
    assert!(
        edge(
            "file:src/pkg/app.py",
            "file:src/pkg/text.py",
            EdgeKind::Imports
        )
        .is_some()
    );
    assert!(edge("pkg", "pkg::text", EdgeKind::Declares).is_some());
    // A script finds the module next to it.
    assert_eq!(
        edge("tools::gen::main", "tools::helper::emit", EdgeKind::Calls),
        Some(Confidence::High)
    );

    // The standard library is not an integration.
    assert_eq!(
        facts.external_uses,
        vec![ExternalUse {
            file: "src/pkg/text.py".into(),
            krate: "requests".into(),
            // `import requests` names the package alone.
            names: vec![],
        }]
    );
}

#[test]
fn a_python_project_without_init_files_resolves_absolute_imports_from_its_roots() {
    let facts = scan_files(&[
        (
            "backend/pyproject.toml",
            "[project]\nname = \"shop\"\ndependencies = [\"requests\"]\n",
        ),
        (
            "backend/src/shop/orders.py",
            "import requests\n\n\ndef place():\n    return requests.get(\"x\")\n",
        ),
        (
            "backend/src/shop/api/routes.py",
            "import shop.orders\nfrom shop.orders import place\n\n\ndef handle():\n    place()\n    return shop.orders.place()\n",
        ),
        (
            "backend/tests/test_orders.py",
            "from shop.orders import place\n\n\ndef test_place():\n    place()\n",
        ),
    ]);
    assert!(facts.files_with_errors.is_empty());
    assert_eq!(kind_of(&facts, "shop::orders"), Some(SymbolKind::Module));
    assert_eq!(
        kind_of(&facts, "shop::api::routes::handle"),
        Some(SymbolKind::Function)
    );
    assert_eq!(
        kind_of(&facts, "tests::test_orders::test_place"),
        Some(SymbolKind::Function)
    );
    assert_eq!(
        edge_of(
            &facts,
            "shop::api::routes::handle",
            "shop::orders::place",
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    assert_eq!(
        edge_of(
            &facts,
            "tests::test_orders::test_place",
            "shop::orders::place",
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    for from in [
        "backend/src/shop/api/routes.py",
        "backend/tests/test_orders.py",
    ] {
        assert!(
            edge_of(
                &facts,
                &format!("file:{from}"),
                "file:backend/src/shop/orders.py",
                EdgeKind::Imports
            )
            .is_some(),
            "{from}"
        );
    }
    // Only the real outside package is an integration.
    let packages: Vec<&str> = facts
        .external_uses
        .iter()
        .map(|u| u.krate.as_str())
        .collect();
    assert_eq!(packages, ["requests"]);
}
