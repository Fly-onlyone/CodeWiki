---
tags: [core, cw-wiki, module]
---

# Words Module

> The small words a note is written with: names in title case, counts with their noun, lists joined with "and".

## What it does

The planner, the renderer and the file-level map share them, so they stand apart from all three.

## Source

- `crates/cw-wiki/src/words.rs` — module `cw_wiki::words`

## How it works

1. `FileMap::home_summary` and `holds` in [[Filemap Module]], and 7 more, call `join_and`.
2. `FileMap::home_summary` and `FileMap::mixed_sentence` in [[Filemap Module]], and 10 more, call `count`.
3. `build` in [[Filemap Module]] and `module_title` in [[Plan Module]], and 1 more, call `title_case`.

## Items

- `pub(crate) fn title_case(snake: &str) -> String` — `hash` -> `Hash`, `note_lifecycle` -> `Note Lifecycle`.
- `pub(crate) fn join_and(items: &[String]) -> String` — `a`, `a and b`, `a, b, and c`.
- `pub(crate) fn count(n: usize, noun: &str) -> String` — `1 module`, `3 modules`.

## Used by

- [[Filemap Module]] — from `build`, `file_lines`, `folder_bullet`, `folder_summary`
- [[RenderCtx]] — from `composition`, `render_crate`, `render_crate_flow`, `render_home`
- [[Plan Module]] — from `module_title`, `plan`
- [[Tally]] — from `names_up_to`

## See also

- [[_index]]
- [[cw-wiki]]
