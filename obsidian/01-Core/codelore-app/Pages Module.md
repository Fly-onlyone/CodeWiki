---
tags: [core, codelore-app, module]
---

# Pages Module

> The report pages: decisions, dead code, health, drift and the rest.

## What it does

These are the report pages of the app: decisions, dead code, code health, documentation drift, tests, coverage, security, refactoring, ownership, change coupling, workspace and API contracts. The backend sends plain JSON. Each `*_page` function here turns that JSON into a [[Doc]], a small page model that the app draws. The pages for settings live in a different file, `settings_pages.rs`. No page does any I/O: JSON in, `Doc` out, which is why they are easy to test.

## Source

- `crates/codelore-app/src/pages.rs` — module `codelore_app::pages`

## How it works

Every page follows one shape. It reads the JSON with three small helpers (`list` for arrays, `strings` for string arrays, `string` for text), builds a `Doc` with a title and a lead sentence, then pushes blocks: stat tiles, tables, cards or lists. When there is nothing to show, it pushes an empty-state block with a hint and returns early.

Some pages sort first: `health_page` drops files with no findings and puts the lowest score first; `security_page` orders error, warning, then the rest; `coverage_page` shows the least covered files. Scores map to a tone: 0 to 4 is error, 5 to 7 is warning, the rest is success. Line coverage maps its own way: 80 percent and up is success, 50 and up is warning, below that is error.

`tests_page` draws one row for each test file: kind, count of tests and the command that runs it. The path in the first cell is always set in the code font. When the backend names a suite note for the file, the path is a link to that note; without one it is a link to the file. Files that no test reaches follow in a list.

`ownership_page` and `coupling_page` both read the commit history through `history_files`. Ownership counts files led per author and lists files with a bus factor of 1, meaning only one person has worked on them. Coupling lists each pair of files that change together once, and ranks pairs by strength.

Numbers come out through `number`, which prints a dash for a missing value instead of failing.

## Items

- `fn list<'a>(value: &'a Value, key: &str) -> Vec<&'a Value>` — private function, returns `Vec<&'a Value>`; called by `contracts_page`, `coupling_page`, `coverage_page`, `drift_page` and 3 more.
- `fn string<'a>(value: &'a Value, key: &str) -> &'a str` — private function, returns `&'a str`; called by `contracts_page`, `coupling_page`, `coverage_page`, `dead_code_page` and 8 more.
- `fn number(value: &Value) -> String` — A number as the backend sent it; a dash when it sent none.
- `fn file_list(paths: &[&str], limit: usize) -> Block` — A list of file links, one to a line.
- `pub fn decisions_page(rows: &Value) -> Doc` — the decision records with their status and staleness.
- `pub fn dead_code_page(rows: &Value) -> Doc` — private symbols that nothing refers to.
- `pub fn health_page(rows: &Value) -> Doc` — file health scores, worst first. Files without findings are left out.
- `pub fn drift_page(report: &Value) -> Doc` — documentation drift and coverage.
- `pub fn tests_page(map: &Value) -> Doc` — the test map: where the tests are and which files have none.
- `pub fn coverage_page(report: &Value) -> Doc` — imported line coverage, least covered first.
- `pub fn no_coverage_page() -> Doc` — the coverage page of a repository with no report: where the backend looks for one, and how to bring one from elsewhere.
- `pub fn security_page(rows: &Value) -> Doc` — security findings, most severe first.
- `pub fn refactor_page(rows: &Value) -> Doc` — refactoring suggestions with their evidence and steps.
- `pub fn ownership_page(history: &Value) -> Doc` — who knows the code: authors by the files they lead, and files only one person has worked on.
- `pub fn coupling_page(history: &Value) -> Doc` — files that tend to change in the same commit.
- `pub fn workspace_page(workspace: &Value) -> Doc` — every registered repository side by side.
- `pub fn contracts_page(contracts: &Value) -> Doc` — HTTP endpoints across the workspace: who provides what each repository calls, and what nothing provides or calls.

And 2 more private items with no comment.

## Depends on

- [[Doc Module]] — uses `Line`, `chip`, `code`, `file`
- [[Doc]] — uses `Doc`, `heading`, `lead`, `new`
- [[cl-core]] — uses `COVERAGE_REPORTS`
- [[Block]] — uses `Block`

## Used by

- [[codelore-app]] — from `open_coverage`, `run_command`

## Tested by

9 tests inline in `crates/codelore-app/src/pages.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app pages::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The tests are inline unit tests in `crates/codelore-app/src/pages.rs`. They feed each page a small JSON value and read the resulting `Doc` back as words, headings, plain table cells and link actions.

They hold in place what the pages promise: a stale decision record is marked and its cited files become links; health shows only files with findings, worst first; drift links notes and states the coverage share; ownership and coupling list each pair of files once; the workspace and contracts pages group rows under their headings; security sorts by severity; the dead code page links symbol and file. For the tests page they check that a file links to its suite note when the backend names one and to the file otherwise, and that the path cell is in the code font in both cases (the whole link span is compared, not only its text). The no-coverage page lists every place the backend looks for a report and names the `codelore coverage --report <file>` command, and it is not an alert. Several tests also check the empty-state text, so a page with no data keeps saying so.

What they leave unprotected: the caps on long lists (nothing sends enough rows to hit them), the tone given to scores and coverage percents, a missing or mistyped key (the helpers hide it, and no test feeds a page malformed data), and how the blocks look on screen, since the tests stop at the `Doc` model.

## Gotchas

- A missing or mistyped key never fails. The helpers return an empty string or list, so a backend field rename shows up as a blank cell, not an error.
- Lists are capped: file lists at 60 or 80, solo files at 40, coupling pairs at 80, matched contract calls at 200. A long report is silently cut.
- Coupling pairs are stored on both files. The page keeps only the direction where the path sorts first, so each pair appears once.
- The dead code page does not hide anything: entries marked possible stay in the table with a neutral tone. Only likely gets a warning tone.
- Column widths are set by weights. The test file column of the tests page has the largest weight, because long test paths squeezed there before.
- Tests check pages through `words()`, `tables()` and `actions()` on the `Doc`, so a changed label breaks a test on purpose.

## See also

- [[_index]]
- [[codelore-app]]
