---
tags: [core, codelore-app, module]
---

# Names Module

> What the app calls the parts of a wiki.

## What it does

The vault's folders and the words of its maps are those of whoever builds a wiki (`01-Core`, `Patterns`); on screen they are plain words, the same ones in the sidebar, the tabs, the palette, the search and the notes. The files keep theirs: links from outside, Obsidian and the coding agents go by them.

## Source

- `crates/codelore-app/src/names.rs` — module `codelore_app::names`

## How it works

1. `AppView::palette_matches` in [[codelore-app]] and `page_title` in [[Tabs Module]], and 1 more, call `note_name`. `note_name` calls `overview_label`.
2. `AppView::sidebar_list` in [[codelore-app]] calls `zone_label`.
3. `Node::folder` in [[Sidebar Tree Module]] calls `overview_label`. `overview_label` calls `zone_label`.
4. `link_line` in [[Markdown Module]] calls `link_alias`. `link_alias` calls `overview_label`.
5. `prepare_note_with` in [[Markdown Module]] calls `map_heading`.

## Items

- `const ZONES: [(&str, &str, &str); 5]` — A zone's folder, the name its maps give it, and the name on screen.
- `const MAP_HEADINGS: [(&str, &str); 6]` — the headings of the wiki map over each zone, and the headings on screen.
- `const OVERVIEW_TITLE: &str` — how the title of a folder's overview ends in the file. On screen it is the name alone, as in the sidebar.
- `pub const BACKSTAGE: &str` — the list of code that is no part of the product.
- `pub fn zone_label(zone: &str) -> String` — what the zone in the folder `zone` is called. A zone of the owner's has the name its folder gives it: `06-Runbooks` is Runbooks.
- `pub fn overview_label(folder: &str) -> String` — what the overview of the folder `folder` is called where the folder is not shown around it.
- `pub fn note_name(path: &str) -> String` — what the note at the vault path `path`, with or without `.md`, is called where nothing around it says which folder it is in: a tab, the palette, a search hit.
- `pub fn link_alias<'a>(target: &str, alias: &'a str) -> std::borrow::Cow<'a, str>` — what a link to `target` that a note shows as `alias` is shown as: a link of CodeLore's to a zone's overview (`[[01-Core/_index|Core]]`, `All patterns`) has the name the app gives it. Any other alias stays.
- `pub fn map_heading(line: &str) -> Option<String>` — the heading `line` of a map CodeLore writes, in the app's words; `None` for a line that holds none of the vault's.

## Depends on

- [[codelore-app]] — uses `WIKI_MAP`

## Used by

- [[codelore-app]] — from `palette_matches`, `sidebar_list`
- [[Markdown Module]] — from `link_line`, `prepare_note_with`
- [[Sidebar Tree Module]] — from `folder`, `layout`
- [[Tabs Module]] — from `page_title`
- [[Live Module]] — from `hit_target`

## Tested by

4 tests inline in `crates/codelore-app/src/names.rs`.

- `crates/codelore-app/src/app/tests.rs`
- `crates/codelore-app/src/live/tests/mod.rs`

```sh
cargo test -p codelore-app names::
cargo test -p codelore-app app::tests::
cargo test -p codelore-app live::tests::
```

## See also

- [[_index]]
- [[codelore-app]]
