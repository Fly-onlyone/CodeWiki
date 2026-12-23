use super::*;

#[test]
fn a_python_package_gets_a_full_vault() {
    let (_dir, root) = named_repo(
        "pyshop",
        &[
            (
                "pyproject.toml",
                "[project]\nname = \"shop\"\ndependencies = [\"requests\"]\n",
            ),
            (
                "shop/__init__.py",
                "\"\"\"Order handling for a small shop.\"\"\"\n",
            ),
            (
                "shop/__main__.py",
                "from shop.orders import OrderBook\nfrom shop.pricing import total\n\n\ndef main():\n    book = OrderBook()\n    book.add(3)\n    print(total(book.items))\n\n\nmain()\n",
            ),
            (
                "shop/orders.py",
                "\"\"\"Orders and where they are kept.\"\"\"\nimport requests\n\n\nclass OrderBook:\n    \"\"\"Holds the orders of one customer.\"\"\"\n\n    def __init__(self):\n        self.items = []\n\n    def add(self, quantity):\n        \"\"\"Add an order line.\"\"\"\n        self.items.append(quantity)\n\n    def sync(self, url):\n        return requests.post(url, json=self.items)\n\n\ndef load_orders(url):\n    return requests.get(url).json()\n\n\ndef save_orders(book, url):\n    return book.sync(url)\n",
            ),
            (
                "shop/pricing.py",
                "\"\"\"Price arithmetic.\"\"\"\nimport requests\n\n\ndef total(items):\n    \"\"\"Sum of all order lines.\"\"\"\n    return sum(items)\n\n\ndef tax(amount):\n    return amount * 0.2\n\n\ndef rate(url):\n    return requests.get(url).json()\n",
            ),
        ],
    );
    run_settled(&root);
    assert_notes(
        &root,
        &[
            "01-Core/shop/shop.md",
            "01-Core/shop/Orders Module.md",
            "01-Core/shop/Pricing Module.md",
            "01-Core/shop/OrderBook.md",
            "00-Architecture/shop Startup Flow.md",
            "03-Integrations/requests.md",
            "05-Operations/Build and Test.md",
        ],
    );
    let vault = root.join("obsidian");
    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains(
            "**pyshop** is a Python codebase of 1 package and 4 source files.",
            "{home}"
        ),
        "{home}"
    );
    assert!(
        home.contains("[[01-Core/shop/_index|shop/]] — order handling for a small shop."),
        "{home}"
    );

    let unit = read(&vault, "01-Core/shop/shop.md");
    assert!(unit.starts_with(
        "---\ntags: [core, shop]\n---\n\n# shop\n\n> Order handling for a small shop.\n"
    ));
    assert!(unit.contains("- `pyproject.toml` — Python project manifest"));
    assert!(unit.contains("- `shop/__init__.py` — package root"));
    assert!(unit.contains("Runs from `__main__.py`."), "{unit}");
    assert!(unit.contains("- [[Orders Module]] — orders and where they are kept."));

    let book = read(&vault, "01-Core/shop/OrderBook.md");
    assert!(book.contains("> Holds the orders of one customer."));
    assert!(book.contains("Declared as `class OrderBook`."));
    assert!(book.contains("## See also\n\n- [[_index]]\n- [[Orders Module]]"));

    let flow = read(&vault, "00-Architecture/shop Startup Flow.md");
    assert!(flow.contains("```mermaid\nsequenceDiagram"));
    assert!(flow.contains("from the `__main__.py` entry point of `shop`"));
    assert!(flow.contains("- [[OrderBook]]") && flow.contains("- [[Pricing Module]]"));

    let requests = read(&vault, "03-Integrations/requests.md");
    assert!(requests.contains("> External package `requests`, imported by 2 source files."));
    assert!(requests.contains("- `pyproject.toml` — declares the dependency"));

    let ops = read(&vault, "05-Operations/Build and Test.md");
    assert!(ops.contains("- `pyproject.toml` — Python project manifest"));
    assert!(
        ops.contains("python -m pip install -e .\npython -m shop\n"),
        "{ops}"
    );
    assert!(!ops.contains("cargo"), "{ops}");
}

