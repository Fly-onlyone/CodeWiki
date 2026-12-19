---
tags: [core, codewiki, module]
---

# Upstream Check Module

> Weekly check: is a newer release out of what this repository follows?

## What it does

A weekly job runs this script to learn whether something the repository follows has a newer release. It checks three things: Rust crates named with `--crate` (against crates.io), the MUI and Motion releases the interface was ported from (against the `latest` tag on npm), and, with `--paired-gpui`, that `gpui` matches the version the newest `gpui-kit` pins.

It prints a table and then keeps one GitHub issue, labelled `upstream`, in step with the result. Something newer opens or updates the issue; nothing newer closes it, so a maintainer sees one list of what to upgrade.

## Source

- `.github/scripts/upstream_check.py` — module `_github::scripts::upstream_check`

## How it works

`main` reads the arguments and calls `collect`. `collect` makes a row of name, our version, latest version and a newer flag:

- Crates: `locked_versions` reads `Cargo.lock` and keeps only crates.io packages, taking the highest version when several are locked. `crates_io_latest` asks crates.io for the newest stable release.
- gpui: `gpui_pinned_by` reads the dependencies of the newest `gpui-kit` and takes its normal `gpui` requirement. The row is flagged when it differs from our `gpui`.
- MUI and Motion: the versions in `[package.metadata.upstream]` of `Cargo.toml` are compared with `npm_latest`.

`version_key` turns a version into a tuple of numbers, so 0.10.0 sorts after 0.9.1. `override` lets `PIN_OVERRIDE_<NAME>` replace our version, so the check can be tried without changing a file.

The table goes to `$GITHUB_STEP_SUMMARY` when set, and to standard output. `sync_issue` then uses the `gh` command to edit, create (with the label) or close the issue. With `DRY_RUN=1` it only prints what it would do.

## Items

- `def get_json(url)` — public function; called by `crates_io_latest`, `gpui_pinned_by`, `npm_latest`.
- `def version_key(version)` — the numeric release part, so 0.10.0 sorts after 0.9.1.
- `def override(name, version)` — public function; called by `collect`.
- `def locked_versions(lock_path)` — public function; called by `collect`.
- `def crates_io_latest(name)` — public function; called by `collect`.
- `def gpui_pinned_by(kit_version)` — public function; called by `collect`.
- `def npm_latest(package)` — public function; called by `collect`.
- `def collect(args)` — public function; called by `main`.
- `def table(rows)` — public function; called by `main`.
- `def gh(*args)` — public function; called by `sync_issue`.
- `def sync_issue(newer, body)` — public function; called by `main`.
- `def main()` — public function; called by `upstream_check`.

## Tested by

No test reaches this code.

## Gotchas

- It must run from the repository root: it opens `Cargo.lock` and `Cargo.toml` by relative path.
- It stops with an error when a named crate is not in `Cargo.lock` (unless an override is set), or when `[package.metadata.upstream]` holds a key other than `mui` and `motion`.
- The gpui row compares for any difference, not for newer: the two versions must be equal.
- Pre-release suffixes are ignored when comparing, so a stable release and its release candidate look equal.
- The issue body is written to `upstream-issue.md` in the current folder.
- Network or `gh` failures raise an exception and fail the job; there is no retry.

## See also

- [[_index]]
- [[CodeWiki (codewiki-python)]]
