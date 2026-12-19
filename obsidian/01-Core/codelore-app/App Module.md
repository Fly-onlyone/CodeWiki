---
tags: [core, codelore-app, module]
---

# App Module

> The app's view, `AppView`, by part: each file holds one group of its methods.

## What it does

The app's main view, `AppView`, is large. This module is its table of contents: it holds no logic of its own and only splits the view's methods over files, one file for each group: the toolbar, the tabs, the find card, the menus, the page, the graph, diagram drawing and so on. A developer looking for where a window feature lives starts here and opens the file with the matching name.

## Source

- `crates/codelore-app/src/app/mod.rs` — module `codelore_app::app`

## How it works

The file declares every part as a private submodule: `commands`, `connect`, `details`, `diagram_draw`, `diagram_viewer`, `editing`, `find_card`, `graph_view`, `init`, `menus`, `navigate`, `notify`, `page`, `render`, `repos`, `search`, `sidebar`, `tabs`, `toolbar`, `tray_status` and `updates`. Each part is an `impl AppView` block, so Rust joins them into one type. Five parts are re-exported to the rest of the crate with `pub(crate) use`: `diagram_draw`, `menus`, `render`, `repos` and `tabs`. The other parts keep their free functions private or reach callers through `AppView` methods.

Two more re-exports exist only for tests: `current_find_wash` and `other_find_wash` from `find_card`, behind `#[cfg(test)]`, so a test elsewhere in the crate can read the wash colours of the current find mark and of the other marks.

The tests sit in `crates/codelore-app/src/app/tests.rs`, under `#[cfg(test)]`. They check pure helpers that live in the parts, such as the find card layout, the toolbar fitting, the repository list and the window title.

## Items

Submodules: [[Diagram Draw Module]], [[Find Card Module]], [[Graph View Module]], [[Init Module]], [[Menus Module]], [[Page Module]], [[Render Module (app)]], [[Repos Module (app)]], [[Search Module (app)]], [[Tabs Module]], [[Toolbar Module]].

## Depends on

- [[Find Card Module]] — uses `FIND_FIELD_LEAST`, `FIND_FIELD_MIN_WIDTH`, `FIND_ICON_BUTTON`, `FindCard`
- [[codelore-app]] — uses `Repo`, `SEARCH_HINT`, `SEARCH_HINT_SHORT`, `first_bounds`
- [[Repos Module (app)]] — uses `names_no_view`, `parse_repos`, `startup_command`
- [[Toolbar Module]] — uses `search_hint`, `toolbar_fit`
- [[cw-core]] — uses `APP_NAME`
- [[Menus Module]] — uses `recent_menu_entries`
- [[Render Module (app)]] — uses `window_title`
- [[Tray Module]] — uses `RECENT_ROWS`

## Tested by

14 tests inline in `crates/codelore-app/src/app/mod.rs`.

```sh
cargo test -p codelore-app app::tests::
```

## What the tests protect

The tests check the window's measures that do not need a screen: the layout rules hold at every zoom, the find card gives up its parts in a fixed order to stay inside its page, and the toolbar drops labels before it runs past its edge. They also hold the search hint short enough never to be cut, the zoom key parsing, the first window staying inside the free part of the screen, how the repository list splits present from missing, and how a linked worktree is recognised.

Other cases check that a start argument ending in a colon names a view, and that a mistyped view is not tried as a note while a drive letter, a note name or a path still is. Closing stops only a local backend and not during an update; a backend named by `CODELORE_URL` is left alone. The title names the repository except on Home. The Open Recent list is newest first, leaves out the open project and has as many rows as the tray.

Nothing here draws a window or runs a GPUI event loop. The methods of `AppView` that touch focus, menus, tabs or the page are not covered by these tests; the guest test script covers them.

## Gotchas

- The list of submodules is the only place that decides what the rest of the crate can see. A new part that other files need must be added to the `pub(crate) use` lines.
- A method may sit in a part that does not match its name. Search for the method name, not the file name.
- A `#[cfg(test)]` re-export does not exist in a release build. Do not use `current_find_wash` or `other_find_wash` outside tests.

## See also

- [[_index]]
- [[codelore-app]]
