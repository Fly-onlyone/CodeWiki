---
tags: [core, codelore-app]
---

# codelore-app

> CodeLore desktop app for Windows.

## What it does

`codelore-app` is the Windows desktop app. It shows the wiki of a repository: notes, graphs, reports, settings and the review of proposals. It draws with GPUI, through GPUI Kit, and the `gpui-mui` controls. The app links none of the engine crates. Every fact comes from the CodeLore backend over HTTP, and the app starts that backend when it needs one. The one thing it does alone is update its own installation, through `cl-update`.

It stays in the tray when its window closes, and it can start with Windows. An installation that was updated from CodeWiki, as CodeLore was called, has its Windows entries moved to the new name when the app starts (the start at sign-in, the Start Menu shortcut, the notification identity and the Settings > Apps entry).

## Source

- `crates/codelore-app/Cargo.toml` — package manifest
- `crates/codelore-app/src/main.rs` — crate root

## How it works

`main` runs the start in a fixed order. It renames old CodeWiki data folders, sets the motion speed, starts logging and error reports, and takes the single-instance slot. A second launch hands its request to the first and ends. It also catches Ctrl+C from a console, so that such a stop quits like the tray's Quit. Then GPUI runs, `init_app` sets up the shared parts (the `mui` host, motion, backdrop, tab settings, fonts, themes, zoom, key bindings), and `open_main_window` opens the window. Started with `--tray`, as Windows starts it at sign-in, the window is made but not shown.

`AppView` is the one view of the window. A shell draws it, with the backdrop, title bar and generated page. Pages are values of the `Page` enum: a note, a generated page, Home, Settings and the like. Each tab holds a page and its history. Events from outside GPUI, such as a second launch or a tray click, arrive as `Event` values through a channel, and one task carries them out, so none runs while GPUI is drawing a frame.

The app asks the backend for its status every few seconds, for the tray and the waiting notes. The same loop feeds the connection supervisor, which decides when to try a lost backend again, and shows a banner while the backend is lost or busy.

Closing the window only hides it while a tray icon exists. Without one, closing ends the app, unless unsaved edits keep it open. Quitting asks the backend to stop within a short budget, unless it is remote or an update is installing. Small modules own one concern each: `zoom` scales design units, `glass` fits the see-through surfaces to the theme's contrast, `efficiency` puts the idle process in efficiency mode, and `motion` holds animations still.

## Items

Modules:

