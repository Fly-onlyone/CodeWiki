---
tags: [core, codewiki-app, module]
---

# Bundled Themes Module

> The themes that ship with the app: their files and the order the theme menu lists them in.

## What it does

Holds the themes that ship with the app: the JSON text of each theme file, and the list of theme names in the order the theme menu shows them. The theme registry ([[Themes Module]]) and the contrast standard ([[Standard Module]]) both need this data. The module stands apart from both, so neither has to import the other to get it.

## Source

- `crates/codewiki-app/src/bundled_themes.rs` — module `codewiki_app::bundled_themes`

## How it works

It has no functions, only constants. The theme files are put into the program at build time with `include_str!`, so the app needs no theme files beside it at run time. `CODEWIKI` is the text of the file for the CodeWiki family, which holds several themes. `BUNDLED` lists that file and the files for Dracula, Nord, Gruvbox and Rose Pine. `BUNDLED_NAMES` lists the 12 theme names for the menu: the dark ones first, then the four light ones.

`themes` reads `BUNDLED` and `BUNDLED_NAMES` to build the catalog when it starts. `standard` reads `CODEWIKI` and `BUNDLED_NAMES` to check contrast, and tests in other modules read `BUNDLED` too.

## Items

- `pub(crate) const BUNDLED_NAMES: [&str; 12]` — the bundled themes, in the order the theme menu lists them: the dark ones, then the light ones.
- `pub(crate) const CODEWIKI: &str` — the CodeWiki family. Kept apart from `BUNDLED` so tests can check it alone.
- `pub(crate) const BUNDLED: [&str; 5]` — internal constant; used by `init`.

## Used by

- [[Standard Module]] — from `REFERENCE`, `from_json`
- [[Themes Module]] — from `catalog`, `init`

## Gotchas

- `BUNDLED_NAMES` is a hand-kept list. Its length (12) is part of its type. Adding or renaming a theme in a file means changing the list too, and a test in `themes` checks that the bundled themes are the twelve on the menu.
- `CODEWIKI` is also the first item of `BUNDLED`. It is kept as its own constant only so that tests can look at the family alone.
- The theme paths are relative to the source file, so moving the module changes the `include_str!` paths.

## See also

- [[_index]]
- [[codewiki-app]]
