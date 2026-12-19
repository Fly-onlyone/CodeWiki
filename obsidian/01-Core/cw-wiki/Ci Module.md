---
tags: [core, cw-wiki, module]
---

# Ci Module

> Findings for continuous integration, as text, SARIF or JUnit.

## What it does

A CI system needs one list of problems it can fail a build on or show on a pull request. This module collects the results of the other analyses into that list and prints it as plain text, SARIF (for code-scanning services) or JUnit XML (for test dashboards).

## Source

- `crates/cw-wiki/src/ci.rs` — module `cw_wiki::ci`

## How it works

`check` runs each analysis and maps every result to a `CheckFinding` with a rule id, level, message, file and line:

- Dead code: only symbols whose certainty is `Likely`, as warnings.
- File health: each finding becomes `health/<detector>`; a penalty of 2 or more is a warning, less is a note. Dead-code findings are skipped here since they are reported per symbol.
- Doc drift: missing source, dead path and subject gone are warnings, a changed source is a note, a broken link is an error.
- Stale decisions: warnings.
- Security scan results are copied with their own rule and level.
- Test reach: each source file in the test map's `untested` list becomes a note under the rule `tests/unreached`, with the message "No test reaches this file."

The list is sorted by file, line, rule, then message, so output is stable between runs.

`fails` is true when any finding is at or above the threshold [[Level]]. `to_text` prints one line per finding and a summary count. `to_sarif` writes SARIF 2.1.0 with all rules listed, the tool named `codelore`. `to_junit` writes one test case per rule in `RULES`, in a test suite named `codelore check`; a case fails when a finding of that rule reaches the threshold.

## Items

- `pub struct CheckFinding` — public struct; used by `check`, `fails`, `to_junit`, `to_sarif` and 1 more.
- `pub(crate) const RULES: [(&str, &str); 24]` — what each rule means, shown by tools that list rules.
- `const UNREACHED: &str` — the rule of a source file that no test reaches.
- `pub fn check(root: &Path, index: &Index) -> Result<Vec<CheckFinding>>` — run every analysis and return findings sorted by file, line and rule.
- `pub fn fails(findings: &[CheckFinding], threshold: Level) -> bool` — true when any finding is at or above `threshold`.
- `pub fn to_text(findings: &[CheckFinding]) -> String` — public function, returns `String`; called by `check`.
- `pub fn to_sarif(findings: &[CheckFinding]) -> Value` — SARIF 2.1.0, the format code-scanning services ingest.
- `fn xml_escape(text: &str) -> String` — private function, returns `String`; called by `to_junit`.
- `pub fn to_junit(findings: &[CheckFinding], threshold: Level) -> String` — JUnit XML: one test case per rule, failing when the rule has findings at or above `threshold`. Rules with no findings pass, so the report shows what was checked.

## Depends on

- [[Security Module]] — uses `COMMAND_INJECTION`, `ENV_SET_VAR`, `HARDCODED_SECRET`, `INSECURE_HTTP`
- [[Health Module]] — uses `dead_code`, `doc_drift`, `file_health`
- [[cw-core]] — uses `VAULT_DIR`, `VERSION`
- [[Error Module]] — uses `Result`
- [[Decisions Module]] — uses `list`
- [[Testmap Module]] — uses `test_map`
- [[Index]] — uses `Index`
- [[Level]] — uses `Level`

## Used by

- [[cw-wiki]] — from `check_notes_each_file_no_test_reaches`, `check_reports_security_findings_as_rules`
- [[Check Module]] — from `check`

## Tested by

4 tests inline in `crates/cw-wiki/src/ci.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/security.rs`, `crates/cw-wiki/tests/testmap/near.rs`

```sh
cargo test -p cw-wiki --lib ci::
cargo test -p cw-wiki --test security
cargo test -p cw-wiki --test testmap
```

## What the tests protect

The inline tests use hand-made findings and hold the output formats: the threshold decides failure, the text output has the expected line shape and totals, SARIF carries the required keys, the tool name `codelore` and every rule it reports, and JUnit fails only rules at the threshold, escapes XML characters, counts all rules in its header and keeps rule ids unique.

Tests of the suites run `check` on a real fixture. The security suite shows that security findings come out as rules, fail at the error level and appear in text, SARIF and JUnit. The test map suite (`crates/cw-wiki/tests/testmap/near.rs`) runs `check` on the fixture of `crates/cw-wiki/tests/testmap.rs` and shows that the one source file no test reaches is reported as a note under `tests/unreached`, with line 0 and the message "No test reaches this file.", and that such a note alone does not fail an error threshold.

Left unprotected: the mapping of dead code, file health, doc drift and stale decisions into findings has no test here, so a wrong level for one of those rules would pass. The sort order is checked only through the fixtures, not by a test aimed at it.

## Gotchas

- `RULES` must list every rule id that `check` can emit. JUnit and SARIF only show rules from that table, and a test checks that ids are unique and that every rule the test findings use is declared.
- Line 0 means the finding is about the whole file; SARIF then omits the region, and the text output prints the file alone.
- A rule with findings below the threshold still passes in JUnit.
- Doc-drift files are reported under the vault folder path, not the repo source path.
- `tests/unreached` is a note, never a warning. It comes from the dependency graph, so it is not a measured coverage figure.
- `xml_escape` replaces control characters with spaces because XML 1.0 cannot hold them.

## See also

- [[_index]]
- [[cw-wiki]]
