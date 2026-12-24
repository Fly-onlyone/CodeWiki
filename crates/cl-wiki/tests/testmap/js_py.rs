use super::*;

fn impact_of(dir: &tempfile::TempDir, index: &Index, changed: &[&str]) -> testmap::Impact {
    let changed: Vec<String> = changed.iter().map(|c| c.to_string()).collect();
    testmap::impacted_tests(dir.path(), index, &changed).unwrap()
}

fn names_of(map: &testmap::TestMap, path: &str) -> Vec<String> {
    map.test_files
        .iter()
        .find(|t| t.path == path)
        .unwrap_or_else(|| panic!("{path} holds no test: {:?}", map.test_files))
        .tests
        .iter()
        .map(|t| t.name.clone())
        .collect()
}

/// A src-layout project that names pytest and is run with `uv`, and
/// `conftest.py` beside the tests.
fn pytest_fixture() -> (tempfile::TempDir, Index) {
    repo(&[
        (
            "pyproject.toml",
            "[project]\nname = \"shop\"\ndependencies = [\"requests\"]\n\n[dependency-groups]\ndev = [\"pytest>=8\"]\n",
        ),
        ("uv.lock", "version = 1\n"),
        ("src/shop/orders.py", "def place():\n    return 1\n"),
        (
            "src/shop/pricing.py",
            "from shop.orders import place\n\n\ndef total():\n    return place()\n",
        ),
        (
            "tests/conftest.py",
            "import pytest\n\n\n@pytest.fixture\ndef order():\n    return 1\n\n\ndef test_in_conftest():\n    pass\n",
        ),
        (
            "tests/test_orders.py",
            "import pytest\nfrom shop.orders import place\n\n\ndef test_place():\n    assert place()\n\n\nclass TestOrders:\n    def test_add(self):\n        pass\n\n    def helper(self):\n        pass\n\n\nclass Helper:\n    def test_not_collected(self):\n        pass\n",
        ),
        (
            "tests/test_pricing.py",
            "from shop.pricing import total\n\n\ndef test_total():\n    assert total()\n",
        ),
    ])
}

#[test]
fn maps_python_tests_and_the_pytest_command_that_runs_them() {
    let (dir, index) = pytest_fixture();
    let map = testmap::test_map(dir.path(), &index).unwrap();
    // `conftest.py` is support, a method of a class that is no `Test*` is not collected.
    let files: Vec<&str> = map.test_files.iter().map(|t| t.path.as_str()).collect();
    assert_eq!(files, ["tests/test_orders.py", "tests/test_pricing.py"]);
    assert_eq!(
        names_of(&map, "tests/test_orders.py"),
        ["test_place", "TestOrders::test_add"]
    );
    assert!(
        map.test_files
            .iter()
            .all(|t| t.kind == TestKind::Integration)
    );
    assert_eq!(map.tests_total, 3);
    let sources: Vec<&str> = map.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(sources, ["src/shop/orders.py", "src/shop/pricing.py"]);
    let orders = &map.files[0];
    assert_eq!(orders.direct.to_vec(), ["tests/test_orders.py"]);
    assert_eq!(orders.indirect, ["tests/test_pricing.py"]);

    let impact = impact_of(&dir, &index, &["src/shop/orders.py"]);
    let rows: Vec<(&str, u32)> = impact
        .test_files
        .iter()
        .map(|t| (t.path.as_str(), t.distance))
        .collect();
    assert_eq!(
        rows,
        [("tests/test_orders.py", 1), ("tests/test_pricing.py", 2)]
    );
    // One run, node ids, through the tool `uv.lock` names.
    assert_eq!(
        impact.commands,
        [
            "uv run pytest tests/test_orders.py::test_place tests/test_orders.py::TestOrders::test_add tests/test_pricing.py::test_total"
        ]
    );
    assert_eq!(
        impact_of(&dir, &index, &["src/shop/pricing.py"]).commands,
        ["uv run pytest tests/test_pricing.py::test_total"]
    );
}

#[test]
fn a_python_project_without_pytest_runs_unittest_by_module_name() {
    let (dir, index) = repo(&[
        ("app/__init__.py", ""),
        ("app/calc.py", "def add(a, b):\n    return a + b\n"),
        (
            "tests/test_calc.py",
            "import unittest\n\nfrom app.calc import add\n\n\nclass Base(unittest.TestCase):\n    pass\n\n\nclass CalcCase(Base):\n    def test_add(self):\n        self.assertEqual(add(1, 2), 3)\n\n    def test_sub(self):\n        pass\n\n    def check(self):\n        pass\n",
        ),
    ]);
    let map = testmap::test_map(dir.path(), &index).unwrap();
    assert_eq!(
        names_of(&map, "tests/test_calc.py"),
        ["CalcCase::test_add", "CalcCase::test_sub"]
    );
    let impact = impact_of(&dir, &index, &["app/calc.py"]);
    assert_eq!(
        impact.commands,
        ["python -m unittest tests.test_calc.CalcCase.test_add tests.test_calc.CalcCase.test_sub"]
    );
}