#[test]
fn a_typescript_package_gets_a_full_vault() {
    let (_dir, root) = named_repo(
        "storefront",
        &[
            (
                "package.json",
                "{\n  \"name\": \"webshop\",\n  \"description\": \"Storefront for the shop\",\n  \"main\": \"dist/index.js\",\n  \"scripts\": { \"build\": \"tsc\", \"start\": \"node dist/index.js\" },\n  \"dependencies\": { \"express\": \"^4.0.0\" }\n}\n",
            ),
            (
                "src/index.ts",
                "import express from \"express\";\nimport { Cart } from \"./cart\";\nimport { render } from \"./view\";\n\nconst app = express();\n\nfunction main(): void {\n  const cart = new Cart();\n  cart.add(2);\n  render(cart.total());\n  app.listen(3000);\n}\n\nmain();\n",
            ),
            (
                "src/cart.ts",
                "import express from \"express\";\n\n/** Something with a price. */\nexport interface Priced {\n  price(): number;\n}\n\n/** The items a visitor wants to buy. */\nexport class Cart implements Priced {\n  items: number[] = [];\n  add(n: number): void {\n    this.items.push(n);\n  }\n  total(): number {\n    return this.items.length;\n  }\n  price(): number {\n    return this.total();\n  }\n}\n\nexport function cartRouter() {\n  return express.Router();\n}\n",
            ),
            (
                "src/view.ts",
                "export function header(): string {\n  return \"shop\";\n}\nexport function footer(): string {\n  return \"bye\";\n}\nexport function render(total: number): string {\n  return header() + total + footer();\n}\n",
            ),
        ],
    );
    run_settled(&root);
    assert_notes(
        &root,
        &[
            "01-Core/webshop/webshop.md",
            "01-Core/webshop/Cart Module.md",
            "01-Core/webshop/View Module.md",
            "01-Core/webshop/Cart.md",
            "00-Architecture/webshop Startup Flow.md",
            "03-Integrations/express.md",
            "05-Operations/Build and Test.md",
        ],
    );
    let vault = root.join("obsidian");
    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains(
            "**storefront** is a TypeScript codebase of 1 package and 3 source files.",
            "{home}"
        ),
        "{home}"
    );
    let unit = read(&vault, "01-Core/webshop/webshop.md");
    assert!(unit.contains("> Storefront for the shop."), "{unit}");
    assert!(unit.contains("- `package.json` — package manifest"));
    assert!(unit.contains("Runs from `index.ts`."), "{unit}");
    assert!(unit.contains("- [[Cart Module]]") && unit.contains("- [[View Module]]"));

    let cart = read(&vault, "01-Core/webshop/Cart.md");
    assert!(cart.contains("> The items a visitor wants to buy."));
    assert!(cart.contains("- `src/cart.ts` — definition of `Cart`"));

    let express = read(&vault, "03-Integrations/express.md");
    assert!(express.contains("- `package.json` — declares the dependency"));
    let ops = read(&vault, "05-Operations/Build and Test.md");
    assert!(
        ops.contains("npm install\nnpm run build\nnpm run start\n"),
        "{ops}"
    );
}

