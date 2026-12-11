---
tags: [core, cw-wiki]
---

# Level

> `Level` enum defined in `cw_wiki::level` with 2 methods.

## What it does

How serious is a finding? `Level` answers with one of three values: note, warning or error. The analyses, the security scan and the CI report share it, so a threshold such as fail on warning means the same everywhere.

## Source

- `crates/cw-wiki/src/level.rs` — definition of `Level`

## How it works

`Level` orders note below warning below error, so `level >= threshold` is a valid test. `as_str` returns the lowercase word used in text, SARIF and JUnit output. `parse` turns that word back into a value; the command line and the API use it to read a threshold from the user.

## Items

Declared as `pub enum Level`.

Members:

- `pub fn as_str(self) -> &'static str` — public method, returns `&'static str`.
- `pub fn parse(text: &str) -> Option<Self>` — public method, returns `Option<Self>`; called by `check`, `security`.

## Used by

- [[Ci Module]] — from `CheckFinding`, `fails`, `to_junit`
- [[Security Module]] — from `Hit`, `SecurityFinding`
- [[cw-wiki]] — from `scans_source_files_and_skips_tests`
- [[Analysis Module]] — from `security`
- [[Check Module]] — from `check`
- [[Analysis Module (api)]] — from `security`

## Tested by

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/security.rs`

```sh
cargo test -p cw-wiki --test security
```

## What the tests protect

Nothing tests `Level` by itself. The security tests use its values, so they check a part of what it promises.

They pin which level the scan gives to each kind of finding: error for a hard-coded secret, warning for an insecure address, for a command built from text and for an SQL string built by formatting. They also check that `ci::fails` with the threshold error is true for a run holding such a finding, and that the JUnit report accepts the same threshold.

Unprotected: the order of the variants, which every comparison relies on, would survive a swap of note and warning unless that swap changed one of those cases. `as_str` and `parse` have no test: the exact lowercase words, the refusal of other spellings and of capitals, and the match between the words written to SARIF or JUnit and the words read back are all unchecked.

## Gotchas

- `parse` is case sensitive and returns nothing for unknown words, so the caller must handle the missing value.
- Do not reorder the variants. The comparison depends on their order.

## See also

- [[_index]]
- [[Level Module]]