- [[App Module]] — the app's view, `AppView`, by part: each file holds one group of its methods.
- [[Autostart Module]] — starting the app when the user signs in to Windows.
- [[Backdrop Module]] — the drifting backdrop: soft color under the glass.
- [[Build Module]] — embeds the icon and the version information in the Windows program.
- [[Bundled Themes Module]] — the themes that ship with the app: their files and the order the theme menu lists them in.
- [[Connection Module]] — when the app tries to reach its backend again, and how.
- [[Constellation Module]] — the constellation behind the glass: a made-up graph of notes and the links between them, which the backdrop (`backdrop.rs`) draws over its soft color.
- [[Diagram View Module]] — where an enlarged diagram sits in the diagram viewer.
- [[Diagrams Module]] — drawn Mermaid diagrams, kept so that a note opens without waiting.
- [[Doc Module]] — what a generated page says, apart from how it is drawn.
- [[Doc View Module]] — draws a `Doc` with the `mui` components.
- [[Editor Module]] — text logic for the note editor: wikilink completion and line endings.
- [[Efficiency Module]] — Windows' efficiency mode for the app's own process while nobody uses it.
- [[Entrances Module]] — how the app's pages and their parts come in: the rise of a page, the staggered cascade of its cards and the slide of the rows of a list.
- [[Find Module]] — finding text: where a query occurs in a string, ignoring case.
- [[Fonts Module]] — fonts bundled in the binary.
- [[Glass Module]] — glass: how see-through each surface is.
- [[Graph Module (codelore-app)]] — geometry of the dependency graph view.
- [[Icons Module]] — icons, and the asset source that serves them.
- [[Identity Module]] — the name and the icon Windows shows above the app's notifications.
- [[Illustration Module]] — native renderer for the pictures of a note.
- [[Instance Module]] — one running app for each installed program.
- [[Legacy Entries Module]] — the Windows entries a CodeWiki installation left under its old name.
- [[Live Module]] — the live pages: one symbol, one file, search results, hotspots, the theme picker, a proposal, the result of a sync, the notes that wait for a coding agent, and Home, the page the app starts on.
- [[Long List Module]] — the rows of a long list that are drawn: those in view and a little around them.
- [[Markdown Module]] — text preparation for the note viewer.
- [[Motion Module]] — motion: whether things move at all.
- [[Names Module]] — what the app calls the parts of a wiki.
- [[Notifier Module]] — Windows notifications the app sends itself, from a thread of its own.
- [[Outline Module]] — the outline in the details pane: the `##` headings of the note as its body draws them, which of their sections is being read, and the glide of the body to a heading the user clicks.
- [[Pages Module]] — the report pages: decisions, dead code, health, drift and the rest.
- [[Palette Module]] — the command palette's entries and matching.
- [[Panes Module]] — the two side panes: whether each is shown.
- [[Prefs Module]] — small per-user settings, one value per file under `%APPDATA%\CodeLore` (`CodeLore-Dev` for a development build, `cl_core::paths::APP_FOLDER`).
- [[Reading Module]] — typography of the reading pane.
- [[Ready Module]] — the lines the app writes to its log when a page has been drawn with its data.
- [[Review Module]] — the review queue as the app keeps it: the pending proposals, which of them are selected, which opens after a decision, and what the user is told.
- [[Review View Module]] — the review page as the app's view draws and runs it.
- [[Settings Module]] — what the Settings page is made of, apart from how it is drawn: its categories, the fields a user types into, and the news shown beside one.
- [[Settings Layout Module]] — the measures of the Settings page that are a matter of taste.
- [[Settings Pages Module]] — the pages of the Settings: one for each `Category`, built from what the app knows and from what the backend says about its own settings (`GET /v1/settings`).
- [[Settings View Module]] — the Settings page as the app's view draws and runs it.
- [[Sidebar Tree Module]] — the sidebar's tree of notes: how the notes of a repository are grouped, and which of its folders are open.
- [[Standard Module]] — standard levels for a theme the app did not ship.
- [[Startup Module]] — which repository the app opens when it starts.
- [[Status Module]] — what the app says about itself in the tray: what the backend is doing and whether an agent is using it.
- [[Suggest Module]] — what the search field suggests while it is typed in: the hits of its text, looked up at each pause in typing, in a list under the field.
- [[Tab Ops Module]] — which tabs stay when some are closed: the logic of the tab menu, kept apart from the view so that it can be tested.
- [[Tab Prefs Module]] — the two tab settings: whether the app has tabs at all, and whether a note the user opens goes to a tab of its own.
- [[Themes Module]] — bundled color themes and theme switching.
- [[Toasts Module]] — short messages for the user: what to show and where it goes.
- [[Tray Module]] — the app's icon in the notification area, with its tooltip and its menu.
- [[Update Module]] — updating the app: when to look for a new release, and what the settings page says about it.
- [[Win32 Module]] — the Win32 calls GPUI has no way to make.
- [[Zoom Module]] — zoom: the whole app larger or smaller, as a browser zooms a page.

Defined at the crate root:

- `fn shortcuts<E: InteractiveElement>(el: E, view: WeakEntity<AppView>) -> E` — gives `el` the handlers of the app's shortcuts, which run on the app's view. The app's own root has them, and so does the generated page, which the shell draws beside the app: an input or a button focused there is not under the root, and without them every shortcut stayed dead until a click elsewhere moved the focus.
- `const SYNCING: &str` — the busy line while this app syncs a wiki.
- `const MIN_WINDOW: (f32, f32)` — the smallest window: the sidebar, the details pane, and a reading pane about as wide as the two together.
- `const SCREEN_MARGIN: f32` — kept free around the first window on a screen it would otherwise fill. A window as large as the free area has its unseen frame, and with it a few pixels of the title bar, outside the screen.
- `const WIKI_MAP: &str` — the vault's map note, which the app calls "Wiki map".
- `pub(crate) fn note_label(stem: &str) -> &str` — the name the app shows for the note whose file name, without ".md", is `stem`: the wiki map and a folder's overview have file names a reader should not see.
- `enum Landing` — where the app goes once a repository's notes have loaded.
- `enum Event` — what reaches the app from outside GPUI: from another thread, or from code that runs with no way to the app's state. Each is sent through a channel and carried out by one task of the app's view (`AppView::listen`), so that none of it ever runs while GPUI is in the middle of something.
- `struct Tab` — A tab that is not on screen. The active tab's page and history live in the view itself; its slot is refreshed when the user leaves it.
- `enum MenuTarget` — what a right-click opened a menu on.
- `struct ContextMenu` — A menu that a right-click opened where the pointer was.
- `struct Reader` — the note's text view, kept by the app so that the outline can read its headings and scroll it.
- `enum Page` — what the centre pane shows.
- `const SIDEBAR_WIDTH: f32` — width of the sidebar and of the details pane, in pixels.
- `fn min_window_size(free: Option<Size<Pixels>>) -> Size<Pixels>` — the smallest the window may be made: `MIN_WINDOW`, or less on a screen whose free area (`free`) is smaller, such as a small screen at 150 %. The window's own measures are the screen's pixels, whatever the zoom.
- `in_screen_pixels` — `bounds`, which lie in a screen's free area, in Windows' pixels. That area is `free` in GPUI's and `work` in Windows', so the two say the scale.
- `fn stops_backend_on_quit(remote: bool, installing: bool) -> bool` — whether ending the app also stops the backend. `remote` says that the backend is the one `CODELORE_URL` names; `installing` that an update is being installed or waits for a restart.
- `const SEARCH_HINT: &str` — the search field's placeholder, whole and short.
- `const FILTER_ROW_GAP: f32` — the room under the sidebar's filter field, and the height of its row: the field and that room.
- `fn main()` — private function; called by `listed`.

