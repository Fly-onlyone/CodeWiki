---
tags: [core, cw-wiki, module]
---

# Package Json Module

> What a `package.json` says about its package.

## Source

- `crates/cw-wiki/src/units/package_json.rs` — module `cw_wiki::units::package_json`

## How it works

1. `Ctx::part_of` in [[Discover Module]] calls `parse_package_json`.

## Items

- `const JS_EXTENSIONS: [&str; 8]` — private constant; used by `parse_package_json`.
- `pub(super) struct PackageJson` — what a `package.json` says about its package.
- `pub(super) fn parse_package_json(text: &str) -> PackageJson` — internal function, returns `PackageJson`; called by `Ctx::part_of`.

## Used by

- [[Discover Module]] — from `Part`, `part_of`
- [[Units Module]] — from `reads_package_json`

## Tested by

No test file reaches this code within three steps.

## See also

- [[_index]]
- [[cw-wiki]]