/// unittest runs only the methods of `TestCase` classes: for a test function
/// or a plain `Test*` class it says "Ran 0 tests". One such file is enough
/// for the whole project to need pytest, which runs its `TestCase` classes
/// too. No file says how pytest is set up there, so it runs as a module: only
/// then does it find the package beside the tests.
#[test]
fn tests_that_unittest_cannot_run_get_pytest_though_no_file_names_it() {
    let case = "import unittest\n\nfrom app.calc import add\n\n\nclass CalcCase(unittest.TestCase):\n    def test_add(self):\n        self.assertEqual(add(1, 2), 3)\n";
    let commands = |other: &str| {
        let (dir, index) = repo(&[
            ("app/__init__.py", ""),
            ("app/calc.py", "def add(a, b):\n    return a + b\n"),
            ("tests/test_calc.py", case),
            ("tests/test_other.py", other),
        ]);
        impact_of(&dir, &index, &["app/calc.py"]).commands
    };
    assert_eq!(
        commands("from app.calc import add\n\n\ndef test_three():\n    assert add(1, 2) == 3\n"),
        ["python -m pytest tests/test_calc.py::CalcCase::test_add tests/test_other.py::test_three"]
    );
    assert_eq!(
        commands(
            "from app.calc import add\n\n\nclass TestOther:\n    def test_three(self):\n        assert add(1, 2) == 3\n"
        ),
        [
            "python -m pytest tests/test_calc.py::CalcCase::test_add tests/test_other.py::TestOther::test_three"
        ]
    );
    // A second file of `TestCase` classes changes nothing.
    assert_eq!(
        commands(&case.replace("CalcCase", "OtherCase")),
        [
            "python -m unittest tests.test_calc.CalcCase.test_add tests.test_other.OtherCase.test_add"
        ]
    );
}

/// Without arguments unittest looks only into packages, so in a `tests`
/// folder with no `__init__.py` it finds nothing: however many files run,
/// their modules are named.
#[test]
fn many_unittest_files_are_named_and_never_left_to_discovery() {
    let mut files: Vec<(String, String)> = vec![
        ("app/__init__.py".into(), String::new()),
        (
            "app/calc.py".into(),
            "def add(a, b):\n    return a + b\n".into(),
        ),
    ];
    for n in 0..9 {
        files.push((
            format!("tests/test_n{n}.py"),
            format!("import unittest\n\nfrom app.calc import add\n\n\nclass Case{n}(unittest.TestCase):\n    def test_add(self):\n        add(1, 2)\n"),
        ));
    }
    let borrowed: Vec<(&str, &str)> = files
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let (dir, index) = repo(&borrowed);
    let named: Vec<String> = (0..9).map(|n| format!("tests.test_n{n}")).collect();
    assert_eq!(
        impact_of(&dir, &index, &["app/calc.py"]).commands,
        [format!("python -m unittest {}", named.join(" "))]
    );
}

#[test]
fn many_python_tests_run_by_file_and_then_whole() {
    let mut files: Vec<(String, String)> = vec![
        (
            "pyproject.toml".into(),
            "[tool.pytest.ini_options]\n".into(),
        ),
        (
            "engine/core.py".into(),
            "def core():\n    return 1\n".into(),
        ),
    ];
    let many: String = (0..10)
        .map(|i| format!("def test_n{i}():\n    core()\n\n\n"))
        .collect();
    files.push((
        "tests/test_many.py".into(),
        format!("from engine.core import core\n\n\n{many}"),
    ));
    files.push((
        "tests/test_one.py".into(),
        "from engine.core import core\n\n\ndef test_one():\n    core()\n".into(),
    ));
    let borrowed: Vec<(&str, &str)> = files
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let (dir, index) = repo(&borrowed);
    // A file with more than 8 tests is named whole; the other keeps its id.
    assert_eq!(
        impact_of(&dir, &index, &["engine/core.py"]).commands,
        ["pytest tests/test_many.py tests/test_one.py::test_one"]
    );
    // Past 8 files, the whole project.
    for n in 0..8 {
        files.push((
            format!("tests/test_extra{n}.py"),
            format!("from engine.core import core\n\n\ndef test_extra{n}():\n    core()\n"),
        ));
    }
    let borrowed: Vec<(&str, &str)> = files
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let (dir, index) = repo(&borrowed);
    assert_eq!(
        impact_of(&dir, &index, &["engine/core.py"]).commands,
        ["pytest"]
    );
}