#[test]
fn a_mixed_repository_documents_every_language() {
    let (_dir, root) = named_repo(
        "mixed",
        &[
            (
                "Cargo.toml",
                "[package]\nname = \"engine\"\ndescription = \"Order matching engine\"\n",
            ),
            ("src/lib.rs", "//! Order matching engine.\npub mod book;\n"),
            (
                "src/book.rs",
                "//! The order book.\n\n/// Holds resting orders.\npub struct OrderBook { pub depth: u64 }\n\nimpl OrderBook {\n    /// Create an empty book.\n    pub fn new() -> Self { Self { depth: 0 } }\n}\n",
            ),
            ("requirements.txt", "requests>=2\n"),
            (
                "analysis/__init__.py",
                "\"\"\"Reports on recorded trades.\"\"\"\n",
            ),
            (
                "analysis/report.py",
                "\"\"\"Daily trade reports.\"\"\"\n\n\nclass Report:\n    \"\"\"One day of trades.\"\"\"\n\n    def __init__(self):\n        self.rows = []\n\n    def add(self, row):\n        self.rows.append(row)\n\n    def total(self):\n        return len(self.rows)\n\n\ndef build(rows):\n    report = Report()\n    for row in rows:\n        report.add(row)\n    return report\n\n\nif __name__ == \"__main__\":\n    print(build([1, 2]).total())\n",
            ),
        ],
    );
    run_settled(&root);
    assert_notes(
        &root,
        &[
            "01-Core/engine/engine.md",
            "01-Core/engine/OrderBook.md",
            "01-Core/analysis/analysis.md",
            "01-Core/analysis/Report Module.md",
            "01-Core/analysis/Report.md",
            "00-Architecture/Package Dependency Flow.md",
            "05-Operations/Build and Test.md",
        ],
    );
    let vault = root.join("obsidian");
    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains(
            "**mixed** is a Rust and Python codebase of 1 crate, 1 Python package and 4 source files."
        ),
        "{home}"
    );
    assert!(home.contains("[[01-Core/engine/_index|engine/]]"));
    assert!(home.contains("[[01-Core/analysis/_index|analysis/]]"));

    // Rust notes keep their wording next to the Python ones.
    let engine = read(&vault, "01-Core/engine/engine.md");
    assert!(engine.contains("- `Cargo.toml` — package manifest"));
    assert!(engine.contains("Builds a library."));
    let report = read(&vault, "01-Core/analysis/Report.md");
    assert!(
        report
            .starts_with("---\ntags: [core, analysis]\n---\n\n# Report\n\n> One day of trades.\n")
    );

    let ops = read(&vault, "05-Operations/Build and Test.md");
    assert!(ops.contains("The repository holds 1 crate and 1 Python package."));
    assert!(ops.contains("cargo test --workspace"));
    assert!(ops.contains("python -m pip install -r requirements.txt"));
    assert!(ops.contains("python analysis/report.py"), "{ops}");
}

#[test]
fn a_java_module_gets_a_full_vault() {
    let pkg = "src/main/java/com/acme";
    let (_dir, root) = named_repo(
        "billing",
        &[
            (
                "pom.xml",
                "<project>\n  <artifactId>billing</artifactId>\n  <dependencies>\n    <dependency><groupId>org.slf4j</groupId></dependency>\n  </dependencies>\n</project>\n",
            ),
            (
                &format!("{pkg}/text/Named.java"),
                "package com.acme.text;\n\n/** Anything with a display name. */\npublic interface Named {\n    String name();\n}\n",
            ),
            (
                &format!("{pkg}/text/Label.java"),
                "package com.acme.text;\n\nimport org.slf4j.Logger;\n\n/** A printable label. */\npublic class Label implements Named {\n    private final String text;\n\n    public Label(String text) {\n        this.text = text;\n    }\n\n    public String name() {\n        return text;\n    }\n\n    public String upper() {\n        return text.toUpperCase();\n    }\n}\n",
            ),
            (
                &format!("{pkg}/text/Title.java"),
                "package com.acme.text;\n\nimport org.slf4j.Logger;\n\npublic class Title implements Named {\n    public String name() {\n        return \"title\";\n    }\n}\n",
            ),
            (
                &format!("{pkg}/app/App.java"),
                "package com.acme.app;\n\nimport com.acme.text.Label;\nimport com.acme.text.Title;\n\npublic class App {\n    public static void main(String[] args) {\n        Label label = new Label(\"x\");\n        Title title = new Title();\n        System.out.println(label.upper() + title.name());\n    }\n}\n",
            ),
        ],
    );
    run_settled(&root);
    assert_notes(
        &root,
        &[
            "01-Core/billing/billing.md",
            "01-Core/billing/Text Module.md",
            "01-Core/billing/Label.md",
            "03-Integrations/org.slf4j.md",
            "04-Patterns/Implementing Named Pattern.md",
            "05-Operations/Build and Test.md",
        ],
    );
    let vault = root.join("obsidian");
    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains(
            "**billing** is a Java codebase of 1 module and 4 source files.",
            "{home}"
        ),
        "{home}"
    );
    let pattern = read(&vault, "04-Patterns/Implementing Named Pattern.md");
    assert!(
        pattern.contains("```java\nclass NewType implements Named {\n    String name() {"),
        "{pattern}"
    );
    let ops = read(&vault, "05-Operations/Build and Test.md");
    assert!(ops.contains("- `pom.xml` — Maven build") && ops.contains("mvn package"));
}

