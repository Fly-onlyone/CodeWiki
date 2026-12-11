---
tags: [core, cw-parse, module]
---

# Manager Detect Module

> What tells which package manager a folder uses: its lock files and the `packageManager` field of its `package.json`.

## Source

- `crates/cw-parse/src/jsbuild/manager_detect.rs` — module `cw_parse::jsbuild::manager_detect`

## Items

- `pub(super) const LOCK_FILES: [(&str, Manager); 6]` — lock files, in the order that decides when a folder holds several.
- `pub(super) fn parse_package_manager(field: &str) -> Option<(Manager, Option<u32>)>` — `pnpm@9.1.0+sha512...` as (manager, major version).

## Depends on

- [[Manager]] — uses `Manager`

## Used by

- [[JsRepo]] — from `manager_of`

## Tested by

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/health.rs`, `crates/cw-wiki/tests/test_files.rs`, `crates/cw-wiki/tests/testmap.rs`, `crates/cw-wiki/tests/testmap/c_cpp.rs`, `crates/cw-wiki/tests/testmap/csharp_go.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`
- and 3 more

```sh
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
cargo test -p cw-wiki --test test_files
cargo test -p cw-wiki --test testmap
```

## See also

- [[_index]]
- [[cw-parse]]
