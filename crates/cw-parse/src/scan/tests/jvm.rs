//! Scans of Java and Kotlin packages.

use super::*;

#[test]
fn scans_java_packages() {
    let text = "src/main/java/com/acme/text";
    let facts = scan_files(&[
        (
            &format!("{text}/Words.java"),
            "package com.acme.text;\n\nimport java.util.Locale;\n\npublic class Words {\n    public static String shout(String s) {\n        return s.toUpperCase(Locale.ROOT);\n    }\n}\n",
        ),
        (
            &format!("{text}/Named.java"),
            "package com.acme.text;\n\npublic interface Named {\n    String name();\n}\n",
        ),
        (
            &format!("{text}/Label.java"),
            "package com.acme.text;\n\npublic class Label implements Named {\n    private final String text;\n\n    public Label(String text) {\n        this.text = text;\n    }\n\n    public String name() {\n        return Words.shout(text);\n    }\n}\n",
        ),
        (
            "src/main/java/com/acme/app/App.java",
            "package com.acme.app;\n\nimport com.acme.text.Label;\nimport com.acme.text.Named;\nimport static com.acme.text.Words.shout;\nimport org.slf4j.Logger;\n\npublic class App implements Named {\n    public String name() {\n        return shout(title());\n    }\n\n    String title() {\n        Label l = new Label(\"x\");\n        return l.name();\n    }\n}\n",
        ),
    ]);
    assert!(facts.files_with_errors.is_empty());

    assert_eq!(kind_of(&facts, "com::acme::text"), Some(SymbolKind::Module));
    assert_eq!(
        kind_of(&facts, "com::acme::text::Label"),
        Some(SymbolKind::Class)
    );
    assert_eq!(
        kind_of(&facts, "com::acme::text::Named"),
        Some(SymbolKind::Interface)
    );
    assert_eq!(
        kind_of(&facts, "com::acme::text::Words::shout"),
        Some(SymbolKind::Method)
    );
    assert_eq!(
        kind_of(&facts, "com::acme::app::App::title"),
        Some(SymbolKind::Method)
    );

    let edge = |src: &str, dst: &str, kind| edge_of(&facts, src, dst, kind);
    // Through the static import.
    assert_eq!(
        edge(
            "com::acme::app::App::name",
            "com::acme::text::Words::shout",
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    // A bare call to a member of the same class.
    assert_eq!(
        edge(
            "com::acme::app::App::name",
            "com::acme::app::App::title",
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    // A class of the same package needs no import.
    assert_eq!(
        edge(
            "com::acme::text::Label::name",
            "com::acme::text::Words::shout",
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    assert_eq!(
        edge(
            "com::acme::app::App::title",
            "com::acme::text::Label::Label",
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    assert_eq!(
        edge(
            "com::acme::app::App",
            "com::acme::text::Named",
            EdgeKind::Implements
        ),
        Some(Confidence::High)
    );
    assert_eq!(
        edge(
            "com::acme::text::Label",
            "com::acme::text::Named",
            EdgeKind::Implements
        ),
        Some(Confidence::High)
    );
    // `l.name()` could be any of three `name` methods: no edge.
    assert!(
        !facts
            .edges
            .iter()
            .any(|e| e.src == "com::acme::app::App::title"
                && e.kind == EdgeKind::Calls
                && e.dst.ends_with("::name"))
    );
    for target in ["Label.java", "Words.java"] {
        assert!(
            edge(
                "file:src/main/java/com/acme/app/App.java",
                &format!("file:{text}/{target}"),
                EdgeKind::Imports
            )
            .is_some()
        );
    }

    // `java.*` is the platform, not an integration.
    assert_eq!(
        facts.external_uses,
        vec![ExternalUse {
            file: "src/main/java/com/acme/app/App.java".into(),
            krate: "org.slf4j".into(),
            names: vec!["Logger".into()],
        }]
    );
}

#[test]
fn scans_kotlin_and_java_files_of_one_package() {
    let facts = scans_kotlin_and_java_files_of_one_package_facts();
    scans_kotlin_and_java_files_of_one_package_symbols(&facts);
    scans_kotlin_and_java_files_of_one_package_edges(&facts);
}

/// The scan of the files of `scans_kotlin_and_java_files_of_one_package`.
fn scans_kotlin_and_java_files_of_one_package_facts() -> RepoFacts {
    let store = "src/main/kotlin/com/acme/store";
    let facts = scan_files(&[
        (
            &format!("{store}/Cart.kt"),
            "package com.acme.store

class Cart(val items: List<Item>) : Priced {
    override fun total(): Int = items.sumOf { it.price }

    fun checkout() {
        Tax.apply(total())
        audit()
    }
}

fun audit() {}
",
        ),
        (
            &format!("{store}/Tax.kt"),
            "package com.acme.store

interface Priced {
    fun total(): Int
}

object Tax {
    const val RATE = 3

    fun rate(): Int = RATE

    fun apply(n: Int): Int = n * rate()
}
",
        ),
        // A Java file in a Kotlin folder, and a package the folder does
        // not name: the declaration wins.
        (
            "src/main/java/elsewhere/Item.java",
            "package com.acme.store;

public class Item {
    public int price;

    public int taxed() {
        return Tax.rate();
    }

    public Cart cart() {
        return new Cart(null);
    }
}
",
        ),
        (
            "src/main/kotlin/com/acme/util/Print.kt",
            "package com.acme.util

fun println(s: String) {}

fun map(): Int = 1
",
        ),
        (
            "src/main/kotlin/com/acme/app/Main.kt",
            "package com.acme.app

import com.acme.store.Cart
import com.acme.store.Tax as T
import com.acme.store.audit
import kotlinx.coroutines.launch
import kotlin.math.max
import java.util.Locale

fun main() {
    val cart = Cart(listOf())
    cart.checkout()
    audit()
    T.rate()
    println(\"x\")
    listOf(1).map { it }
    launch { }
}
",
        ),
    ]);
    facts
}

/// A part of the checks of `scans_kotlin_and_java_files_of_one_package`.
fn scans_kotlin_and_java_files_of_one_package_symbols(facts: &RepoFacts) {
    assert!(
        facts.files_with_errors.is_empty(),
        "{:?}",
        facts.files_with_errors
    );

    // One module for the package, whichever language wrote it first.
    let modules = facts
        .symbols
        .iter()
        .filter(|s| s.qualified == "com::acme::store")
        .count();
    assert_eq!(modules, 1);
    assert_eq!(
        kind_of(facts, "com::acme::store::Cart"),
        Some(SymbolKind::Class)
    );
    assert_eq!(
        kind_of(facts, "com::acme::store::Item"),
        Some(SymbolKind::Class)
    );
    assert_eq!(
        kind_of(facts, "com::acme::store::audit"),
        Some(SymbolKind::Function)
    );
    assert_eq!(
        kind_of(facts, "com::acme::store::Tax::RATE"),
        Some(SymbolKind::Const)
    );
}

/// A part of the checks of `scans_kotlin_and_java_files_of_one_package`.
fn scans_kotlin_and_java_files_of_one_package_edges(facts: &RepoFacts) {
    let store = "src/main/kotlin/com/acme/store";
    let edge = |src: &str, dst: &str, kind| edge_of(facts, src, dst, kind);
    // The same package needs no import: a type, a call on an object, a
    // top-level function, a member of the enclosing object.
    assert_eq!(
        edge(
            "com::acme::store::Cart",
            "com::acme::store::Priced",
            EdgeKind::Implements
        ),
        Some(Confidence::High)
    );
    assert_eq!(
        edge(
            "com::acme::store::Cart",
            "com::acme::store::Item",
            EdgeKind::References
        ),
        Some(Confidence::High)
    );
    assert_eq!(
        edge(
            "com::acme::store::Cart::checkout",
            "com::acme::store::Tax::apply",
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    assert_eq!(
        edge(
            "com::acme::store::Cart::checkout",
            "com::acme::store::audit",
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    assert_eq!(
        edge(
            "com::acme::store::Cart::checkout",
            "com::acme::store::Cart::total",
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    assert_eq!(
        edge(
            "com::acme::store::Tax::apply",
            "com::acme::store::Tax::rate",
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    assert_eq!(
        edge(
            "com::acme::store::Tax::rate",
            "com::acme::store::Tax::RATE",
            EdgeKind::References
        ),
        Some(Confidence::High)
    );
    // Java calls Kotlin and refers to it.
    assert_eq!(
        edge(
            "com::acme::store::Item::taxed",
            "com::acme::store::Tax::rate",
            EdgeKind::Calls
        ),
        Some(Confidence::High)
    );
    assert_eq!(
        edge(
            "com::acme::store::Item::cart",
            "com::acme::store::Cart",
            EdgeKind::References
        ),
        Some(Confidence::High)
    );
    // Through an import, an alias and a receiver of unknown type.
    let main = "com::acme::app::main";
    assert_eq!(
        edge(main, "com::acme::store::audit", EdgeKind::Calls),
        Some(Confidence::High)
    );
    assert_eq!(
        edge(main, "com::acme::store::Tax::rate", EdgeKind::Calls),
        Some(Confidence::High)
    );
    assert_eq!(
        edge(main, "com::acme::store::Cart::checkout", EdgeKind::Calls),
        Some(Confidence::Low)
    );
    assert_eq!(
        edge(main, "com::acme::store::Cart", EdgeKind::References),
        Some(Confidence::High)
    );
    // A default import is no repository function: `println` and `map`
    // are the platform's, though another package has one of each.
    assert!(
        !facts
            .edges
            .iter()
            .any(|e| e.src == main && e.dst.starts_with("com::acme::util")),
        "{:?}",
        facts
            .edges
            .iter()
            .filter(|e| e.src == main)
            .collect::<Vec<_>>()
    );
    for target in ["Cart.kt", "Tax.kt"] {
        assert!(
            edge(
                "file:src/main/kotlin/com/acme/app/Main.kt",
                &format!("file:{store}/{target}"),
                EdgeKind::Imports
            )
            .is_some(),
            "{target}"
        );
    }

    // `kotlin.*` and `java.*` are the platform, `kotlinx.*` a library.
    assert_eq!(
        facts.external_uses,
        vec![ExternalUse {
            file: "src/main/kotlin/com/acme/app/Main.kt".into(),
            krate: "kotlinx.coroutines".into(),
            names: vec!["launch".into()],
        }]
    );
}