#[test]
fn a_kotlin_module_gets_a_full_vault() {
    let kt = "src/main/kotlin/com/acme";
    let (_dir, root) = named_repo(
        "billing",
        &[
            ("settings.gradle.kts", "rootProject.name = \"billing\"\n"),
            (
                "build.gradle.kts",
                "plugins { kotlin(\"jvm\") }\n\ndependencies {\n    implementation(\"org.jetbrains.kotlinx:kotlinx-coroutines-core:1.7.3\")\n    implementation(libs.slf4j.api)\n}\n",
            ),
            (
                "gradle/libs.versions.toml",
                "[libraries]\nslf4j-api = \"org.slf4j:slf4j-api:2.0.9\"\n",
            ),
            ("gradlew", "#!/bin/sh\n"),
            (
                &format!("{kt}/text/Named.kt"),
                "package com.acme.text\n\n/** Anything with a display name. */\ninterface Named {\n    fun name(): String\n}\n",
            ),
            (
                &format!("{kt}/text/Label.kt"),
                "package com.acme.text\n\nimport kotlinx.coroutines.launch\nimport org.slf4j.Logger\n\n/** A printable label. */\nclass Label(private val text: String) : Named {\n    override fun name(): String = text\n\n    fun upper(): String = text.uppercase()\n}\n\nfun shout(label: Label): String = label.upper()\n",
            ),
            (
                &format!("{kt}/text/Title.kt"),
                "package com.acme.text\n\nimport org.slf4j.Logger\n\nclass Title : Named {\n    override fun name() = \"title\"\n}\n",
            ),
            (
                &format!("{kt}/app/Main.kt"),
                "package com.acme.app\n\nimport com.acme.text.Label\nimport com.acme.text.Title\nimport com.acme.text.shout\nimport kotlinx.coroutines.launch\n\nfun main() {\n    val label = Label(\"x\")\n    println(shout(label) + Title().name())\n}\n",
            ),
        ],
    );
    run_settled(&root);
    assert_notes(
        &root,
        &[
            "01-Core/billing/billing.md",
            "01-Core/billing/Text Module.md",
            "01-Core/billing/Named.md",
            "03-Integrations/org.slf4j.md",
            "03-Integrations/kotlinx.coroutines.md",
            "04-Patterns/Implementing Named Pattern.md",
            "05-Operations/Build and Test.md",
        ],
    );
    let vault = root.join("obsidian");
    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains(
            "**billing** is a Kotlin codebase of 1 module and 5 source files.",
            "{home}"
        ),
        "{home}"
    );
    assert!(
        home.contains("— Kotlin module `billing` with 2 modules."),
        "{home}"
    );
    let unit = read(&vault, "01-Core/billing/billing.md");
    assert!(unit.contains("Runs from `Main.kt`."), "{unit}");
    assert!(
        unit.contains("- `build.gradle.kts` — Gradle build"),
        "{unit}"
    );
    // A library named by its alias in the version catalog, and one named in
    // the string a Kotlin build writes; `kotlinx` is a library, not the platform.
    let slf4j = read(&vault, "03-Integrations/org.slf4j.md");
    assert!(
        slf4j.contains("- `build.gradle.kts` — declares the dependency: version `2.0.9`"),
        "{slf4j}"
    );
    let coroutines = read(&vault, "03-Integrations/kotlinx.coroutines.md");
    assert!(
        coroutines.contains("- `build.gradle.kts` — declares the dependency: version `1.7.3`"),
        "{coroutines}"
    );
    let pattern = read(&vault, "04-Patterns/Implementing Named Pattern.md");
    assert!(
        pattern.contains("```kotlin\nclass NewType : Named {\n    override fun name(): String {"),
        "{pattern}"
    );
    let ops = read(&vault, "05-Operations/Build and Test.md");
    assert!(
        ops.contains("- `build.gradle.kts` — Gradle build")
            && ops.contains("```sh\n./gradlew build\n```"),
        "{ops}"
    );
}

