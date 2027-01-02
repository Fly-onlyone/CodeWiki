---
tags: [core, codelore-app, module]
---

# Sidebar Tree Module

> The sidebar's tree of notes: how the notes of a repository are grouped, and which of its folders are open.

## What it does

This module decides what the sidebar's note list looks like. It groups the notes of a repository into zones (the first folder of a vault path, such as `01-Core`) and folders below them, orders them, applies the sidebar filter, and keeps track of which folders are open.

A zone is drawn as a heading, notes directly in it as rows, and each deeper folder as one folder that opens and closes. A folder is known by the id `<zone>/<folder>`. The set of open folders can be remembered between runs, one file per repository, if the setting "Remember which folders are collapsed" is on (it is on unless turned off).

The filter's text field is hidden behind a search icon in the sidebar header. The module only needs the text; the app decides when the field shows.

## Source

- `crates/codelore-app/src/sidebar_tree.rs` — module `codelore_app::sidebar_tree`

## How it works

`place` splits a vault path into zone and folder. `layout` walks all notes, drops those the filter does not match, and builds zones, then folders, then rows in sorted order: by name, with map notes (titles starting with `_`) first in a folder. With a filter, a note stays if its label contains the text (`find::first`) or if a word of its folder starts with it (`find::word_start`). Rows matched by name come before rows brought in by their folder.

`drawn` lists rows in draw order, which is the order the keyboard moves in. `first_match` is the note Enter opens. `rows_left` gives the notes a filter leaves and the place of the note the keys had highlighted, so a sync under a filter does not leave Enter on a stale row.

`Tree` holds the set of open folders. Closed is the default. `toggle`, `collapse_all`, `expand_all` and `reveal` change it. `drawn_open` only reads it: with filter text every folder is drawn open, so clearing the filter gives back the set as it was.

`opens_folder` decides when the note on show opens its folder: only when the note changes. The app keeps the last shown path in `shown_note`.

In the app, `toggle_filter` shows the field and puts the focus in it, or calls `clear_filter`, which empties the text, hides the field and gives the focus back. `filter_notes` runs `rows_left` and lists the notes in the sidebar's suggestion list for the keys. On a repository switch the app calls `load`, clears `shown_note` and empties the filter.

`to_text` and `from_text` turn the set into one folder id per line and back. `load` and `store` use the prefs module under `sidebar_folders-` plus `saved_name`. Both do nothing when `remember` says off.

## Items

