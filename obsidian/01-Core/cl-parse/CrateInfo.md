---
tags: [core, cl-parse]
---

# CrateInfo

> One Cargo package found in the repository.

## What it does

`CrateInfo` describes one Cargo package found in a repository: its name as used in Rust paths (dashes become underscores), its name as written in `Cargo.toml`, its folder, its description, and whether it has a library and a binary. When the manifest puts the library's root file somewhere other than `src/lib.rs`, it records that path too. It also lists dependencies. `deps` holds only `[dependencies]`. `code_deps` holds every crate the package's code can name, which adds dev and build dependencies and the ones in `[target.*]` tables. The resolver, the scan, the test map and the overview use it to map a file to its crate and a path like `cl_core::model` to a crate.

## Source

- `crates/cl-parse/src/workspace.rs` — definition of `CrateInfo`

## How it works

`parse_manifest` in [[Workspace Module]] fills one `CrateInfo` from a `Cargo.toml`. It reads the three dependency tables (normal, dev, build), at the top level and in target tables, and turns each name into its path form.

`lib_path` is set from `[lib] path`, with forward slashes. It stays empty when the manifest names none, names `src/lib.rs`, or names a file outside the package. `lib_root` returns the library's root file from the repository root, `src/lib.rs` by default. `has_lib` is true when that file is in the file list. `has_bin` is true for `src/main.rs`, any file under `src/bin/`, or a `bin` key in the manifest.

`owning_crate` and `module_path` use `dir` to find which crate a file belongs to. An empty `dir` means the crate sits at the repository root. With a named library root, the modules of the library are the files beside that root file.

## Items

Declared as `pub struct CrateInfo`.

Members:

- `pub fn lib_root(&self) -> String` — the repo-relative path of the library's root file, `src/lib.rs` when the manifest names no other. The file may not exist.

## Used by

- [[Testmap Module]] — from `Env`, `Indexed`, `RepoView`, `command`
- [[Workspace Module]] — from `module_path`, `owning_crate`, `parse_manifest`
- [[Scan Module]] — from `read_crates`
- [[Query Module]] — from `Overview`
- [[Rustscan Module]] — from `lib_roots`
- [[Index]] — from `crates`
- [[Resolver]] — from `with_crates`
- [[RepoFacts]] — from `RepoFacts`

## Tested by

5 tests inline in `crates/cl-parse/src/workspace.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/contracts.rs`, `crates/cl-wiki/tests/coverage.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/gitintel.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (explanations.rs)]] — `crates/cl-wiki/tests/explanations/submit.rs`
- and 14 more

```sh
cargo test -p cl-parse --lib workspace::
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test contracts
cargo test -p cl-wiki --test coverage
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test explanations
cargo test -p cl-wiki --test gitintel
cargo test -p cl-wiki --test health
```

## What the tests protect

`CrateInfo` is plain data, so the tests hold the code that fills and reads it, in `crates/cl-parse/src/workspace.rs`:

- `parse_manifest` turns a `Cargo.toml` into a `CrateInfo`: dashes become underscores in `name`, `package` keeps the manifest form, `deps` holds only `[dependencies]`, and `code_deps` adds dev and target-table dependencies, sorted and without duplicates. A workspace-only manifest gives no crate.
- A library may name its own root file. `lib_root` then returns it, the modules beside it get their paths from it, and `src/lib.rs` becomes an ordinary module. The default path written out, or a path outside the package, sets no `lib_path`. A named root that does not exist makes no library.
- `module_path` maps a file to its Rust path for `lib.rs`, `mod.rs`, `main.rs` beside a library, `tests/`, `src/bin/` and `build.rs`, for a crate in a folder and for one at the repository root.

The `cl-wiki` tests scan small Rust repositories, so a crate with the wrong name, folder or dependencies shows up as a wrong note, link or command. The health tests lean on the struct most: a public function of a library must count as alive, while one of a binary crate is only a possible finding. That holds `has_lib` and `has_bin` in place by effect. The agent-docs tests read the description into the routing table. The submit, decisions, contracts, coverage, git, briefing and pipeline tests only run a scan first, and would notice a broken crate list mostly by accident.

Left unprotected: `has_bin` from a `src/bin/` folder alone. The serde defaults that let old saved data load without `code_deps` or `lib_path` have no test. No test checks that a caller picks `deps` or `code_deps` correctly.

## Gotchas

- `deps` and `code_deps` differ on purpose. Using `deps` for "who can this code call" misses test and build code. Use `code_deps` for that.
- `name` is the path form and `package` is the manifest form. Mixing them breaks lookups for crates with a dash, such as `cl-core` and `cl_core`.
- Do not assume the library root is `src/lib.rs`. Ask `lib_root`. The file it returns may not exist.
- `code_deps` and `lib_path` have serde defaults, so older saved data without them loads with an empty list and no path.

## See also

- [[_index]]
- [[Workspace Module]]
