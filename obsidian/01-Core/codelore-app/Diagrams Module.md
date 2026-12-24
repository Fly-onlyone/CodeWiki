---
tags: [core, codelore-app, module]
---

# Diagrams Module

> Drawn Mermaid diagrams, kept so that a note opens without waiting.

## What it does

A Mermaid diagram takes seconds to draw in a debug build, and the first one of a session also reads every installed font. The page view must not wait for that. This module is the store the view asks: it gives back a finished drawing, or says the drawing is pending and queues it once. The app then draws the queued diagrams away from the UI thread and stores the results. The store also keeps the pictures for the scales a page was drawn at, and hands back the ones nobody shows any more so the app can free their memory. It has no view types, so tests run without a window.

## Source

- `crates/codelore-app/src/diagrams.rs` — module `codelore_app::diagrams`

## How it works

`Diagrams` keeps these collections: finished drawings (`done`), requests not yet handed out (`queued`), jobs handed out but not yet stored (`running`), pictures let go but possibly still held (`dropped`), and a count of failed tries for each key.

1. The view calls `lookup(source, palette, scale)` while it lays out a page. A finished diagram returns `Ready`, with a picture or with `None` when the source cannot be drawn.
2. A missing one returns `Pending`. It is queued once; a second `lookup` while it is queued or running adds nothing. `Pending` carries the picture of the nearest other scale of the same diagram, if there is one, to show until the new one is there.
3. The app calls `take_queued`, which moves every queued key to `running` and returns them. It draws them off the UI thread through [[cl-mermaid]].
4. Each result goes back with `store`, or with `fail` when the picture would not decode. `fail` lets the key be asked again, and after three failures stores it as a diagram that cannot be drawn.
5. The next `lookup` finds it ready.

The key holds the palette and the scale as well as the source, so a dark and a light drawing, or a drawing at two zooms, are separate entries. `drop_other_scales` retires pictures of other scales, but keeps the old picture of a diagram on the page until the wanted scale is there.

Retired pictures wait in `dropped`. `take_released` returns only those that nothing else holds, which the app then frees from GPUI's picture cache. A picture the page or the viewer still shows stays on the list until they let it go. `let_go` adds a picture of the viewer, once.

## Items

- `pub type Key = (Palette, String, u32)` — A diagram is known by the palette it is drawn in, its Mermaid source and the scale it is drawn at (`scale_key`).
- `const SCALE_STEPS: f32` — steps per whole scale in a `Key`, so that the key can be hashed.
- `pub fn scale_key(scale: f32) -> u32` — the pixels per diagram unit a picture is drawn with, as the part of a `Key` that tells two scales apart.
- `pub fn key_scale(scale: u32) -> f32` — the scale a key's scale part stands for.
- `pub fn drawing_scale(zoom: f32, display: f32) -> f32` — pixels per diagram unit to draw a note's diagram with: the text around it is `zoom` times its design size and the display has `display` device pixels to each of GPUI's pixels, so the picture takes both. Its labels are then as large as the body text, and as sharp as the display allows.
- `const LIMIT: usize` — drawn diagrams kept before the store starts over. Notes hold one diagram each, so this covers every note a session is likely to visit.
- `pub struct Picture<I>` — A drawn diagram: its picture, the scale part of the key it was asked for with, and the pixels per unit the picture really has (the renderer shrinks a very large one).
- `pub enum Lookup<I>` — what the store knows about one diagram.
- `pub struct Diagrams<I>` — the store, over the type `I` of the decoded pictures it keeps.
- `const ATTEMPTS: u8` — drawing a diagram is tried this often when it fails in a way that may pass.

## Depends on

- [[Palette]] — uses `Palette`

## Used by

- [[codelore-app]] — from `AppView`, `DiagramViewer`, `assemble`, `draw_queued_diagrams`
- [[Diagram Draw Module]] — from `diagram_block`

## Tested by

12 tests inline in `crates/codelore-app/src/diagrams.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app diagrams::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The tests that check this module are unit tests inside `crates/codelore-app/src/diagrams.rs`. They use a plain number as a stand-in for a picture, so no real diagram is rendered.

They hold these promises:

- A missing diagram is queued exactly once, however often the view asks, before or after the job starts. Once stored, it is ready and queues nothing more.
- A diagram that could not be drawn is kept as a failure and is not queued again.
- A failed decode is asked for again a few times, then given up for good.
- Each palette and each scale has its own drawing, and the picture of another scale stands in until the new one is stored.
- A picture of another scale is let go only once the wanted scale is there, and a picture that the page or the viewer still holds is not released until it lets go. A picture let go twice is released once.
- When the store is full, a new request empties it, a page with more diagrams than the limit still settles within a few rounds, and the pictures the page uses are not released.
- The drawing scale follows the zoom and the display.

The file `crates/codelore-app/src/app/tests.rs` is listed as reaching this code, but it asserts nothing about this store.

Unprotected: the code in the app that calls `take_queued`, `store`, `fail` and `take_released`. A key taken but never stored or failed stays running and is never queued again, and no test shows that the app avoids this. Real drawing through [[cl-mermaid]] is not exercised.

## Gotchas

- A diagram that cannot be drawn is stored as `None`, so a broken diagram is not tried again on every frame.
- Every `take_queued` key must get a `store` or a `fail`. Otherwise the key stays in `running` and is never queued again.
- A failure that may pass, such as a picture that will not decode, is retried up to `ATTEMPTS` times and only then given up.
- The store holds at most `LIMIT` drawings. It empties completely, not one at a time, and only when a new diagram is asked for with the store full. A page whose diagrams are all drawn never triggers it.
- Pictures a store let go of may still be on screen. `take_released` holds back any picture that something else still holds, so an image is never freed under the page or the viewer.
- The module has no view types, so its tests need no window.

## See also

- [[_index]]
- [[codelore-app]]
