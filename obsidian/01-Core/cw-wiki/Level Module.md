---
tags: [core, cw-wiki, module]
---

# Level Module

> Severity of a finding, shared by the analyses and the CI report.

## What it does

This tiny module holds one type, [[Level]], the severity of a finding. The health checks, the security scan and the CI report all use it, so a finding means the same thing everywhere. It sorts from note to error, so a threshold comparison works.

## Source

- `crates/cw-wiki/src/level.rs` — module `cw_wiki::level`

## How it works

`Level` has three values in order: note, warning, error. Its derived ordering follows that order, so code can ask whether a finding is at or above a threshold with a plain comparison. `as_str` gives the lowercase word, and `parse` reads it back. Serialisation uses the same lowercase words.

## Items

- [[Level]] — enum

## Tested by

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/security.rs`

```sh
cargo test -p cw-wiki --test security
```

## What the tests protect

No test is aimed at this module, and it has none inside. The security tests use `Level` as the severity of findings, so they run it and check a little of what it promises.

They pin that the scan gives a hard-coded secret the level error, and an insecure address, a command built from text and an SQL string built by formatting the level warning. They also check that the CI helpers work with the ordering: a threshold at error makes a run with such a finding fail, and the JUnit report is built for the same threshold.

Unprotected: the ordering of the three levels is checked only through those two cases, so a swap of note and warning would pass. The reading of words by `parse` (exact, lowercase, nothing for any other word), `as_str`, and the lowercase form in saved data have no test. A level written to a file and read back is not checked here.

## Gotchas

- `parse` is exact. It accepts only the lowercase words `note`, `warning` and `error`, and returns nothing for anything else.
- The order of the variants in the source matters. Changing it changes every threshold check.

## See also

- [[_index]]
- [[cw-wiki]]
