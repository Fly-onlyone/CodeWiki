---
tags: [core, cw-wiki, module]
---

# Security Module

> Security pattern findings for Rust source.

## What it does

Finds common security mistakes in Rust source with a set of narrow text rules. It needs no parser and no network. Each rule looks at code in which comments and string contents are blanked (see [[Rustscan Module]]), so a rule cannot fire on prose or on text inside a string. Test code is skipped. The rules prefer silence over recall: they flag what deserves a reviewer's look. The CLI, the API and the CI check use the findings.

## Source

- `crates/cw-wiki/src/security.rs` — module `cw_wiki::security`

## How it works

`scan` goes over every indexed Rust file outside test folders, reads it from disk and calls `scan_source`. A file deleted since the last index is skipped. `scan_source` builds a [[Scanned]] value and runs eight rules. Each rule adds a `Hit` with an offset, a level and a message:

- unsafe blocks (warning)
- hard-coded secrets (error): known credential shapes such as private keys, AWS key ids, GitHub and Slack tokens; or a high-entropy string of 16 or more characters assigned to a name like `token` or `password`
- command injection (warning): a shell started with a `format!`-built line, or a `format!`-built program name
- SQL built with `format!` and run-time values (warning)
- TLS verification switched off (error)
- `env::set_var` and `remove_var` (warning)
- world-writable file modes (warning)
- `http://` URLs to remote hosts (warning)

Hits inside test regions are dropped. Offsets become line numbers. Unsafe hits are dropped when `has_safety_comment` finds a `// SAFETY:` comment above the statement or on the first line inside the block. A finding is also dropped when the line or the line above holds an allowance comment: `codelore-allow`, or the older `codewiki-allow` of a repository set up by CodeWiki (`allows` checks both markers in `ALLOW_MARKERS`). Results are sorted by line and rule, with one finding per line and rule.

## Items

- `pub const UNSAFE_BLOCK: &str` — an `unsafe { … }` block with no `// SAFETY:` comment. `unsafe fn`, `impl` and `trait` are declarations and are not reported.
- `pub const HARDCODED_SECRET: &str` — A recognisable credential, or a high-entropy literal assigned to a name such as `token`, `secret`, `password` or `api_key`.
- `pub const COMMAND_INJECTION: &str` — `Command::new` on a shell with a `format!`-built command line, or with a program name whose first word `format!` fills in. A bare `Command` counts only in a file that imports `process::Command` and defines no `Command` of its own; `process::Command::new` always counts.
- `pub const SQL_FORMAT: &str` — A SQL statement passed through `format!` with interpolated values.
- `pub const TLS_DISABLED: &str` — certificate or hostname verification switched off on a TLS client.
- `pub const ENV_SET_VAR: &str` — `std::env::set_var` or `remove_var`.
- `pub const WORLD_WRITABLE: &str` — A Unix file mode whose "other" digit includes write.
- `pub const INSECURE_HTTP: &str` — an `http://` URL literal whose host is not local, private or reserved.
- `pub struct SecurityFinding` — public struct; used by `scan`, `scan_source`, `security`.
- `struct Hit` — A finding before its offset is turned into a line.
- `fn call_args(s: &Scanned, from: usize) -> Option<(usize, &str)>` — text inside the bracket that opens at or after `from`, when only whitespace separates the two.
- `fn unsafe_blocks(s: &Scanned, out: &mut Vec<Hit>)` — private function; called by `scan_source`.
- `fn hardcoded_secrets(s: &Scanned, out: &mut Vec<Hit>)` — private function; called by `scan_source`.
- `fn command_injection(s: &Scanned, out: &mut Vec<Hit>)` — private function; called by `scan_source`.
- `fn is_constant_name(name: &str) -> bool` — A constant by naming convention: `MAX_ROWS`, `COLUMNS`.
- `fn sql_format(s: &Scanned, out: &mut Vec<Hit>)` — private function; called by `scan_source`.
- `fn has_safety_comment(lines: &[&str], at: usize) -> bool` — true when a `// SAFETY:` comment states why the `unsafe` block on line `at` (1-based) is sound. The comment is in the run of comments directly above the statement that holds the block, found by walking up past the statement's own earlier lines (`let previous =`), or it is the first line inside a block that opens at the end of line `at`.
- `const ALLOW_MARKERS: [&str; 2]` — the marker of an allowance, and the one a repository set up by CodeWiki wrote, which still counts. A later release removes the legacy one.
- `pub fn scan_source(path: &str, source: &str) -> Vec<SecurityFinding>` — findings in one Rust source file. `path` is repo-relative.
- `pub fn scan(root: &Path, index: &Index) -> Result<Vec<SecurityFinding>>` — findings across every indexed Rust file, by file, line and rule.