#[test]
fn a_module_of_java_and_kotlin_is_one_unit() {
    let (_dir, root) = named_repo(
        "shop",
        &[
            ("build.gradle.kts", "plugins { kotlin(\"jvm\") }\n"),
            (
                "src/main/java/com/acme/store/Item.java",
                "package com.acme.store;\n\n/** A thing for sale. */\npublic class Item {\n    public int price() {\n        return Tax.rate();\n    }\n}\n",
            ),
            (
                "src/main/kotlin/com/acme/store/Tax.kt",
                "package com.acme.store\n\n/** The tax. */\nobject Tax {\n    fun rate(): Int = 3\n}\n",
            ),
            (
                "src/main/kotlin/com/acme/store/Cart.kt",
                "package com.acme.store\n\n/** What a customer holds. */\nclass Cart {\n    fun total(item: Item): Int = item.price() + Tax.rate()\n}\n",
            ),
            (
                "src/main/kotlin/com/acme/app/Main.kt",
                "package com.acme.app\n\nimport com.acme.store.Cart\nimport com.acme.store.Item\n\nfun main() {\n    println(Cart().total(Item()))\n}\n",
            ),
            (
                "src/test/kotlin/com/acme/store/CartTest.kt",
                "package com.acme.store\n\nimport org.junit.jupiter.api.Test\n\nclass CartTest {\n    @Test\n    fun totals() {\n        Cart().total(Item())\n    }\n}\n",
            ),
        ],
    );
    run_settled(&root);
    assert_notes(
        &root,
        &[
            "01-Core/shop/shop.md",
            "01-Core/shop/Store Module.md",
            "01-Core/shop/Tax.md",
        ],
    );
    let vault = root.join("obsidian");
    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains("**shop** is a Kotlin codebase of 1 module and 5 source files."),
        "{home}"
    );
    let unit = read(&vault, "01-Core/shop/shop.md");
    assert!(
        unit.contains("> Kotlin and Java module `shop` with 2 modules."),
        "{unit}"
    );
    // One package, one note, whichever language wrote its types.
    let store = read(&vault, "01-Core/shop/Store Module.md");
    for line in [
        "- `public class Item` — A thing for sale.",
        "- `class Cart` — what a customer holds.",
        "- [[Tax]] — the tax.",
        "1. `Item.price` calls `Tax.rate` in [[Tax]].",
        "2. `Cart.total` calls `Tax.rate` in [[Tax]].",
    ] {
        assert!(store.contains(line), "{line}\n{store}");
    }
    // The test file is test code: no note of its own.
    assert!(!vault.join("01-Core/shop/CartTest.md").exists());
    let ops = read(&vault, "05-Operations/Build and Test.md");
    assert!(ops.contains("```sh\ngradle build\n```"), "{ops}");
}
