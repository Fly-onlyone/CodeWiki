---
tags: [core, codewiki-python]
---

# CodeWiki (codewiki-python)

> Weekly check: is a newer release out of what this repository follows?

## What it does

A weekly check script for the maintainers. It finds out whether a newer release exists of what the app is built on, so that a pinned crate like `gpui-kit`, which Dependabot ignores, is not forgotten. The workflow [[CI Workflow (upstream.yml)]] runs it every Monday with the crates `gpui-kit`, `gpui-mui` and `gpui-kinetic`.

It writes a table of what the repository has, the latest release and whether it is newer. It then keeps one open issue labelled `upstream` in step: opened or edited when something is newer, closed when everything is current.

## Source

- `.github/scripts/upstream_check.py` — package root

## How it works

`main` reads the arguments and calls `collect`. For each `--crate`, `collect` takes the highest version of that crate in `Cargo.lock` from `locked_versions`, which counts only crates.io packages, and asks crates.io for the newest stable one. `version_key` compares versions by their numbers, so 0.10.0 sorts after 0.9.1. With `--paired-gpui` it also compares the `gpui` that the newest `gpui-kit` pins with the locked one. It can also compare entries of `[package.metadata.upstream]` in `Cargo.toml` with npm; the workflow uses neither of those two options.

The table goes to the step summary, or to the screen when there is none. `sync_issue` then lists open issues with the label. If something is newer it writes the body to `upstream-issue.md` and edits the open issue, or creates the label and a new issue. If nothing is newer and an issue is open, it closes it with a comment. Setting `DRY_RUN=1` prints the issue text and calls no `gh`.

## Items

Defined at the package root:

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

- It needs `gh` signed in (a `GH_TOKEN`) unless `DRY_RUN=1` is set.
- A crate named with `--crate` that is not a crates.io package in `Cargo.lock` stops the script with an error. A path or git copy is not a release.
- It keeps one issue only: it looks at the first open issue with the label, so a second one made by hand is never touched.
- Pre-release versions are cut at the first `-` or `+`, and the newest *stable* crates.io version is used, so a release candidate never counts as newer.
- `PIN_OVERRIDE_<NAME>` (name in capitals, `-`, `/` and `@` as `_`) fakes the repository's version, to test the newer case.
- Nothing tests this script.
- Writes `upstream-issue.md` in the current folder.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