And 37 more items.

## Depends on

- [[Review Module]] — uses `Click`, `Item`, `State`, `Targets`
- [[Sidebar Tree Module]] — uses `BACKSTAGE`, `BACKSTAGE_ID`, `Content`, `Folder`
- [[Graph Module (codelore-app)]] — uses `Camera`, `GraphData`, `LABEL_HEIGHT`, `LABEL_PAD`
- [[Diagrams Module]] — uses `Diagrams`, `Key`, `Picture`, `default`
- [[Win32 Module]] — uses `Area`, `Hwnd`, `hide`, `hwnd`
- [[Settings View Module]] — uses `JOB_PAUSE`, `LOG_LEVEL_PREF`, `NOTE_HOLD`, `OpenMenu`
- [[Glass Module]] — uses `Levels`, `OPAQUE`, `Side`, `chrome`
- [[Live Module]] — uses `HitTarget`, `agent_view_line`, `explanation_lines`, `file_page`

## Used by

- [[Repos Module (app)]] — from `Reached`, `listed`, `parse_notes`, `parse_repos`
- [[Menus Module]] — from `recent_menu_entries`, `theme_menu_item`
- [[Diagram Draw Module]] — from `diagram_block`
- [[Page Module]] — from `reading_measure`
- [[Render Module (app)]] — from `title_bar`
- [[Sidebar List Module]] — from `whole_name`
- [[Tabs Module]] — from `page_title`
- [[Toolbar Module]] — from `search_hint`

## Tested by

399 tests inline in the crate's source files, and 165 in test files beside them.

```sh
cargo test -p codelore-app
```

## What the tests protect

The tests inside the crate hold the pure rules of the app in place, away from the screen. They check the zoom levels and the wheel gesture, the glass levels and the contrast of the bundled themes, the idle rules of efficiency mode, the motion choice, and the registry entries for start-up, notifications and the old CodeWiki names. They also check that every icon and the logo load, and that the suggestion list stays readable in every bundled dark theme. The tests of the app's view hold where and how large the first window opens, which labels the toolbar gives up as it narrows, and what a start argument names. Many other modules have tests of the same kind for their own logic.

They leave the window itself unprotected: no test opens the GPUI window, draws a frame or clicks a control. Nothing checks what is drawn, the order of `init_app`, what the key bindings do or the quit path, beyond the rule that decides whether the backend is stopped.

## Gotchas

- The crate root is only the start. Most of the app lives in the modules listed above.
- The window is never really closed while a tray icon exists. Closing hides it, and unsaved edits stay.
- Quitting asks the backend to stop unless it is a remote one (`CODELORE_URL`) or an update is being installed.
- Zoom turns design units into pixels through `zoom::px`. GPUI's own `px` is allowed only where a screen pixel is meant, such as the window's own size.
- A development build has its own Windows identity, so its notifications and taskbar button are not taken for an installed CodeLore's.
- The Windows icon and version information are built by the build script from `resources/windows_resource.rs`, which the other programs of the suite share.
- The bundled fonts are static files, one for each weight, and their family names must match what the themes name.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
