---
tags: [core, codewiki, module]
---

# Gen Commands Module

> Writes the step files of the CodeLore icon next to this script.

## What it does

This script describes the CodeLore icon as data. It writes two JSON files next to itself, each a list of drawing commands for PhotoCraft: a full art with an ocean-blue tile, a glow, a faint starfield, a gold constellation and a detailed open book, and a small art with the same tile and colours but only three big stars and a plainer book, so it still reads at 16 px. The icon build runs it first; nothing else imports it.

## Source

- `scripts/icon/gen_commands.py` — module `scripts::icon::gen_commands`

## How it works

Small helpers build single commands: `knot` makes a path point, `path_cmd` a path shape, `line_stroke` a stroke, `grad` a linear gradient, `tile` the rounded square, `star` a four-pointed star and `glow_cmd` a radial glow. `constellation` draws a line through the stars in a given order, with the first star bigger. `book_detail` stacks the cover, page edges, shaded pages, spine, text lines and the ribbon.

The module body then picks the colours and the five star positions. A random generator seeded with 7 scatters up to 26 faint stars, skipping any too far from the centre or too near a constellation star. `save` writes the full art and the small art as `candidate-a3i-ocean.json` and `candidate-a3g-small-ocean.json`.

## Items

- `def save(name, cmds)` — public function; called by `gen_commands`.
- `def knot(a, i=None, o=None)` — public function; called by `book_detail`, `constellation`, `gen_commands`.
- `def path_cmd(name, knots, closed=True, fill=None, stroke=None, extra=None)` — public function; called by `book_detail`, `constellation`, `gen_commands`.
- `def line_stroke(w, color, opacity=100)` — public function; called by `book_detail`, `constellation`, `gen_commands`.
- `def grad(c0, c1, angle=0)` — public function; called by `book_detail`.
- `def tile(c0, c1)` — public function; called by `gen_commands`.
- `def star(cx, cy, r, color, name)` — public function; called by `constellation`, `gen_commands`.
- `def glow_cmd(color, rect=(232, 110, 560, 560), alpha=1.0)` — public function; called by `gen_commands`.
- `def constellation(pts, order, line, star_c, r_main=60, r=50, width=20, opacity=90)` — public function; called by `gen_commands`.
- `def book_detail()` — an open book: cover, three stacked page edges on each side, curved shaded pages, spine, text lines and a ribbon.

## Tested by

No test reaches this code.

## Gotchas

- The code runs when the file is loaded; there is no `main` and no arguments.
- The starfield seed is fixed so every run draws the same sky. Changing the seed or the order of random calls changes the icon.
- The files are written into the script's own folder, not the output folder.
- The names of the two files are what `scripts/icon/build-all.ps1` expects as its defaults.

## See also

- [[_index]]
- [[CodeWiki (codewiki-python)]]
