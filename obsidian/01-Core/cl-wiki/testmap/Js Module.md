---
tags: [core, cl-wiki, module]
---

# Js Module

> TypeScript and JavaScript tests: vitest, jest, mocha, Playwright, ava, `node --test` and `bun test`.

## What it does

Teaches the test map about JavaScript and TypeScript tests: vitest, jest, mocha, Playwright, ava, `node --test` and `bun test`. It says which files are tests, which tests they hold, and which command runs a file.

A test file is `*.test.*`, `*.spec.*` or `*.cy.*` with any JS or TS extension, or any source file under `__tests__`, `test`, `tests`, `e2e` or `cypress`. A test is a `test` or `it` call with a string title. A `describe` call only groups tests. The unit of running is the file.

End-to-end specs are test files too, but they reach the app through a browser, not through imports. So the import graph links them only to what they import, such as a page object. No guess is made about which pages a change shows.

## Source

- `crates/cl-wiki/src/testmap/js.rs` — module `cl_wiki::testmap::js`

## How it works

`is_test_path` checks the file name and folders. `find_tests` calls `titled_calls` for `test` and `it`. It skips comments that take whole lines, and `scan_line` finds the calls. `title_after` reads the title, past modifiers such as `.only` or `.skip`, and past the case table or condition of `.each`, `.for`, `.skipIf` and `.runIf`. The title may stand on a later line. When no title can be read, because the file makes titles while it runs, the `describe` titles stand in, so the file stays in the map.

`JsTests::command` walks up to the nearest folder with a `package.json`, then asks [[JsRepo]] for the package manager of that folder. It picks the runner in this order: what the file imports (`runner_in_imports`), else what the package's `test` script runs, else its dependencies (`package_runner`, falling back to the workspace root's package). It then writes the command through [[Pm Module]], for example `pnpm exec vitest run a.test.ts`.

Two runners skip the package manager. `bun test` gets `./<path>` from the repository root. `node --test` is written directly, with `cd <package> &&` in front when the package is below the root.

`JsTests::commands` folds the files of many impacted tests into one run per package and runner. It uses `split_files` to separate the program from the files at the end.

## Items

- `const MAX_FILES: usize` — more files than this in one run and the run is the package's whole test run.
- `fn runner_in(text: &str) -> Option<Runner>` — the runner a piece of text (a script, a file) names.
- `pub(super) fn is_test_path(path: &str) -> bool` — true for a file of JavaScript or TypeScript test code.
- `fn find_tests(text: &str) -> Vec<TestCase>` — the tests a file's text writes: `test('title'`, `it("title"` and ``it(`title` ``, with their modifiers (see `title_after`). A `describe` groups tests and is none. Only where no title can be read, because the file makes them while it runs (`it(c.name, ...)`), do its groups stand for its tests: a file of tests must stay in the map.
- `fn titled_calls(text: &str, names: &[&str]) -> Vec<TestCase>` — the calls of the functions `names` with a title, outside comments that take whole lines.
- `scan_line` — add the titled calls of `names` that start in the part `line` of `text`, its line number `index`. A title may stand on a later line.
- `fn title_after(mut rest: &str) -> Option<&str>` — the title of a test, from the text behind the name `test` or `it`: past modifiers such as `.only`, and past the table of cases or the condition that `.each`, `.for`, `.skipIf` and `.runIf` take first. `None` for any other member (`test.step`, `test.describe`) and for a title that is no string on one line.
- `fn after_argument(text: &str) -> Option<&str>` — the text behind the argument `text` opens with: a list in parentheses or a template string. Parentheses in strings do not count.
- `pub(super) struct JsTests` — internal struct; used by `LANGUAGES`.
- `fn runner_in_imports(text: &str) -> Option<Runner>` — the runner a test file's own imports name, which beats the package's.
- `fn split_files(command: &str) -> (String, Vec<String>)` — A command as its head (the program) and the test files at its end. A command with no file (a script run whole) is all head.

And 2 more private items with no comment.

## Depends on

- [[Testmap Module]] — uses `Env`, `ImpactedTestFile`, `TestCase`, `TestLanguage`
- [[Pm Module]] — uses `arg`, `exec`, `run_script`
- [[JsRepo]] — uses `manager_of`, `package_at`
- [[Python Module (testmap)]] — uses `words`
- [[Language]] — uses `Language`
- [[JsPackage]] — uses `json`
- [[TestKind]] — uses `TestKind`

## Used by

- [[Testmap Module]] — from `LANGUAGES`

## Tested by

6 tests inline in `crates/cl-wiki/src/testmap/js.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/test_files.rs`, `crates/cl-wiki/tests/testmap.rs`, `crates/cl-wiki/tests/testmap/c_cpp.rs`, `crates/cl-wiki/tests/testmap/csharp_go.rs`, `crates/cl-wiki/tests/testmap/js_py.rs`, `crates/cl-wiki/tests/testmap/jvm.rs`, `crates/cl-wiki/tests/testmap/near.rs`

```sh
cargo test -p cl-wiki --lib testmap::js::
cargo test -p cl-wiki --test test_files
cargo test -p cl-wiki --test testmap
```

## What the tests protect

The inline tests pin which paths count as test files: `*.test.*`, `*.spec.*` and files in test folders count, and a source file that is merely named `test.ts` does not. Titled `test` and `it` calls are found outside comments, also with a case table or condition, while `describe` and `test.step` are no tests. A file whose titles cannot be read is known by its groups. The runner is named from scripts and imports. Many files fold into one command whose head is the program.

The map tests build fixture repositories and check the exact command strings. A pnpm workspace gets one filtered command for each package, with the runner each package names, and a package that imports another by its name reaches that package's tests. npm runs a file through `npx`, yarn in both lock formats, and Bun with a path from the root. A runner the map does not know runs the package's test script whole, and a package with no script and no runner gives no command. `node --test` runs the file, and an end-to-end spec only follows its imports. Many test files in one package run as the runner with no file.

A barrel fixture holds that many tests reaching a module through an index file are named up to the cap and all counted.

Left unprotected: Bun in a workspace package, `node --test` below the root, mocha and ava commands, and names that hold one another such as `@playwright/test`.

## Gotchas

- An unknown runner runs the package's `test` script whole, and gives an empty command when there is no such script.
- Bun has no filter that runs a program in a workspace package, so the test script runs whole there.
- `bun test` takes a path from the repository root, written `./<path>`, while other runners take paths as the package folder sees them.
- More than 8 files in one run drops the file list, so the runner runs all of the package's tests.
- A source file that merely calls `test(` is not a test file, so `tests` gives nothing for it.
- Only comments that take whole lines are skipped.
- Names are matched in order, because one name can hold another, such as `@playwright/test` and `playwright test`. `ava` counts only as a whole word.

## See also

- [[_index]]
- [[cl-wiki]]
