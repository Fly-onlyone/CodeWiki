---
tags: [core, codelore-app, module]
---

# Editing Module

> This part of the app's main view handles the body of a note: reading it, editing it, and moving around in it.

## What it does

This part of the app's main view handles the body of a note: reading it, editing it, and moving around in it. It opens the Markdown editor with a live preview beside it, saves or discards the edit, keeps the reader's place when the text changes, and glides to a heading chosen in the outline.

## Source

- `crates/codelore-app/src/app/editing.rs` — module `codelore_app::app::editing`

## How it works

`start_edit` opens the editor, but only on a note shown in full, not in the agent view, since saving that view would lose text. It builds an editor state and a preview. Any change marks the edit dirty. `edit_view` draws the editor and the preview side by side. It also offers note names to complete a `[[` link, and replaces what was typed with the exact name. The find card floats over the preview.

`save_edit` does nothing unless the edit is dirty. It restores the file's line endings, sends the text to the backend, and then reloads the note. The backend treats it as edited by a person, so later syncs propose changes instead of overwriting it. `discard_edit` drops the editor and gives the focus back to the app.

`sync_reader` gives each page its own text view and, for the same page, only replaces the text, so the scroll place stays.

`jump_to_heading` records a jump, and `step_outline` moves the body a frame at a time. With reduced motion it jumps at once. It stops when the user scrolls. `outline_entries` lights the heading the jump goes to, else the section being read.

`edit_is_due` decides when an editor asked for by a start argument may open: on a note, and on a page other than the one that was open before. `layer_open` says whether the palette, the diagram viewer or a menu keeps the keys.

## Items

- `pub(crate) fn edit_is_due(asked: Option<usize>, serial: usize, on_note: bool) -> bool` — whether the editor a start argument `asked` for (at that page's serial) opens on the page of `serial`: on a note, and not on the one that was open before. An editor opened there was closed again by the note that arrived.

## Used by

- [[codelore-app]] — from `start_frame`

## Tested by

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app app::tests::
```

## What the tests protect

The tests check `edit_is_due` alone: an editor asked for at start waits for the requested note, does not open on the note shown before, on a page that is no note, or when none was asked for.

Nothing tests the editor itself, saving, line endings, link completion, discarding, the reading view, or the glide to a heading.

## Gotchas

- The editor does not open in the agent view.
- Saving is ignored when nothing changed.
- An editor opened too early would be closed again by the note that arrives, which is why `edit_is_due` compares page serials.
- While a note is edited, the outline follows the preview, not the saved note.

## See also

- [[_index]]
- [[codelore-app]]
