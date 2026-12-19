---
tags: [core, legacy-names, module]
---

# Codewiki Module

> `codewiki`, CodeWiki's command line under its old name: runs `codelore` beside it.

## What it does

This is the `codewiki` command line under its old name. Scripts, `PATH` entries and plugins installed before the rename to CodeLore still call `codewiki`. The shim hands every call to `codelore`, which sits beside it. One call it answers itself: `codewiki --version`, which CodeWiki 0.10's updater runs before CodeLore's own programs are in place. See [[legacy-names]].

## Source

- `crates/legacy-names/src/bin/codewiki.rs` — module `legacy_names::bin::codewiki`

## How it works

`main` reads the arguments with `legacy_names::args`. If they are exactly one `--version` or `-V`, `asks_version` is true and `main` prints `version_line` (the name `codewiki` and the workspace version) and returns without starting anything. Otherwise it calls `forward` with the target `codelore` and exits with the status of that program. The child gets the same arguments, working folder and environment, plus `CODELORE_LEGACY`.

## Items

- `fn main()` — private function.

## Depends on

- [[legacy-names]] — uses `args`, `asks_version`, `forward`, `version_line`

## Tested by

No test reaches this code.

## Gotchas

- The version line keeps the old name `codewiki` on purpose: the 0.10 updater takes its second word as the version and compares it with the release tag.
- Only a lone version flag is answered here. `codewiki serve --version` or `--version x` goes on to `codelore`.
- If `codelore` is not beside the shim, one line goes to stderr and the status is 1.

## See also

- [[_index]]
- [[legacy-names]]
