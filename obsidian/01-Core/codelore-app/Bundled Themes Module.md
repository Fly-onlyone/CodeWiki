---
tags: [core, codelore-app, module]
---

# Bundled Themes Module

> The themes that ship with the app: their files and the order the theme menu lists them in.

## What it does

Holds the themes that ship with the app: the JSON text of each theme file, and the list of theme names in the order the theme menu shows them. The theme registry ([[Themes Module]]) and the contrast standard ([[Standard Module]]) both need this data. The module stands apart from both, so neither has to import the other to get it.

## Source

- `crates/codelore-app/src/bundled_themes.rs` — module `codelore_app::bundled_themes`

## How it works

It has no functions, only constants. The theme files are put into the program at build time with `include_str!`, so the app needs no theme files beside it at run time. `REFERENCE` holds the text of four family files: GitHub, Everforest, Solarized and Ayu. Each family file holds two themes, one dark and one light. `BUNDLED` lists those four files, then the files for Dracula, Nord, Gruvbox and Rose Pine, eight files in all. `BUNDLED_NAMES` lists the 12 theme names for the menu: the eight dark ones first, then the four light ones.

`themes` reads `BUNDLED` and `BUNDLED_NAMES` to build the catalog when it starts. `standard` reads `REFERENCE` to learn the bundled levels, and tests in other modules read `BUNDLED` too.

## Items

- `pub(crate) const BUNDLED_NAMES: [&str; 12]` — the bundled themes, in the order the theme menu lists them: the dark ones, then the light ones.
- `pub(crate) const REFERENCE: [&str; 4]` — the reference families: the four that come dark and light. `standard` reads the levels of a user's theme from them. Kept apart from `BUNDLED` so tests can check them alone.
- `pub(crate) const BUNDLED: [&str; 8]` — internal constant; used by `init`.

## Used by

- [[Standard Module]] — from `REFERENCE`, `from_json`
- [[Themes Module]] — from `catalog`, `init`

## Tested by

- `crates/codelore-app/src/app/tests.rs`
- `crates/codelore-app/src/doc_view/tests.rs`

```sh
cargo test -p codelore-app app::tests::
cargo test -p codelore-app doc_view::tests::
```

## What the tests protect

The test files of the app's view and of the page builder, which are listed for this module, check nothing about these constants. Tests inside other modules read them. Those of the theme registry ([[Themes Module]]) check that the bundled themes are the twelve on the menu, that no two of one mode share a main color, and that they use only known color keys. Tests of [[Standard Module]] check that the bundled themes are left as they are.

No test checks the order of the menu names as such, so a theme listed in the wrong dark or light half would only show where a test relies on that split.

## Gotchas

- `BUNDLED_NAMES` is a hand-kept list. Its length (12) is part of its type. Adding or renaming a theme in a file means changing the list too, and a test in `themes` checks that the bundled themes are the twelve on the menu.
- `BUNDLED` reuses the four `REFERENCE` entries as its first four items. `REFERENCE` is its own constant so that tests and `standard` can look at the dark-and-light families alone, without Dracula, Nord, Gruvbox and Rose Pine, which are dark only.
- The theme paths are relative to the source file, so moving the module changes the `include_str!` paths.

## See also

- [[_index]]
- [[codelore-app]]