- `pub const BACKSTAGE: &str` — the zone of the folder behind the scenes, which has no heading.
- `pub struct Note<'a>` — A note as the sidebar lists it.
- `pub struct Content<'a>` — what a zone or a folder holds, in the order it is drawn: `before`, then `folders`, then `after`.
- `pub struct Zone<'a>` — the notes of one zone.
- `pub struct Folder<'a>` — one folder's row, and what it opens.
- `pub struct Row<'a>` — A note's row.
- `pub fn place(path: &str) -> (&str, &str)` — where the note at `path` is drawn: its zone, and its folder below the zone, empty when it lies directly in the zone.
- `pub fn vault_folder<'f>(folder: &'f Folder) -> Option<(&'f str, bool)>` — the folder of the vault the row `folder` stands for, and whether the row is behind the scenes. Of the folders it joins it is the innermost: the others may hold more than the row shows, which a filter or the other side of the scenes hides. `None` for the row that holds them all.
- `pub fn layout<'a>(notes: &'a [Note<'a>], filter: &str) -> Vec<Zone<'a>>` — `notes` grouped by zone and folder, each in the order the sidebar draws them: zones and folders by name, and in a folder the maps (whose titles start with `_`) first, then its folders, then the rest by title. With a `filter` (trimmed, not empty) only the notes it matches are left, ignoring case: those whose label holds it, and those whose path below the zone has a word that starts with it (`find::word_start`, as Home's search matches a folder). In a folder its map comes first, then the notes matched by name, then those its folder brought, all of them before its folders, and a zone or a folder with no note left is left out. The notes behind the scenes are in one folder at the end, in the zone `BACKSTAGE`, with their own folders in it.
- `pub fn drawn<'z, 'a>(zones: &'z [Zone<'a>]) -> Vec<&'z Row<'a>>` — the rows of `zones` in the order they are drawn with every folder open: the order the keys move through a filtered sidebar in.
- `pub fn folder_ids<'z>(zones: &'z [Zone]) -> Vec<&'z str>` — the ids of every folder of `zones`, those joined into one row each by itself.
- `pub fn first_match<'a>(zones: &[Zone<'a>]) -> Option<&'a str>` — the note Enter opens in a filtered sidebar: the first drawn whose name matched, else the first drawn.
- `rows_left` — the notes `filter` leaves, in the order the keys move through them, and the place among them of the note at `keyed`, which the keys had highlighted: `None` when it is no longer left. The notes change under a filter when a sync adds or removes some.
- `pub fn drawn_open(tree: &Tree, id: &str, filtering: bool) -> bool` — whether the sidebar draws the folder `id` open: every folder while the filter holds text, else those `tree` holds. It only reads the tree, so clearing the filter gives the folders back as they were.
- `pub fn opens_folder(last: Option<&str>, shown: &str) -> bool` — whether showing the note at `shown` opens its folder, when `last` was the note shown before: only when the note on show changes (a note opened, Back or Forward, another tab). The same note shown again (a reload, a sync) does not reopen a folder the user closed since.
- `pub struct Tree` — which folders of one repository's sidebar are open.
- `pub fn remember() -> bool` — whether the open folders are kept between runs: on until the user turns it off.
- `pub fn set_remember(on: bool)` — public function; called by `AppView::run_action_with`.
- `pub fn load(repo_id: &str) -> Tree` — the set saved for the repository `repo_id`, or an empty one: with the setting off, or nothing saved.
- `pub fn store(repo_id: &str, tree: &Tree)` — keep `tree` as the set of the repository `repo_id`, unless the setting is off.

And 11 more items.

## Depends on

- [[Find Module]] — uses `first`, `word_start`
- [[Names Module]] — uses `BACKSTAGE`, `overview_label`
- [[Prefs Module]] — uses `read`, `write`

## Used by

- [[codelore-app]] — from `AppView`, `collapse_folders`, `content_rows`, `expand_folders`
- [[Sidebar List Module]] — from `heading`, `height`, `shown`

## Tested by

22 tests inline in `crates/codelore-app/src/sidebar_tree.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app sidebar_tree::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The unit tests inside `crates/codelore-app/src/sidebar_tree.rs` work on lists of notes and on the open-folder set. They hold:

- Placing and order: a note is placed by its zone and the folder below it, notes in the zone itself have no folder, and the sidebar shows zones and folders by name with map notes first.
- The filter: a note stays when its name or a word of its folder starts with the text, or its name holds it. A matched folder says where it matched, rows matched by name come before rows brought in by their folder, and Enter opens the first note matched by name. Filtering never changes the set of open folders.
- The keys: after a sync the filtered rows follow the notes and keep the highlighted one, or report that it is gone.
- Open and closed: a folder starts closed and toggles, collapse all closes everything, expand all opens those listed, and only a change of the note on show opens a folder.
- Saving: the saved text reads back as the same set, lines that are no folder are ignored, remembering is on unless turned off, and each repository saves in a file of its own with a safe name. A very long id keeps its end, so two checkouts stay apart.

The app tests in `crates/codelore-app/src/app/tests.rs` check nothing about the sidebar tree.

Unprotected: the app side, that is, `toggle_filter`, `clear_filter`, the focus and the drawing, and the live reads and writes through `load` and `store`. No test shows that `store` writes nothing while the setting is off.

## Gotchas

- Filtering only changes what is drawn. It never changes the `Tree`, so the folders a filter shows open are not remembered.
- `saved_name` keeps only the last 100 characters of a long repository id, because the backend's ids end in a hash of the checkout's path. Cutting the start instead would make two similar checkouts share a file.
- With the setting off, nothing is read or written, but files already saved stay on disk.
- `from_text` keeps ids of folders that no longer exist. They are harmless, since nothing draws them.
- `collapse_all` also closes the folder of the note on show. It opens again only when the note on show changes.
- A reload or sync of the same note does not reopen its folder; only `opens_folder` returning true does.
- Notes at the vault root have the empty zone name and no folder, so they cannot be collapsed.
- A folder matches a filter only where a word of it starts; a note's own name may match inside a word.
- Hiding the filter field also clears it. If the focus was in the field, `clear_filter` moves it to the app first, or the keys would go to a field that is not drawn.
- The keys move through the notes the filter leaves in the sidebar's `Suggestions` list, which `filter_notes` refills as the text or the notes change.

## See also

- [[_index]]
- [[codelore-app]]
