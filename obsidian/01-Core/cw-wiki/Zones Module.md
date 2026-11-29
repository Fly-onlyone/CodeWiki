---
tags: [core, cw-wiki, module]
---

# Zones Module

> The folders of the vault, one for each kind of note, and the rule that limits how many notes of a kind the planner keeps.

## What it does

The planner, the renderer and the file-level map share them.

## Source

- `crates/cw-wiki/src/zones.rs` — module `cw_wiki::zones`

## How it works

1. `build` in [[Filemap Module]] and `plan` in [[Plan Module]] call `cut`.

## Items

- `pub const ZONE_ARCHITECTURE: &str` — public constant; used by `RenderCtx::render_home`, `RenderCtx::summary`, `plan`.
- `pub const ZONE_CORE: &str` — public constant; used by `RenderCtx::render_home`, `RenderCtx::summary`, `build`, `module_dir` and 1 more.
- `pub const ZONE_INTEGRATIONS: &str` — public constant; used by `RenderCtx::render_home`, `RenderCtx::summary`, `plan`.
- `pub const ZONE_PATTERNS: &str` — public constant; used by `RenderCtx::render_home`, `RenderCtx::summary`, `plan`.
- `pub const ZONE_OPERATIONS: &str` — public constant; used by `RenderCtx::render_home`, `RenderCtx::summary`, `plan`.
- `pub(crate) fn cut<T>(ranked: &mut Vec<T>, limit: usize, pinned: impl Fn(&T) -> bool)` — keep the first `limit` of `ranked`, and behind them every one that is pinned: a limit drops the least important notes, never an explained one.

## Used by

- [[Plan Module]] — from `module_dir`, `plan`
- [[RenderCtx]] — from `render_home`, `summary`
- [[Filemap Module]] — from `build`

## See also

- [[_index]]
- [[cw-wiki]]
