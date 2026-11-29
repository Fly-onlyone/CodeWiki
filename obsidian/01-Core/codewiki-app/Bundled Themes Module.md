---
tags: [core, codewiki-app, module]
---

# Bundled Themes Module

> The themes that ship with the app: their files and the order the theme menu lists them in.

## What it does

Both the theme registry (`themes`) and the contrast standard (`standard`) read them, so they stand apart from both.

## Source

- `crates/codewiki-app/src/bundled_themes.rs` — module `codewiki_app::bundled_themes`

## Items

- `pub(crate) const BUNDLED_NAMES: [&str; 12]` — the bundled themes, in the order the theme menu lists them: the dark ones, then the light ones.
- `pub(crate) const CODEWIKI: &str` — the CodeWiki family. Kept apart from `BUNDLED` so tests can check it alone.
- `pub(crate) const BUNDLED: [&str; 5]` — internal constant; used by `init`.

## Used by

- [[Standard Module]] — from `REFERENCE`, `from_json`
- [[Themes Module]] — from `catalog`, `init`

## See also

- [[_index]]
- [[codewiki-app]]
