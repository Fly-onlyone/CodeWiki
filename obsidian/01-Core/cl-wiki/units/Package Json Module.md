---
tags: [core, cl-wiki, module]
---

# Package Json Module

> What a `package.json` says about its package.

## What it does

A JavaScript or TypeScript package describes itself in a `package.json`. This module reads that file and keeps what the unit finder needs: the package name, its description, the files where the code starts, and the names of its scripts.

## Source

- `crates/cl-wiki/src/units/package_json.rs` — module `cl_wiki::units::package_json`

## How it works

`parse_package_json` parses the text as JSON. If that fails it returns an empty `PackageJson` instead of an error. Entry paths are collected in a fixed order: `main`, then `bin` (a single string, or every value of an object), then every word of the `start` script that ends in a JavaScript or TypeScript extension (`ts`, `tsx`, `mts`, `cts`, `js`, `jsx`, `mjs`, `cjs`). Empty entries are dropped. The script names are the keys of `scripts`. `Ctx::part_of` in [[Discover Module]] calls it.

## Items

- `const JS_EXTENSIONS: [&str; 8]` — private constant; used by `parse_package_json`.
- `pub(super) struct PackageJson` — what a `package.json` says about its package.
- `pub(super) fn parse_package_json(text: &str) -> PackageJson` — internal function, returns `PackageJson`; called by `Ctx::part_of`.

## Used by

- [[Discover Module]] — from `Part`, `part_of`

## Tested by

- `crates/cl-wiki/src/units/tests.rs`

```sh
cargo test -p cl-wiki --lib units::tests::
```

## What the tests protect

One test reads a whole `package.json` through `parse_package_json`. It holds that the name is kept, that entry paths come in the order `main`, then `bin`, then the file of the `start` script, and that the script names are listed. A word of `start` that is no JavaScript file, such as `node`, is not an entry, and the `test` script gives none. Text that is not JSON gives an empty name instead of an error.

Not checked: a `bin` written as a single string, the description, trimming of values, and the dropping of empty entries.

## Gotchas

- A broken `package.json` gives an empty result, silently. The unit then has no name or entries from it.
- Entries are paths as written, not resolved. Resolving them is the job of the JavaScript build reader.
- Only the `start` script is searched for entry files; `dev` or `serve` scripts are ignored.

## See also

- [[_index]]
- [[cl-wiki]]
