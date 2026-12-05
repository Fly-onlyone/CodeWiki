---
tags: [core, gpui-mui, module]
---

# Icons Module (gpui-mui)

> The icons the components draw, and the asset source that serves them.

## What it does

This module holds the few Material icons the components draw (close, status icons, the select arrow, the three checkbox states) and serves them to GPUI. Each icon is an SVG file in the crate's `icons/` folder, built from the path data of `@mui/icons-material` and embedded in the binary. A host draws its own icons as `Glyph`s too, named with `Glyph::new`.

## Source

- `crates/gpui-mui/src/icons.rs` — module `gpui_mui::icons`

## How it works

The `icons!` macro declares each icon as a `Glyph` constant under the path `gpui-mui/icons/<name>.svg`, and builds a table `EMBEDDED` of each glyph with its bytes from `include_bytes!`. `Assets` is an asset source. `load` looks the path up in the table and, if it is not there, hands it to gpui-kit's own `Assets`, whose icons the kit's components need. `list` returns this crate's paths under the asked folder plus the kit's, without duplicates. A host that has icons of its own serves them first and passes every other path to `Assets`.

## Items

- [[Glyph]] — an icon: the path its SVG is served under.
- `const FOLDER_PATH: &str` — where this crate's icons are served.
- `icons` — declare the crate's icons: embed each file, and name it as a constant.
- `pub struct Assets` — the crate's asset source: its own icons, then gpui-kit's defaults, which the kit's components need. A host with icons of its own serves them first and hands every other path to this one.

## Used by

- [[Icons Module]] — from `list`, `load`
- [[Motion Scale Module]] — from `get`

## Gotchas

- The host must register `Assets` (or wrap it) as its asset source, or the icons do not draw.
- A path the table and the kit both lack is an error, not an empty result.
- Each SVG must start with `<svg`, use a 24 by 24 view box and hold a path; a test checks it.

## See also

- [[_index]]
- [[gpui-mui]]
