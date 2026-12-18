---
tags: [core, codewiki-app]
---

# codewiki-app

> CodeWiki desktop app for Windows.

## What it does

This is the Windows desktop app of CodeWiki. It shows the wiki notes and the live index of a repository in a native window, built on GPUI (a Rust UI toolkit) and gpui-kit. It lives in the tray, so closing the window hides it and the app keeps running.

All wiki data comes from the backend over HTTP through `cw-client`. The app links none of the engine crates (the indexer and the wiki writer). It uses `cw-core` for paths, names and the small files it reads itself, such as the list of folders kept from agents and the auto explain switch. It draws pictures and diagrams with `cw-illustrate`, `cw-mermaid` and `openui-lang`, sends error reports through `cw-telemetry`, and updates its own installation through `cw-update`. The crate root file holds `AppView`, the one big view that owns the pages, the tabs, the tray and the backend connection.

The app also owns the text view of the note on show (`Reader`) and the one of the editor's preview. That lets the details pane list the note's `##` headings as an outline, scroll the body to one, and light the section being read; the rules are in [[Outline Module]]. Home has a search field over the recent projects, and the toolbar has an Open recent menu.

## Source

- `crates/codewiki-app/Cargo.toml` — package manifest
- `crates/codewiki-app/src/main.rs` — crate root

## How it works

`main` runs these steps before any window opens: it reads `CODEWIKI_MOTION_SCALE` once (above 1 it stretches every motion for captures), then the log level, and starts logging and, if the user allowed it, error reports (`cw_telemetry::init`). It makes the channel for events from outside GPUI. `instance::acquire` decides whether this launch is the main app; a second launch hands its request over and returns with no window. `win32::on_console_stop` sends `Event::Quit` on Ctrl+C. Inside the GPUI run, `init_app` does the module inits and the key bindings, and `open_main_window` opens the window with its `Shell`. The [[codewiki-app Startup Flow]] shows the order.

After that, `AppView` runs the app. `AppView::new` starts four jobs: `connect` reaches the backend, `start_updates` looks for new releases, `start_tray` puts the icon in the notification area, and `start_status_poll` asks the backend every 5 seconds what it does. The poll feeds the tray, the backdrop and the toolbar, re-reads the waiting notes when the note revision changes, and drives `supervise`, which tries to reach a lost backend again. While an update installs, nothing is asked.

`AppView::listen` is the one task that takes events from the channel. It hides or shows the window between two GPUI updates, then calls `handle_event`.

The details pane's outline works each frame. `sync_reader` keeps one `Reader` for the note, and `body_state` picks it or the editor's preview. `outline_entries` lights an entry. `jump_to_heading` starts a glide, and `step_outline` moves it one frame.

Open recent is a toolbar menu. `recent_menu_entries` lists the registered projects of the recent list, newest first, without the open one, and no more than the tray's Recent menu. Home's search field filters the same projects; `choose_recent` opens one.

On quit, `on_app_quit` releases the instance lock, flushes error reports, and asks the backend to stop, unless `stops_backend_on_quit` says no (a backend from `CODEWIKI_URL`, or an update in progress).

## Items

Modules:

- [[App Module]] — the app's view, `AppView`, by part: each file holds one group of its methods.
- [[Autostart Module]] — starting the app when the user signs in to Windows.
- [[Backdrop Module]] — the drifting backdrop: soft color under the glass.
- [[Build Module]] — embeds the app's icon in the Windows program.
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
- [[Graph Module (codewiki-app)]] — geometry of the dependency graph view.
- [[Icons Module]] — icons, and the asset source that serves them.
- [[Identity Module]] — the name and the icon Windows shows above the app's notifications.
- [[Illustration Module]] — native renderer for the pictures of a note.
- [[Instance Module]] — one running app for each installed program.
- [[Live Module]] — the live pages: one symbol, one file, search results, hotspots, the theme picker, a proposal, the result of a sync, the notes that wait for a coding agent, and Home, the page the app starts on.
- [[Markdown Module]] — text preparation for the note viewer.
- [[Motion Module]] — motion: whether things move at all.
- [[Mui Module]] — the controls, drawn to Material UI's measurements: the `gpui-mui` crate, under the name the app has always used for them.
- [[Notifier Module]] — Windows notifications the app sends itself, from a thread of its own.
- [[Outline Module]] — the outline in the details pane: the `##` headings of the note as its body draws them, which of their sections is being read, and the glide of the body to a heading the user clicks.
- [[Pages Module]] — the report pages: decisions, dead code, health, drift and the rest.
- [[Palette Module]] — the command palette's entries and matching.
- [[Panes Module]] — the two side panes: whether each is shown.
- [[Prefs Module]] — small per-user settings, one value per file under `%APPDATA%\CodeWiki` (`CodeWiki-Dev` for a development build, `cw_core::paths::APP_FOLDER`).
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
- `const APP_IDENTITY: &str` — what Windows knows the app as when it shows a notification. A development build has its own, so that its notifications and taskbar button are not taken for an installed CodeWiki's.
- `const MIN_WINDOW: (f32, f32)` — the smallest window: the sidebar, the details pane, and a reading pane about as wide as the two together.
- `const SCREEN_MARGIN: f32` — kept free around the first window on a screen it would otherwise fill. A window as large as the free area has its unseen frame, and with it a few pixels of the title bar, outside the screen.
- `const WIKI_MAP: &str` — the vault's map note, which the app calls "Wiki map".
- `pub(crate) fn note_label(stem: &str) -> &str` — the name the app shows for the note whose file name, without ".md", is `stem`: the wiki map and a folder's overview have file names a reader should not see.
- `enum Landing` — where the app goes once a repository's notes have loaded.
- `enum Event` — what reaches the app from outside GPUI: from another thread, or from code that runs with no way to the app's state. Each is sent through a channel and carried out by one task of the app's view (`AppView::listen`), so that none of it ever runs while GPUI is in the middle of something.
- `struct Tab` — A tab that is not on screen. The active tab's page and history live in the view itself; its slot is refreshed when the user leaves it.
- `enum MenuTarget` — what a right-click opened a menu on.
- `enum ContextCommand` — what a row of a right-click menu does.
- `struct Reader` — the note's text view, kept by the app so that the outline can read its headings and scroll it.
- `enum Page` — what the centre pane shows.
- `const SIDEBAR_WIDTH: f32` — width of the sidebar and of the details pane, in pixels.
- `fn min_window_size() -> Size<Pixels>` — the smallest the window may be made. The window's own measures are the screen's pixels, whatever the zoom.
- `fn stops_backend_on_quit(remote: bool, installing: bool) -> bool` — whether ending the app also stops the backend. `remote` says that the backend is the one `CODEWIKI_URL` names; `installing` that an update is being installed or waits for a restart.
- `const SEARCH_HINT: &str` — the search field's placeholder, whole and short.
- `const FILTER_ROW_GAP: f32` — the room under the sidebar's filter field, and the height of its row: the field and that room.
- `fn main()` — private function; called by `listed`.