#[test]
fn a_python_project_below_the_root_is_entered_first() {
    let (dir, index) = repo(&[
        (
            "services/billing/pyproject.toml",
            "[tool.poetry]\nname = \"billing\"\n",
        ),
        ("services/billing/poetry.lock", ""),
        (
            "services/billing/billing/invoice.py",
            "def issue():\n    return 1\n",
        ),
        (
            "services/billing/tests/test_invoice.py",
            "from billing.invoice import issue\n\n\ndef test_issue():\n    issue()\n",
        ),
    ]);
    assert_eq!(
        impact_of(&dir, &index, &["services/billing/billing/invoice.py"]).commands,
        ["cd services/billing && poetry run python -m pytest tests/test_invoice.py::test_issue"]
    );
}

#[test]
fn maps_pnpm_workspace_tests_and_the_commands_that_run_them() {
    let (dir, index) = repo(&[
        (
            "package.json",
            "{ \"name\": \"root\", \"private\": true, \"packageManager\": \"pnpm@9.1.0\" }\n",
        ),
        ("pnpm-workspace.yaml", "packages:\n  - 'packages/*'\n"),
        ("pnpm-lock.yaml", "lockfileVersion: '9.0'\n"),
        (
            "packages/ui/package.json",
            "{ \"name\": \"@acme/ui\", \"main\": \"src/button.ts\", \"scripts\": { \"test\": \"vitest run\" }, \"devDependencies\": { \"vitest\": \"^1\" } }\n",
        ),
        (
            "packages/ui/src/button.ts",
            "export function Button() { return 'b'; }\n",
        ),
        (
            "packages/ui/src/button.test.ts",
            "import { describe, it, expect } from 'vitest';\nimport { Button } from './button';\n\ndescribe('Button', () => {\n  it('renders', () => { expect(Button()).toBe('b'); });\n});\n",
        ),
        (
            "packages/web/package.json",
            "{ \"name\": \"web\", \"dependencies\": { \"@acme/ui\": \"workspace:*\" }, \"scripts\": { \"test\": \"jest\" }, \"devDependencies\": { \"jest\": \"^29\" } }\n",
        ),
        (
            "packages/web/src/app.ts",
            "import { Button } from '@acme/ui';\n\nexport function app() { return Button(); }\n",
        ),
        (
            "packages/web/src/app.test.ts",
            "import { app } from './app';\n\ntest('app shows the button', () => { expect(app()).toBe('b'); });\n",
        ),
    ]);
    let map = testmap::test_map(dir.path(), &index).unwrap();
    assert_eq!(
        names_of(&map, "packages/ui/src/button.test.ts"),
        ["renders"]
    );
    assert_eq!(
        names_of(&map, "packages/web/src/app.test.ts"),
        ["app shows the button"]
    );
    // `web` imports `@acme/ui` by its name, so the ui test is not alone.
    let impact = impact_of(&dir, &index, &["packages/ui/src/button.ts"]);
    let rows: Vec<(&str, u32)> = impact
        .test_files
        .iter()
        .map(|t| (t.path.as_str(), t.distance))
        .collect();
    assert_eq!(
        rows,
        [
            ("packages/ui/src/button.test.ts", 1),
            ("packages/web/src/app.test.ts", 2)
        ]
    );
    assert_eq!(
        impact.commands,
        [
            "pnpm --filter \"@acme/ui\" exec vitest run src/button.test.ts",
            "pnpm --filter web exec jest src/app.test.ts"
        ]
    );
}

