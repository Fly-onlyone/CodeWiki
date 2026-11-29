---
tags: [core, cw-wiki, module]
---

# Words Module

> The small words a note is written with: names in title case, counts with their noun, lists joined with "and".

## What it does

Three small text helpers that the generated notes use to write sentences: a name in title case, a number with its noun, and a list joined with "and". The planner, the renderer and the file-level map all need them, so they live in a module of their own and none of those has to import another for a one-line helper.

## Source

- `crates/cw-wiki/src/words.rs` — module `cw_wiki::words`

## How it works

`title_case` splits a name at `_` and `-`, drops empty pieces, raises the first letter of each piece and joins the pieces with spaces. `note_lifecycle` gives `Note Lifecycle`. `count` writes `1 module` for 1 and the noun with an `s` added for any other number, zero included. `join_and` writes nothing for an empty list, the one item alone, `a and b` for two, and `a, b, and c` for three or more, with a comma before the last `and`.

## Items

- `pub(crate) fn title_case(snake: &str) -> String` — `hash` -> `Hash`, `note_lifecycle` -> `Note Lifecycle`.
- `pub(crate) fn join_and(items: &[String]) -> String` — `a`, `a and b`, `a, b, and c`.
- `pub(crate) fn count(n: usize, noun: &str) -> String` — `1 module`, `3 modules`.

## Used by

- [[Filemap Module]] — from `build`, `file_lines`, `folder_bullet`, `folder_summary`
- [[RenderCtx]] — from `composition`, `render_crate`, `render_crate_flow`, `render_home`
- [[Plan Module]] — from `module_title`, `plan`
- [[Tally]] — from `names_up_to`

## Gotchas

- `count` only adds `s`. It cannot make an irregular plural, so a noun must be one that takes a plain `s` (`other language` gives `other languages`).
- `title_case` keeps the rest of each word as written and treats `-` like `_`, so `cw-core` gives `Cw Core`.
- All three functions are `pub(crate)`. Code outside the crate cannot call them.

## See also

- [[_index]]
- [[cw-wiki]]