And 34 more items.

## Depends on

- [[Review Module]] — uses `Click`, `Item`, `State`, `Targets`
- [[Sidebar Tree Module]] — uses `Note`, `Row`, `Tree`, `collapse_all`
- [[Diagrams Module]] — uses `Diagrams`, `Key`, `Picture`, `default`
- [[Settings View Module]] — uses `JOB_PAUSE`, `LOG_LEVEL_PREF`, `NOTE_HOLD`, `OpenMenu`
- [[Glass Module]] — uses `Levels`, `OPAQUE`, `Side`, `chrome`
- [[Live Module]] — uses `HitTarget`, `agent_view_line`, `explanation_lines`, `file_page`
- [[Pages Module]] — uses `contracts_page`, `coupling_page`, `coverage_page`, `dead_code_page`
- [[Supervisor]] — uses `Supervisor`, `default`, `due`, `failed`

## Used by

- [[App Module]] — from `closing_stops_a_local_backend_only_and_not_during_an_update`, `open_recent_lists_as_many_as_the_tray`, `repo`, `the_first_window_stays_inside_the_free_part_of_the_screen`
- [[Repos Module (app)]] — from `Reached`, `listed`, `parse_notes`, `parse_repos`
- [[Menus Module]] — from `recent_menu_entries`, `theme_menu_item`
- [[Diagram Draw Module]] — from `diagram_block`
- [[Page Module]] — from `reading_measure`
- [[Render Module (app)]] — from `title_bar`
- [[Tabs Module]] — from `page_title`
- [[Toolbar Module]] — from `search_hint`

## Tested by

508 tests inline in the crate's source files.

```sh
cargo test -p codewiki-app
```

## What the tests protect

`main.rs` holds no tests of its own. The crate's tests sit in its modules and reach the root through them, mostly through [[App Module]]. They hold in place the small decisions made at the root: a quit stops the backend only when it is a local one and no update is installing, Open recent lists as many projects as the tray's menu, and the first window stays inside the free part of the screen.

They do not open a window. `init_app`, `open_main_window`, the deferred clearing of gpui-kit's root background, the close-hides-to-tray handler and the order of the module inits run only in the real app, so a mistake there shows up on a launch and not in a test.

## Gotchas

- `zoom::init` must come after `themes::init`, so the theme is still at 100% when zoom takes its sizes as the base.
- Hiding and showing the window call back into GPUI. They run only in `listen`, never inside an update. The close handler therefore sends `Event::Hide` and does not hide the window itself.
- The root background of gpui-kit is cleared in a `window.defer` inside the build closure, because gpui-kit makes its root only after that closure returns. Skip it and the backdrop stays hidden behind an opaque window.
- The task that `gpui_kit::open_window` returns must be spawned and detached. If it is dropped, the window never opens.
- A release build has no console. Logs and panics go to the app log file, so look there.
- The window's minimum size and first bounds are in screen pixels and do not change with zoom.
- Ctrl+Shift+= and the keypad plus arrive as "+", so zoom in has two bindings.
- A launch with the tray option never shows its window until something asks for it; `placed` stops the app from showing a window GPUI has not yet positioned.
- The backend is asked to stop with a short timeout, because GPUI waits only 200 ms for the quit hook.
- While idle (minimized, hidden in the tray, or 30 s without the focus or the pointer) the app's process is in Windows' efficiency mode at idle priority (`efficiency.rs`). A process it starts names `NORMAL_PRIORITY_CLASS`, or it would inherit the idle priority.
- The app must not gain a dependency on an engine crate. In the manifest, cw-core is for paths and logs only, and the backend is reached through cw-client.
- The manifest pins gpui-kit to an exact version (`=1.0.0`), with gpui-mui from crates.io. The workspace needs Rust 1.100.
- Keep small shared pieces in modules of their own, as the bundled theme list, the motion scale and the backdrop check already are. The app's modules had call cycles, and these were split out to break them.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