#[test]
fn each_manager_runs_a_test_file_its_own_way() {
    let test = "import { x } from './a';\n\ntest('x works', () => { x(); });\n";
    let source = "export function x() {}\n";
    let case = |manager_files: &[(&str, &str)], package: &str| {
        let mut files: Vec<(&str, &str)> = vec![
            ("package.json", package),
            ("src/a.ts", source),
            ("src/a.test.ts", test),
        ];
        files.extend_from_slice(manager_files);
        let (dir, index) = repo(&files);
        impact_of(&dir, &index, &["src/a.ts"]).commands
    };
    let jest = "{ \"name\": \"p\", \"scripts\": { \"test\": \"jest\" } }\n";
    assert_eq!(case(&[], jest), ["npx jest src/a.test.ts"]);
    assert_eq!(
        case(&[("yarn.lock", "# yarn lockfile v1\n")], jest),
        ["yarn jest src/a.test.ts"]
    );
    assert_eq!(
        case(&[("yarn.lock", "__metadata:\n  version: 8\n")], jest),
        ["yarn jest src/a.test.ts"]
    );
    assert_eq!(
        case(
            &[("bun.lock", "{ \"lockfileVersion\": 1 }\n")],
            "{ \"name\": \"p\", \"scripts\": { \"test\": \"bun test\" } }\n"
        ),
        ["bun test ./src/a.test.ts"]
    );
    // A runner the map does not know runs the test script whole.
    assert_eq!(
        case(
            &[("pnpm-lock.yaml", "lockfileVersion: '9.0'\n")],
            "{ \"name\": \"p\", \"scripts\": { \"test\": \"tap\" } }\n"
        ),
        ["pnpm run test"]
    );
    // And a package with no test script and no runner has no command.
    assert!(case(&[], "{ \"name\": \"p\" }\n").is_empty());
}

#[test]
fn node_test_runs_the_file_and_an_e2e_spec_only_follows_its_imports() {
    let (dir, index) = repo(&[
        (
            "package.json",
            "{ \"name\": \"lib\", \"scripts\": { \"test\": \"node --test\" } }\n",
        ),
        ("src/a.js", "export function a() { return 1; }\n"),
        (
            "test/a.test.js",
            "import test from 'node:test';\nimport { a } from '../src/a.js';\n\ntest('a returns one', () => { a(); });\n",
        ),
        ("src/app.js", "export function app() { return 2; }\n"),
        ("e2e/pages/login.js", "export function login() {}\n"),
        (
            "e2e/login.spec.js",
            "import { test } from '@playwright/test';\nimport { login } from './pages/login.js';\n\ntest('logs in', async () => { login(); });\n",
        ),
    ]);
    let impact = impact_of(&dir, &index, &["src/a.js"]);
    assert_eq!(impact.commands, ["node --test test/a.test.js"]);
    // The app's source is not an import of the spec: nothing runs it.
    let impact = impact_of(&dir, &index, &["src/app.js"]);
    assert!(impact.test_files.is_empty());
    assert_eq!(impact.untested_changes, ["src/app.js"]);
    // A page object the spec imports does.
    let impact = impact_of(&dir, &index, &["e2e/pages/login.js"]);
    assert_eq!(impact.commands, ["npx playwright test e2e/login.spec.js"]);
}

#[test]
fn many_js_test_files_run_whole() {
    let mut files: Vec<(String, String)> = vec![
        (
            "package.json".into(),
            "{ \"name\": \"p\", \"devDependencies\": { \"vitest\": \"1\" } }\n".into(),
        ),
        ("src/a.ts".into(), "export function a() {}\n".into()),
    ];
    for n in 0..9 {
        files.push((
            format!("src/t{n}.test.ts"),
            format!("import {{ a }} from './a';\n\ntest('t{n}', () => a());\n"),
        ));
    }
    let borrowed: Vec<(&str, &str)> = files
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let (dir, index) = repo(&borrowed);
    assert_eq!(
        impact_of(&dir, &index, &["src/a.ts"]).commands,
        ["npx vitest run"]
    );
}

#[test]
fn the_map_from_the_scan_is_the_map_from_the_index() {
    for (dir, index) in [
        fixture(),
        csharp_fixture(),
        go_fixture(),
        jvm_fixture(),
        cpp_fixture(),
        pytest_fixture(),
        near_fixture(),
    ] {
        let facts = cl_parse::scan_repo(dir.path()).unwrap();
        let from_index = testmap::test_map(dir.path(), &index).unwrap();
        assert!(!from_index.test_files.is_empty());
        assert_eq!(testmap::test_map_of(dir.path(), &facts), from_index);
    }
}

#[test]
fn a_test_file_carries_no_suite_note_in_its_json() {
    let (dir, index) = fixture();
    let map = testmap::test_map(dir.path(), &index).unwrap();
    assert!(map.test_files.iter().all(|t| t.note.is_none()));
    let json = serde_json::to_value(&map.test_files[0]).unwrap();
    assert!(json.get("note").is_none(), "{json}");
    let impact = impact_of(&dir, &index, &["crates/lib/src/util.rs"]);
    let json = serde_json::to_value(&impact.test_files[0]).unwrap();
    assert!(json.get("note").is_none(), "{json}");
}