And 29 more items.

## Depends on

- [[Scanned]] — uses `Scanned`, `in_test`, `line_of`, `literal_at`
- [[Index]] — uses `Index`, `files`
- [[Error Module]] — uses `Result`
- [[Rustscan Module]] — uses `is_test_path`
- [[Level]] — uses `Level`
- [[Literal]] — uses `Literal`

## Used by

- [[cw-wiki]] — from `a_bare_command_is_the_process_one_only_where_imported`, `a_format_program_name_fires_only_when_its_first_word_is_filled_in`, `commands_built_from_interpolated_shell_strings`, `rules`
- [[Ci Module]] — from `RULES`, `check`
- [[Analysis Module]] — from `security`
- [[Analysis Module (api)]] — from `security`

## Tested by

11 tests inline in `crates/cw-wiki/src/security.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/security.rs`, `crates/cw-wiki/tests/test_files.rs`

```sh
cargo test -p cw-wiki --lib security::
cargo test -p cw-wiki --test security
cargo test -p cw-wiki --test test_files
```

## What the tests protect

The inline tests check each rule on small source strings, both ways: the rule fires on the risky shape and stays silent on the safe look-alike. They hold these promises: an `unsafe` block is reported but an `unsafe fn` signature is not, and a `// SAFETY:` comment silences a block; a secret needs both a secret-like name and a generated-looking value; SQL and plain HTTP are flagged only when built from interpolated values or aimed at remote hosts; disabled TLS checks, environment changes and world-writable modes are reported; test code is skipped; and each finding carries its level and a rule id declared in the CI rule table.

The allowance marker is pinned both ways. `codelore-allow` silences a finding only in a comment and only for its own rule (or for any rule when no rule is named), and the legacy `codewiki-allow` still counts the same way.

The integration tests run the scan over a fixture repository. They show that only Rust files outside test folders are read, that a comment holding `unsafe { }` or a URL gives nothing, that findings come out in file, line and rule order, and that a file deleted after indexing is skipped. They pin the command rule: a shell started with an interpolated string is flagged, a bare `Command` counts only where `process::Command` is imported, and a `format!` program name fires only when its first word is filled in. Another test shows that `check` turns findings into `security/...` rules, that a hard-coded secret fails the default gate, and that the text, SARIF and JUnit outputs name them. The test-file tests show that unit-test files kept apart from their module, and build scripts, give no finding.

Left unprotected: the world-writable and TLS rules through a full repository, and non-Rust files that look like Rust.

## Gotchas

- To silence one rule write `// codelore-allow: security/<rule>` on the line or the line above. A bare `// codelore-allow` silences all rules there. The legacy `codewiki-allow` still works for now; its code comment says a later release removes it.
- An allowance marker counts only inside a comment, and an allowance for another rule does not cover the finding.
- The SAFETY comment is searched upward past the statement's own earlier lines, such as a `let x =` line, and past attributes. A blank line or code between comment and statement breaks the link.
- Secret detection ignores names ending in `_env`, `_path`, `_url`, `_id` and similar. It also ignores placeholder words like `example`, ALL_CAPS names, URLs and values without both letters and digits.
- Plain HTTP is only flagged for remote hosts. Localhost, private ranges, reserved top-level names, single-label names and schema or XML namespace hosts are exempt.
- Only Rust files are scanned.

## See also

- [[_index]]
- [[cw-wiki]]
