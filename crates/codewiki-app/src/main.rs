//! CodeWiki desktop app.
//!
//! A native viewer for the vault and the live index. All data comes from the
//! backend over HTTP; this binary links none of the engine crates. The one
//! thing it does outside the backend is update its own installation
//! (`cw-update`).

// Release builds are a GUI app: no console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod backdrop;
mod bundled_themes;
mod connection;
mod constellation;
mod diagram_view;
mod diagrams;
mod doc;
mod doc_view;
mod editor;
mod entrances;
mod find;
mod fonts;
mod glass;
mod graph;
mod icons;
mod identity;
mod illustration;
mod instance;
mod live;
mod markdown;
mod motion;
mod mui;
mod notifier;
mod outline;
mod pages;
mod palette;
mod panes;
mod prefs;
mod reading;
mod ready;
mod review;
mod review_view;
mod settings;
mod settings_layout;
mod settings_pages;
mod settings_view;
mod sidebar_tree;
mod standard;
mod startup;
mod status;
mod suggest;
mod tab_ops;
mod tab_prefs;
mod themes;
mod toasts;
mod tray;
mod update;
mod win32;
mod zoom;

use std::rc::Rc;

use cw_client::{Backend, encode};
use gpui_kit::base::motion::{Presence, Transition};
use gpui_kit::base::{
    GlobalState, MarkdownNode, RangeHighlight, TextView, TextViewState, markdown_ast,
};
use gpui_kit::component::input::{
    Editor, EditorState, Escape, InputEvent, InputState, MoveDown, MoveUp, Search,
};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::component::{TITLE_BAR_HEIGHT, TitleBar};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
// Kept under its old path: the glass, the themes and their tests use it.
use gpui_mui::contrast;
use serde_json::{Value, json};

use doc::{Action, Doc};
use entrances::AppEntrances as _;
use markdown::NOTE_SCHEME;
use mui::autocomplete::{Choice, Group, Listbox};
use mui::button::{Button, IconButton};
use mui::feedback::{self, Tone};
use mui::list::{self, ListFolder, ListItemButton};
use mui::menu::{AnchorBounds, Menu, MenuItem, MenuSection};
use mui::motion::{Enter, EnterExt as _, EnterPresets as _};
use mui::surfaces;
use mui::tabs::{Tab as TabItem, Tabs};
use mui::text_field::TextField;
use mui::tokens::Variant;
use palette::Command;
use panes::Pane;
use zoom::px;

actions!(
    codewiki,
    [
        TogglePalette,
        NewTab,
        CloseTab,
        NextTab,
        GoBack,
        SaveNote,
        ToggleSidebar,
        ToggleDetails,
        OpenSettings,
        ZoomIn,
        ZoomOut,
        ZoomReset,
        FindInNote
    ]
);

/// Gives `el` the handlers of the app's shortcuts, which run on the app's
/// view. The app's own root has them, and so does the generated page, which
/// the shell draws beside the app: an input or a button focused there is not
/// under the root, and without them every shortcut stayed dead until a click
/// elsewhere moved the focus.
fn shortcuts<E: InteractiveElement>(el: E, view: WeakEntity<AppView>) -> E {
    fn on<A: gpui_kit::Action, E: InteractiveElement>(
        el: E,
        view: &WeakEntity<AppView>,
        run: fn(&mut AppView, &mut Window, &mut Context<AppView>),
    ) -> E {
        let view = view.clone();
        el.on_action(move |_: &A, window, cx| {
            _ = view.update(cx, |this, cx| run(this, window, cx));
        })
    }
    let el = on::<TogglePalette, _>(el, &view, |this, window, cx| {
        this.toggle_palette(window, cx)
    });
    let el = on::<NewTab, _>(el, &view, |this, _, cx| this.new_tab(cx));
    let el = on::<CloseTab, _>(el, &view, |this, _, cx| {
        this.close_tabs(tab_ops::Close::One(this.active_tab), cx)
    });
    let el = on::<NextTab, _>(el, &view, |this, _, cx| this.next_tab(cx));
    let el = on::<GoBack, _>(el, &view, |this, _, cx| this.go_back(cx));
    let el = on::<SaveNote, _>(el, &view, |this, _, cx| this.save_edit(cx));
    let el = on::<ToggleSidebar, _>(el, &view, |this, _, cx| this.toggle_pane(Pane::Sidebar, cx));
    let el = on::<ToggleDetails, _>(el, &view, |this, _, cx| this.toggle_pane(Pane::Details, cx));
    let el = on::<OpenSettings, _>(el, &view, |this, _, cx| this.open_settings(None, cx));
    let el = on::<FindInNote, _>(el, &view, |this, window, cx| this.open_find(window, cx));
    // Ctrl+F in a text field is the field's own `Search`, which a field that
    // has no search of its own hands on to here. The note's editor has one:
    // with the focus in it, Ctrl+F opens its search of the source, and the
    // find bar (over the preview) opens from elsewhere on the page or from
    // the palette.
    on::<Search, _>(el, &view, |this, window, cx| this.open_find(window, cx))
}

/// Most entries the palette lists at once.
const PALETTE_ROWS: usize = 14;

/// Width of the theme menu: an icon, the longest bundled name, four color
/// samples and the mark of the theme in use.
const THEME_MENU_WIDTH: f32 = 340.0;
/// The mark of the theme in use, and the place kept for it in every row.
const THEME_MARK: f32 = 18.0;
/// Width of the menu a right-click on a tab or a sidebar note opens.
const CONTEXT_MENU_WIDTH: f32 = 240.0;
/// Width of the toolbar's Open recent menu: a name and where it is.
const RECENT_MENU_WIDTH: f32 = 360.0;
/// How long the sidebar follows a revealed note's row, besides the time its
/// folder takes to open, which the motion setting scales.
const REVEAL_FOLLOW: std::time::Duration = std::time::Duration::from_millis(400);
/// Between the diagram viewer and the window's edges.
const DIAGRAM_INSET: f32 = 24.0;
/// Between the window's top right corner and a menu that hangs from it.
const MENU_CORNER_GAP: f32 = 12.0;
/// How often, and how long apart, the app looks again for what an update
/// left behind and could not delete at once.
const CLEANUP_RETRIES: usize = 3;
const CLEANUP_PAUSE: std::time::Duration = std::time::Duration::from_secs(5);
/// How often the app asks the backend what it is doing, for the tray icon.
const STATUS_PAUSE: std::time::Duration = std::time::Duration::from_secs(5);
/// The busy line while this app syncs a wiki.
const SYNCING: &str = "Syncing wiki";
/// The same, of a backend too old to say: it will not learn to.
const OLD_BACKEND_PAUSE: std::time::Duration = std::time::Duration::from_secs(60);
/// How often a running app looks whether the daily check for a newer release
/// is due. An app in the tray runs for weeks; one long timer would not
/// survive the computer's sleep.
const RECHECK_PAUSE: std::time::Duration = std::time::Duration::from_secs(60 * 60);
/// The setting that remembers that the user was told, once, that closing the
/// window leaves the app running in the tray.
const TRAY_HINT: &str = "tray_hint";
/// What Windows knows the app as when it shows a notification. A development
/// build has its own, so that its notifications and taskbar button are not
/// taken for an installed CodeWiki's.
const APP_IDENTITY: &str = if cw_core::DEV_BUILD {
    "CodeWiki.App.Dev"
} else {
    "CodeWiki.App"
};
/// The smallest window: the sidebar, the details pane, and a reading pane
/// about as wide as the two together.
const MIN_WINDOW: (f32, f32) = (960.0, 600.0);
/// Kept free around the first window on a screen it would otherwise fill. A
/// window as large as the free area has its unseen frame, and with it a few
/// pixels of the title bar, outside the screen.
const SCREEN_MARGIN: f32 = 16.0;

/// The vault's map note, which the app calls "Wiki map".
const WIKI_MAP: &str = "_HOME";

/// Where the app goes once a repository's notes have loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Landing {
    /// Stay on the current page.
    Stay,
    /// The app has just started: the view the second argument names, or
    /// Home; the wiki map when "Open the last repository" is on.
    Startup,
    /// The user picked the repository: its wiki map.
    WikiMap,
    /// A notice of new proposals in the repository was clicked: its review
    /// page.
    Review,
}

/// What reaches the app from outside GPUI: from another thread, or from
/// code that runs with no way to the app's state. Each is sent through a
/// channel and carried out by one task of the app's view (`AppView::listen`),
/// so that none of it ever runs while GPUI is in the middle of something.
enum Event {
    /// A second launch of the app handed over what it was asked to open.
    Handover(instance::Request),
    /// The window was asked to close: hide it, the app stays in the tray.
    Hide,
    /// The tray icon was clicked: show the window.
    Show,
    /// A row of the tray menu was chosen.
    Menu(tray::Command),
    /// Ctrl+C or Ctrl+Break in the console a dev build runs in, as an IDE's
    /// Stop sends: end the app as the tray's Quit does.
    Quit,
    /// The user clicked a Windows notification, or one of its buttons.
    Notification {
        tag: String,
        action_id: Option<String>,
    },
}

#[derive(Clone)]
struct NoteInfo {
    path: String,
    title: String,
    state: String,
}

#[derive(Clone)]
struct Repo {
    id: String,
    name: String,
    /// Root folder as the backend sees it.
    path: String,
    /// For a linked git worktree, the id of the repository it belongs to. A
    /// worktree is one more copy of a repository, most often an agent's
    /// for one task. It can be opened like any folder, and Home does not
    /// list it among the projects.
    worktree_of: Option<String>,
}

/// A tab that is not on screen. The active tab's page and history live in
/// the view itself; its slot is refreshed when the user leaves it.
#[derive(Clone)]
struct Tab {
    /// What the tab bar knows the tab by while others close: the focus and
    /// the hover stay on the tab, not on its place (`mui::tabs::Tab::key`).
    key: u64,
    page: Page,
    history: Vec<Page>,
    /// The page is a note an approval wrote since the tab was left: load it
    /// again when the tab is shown, or an edit would save the old text.
    reload: bool,
}

impl Tab {
    /// A tab on `page`, with no history and a key no other tab has.
    fn new(page: Page) -> Self {
        static NEXT_KEY: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        Self {
            key: NEXT_KEY.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            page,
            history: Vec::new(),
            reload: false,
        }
    }
}

/// Where a note that loads is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    /// In the tab that shows; `remember` puts the page left on the way back.
    Here { remember: bool },
    /// In a tab of its own.
    NewTab,
}

/// What a right-click opened a menu on.
#[derive(Clone, Debug, PartialEq, Eq)]
enum MenuTarget {
    /// The tab at this index.
    Tab(usize),
    /// The sidebar's row of the note at this vault path.
    Note(String),
}

/// A menu that a right-click opened where the pointer was.
struct ContextMenu {
    target: MenuTarget,
    at: Point<Pixels>,
    /// The row the keys act on.
    highlight: usize,
}

/// A note being shown in the sidebar (`reveal_note`).
struct Reveal {
    /// Its vault path.
    path: String,
    /// Where its row was drawn in the last frame.
    row: list::Placed,
    /// Until when the list follows the row, while the row's folder opens.
    until: std::time::Instant,
}

/// What a row of a right-click menu does.
#[derive(Clone, Debug, PartialEq, Eq)]
enum ContextCommand {
    Close(tab_ops::Close),
    OpenInNewTab(String),
    Reveal(String),
    CopyPath(String),
}

/// A note being edited.
/// A diagram of the page, opened over the window to be enlarged.
struct DiagramViewer {
    /// What the note's picture of the diagram is known by: its palette, its
    /// Mermaid source and the scale it was asked for.
    key: diagrams::Key,
    /// The diagram as the note shows it.
    image: std::sync::Arc<RenderImage>,
    /// Its natural size, in design units: its picture's size over the scale
    /// the picture was drawn at.
    size: (f32, f32),
    /// Where the diagram sits in the stage; `None` until the stage has been
    /// measured, which the first paint does.
    camera: Option<graph::Camera>,
    /// Where the pointer was when it last dragged the diagram.
    drag_last: Option<(f32, f32)>,
}

struct Editing {
    path: String,
    /// The note's text when editing began, with its own line endings.
    original: String,
    state: Entity<EditorState>,
    /// The preview beside the editor. Kept here, so that it keeps its scroll
    /// position while typing and the outline can scroll it.
    preview: Entity<TextViewState>,
    dirty: bool,
    _subscription: Subscription,
}

/// What find in note last searched.
struct FindSeen {
    /// The note's path: its text built again, in the same view or a new
    /// one (a reload), keeps the place among the matches.
    note: String,
    /// The text view searched, and its text then.
    view: EntityId,
    text: gpui_kit::base::RenderedText,
    query: String,
}

/// The note's text view, kept by the app so that the outline can read its
/// headings and scroll it.
struct Reader {
    /// The `page_serial` of the page it shows: a new page gets a new view,
    /// at its top and with nothing selected.
    serial: usize,
    state: Entity<TextViewState>,
}

/// What the centre pane shows.
#[derive(Clone)]
enum Page {
    /// Nothing loaded yet, or a message for the user.
    Message(String),
    /// A message with something to press, such as "Try again". Like a
    /// message, it is not kept in the history and claims no repository data.
    Notice(Rc<Doc>),
    Note {
        path: String,
        text: String,
        sources: Vec<String>,
        state: String,
        /// The note's pictures that can be drawn, each with the heading
        /// of the section it stands in.
        figures: Vec<(String, openui_lang::Node)>,
        /// Where the note's explanation stands, in the backend's word, who
        /// wrote it, and why it may be behind the code.
        explanation: String,
        explained_by: String,
        behind: Vec<String>,
        /// The note is shown as a coding agent reads it: `text` may lack
        /// sections, so it must never be edited and saved.
        agent: bool,
        /// Headings the agent view leaves out.
        left_out: Vec<String>,
    },
    /// Symbol detail, search results and other generated pages.
    Generated { title: String, doc: Rc<Doc> },
    /// The proposals that wait for review, beside the one that is open
    /// (`review_view.rs`). Which of them are selected is kept in the view,
    /// not here.
    Review { open: Option<String>, doc: Rc<Doc> },
    /// The dependency graph canvas.
    Graph,
    /// The page the app starts on: Open folder and the registered
    /// repositories. Its page is built from the app's state on every frame,
    /// so going back to it never shows an old list.
    Home,
    /// The notes that wait for a coding agent to explain them. Built on
    /// every frame too, from `waiting`, so it follows the backend.
    Waiting,
    /// The settings, at one of their categories. Built on every frame too,
    /// and drawn by this view itself (`settings_view.rs`).
    Settings(settings::Category),
}

struct AppView {
    backend: Option<Backend>,
    /// The registered repositories whose folders are there.
    repos: Vec<Repo>,
    repo: Option<Repo>,
    notes: Vec<NoteInfo>,
    /// Whether `notes` holds the open repository's notes yet.
    notes_loaded: bool,
    pending_proposals: Vec<review::Item>,
    /// The review page's selection, and the counts of waiting proposals the
    /// status poll compares.
    review: review::State,
    /// Folders of the repositories opened in the app, newest first.
    recent: Vec<String>,
    /// The registered repositories whose folders are not found. Home lists
    /// them apart, each with a way to remove it.
    missing: Vec<Repo>,
    /// Which registered repositories coding agents are kept out of, by id;
    /// one that is not here is not kept. Worked out when the repositories or
    /// the list change (`refresh_agents_off`), because it reads the file
    /// system and Home is built every frame.
    kept: std::collections::HashMap<String, live::Kept>,
    page: Page,
    /// Pages visited before the current one.
    history: Vec<Page>,
    tabs: Vec<Tab>,
    active_tab: usize,
    palette_open: bool,
    palette_input: Entity<InputState>,
    /// Index of the highlighted palette entry.
    palette_selected: usize,
    /// Palette query to open with on the next frame; set by a startup argument.
    pending_palette: Option<String>,
    /// Command to run on the next frame; set by a startup argument.
    pending_command: Option<Command>,
    /// Open the editor once the first note has loaded; set by a startup argument.
    pending_edit: bool,
    /// A start argument was carried out while the last frame was built. Its
    /// result is on screen only once the frame after it is drawn: a notify
    /// made while drawing asks for no frame, so one is asked for by hand.
    start_settling: bool,
    /// The note or view to open on once a repository has loaded: what the
    /// launch named, or the last launch that handed over to this app.
    requested_view: Option<String>,
    /// The label of the view a launch named (this app's, or one that handed
    /// over), until the log says that the page which answers it was drawn
    /// (`ready.rs`). The page may be another than the one named: a
    /// repository without a wiki lands on Home whatever was asked.
    asked: Option<String>,
    /// What a second launch asked for before the backend was reached; carried
    /// out as soon as it is.
    pending_request: Option<instance::Request>,
    /// The icon in the notification area. `None` when it could not be made;
    /// closing the window then ends the app, as it did before there was one.
    tray: Option<tray::Tray>,
    /// What the backend last said it is doing; asked every few seconds.
    backend_status: status::Backend,
    /// The backend did not answer the last time it was asked.
    backend_silent: bool,
    /// When and how to try the backend again after it was lost.
    connection: connection::Supervisor,
    /// The toasts in the window's corner, and the notices sent to Windows.
    toasts: toasts::Toasts,
    /// The window, to tell whether it is on screen. `None` when Windows does
    /// not name it.
    hwnd: Option<win32::Hwnd>,
    /// Whether the app has told Windows its name, which a notification needs.
    identity_set: bool,
    /// Whether the name and the icon above the app's notifications are in
    /// the registry (`identity::register`), which either way of sending one
    /// needs.
    identity_registered: bool,
    /// The thread that sends a Windows notification while the window is on
    /// screen (`notifier.rs`); started with the first such notification.
    own_notifier: Option<notifier::Sender>,
    /// The way into the app from outside GPUI, for a click on such a
    /// notification.
    to_app: async_channel::Sender<Event>,
    /// The open repository's notes that wait for a coding agent: the last
    /// answer to `GET /explanations?all=true`, `None` until one came.
    waiting: Option<Value>,
    /// The backend's `notes_rev` that `waiting` was last asked for.
    waiting_seen: Option<u64>,
    /// The lookup of `waiting` under way; a newer one replaces it.
    waiting_task: Option<Task<()>>,
    /// How many notes auto explaining explains in a session, or `None` while
    /// it is off; read when the Waiting notes page opens.
    auto_explain: Option<cw_core::auto_explain::Count>,
    focus: FocusHandle,
    theme_menu_open: bool,
    /// The row of the theme menu that the keys act on.
    theme_menu_highlight: usize,
    /// Holds the focus while the theme menu is open.
    theme_menu_focus: FocusHandle,
    /// Where the toolbar's theme button is, for the menu to hang under.
    theme_anchor: AnchorBounds,
    /// Where the toolbar is: its width decides how much of it shows
    /// (`toolbar_fit`).
    toolbar_anchor: AnchorBounds,
    /// The menu of a tab or of a note in the sidebar, while one is open.
    context_menu: Option<ContextMenu>,
    /// Holds the focus while that menu is open.
    context_menu_focus: FocusHandle,
    /// Where the sidebar's list of notes is scrolled to.
    sidebar_scroll: ScrollHandle,
    /// A note to show in the sidebar: its folder opens and the list scrolls
    /// to its row.
    reveal: Option<Reveal>,
    /// Which of the open repository's folders the sidebar shows open.
    folders: sidebar_tree::Tree,
    /// The note last shown. When the note on show changes (a note opened,
    /// Back or Forward, another tab) its folder opens; the same note shown
    /// again (a reload, a sync) does not reopen a folder closed since
    /// (`sidebar_tree::opens_folder`).
    shown_note: Option<String>,
    /// A repository was opened: the sidebar's filter is emptied in the next
    /// frame, which has the window that takes.
    filter_reset: bool,
    /// Whether the sidebar's filter field is drawn. The search icon shows
    /// it; emptying the filter hides it.
    filter_shown: bool,
    /// How far the filter field's row is open, from 0 to 1, as it grows in
    /// and back (`mui::motion::drawer`, set in each frame).
    filter_reveal: f32,
    /// The field was just shown: on the next frame, which draws it, its
    /// input takes the focus.
    filter_focus_pending: bool,
    /// The left button went down outside the sidebar's header and the filter
    /// field while the field was shown: its release folds the field.
    filter_press_out: bool,
    /// The sidebar's filter of the notes, by name and folder.
    sidebar_filter: Entity<InputState>,
    /// The notes the filter leaves, in the order they are drawn, which Up,
    /// Down and Enter move through as they do through the search field's
    /// suggestions.
    sidebar_matches: suggest::Suggestions,
    /// Whether the find bar is open over the note.
    find_open: bool,
    /// What the find bar looks for.
    find_input: Entity<InputState>,
    /// The matches of find in note, and the one it is at.
    finder: find::Finder,
    /// What find in note last searched: a new parse, another view, another
    /// note or another query searches again.
    find_seen: Option<FindSeen>,
    /// The text view given room above its start for the find bar, so that
    /// its first lines can scroll out from under the bar.
    find_spaced: Option<WeakEntity<TextViewState>>,
    /// Set while the current note is open in the editor.
    editing: Option<Editing>,
    /// The text view of the note on show; `None` on other pages.
    reader: Option<Reader>,
    /// The glide to the heading an outline entry was clicked for, which keeps
    /// the entry lit until the user scrolls.
    outline_jump: Option<outline::Jump>,
    /// The outline entry lit in the last frame that could tell, for the
    /// body it was lit in: kept for a frame whose blocks are not laid out.
    outline_lit: std::cell::Cell<Option<(EntityId, Option<usize>)>>,
    /// Where the details pane is scrolled to.
    details_scroll: ScrollHandle,
    busy: Option<String>,
    error: Option<String>,
    /// Where the app stands with updates.
    update: update::State,
    search: Entity<InputState>,
    /// The search field's placeholder now, fitted to its width (`search_hint`).
    search_hint: &'static str,
    /// What the search field suggests while it is typed in.
    suggestions: suggest::Suggestions,
    /// Home's search of the projects opened before. The toolbar is hidden
    /// on Home, so it and the toolbar's field never show together.
    home_search: Entity<InputState>,
    /// The row of Home's filtered list that Enter opens, counted from the
    /// first match.
    home_highlight: usize,
    /// What Home's page draws its search field with.
    home_search_slot: Rc<doc_view::SearchSlot>,
    /// Home was just opened: on the next frame, which has the window, its
    /// search is emptied and takes the focus.
    home_search_pending: bool,
    /// The toolbar's Open recent menu: whether it is open, the row the keys
    /// act on, the focus it holds while open, and where its button is.
    recent_menu_open: bool,
    recent_menu_highlight: usize,
    recent_menu_focus: FocusHandle,
    recent_anchor: AnchorBounds,
    /// Bumped on every page change so the viewer rebuilds its state.
    page_serial: usize,
    /// The `page_serial` of the page the log already says was drawn.
    page_announced: Option<usize>,
    /// What arrived for the page since the last frame, for the log to say.
    page_filled: Option<ready::Fill>,
    /// The generated page. The shell draws it, in the place this view
    /// leaves empty and reports through `page_slot`.
    doc_page: Entity<doc_view::DocPage>,
    page_slot: Rc<doc_view::PageSlot>,
    /// Whether this frame left a place for the page.
    page_placed: std::cell::Cell<bool>,
    /// The page's clear margins, which the shell draws its sky in.
    margins: Rc<backdrop::Margins>,
    /// Whether this frame gave the page clear margins.
    margins_placed: std::cell::Cell<bool>,
    /// Whether this frame built the sidebar and the details pane, which the
    /// sky shows behind.
    panes_placed: std::cell::Cell<[bool; 2]>,
    /// Markdown of the current page, ready for the viewer.
    rendered: String,
    /// Diagrams of the current page, addressed by index from `rendered`.
    diagrams: Vec<diagrams::Picture<RenderImage>>,
    /// Every diagram drawn so far, and those still to draw.
    diagram_store: diagrams::Diagrams<RenderImage>,
    /// The Mermaid source of each of `diagrams`, for the viewer to draw one
    /// again with more pixels.
    diagram_sources: Vec<String>,
    /// The scale (`diagrams::scale_key`) the page's diagrams were asked for.
    diagram_scale: u32,
    /// What the app's own fences in `rendered` carry (`markdown::nonce`).
    fence_nonce: String,
    /// Whether a release of the pictures that wait is set for the next frame.
    release_scheduled: bool,
    /// Device pixels to each of GPUI's pixels, from the last frame.
    display_scale: f32,
    /// The diagram in the viewer. It stays after the viewer has closed, which
    /// is what fades out.
    diagram_viewer: Option<DiagramViewer>,
    /// Whether the diagram viewer is open.
    diagram_open: bool,
    /// Holds the focus while the diagram viewer is open.
    diagram_focus: FocusHandle,
    /// The viewer's stage from the last paint: x, y, width, height.
    diagram_bounds: Rc<std::cell::Cell<[f32; 4]>>,
    /// The diagram the viewer last showed, drawn with more pixels so that it
    /// stays sharp when enlarged. One is kept: each is tens of megabytes.
    sharp_diagram: Option<(diagrams::Key, std::sync::Arc<RenderImage>)>,
    graph: Option<std::rc::Rc<graph::GraphData>>,
    /// Graph camera; `None` until the view has been fitted once.
    camera: Option<graph::Camera>,
    /// Canvas origin and size from the last paint: x, y, width, height.
    graph_bounds: std::rc::Rc<std::cell::Cell<[f32; 4]>>,
    paint_ms: std::rc::Rc<std::cell::Cell<f32>>,
    frame_ms: std::rc::Rc<std::cell::Cell<f32>>,
    last_frame: std::rc::Rc<std::cell::Cell<Option<std::time::Instant>>>,
    drag_last: Option<(f32, f32)>,
    drag_moved: bool,
    /// Pictures of the current note, each with the heading of its section.
    /// They are drawn in the note, under those headings.
    figures: Vec<(String, openui_lang::Node)>,
    /// Palette diagrams were last drawn with; redrawn when the theme flips.
    palette: cw_mermaid::Palette,
    /// How see-through the surfaces are; worked out again on every frame.
    glass: glass::Levels,
    /// The zoom level the open menus were placed at. A menu hangs from where
    /// its button was when it opened, which a new level moves.
    zoom_seen: u16,
    /// Width of the centre pane in pixels, from the window size of this frame.
    pane_width: f32,
    /// Whether the sidebar and the details pane are shown; the user hides
    /// and shows each, and `panes` remembers it.
    sidebar_open: bool,
    details_open: bool,
    /// How much of each shows in this frame, from 0 to 1: between the two
    /// while a pane slides in or out.
    sidebar_shown: f32,
    details_shown: f32,
    /// What the Settings page remembers: the backend's settings, the text
    /// inputs, the news beside each field.
    settings: settings_view::State,
    _subscriptions: Vec<Subscription>,
}

/// Width of the sidebar and of the details pane, in pixels.
const SIDEBAR_WIDTH: f32 = 280.0;
const DETAILS_WIDTH: f32 = 260.0;
/// Diameter of the colored dot before each outline entry, in pixels.
const OUTLINE_DOT: f32 = 6.0;

impl AppView {
    fn new(
        page_slot: Rc<doc_view::PageSlot>,
        events: (async_channel::Sender<Event>, async_channel::Receiver<Event>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // What a link, row or button of a generated page asks for comes back
        // here.
        let view = cx.entity().downgrade();
        let on_action: doc_view::OnAction = Rc::new(move |action, window, cx| {
            let action = action.clone();
            let new_tab = window.modifiers().control;
            _ = view.update(cx, |this, cx| this.run_action_with(&action, new_tab, cx));
        });
        let app = cx.entity().downgrade();
        let doc_page = cx.new(|_| {
            doc_view::DocPage::new(on_action, Rc::new(move |el| shortcuts(el, app.clone())))
        });
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(SEARCH_HINT));
        let subscription =
            cx.subscribe_in(&search, window, |this, input, event: &InputEvent, _, cx| {
                let text = input.read(cx).value().to_string();
                match event {
                    InputEvent::Change => this.suggest(text, cx),
                    // The highlighted suggestion, or every hit of the text.
                    InputEvent::PressEnter { .. } => {
                        let chosen = this.suggestions.chosen().map(|hit| hit.action.clone());
                        this.suggestions.close();
                        match chosen {
                            Some(action) => this.run_action(&action, cx),
                            None => this.run_search(text, cx),
                        }
                        cx.notify();
                    }
                    InputEvent::Focus => {
                        if this.suggestions.reopen(&text) {
                            cx.notify();
                        }
                    }
                    InputEvent::Blur => {
                        if this.suggestions.is_open() {
                            this.suggestions.close();
                            cx.notify();
                        }
                    }
                }
            });
        // Home's search filters the recent list at once: it is in memory.
        let home_search = cx.new(|cx| InputState::new(window, cx).placeholder(HOME_SEARCH_HINT));
        let home_subscription = cx.subscribe_in(
            &home_search,
            window,
            |this, input, event: &InputEvent, _, cx| match event {
                InputEvent::Change => this.filter_recent(cx),
                // The highlighted project, or the first one found.
                InputEvent::PressEnter { .. } => {
                    let text = input.read(cx).value().to_string();
                    this.open_highlighted_recent(&text, cx);
                }
                InputEvent::Focus | InputEvent::Blur => {}
            },
        );
        let keys = cx.entity().downgrade();
        let home_search_slot = Rc::new(doc_view::SearchSlot {
            input: home_search.clone(),
            on_key: Rc::new(move |key, window, cx| {
                keys.update(cx, |this, cx| this.home_search_key(key, window, cx))
                    .unwrap_or(false)
            }),
        });
        // The sidebar's filter works on the notes in memory, at once.
        let sidebar_filter = cx.new(|cx| InputState::new(window, cx).placeholder(FILTER_HINT));
        let filter_subscription = cx.subscribe_in(
            &sidebar_filter,
            window,
            |this, input, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    let text = input.read(cx).value().to_string();
                    this.filter_notes(&text, None, cx);
                }
                InputEvent::PressEnter { .. } => this.open_filtered(cx),
                // The focus went elsewhere, by a key or a view that takes it.
                // A switch to another window is no leaving: the field still
                // has the focus when the window comes back.
                InputEvent::Blur if window.is_window_active() => this.fold_filter(window, cx),
                _ => {}
            },
        );
        // Find in note searches the note's view as it is typed in.
        let find_input = cx.new(|cx| InputState::new(window, cx).placeholder(FIND_HINT));
        let find_subscription = cx.subscribe_in(
            &find_input,
            window,
            |this, _, event: &InputEvent, _, cx| match event {
                InputEvent::Change => this.refresh_find(cx),
                InputEvent::PressEnter { shift, .. } => this.find_step(!*shift, cx),
                _ => {}
            },
        );
        let recent_menu_focus = cx.focus_handle();
        let recent_menu_blur = cx.on_blur(&recent_menu_focus, window, |this, window, cx| {
            this.close_recent_menu(false, window, cx);
        });
        let palette_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Type a note name or a command…"));
        let palette_subscription = cx.subscribe_in(
            &palette_input,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    this.palette_selected = 0;
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => this.run_selected(window, cx),
                _ => {}
            },
        );
        // The glass depends on the system mode as well as on the theme.
        let appearance = cx.observe_window_appearance(window, |_, _, cx| cx.notify());
        // Tab moves the focus on from the theme menu, which then closes.
        let theme_menu_focus = cx.focus_handle();
        let theme_menu_blur = cx.on_blur(&theme_menu_focus, window, |this, window, cx| {
            this.close_theme_menu(false, window, cx);
        });
        // And from a right-click menu, which closes too.
        let context_menu_focus = cx.focus_handle();
        let context_menu_blur = cx.on_blur(&context_menu_focus, window, |this, window, cx| {
            this.close_context_menu(false, window, cx);
        });
        // Whatever changes in the app may change what the tray says of it.
        let tray_follows = cx.observe_self(|this, _| this.refresh_tray());
        let sidebar_open = panes::load(Pane::Sidebar);
        let details_open = panes::load(Pane::Details);
        let (settings, settings_subscriptions) = settings_view::State::new(window, cx);
        let mut this = Self {
            backend: None,
            repos: Vec::new(),
            repo: None,
            notes: Vec::new(),
            notes_loaded: false,
            pending_proposals: Vec::new(),
            review: review::State::default(),
            recent: startup::recent(),
            missing: Vec::new(),
            kept: std::collections::HashMap::new(),
            page: Page::Message(String::new()),
            history: Vec::new(),
            tabs: vec![Tab::new(Page::Message(String::new()))],
            active_tab: 0,
            palette_open: false,
            palette_input,
            palette_selected: 0,
            pending_palette: None,
            pending_command: None,
            pending_edit: false,
            start_settling: false,
            requested_view: startup::launch().view.clone(),
            asked: Some(ready::label(
                startup::launch().view.as_deref().unwrap_or_default(),
            )),
            pending_request: None,
            tray: None,
            backend_status: status::Backend::default(),
            backend_silent: false,
            connection: connection::Supervisor::default(),
            toasts: toasts::Toasts::default(),
            hwnd: win32::hwnd(window),
            identity_set: false,
            identity_registered: false,
            own_notifier: None,
            to_app: events.0.clone(),
            waiting: None,
            waiting_seen: None,
            waiting_task: None,
            auto_explain: read_auto_explain(),
            focus: cx.focus_handle(),
            theme_menu_open: false,
            theme_menu_highlight: 0,
            theme_menu_focus,
            theme_anchor: AnchorBounds::default(),
            toolbar_anchor: AnchorBounds::default(),
            context_menu: None,
            context_menu_focus,
            sidebar_scroll: ScrollHandle::new(),
            reveal: None,
            folders: sidebar_tree::Tree::default(),
            shown_note: None,
            filter_reset: false,
            filter_shown: false,
            filter_reveal: 0.0,
            filter_focus_pending: false,
            filter_press_out: false,
            sidebar_filter,
            sidebar_matches: suggest::Suggestions::default(),
            find_open: false,
            find_input,
            finder: find::Finder::default(),
            find_seen: None,
            find_spaced: None,
            editing: None,
            reader: None,
            outline_jump: None,
            outline_lit: std::cell::Cell::new(None),
            details_scroll: ScrollHandle::new(),
            busy: Some("Connecting".into()),
            error: None,
            update: update::State::NotInstalled,
            search,
            search_hint: SEARCH_HINT,
            suggestions: suggest::Suggestions::default(),
            home_search,
            home_highlight: 0,
            home_search_slot,
            home_search_pending: false,
            recent_menu_open: false,
            recent_menu_highlight: 0,
            recent_menu_focus,
            recent_anchor: AnchorBounds::default(),
            page_serial: 0,
            page_announced: None,
            page_filled: None,
            doc_page,
            page_slot,
            page_placed: std::cell::Cell::new(false),
            margins: Rc::default(),
            margins_placed: std::cell::Cell::new(false),
            panes_placed: std::cell::Cell::new([false; 2]),
            rendered: String::new(),
            diagrams: Vec::new(),
            diagram_store: diagrams::Diagrams::default(),
            diagram_sources: Vec::new(),
            diagram_scale: diagrams::scale_key(1.0),
            fence_nonce: String::new(),
            release_scheduled: false,
            display_scale: 1.0,
            diagram_viewer: None,
            diagram_open: false,
            diagram_focus: cx.focus_handle(),
            diagram_bounds: Default::default(),
            sharp_diagram: None,
            graph: None,
            camera: None,
            graph_bounds: Default::default(),
            paint_ms: Default::default(),
            frame_ms: Default::default(),
            last_frame: Default::default(),
            drag_last: None,
            drag_moved: false,
            figures: Vec::new(),
            palette: cw_mermaid::Palette::Dark,
            glass: glass::Levels::OPAQUE,
            zoom_seen: zoom::percent(cx),
            pane_width: 0.0,
            sidebar_open,
            details_open,
            sidebar_shown: if sidebar_open { 1.0 } else { 0.0 },
            details_shown: if details_open { 1.0 } else { 0.0 },
            settings,
            _subscriptions: vec![
                subscription,
                home_subscription,
                filter_subscription,
                find_subscription,
                palette_subscription,
                appearance,
                theme_menu_blur,
                recent_menu_blur,
                context_menu_blur,
                tray_follows,
            ],
        };
        let (to_app, events) = events;
        this._subscriptions.extend(settings_subscriptions);
        this.connect(cx);
        this.start_updates(cx);
        this.start_tray(to_app, window);
        this.start_status_poll(cx);
        this.listen(events, window, cx);
        this
    }

    /// Put the app's icon in the notification area. Without one (Windows
    /// refused, or the window has no name to hide it by) the app is as it
    /// was before: closing the window ends it.
    fn start_tray(&mut self, to_app: async_channel::Sender<Event>, window: &Window) {
        if win32::hwnd(window).is_none() {
            log::warn!("no tray icon: the window cannot be hidden");
            return;
        }
        let (show, menu) = (to_app.clone(), to_app.clone());
        let made = tray::Tray::new(
            &self.tray_snapshot(),
            win32::small_icon_size(),
            move || _ = show.try_send(Event::Show),
            move |command| _ = menu.try_send(Event::Menu(command)),
        );
        match made {
            Ok(tray) => self.tray = Some(tray),
            Err(e) => {
                log::warn!("no tray icon ({e}): closing the window ends the app");
                // Started for the tray, the app would be running with nothing
                // of it on screen and no way to reach it.
                if startup::launch().tray {
                    _ = to_app.try_send(Event::Show);
                }
            }
        }
    }

    /// What the tray shows of the app right now.
    fn tray_snapshot(&self) -> tray::Snapshot {
        let current = self.repo.as_ref().map(|repo| repo.id.as_str());
        // Another repository is named, as the user knows it; the open one is
        // matched by its id.
        let updating: Vec<String> = self
            .backend_status
            .updating
            .iter()
            .map(|id| {
                self.repos
                    .iter()
                    .find(|repo| &repo.id == id && Some(id.as_str()) != current)
                    .map_or_else(|| id.clone(), |repo| repo.name.clone())
            })
            .collect();
        let connected = self.backend.is_some() && !self.backend_silent;
        tray::Snapshot {
            repo: self.repo.as_ref().map(|repo| repo.name.clone()),
            state: status::state_with_job(
                status::state_text(connected, self.busy.as_deref(), &updating, current),
                self.backend_status.model_job.as_deref(),
            ),
            mcp: status::mcp_text(self.backend_status.bridge),
            can_sync: connected
                && self.repo.is_some()
                && self.busy.is_none()
                && updating.is_empty()
                && !self.update.installing(),
            recent: self.recent.clone(),
            update: self
                .update
                .available()
                .map(|release| release.version.to_string()),
        }
    }

    fn refresh_tray(&mut self) {
        if self.tray.is_some() {
            let snapshot = self.tray_snapshot();
            if let Some(tray) = &mut self.tray {
                tray.refresh(&snapshot);
            }
        }
    }

    /// Ask the backend every few seconds what it is doing, for as long as
    /// the app runs: the tray icon says it, also while the window is hidden.
    /// The same loop tries to reach a backend that was lost, or never
    /// reached, again (`supervise`).
    fn start_status_poll(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let executor = cx.background_executor().clone();
            loop {
                // Not while an update is installed: it stops the backend.
                let Ok(backend) = this.update(cx, |this, _| {
                    // A count that rises while the app syncs is its own doing.
                    this.review.asked_during_own_work =
                        review::own_work(this.review.own_work, this.busy.as_deref());
                    this.backend.clone().filter(|_| !this.update.installing())
                }) else {
                    return;
                };
                let answer = match backend {
                    Some(backend) => Some(executor.spawn(async move { backend.status() }).await),
                    None => None,
                };
                let pause = match &answer {
                    Some(Ok(None)) => OLD_BACKEND_PAUSE,
                    _ => STATUS_PAUSE,
                };
                let Ok(due) = this.update(cx, |this, cx| {
                    this.take_status(answer, cx);
                    this.supervise(cx)
                }) else {
                    return;
                };
                executor
                    .timer(due.map_or(pause, |due| due.min(pause)))
                    .await;
            }
        })
        .detach();
    }

    /// Keep what the backend answered to `GET /v1/status`; `None` when it
    /// was not asked. The window shows none of it, so nothing is redrawn,
    /// unless the backend has just been lost (a banner then says so), and
    /// except the waiting notes: they are read again when the backend says
    /// a vault or an agent's hold on a note changed. New proposals are told
    /// by a notice (`take_proposal_counts`). The backdrop also hears whether
    /// a wiki is being written.
    fn take_status(
        &mut self,
        answer: Option<Result<Option<Value>, String>>,
        cx: &mut Context<Self>,
    ) {
        let poll = match &answer {
            Some(Ok(_)) => connection::Poll::Answered,
            Some(Err(_)) => connection::Poll::Silent,
            None => connection::Poll::NotAsked,
        };
        let remote = self.backend.as_ref().is_some_and(Backend::is_remote);
        if self
            .connection
            .polled(poll, remote, std::time::Instant::now())
        {
            log::warn!("the backend stopped answering; trying to reach it again");
            cx.notify();
        }
        match answer {
            Some(Ok(Some(body))) => {
                let status = status::parse(&body);
                self.take_proposal_counts(status.proposals.clone(), status.pending.clone(), cx);
                self.backend_status = status;
                self.backend_silent = false;
            }
            Some(Ok(None)) => {
                self.take_proposal_counts(None, None, cx);
                self.backend_status = status::Backend {
                    updating: Vec::new(),
                    bridge: status::Bridge::OldBackend,
                    model_job: None,
                    proposals: None,
                    pending: None,
                    notes_rev: None,
                };
                self.backend_silent = false;
            }
            Some(Err(e)) => {
                if !self.backend_silent {
                    log::info!("the backend did not say what it is doing: {e}");
                }
                self.backend_status = status::Backend::default();
                self.backend_silent = true;
            }
            None => {
                self.take_proposal_counts(None, None, cx);
                self.backend_status = status::Backend::default();
                self.backend_silent = false;
            }
        }
        // A backend that does not count, or did not answer, changes nothing:
        // what `refresh` read stays.
        if let Some(rev) = self.backend_status.notes_rev
            && self.waiting_seen != Some(rev)
        {
            self.waiting_seen = Some(rev);
            self.load_waiting(cx);
        }
        self.refresh_tray();
        self.tell_backdrop(cx);
    }

    /// Tell the backdrop whether a wiki is being written: by this app's
    /// sync, or by an update the backend runs for anybody, an agent's
    /// included, as the last answer to `GET /v1/status` said.
    fn tell_backdrop(&self, cx: &mut App) {
        let writing =
            self.busy.as_deref() == Some(SYNCING) || !self.backend_status.updating.is_empty();
        backdrop::set_writing(writing, cx);
    }

    /// Read the open repository's notes that wait for a coding agent, for
    /// the toolbar's count and the Waiting notes page. The lookup is quiet,
    /// as the search suggestions are: it sets no busy line and no error, and
    /// a failed one keeps what was read before.
    fn load_waiting(&mut self, cx: &mut Context<Self>) {
        let (Some(repo), Some(backend)) = (self.repo.clone(), self.backend.clone()) else {
            return;
        };
        if self.update.installing() {
            return;
        }
        let id = repo.id;
        self.waiting_task = Some(cx.spawn(async move |this, cx| {
            let path = format!("/v1/repos/{id}/explanations?all=true");
            let answer = cx
                .background_executor()
                .spawn(async move { backend.get(&path) })
                .await;
            _ = this.update(cx, |this, cx| {
                // Another repository was opened meanwhile.
                if this.repo.as_ref().map(|repo| repo.id.as_str()) != Some(id.as_str()) {
                    return;
                }
                match answer {
                    Ok(queue) => {
                        this.waiting = Some(queue);
                        cx.notify();
                    }
                    Err(message) => log::debug!("the waiting notes were not read: {message}"),
                }
            });
        }));
    }

    /// Forget the waiting notes of the repository that is left, so that
    /// none of them show for the next one until its own are read.
    fn forget_waiting(&mut self) {
        self.waiting = None;
        self.waiting_seen = None;
        self.waiting_task = None;
    }

    /// Show the notes that wait for a coding agent, and read them again.
    fn open_waiting(&mut self, cx: &mut Context<Self>) {
        if self.repo.is_none() {
            return;
        }
        if matches!(self.page, Page::Waiting) {
            // `show_page` reads the switch when the page opens; it may have
            // changed since.
            self.auto_explain = read_auto_explain();
        } else {
            self.set_page(Page::Waiting, true);
        }
        self.load_waiting(cx);
        cx.notify();
    }

    /// Carry out what reaches the app from outside GPUI, one event at a
    /// time, for as long as the window lives.
    fn listen(
        &mut self,
        events: async_channel::Receiver<Event>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let hwnd = win32::hwnd(window);
        // Started for the tray, the window has never been on screen. GPUI
        // puts it in its place when it is first activated; showing it before
        // that would show it where Windows happens to put a new window.
        let mut placed = !startup::launch().tray;
        cx.spawn_in(window, async move |this, cx| {
            while let Ok(event) = events.recv().await {
                // Hiding and showing make Windows call into GPUI before they
                // return, so both are done here, between two updates of the
                // app, where GPUI is in the middle of nothing.
                if matches!(event, Event::Hide)
                    && let Some(hwnd) = hwnd
                {
                    win32::hide(hwnd);
                }
                let Ok(show) = this.update_in(cx, |this, _, cx| this.handle_event(event, cx))
                else {
                    return;
                };
                if !show {
                    continue;
                }
                if let Some(hwnd) = hwnd
                    && placed
                    && !win32::is_visible(hwnd)
                {
                    win32::show(hwnd);
                }
                placed = true;
                // Restores a minimized window and brings it to the front. The
                // retry of the embedding server, stopped while the window was
                // hidden, goes on, whatever showed the window.
                if this
                    .update_in(cx, |this, window, cx| {
                        window.activate_window();
                        this.resume_embed_retry(cx);
                    })
                    .is_err()
                {
                    return;
                }
            }
        })
        .detach();
    }

    /// Carry out one event. Returns whether the window is to be shown and
    /// brought to the front afterwards.
    fn handle_event(&mut self, event: Event, cx: &mut Context<Self>) -> bool {
        match event {
            Event::Handover(request) => {
                log::info!(
                    "a second launch handed over: folder {:?}, view {:?}",
                    request.repo,
                    request.view
                );
                // Started for the tray, it wants no window; the app runs.
                let show = !request.tray;
                self.open_request(request, cx);
                show
            }
            Event::Hide => {
                self.after_hide(cx);
                false
            }
            Event::Show => true,
            Event::Menu(command) => self.run_tray_command(command, cx),
            Event::Quit => {
                log::info!("asked to stop from the console");
                self.quit(cx)
            }
            Event::Notification { tag, action_id } => {
                log::info!("a Windows notification was clicked: {tag}");
                if let Some(action) = self.toasts.route(&tag, action_id.as_deref()) {
                    self.run_action(&action, cx);
                }
                true
            }
        }
    }

    /// Whether the window is on screen: not hidden in the tray and not
    /// minimized.
    fn window_on_screen(&self) -> bool {
        self.hwnd
            .is_none_or(|hwnd| win32::is_visible(hwnd) && !win32::is_minimized(hwnd))
    }

    /// Whether the window is the one the user works in. A window on screen
    /// may lie behind others, where nobody sees what it shows.
    fn window_in_front(&self) -> bool {
        self.hwnd.is_none_or(win32::is_foreground)
    }

    /// Tell the user something: a toast in the window's corner while the
    /// window is on screen, a Windows notification while it is hidden or
    /// minimized, and both for news that comes unasked while the window is
    /// on screen behind another (`toasts::place`).
    fn notify_user(&mut self, notice: toasts::Notice, cx: &mut Context<Self>) {
        let place = toasts::place(
            notice.throttle,
            self.window_on_screen(),
            self.window_in_front(),
        );
        if place != toasts::Place::System {
            let key = notice.key.clone();
            // Before the offer to Windows: a toast takes the place of a
            // notice that waits there with its key (`Toasts::push`).
            let seq = self.toasts.push(notice.clone());
            log::info!("toast {key}");
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(mui::motion::scaled(mui::motion::TOAST_HOLD))
                    .await;
                this.update(cx, |this, cx| {
                    if this.toasts.expire(seq) {
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
            cx.notify();
        }
        if place != toasts::Place::Toast {
            match self.toasts.offer(notice, std::time::Instant::now()) {
                toasts::Offer::Now(notice) => {
                    log::info!("Windows notification {}", notice.key);
                    if place == toasts::Place::Both {
                        // The window is on screen: GPUI's call would have
                        // Windows ask it to draw in the middle of this
                        // update.
                        self.send_own_notification(&notice);
                    } else {
                        self.show_system_notification(&notice, cx);
                    }
                }
                toasts::Offer::Later(Some(wait)) => self.tell_when_due(wait, cx),
                toasts::Offer::Later(None) => {}
            }
        }
    }

    /// After `wait`, tell the notices whose wait for Windows is over, as a
    /// toast when the window is on screen by then; and wait again for any
    /// that are not due yet.
    fn tell_when_due(&mut self, wait: std::time::Duration, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            this.update(cx, |this, cx| {
                let now = std::time::Instant::now();
                for notice in this.toasts.take_due(now) {
                    this.notify_user(notice, cx);
                }
                if let Some(wait) = this.toasts.next_due(now) {
                    this.tell_when_due(wait, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// The toasts in the window's corner, drawn over everything, with the
    /// ones just taken off fading out. `None` when there are none.
    fn toasts_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let mut cards = Vec::new();
        let leaving = self.toasts.leaving().iter().map(|toast| (toast, false));
        let shown = self.toasts.shown().iter().map(|toast| (toast, true));
        for (toast, present) in leaving.chain(shown) {
            let id = ElementId::from(("toast", toast.seq as usize));
            let sample = Presence::new(id.clone(), present)
                .transition(Transition::new(mui::motion::scaled(mui::motion::EXIT)))
                .sample(window, cx);
            if !sample.should_render() {
                continue;
            }
            let key = toast.notice.key.clone();
            let notice = &toast.notice;
            let action = notice.action.as_ref().map(|(label, action)| {
                let (action, key) = (action.clone(), key.clone());
                let run: mui::base::OnClick =
                    Rc::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.run_action(&action, cx);
                        this.dismiss_toast(&key, cx);
                    }));
                (SharedString::from(label.clone()), run)
            });
            let close: mui::base::OnClick = Rc::new(
                cx.listener(move |this, _: &ClickEvent, _, cx| this.dismiss_toast(&key, cx)),
            );
            let content = mui::snackbar::Content {
                tone: notice.tone,
                icon: notice.topic.icon(),
                title: notice.title.clone().into(),
                body: notice.body.clone().map(SharedString::from),
                action,
                on_close: close,
            };
            cards.push(
                div()
                    .opacity(sample.progress)
                    .child(
                        mui::snackbar::snackbar(id.clone(), content, cx).enter(id, Enter::toast()),
                    )
                    .into_any_element(),
            );
        }
        // Drawn after the page, as the palette is: the shell paints the
        // generated page over the app's own view.
        (!cards.is_empty()).then(|| deferred(mui::snackbar::stack(cards)).into_any_element())
    }

    /// Take a toast off, and draw the window again.
    fn dismiss_toast(&mut self, key: &str, cx: &mut Context<Self>) {
        if self.toasts.dismiss(key) {
            cx.notify();
        }
    }

    /// Write the name and the logo above the app's notifications to the
    /// registry, once. Without them a notification still shows, so a failure
    /// is only logged.
    fn register_identity(&mut self) {
        if self.identity_registered {
            return;
        }
        self.identity_registered = true;
        match identity::register(APP_IDENTITY, cw_core::APP_NAME, icons::LOGO_BYTES) {
            Ok(written) if !written.is_empty() => log::info!(
                "registered {APP_IDENTITY} for Windows notifications: wrote {}",
                written.join(", ")
            ),
            Ok(_) => {}
            Err(error) => log::warn!("could not register the notification icon: {error}"),
        }
    }

    /// Show a notice as a Windows notification, GPUI's way. Only while the
    /// window is hidden or minimized: the call waits for Windows, which
    /// meanwhile asks a window on screen to draw, in the middle of the
    /// update this runs in. For a window on screen there is
    /// [`Self::send_own_notification`].
    fn show_system_notification(&mut self, notice: &toasts::Notice, cx: &mut Context<Self>) {
        // Windows shows a notification only of an app it knows by name. The
        // name is set once per process, just before its first Windows
        // notification, not at start: it also decides which taskbar button
        // the window belongs to, so a run that never notifies keeps the
        // button Windows gave it at start.
        if !self.identity_set {
            self.register_identity();
            cx.set_app_identity(APP_IDENTITY, cw_core::APP_NAME);
            self.identity_set = true;
        }
        cx.show_system_notification(toasts::system(notice));
    }

    /// Show a notice as a Windows notification while the window is on
    /// screen, from the app's own thread for it (`notifier.rs`). A click on
    /// it arrives as [`Event::Notification`], like a click on one GPUI sent.
    /// The app's name is not given to the process here: a notifier made by
    /// id does not need it, and the taskbar button stays as it is.
    fn send_own_notification(&mut self, notice: &toasts::Notice) {
        self.register_identity();
        if self.own_notifier.is_none() {
            let to_app = self.to_app.clone();
            self.own_notifier = notifier::Sender::start(APP_IDENTITY, move |tag, action_id| {
                _ = to_app.try_send(Event::Notification { tag, action_id });
            });
        }
        let sent = self
            .own_notifier
            .as_ref()
            .is_some_and(|notifier| notifier.show(notice));
        if !sent {
            // The toast in the window says it all the same.
            log::warn!(
                "no thread to send the Windows notification {} from",
                notice.key
            );
        }
    }

    /// The window has just been hidden. The first time ever, say that the
    /// app is still there: a window that closes and a program that goes on
    /// is not what closing means elsewhere.
    fn after_hide(&mut self, cx: &mut Context<Self>) {
        log::info!("the window is hidden; the app stays in the tray");
        self.stop_embed_retry();
        if prefs::read(TRAY_HINT).is_some() {
            return;
        }
        prefs::write(TRAY_HINT, "shown");
        // The window was just hidden, so this one always goes to Windows.
        self.show_system_notification(
            &toasts::Notice {
                key: TRAY_HINT.into(),
                tone: Tone::Info,
                topic: toasts::Topic::App,
                title: format!("{} is still running", cw_core::APP_NAME),
                body: Some(
                    "Click its icon in the notification area to open it again, right-click the icon to quit."
                        .into(),
                ),
                action: None,
                throttle: false,
            },
            cx,
        );
    }

    /// Carry out a row of the tray menu. Returns whether the window is to be
    /// shown.
    fn run_tray_command(&mut self, command: tray::Command, cx: &mut Context<Self>) -> bool {
        log::info!("tray menu: {command:?}");
        match command {
            tray::Command::Open => true,
            // Without the window: the tray says when it is done.
            tray::Command::Sync => {
                self.sync(cx);
                false
            }
            tray::Command::Recent(path) => {
                self.open_repo_folder(path, Landing::WikiMap, cx);
                true
            }
            tray::Command::Settings => {
                self.open_settings(None, cx);
                true
            }
            tray::Command::CheckUpdates => {
                // The result shows on the settings' Updates page.
                self.open_settings(Some(settings::Category::Updates), cx);
                self.check_for_update(cx);
                true
            }
            // Home offers the newer release.
            tray::Command::ShowUpdate => {
                self.open_home(cx);
                true
            }
            tray::Command::Quit => self.quit(cx),
        }
    }

    /// End the app, and with it its backend (`on_app_quit` in `main`). Not
    /// with unsaved edits, which would be lost without a word: the app then
    /// stays, says so, and returns true, for its window to be shown.
    fn quit(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.can_leave() {
            cx.notify();
            return true;
        }
        log::info!("quitting, as asked");
        // Takes the icon away at once; Windows would otherwise keep it until
        // the pointer passes over it.
        self.tray = None;
        cx.quit();
        false
    }

    /// Open what a second launch asked for: its folder, on its view, or the
    /// view alone in the repository that is open. A launch that named
    /// neither only brought the window up.
    fn open_request(&mut self, request: instance::Request, cx: &mut Context<Self>) {
        if self.backend.is_none() {
            // Still connecting. `connect` comes back to it.
            self.pending_request = Some(request);
            return;
        }
        match request.repo {
            Some(path) => {
                self.asked = Some(ready::label(request.view.as_deref().unwrap_or_default()));
                self.requested_view = request.view;
                self.open_repo_folder(path, Landing::Startup, cx);
            }
            None if request.view.is_some() && self.repo.is_some() => {
                self.asked = Some(ready::label(request.view.as_deref().unwrap_or_default()));
                self.requested_view = request.view;
                self.open_startup_view(cx);
                cx.notify();
            }
            None => {}
        }
    }

    /// Run blocking backend work off the UI thread, then apply the result.
    /// Nothing starts while an update is installed: it stops the backend.
    fn run<T: Send + 'static>(
        &mut self,
        label: &str,
        cx: &mut Context<Self>,
        work: impl FnOnce(&Backend) -> Result<T, String> + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        if self.update.installing() {
            return;
        }
        let Some(backend) = self.backend.clone() else {
            return;
        };
        self.busy = Some(label.to_string());
        // The app's sync and the loading of the open repository mark
        // themselves as its own work after this (`review::own_work`);
        // nothing else is.
        self.review.own_work = false;
        self.error = None;
        self.tell_backdrop(cx);
        cx.notify();
        let label = label.to_string();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { work(&backend) })
                .await;
            _ = this.update(cx, |this, cx| {
                this.busy = None;
                this.tell_backdrop(cx);
                match result {
                    Ok(value) => done(this, value, cx),
                    Err(message) => {
                        log::warn!("{label}: {message}");
                        this.error = Some(message);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn connect(&mut self, cx: &mut Context<Self>) {
        let seq = self.connection.seq();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { reach(connection::Attempt::Full, true) })
                .await;
            _ = this.update(cx, |this, cx| {
                // The user chose another backend since: its connect decides.
                if !this.connection.is_current(seq) {
                    return;
                }
                this.busy = None;
                match result {
                    Ok(reached) => this.take_connection(reached, cx),
                    Err(message) => {
                        log::error!("the backend is not reachable: {message}");
                        let log = cw_core::logs::path("backend").display().to_string();
                        let logs = cw_core::logs::dir().display().to_string();
                        // The backend saved in the settings, when it is the
                        // one that was tried: the variable wins over it.
                        let remote = cw_client::saved_remote()
                            .filter(|remote| remote.in_use && cw_client::env_remote().is_none())
                            .map(|remote| remote.url);
                        this.set_page(
                            Page::Notice(Rc::new(live::offline_page(
                                &log,
                                &logs,
                                remote.as_deref(),
                            ))),
                            false,
                        );
                        // The page says the app keeps trying.
                        this.connection.offline(std::time::Instant::now());
                        // After the page change, which clears the error.
                        this.error = Some(message);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Use a backend reached at start, or after the user chose another: open
    /// the folder the app was started on, else the repository opened last,
    /// else Home; then what a second launch asked for meanwhile.
    fn take_connection(&mut self, reached: Reached, cx: &mut Context<Self>) {
        let (backend, repos, missing, opened) = reached;
        self.backend = Some(backend);
        self.take_repos(repos, missing);
        let first = opened
            .and_then(|id| self.repos.iter().find(|r| r.id == id).cloned())
            .or_else(|| self.newest_recent());
        match first {
            Some(repo) => self.select_repo(repo, Landing::Startup, cx),
            None => self.set_page(Page::Home, false),
        }
        if let Some(request) = self.pending_request.take() {
            self.open_request(request, cx);
        }
    }

    /// Make the attempt to reach the backend again that is due, if one is,
    /// in a task of its own: a start may take half a minute, and the status
    /// polls go on meanwhile. Returns how long until the next is due.
    fn supervise(&mut self, cx: &mut Context<Self>) -> Option<std::time::Duration> {
        // Not while an update is installed: it stops the backend.
        if self.update.installing() {
            return None;
        }
        let now = std::time::Instant::now();
        if let Some((attempt, seq)) = self.connection.due(now) {
            // Reached from the offline page, the backend is used as at start.
            let startup = self.connection.lost() == Some(connection::Lost::Startup);
            log::debug!("trying to reach the backend again: {attempt:?}");
            cx.spawn(async move |this, cx| {
                let result = cx
                    .background_executor()
                    .spawn(async move { reach(attempt, startup) })
                    .await;
                _ = this.update(cx, |this, cx| this.take_attempt(seq, result, cx));
            })
            .detach();
        }
        self.connection.until_due(now)
    }

    /// Take what attempt `seq` to reach the backend again found. A result
    /// the user overtook, by choosing another backend or pressing "Try
    /// again", is dropped. So is one that arrives while an update is
    /// installed, which stops the backend: it counts as failed, and the
    /// attempts go on if the update fails.
    fn take_attempt(&mut self, seq: u64, result: Result<Reached, String>, cx: &mut Context<Self>) {
        let reached = match result {
            Ok(_) if self.update.installing() => {
                self.connection.failed(seq, std::time::Instant::now());
                return;
            }
            Ok(reached) => reached,
            Err(message) => {
                if self.connection.failed(seq, std::time::Instant::now()) {
                    log::debug!("the backend is still not reachable: {message}");
                }
                return;
            }
        };
        let Some(lost) = self.connection.succeeded(seq) else {
            return;
        };
        log::info!("reached the backend at {}", reached.0.url());
        let title = match lost {
            connection::Lost::Startup => {
                self.error = None;
                if self.on_settings_page() {
                    // The user went from the offline page to the settings,
                    // maybe to type another backend's address: they stay,
                    // and what the page shows loads behind them.
                    let (backend, repos, missing, _) = reached;
                    self.backend = Some(backend);
                    self.take_repos(repos, missing);
                    self.reload_settings(cx);
                    // What a second launch asked for meanwhile is carried
                    // out, as it would be from the settings when connected.
                    if let Some(request) = self.pending_request.take() {
                        self.open_request(request, cx);
                    }
                } else {
                    self.take_connection(reached, cx);
                }
                "Connected"
            }
            connection::Lost::MidSession => {
                let (backend, repos, missing, _) = reached;
                self.backend = Some(backend);
                self.backend_silent = false;
                // An action that failed while the backend was away left its
                // error; the reason is gone.
                self.error = None;
                self.review.load_error = None;
                self.take_repos(repos, missing);
                self.reload_repo(cx);
                // What the settings show was read before the loss, and a
                // request that failed meanwhile ended the embedding retry.
                if self.on_settings_page() {
                    self.reload_settings(cx);
                }
                "Reconnected"
            }
        };
        self.notify_user(
            toasts::Notice {
                key: "backend".into(),
                tone: Tone::Success,
                topic: toasts::Topic::Backend,
                title: title.into(),
                body: None,
                action: None,
                throttle: false,
            },
            cx,
        );
        cx.notify();
    }

    /// Load the open repository's notes, proposals and waiting notes again
    /// once the backend is back: quietly, with no progress bar, and the page
    /// and any message kept. A repository the backend no longer has leaves
    /// for Home.
    fn reload_repo(&mut self, cx: &mut Context<Self>) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        if !self.repos.iter().any(|known| known.id == repo.id) {
            log::warn!("the backend no longer has the repository {}", repo.name);
            if self.can_leave() {
                self.close_repo();
                self.set_page(Page::Home, false);
            }
            return;
        }
        self.reload_notes(cx, |_, _| {});
        // A backend that started anew counts `notes_rev` from zero, which
        // may be the number last seen.
        self.load_waiting(cx);
    }

    /// Load the open repository's notes and proposals again, quietly, then
    /// do `then`: after the backend came back, after a decision on the
    /// review page, and when new proposals wait.
    pub(crate) fn reload_notes(
        &mut self,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        let id = repo.id.clone();
        self.settings_request(
            cx,
            move |b| load_notes(b, &repo.id),
            move |this, result, cx| match result {
                // Unless another repository was opened meanwhile.
                Ok(_) if this.repo.as_ref().is_none_or(|open| open.id != id) => {}
                Ok((notes, proposals)) => {
                    this.take_notes(&notes, &proposals, cx);
                    then(this, cx);
                }
                Err(error) => log::warn!("could not load the notes again: {error}"),
            },
        );
    }

    /// Forget the open repository, its notes, its tabs and the notes that
    /// wait for an agent.
    fn close_repo(&mut self) {
        self.repo = None;
        self.notes.clear();
        self.notes_loaded = false;
        self.pending_proposals.clear();
        self.history.clear();
        self.tabs = vec![Tab::new(Page::Message(String::new()))];
        self.active_tab = 0;
        self.forget_waiting();
    }

    /// The line above the page while the backend in use does not answer and
    /// the app tries to reach it again.
    fn reconnect_banner(&self, cx: &App) -> Option<Div> {
        (self.connection.lost() == Some(connection::Lost::MidSession)).then(|| {
            div().p_2().child(feedback::alert(
                Tone::Warning,
                "Backend not reachable, reconnecting…",
                cx,
            ))
        })
    }

    /// Try the backend again after it could not be reached. Does nothing
    /// while connected or while another connect runs; what an automatic
    /// attempt under way finds is dropped.
    fn reconnect(&mut self, cx: &mut Context<Self>) {
        // Lost mid-session: an attempt now, which may start a backend on
        // this machine again; the page stays.
        if self.connection.retry_now(std::time::Instant::now()) {
            log::info!("reconnecting, as asked");
            self.supervise(cx);
            cx.notify();
            return;
        }
        if self.backend.is_some() || self.busy.is_some() {
            return;
        }
        // At once, and the waits of the automatic attempts start over.
        self.connection.restart();
        self.busy = Some("Connecting".into());
        self.error = None;
        self.set_page(Page::Message(String::new()), false);
        cx.notify();
        self.connect(cx);
    }

    /// At start: undo an update that did not finish or clear what a finished
    /// one left, then look for a new release if the daily check is due. Only
    /// an installed copy does either.
    fn start_updates(&mut self, cx: &mut Context<Self>) {
        let Some(install) = cw_update::installed_dir() else {
            return;
        };
        let check = update::auto_check() && update::due();
        self.update = if check {
            update::State::Checking
        } else {
            update::State::Idle
        };
        cx.spawn(async move |this, cx| {
            let executor = cx.background_executor().clone();
            let found = executor
                .spawn({
                    let install = install.clone();
                    async move {
                        for line in cw_update::recover_and_clean(&install) {
                            log::info!("update: {line}");
                        }
                        check.then(update::check)
                    }
                })
                .await;
            if let Some(found) = found {
                _ = this.update(cx, |this, cx| this.show_check(found, cx));
            }
            // Right after an update, the app this one replaced is still
            // ending, and Windows does not delete a program that runs. Clean
            // up once more when it has had time to go.
            for _ in 0..CLEANUP_RETRIES {
                if cw_update::leftovers(&install).is_empty() {
                    break;
                }
                executor.timer(CLEANUP_PAUSE).await;
                let install = install.clone();
                executor
                    .spawn(async move {
                        for line in cw_update::recover_and_clean(&install) {
                            log::info!("update: {line}");
                        }
                    })
                    .await;
            }
            // The app stays in the tray, for weeks perhaps: look again
            // whenever the daily check is due. It only ever offers.
            loop {
                executor.timer(RECHECK_PAUSE).await;
                let Ok(due) = this.update(cx, |this, _| {
                    this.update.can_check() && update::auto_check() && update::due()
                }) else {
                    return;
                };
                if !due {
                    continue;
                }
                let found = executor.spawn(async { update::check() }).await;
                if this
                    .update(cx, |this, cx| this.show_check(found, cx))
                    .is_err()
                {
                    return;
                }
            }
        })
        .detach();
    }

    /// Look for a newer release now.
    fn check_for_update(&mut self, cx: &mut Context<Self>) {
        if !self.update.can_check() {
            return;
        }
        self.update = update::State::Checking;
        self.refresh_settings(cx);
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async { update::check() })
                .await;
            _ = this.update(cx, |this, cx| this.show_check(found, cx));
        })
        .detach();
    }

    fn show_check(&mut self, found: cw_update::Check, cx: &mut Context<Self>) {
        match &found {
            cw_update::Check::Newer(release) => {
                log::info!("update: {} is available", release.version);
            }
            cw_update::Check::UpToDate => log::info!("update: this is the latest version"),
            cw_update::Check::Unavailable(why) => log::warn!("update: could not check: {why}"),
        }
        self.update = update::State::from_check(found);
        self.refresh_settings(cx);
    }

    /// Show what changed on the settings page, when it is open. The page is
    /// built from the app's state on every frame, so a new frame is all it
    /// takes.
    fn refresh_settings(&mut self, cx: &mut Context<Self>) {
        cx.notify();
    }

    /// Download the release the last check found, put it in place of this
    /// installation and restart. The backend is stopped first: it would keep
    /// serving the old code.
    fn install_update(&mut self, cx: &mut Context<Self>) {
        let Some(release) = self.update.available().cloned() else {
            return;
        };
        if let Some(busy) = &self.busy {
            self.error = Some(format!(
                "Wait for “{busy}” to finish, then install the update."
            ));
            cx.notify();
            return;
        }
        // A restart would lose unsaved edits.
        if !self.can_leave() {
            cx.notify();
            return;
        }
        let Some(install) = cw_update::installed_dir() else {
            return;
        };
        let version = release.version.clone();
        log::info!("update: installing {version} into {}", install.display());
        self.update = update::State::Installing(version.clone());
        // An attempt to reach the backend that is under way must not start
        // one from the programs about to be replaced.
        cw_client::hold_starts(true);
        self.busy = Some(format!("Updating to {version}"));
        self.error = None;
        self.refresh_settings(cx);
        // A backend named by CODEWIKI_URL runs elsewhere; it is not ours.
        let backend = self.backend.clone().filter(|_| !cw_client::uses_remote());
        // The new app opens the same repository; without one, the one used
        // last.
        let args: Vec<std::ffi::OsString> = self
            .repo
            .as_ref()
            .map(|repo| repo.path.clone())
            .filter(|path| std::path::Path::new(path).is_dir())
            .map(Into::into)
            .into_iter()
            .collect();
        cx.spawn(async move |this, cx| {
            let (outcome, backend_answers) = cx
                .background_executor()
                .spawn(async move {
                    let installed = cw_update::install(&install, &release, || match &backend {
                        Some(backend) if !backend.stop() => Err(
                            "CodeWiki's backend is still busy with other work; try again when it finishes"
                                .to_string(),
                        ),
                        _ => Ok(()),
                    });
                    let outcome = match installed {
                        Ok(how) => {
                            log::info!("update: {how:?}; restarting");
                            // The new app must become the running one, not
                            // hand over to this one, which is about to end.
                            instance::release();
                            match cw_update::relaunch(&install, &args) {
                                Ok(()) => Ok(true),
                                Err(e) => {
                                    log::error!("update: {e}");
                                    Ok(false)
                                }
                            }
                        }
                        Err(e) => {
                            log::warn!("update: {e}");
                            Err((release, e))
                        }
                    };
                    // A backend that was not ours to stop is still there.
                    let answers = backend.as_ref().is_none_or(Backend::answers);
                    (outcome, answers)
                })
                .await;
            _ = this.update(cx, |this, cx| {
                this.busy = None;
                if !backend_answers {
                    this.backend = None;
                }
                match outcome {
                    Ok(true) => {
                        cx.quit();
                        return;
                    }
                    Ok(false) => {
                        this.update = update::State::Installed(version.clone());
                        this.error = Some(format!(
                            "CodeWiki {version} is installed, but it could not restart itself. Close CodeWiki and open it again."
                        ));
                    }
                    Err((release, e)) => {
                        this.update = update::State::Available(release);
                        this.error = Some(format!("The update to {version} failed: {e}."));
                        cw_client::hold_starts(false);
                        // The swap failed after the backend was stopped. The
                        // old programs are back in place: start it again.
                        if this.backend.is_none() {
                            this.restart_backend(cx);
                        }
                    }
                }
                this.refresh_settings(cx);
            });
        })
            .detach();
    }

    /// Find or start a backend again without leaving the page or clearing
    /// the message shown. On failure the backend counts as lost: the banner
    /// shows, and the app keeps trying.
    fn restart_backend(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async { Backend::connect() })
                .await;
            _ = this.update(cx, |this, cx| {
                match result {
                    Ok(backend) => this.backend = Some(backend),
                    Err(message) => {
                        log::warn!("the backend did not start again: {message}");
                        this.connection
                            .lose(cw_client::uses_remote(), std::time::Instant::now());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Ask for a folder, then open it as a repository.
    fn open_folder(&mut self, cx: &mut Context<Self>) {
        if self.backend.is_none() {
            return;
        }
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let path = path.to_string_lossy().into_owned();
            _ = this.update(cx, |this, cx| {
                this.open_repo_folder(path, Landing::WikiMap, cx);
            });
        })
        .detach();
    }

    /// Register `path` with the backend, if it is new, and open it: on its
    /// wiki map when the user picked the folder, on the view a launch named
    /// when `landing` is [`Landing::Startup`].
    fn open_repo_folder(&mut self, path: String, landing: Landing, cx: &mut Context<Self>) {
        self.run(
            "Opening",
            cx,
            move |b| {
                let id = b.repo_id(&path)?;
                let (repos, missing) = registered_repos(b)?;
                Ok((id, repos, missing))
            },
            move |this, (id, repos, missing), cx| {
                this.take_repos(repos, missing);
                if landing == Landing::Startup {
                    this.open_launched_repo(&id, cx);
                } else {
                    this.open_repo(&id, cx);
                }
            },
        );
    }

    /// Take the repository `id` off the backend's list, as the user asked on
    /// Home. Nothing on disk is deleted, and opening the folder again
    /// registers it under the same id. The open repository closes, so it
    /// waits until no unsaved edits would be lost.
    fn forget_repo(&mut self, id: String, cx: &mut Context<Self>) {
        let open = self.repo.as_ref().is_some_and(|repo| repo.id == id);
        if open && !self.can_leave() {
            cx.notify();
            return;
        }
        let forgotten = id.clone();
        self.run(
            "Removing",
            cx,
            move |b| {
                b.delete(&format!("/v1/repos/{id}"))?;
                log::info!("forgot repository {id}, as asked");
                registered_repos(b)
            },
            move |this, (repos, missing), cx| {
                this.take_repos(repos, missing);
                // Unless another repository was opened meanwhile.
                if this.repo.as_ref().is_some_and(|repo| repo.id == forgotten) {
                    this.close_repo();
                    this.set_page(Page::Home, false);
                }
                cx.notify();
            },
        );
    }

    /// Keep the repositories the backend listed: those whose folders are
    /// there, and those whose folders are not found. The recent list loses
    /// every folder that is no longer registered, and keeps a missing one,
    /// so that it is in its old place when its folder is back.
    fn take_repos(&mut self, repos: Vec<Repo>, missing: Vec<Repo>) {
        let paths: Vec<&str> = repos
            .iter()
            .chain(&missing)
            .map(|repo| repo.path.as_str())
            .collect();
        self.recent = startup::keep_recent(&paths);
        self.repos = repos;
        self.missing = missing;
        self.refresh_agents_off();
    }

    /// The registered repository opened most recently, if any.
    fn newest_recent(&self) -> Option<Repo> {
        self.recent
            .iter()
            .find_map(|path| self.repos.iter().find(|repo| &repo.path == path))
            .cloned()
    }

    /// Whether Home shows its search field now: `live::home_has_search`
    /// over the projects Home lists ([`listed`]).
    fn home_shows_search(&self) -> bool {
        let current = self.repo.as_ref().map(|repo| repo.id.as_str());
        live::home_has_search(listed(&self.repos, &self.repos, &self.kept, current).len())
    }

    /// Show Home, unless it is on screen already.
    fn open_home(&mut self, cx: &mut Context<Self>) {
        if self.backend.is_none() || matches!(self.page, Page::Home) {
            return;
        }
        self.set_page(Page::Home, true);
        cx.notify();
    }

    /// Open the registered repository `id`, as the user picked it: its wiki
    /// map, or Home while it has no wiki. The open repository keeps its tabs.
    fn open_repo(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.repo.as_ref().is_some_and(|repo| repo.id == id) {
            if self.notes_loaded && self.notes.is_empty() {
                self.open_home(cx);
            } else {
                self.open_note(WIKI_MAP.into(), true, cx);
            }
            return;
        }
        if let Some(repo) = self.repos.iter().find(|repo| repo.id == id).cloned() {
            self.select_repo(repo, Landing::WikiMap, cx);
        }
    }

    /// Open the registered repository `id` as a launch that handed over
    /// asked: on the view it named, as a start of the app would. A launch
    /// that named only the repository that is open already changes nothing;
    /// its window came up, and the page stays where the user left it.
    fn open_launched_repo(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.repo.as_ref().is_some_and(|repo| repo.id == id) {
            if self.requested_view.is_some() {
                self.open_startup_view(cx);
                cx.notify();
            } else {
                // No page answers this launch: the next one is not its.
                self.asked = None;
            }
            return;
        }
        if let Some(repo) = self.repos.iter().find(|repo| repo.id == id).cloned() {
            self.select_repo(repo, Landing::Startup, cx);
        }
    }

    fn select_repo(&mut self, repo: Repo, landing: Landing, cx: &mut Context<Self>) {
        if !self.can_leave() {
            cx.notify();
            return;
        }
        self.recent = startup::remember(&repo.path);
        log::info!("repository: {} ({})", repo.name, repo.path);
        let from_home = matches!(self.page, Page::Home);
        // Each repository has folders of its own, as they were left when
        // the setting keeps them.
        self.folders = sidebar_tree::load(&repo.id);
        self.shown_note = None;
        // The filter's text and the rows it left are the other
        // repository's: Enter would open one of its notes here.
        self.sidebar_matches.clear();
        self.filter_reset = true;
        self.repo = Some(repo);
        // Nothing of the repository left behind may show, on Home least of
        // all, while the new one loads.
        self.notes.clear();
        self.notes_loaded = false;
        self.pending_proposals.clear();
        self.history.clear();
        if from_home && matches!(landing, Landing::WikiMap | Landing::Review) {
            // Back leads to Home, where the repository was picked.
            self.history.push(Page::Home);
        }
        self.tabs.truncate(1);
        self.active_tab = 0;
        self.forget_waiting();
        self.refresh(landing, cx);
    }

    /// Reload the note list and proposals, then go where `landing` says. A
    /// repository with no wiki lands on Home, which offers to sync it. The
    /// waiting notes are read beside them.
    fn refresh(&mut self, landing: Landing, cx: &mut Context<Self>) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        self.run(
            "Loading",
            cx,
            move |b| load_notes(b, &repo.id),
            move |this, (notes, proposals), cx| {
                this.take_notes(&notes, &proposals, cx);
                match landing {
                    Landing::Stay => {}
                    _ if this.notes.is_empty() => {
                        this.history.clear();
                        this.set_page(Page::Home, false);
                    }
                    Landing::WikiMap => this.open_note(WIKI_MAP.into(), false, cx),
                    Landing::Startup => this.open_startup_view(cx),
                    Landing::Review => {
                        this.show_review(review_view::Show::Page { remember: false }, cx)
                    }
                }
            },
        );
        // The open repository's proposals load with its notes: a count that
        // rises meanwhile is known to the app, not news.
        self.review.own_work = true;
        self.load_waiting(cx);
    }

    /// Keep the open repository's notes and pending proposals, as the backend
    /// listed them.
    fn take_notes(&mut self, notes: &Value, proposals: &Value, cx: &mut Context<Self>) {
        self.notes = parse_notes(notes);
        self.notes_loaded = true;
        // The rows the filter leaves are those of the notes as they are
        // now, which a sync may have added to or taken from.
        let filter = if self.filter_reset {
            String::new()
        } else {
            self.sidebar_filter.read(cx).value().to_string()
        };
        let keyed = self.filter_highlight().map(str::to_string);
        self.filter_notes(&filter, keyed.as_deref(), cx);
        self.pending_proposals = review::pending(proposals);
        // What was decided, here or elsewhere, is no longer selected.
        let pending = self.review_order();
        self.review.selection.retain(&pending);
        // New proposals are counted from what the app has just loaded: those
        // of its own sync are no news, however fast the sync ran.
        if let Some(repo) = &self.repo {
            review::loaded(
                &mut self.review.counts,
                &repo.id,
                self.pending_proposals.len(),
            );
            review::loaded(
                &mut self.review.ids,
                &repo.id,
                pending.iter().cloned().collect(),
            );
        }
        self.review_queue_grew(cx);
    }

    /// Show the view the launch named (its second argument, or that of the
    /// last launch that handed over), so that other tools can open the app
    /// on a note or a view; Home when there is none, or the wiki map when
    /// "Open the last repository" is on. `home:` is always Home.
    fn open_startup_view(&mut self, cx: &mut Context<Self>) {
        let first = self.requested_view.clone().unwrap_or_default();
        if first.is_empty() && startup::open_last() {
            // Back leads to Home, as after a pick there.
            self.history.push(Page::Home);
            self.open_note(WIKI_MAP.into(), false, cx);
            return;
        }
        if first.is_empty() || first == "home:" {
            self.set_page(Page::Home, false);
            return;
        }
        if first == "graph:" {
            self.open_graph(cx);
            return;
        }
        if first == "review:" {
            self.show_review(review_view::Show::Page { remember: false }, cx);
            return;
        }
        // Forms used to open the app on a view from a script.
        if let Some(note) = first.strip_prefix("agent:") {
            self.open_note_as(note.to_string(), Place::Here { remember: false }, true, cx);
            return;
        }
        if let Some(note) = first.strip_prefix("edit:") {
            self.pending_edit = true;
            self.open_note(note.to_string(), false, cx);
            return;
        }
        if let Some(query) = first.strip_prefix("palette:") {
            self.pending_palette = Some(query.to_string());
            self.set_page(Page::Home, false);
            cx.notify();
            return;
        }
        // `settings:` opens the settings; `settings:search` one of their
        // categories, by its slug.
        if let Some(slug) = first.strip_prefix("settings:") {
            let category = settings::Category::from_slug(slug);
            self.pending_command = Some(Command::Settings(Some(category)));
            cx.notify();
            return;
        }
        let command = match first.as_str() {
            "themes:" => Some(Command::Themes),
            "decisions:" => Some(Command::Decisions),
            "health:" => Some(Command::Health),
            "waiting:" => Some(Command::Waiting),
            "dead-code:" => Some(Command::DeadCode),
            "drift:" => Some(Command::Drift),
            "tests:" => Some(Command::Tests),
            "ownership:" => Some(Command::Ownership),
            "coupling:" => Some(Command::Coupling),
            "workspace:" => Some(Command::Workspace),
            "contracts:" => Some(Command::Contracts),
            "coverage:" => Some(Command::Coverage),
            "security:" => Some(Command::Security),
            "refactor:" => Some(Command::Refactor),
            _ => None,
        };
        if let Some(command) = command {
            // The theme menu opens over a page, not in place of one, and it
            // hangs from the toolbar, which Home does not have.
            let over_map = command == Command::Themes;
            self.pending_command = Some(command);
            if over_map {
                self.open_note(WIKI_MAP.into(), false, cx);
            }
            cx.notify();
            return;
        }
        match first.strip_prefix("file:") {
            Some(path) => self.open_file(path.to_string(), cx),
            None => self.open_note(first, false, cx),
        }
    }

    /// The backend to stop when the app ends: the one it uses, whoever
    /// started it. Not one named by `CODEWIKI_URL`, which is not this app's
    /// to stop, and none while an update is installed, which has stopped it
    /// already and may have started the next version's.
    fn backend_to_stop(&self) -> Option<Backend> {
        if stops_backend_on_quit(cw_client::uses_remote(), self.update.installing()) {
            self.backend.clone()
        } else {
            None
        }
    }

    /// Close the editor before leaving the page. Returns false, with a
    /// message, when unsaved edits would be lost.
    fn can_leave(&mut self) -> bool {
        if self.editing.as_ref().is_some_and(|e| e.dirty) {
            self.error = Some("Save or discard your edits first.".into());
            return false;
        }
        self.editing = None;
        true
    }

    fn start_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Not in the agent view: what would be saved is less than the note.
        let Page::Note {
            path,
            text,
            agent: false,
            ..
        } = &self.page
        else {
            return;
        };
        let (path, original) = (path.clone(), text.clone());
        let value = original.replace("\r\n", "\n");
        let shown = markdown::prepare_note_with(&value, &[], "", |_| markdown::Diagram::Source);
        let preview = cx.new(|cx| TextViewState::markdown(&shown, cx));
        let state = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("markdown")
                .soft_wrap(true)
                .default_value(value)
        });
        let subscription = cx.subscribe(&state, |this, _, event: &InputEvent, cx| {
            if let InputEvent::Change = event
                && let Some(editing) = this.editing.as_mut()
            {
                editing.dirty = true;
            }
            cx.notify();
        });
        state.update(cx, |state, cx| state.focus(window, cx));
        self.editing = Some(Editing {
            path,
            original,
            state,
            preview,
            dirty: false,
            _subscription: subscription,
        });
        cx.notify();
    }

    /// Give the note on show a text view of its own, or keep the one it has
    /// and hand it the note's text as it is now: a diagram drawn since the
    /// last frame changes the text, not the place it is scrolled to.
    fn sync_reader(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.page, Page::Note { .. }) {
            self.reader = None;
            return;
        }
        match &self.reader {
            Some(reader) if reader.serial == self.page_serial => {
                let text = &self.rendered;
                reader
                    .state
                    .update(cx, |state, cx| state.set_text(text, cx));
            }
            _ => {
                let state = cx.new(|cx| TextViewState::markdown(&self.rendered, cx));
                self.reader = Some(Reader {
                    serial: self.page_serial,
                    state,
                });
            }
        }
    }

    /// The text view the outline is about: the preview while the note is
    /// edited, else the note.
    fn body_state(&self) -> Option<&Entity<TextViewState>> {
        match &self.editing {
            Some(editing) => Some(&editing.preview),
            None => self.reader.as_ref().map(|reader| &reader.state),
        }
    }

    /// Whether a layer is open over the page that keeps the keys to itself:
    /// the palette, the diagram viewer or a menu.
    fn layer_open(&self) -> bool {
        self.palette_open
            || self.diagram_open
            || self.theme_menu_open
            || self.recent_menu_open
            || self.context_menu.is_some()
    }

    /// Ctrl+F: open the find bar over the note, or the editor's preview, and
    /// put the focus in it, with the text selected in the note when it is
    /// one short line. With the bar open already, the focus goes back to its
    /// field, its text selected, and the place among the matches is kept.
    /// On a page that is no note, or under the palette, the diagram viewer
    /// or a menu, it does nothing.
    fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.layer_open() {
            return;
        }
        let Some(body) = self.body_state().cloned() else {
            return;
        };
        if self.find_open {
            self.find_input.update(cx, |input, cx| {
                input.focus(window, cx);
                input.select_all(window, cx);
            });
            cx.notify();
            return;
        }
        let selected = body.read(cx).selected_text();
        let selected = selected.trim();
        let prefill = (!selected.is_empty()
            && !selected.contains('\n')
            && selected.chars().count() <= FIND_PREFILL)
            .then(|| selected.to_string());
        self.find_open = true;
        self.find_input.update(cx, |input, cx| {
            if let Some(text) = prefill {
                input.set_value(text, window, cx);
            }
            input.focus(window, cx);
        });
        self.find_seen = None;
        self.space_for_find(cx);
        self.refresh_find(cx);
        cx.notify();
    }

    /// Close the find bar, take its marks off the note and the preview, and
    /// give the focus back to the page.
    fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find_open = false;
        self.finder.clear();
        self.find_seen = None;
        let views = [
            self.reader.as_ref().map(|reader| reader.state.clone()),
            self.editing.as_ref().map(|editing| editing.preview.clone()),
        ];
        for view in views.into_iter().flatten() {
            view.update(cx, |state, cx| state.clear_range_highlights(cx));
        }
        self.space_for_find(cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Search the note's view for the find bar's text, when the note, the
    /// view, its text or the query changed since the last search: at the
    /// first match for another note or query, at the same one for the same
    /// note's text built again (a diagram drawn, a reload in a new view).
    /// Marks every match, the current one apart, and brings the current one
    /// into view when it is new, when the view is new, or when the text,
    /// parsed off the UI thread for a long note, has just arrived.
    fn refresh_find(&mut self, cx: &mut Context<Self>) {
        if !self.find_open {
            return;
        }
        let Some(body) = self.body_state().cloned() else {
            return;
        };
        let note = match &self.page {
            Page::Note { path, .. } => path.clone(),
            _ => String::new(),
        };
        let text = body.read(cx).rendered_text();
        let query = self.find_input.read(cx).value().to_string();
        let view = body.entity_id();
        let seen = self.find_seen.as_ref();
        let same_search = seen.is_some_and(|seen| seen.note == note && seen.query == query);
        let same_view = seen.is_some_and(|seen| seen.view == view);
        if same_search && same_view && seen.is_some_and(|seen| seen.text == text) {
            return;
        }
        // A note over 4 KB is parsed off the UI thread, and its new view
        // renders nothing until the parse lands: no answer yet. The place
        // among the same note's matches waits for it; another note's
        // counter says nothing meanwhile rather than "No results".
        if text.source().is_empty() {
            if !same_search {
                self.finder.wait();
            }
            return;
        }
        let reveal = if same_search {
            self.finder.search_again(text.as_str(), &query) || !same_view
        } else {
            self.finder.search(text.as_str(), &query);
            true
        };
        self.find_seen = Some(FindSeen {
            note,
            view,
            text,
            query,
        });
        self.mark_finds(&body, reveal, cx);
    }

    /// Enter and Shift+Enter in the find bar, and its arrows: on to the
    /// next match, or back to the previous one.
    fn find_step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(body) = self.body_state().cloned() else {
            return;
        };
        if forward {
            self.finder.next();
        } else {
            self.finder.previous();
        }
        self.mark_finds(&body, true, cx);
    }

    /// Mark the finder's matches in `body`, the current one apart, and, when
    /// `reveal`, scroll the current one into view.
    fn mark_finds(&self, body: &Entity<TextViewState>, reveal: bool, cx: &mut Context<Self>) {
        let under = glass::tinted_pane(cx.theme().background, cx);
        let (any, at) = (
            mui::interaction::found(cx, under, false),
            mui::interaction::found(cx, under, true),
        );
        let current = self.finder.at();
        let marks: Vec<RangeHighlight> = self
            .finder
            .matches()
            .iter()
            .enumerate()
            .map(|(ix, range)| {
                RangeHighlight::new(range.clone(), if Some(ix) == current { at } else { any })
            })
            .collect();
        let shown = self.finder.current().filter(|_| reveal);
        body.update(cx, |state, cx| {
            // The find card is drawn over the top of the note.
            state.set_reveal_inset(px(FIND_REVEAL_INSET));
            if marks.is_empty() {
                state.clear_range_highlights(cx);
            } else if let Err(e) = state.set_range_highlights(marks, cx) {
                log::warn!("find in note: {e}");
            }
            if let Some(range) = shown
                && let Err(e) = state.reveal_range(range, cx)
            {
                log::warn!("find in note: {e}");
            }
        });
        cx.notify();
    }

    /// Whether Escape, which nothing under the focus took, closes the find
    /// bar: it is open and no layer above it is (the palette, the diagram
    /// viewer, a menu or the search field's suggestions keep their own).
    fn find_takes_escape(&self) -> bool {
        self.find_open && !self.layer_open() && !self.suggestions.is_open()
    }

    /// Whether the find bar's field has the focus.
    fn find_focused(&self, window: &Window, cx: &App) -> bool {
        self.find_open && self.find_input.read(cx).focus_handle(cx).is_focused(window)
    }

    /// Before a frame: the find bar closes on a page that is no note, the
    /// view it searches has room above its start, and it searches again
    /// when the note's view or its text changed.
    fn sync_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.find_open && self.body_state().is_none() {
            let had_focus = self.find_focused(window, cx);
            self.find_open = false;
            self.finder.clear();
            self.find_seen = None;
            if had_focus {
                window.focus(&self.focus, cx);
            }
        }
        // Before the search, so that a reveal scrolls in the spaced view.
        self.space_for_find(cx);
        if !self.find_open {
            return;
        }
        let before = self
            .find_seen
            .as_ref()
            .map(|seen| (seen.view, seen.text.clone()));
        self.refresh_find(cx);
        let after = self
            .find_seen
            .as_ref()
            .map(|seen| (seen.view, seen.text.clone()));
        if before != after {
            // Marked while the frame is built: make sure one follows.
            doc_view::notify_after_draw(cx.entity_id(), cx);
        }
    }

    /// Give the view find searches room above its start as tall as the find
    /// bar, as VS Code does: at the very top of a note its title would stay
    /// under the bar, since a view cannot scroll above its start. The view
    /// that had the room, when find closes or the body is another view (a
    /// new note, Edit mode entered or left), gives it back. Nothing on
    /// screen moves when it changes hands.
    fn space_for_find(&mut self, cx: &mut Context<Self>) {
        let wanted = self.body_state().filter(|_| self.find_open).cloned();
        let had = self.find_spaced.as_ref().and_then(WeakEntity::upgrade);
        if had.as_ref().map(Entity::entity_id) == wanted.as_ref().map(Entity::entity_id) {
            return;
        }
        for (view, space) in [(had, 0.0), (wanted.clone(), FIND_REVEAL_INSET)] {
            if let Some(view) = view {
                view.update(cx, |state, cx| state.set_top_space(px(space), cx));
                // Changed while the frame is built: make sure one follows.
                doc_view::notify_after_draw(view.entity_id(), cx);
            }
        }
        self.find_spaced = wanted.map(|view| view.downgrade());
    }

    /// The find bar: a small card in the top right corner of the page that
    /// floats over the note, so that it never moves the text. It holds the
    /// field, the counter, the previous and next match, and close. Put it in
    /// a `relative` box that is the page, `host_width` wide: it keeps clear
    /// of the page's scrollbar and never leaves that box. In a narrow one
    /// its field shrinks, then the two step buttons go, then the counter
    /// (`find_card`); Enter and Shift+Enter still step.
    fn find_bar(&self, host_width: f32, cx: &mut Context<Self>) -> Div {
        let query = self.find_input.read(cx).value().to_string();
        let none = self.finder.matches().is_empty();
        let parts = find_card(host_width - FIND_CARD_TOP - FIND_CARD_RIGHT);
        let card = surfaces::paper(FIND_ELEVATION, cx)
            .flex_row()
            .px_2()
            .py_1()
            .gap_1()
            .items_center()
            // Its field's width would be the least it shrinks to, so it is
            // told its least: the field's, with the rest at its own size.
            .min_w(px(parts.min_width()))
            // The card takes its mouse events: they do not reach the note.
            .occlude()
            .child(
                div()
                    .w(px(FIND_FIELD_WIDTH))
                    .min_w(px(parts.field_min))
                    .flex_shrink(1.)
                    .child(TextField::new("find-in-note", &self.find_input).icon(icons::SEARCH)),
            )
            .when(parts.counter, |card| {
                card.child(
                    surfaces::text(Variant::Body2, self.finder.label(&query))
                        .min_w(px(FIND_COUNTER_WIDTH))
                        .flex_none()
                        .px_1()
                        .text_color(cx.theme().muted_foreground),
                )
            })
            .when(parts.steps, |card| {
                card.child(
                    IconButton::new("find-previous", icons::FIND_PREVIOUS)
                        .tooltip("Previous match (Shift+Enter)")
                        .small()
                        .disabled(none)
                        .on_click(cx.listener(|this, _, _, cx| this.find_step(false, cx))),
                )
                .child(
                    IconButton::new("find-next", icons::FIND_NEXT)
                        .tooltip("Next match (Enter)")
                        .small()
                        .disabled(none)
                        .on_click(cx.listener(|this, _, _, cx| this.find_step(true, cx))),
                )
            })
            .child(
                IconButton::new("find-close", icons::CLOSE)
                    .tooltip("Close (Escape)")
                    .small()
                    .on_click(cx.listener(|this, _, window, cx| this.close_find(window, cx))),
            );
        // The strip the card sits in spans the page between its margins and
        // has no events of its own, so only the card is in the way. The card
        // ends at its right and is told a least width that fits in it.
        h_flex()
            .absolute()
            .top(px(FIND_CARD_TOP))
            .left(px(FIND_CARD_TOP))
            .right(px(FIND_CARD_RIGHT))
            .justify_end()
            .child(card)
    }

    /// Start the glide of the body to the heading in block `block_ix`. It
    /// does not go into the history: Back leaves the note, not the place.
    fn jump_to_heading(&mut self, block_ix: usize, cx: &mut Context<Self>) {
        let Some(body) = self.body_state() else {
            return;
        };
        let state = body.read(cx);
        let Some(top) = state.block_top(block_ix) else {
            return;
        };
        let list = state.list_state();
        let from = -list.scroll_px_offset_for_scrollbar().y / px(1.);
        let max = list.max_offset_for_scrollbar().y / px(1.);
        self.outline_jump = Some(outline::Jump {
            body: body.entity_id(),
            block_ix,
            from,
            to: outline::target(top / px(1.), max),
            started: std::time::Instant::now(),
            written: None,
            landed: false,
        });
        cx.notify();
    }

    /// Move the body one frame further on its glide to a heading. The glide
    /// ends, and its entry is no longer held lit, when the body is not where
    /// the glide put it: the user scrolled. The heading's place is read again
    /// each frame, since a picture above it may still be coming in.
    fn step_outline(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let body = match &self.editing {
            Some(editing) => Some(editing.preview.clone()),
            None => self.reader.as_ref().map(|reader| reader.state.clone()),
        };
        let Some(jump) = self.outline_jump.as_mut() else {
            return;
        };
        let Some(body) = body.filter(|body| body.entity_id() == jump.body) else {
            self.outline_jump = None;
            return;
        };
        let state = body.read(cx);
        let list = state.list_state();
        let now = list.logical_scroll_top();
        if outline::user_moved(jump.written, (now.item_ix, now.offset_in_item / px(1.))) {
            self.outline_jump = None;
            return;
        }
        if jump.landed {
            return;
        }
        let max = list.max_offset_for_scrollbar().y / px(1.);
        if let Some(top) = state.block_top(jump.block_ix) {
            jump.to = outline::target(top / px(1.), max);
        }
        let progress = if cx.reduce_motion() {
            1.0
        } else {
            mui::motion::glide(jump.started.elapsed())
        };
        let y = outline::glide_to(jump.from, jump.to, progress);
        list.set_offset_from_scrollbar(point(px(0.), px(-y)));
        let written = list.logical_scroll_top();
        jump.written = Some((written.item_ix, written.offset_in_item / px(1.)));
        if progress >= 1.0 {
            jump.landed = true;
        } else {
            window.request_animation_frame();
        }
    }

    /// The outline of the body on show: its body's id, its entries and the
    /// one that is lit. The entry a glide goes to is lit; else the section
    /// being read is.
    fn outline_entries(
        &self,
        cx: &App,
    ) -> Option<(
        EntityId,
        Vec<gpui_kit::base::text::DocumentHeading>,
        Option<usize>,
    )> {
        let body = self.body_state()?;
        let id = body.entity_id();
        let state = body.read(cx);
        let entries = outline::entries(state.headings());
        let pinned = self
            .outline_jump
            .as_ref()
            .filter(|jump| jump.body == id)
            .and_then(|jump| entries.iter().position(|e| e.block_ix == jump.block_ix));
        let lit = match pinned {
            Some(index) => Some(index),
            None => {
                let tops: Option<Vec<f32>> = entries
                    .iter()
                    .map(|entry| state.block_top(entry.block_ix).map(|top| top / px(1.)))
                    .collect();
                match tops {
                    Some(tops) => {
                        let list = state.list_state();
                        let scroll = -list.scroll_px_offset_for_scrollbar().y / px(1.);
                        let max = list.max_offset_for_scrollbar().y / px(1.);
                        outline::spy(&tops, scroll, max, outline::SPY_LINE)
                    }
                    // Not laid out with these blocks yet: as in the last frame.
                    None => self
                        .outline_lit
                        .get()
                        .filter(|(body, _)| *body == id)
                        .and_then(|(_, lit)| lit),
                }
            }
        };
        self.outline_lit.set(Some((id, lit)));
        Some((id, entries, lit))
    }

    fn discard_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editing = None;
        self.error = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Write the edited note. The backend then treats it as edited by hand,
    /// so later syncs propose changes instead of overwriting it.
    fn save_edit(&mut self, cx: &mut Context<Self>) {
        let (Some(editing), Some(repo)) = (self.editing.as_ref(), self.repo.clone()) else {
            return;
        };
        if !editing.dirty {
            return;
        }
        let text = editor::restore_line_endings(&editing.original, &editing.state.read(cx).value());
        let path = editing.path.clone();
        let reopen = path.clone();
        self.run(
            "Saving note",
            cx,
            move |b| {
                b.put(
                    &format!("/v1/repos/{}/note?path={}", repo.id, encode(&path)),
                    &json!({ "text": text }),
                )
            },
            move |this, _, cx| {
                this.editing = None;
                this.refresh(Landing::Stay, cx);
                this.open_note(reopen, false, cx);
            },
        );
    }

    /// Say in the log, once for each page, that it was drawn with its data,
    /// and what arrived for it afterwards (`ready.rs`). Called while a frame
    /// is built; the lines are written once that frame is drawn and shown.
    fn announce_page(&mut self, cx: &mut Context<Self>) {
        if let Some(fill) = self.page_filled.take() {
            let line = ready::filled(fill);
            cx.defer(move |_| log::info!(target: ready::TARGET, "{line}"));
        }
        if self.page_announced == Some(self.page_serial) {
            return;
        }
        // Work that is running, or a start argument still to be carried out,
        // is about to change the page.
        let holds = ready::Holds {
            busy: self.busy.is_some(),
            command: self.pending_command.is_some(),
            edit: self.pending_edit,
            palette: self.pending_palette.is_some(),
            settling: self.start_settling,
        };
        if holds.any() {
            return;
        }
        let facts = ready::Facts {
            connected: self.backend.is_some(),
            repo_open: self.repo.is_some(),
            notes_loaded: self.notes_loaded,
            waiting_loaded: self.waiting.is_some(),
            settings_loaded: self.settings.loaded(),
        };
        let Some(kind) = ready::kind(&self.page, facts) else {
            return;
        };
        self.page_announced = Some(self.page_serial);
        let line = ready::drawn(&kind, self.asked.take().as_deref());
        cx.defer(move |_| log::info!(target: ready::TARGET, "{line}"));
    }

    fn set_page(&mut self, page: Page, remember: bool) {
        if !self.can_leave() {
            return;
        }
        let previous = std::mem::replace(&mut self.page, page);
        if remember && !matches!(previous, Page::Message(_) | Page::Notice(_)) {
            self.history.push(previous);
            if self.history.len() > 50 {
                self.history.remove(0);
            }
        }
        self.show_page();
    }

    /// Rebuild the viewer for `self.page` after it changed.
    fn show_page(&mut self) {
        // An error is about the page it was met on: the next page, Back or
        // another tab does not carry it along.
        self.error = None;
        self.page_serial += 1;
        // A glide belongs to the page it was asked on, and the details of
        // the next page start at their top.
        self.outline_jump = None;
        self.details_scroll.set_offset(point(px(0.), px(0.)));
        self.figures = match &self.page {
            Page::Note { figures, .. } => figures.clone(),
            _ => Vec::new(),
        };
        // The diagram in the viewer belongs to the page that was left.
        self.diagram_open = false;
        self.retire_viewer_pictures();
        // The fences of the app's own in this page's text carry this value
        // for as long as the page, whatever prepares its text again.
        self.fence_nonce = markdown::nonce();
        // The switch is a file another program may change; read it whenever
        // the page opens, by a click, Back or a tab.
        if matches!(self.page, Page::Waiting) {
            self.auto_explain = read_auto_explain();
        }
        // Who decides proposals is a file this app and the backend share; the
        // review page is drawn every frame, so it is read once, here.
        if matches!(self.page, Page::Review { .. }) {
            self.review.mode = cw_core::proposal_review::load();
        }
        // A choice that needs a second click does not outlive the settings
        // page it was asked on.
        if !matches!(self.page, Page::Settings(_)) {
            self.settings.disarm_review();
        }
        // Home opens ready to type in its search, with nothing in it.
        self.home_search_pending = matches!(self.page, Page::Home);
        self.home_highlight = 0;
        // The menu hangs from the toolbar of the page that was left.
        self.recent_menu_open = false;
        // The note on show, when it changed, has its folder open in the
        // sidebar.
        if let Page::Note { path, .. } = &self.page
            && sidebar_tree::opens_folder(self.shown_note.as_deref(), path)
        {
            self.shown_note = Some(path.clone());
            if self.folders.reveal(path) {
                self.save_folders();
            }
        }
        self.prepare_page();
    }

    fn stash_tab(&mut self) {
        let tab = &mut self.tabs[self.active_tab];
        tab.page = self.page.clone();
        tab.history = std::mem::take(&mut self.history);
        tab.reload = false;
    }

    /// Show the active tab's page. Returns whether its note must load again
    /// (`Tab::reload`).
    fn load_tab(&mut self) -> bool {
        let tab = &mut self.tabs[self.active_tab];
        self.page = tab.page.clone();
        self.history = std::mem::take(&mut tab.history);
        let reload = std::mem::take(&mut tab.reload);
        self.show_page();
        reload
    }

    fn activate_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        if index == self.active_tab || index >= self.tabs.len() {
            return;
        }
        if !self.can_leave() {
            cx.notify();
            return;
        }
        self.stash_tab();
        self.active_tab = index;
        if self.load_tab() {
            self.reload_note(cx);
        }
        cx.notify();
    }

    /// Open a new tab on the current page, so one copy can stay put while
    /// the other navigates.
    fn new_tab(&mut self, cx: &mut Context<Self>) {
        // With tabs turned off there is one view.
        if !tab_prefs::tabs(cx) {
            return;
        }
        self.push_tab(self.page.clone(), cx);
    }

    /// Show `page` in a new tab after the others.
    fn push_tab(&mut self, page: Page, cx: &mut Context<Self>) {
        if !self.can_leave() {
            cx.notify();
            return;
        }
        self.stash_tab();
        self.tabs.push(Tab::new(page));
        self.active_tab = self.tabs.len() - 1;
        self.load_tab();
        cx.notify();
    }

    /// The page of the tab at `index`. The active tab's lives in the view.
    fn tab_page(&self, index: usize) -> Option<&Page> {
        if index == self.active_tab {
            Some(&self.page)
        } else {
            self.tabs.get(index).map(|tab| &tab.page)
        }
    }

    /// The tab that shows the note at `path`, if one does.
    fn tab_with_note(&self, path: &str) -> Option<usize> {
        (0..self.tabs.len()).find(|&index| {
            matches!(self.tab_page(index), Some(Page::Note { path: shown, .. }) if shown == path)
        })
    }

    /// Show a note that loaded for a tab of its own. A tab that already
    /// shows it, such as one opened by a second click while the first
    /// loaded, is shown instead.
    fn show_in_new_tab(&mut self, page: Page, cx: &mut Context<Self>) {
        if let Page::Note { path, .. } = &page
            && let Some(index) = self.tab_with_note(path)
        {
            self.activate_tab(index, cx);
            return;
        }
        self.push_tab(page, cx);
    }

    /// Close the tabs `close` names. Closing them all leaves one tab, on
    /// the wiki map.
    fn close_tabs(&mut self, close: tab_ops::Close, cx: &mut Context<Self>) {
        let Some(outcome) = tab_ops::plan(self.tabs.len(), self.active_tab, close) else {
            return;
        };
        if outcome.active_closed && !self.can_leave() {
            cx.notify();
            return;
        }
        let mut slots: Vec<Option<Tab>> = std::mem::take(&mut self.tabs)
            .into_iter()
            .map(Some)
            .collect();
        self.tabs = outcome
            .keep
            .iter()
            .filter_map(|&index| slots.get_mut(index).and_then(Option::take))
            .collect();
        self.active_tab = outcome.active;
        if self.tabs.is_empty() {
            self.tabs.push(Tab::new(Page::Message(String::new())));
            self.active_tab = 0;
            self.load_tab();
            self.open_note(WIKI_MAP.into(), false, cx);
        } else if outcome.active_closed && self.load_tab() {
            self.reload_note(cx);
        }
        cx.notify();
    }

    fn next_tab(&mut self, cx: &mut Context<Self>) {
        self.activate_tab((self.active_tab + 1) % self.tabs.len(), cx);
    }

    fn toggle_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_theme_menu(false, window, cx);
        self.palette_open = !self.palette_open;
        self.palette_selected = 0;
        if self.palette_open {
            self.palette_input.update(cx, |input, cx| {
                input.set_value("", window, cx);
                input.focus(window, cx);
            });
        } else {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// Hide the sidebar or the details pane, or show it again, and remember
    /// the choice.
    fn toggle_pane(&mut self, pane: Pane, cx: &mut Context<Self>) {
        let open = match pane {
            Pane::Sidebar => &mut self.sidebar_open,
            Pane::Details => &mut self.details_open,
        };
        *open = !*open;
        panes::store(pane, *open);
        cx.notify();
    }

    /// The width the sidebar and the details pane take of this frame, in
    /// pixels.
    fn side_width(&self) -> f32 {
        SIDEBAR_WIDTH * self.sidebar_shown + DETAILS_WIDTH * self.details_shown
    }

    /// Entries the palette lists for what is typed now.
    fn palette_matches(&self, cx: &App) -> Vec<palette::Entry> {
        let mut entries = palette::actions();
        // With tabs turned off there is no tab to open or close.
        if !tab_prefs::tabs(cx) {
            entries.retain(|entry| !matches!(entry.command, Command::NewTab | Command::CloseTab));
        }
        let lost = self.connection.lost() == Some(connection::Lost::MidSession);
        if (self.backend.is_none() && self.busy.is_none()) || lost {
            entries.insert(
                0,
                palette::Entry::new("Reconnect to the backend", "Command", Command::Reconnect),
            );
        }
        // Only an installed copy can start with Windows; the entry says
        // what choosing it does.
        if let Some(on) = autostart::enabled() {
            entries.push(palette::Entry::new(
                if on {
                    "Start with Windows: turn off"
                } else {
                    "Start with Windows: turn on"
                },
                "Setting",
                Command::Autostart(!on),
            ));
        }
        // Judged by the open project's registered folder; a parent entry,
        // or one inside the folder, is changed in Settings, so then neither
        // is offered.
        if let Some(repo) = &self.repo {
            entries.extend(palette::agents_entry(
                self.kept.get(&repo.id).unwrap_or(&live::OPEN),
            ));
        }
        if let Some(release) = self.update.available() {
            entries.insert(
                0,
                palette::Entry::new(
                    // "Update" in the label: it is what someone types.
                    format!("Update CodeWiki to {} and restart", release.version),
                    "Command",
                    Command::InstallUpdate,
                ),
            );
        }
        for note in &self.notes {
            let label = match note.title.as_str() {
                WIKI_MAP => "Wiki map".to_string(),
                "_index" => {
                    let folder = note.path.rsplit('/').nth(1).unwrap_or("Vault");
                    format!("{} overview", zone_label(folder))
                }
                title => title.to_string(),
            };
            entries.push(palette::Entry::new(
                label,
                "Note",
                Command::Note(note.path.clone()),
            ));
        }
        for theme in themes::entries(cx) {
            entries.push(palette::Entry::new(
                format!("Theme: {}", theme.name),
                "Theme",
                Command::Theme(theme.name.to_string()),
            ));
        }
        if self.repos.len() > 1 {
            for repo in &self.repos {
                entries.push(palette::Entry::new(
                    format!("Switch to {}", repo.name),
                    "Repository",
                    Command::Repo(repo.id.clone()),
                ));
            }
        }
        let query = self.palette_input.read(cx).value().to_string();
        palette::filter(&entries, &query, PALETTE_ROWS)
    }

    fn run_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let entries = self.palette_matches(cx);
        let index = self.palette_selected.min(entries.len().saturating_sub(1));
        if let Some(entry) = entries.into_iter().nth(index) {
            self.run_command(entry.command, window, cx);
        }
    }

    fn run_command(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette_open {
            self.toggle_palette(window, cx);
        }
        match command {
            Command::Home => self.open_home(cx),
            Command::Note(path) => self.open_note_for_user(path, false, cx),
            Command::Theme(name) => self.select_theme(&name, cx),
            Command::Repo(id) => self.open_repo(&id, cx),
            Command::Search(query) => self.run_search(query, cx),
            Command::Sync => self.sync(cx),
            Command::Review => self.open_review(cx),
            Command::Graph => self.open_graph(cx),
            Command::Hotspots => self.open_hotspots(cx),
            Command::Decisions => {
                self.open_report("Decisions", "decisions", pages::decisions_page, cx)
            }
            Command::DeadCode => {
                self.open_report("Dead code", "dead-code", pages::dead_code_page, cx)
            }
            Command::Health => self.open_report("Code health", "health", pages::health_page, cx),
            Command::Drift => {
                self.open_report("Documentation drift", "doc-drift", pages::drift_page, cx)
            }
            Command::Tests => self.open_report("Tests", "tests", pages::tests_page, cx),
            Command::Coverage => self.open_coverage(cx),
            Command::Security => self.open_report("Security", "security", pages::security_page, cx),
            Command::Refactor => {
                self.open_report("Refactoring plan", "refactor", pages::refactor_page, cx)
            }
            Command::Workspace => {
                self.open_global("Workspace", "/v1/workspace", pages::workspace_page, cx)
            }
            Command::Contracts => self.open_global(
                "API contracts",
                "/v1/workspace/contracts",
                pages::contracts_page,
                cx,
            ),
            Command::Waiting => self.open_waiting(cx),
            Command::Ownership => {
                self.open_report("Ownership", "history", pages::ownership_page, cx)
            }
            Command::Coupling => {
                self.open_report("Change coupling", "history", pages::coupling_page, cx)
            }
            Command::Themes => self.open_theme_menu(window, cx),
            Command::Settings(category) => self.open_settings(category, cx),
            Command::Motion(pref) => {
                motion::set(pref, cx);
                cx.notify();
            }
            Command::ZoomIn => zoom::step_by(1, cx),
            Command::ZoomOut => zoom::step_by(-1, cx),
            Command::ZoomReset => zoom::reset(cx),
            Command::NewTab => self.new_tab(cx),
            Command::CloseTab => self.close_tabs(tab_ops::Close::One(self.active_tab), cx),
            Command::ToggleSidebar => self.toggle_pane(Pane::Sidebar, cx),
            Command::ToggleDetails => self.toggle_pane(Pane::Details, cx),
            Command::FilterNotes => self.focus_filter(cx),
            Command::FindInNote => self.open_find(window, cx),
            Command::CollapseFolders => self.collapse_folders(cx),
            Command::ExpandFolders => self.expand_folders(cx),
            Command::Reconnect => self.reconnect(cx),
            Command::OpenFolder => self.open_folder(cx),
            Command::OpenLogs => self.open_logs(cx),
            Command::CheckUpdates => {
                // The result shows on the settings page.
                self.open_settings(Some(settings::Category::Updates), cx);
                self.check_for_update(cx);
            }
            Command::InstallUpdate => self.install_update(cx),
            Command::Quit => {
                // The window is open, so a refusal shows where it stands.
                self.quit(cx);
            }
            Command::KeepAgentsOut => {
                if let Some(path) = self.repo.as_ref().map(|repo| repo.path.clone()) {
                    self.run_action(&Action::KeepAgentsOut(path), cx);
                }
            }
            Command::LetAgentsIn => {
                if let Some(path) = self.repo.as_ref().map(|repo| repo.path.clone()) {
                    self.run_action(&Action::LetAgentsIn(path), cx);
                }
            }
            // The page with the switch then shows what Windows has.
            Command::Autostart(on) => {
                self.run_action(&Action::Autostart(on), cx);
                self.open_settings(Some(settings::Category::Appearance), cx);
            }
        }
    }

    /// Fetch one analysis from the backend and show it as a generated page.
    fn open_report(
        &mut self,
        title: &'static str,
        route: &'static str,
        render: fn(&Value) -> Doc,
        cx: &mut Context<Self>,
    ) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        self.run(
            "Loading",
            cx,
            move |b| b.get(&format!("/v1/repos/{}/{route}", repo.id)),
            move |this, data, _| {
                this.set_page(
                    Page::Generated {
                        title: title.into(),
                        doc: Rc::new(render(&data)),
                    },
                    true,
                );
            },
        );
    }

    /// The coverage page. A repository with no report is a state, not a
    /// failure: the backend answers 404, and the page says how to add one.
    fn open_coverage(&mut self, cx: &mut Context<Self>) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        self.run(
            "Loading",
            cx,
            move |b| b.get_optional(&format!("/v1/repos/{}/coverage", repo.id)),
            |this, report, _| {
                let doc = match report {
                    Some(report) => pages::coverage_page(&report),
                    None => pages::no_coverage_page(),
                };
                this.set_page(
                    Page::Generated {
                        title: "Coverage".into(),
                        doc: Rc::new(doc),
                    },
                    true,
                );
            },
        );
    }

    /// Like [`Self::open_report`], for a route that spans every repository.
    fn open_global(
        &mut self,
        title: &'static str,
        route: &'static str,
        render: fn(&Value) -> Doc,
        cx: &mut Context<Self>,
    ) {
        self.run(
            "Loading",
            cx,
            move |b| b.get(route),
            move |this, data, _| {
                this.set_page(
                    Page::Generated {
                        title: title.into(),
                        doc: Rc::new(render(&data)),
                    },
                    true,
                );
            },
        );
    }

    /// The file of the note at the vault path `path` on this machine, when
    /// the repository is local.
    fn note_file(&self, path: &str) -> Option<std::path::PathBuf> {
        let file = std::path::Path::new(&self.repo.as_ref()?.path)
            .join(cw_core::VAULT_DIR)
            .join(path);
        file.is_file().then_some(file)
    }

    /// The scale the note's diagrams are drawn at now, as a store key.
    fn wanted_diagram_scale(&self) -> u32 {
        diagrams::scale_key(diagrams::drawing_scale(zoom::factor(), self.display_scale))
    }

    /// Build the viewer's Markdown for the current page. Nothing is drawn
    /// here: a diagram comes from the store, and one the store does not have
    /// yet leaves a line in its place until `draw_queued_diagrams` has it.
    fn prepare_page(&mut self) {
        self.diagrams.clear();
        self.diagram_sources.clear();
        let palette = self.palette;
        self.diagram_scale = self.wanted_diagram_scale();
        let scale = self.diagram_scale;
        let mut asked: Vec<String> = Vec::new();
        // The nonce is the page's, made in `show_page`: the same reader keeps
        // the parser it was given, so a new value here would leave the
        // app's fences as code.
        let nonce = self.fence_nonce.clone();
        self.rendered = match &self.page {
            Page::Note { text, .. } => {
                let diagrams = &mut self.diagrams;
                let sources = &mut self.diagram_sources;
                let store = &mut self.diagram_store;
                let asked = &mut asked;
                let headings: Vec<&str> = self
                    .figures
                    .iter()
                    .map(|(heading, _)| heading.as_str())
                    .collect();
                markdown::prepare_note_with(text, &headings, &nonce, |source| {
                    // A picture of another scale stands in while this one is
                    // drawn, so that the page does not jump.
                    asked.push(source.to_string());
                    match store.lookup(source, palette, scale) {
                        diagrams::Lookup::Ready(Some(picture))
                        | diagrams::Lookup::Pending(Some(picture)) => {
                            diagrams.push(picture);
                            sources.push(source.to_string());
                            markdown::Diagram::Image(diagrams.len() - 1)
                        }
                        diagrams::Lookup::Ready(None) => markdown::Diagram::Source,
                        diagrams::Lookup::Pending(None) => markdown::Diagram::Drawing,
                    }
                })
            }
            // Drawn from their own model, not from Markdown.
            Page::Message(_)
            | Page::Notice(_)
            | Page::Generated { .. }
            | Page::Review { .. }
            | Page::Graph
            | Page::Home
            | Page::Waiting
            | Page::Settings(_) => String::new(),
        };
        // The pictures at other scales go, except those that stand in for one
        // still being drawn.
        self.diagram_store.drop_other_scales(scale, &asked);
    }

    /// Let go of the viewer's pictures, its note picture and the sharper one:
    /// the store releases each once nothing else holds it.
    fn retire_viewer_pictures(&mut self) {
        if let Some(viewer) = self.diagram_viewer.take() {
            self.diagram_store.let_go(viewer.image);
        }
        if let Some((_, image)) = self.sharp_diagram.take() {
            self.diagram_store.let_go(image);
        }
    }

    /// Release what can be released, once the viewer's fade is over (so
    /// `viewer_shown` is false) its pictures too, and have what still waits
    /// released after the next frame. A block renderer of the text view that
    /// was drawn last holds the page's old pictures until this frame has
    /// replaced it.
    fn settle_diagrams(&mut self, viewer_shown: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !viewer_shown {
            self.retire_viewer_pictures();
        }
        self.release_dropped_diagrams(Some(window), cx);
        if self.diagram_store.has_waiting() && !self.release_scheduled {
            self.release_scheduled = true;
            let view = cx.entity().downgrade();
            window.on_next_frame(move |window, cx| {
                _ = view.update(cx, |this, cx| {
                    this.release_scheduled = false;
                    this.release_dropped_diagrams(Some(window), cx);
                });
            });
        }
    }

    /// Drop from GPUI's atlas the pictures the store let go of and neither
    /// the page nor the viewer holds: a painted picture keeps its texture, and
    /// its decoded copy (up to 64 MB), until told. `window` is the window
    /// that is being drawn, when there is one.
    fn release_dropped_diagrams(&mut self, mut window: Option<&mut Window>, cx: &mut App) {
        for image in self.diagram_store.take_released() {
            cx.drop_image(image, window.as_deref_mut());
        }
    }

    /// Draw the diagrams `prepare_page` found missing, off the UI thread, then
    /// show them. Drawing one takes seconds in a debug build, and the first of
    /// a session also reads every installed font.
    fn draw_queued_diagrams(&mut self, cx: &mut Context<Self>) {
        let jobs = self.diagram_store.take_queued();
        if jobs.is_empty() {
            return;
        }
        let renderer = cx.svg_renderer();
        cx.spawn(async move |this, cx| {
            let drawn = cx
                .background_executor()
                .spawn(async move {
                    jobs.into_iter()
                        .map(|(palette, source, scale)| {
                            let started = std::time::Instant::now();
                            // `Ok(None)`: not a diagram that can be drawn, for
                            // good. `Err`: a picture that would not decode,
                            // which may pass.
                            let picture = match cw_mermaid::render_png_drawn(
                                &source,
                                palette,
                                diagrams::key_scale(scale),
                            ) {
                                Err(_) => Ok(None),
                                Ok(drawn) => {
                                    // Decoded once, here: the view shows the
                                    // decoded picture, so that it can be
                                    // dropped from the atlas when let go.
                                    diagram_view::png_size(&drawn.png)
                                        .ok_or_else(|| "no PNG header".to_string())
                                        .and_then(|pixels| {
                                            let image =
                                                Image::from_bytes(ImageFormat::Png, drawn.png)
                                                    .to_image_data(renderer.clone())
                                                    .map_err(|e| e.to_string())?;
                                            Ok(Some(diagrams::Picture {
                                                image,
                                                pixels,
                                                asked: scale,
                                                scale: drawn.scale,
                                            }))
                                        })
                                }
                            };
                            log::debug!("diagram drawn in {} ms", started.elapsed().as_millis());
                            ((palette, source, scale), picture)
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            _ = this.update(cx, |this, cx| {
                for (key, picture) in drawn {
                    match picture {
                        Ok(picture) => this.diagram_store.store(key, picture),
                        Err(error) => {
                            // Never the diagram's text.
                            if this.diagram_store.fail(key) {
                                log::warn!("a diagram's picture would not decode: {error}");
                            }
                        }
                    }
                }
                // The page may have changed meanwhile; the store answers for
                // whichever page is shown now. The page's serial stays, so
                // its scroll position and selection do too.
                this.prepare_page();
                this.release_dropped_diagrams(None, cx);
                this.page_filled = Some(ready::Fill::Diagrams);
                cx.notify();
            });
        })
        .detach();
    }

    fn go_back(&mut self, cx: &mut Context<Self>) {
        // The settings fill the window: with no page before them (the app
        // was started on them) Back must still lead somewhere.
        if self.history.is_empty() && self.on_settings_page() {
            self.leave_settings(cx);
            return;
        }
        if self.history.is_empty() || !self.can_leave() {
            cx.notify();
            return;
        }
        if let Some(page) = self.history.pop() {
            self.page = page;
            self.show_page();
            cx.notify();
        }
    }

    fn open_note(&mut self, path_or_name: String, remember: bool, cx: &mut Context<Self>) {
        self.open_note_as(path_or_name, Place::Here { remember }, false, cx);
    }

    /// Open a note the user asked for: in a tab of its own when the setting
    /// or the click (`new_tab`) says so, else in the tab that shows. A note
    /// that a tab already shows switches to that tab.
    fn open_note_for_user(&mut self, path_or_name: String, new_tab: bool, cx: &mut Context<Self>) {
        let wanted = tab_prefs::tabs(cx)
            && (new_tab || tab_prefs::new_tab(cx))
            // A tab with nothing to keep takes the note itself.
            && !matches!(self.page, Page::Message(_) | Page::Notice(_));
        if !wanted {
            self.open_note(path_or_name, true, cx);
        } else if let Some(index) = self.tab_with_note(&path_or_name) {
            self.activate_tab(index, cx);
        } else {
            self.open_note_as(path_or_name, Place::NewTab, false, cx);
        }
    }

    /// Switch the note on the page between the whole note and the view a
    /// coding agent gets. It is the same page, so Back does not lead to the
    /// other view.
    fn toggle_agent_view(&mut self, cx: &mut Context<Self>) {
        let Page::Note { path, agent, .. } = &self.page else {
            return;
        };
        let (path, agent) = (path.clone(), *agent);
        self.open_note_as(path, Place::Here { remember: false }, !agent, cx);
    }

    /// Open a note: whole, or with `agent` as a coding agent reads it.
    fn open_note_as(
        &mut self,
        path_or_name: String,
        place: Place,
        agent: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        let view = if agent { "&view=agent" } else { "" };
        self.run(
            "Opening note",
            cx,
            move |b| {
                b.get(&format!(
                    "/v1/repos/{}/note?path={}{view}",
                    repo.id,
                    encode(&path_or_name)
                ))
            },
            move |this, content, cx| {
                // A picture that does not pass the library's check is not
                // drawn; the note reads without it.
                let figures: Vec<(String, openui_lang::Node)> = content["pictures"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|picture| {
                        let source = picture["source"].as_str()?;
                        if !cw_illustrate::review(source).is_empty() {
                            return None;
                        }
                        let root = cw_illustrate::check(source).root?;
                        Some((picture["section"].as_str()?.to_string(), root))
                    })
                    .collect();
                let info = &content["info"];
                let page = Page::Note {
                    path: info["path"].as_str().unwrap_or("").to_string(),
                    text: content["text"].as_str().unwrap_or("").to_string(),
                    sources: info["sources"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|s| s.as_str().map(str::to_string))
                        .collect(),
                    state: info["state"].as_str().unwrap_or("").to_string(),
                    figures,
                    explanation: info["explanation"].as_str().unwrap_or("").to_string(),
                    explained_by: info["explained_by"].as_str().unwrap_or("").to_string(),
                    behind: info["behind"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|reason| reason.as_str().map(str::to_string))
                        .collect(),
                    agent,
                    left_out: content["left_out"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|heading| heading.as_str().map(str::to_string))
                        .collect(),
                };
                match place {
                    Place::Here { remember } => this.set_page(page, remember),
                    Place::NewTab => this.show_in_new_tab(page, cx),
                }
            },
        );
    }

    fn open_symbol(&mut self, name: String, cx: &mut Context<Self>) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        self.run(
            "Loading symbol",
            cx,
            move |b| {
                b.get(&format!(
                    "/v1/repos/{}/symbol?name={}",
                    repo.id,
                    encode(&name)
                ))
            },
            |this, detail, _| {
                let title = detail["symbol"]["name"]
                    .as_str()
                    .unwrap_or("Symbol")
                    .to_string();
                this.set_page(
                    Page::Generated {
                        title,
                        doc: Rc::new(live::symbol_page(&detail)),
                    },
                    true,
                );
            },
        );
    }

    /// Open the theme menu under the toolbar's theme button, with the theme
    /// in use highlighted, or close it when it is open.
    fn open_theme_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.theme_menu_open {
            self.close_theme_menu(true, window, cx);
            return;
        }
        if self.palette_open {
            self.toggle_palette(window, cx);
        }
        self.close_recent_menu(false, window, cx);
        let active = cx.theme().theme_name().clone();
        self.theme_menu_highlight = themes::entries(cx)
            .iter()
            .position(|entry| entry.name == active)
            .unwrap_or(0);
        self.theme_menu_open = true;
        window.focus(&self.theme_menu_focus, cx);
        cx.notify();
    }

    /// Open the toolbar's Open recent menu, or close it when it is open.
    fn open_recent_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.recent_menu_open {
            self.close_recent_menu(true, window, cx);
            return;
        }
        if self.palette_open {
            self.toggle_palette(window, cx);
        }
        self.close_theme_menu(false, window, cx);
        self.recent_menu_highlight = 0;
        self.recent_menu_open = true;
        window.focus(&self.recent_menu_focus, cx);
        cx.notify();
    }

    /// Close the Open recent menu. `restore_focus` is false when the focus
    /// has already gone where it should be.
    fn close_recent_menu(
        &mut self,
        restore_focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.recent_menu_open {
            return;
        }
        self.recent_menu_open = false;
        if restore_focus {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// The projects the Open recent menu lists, by id and label.
    fn recent_menu_rows(&self) -> Vec<(String, String)> {
        recent_menu_entries(
            &self.recent,
            &self.repos,
            self.repo.as_ref().map(|repo| repo.id.as_str()),
        )
    }

    /// Close the theme menu. `restore_focus` is false when the focus has
    /// already gone where it should be.
    fn close_theme_menu(
        &mut self,
        restore_focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.theme_menu_open {
            return;
        }
        self.theme_menu_open = false;
        if restore_focus {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// The rows of the menu a right-click on `target` opens, each with what
    /// it does and its icon.
    fn context_items(
        &self,
        target: &MenuTarget,
        cx: &App,
    ) -> Vec<(ContextCommand, &'static str, icons::Glyph)> {
        let mut items = Vec::new();
        match target {
            MenuTarget::Tab(index) => {
                items.extend(
                    tab_ops::offered(self.tabs.len(), *index)
                        .into_iter()
                        .map(|close| (ContextCommand::Close(close), close.label(), icons::CLOSE)),
                );
                if let Some(Page::Note { path, .. }) = self.tab_page(*index) {
                    items.push((
                        ContextCommand::Reveal(path.clone()),
                        "Reveal in sidebar",
                        icons::SIDEBAR,
                    ));
                    if self.note_file(path).is_some() {
                        items.push((
                            ContextCommand::CopyPath(path.clone()),
                            "Copy note path",
                            icons::COPY,
                        ));
                    }
                }
            }
            MenuTarget::Note(path) => {
                if tab_prefs::tabs(cx) {
                    items.push((
                        ContextCommand::OpenInNewTab(path.clone()),
                        "Open in new tab",
                        icons::EXTERNAL,
                    ));
                }
                if self.note_file(path).is_some() {
                    items.push((
                        ContextCommand::CopyPath(path.clone()),
                        "Copy note path",
                        icons::COPY,
                    ));
                }
            }
        }
        items
    }

    /// Open the menu of a tab or of a sidebar note at the pointer. A target
    /// with nothing to offer opens none.
    fn open_context_menu(
        &mut self,
        target: MenuTarget,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_theme_menu(false, window, cx);
        if self.palette_open {
            self.toggle_palette(window, cx);
        }
        if self.context_items(&target, cx).is_empty() {
            self.close_context_menu(true, window, cx);
            return;
        }
        self.context_menu = Some(ContextMenu {
            target,
            at,
            highlight: 0,
        });
        window.focus(&self.context_menu_focus, cx);
        cx.notify();
    }

    /// Close the right-click menu. `restore_focus` is false when the focus
    /// has already gone where it should be.
    fn close_context_menu(
        &mut self,
        restore_focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.context_menu.take().is_none() {
            return;
        }
        if restore_focus {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    fn run_context_command(
        &mut self,
        command: ContextCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_context_menu(true, window, cx);
        match command {
            ContextCommand::Close(close) => self.close_tabs(close, cx),
            ContextCommand::OpenInNewTab(path) => self.open_note_for_user(path, true, cx),
            ContextCommand::Reveal(path) => self.reveal_note(path, window, cx),
            ContextCommand::CopyPath(path) => {
                if let Some(file) = self.note_file(&path) {
                    let file = file.to_string_lossy();
                    let file = file.strip_prefix(r"\\?\").unwrap_or(&file);
                    cx.write_to_clipboard(ClipboardItem::new_string(file.to_string()));
                }
            }
        }
    }

    /// A press of the right or the middle button on the sidebar's row of
    /// the note at `path`: its menu, or the note in a new tab.
    fn note_secondary(
        &mut self,
        path: String,
        button: MouseButton,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match button {
            MouseButton::Right => self.open_context_menu(MenuTarget::Note(path), at, window, cx),
            MouseButton::Middle if tab_prefs::tabs(cx) => self.open_note_for_user(path, true, cx),
            _ => {}
        }
    }

    /// A press of the right or the middle button on the tab at `index`: its
    /// menu, or the tab closed.
    fn tab_secondary(
        &mut self,
        index: usize,
        button: MouseButton,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match button {
            MouseButton::Right => self.open_context_menu(MenuTarget::Tab(index), at, window, cx),
            MouseButton::Middle => self.close_tabs(tab_ops::Close::One(index), cx),
            _ => {}
        }
    }

    /// Show the note at `path` in the sidebar: open the sidebar and the
    /// note's folder, and scroll the list to it. A filter that holds text
    /// is emptied first, since it may hide the note.
    fn reveal_note(&mut self, path: String, window: &mut Window, cx: &mut Context<Self>) {
        if !self.sidebar_open {
            self.toggle_pane(Pane::Sidebar, cx);
        }
        if !self.sidebar_filter.read(cx).value().is_empty() {
            self.clear_filter(window, cx);
        }
        if self.folders.reveal(&path) {
            self.save_folders();
        }
        self.reveal = Some(Reveal {
            path,
            row: list::Placed::default(),
            until: std::time::Instant::now() + REVEAL_FOLLOW + mui::motion::scaled(REVEAL_FOLLOW),
        });
        cx.notify();
    }

    /// Scroll the sidebar to the row being revealed, in the next frame,
    /// once the row has been drawn; and again in each frame while its folder
    /// opens, which moves it.
    fn follow_reveal(&mut self, window: &mut Window) {
        let Some(reveal) = &self.reveal else {
            return;
        };
        if std::time::Instant::now() > reveal.until {
            self.reveal = None;
            return;
        }
        let (row, handle) = (reveal.row.clone(), self.sidebar_scroll.clone());
        window.on_next_frame(move |window, _| {
            if let Some(row) = row.get() {
                handle.set_offset(list::offset_to_show(handle.offset(), handle.bounds(), row));
            }
            // Nothing else asks for this frame: without it GPUI would skip
            // it, and the list would show its old place.
            window.refresh();
        });
    }

    /// The open right-click menu.
    fn context_menu_view(&self, cx: &mut Context<Self>) -> Option<Menu> {
        let menu = self.context_menu.as_ref()?;
        let items = self.context_items(&menu.target, cx);
        let anchor = Bounds::new(menu.at, size(px(0.), px(0.)));
        let rows: Vec<MenuItem> = items
            .iter()
            .map(|(_, label, icon)| MenuItem::new(*label).icon(*icon))
            .collect();
        let commands: Vec<ContextCommand> =
            items.into_iter().map(|(command, _, _)| command).collect();
        let (select, highlight, close) = (
            cx.entity().downgrade(),
            cx.entity().downgrade(),
            cx.entity().downgrade(),
        );
        Some(
            Menu::new("context-menu", anchor, &self.context_menu_focus)
                .width(CONTEXT_MENU_WIDTH)
                .align(mui::menu::Align::Start)
                .highlighted(menu.highlight)
                .section(MenuSection::plain().items(rows))
                .on_select(move |index, window, cx| {
                    if let Some(command) = commands.get(index).cloned() {
                        _ = select
                            .update(cx, |this, cx| this.run_context_command(command, window, cx));
                    }
                })
                .on_highlight(move |index, _, cx| {
                    _ = highlight.update(cx, |this, cx| {
                        if let Some(menu) = this.context_menu.as_mut() {
                            menu.highlight = index;
                            cx.notify();
                        }
                    });
                })
                .on_close(move |window, cx| {
                    _ = close.update(cx, |this, cx| this.close_context_menu(true, window, cx));
                }),
        )
    }

    /// Apply a theme and remember it. An open theme menu stays open, so that
    /// several can be tried in a row.
    fn select_theme(&mut self, name: &str, cx: &mut Context<Self>) {
        themes::select(name, cx);
        cx.notify();
    }

    /// Live page for a source file: risk, ownership, blast radius, symbols.
    fn open_file(&mut self, path: String, cx: &mut Context<Self>) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        let title = path.rsplit('/').next().unwrap_or(&path).to_string();
        self.run(
            "Loading file",
            cx,
            move |b| {
                let base = format!("/v1/repos/{}", repo.id);
                let target = encode(&path);
                Ok((
                    b.get(&format!("{base}/context?target={target}"))?,
                    b.get(&format!("{base}/risk?path={target}"))?,
                    b.get(&format!("{base}/blast-radius?path={target}"))?,
                ))
            },
            move |this, (context, risk, radius), _| {
                this.set_page(
                    Page::Generated {
                        title,
                        doc: Rc::new(live::file_page(&context, &risk, &radius)),
                    },
                    true,
                );
            },
        );
    }

    fn open_hotspots(&mut self, cx: &mut Context<Self>) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        self.run(
            "Loading hotspots",
            cx,
            move |b| b.get(&format!("/v1/repos/{}/hotspots?limit=40", repo.id)),
            |this, rows, _| {
                this.set_page(
                    Page::Generated {
                        title: "Hotspots".into(),
                        doc: Rc::new(live::hotspots_page(&rows)),
                    },
                    true,
                );
            },
        );
    }

    /// Look up the search field's `text` once typing pauses, and list its
    /// hits under the field. Each change replaces the lookup before it, so
    /// only the latest text's hits are shown. The lookup is quiet: it sets no
    /// busy line and no error, and a failed one only closes the list.
    fn suggest(&mut self, text: String, cx: &mut Context<Self>) {
        let query = text.trim().to_string();
        let (Some(repo), Some(backend)) = (self.repo.clone(), self.backend.clone()) else {
            return;
        };
        if query.is_empty() || self.update.installing() {
            self.suggestions.clear();
            cx.notify();
            return;
        }
        self.suggestions.typed();
        cx.notify();
        self.suggestions.task = Some(cx.spawn(async move |this, cx| {
            let executor = cx.background_executor().clone();
            executor.timer(suggest::PAUSE).await;
            let path = format!(
                "/v1/repos/{}/search?q={}&limit={}&mode=text",
                repo.id,
                encode(&query),
                suggest::LIMIT
            );
            let answer = executor.spawn(async move { backend.get(&path) }).await;
            _ = this.update(cx, |this, cx| {
                if this.search.read(cx).value().trim() != query {
                    return;
                }
                match answer {
                    Ok(hits) => this.suggestions.show(&query, &hits),
                    Err(message) => {
                        // Never what was typed: a log holds no query.
                        log::debug!("no suggestions: {message}");
                        this.suggestions.close();
                    }
                }
                cx.notify();
            });
        }));
    }

    /// Open the suggestion at `index`, as the list counts its rows.
    fn choose_suggestion(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(action) = self.suggestions.target(index).map(|hit| hit.action.clone()) else {
            return;
        };
        self.suggestions.close();
        self.run_action(&action, cx);
        cx.notify();
    }

    /// The ids of the projects Home's list holds for `text`, among those it
    /// lists ([`listed`]), in the order it shows them.
    fn home_matches(&self, text: &str) -> Vec<String> {
        let current = self.repo.as_ref().map(|repo| repo.id.as_str());
        let projects = listed(&self.repos, &self.repos, &self.kept, current);
        live::home_matches(&projects, &self.recent, text)
            .into_iter()
            .map(|project| project.id.to_string())
            .collect()
    }

    /// The text of Home's search changed: the list shows what it matches,
    /// with the first match highlighted. The page is drawn again, from the
    /// field's text, by the notify.
    fn filter_recent(&mut self, cx: &mut Context<Self>) {
        self.home_highlight = 0;
        cx.notify();
    }

    /// A key typed in Home's search: Up and Down move the highlight through
    /// the filtered list, and Escape empties the field. Whether the key was
    /// used.
    fn home_search_key(
        &mut self,
        key: doc_view::SearchKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        use doc_view::SearchKey;
        let text = self.home_search.read(cx).value().to_string();
        match key {
            SearchKey::Down | SearchKey::Up if !text.trim().is_empty() => {
                let last = self.home_matches(&text).len().saturating_sub(1);
                self.home_highlight = if key == SearchKey::Down {
                    (self.home_highlight + 1).min(last)
                } else {
                    self.home_highlight.saturating_sub(1)
                };
            }
            SearchKey::Escape if !text.is_empty() => {
                self.home_search
                    .update(cx, |input, cx| input.set_value("", window, cx));
                self.home_highlight = 0;
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    /// Open the project Home's list highlights for `text`, if it holds any.
    fn open_highlighted_recent(&mut self, text: &str, cx: &mut Context<Self>) {
        let ids = self.home_matches(text);
        let Some(id) = ids.get(self.home_highlight.min(ids.len().saturating_sub(1))) else {
            return;
        };
        self.run_action(&Action::OpenRepo(id.clone()), cx);
        cx.notify();
    }

    fn run_search(&mut self, query: String, cx: &mut Context<Self>) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        if query.trim().is_empty() {
            return;
        }
        let shown = query.clone();
        self.run(
            "Searching",
            cx,
            move |b| {
                b.get(&format!(
                    "/v1/repos/{}/search?q={}&limit=40",
                    repo.id,
                    encode(&query)
                ))
            },
            move |this, hits, _| {
                this.set_page(
                    Page::Generated {
                        title: format!("Search: {shown}"),
                        doc: Rc::new(live::search_page(&shown, &hits)),
                    },
                    true,
                );
            },
        );
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        self.run(
            SYNCING,
            cx,
            move |b| b.post(&format!("/v1/repos/{}/update", repo.id), &json!({})),
            |this, report, cx| {
                this.set_page(
                    Page::Generated {
                        title: "Sync".into(),
                        doc: Rc::new(live::sync_page(&report)),
                    },
                    true,
                );
                this.refresh(Landing::Stay, cx);
            },
        );
        // What the sync proposes is the app's own doing, not news.
        self.review.own_work = true;
    }

    /// Follow a link clicked in a note.
    fn follow_link(&mut self, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(target) = url.strip_prefix(NOTE_SCHEME) {
            let new_tab = window.modifiers().control;
            self.run_action_with(&Action::Note(markdown::decode(target)), new_tab, cx);
        } else if url.starts_with("https://") || url.starts_with("http://") {
            cx.open_url(url);
        }
    }

    /// Open a diagram of the page in the viewer, fitted into the window. A
    /// note narrows a wide diagram to its column; here it can be enlarged.
    fn open_diagram(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(picture), Some(source)) = (
            self.diagrams.get(index).cloned(),
            self.diagram_sources.get(index).cloned(),
        ) else {
            return;
        };
        let pixels = picture.pixels;
        self.close_theme_menu(false, window, cx);
        if self.palette_open {
            self.toggle_palette(window, cx);
        }
        let key = (self.palette, source, picture.asked);
        self.diagram_viewer = Some(DiagramViewer {
            key: key.clone(),
            image: picture.image,
            size: diagram_view::units(pixels, picture.scale),
            camera: None,
            drag_last: None,
        });
        self.diagram_open = true;
        // The stage is measured anew: the window may have another size than
        // when a diagram was last open.
        self.diagram_bounds.set([0.0; 4]);
        window.focus(&self.diagram_focus, cx);
        self.sharpen_diagram(key, diagram_view::sharp_scale(picture.scale), cx);
        cx.notify();
    }

    /// Close the diagram viewer. The focus goes back to the app in the next
    /// frame (`render`), since not every way here has the window.
    fn close_diagram(&mut self, cx: &mut Context<Self>) {
        if self.diagram_open {
            self.diagram_open = false;
            cx.notify();
        }
    }

    /// Draw the viewer's diagram again with more pixels, off the UI thread,
    /// at `scale` pixels per unit, and show that once it is there. The note's
    /// picture has the pixels its zoom needs, which blur as soon as the viewer
    /// enlarges it.
    fn sharpen_diagram(&mut self, key: diagrams::Key, scale: f32, cx: &mut Context<Self>) {
        if self
            .sharp_diagram
            .as_ref()
            .is_some_and(|(have, _)| *have == key)
        {
            return;
        }
        let renderer = cx.svg_renderer();
        cx.spawn(async move |this, cx| {
            let (palette, source, _) = key.clone();
            let image = cx
                .background_executor()
                .spawn(async move {
                    let png = cw_mermaid::render_png_scaled(&source, palette, scale).ok()?;
                    Image::from_bytes(ImageFormat::Png, png)
                        .to_image_data(renderer)
                        .ok()
                })
                .await;
            _ = this.update(cx, |this, cx| {
                // Only for the diagram the viewer still shows: another was
                // opened meanwhile, or none is open any more.
                let wanted =
                    this.diagram_open && this.diagram_viewer.as_ref().is_some_and(|v| v.key == key);
                if let (true, Some(image)) = (wanted, image) {
                    if let Some((_, old)) = this.sharp_diagram.replace((key, image)) {
                        // GPUI keeps the texture until it is told.
                        cx.drop_image(old, None);
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Change the viewer's camera, when the stage has been measured, and keep
    /// the diagram in view. `change` receives the camera, the diagram's size
    /// and the stage's.
    fn move_diagram(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut graph::Camera, (f32, f32), (f32, f32)),
    ) {
        let [_, _, width, height] = self.diagram_bounds.get();
        let Some(viewer) = self.diagram_viewer.as_mut() else {
            return;
        };
        if let Some(camera) = viewer.camera.as_mut() {
            change(camera, viewer.size, (width, height));
            diagram_view::clamp(camera, viewer.size, (width, height));
            cx.notify();
        }
    }

    /// Zoom the viewer's diagram by `factor` about the middle of the stage.
    fn zoom_diagram(&mut self, factor: f32, cx: &mut Context<Self>) {
        self.move_diagram(cx, |camera, _, stage| {
            diagram_view::zoom_by(camera, stage.0 / 2.0, stage.1 / 2.0, factor, stage)
        });
    }

    /// Do what a link, row or button of a generated page asks for.
    fn run_action(&mut self, action: &Action, cx: &mut Context<Self>) {
        self.run_action_with(action, false, cx);
    }

    /// Do what a link, row or button asks for; a note goes to a tab of its
    /// own when `new_tab`, as on a Ctrl+click.
    fn run_action_with(&mut self, action: &Action, new_tab: bool, cx: &mut Context<Self>) {
        match action {
            Action::Note(target) => self.open_note_for_user(target.clone(), new_tab, cx),
            Action::Symbol(qualified) => self.open_symbol(qualified.clone(), cx),
            Action::File(path) => self.open_file(path.clone(), cx),
            Action::Motion(pref) => {
                motion::set(*pref, cx);
                cx.notify();
            }
            Action::Zoom(percent) => zoom::set(*percent, cx),
            Action::Reconnect => self.reconnect(cx),
            Action::OpenFolder => self.open_folder(cx),
            Action::CheckUpdates => self.check_for_update(cx),
            Action::InstallUpdate => self.install_update(cx),
            Action::AutoUpdate(on) => {
                update::set_auto_check(*on);
                cx.notify();
            }
            Action::Autostart(on) => {
                match autostart::set(*on) {
                    Ok(()) => log::info!("start with Windows: {}", if *on { "on" } else { "off" }),
                    Err(e) => {
                        log::warn!("start with Windows: {e}");
                        self.error = Some(e);
                    }
                }
                // The page reads the setting back from where Windows keeps
                // it, each time it is drawn.
                cx.notify();
            }
            Action::OpenLast(on) => {
                startup::set_open_last(*on);
                log::info!(
                    "open the last repository at start: {}",
                    if *on { "on" } else { "off" }
                );
                cx.notify();
            }
            Action::RememberFolders(on) => {
                sidebar_tree::set_remember(*on);
                log::info!(
                    "remember the sidebar's folders: {}",
                    if *on { "on" } else { "off" }
                );
                // From now on: what is open now is what the next start shows.
                if *on {
                    self.save_folders();
                }
                cx.notify();
            }
            Action::Backdrop(on) => {
                backdrop::set_shown(*on, cx);
                log::info!("background graph: {}", if *on { "on" } else { "off" });
                cx.notify();
            }
            Action::TabsOn(on) => {
                tab_prefs::set_tabs(*on, cx);
                log::info!("tabs: {}", if *on { "on" } else { "off" });
                // One view is left: the tab that shows.
                if !*on {
                    self.close_tabs(tab_ops::Close::Others(self.active_tab), cx);
                }
                cx.notify();
            }
            Action::NotesInNewTab(on) => {
                tab_prefs::set_new_tab(*on, cx);
                log::info!(
                    "open notes in a new tab: {}",
                    if *on { "on" } else { "off" }
                );
                cx.notify();
            }
            Action::ErrorReports(on) => {
                match cw_telemetry::set_consent(*on) {
                    Ok(()) => log::info!("send error reports: {}", if *on { "on" } else { "off" }),
                    Err(e) => {
                        log::warn!("could not keep the choice of error reports: {e}");
                        self.error = Some(format!("Could not save the choice: {e}"));
                    }
                }
                cx.notify();
            }
            Action::OpenRepo(id) => self.open_repo(id, cx),
            Action::ForgetRepo(id) => self.forget_repo(id.clone(), cx),
            Action::Sync => self.sync(cx),
            Action::OpenReview(id) => self.open_review_of(id, cx),
            Action::OpenLogs => self.open_logs(cx),
            // The rest belong to the Settings page.
            other => {
                self.run_settings_action(other, cx);
            }
        }
    }

    /// Show the folder of the log files in Explorer, so that a user can
    /// attach `app.log` and `backend.log` to a bug report.
    fn open_logs(&self, cx: &mut Context<Self>) {
        let dir = cw_core::logs::dir();
        if let Err(e) = std::fs::create_dir_all(&dir) {
            log::warn!("could not create the logs folder {}: {e}", dir.display());
        }
        log::info!("opening the logs folder {}", dir.display());
        cx.open_with_system(&dir);
    }

    /// The open repository's notes as the sidebar lists them.
    fn sidebar_notes(&self) -> Vec<sidebar_tree::Note<'_>> {
        self.notes
            .iter()
            .map(|note| sidebar_tree::Note {
                path: &note.path,
                title: &note.title,
                label: match note.title.as_str() {
                    "_index" => "Overview".to_string(),
                    WIKI_MAP => "Wiki map".to_string(),
                    title => title.to_string(),
                },
            })
            .collect()
    }

    /// The sidebar's filter now holds `text`: list the notes it leaves for
    /// the keys, with the note at `keyed` highlighted when it is still
    /// left, else none.
    fn filter_notes(&mut self, text: &str, keyed: Option<&str>, cx: &mut Context<Self>) {
        if text.trim().is_empty() {
            self.sidebar_matches.clear();
        } else {
            let (targets, at): (Vec<live::HitTarget>, _) = {
                let notes = self.sidebar_notes();
                let (rows, at) = sidebar_tree::rows_left(&notes, text, keyed);
                let targets = rows
                    .into_iter()
                    .map(|note| live::HitTarget {
                        icon: icons::NOTE,
                        label: note.label.clone(),
                        detail: String::new(),
                        code: false,
                        action: Action::Note(note.path.to_string()),
                    })
                    .collect();
                (targets, at)
            };
            self.sidebar_matches
                .show_targets(text, vec![("Notes", targets)]);
            self.sidebar_matches.set_highlighted(at);
        }
        cx.notify();
    }

    /// Empty the sidebar's filter, which gives the tree back as it was, and
    /// hide its field. The focus goes to the app when the field had it, or
    /// it would be on a field that is not drawn.
    fn clear_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.filter_focused(window, cx) {
            window.focus(&self.focus, cx);
        }
        self.filter_shown = false;
        self.filter_focus_pending = false;
        self.sidebar_filter
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.filter_notes("", None, cx);
    }

    /// A mouse button went down outside the sidebar's header and the filter
    /// field while the field is shown. The left button folds the field when
    /// it is released, not now: folding moves the tree up, and a row that
    /// moved from under the pointer before the release would not be clicked.
    /// Another button folds it at once.
    fn filter_pressed_out(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.button == MouseButton::Left {
            self.filter_press_out = true;
        } else {
            self.fold_filter(window, cx);
        }
    }

    /// The left button was released outside the sidebar's header and the
    /// filter field: fold the field if the press began outside them too. A
    /// drag out of the field, which selects its text, leaves it shown.
    fn filter_released_out(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.filter_press_out) {
            self.fold_filter(window, cx);
        }
    }

    /// The sidebar's filter was left: a click outside the sidebar's header
    /// and the field, or the focus gone elsewhere. The field hides and the
    /// filter stays, which the search icon shows; the icon brings the field
    /// back with its text. The keys go back to the app, or they would reach
    /// a field that is not drawn: a control's press never moves the focus.
    fn fold_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.filter_press_out = false;
        if !self.filter_shown {
            return;
        }
        if self.filter_focused(window, cx) {
            window.focus(&self.focus, cx);
        }
        self.filter_shown = false;
        self.filter_focus_pending = false;
        cx.notify();
    }

    /// The search icon of the sidebar: show the filter and put the focus in
    /// it, or empty and hide it.
    fn toggle_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.filter_shown {
            self.clear_filter(window, cx);
        } else {
            self.show_filter();
        }
        cx.notify();
    }

    /// Show the sidebar's filter. The field is not drawn yet, so its input
    /// takes the focus in the next frame.
    fn show_filter(&mut self) {
        self.filter_press_out = false;
        self.filter_shown = true;
        self.filter_focus_pending = true;
    }

    /// Enter in the sidebar's filter: the note the keys highlight, or the
    /// first one matched by its name, or the first one left.
    fn open_filtered(&mut self, cx: &mut Context<Self>) {
        let chosen = match self.filter_highlight() {
            Some(path) => Some(path.to_string()),
            None => {
                let text = self.sidebar_filter.read(cx).value().to_string();
                let notes = self.sidebar_notes();
                let zones = sidebar_tree::layout(&notes, &text);
                sidebar_tree::first_match(&zones)
                    .filter(|_| !text.trim().is_empty())
                    .map(str::to_string)
            }
        };
        if let Some(path) = chosen {
            self.open_note_for_user(path, false, cx);
        }
    }

    /// The note the keys highlight in the sidebar's filtered list.
    fn filter_highlight(&self) -> Option<&str> {
        match self.sidebar_matches.chosen().map(|hit| &hit.action) {
            Some(Action::Note(path)) => Some(path),
            _ => None,
        }
    }

    /// Whether the sidebar's filter has the focus.
    fn filter_focused(&self, window: &Window, cx: &App) -> bool {
        self.sidebar_filter
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
    }

    /// Escape in the sidebar's filter: one press empties it, which gives the
    /// tree back as it was, hides the field and leaves it.
    fn filter_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.clear_filter(window, cx);
        cx.notify();
    }

    /// Show the sidebar, if it is hidden, and its filter, and put the focus
    /// in the filter.
    fn focus_filter(&mut self, cx: &mut Context<Self>) {
        if !self.sidebar_open {
            self.toggle_pane(Pane::Sidebar, cx);
        }
        self.show_filter();
        cx.notify();
    }

    /// Open the sidebar's folder `id` when it is closed, close it when it is
    /// open.
    fn toggle_folder(&mut self, id: &str, cx: &mut Context<Self>) {
        self.folders.toggle(id);
        self.save_folders();
        cx.notify();
    }

    /// Close every folder of the sidebar, that of the note on show too.
    fn collapse_folders(&mut self, cx: &mut Context<Self>) {
        if self.folders.collapse_all() {
            self.save_folders();
        }
        cx.notify();
    }

    /// Open every folder of the sidebar.
    fn expand_folders(&mut self, cx: &mut Context<Self>) {
        let ids = sidebar_tree::folder_ids(self.notes.iter().map(|note| note.path.as_str()));
        if self.folders.expand_all(ids.iter().map(String::as_str)) {
            self.save_folders();
        }
        cx.notify();
    }

    /// Keep which folders are open for the open repository, when the
    /// setting says to.
    fn save_folders(&self) {
        if let Some(repo) = &self.repo {
            sidebar_tree::store(&repo.id, &self.folders);
        }
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> Div {
        let current = match &self.page {
            Page::Note { path, .. } => path.as_str(),
            _ => "",
        };
        let notes = self.sidebar_notes();
        let filter = self.sidebar_filter.read(cx).value().to_string();
        let filtering = !filter.trim().is_empty();
        let keyed = self.filter_highlight();
        // The row whose menu is open is marked while it is.
        let menu_on = match self.context_menu.as_ref().map(|menu| &menu.target) {
            Some(MenuTarget::Note(path)) => path.as_str(),
            _ => "",
        };
        let reveal = self.reveal.as_ref();
        let item = |row: &sidebar_tree::Row, level: usize, cx: &mut Context<Self>| {
            let note = row.note;
            let path = note.path.to_string();
            let pressed = path.clone();
            let view = cx.entity().downgrade();
            let placed = reveal
                .filter(|reveal| reveal.path == note.path)
                .map(|reveal| reveal.row.clone());
            let icon = match note.title {
                "_index" => icons::OVERVIEW,
                WIKI_MAP => icons::MAP,
                _ => icons::NOTE,
            };
            ListItemButton::new(
                SharedString::from(format!("note:{}", note.path)),
                note.label.clone(),
            )
            .found(row.matched.clone())
            .icon(icon)
            .tint(icons::tint(icon, cx))
            .level(level)
            .selected(note.path == current)
            .highlighted((!menu_on.is_empty() && note.path == menu_on) || keyed == Some(note.path))
            .placed(placed)
            // Ctrl+click opens the note in a tab of its own.
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                this.open_note_for_user(path.clone(), event.modifiers().control, cx)
            }))
            .on_secondary(move |button, at, window, cx| {
                _ = view.update(cx, |this, cx| {
                    this.note_secondary(pressed.clone(), button, at, window, cx)
                });
            })
        };

        let mut list = v_flex().pb_2();
        let zones = sidebar_tree::layout(&notes, &filter);
        if filtering && zones.is_empty() {
            list = list.child(
                surfaces::text(Variant::Body2, "No notes match")
                    .px_4()
                    .py_3()
                    .text_color(cx.theme().muted_foreground),
            );
        }
        for zone in zones {
            let label = if zone.name.is_empty() {
                "Vault".to_string()
            } else {
                zone_label(zone.name)
            };
            list = list.child(list::subheader(label, cx));
            for folder in zone.folders {
                let Some(id) = folder.id else {
                    for row in &folder.rows {
                        list = list.child(item(row, 0, cx));
                    }
                    continue;
                };
                let rows: Vec<ListItemButton> =
                    folder.rows.iter().map(|r| item(r, 1, cx)).collect();
                let folder_row = ListFolder::new(
                    format!("folder:{id}"),
                    folder.name.to_string(),
                    icons::FOLDER,
                    icons::EXPAND,
                )
                .tint(icons::tint(icons::FOLDER, cx))
                .rows(rows);
                // While the filter holds text, every folder it leaves is
                // shown open, and the remembered set is left as it is.
                let folder_row =
                    folder_row.open(sidebar_tree::drawn_open(&self.folders, &id, filtering));
                list = list.child(if filtering {
                    folder_row.found(folder.matched)
                } else {
                    folder_row.on_toggle(
                        cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_folder(&id, cx)),
                    )
                });
            }
        }

        // A filter the hidden field still holds keeps the icon switched on,
        // and its tooltip says what the tree is filtered by.
        let filter_text = self.sidebar_filter.read(cx).value().to_string();
        let filter_tip = if !self.filter_shown && !filter_text.is_empty() {
            format!("Filter notes: {filter_text}")
        } else {
            "Filter notes".to_string()
        };
        let filter_on = self.filter_shown || !filter_text.is_empty();
        let reveal = self.filter_reveal;
        let theme = cx.theme();
        v_flex()
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .flex_shrink_0()
            .border_r_1()
            .border_color(glass::tinted_border(cx))
            .bg(self.glass.chrome(glass::tinted(theme.sidebar, cx)))
            .text_color(theme.sidebar_foreground)
            .child(
                // The header and the filter field: a click anywhere else
                // leaves the field. The icon is inside, so it still toggles.
                v_flex()
                    .when(self.filter_shown, |head| {
                        head.capture_any_mouse_down(cx.listener(
                            |this, _: &MouseDownEvent, _, _| this.filter_press_out = false,
                        ))
                        .on_mouse_down_out(cx.listener(
                            |this, event: &MouseDownEvent, window, cx| {
                                this.filter_pressed_out(event, window, cx)
                            },
                        ))
                        .on_mouse_up_out(
                            MouseButton::Left,
                            cx.listener(|this, _: &MouseUpEvent, window, cx| {
                                this.filter_released_out(window, cx)
                            }),
                        )
                    })
                    .child(
                        h_flex()
                            .pl_4()
                            .pr_2()
                            .py_3()
                            .gap_1()
                            .items_center()
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .child(div().font_bold().child(cw_core::APP_NAME))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .truncate()
                                            .child(
                                                self.repo
                                                    .as_ref()
                                                    .map(|r| r.name.clone())
                                                    .unwrap_or_default(),
                                            ),
                                    ),
                            )
                            .child(
                                IconButton::new("filter-notes", icons::SEARCH)
                                    .toggled(filter_on)
                                    .tooltip(filter_tip)
                                    .small()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.toggle_filter(window, cx)
                                    })),
                            )
                            .child(
                                IconButton::new("collapse-folders", icons::COLLAPSE_ALL)
                                    .tooltip("Collapse all folders")
                                    .small()
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.collapse_folders(cx)),
                                    ),
                            )
                            .child(
                                IconButton::new("expand-folders", icons::EXPAND_ALL)
                                    .tooltip("Expand all folders")
                                    .small()
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.expand_folders(cx)),
                                    ),
                            ),
                    )
                    // The field's row grows and fades in as it opens, and back
                    // as it hides, so the tree under it slides.
                    .when(reveal > 0.0, |head| {
                        head.child(
                            div()
                                .h(px(FILTER_ROW_HEIGHT * reveal))
                                .flex_shrink_0()
                                .overflow_hidden()
                                .opacity(reveal)
                                .child(
                                    div().px_3().pb(px(FILTER_ROW_GAP)).child(
                                        TextField::new("sidebar-filter", &self.sidebar_filter)
                                            .icon(icons::SEARCH),
                                    ),
                                ),
                        )
                    }),
            )
            // Scrolled through a handle of the view's own, so that a note can
            // be revealed in it (`reveal_note`).
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .child(
                        div()
                            .id("vault")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.sidebar_scroll)
                            .child(list),
                    )
                    .vertical_scrollbar(&self.sidebar_scroll),
            )
            // The way into the settings stays in view under the notes,
            // however long their list is.
            .child(glass::hairline(cx))
            .child(self.settings_entry(cx))
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> Div {
        let pending = self.pending_proposals.len();
        // From the toolbar's width in the last frame, which its content does
        // not change: it is as wide as the room it has.
        let fit = self
            .toolbar_anchor
            .get()
            .map_or(ToolbarFit::Full, |bounds| {
                toolbar_fit(
                    bounds.size.width / px(1.),
                    self.update.available().is_some(),
                )
            });
        let full = fit == ToolbarFit::Full;
        h_flex()
            .w_full()
            .gap_1()
            .p_2()
            .items_center()
            .border_b_1()
            .border_color(glass::tinted_border(cx))
            .bg(self.glass.chrome(glass::tinted(cx.theme().background, cx)))
            .child(
                IconButton::new("toggle-sidebar", icons::SIDEBAR)
                    .tooltip(if self.sidebar_open {
                        "Hide sidebar (Ctrl+B)"
                    } else {
                        "Show sidebar (Ctrl+B)"
                    })
                    .toggled(self.sidebar_open)
                    .small()
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_pane(Pane::Sidebar, cx))),
            )
            .child(
                IconButton::new("home", icons::HOME)
                    .tint(icons::tint(icons::HOME, cx))
                    .tooltip("Home")
                    .small()
                    .disabled(self.backend.is_none())
                    .on_click(cx.listener(|this, _, _, cx| this.open_home(cx))),
            )
            .child(
                IconButton::new("back", icons::BACK)
                    .tooltip("Back (Alt+Left)")
                    .small()
                    .disabled(self.history.is_empty())
                    .on_click(cx.listener(|this, _, _, cx| this.go_back(cx))),
            )
            .child({
                let view = cx.entity_id();
                let mut button = IconButton::new("open-recent", icons::HISTORY)
                    .small()
                    .toggled(self.recent_menu_open)
                    .disabled(self.backend.is_none())
                    .on_click(cx.listener(|this, _, window, cx| this.open_recent_menu(window, cx)));
                // The menu hangs under the button, where the tooltip would
                // lie over its first row while the pointer still rests there.
                if !self.recent_menu_open {
                    button = button.tooltip("Open recent");
                }
                self.recent_anchor.track(
                    button,
                    // An open menu follows its button when the window is resized.
                    move |_, cx| doc_view::notify_after_draw(view, cx),
                )
            })
            // Never narrower than its magnifier.
            .child(div().flex_1().min_w(px(44.)).px_1().child({
                let view = cx.entity_id();
                self.suggestions
                    .anchor
                    .track(
                        TextField::new("search", &self.search).icon(icons::SEARCH),
                        // The open list follows the field when the
                        // window is resized.
                        move |_, cx| doc_view::notify_after_draw(view, cx),
                    )
                    .w_full()
                    // A press on the field that already has the focus shows
                    // its list again, as in MUI.
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            let text = this.search.read(cx).value().to_string();
                            if !this.suggestions.is_open() && this.suggestions.reopen(&text) {
                                cx.notify();
                            }
                        }),
                    )
            }))
            .when_some(self.busy.clone(), |this, busy| {
                this.child(
                    div()
                        .px_1()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("{busy}…")),
                )
            })
            .when_some(
                match &self.page {
                    Page::Note { agent, .. } if self.editing.is_none() => Some(*agent),
                    _ => None,
                },
                |this, agent| {
                    let icon = if agent { icons::NOTE } else { icons::AGENT };
                    let label = if agent { "Whole note" } else { "Agent view" };
                    let tooltip = if agent {
                        "Show the whole note, with its pictures"
                    } else {
                        "Show the note as a coding agent reads it"
                    };
                    let click = cx.listener(|this, _, _, cx| this.toggle_agent_view(cx));
                    if full {
                        this.child(
                            Button::new("agent-view")
                                .icon(icon)
                                .label(label)
                                .tooltip(tooltip)
                                .small()
                                .on_click(click),
                        )
                    } else {
                        this.child(
                            IconButton::new("agent-view", icon)
                                .tooltip(format!("{label}: {tooltip}"))
                                .small()
                                .on_click(click),
                        )
                    }
                },
            )
            .when(
                matches!(self.page, Page::Note { agent: false, .. }) && self.editing.is_none(),
                |this| {
                    let click = cx.listener(|this, _, window, cx| this.start_edit(window, cx));
                    if full {
                        this.child(
                            Button::new("edit")
                                .icon(icons::EDIT)
                                .label("Edit")
                                .small()
                                .on_click(click),
                        )
                    } else {
                        this.child(
                            IconButton::new("edit", icons::EDIT)
                                .tooltip("Edit")
                                .small()
                                .on_click(click),
                        )
                    }
                },
            )
            .when_some(self.editing.as_ref().map(|e| e.dirty), |this, dirty| {
                this.child(
                    Button::new("save")
                        .icon(icons::SAVE)
                        .label("Save")
                        .small()
                        .contained()
                        .disabled(!dirty)
                        .on_click(cx.listener(|this, _, _, cx| this.save_edit(cx))),
                )
                .child(
                    Button::new("discard")
                        .icon(icons::CLOSE)
                        .label(if dirty { "Discard" } else { "Close editor" })
                        .small()
                        .on_click(cx.listener(|this, _, window, cx| this.discard_edit(window, cx))),
                )
            })
            .when_some(
                self.update.available().map(|r| r.version.to_string()),
                |this, version| {
                    this.child(
                        Button::new("update")
                            .icon(icons::UPDATE)
                            .label(if full {
                                format!("Update to {version}")
                            } else {
                                "Update".to_string()
                            })
                            .tooltip("Download it, install it and restart CodeWiki")
                            .small()
                            .contained()
                            .disabled(self.busy.is_some())
                            .on_click(cx.listener(|this, _, _, cx| this.install_update(cx))),
                    )
                },
            )
            .child({
                let click = cx.listener(|this, _, window, cx| this.toggle_palette(window, cx));
                if full {
                    Button::new("commands")
                        .icon(icons::COMMANDS)
                        .label("Ctrl+K")
                        .tooltip("Commands")
                        .small()
                        .text()
                        .on_click(click)
                        .into_any_element()
                } else {
                    IconButton::new("commands", icons::COMMANDS)
                        .tooltip("Commands (Ctrl+K)")
                        .small()
                        .on_click(click)
                        .into_any_element()
                }
            })
            .when(fit != ToolbarFit::Tight, |this| {
                this.child(
                    IconButton::new("graph", icons::GRAPH)
                        .tint(icons::tint(icons::GRAPH, cx))
                        .tooltip("Graph")
                        .small()
                        .on_click(cx.listener(|this, _, _, cx| this.open_graph(cx))),
                )
                .child(
                    IconButton::new("hotspots", icons::HOTSPOTS)
                        .tint(icons::tint(icons::HOTSPOTS, cx))
                        .tooltip("Hotspots")
                        .small()
                        .disabled(self.repo.is_none())
                        .on_click(cx.listener(|this, _, _, cx| this.open_hotspots(cx))),
                )
            })
            .child({
                let view = cx.entity_id();
                let mut button = IconButton::new("theme", icons::THEME)
                    .tint(icons::tint(icons::THEME, cx))
                    .small()
                    .on_click(cx.listener(|this, _, window, cx| this.open_theme_menu(window, cx)));
                // As for Open recent: no tooltip over the menu it opened.
                if !self.theme_menu_open {
                    button = button.tooltip(format!("Theme: {}", cx.theme().theme_name()));
                }
                self.theme_anchor.track(
                    button,
                    // An open menu follows its button when the window is resized.
                    move |_, cx| doc_view::notify_after_draw(view, cx),
                )
            })
            .child({
                let disabled = self.busy.is_some() || self.repo.is_none();
                let click = cx.listener(|this, _, _, cx| this.sync(cx));
                if full {
                    Button::new("sync")
                        .icon(icons::SYNC)
                        .label("Sync")
                        .small()
                        .disabled(disabled)
                        .on_click(click)
                        .into_any_element()
                } else {
                    IconButton::new("sync", icons::SYNC)
                        .tooltip("Sync")
                        .small()
                        .disabled(disabled)
                        .on_click(click)
                        .into_any_element()
                }
            })
            .child({
                // Below full, the count alone, with the name in the tooltip.
                let name = format!("Review ({pending})");
                Button::new("review")
                    .icon(icons::REVIEW)
                    .label(if full {
                        name.clone()
                    } else {
                        pending.to_string()
                    })
                    .tooltip(name)
                    .small()
                    .when(pending > 0, |b| b.contained())
                    .on_click(cx.listener(|this, _, _, cx| this.open_review(cx)))
            })
            .child({
                let n = live::waiting_count(self.waiting.as_ref());
                let name = format!("To explain ({n})");
                Button::new("to-explain")
                    .icon(icons::WAITING)
                    .label(if full { name.clone() } else { n.to_string() })
                    .tooltip(name)
                    .small()
                    .on_click(cx.listener(|this, _, _, cx| this.open_waiting(cx)))
            })
            .child(
                IconButton::new("toggle-details", icons::DETAILS)
                    .tooltip(if self.details_open {
                        "Hide details (Ctrl+Alt+B)"
                    } else {
                        "Show details (Ctrl+Alt+B)"
                    })
                    .toggled(self.details_open)
                    .small()
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_pane(Pane::Details, cx))),
            )
    }

    /// The row of tabs under the toolbar.
    fn tab_bar(&self, cx: &mut Context<Self>) -> Div {
        let closable = self.tabs.len() > 1;
        let tabs = (0..self.tabs.len()).map(|index| {
            let title = page_title(if index == self.active_tab {
                &self.page
            } else {
                &self.tabs[index].page
            });
            TabItem::new(title)
                .key(self.tabs[index].key)
                .when(closable, |tab| {
                    tab.suffix(
                        // The row of tabs is one tab stop; Ctrl+W closes from
                        // the keyboard.
                        IconButton::new(("close-tab", index), icons::CLOSE)
                            .tab_stop(false)
                            .tooltip("Close tab (Ctrl+W)")
                            .small()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.close_tabs(tab_ops::Close::One(index), cx);
                            })),
                    )
                })
        });
        let tabs: Vec<TabItem> = tabs.collect();
        let (view, pressed) = (cx.entity().downgrade(), cx.entity().downgrade());
        h_flex()
            .w_full()
            .px_3()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(glass::tinted_border(cx))
            .bg(self.glass.chrome(glass::tinted(cx.theme().background, cx)))
            .child(
                div().flex_1().min_w_0().overflow_hidden().child(
                    Tabs::new("tabs")
                        .tabs(tabs)
                        .selected(self.active_tab)
                        .on_select(move |index, _, cx| {
                            _ = view.update(cx, |this, cx| this.activate_tab(index, cx));
                        })
                        .on_secondary(move |index, button, at, window, cx| {
                            _ = pressed.update(cx, |this, cx| {
                                this.tab_secondary(index, button, at, window, cx)
                            });
                        }),
                ),
            )
            .child(
                IconButton::new("new-tab", icons::NEW_TAB)
                    .tint(icons::tint(icons::NEW_TAB, cx))
                    .tooltip("New tab (Ctrl+T)")
                    .small()
                    .on_click(cx.listener(|this, _, _, cx| this.new_tab(cx))),
            )
    }

    /// The command palette, drawn over everything else. `shown` runs from 0
    /// to 1 as it opens and back as it closes; while it closes, the palette
    /// is still drawn but no longer takes input.
    fn palette_view(&self, shown: f32, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let open = self.palette_open;
        let entries = self.palette_matches(cx);
        let selected = self.palette_selected.min(entries.len().saturating_sub(1));
        let (muted, backdrop) = {
            let theme = cx.theme();
            (theme.muted_foreground, theme.background.opacity(0.6))
        };
        let mut list = v_flex();
        for (index, entry) in entries.into_iter().enumerate() {
            let command = entry.command;
            list = list.child(
                ListItemButton::new(("palette-entry", index), entry.label)
                    .icon(icons::for_command(&command))
                    .selected(index == selected)
                    .trailing(surfaces::text(Variant::Caption, entry.hint).text_color(muted))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.run_command(command.clone(), window, cx)
                    })),
            );
        }
        deferred(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .opacity(shown.clamp(0.0, 1.0))
                .bg(backdrop)
                .when(open, |scrim| {
                    scrim.occlude().on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            if this.palette_open {
                                this.toggle_palette(window, cx);
                            }
                        }),
                    )
                })
                .child(
                    h_flex().w_full().justify_center().pt(px(90.)).child(
                        surfaces::paper(24, cx)
                            .id("palette")
                            .w(px(560.))
                            .overflow_hidden()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(glass::hairline(cx))
                            .child(
                                div().p_2().child(
                                    TextField::new("palette-input", &self.palette_input)
                                        .icon(icons::SEARCH),
                                ),
                            )
                            .child(list.pb_2())
                            // Drops into place as it fades in.
                            .enter("palette-in", Enter::dialog()),
                    ),
                ),
        )
        .with_priority(1)
    }

    /// The search field's suggestions, under the field, while their list is
    /// open and the palette is not.
    fn suggestions_view(&self, cx: &mut Context<Self>) -> Option<Listbox> {
        if !self.suggestions.is_open() || self.palette_open {
            return None;
        }
        let mut listbox = Listbox::new("suggestions", self.suggestions.anchor.get()?)
            .highlighted(self.suggestions.highlighted())
            .empty("No results");
        for (heading, hits) in self.suggestions.groups() {
            let choices = hits
                .iter()
                .map(|hit| {
                    let choice = Choice::new(hit.icon, hit.label.clone()).code(hit.code);
                    if hit.detail.is_empty() {
                        choice
                    } else {
                        choice.secondary(hit.detail.clone())
                    }
                })
                .collect();
            listbox = listbox.group(Group::new(*heading, choices));
        }
        let view = cx.entity().downgrade();
        Some(listbox.on_select(move |index, _, cx| {
            _ = view.update(cx, |this, cx| this.choose_suggestion(index, cx));
        }))
    }

    /// The diagram viewer, drawn over everything else: a diagram of the note
    /// at a size it can be read at. The wheel zooms about the pointer and a
    /// drag moves the diagram. `shown` runs from 0 to 1 as for the palette.
    /// `None` when no diagram was opened.
    fn diagram_viewer_view(&mut self, shown: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        let open = self.diagram_open;
        let [bx, by, width, height] = self.diagram_bounds.get();
        let measured = width > 0.0 && height > 0.0;
        let sharp = self.sharp_diagram.clone();
        let viewer = self.diagram_viewer.as_mut()?;
        let size = viewer.size;
        if measured && viewer.camera.is_none() {
            viewer.camera = Some(diagram_view::fit(size, (width, height)));
        }
        let camera = viewer.camera;
        let image = match sharp {
            Some((key, image)) if key == viewer.key => image,
            _ => viewer.image.clone(),
        };
        let (muted, backdrop, stage_color) = {
            let theme = cx.theme();
            (
                theme.muted_foreground,
                theme.background.opacity(0.6),
                theme.background,
            )
        };
        let rel =
            move |position: Point<Pixels>| (position.x / px(1.) - bx, position.y / px(1.) - by);

        let header = h_flex()
            .flex_none()
            .items_center()
            .gap_1()
            .pl_4()
            .pr_2()
            .py_1()
            .child(
                surfaces::text(Variant::Caption, "Scroll to zoom, drag to move")
                    .flex_1()
                    .text_color(muted),
            )
            .child(
                surfaces::text(
                    Variant::Caption,
                    camera.map_or(String::new(), |camera| {
                        format!("{}%", diagram_view::percent(&camera))
                    }),
                )
                .pr_1()
                .text_color(muted),
            )
            .child(
                IconButton::new("diagram-zoom-out", icons::ZOOM_OUT)
                    .tooltip("Zoom out (-)")
                    .small()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.zoom_diagram(1.0 / diagram_view::STEP, cx)
                    })),
            )
            .child(
                IconButton::new("diagram-zoom-in", icons::ZOOM_IN)
                    .tooltip("Zoom in (+)")
                    .small()
                    .on_click(
                        cx.listener(|this, _, _, cx| this.zoom_diagram(diagram_view::STEP, cx)),
                    ),
            )
            .child(
                IconButton::new("diagram-fit", icons::FIT)
                    .tooltip("Fit to window (0)")
                    .small()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.move_diagram(cx, |camera, size, stage| {
                            *camera = diagram_view::fit(size, stage)
                        })
                    })),
            )
            .child(
                Button::new("diagram-actual")
                    .label("100%")
                    .text()
                    .small()
                    .tooltip("Actual size (1)")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.move_diagram(cx, |camera, size, stage| {
                            *camera = diagram_view::actual(size, stage)
                        })
                    })),
            )
            .child(
                IconButton::new("diagram-close", icons::CLOSE)
                    .tooltip("Close (Esc)")
                    .small()
                    .on_click(cx.listener(|this, _, _, cx| this.close_diagram(cx))),
            );

        let bounds_cell = self.diagram_bounds.clone();
        let view = cx.entity_id();
        let stage = div()
            .id("diagram-stage")
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .bg(stage_color)
            .when(open, |stage| {
                stage
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, event: &MouseDownEvent, _, _| {
                            if let Some(viewer) = this.diagram_viewer.as_mut() {
                                viewer.drag_last = Some(rel(event.position));
                            }
                        }),
                    )
                    .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                        let (x, y) = rel(event.position);
                        let Some(viewer) = this.diagram_viewer.as_mut() else {
                            return;
                        };
                        if event.pressed_button != Some(MouseButton::Left) {
                            viewer.drag_last = None;
                        } else if let Some((lx, ly)) = viewer.drag_last.replace((x, y)) {
                            this.move_diagram(cx, |camera, _, _| camera.pan(x - lx, y - ly));
                        }
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseUpEvent, _, _| {
                            if let Some(viewer) = this.diagram_viewer.as_mut() {
                                viewer.drag_last = None;
                            }
                        }),
                    )
                    .on_scroll(cx.listener(move |this, event: &ScrollEvent, _, cx| {
                        let delta = event.delta.pixel_delta(px(20.)).y / px(1.);
                        let (x, y) = rel(event.position);
                        this.move_diagram(cx, |camera, _, stage| {
                            diagram_view::zoom_by(
                                camera,
                                x,
                                y,
                                diagram_view::WHEEL.powf(delta),
                                stage,
                            )
                        });
                    }))
            })
            // Reports where the stage is. The first paint is the first to
            // know, and the diagram is placed in the frame after it.
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, _, cx| {
                        let found = [
                            bounds.origin.x / px(1.),
                            bounds.origin.y / px(1.),
                            bounds.size.width / px(1.),
                            bounds.size.height / px(1.),
                        ];
                        if bounds_cell.replace(found) != found {
                            doc_view::notify_after_draw(view, cx);
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .when_some(camera.filter(|_| measured), |stage, camera| {
                let [x, y, w, h] = diagram_view::frame(&camera, size, (width, height));
                stage.child(
                    img(ImageSource::Render(image))
                        .absolute()
                        .left(px(x))
                        .top(px(y))
                        .w(px(w))
                        .h(px(h))
                        .object_fit(ObjectFit::Fill),
                )
            });

        let paper = surfaces::paper(24, cx)
            .id("diagram-viewer")
            .size_full()
            .overflow_hidden()
            .when(open, |paper| {
                paper
                    .track_focus(&self.diagram_focus)
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                        if event.keystroke.modifiers.modified() {
                            return;
                        }
                        match event.keystroke.key.as_str() {
                            "escape" => this.close_diagram(cx),
                            "+" | "=" => this.zoom_diagram(diagram_view::STEP, cx),
                            "-" => this.zoom_diagram(1.0 / diagram_view::STEP, cx),
                            "0" => this.move_diagram(cx, |camera, size, stage| {
                                *camera = diagram_view::fit(size, stage)
                            }),
                            "1" => this.move_diagram(cx, |camera, size, stage| {
                                *camera = diagram_view::actual(size, stage)
                            }),
                            _ => return,
                        }
                        cx.stop_propagation();
                    }))
                    // A press on the viewer is not a press outside it.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            })
            .child(header)
            .child(surfaces::divider(cx))
            .child(stage)
            .enter("diagram-in", Enter::dialog());

        Some(
            deferred(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .opacity(shown.clamp(0.0, 1.0))
                    .bg(backdrop)
                    .when(open, |scrim| {
                        scrim.occlude().on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| this.close_diagram(cx)),
                        )
                    })
                    .child(
                        // Below the title bar, which stays in reach.
                        div()
                            .size_full()
                            .pt(TITLE_BAR_HEIGHT + px(DIAGRAM_INSET))
                            .px(px(DIAGRAM_INSET))
                            .pb(px(DIAGRAM_INSET))
                            .child(paper),
                    ),
            )
            .with_priority(1)
            .into_any_element(),
        )
    }

    /// The theme menu, hung under the toolbar's theme button. `shown` runs
    /// from 0 to 1 as for the palette. `None` until the button has been
    /// drawn once, which tells where it is.
    ///
    /// A page that fills the window has no toolbar; the palette can still
    /// ask for the menu there, and it then hangs from the window's top right
    /// corner, under the title bar.
    fn theme_menu_view(&self, shown: f32, window: &Window, cx: &mut Context<Self>) -> Option<Menu> {
        let anchor = if self.fills_window() {
            let right = window.viewport_size().width - px(MENU_CORNER_GAP);
            Bounds::new(
                point(right, TITLE_BAR_HEIGHT + px(MENU_CORNER_GAP)),
                size(px(0.), px(0.)),
            )
        } else {
            self.theme_anchor.get()?
        };
        let active = cx.theme().theme_name().clone();
        let entries = themes::entries(cx);
        let mut menu = Menu::new("theme-menu", anchor, &self.theme_menu_focus)
            .width(THEME_MENU_WIDTH)
            .highlighted(self.theme_menu_highlight)
            .open(self.theme_menu_open)
            .shown(shown);
        for (dark, label) in [(true, "Dark"), (false, "Light")] {
            let items: Vec<MenuItem> = entries
                .iter()
                .filter(|entry| entry.dark == dark)
                .map(|entry| theme_menu_item(entry, entry.name == active, cx))
                .collect();
            if !items.is_empty() {
                menu = menu.section(MenuSection::new(label).items(items));
            }
        }
        let (select, highlight, close) = (
            cx.entity().downgrade(),
            cx.entity().downgrade(),
            cx.entity().downgrade(),
        );
        Some(
            menu.on_select(move |index, _, cx| {
                _ = select.update(cx, |this, cx| {
                    this.theme_menu_highlight = index;
                    let name = themes::entries(cx).get(index).map(|e| e.name.clone());
                    if let Some(name) = name {
                        this.select_theme(&name, cx);
                    }
                });
            })
            .on_highlight(move |index, _, cx| {
                _ = highlight.update(cx, |this, cx| {
                    this.theme_menu_highlight = index;
                    cx.notify();
                });
            })
            .on_close(move |window, cx| {
                _ = close.update(cx, |this, cx| this.close_theme_menu(true, window, cx));
            }),
        )
    }

    /// The Open recent menu under its toolbar button: the projects opened
    /// before, then a way to open a folder. `None` with no toolbar to hang
    /// from.
    fn recent_menu_view(&self, shown: f32, cx: &mut Context<Self>) -> Option<Menu> {
        if self.fills_window() {
            return None;
        }
        let anchor = self.recent_anchor.get()?;
        let rows = self.recent_menu_rows();
        let projects = rows
            .iter()
            .map(|(_, label)| MenuItem::new(label.clone()).icon(icons::REPOSITORY));
        let folder = MenuItem::new("Open folder…")
            .icon(icons::FOLDER)
            .tint(icons::tint(icons::FOLDER, cx));
        let mut menu = Menu::new("recent-menu", anchor, &self.recent_menu_focus)
            .width(RECENT_MENU_WIDTH)
            .align(mui::menu::Align::Start)
            .highlighted(self.recent_menu_highlight)
            .open(self.recent_menu_open)
            .shown(shown);
        if !rows.is_empty() {
            menu = menu.section(MenuSection::plain().items(projects));
        }
        menu = menu.section(MenuSection::plain().items([folder]));
        let (select, highlight, close) = (
            cx.entity().downgrade(),
            cx.entity().downgrade(),
            cx.entity().downgrade(),
        );
        Some(
            menu.on_select(move |index, window, cx| {
                _ = select.update(cx, |this, cx| {
                    let rows = this.recent_menu_rows();
                    this.close_recent_menu(true, window, cx);
                    match rows.get(index) {
                        Some((id, _)) => this.open_repo(id, cx),
                        None => this.run_action(&Action::OpenFolder, cx),
                    }
                });
            })
            .on_highlight(move |index, _, cx| {
                _ = highlight.update(cx, |this, cx| {
                    this.recent_menu_highlight = index;
                    cx.notify();
                });
            })
            .on_close(move |window, cx| {
                _ = close.update(cx, |this, cx| this.close_recent_menu(true, window, cx));
            }),
        )
    }

    /// The editor beside a live preview of what is typed.
    fn edit_view(&self, editing: &Editing, cx: &mut Context<Self>) -> Div {
        let (value, cursor) = {
            let state = editing.state.read(cx);
            (state.value().to_string(), state.cursor())
        };
        let names: Vec<String> = self.notes.iter().map(|n| n.title.clone()).collect();
        let query = editor::wikilink_query(&value, cursor);
        let suggestions: Vec<String> = query
            .map(|query| {
                editor::completions(&names, query, 8)
                    .into_iter()
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let typed = query.map(str::len).unwrap_or(0);
        // The editor closes brackets as they are typed; the link then already
        // has its `]]` after the cursor.
        let closed = value
            .get(cursor..)
            .is_some_and(|rest| rest.starts_with("]]"));
        let preview = markdown::prepare_note_with(&value, &[], "", |_| markdown::Diagram::Source);
        editing
            .preview
            .update(cx, |state, cx| state.set_text(&preview, cx));
        let (border, muted, mono, mono_size) = {
            let theme = cx.theme();
            (
                theme.border,
                theme.muted_foreground,
                theme.mono_font_family.clone(),
                theme.mono_font_size,
            )
        };
        let mut strip = h_flex()
            .w_full()
            .gap_1()
            .px_2()
            .py_1()
            .flex_wrap()
            .items_center()
            .border_t_1()
            .border_color(border)
            .child(div().text_xs().text_color(muted).child(if query.is_some() {
                "Link to:"
            } else {
                "Type [[ to link a note. Ctrl+S saves."
            }));
        for (index, name) in suggestions.into_iter().enumerate() {
            let state = editing.state.clone();
            strip = strip.child(
                Button::new(("link", index))
                    .label(name.clone())
                    .small()
                    .on_click(move |_, window, cx| {
                        state.update(cx, |state, cx| {
                            // Replace what was typed so the link carries the
                            // note's exact name.
                            let end = state.cursor();
                            let after = if closed { 2 } else { 0 };
                            state.set_selected_range(end.saturating_sub(typed)..end + after, cx);
                            state.replace(format!("{name}]]"), window, cx);
                            state.focus(window, cx);
                        });
                    }),
            );
        }
        h_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(
                v_flex()
                    .w_1_2()
                    .h_full()
                    .border_r_1()
                    .border_color(border)
                    .child(
                        div()
                            .id("editor")
                            .flex_1()
                            .min_h_0()
                            .font_family(mono)
                            .text_size(mono_size)
                            .child(
                                Editor::new(&editing.state)
                                    .h(relative(1.))
                                    .appearance(false),
                            ),
                    )
                    .child(strip),
            )
            .child(
                div()
                    .w_1_2()
                    .h_full()
                    .py_4()
                    .relative()
                    .child(reading::frame(
                        // A state of its own keeps the preview's scroll
                        // position while typing, and lets the outline scroll
                        // it.
                        TextView::new(&editing.preview).scrollable(true),
                        self.pane_width / 2.0,
                        reading::NOTE_MEASURE,
                        cx,
                    ))
                    // The find card searches the preview, so it floats over
                    // the preview's corner and leaves the source uncovered.
                    .when(self.find_open, |this| {
                        this.child(self.find_bar(self.pane_width / 2.0, cx))
                    }),
            )
    }

    /// The centre pane for every page except the graph.
    fn page_view(&self, cx: &mut Context<Self>) -> AnyElement {
        match &self.editing {
            Some(editing) => v_flex()
                .flex_1()
                .min_w_0()
                .h_full()
                .when_some(self.error.clone(), |this, error| {
                    this.child(div().p_2().child(feedback::alert(Tone::Error, error, cx)))
                })
                .child(self.edit_view(editing, cx))
                .into_any_element(),
            None => self.viewer(cx).into_any_element(),
        }
    }

    fn viewer(&self, cx: &mut Context<Self>) -> Div {
        let page = self.page_content(cx);
        let side = self.reading_side(cx);
        // With clear margins the pane has no surface of its own: the bars
        // above the page bring theirs, since their text runs into the
        // margins, and the page lies on clear margins and a dense column.
        let pane = self
            .glass
            .pane(glass::tinted_pane(cx.theme().background, cx));
        let bar = move |bar: Div| bar.when(side.is_some(), |bar| bar.bg(pane));
        v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .when_some(self.error.clone(), |this, error| {
                this.child(bar(div().p_2().child(feedback::alert(
                    Tone::Error,
                    error,
                    cx,
                ))))
            })
            .when_some(self.agent_view_notice(cx), |this, notice| {
                this.child(bar(notice))
            })
            // The find card floats over the page's top right, below the bars.
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .child(self.on_reading_glass(page, side, cx))
                    .when(
                        self.find_open && matches!(self.page, Page::Note { .. }),
                        |this| this.child(self.find_bar(self.pane_width, cx)),
                    ),
            )
    }

    /// The clear side at each edge of the page, beside its reading column:
    /// a margin and its fade, in design units; `None` when the page gets
    /// none: the backdrop is off, the page has no centred column (the graph,
    /// the settings, the editor), or the pane is too narrow for one.
    fn reading_side(&self, cx: &App) -> Option<glass::Side> {
        if !backdrop::shown(cx) || self.editing.is_some() {
            return None;
        }
        let measure = match self.page {
            Page::Graph | Page::Settings(_) => return None,
            _ => reading_measure(&self.page),
        };
        glass::side(reading::gutter(self.pane_width, measure))
    }

    /// `page` over the glass of a reading pane with a clear `side` at each
    /// edge, which it tells the shell about, so that the sky shows in them.
    /// Without sides, `page` alone: the pane under it has its surface.
    fn on_reading_glass(
        &self,
        page: AnyElement,
        side: Option<glass::Side>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(side) = side else {
            return page;
        };
        self.margins_placed.set(true);
        let margins = self.margins.clone();
        // The sky shows in a margin and in its fade.
        let clear = side.clear();
        let report = canvas(
            move |bounds, _, cx| {
                let width = px(clear).min(bounds.size.width / 2.);
                let strip = size(width, bounds.size.height);
                let right = point(bounds.origin.x + bounds.size.width - width, bounds.origin.y);
                margins.set(
                    Some([Bounds::new(bounds.origin, strip), Bounds::new(right, strip)]),
                    cx,
                );
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();
        v_flex()
            .flex_1()
            .min_h_0()
            .relative()
            .child(
                glass::reading_surface(self.glass, side, cx)
                    .absolute()
                    .inset_0()
                    .child(report),
            )
            .child(page)
            .into_any_element()
    }

    /// Tells the shell where side pane `pane` is in this frame
    /// (`backdrop::SIDEBAR` or `backdrop::DETAILS`), so that the sky shows
    /// behind it. Draws nothing; goes into the frame that holds the pane, and
    /// so follows it while it slides.
    fn sky_behind(&self, pane: usize) -> impl IntoElement + use<> {
        let mut placed = self.panes_placed.get();
        placed[pane] = true;
        self.panes_placed.set(placed);
        let margins = self.margins.clone();
        canvas(
            move |bounds, _, cx| margins.set_pane(pane, Some(bounds), cx),
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    /// The page itself: a note as Markdown with its illustration in it, or
    /// a generated page drawn from its own model.
    fn page_content(&self, cx: &mut Context<Self>) -> AnyElement {
        let diagrams = self.diagrams.clone();
        let view = cx.entity().downgrade();
        let measure = reading_measure(&self.page);
        let content = {
            match &self.page {
                Page::Note { .. } => {
                    // `sync_reader` gave the note its view before this frame
                    // was drawn; a fresh one per page resets scroll position
                    // and selection.
                    let Some(reader) = &self.reader else {
                        return div().into_any_element();
                    };
                    let mut note = TextView::new(&reader.state)
                        .scrollable(true)
                        .on_link_click({
                            let view = view.clone();
                            move |url, _, window, cx| {
                                let url = url.to_string();
                                _ = view.update(cx, |this, cx| this.follow_link(&url, window, cx));
                            }
                        })
                        .markdown_block_parser({
                            let nonce = self.fence_nonce.clone();
                            // Only a fence with the page's nonce is the app's;
                            // any other is the note's own code.
                            move |node, _| match node {
                                markdown_ast::Node::Code(code) => {
                                    let index = markdown::app_block(
                                        markdown::DIAGRAM_BLOCK,
                                        code.lang.as_deref(),
                                        &code.value,
                                        &nonce,
                                    )?;
                                    Some(MarkdownNode::new(markdown::DIAGRAM_BLOCK, index))
                                }
                                _ => None,
                            }
                        })
                        .markdown_block_renderer(markdown::DIAGRAM_BLOCK, {
                            let view = view.clone();
                            move |node, _, _| {
                                let index = node.data::<usize>().copied().unwrap_or_default();
                                diagram_block(&diagrams, index, &view)
                            }
                        });
                    // The illustration is a block of the note itself: it
                    // keeps the note's column and scrolls with its text.
                    // `prepare_page` put an empty code block where it goes.
                    if !self.figures.is_empty() {
                        let figures = self.figures.clone();
                        note = note
                            .markdown_block_parser({
                                let nonce = self.fence_nonce.clone();
                                move |node, _| match node {
                                    markdown_ast::Node::Code(code) => {
                                        // The block holds its picture's number.
                                        let index = markdown::app_block(
                                            markdown::FIGURE_BLOCK,
                                            code.lang.as_deref(),
                                            &code.value,
                                            &nonce,
                                        )?;
                                        Some(MarkdownNode::new(markdown::FIGURE_BLOCK, index))
                                    }
                                    _ => None,
                                }
                            })
                            .markdown_block_renderer(markdown::FIGURE_BLOCK, move |node, _, cx| {
                                let picture = node
                                    .data::<usize>()
                                    .and_then(|index| figures.get(*index))
                                    .map(|(_, picture)| illustration::render(picture, cx));
                                div().w_full().py_2().children(picture)
                            });
                    }
                    div()
                        .size_full()
                        .py_4()
                        .child(reading::frame(note, self.pane_width, measure, cx))
                        .into_any_element()
                }
                Page::Generated { doc, .. } | Page::Notice(doc) => {
                    return self.doc_element(doc, cx);
                }
                Page::Review { doc, .. } => return self.review_page(doc, cx),
                Page::Message(message) => {
                    return self.doc_element(&Rc::new(live::message_page(message)), cx);
                }
                Page::Home => return self.doc_element(&Rc::new(self.home_doc(cx)), cx),
                Page::Waiting => {
                    let doc = live::waiting_page(self.waiting.as_ref(), self.auto_explain);
                    return self.doc_element(&Rc::new(doc), cx);
                }
                // Each has a view of its own (`graph_view`, `settings_frame`).
                Page::Graph | Page::Settings(_) => div().into_any_element(),
            }
        };
        // A new note rises into place. The id changes with the page, so
        // this runs once per page and not on a redraw.
        div()
            .flex_1()
            .min_h_0()
            .child(content)
            .enter(("page-in", self.page_serial), Enter::page())
            .into_any_element()
    }

    /// Home, from the registered repositories and the open one.
    fn home_doc(&self, cx: &App) -> Doc {
        let current = self.repo.as_ref().map(|repo| repo.id.as_str());
        let projects = listed(&self.repos, &self.repos, &self.kept, current);
        let missing = listed(&self.missing, &self.repos, &self.kept, current);
        let update = self.update.available().map(|r| r.version.to_string());
        let no_wiki = self
            .repo
            .as_ref()
            .filter(|_| self.notes_loaded && self.notes.is_empty())
            .map(|repo| repo.name.as_str());
        let query = self.home_search.read(cx).value().to_string();
        live::home_page(&live::HomeInput {
            query: &query,
            highlight: self.home_highlight,
            projects: &projects,
            recent: &self.recent,
            current: self.repo.as_ref().map(|repo| repo.id.as_str()),
            no_wiki,
            missing: &missing,
            update: update.as_deref(),
        })
    }

    /// A generated page. The shell draws it, so that this view and the page
    /// are not redrawn for each other's sake; here is only the empty place
    /// it goes in, which reports where it is.
    fn doc_element(&self, doc: &Rc<Doc>, cx: &mut Context<Self>) -> AnyElement {
        let (serial, width) = (self.page_serial, self.pane_width);
        let search = matches!(self.page, Page::Home).then(|| self.home_search_slot.clone());
        self.doc_page.update(cx, |page, cx| {
            page.set_search(search, cx);
            page.show(doc, serial, width, cx);
        });
        self.page_placed.set(true);
        let slot = self.page_slot.clone();
        div()
            .flex_1()
            .min_h_0()
            .child(
                canvas(
                    move |bounds, _, cx| slot.set(Some(bounds), cx),
                    |_, _, _, _| {},
                )
                .size_full(),
            )
            .into_any_element()
    }

    /// Number of synthetic nodes to draw instead of the real graph, for
    /// measuring drawing speed: `CODEWIKI_GRAPH_STRESS=50000`.
    fn stress_nodes() -> Option<usize> {
        std::env::var("CODEWIKI_GRAPH_STRESS").ok()?.parse().ok()
    }

    fn open_graph(&mut self, cx: &mut Context<Self>) {
        if let Some(count) = Self::stress_nodes() {
            self.graph = Some(std::rc::Rc::new(graph::GraphData::stress(count)));
            self.camera = None;
            self.set_page(Page::Graph, true);
            cx.notify();
            return;
        }
        let Some(repo) = self.repo.clone() else {
            return;
        };
        self.run(
            "Loading graph",
            cx,
            move |b| b.get(&format!("/v1/repos/{}/graph", repo.id)),
            |this, value, _| {
                this.graph = Some(std::rc::Rc::new(graph::GraphData::from_json(&value)));
                this.camera = None;
                this.set_page(Page::Graph, true);
            },
        );
    }

    /// The dependency graph: a canvas for edges and nodes, labels on top.
    fn graph_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(data) = self.graph.clone() else {
            return div().into_any_element();
        };
        // Bounds are known after the first paint; until then estimate from
        // the window so the first frame is already fitted.
        let [bx, by, bw, bh] = self.graph_bounds.get();
        let viewport = window.viewport_size();
        let (width, height) = if bw > 0.0 {
            (bw, bh)
        } else {
            (
                (viewport.width / px(1.) - self.side_width()).max(200.0),
                (viewport.height / px(1.) - 48.0).max(200.0),
            )
        };
        let camera = *self
            .camera
            .get_or_insert_with(|| graph::Camera::fit(&data, width, height));
        let stress = Self::stress_nodes().is_some();
        if stress {
            // Redraw continuously so the frame time shown is a real rate.
            window.request_animation_frame();
        }

        let theme = cx.theme();
        let palette = [
            theme.primary,
            theme.success,
            theme.warning,
            theme.danger,
            theme.info,
            theme.link,
        ];
        let edge_color = theme.muted_foreground.opacity(0.22);
        let visible = graph::visible_nodes(&data, &camera, width, height);
        let labels = graph::label_candidates(&data, &visible, 28);
        let mut hud = format!(
            "{} nodes · {} edges · {} in view · paint {:.1} ms",
            data.nodes.len(),
            data.edges.len(),
            visible.len(),
            self.paint_ms.get(),
        );
        // The time between two paints. It is a frame rate only while the
        // stress test redraws on every frame; otherwise it is how long the
        // view sat idle, which read as a slow first frame.
        if stress {
            hud.push_str(&format!(" · frame {:.1} ms", self.frame_ms.get()));
        }

        let bounds_cell = self.graph_bounds.clone();
        let paint_ms = self.paint_ms.clone();
        let frame_ms = self.frame_ms.clone();
        let last_frame = self.last_frame.clone();
        let paint_data = data.clone();
        let rel =
            move |position: Point<Pixels>| (position.x / px(1.) - bx, position.y / px(1.) - by);

        let mut view = div()
            .id("graph")
            .relative()
            .flex_1()
            .min_h_0()
            .h_full()
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, _| {
                    this.drag_last = Some(rel(event.position));
                    this.drag_moved = false;
                }),
            )
            .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                let (x, y) = rel(event.position);
                if event.pressed_button == Some(MouseButton::Left)
                    && let Some((lx, ly)) = this.drag_last
                    && let Some(camera) = this.camera.as_mut()
                {
                    if (x - lx).abs() + (y - ly).abs() > 2.0 {
                        this.drag_moved = true;
                    }
                    camera.pan(x - lx, y - ly);
                    this.drag_last = Some((x, y));
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseUpEvent, _, cx| {
                    let moved = this.drag_moved;
                    this.drag_last = None;
                    // A click that did not drag opens the node under the cursor.
                    if !moved && let (Some(data), Some(camera)) = (this.graph.clone(), this.camera)
                    {
                        let (x, y) = rel(event.position);
                        let [_, _, w, h] = this.graph_bounds.get();
                        if let Some(index) = graph::pick(&data, &camera, w, h, x, y)
                            && Self::stress_nodes().is_none()
                        {
                            this.open_symbol(data.nodes[index].id.clone(), cx);
                        }
                    }
                }),
            )
            .on_scroll(cx.listener(move |this, event: &ScrollEvent, _, cx| {
                let delta = event.delta.pixel_delta(px(20.)).y / px(1.);
                let (x, y) = rel(event.position);
                let [_, _, w, h] = this.graph_bounds.get();
                if let Some(camera) = this.camera.as_mut() {
                    camera.zoom_at(x, y, 1.0015f32.powf(delta), w.max(1.0), h.max(1.0));
                    cx.notify();
                }
            }))
            .child(
                canvas(
                    |bounds, _, _| bounds,
                    move |_, bounds: Bounds<Pixels>, window, _| {
                        let started = std::time::Instant::now();
                        let (ox, oy) = (bounds.origin.x / px(1.), bounds.origin.y / px(1.));
                        let (w, h) = (bounds.size.width / px(1.), bounds.size.height / px(1.));
                        bounds_cell.set([ox, oy, w, h]);

                        // One stroked path carries every edge; edges are
                        // sampled when too many are in view.
                        let in_view = graph::visible_nodes(&paint_data, &camera, w, h);
                        // Zoomed out on a large graph, drawing every node costs
                        // more than a frame. Draw density cells instead; detail
                        // returns as the user zooms in.
                        let overview = in_view.len() > graph::DETAIL_LIMIT;
                        let edge_budget = if overview { 1200 } else { 2500 };
                        let edges = graph::visible_edges(&paint_data, &camera, w, h, edge_budget);
                        if !edges.is_empty() {
                            let mut builder = PathBuilder::stroke(px(1.));
                            for (ax, ay, bx, by) in edges {
                                builder.move_to(point(px(ox + ax), px(oy + ay)));
                                builder.line_to(point(px(ox + bx), px(oy + by)));
                            }
                            if let Ok(path) = builder.build() {
                                window.paint_path(path, edge_color);
                            }
                        }
                        // Shapes are batched into one filled path per color:
                        // a path with thousands of polygons costs far less
                        // than the same number of individual quads.
                        let mut batches: Vec<Option<PathBuilder>> =
                            (0..palette.len()).map(|_| None).collect();
                        let mut add = |color: usize, points: &[Point<Pixels>]| {
                            batches[color % palette.len()]
                                .get_or_insert_with(PathBuilder::fill)
                                .add_polygon(points, true);
                        };
                        if overview {
                            let side = graph::cell_size(w, h) - 1.0;
                            for cell in graph::density_cells(&paint_data, &camera, w, h) {
                                let (x, y) = (ox + cell.x + 0.5, oy + cell.y + 0.5);
                                add(
                                    cell.community,
                                    &[
                                        point(px(x), px(y)),
                                        point(px(x + side), px(y)),
                                        point(px(x + side), px(y + side)),
                                        point(px(x), px(y + side)),
                                    ],
                                );
                            }
                        } else {
                            for (index, x, y) in in_view {
                                let node = &paint_data.nodes[index];
                                let r = graph::radius(node.rank, paint_data.max_rank, camera.zoom);
                                let (cx, cy) = (ox + x, oy + y);
                                // An octagon reads as a dot at these sizes.
                                let k = r * 0.4142;
                                add(
                                    node.community,
                                    &[
                                        point(px(cx - k), px(cy - r)),
                                        point(px(cx + k), px(cy - r)),
                                        point(px(cx + r), px(cy - k)),
                                        point(px(cx + r), px(cy + k)),
                                        point(px(cx + k), px(cy + r)),
                                        point(px(cx - k), px(cy + r)),
                                        point(px(cx - r), px(cy + k)),
                                        point(px(cx - r), px(cy - k)),
                                    ],
                                );
                            }
                        }
                        for (color, batch) in batches.into_iter().enumerate() {
                            if let Some(builder) = batch
                                && let Ok(path) = builder.build()
                            {
                                let alpha = if overview { 0.8 } else { 1.0 };
                                window.paint_path(path, palette[color].opacity(alpha));
                            }
                        }
                        paint_ms.set(started.elapsed().as_secs_f32() * 1000.0);
                        let now = std::time::Instant::now();
                        if let Some(previous) = last_frame.replace(Some(now)) {
                            frame_ms.set((now - previous).as_secs_f32() * 1000.0);
                        }
                    },
                )
                .absolute()
                .size_full(),
            );
        for (index, x, y) in labels {
            view = view.child(
                div()
                    .absolute()
                    .left(px(x + 8.0))
                    .top(px(y - 8.0))
                    .text_xs()
                    .text_color(theme.foreground.opacity(0.85))
                    .child(data.nodes[index].name.clone()),
            );
        }
        view.child(
            div().absolute().left(px(10.)).top(px(8.)).child(
                feedback::chip(hud, Tone::Neutral, true, cx)
                    .bg(theme.background.opacity(0.8))
                    .text_color(theme.muted_foreground),
            ),
        )
        .into_any_element()
    }

    /// The line above a note in the agent view. It stays in place while
    /// the note scrolls: what is on the page is not the whole note.
    fn agent_view_notice(&self, cx: &mut Context<Self>) -> Option<Div> {
        let Page::Note {
            agent: true,
            left_out,
            ..
        } = &self.page
        else {
            return None;
        };
        Some(
            h_flex()
                .gap_2()
                .px_3()
                .py_2()
                .items_center()
                .border_b_1()
                .border_color(cx.theme().border)
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(Icon::new(icons::AGENT).small().text_color(cx.theme().info))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(live::agent_view_line(left_out)),
                ),
        )
    }

    fn details(&self, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let accent = cx.theme().link;
        let heading = move |text: &str| {
            surfaces::text(Variant::Overline, text.to_string()).text_color(accent)
        };
        // What the pane holds; it scrolls when that is more than fits.
        let mut pane = v_flex().gap_3().p_3();
        match &self.page {
            Page::Note {
                path,
                sources,
                state,
                explanation,
                explained_by,
                behind,
                ..
            } => {
                pane = pane
                    .child(heading("NOTE"))
                    .child(div().text_xs().child(path.clone()));
                let label = match state.as_str() {
                    "generated" => "Generated by CodeWiki",
                    "human_edited" | "human_edited_stale" => "Edited by hand — protected",
                    "stale" => "Source changed — sync to refresh",
                    "gone" => "What it describes is gone from the repository",
                    other => other,
                };
                pane = pane.child(div().text_xs().text_color(muted).child(label.to_string()));
                // Who explained the note, and whether the code moved on.
                let warn = cx.theme().warning;
                for (index, line) in live::explanation_lines(explanation, explained_by, behind)
                    .into_iter()
                    .enumerate()
                {
                    // The first line says who; the rest say what is behind.
                    let color = if index == 0 { muted } else { warn };
                    pane = pane.child(div().text_xs().text_color(color).child(line));
                }
                pane = pane.child(heading("OUTLINE"));
                // Each section gets a dot in the next chart color, so the
                // outline carries the theme's palette.
                let markers = {
                    let theme = cx.theme();
                    [
                        theme.chart_1,
                        theme.chart_2,
                        theme.chart_3,
                        theme.chart_4,
                        theme.chart_5,
                    ]
                };
                // The body's own `##` headings: a click glides the body to
                // one, and the section being read is lit.
                if let Some((body, entries, lit)) = self.outline_entries(cx) {
                    let mut rows = v_flex().mx(px(-list::ROW_START));
                    for (index, entry) in entries.into_iter().enumerate() {
                        let block_ix = entry.block_ix;
                        rows =
                            rows.child(
                                ListItemButton::new(
                                    SharedString::from(format!("outline-{body}-{index}")),
                                    entry.text,
                                )
                                .leading(
                                    div()
                                        .size(px(OUTLINE_DOT))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .bg(markers[index % markers.len()]),
                                )
                                .selected(lit == Some(index))
                                .on_click(cx.listener(
                                    move |this, _, _, cx| this.jump_to_heading(block_ix, cx),
                                )),
                            );
                    }
                    pane = pane.child(rows);
                }
                if !sources.is_empty() {
                    pane = pane.child(heading("SOURCE"));
                    for source in sources {
                        pane = pane.child(div().text_xs().child(source.clone()));
                    }
                }
            }
            Page::Generated { title, .. } => {
                pane = pane
                    .child(heading("LIVE VIEW"))
                    .child(div().text_sm().child(title.clone()))
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child("Served from the index, not stored in the vault."),
                    );
            }
            Page::Review { .. } => pane = pane.child(self.review_details(cx)),
            Page::Graph => {
                pane = pane.child(heading("GRAPH")).child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child("Drag to pan, scroll to zoom, click a node to open it. Size shows how much depends on a symbol; color shows its cluster."),
                );
            }
            Page::Waiting => {
                pane = pane
                    .child(heading("LIVE VIEW"))
                    .child(div().text_sm().child("Waiting notes"))
                    .child(div().text_xs().text_color(muted).child(
                        "The list changes by itself when an agent takes or explains a note, and after a sync.",
                    ));
            }
            Page::Message(_) | Page::Notice(_) | Page::Home | Page::Settings(_) => {}
        }
        v_flex()
            .w(px(DETAILS_WIDTH))
            .h_full()
            .flex_shrink_0()
            .border_l_1()
            .border_color(glass::tinted_border(cx))
            .bg(self.glass.chrome(glass::tinted(cx.theme().background, cx)))
            .overflow_hidden()
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .child(
                        div()
                            .id("details")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.details_scroll)
                            .child(pane),
                    )
                    .vertical_scrollbar(&self.details_scroll),
            )
    }
}

/// The registered repositories, split into those whose folders are there and
/// those whose folders are gone. A backend from before the list said so
/// counts every folder as there.
fn parse_repos(value: &Value) -> (Vec<Repo>, Vec<Repo>) {
    let (present, missing): (Vec<_>, Vec<_>) = value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let repo = Repo {
                id: r["id"].as_str()?.to_string(),
                name: r["name"].as_str()?.to_string(),
                path: r["path"].as_str().unwrap_or("").to_string(),
                worktree_of: r["worktree_of"].as_str().map(str::to_string),
            };
            Some((repo, r["present"].as_bool().unwrap_or(true)))
        })
        .partition(|(_, present)| *present);
    let repos = |list: Vec<(Repo, bool)>| list.into_iter().map(|(repo, _)| repo).collect();
    (repos(present), repos(missing))
}

/// The registered repositories whose folders are there, and those whose
/// folders are not found. Nothing is forgotten here: a folder can be away
/// for a while. Blocks; run it off the UI thread.
fn registered_repos(backend: &Backend) -> Result<(Vec<Repo>, Vec<Repo>), String> {
    Ok(parse_repos(&backend.get("/v1/repos")?))
}

/// A backend just reached, with its registered repositories (those whose
/// folders are there, and those whose folders are not found) and the id of
/// the folder the app was started on.
type Reached = (Backend, Vec<Repo>, Vec<Repo>, Option<String>);

/// Reach a backend as `attempt` allows and list its repositories. With
/// `register`, also register the folder the app was started on; failure
/// there is not fatal, the user may have other repositories. Blocks; run it
/// off the UI thread.
fn reach(attempt: connection::Attempt, register: bool) -> Result<Reached, String> {
    let backend = match attempt {
        connection::Attempt::Full => Backend::connect()?,
        connection::Attempt::ProbeOnly => Backend::find()?.ok_or("no backend is running")?,
    };
    let opened = register
        .then(startup::repo)
        .flatten()
        .and_then(|path| backend.repo_id(&path).ok());
    let (repos, missing) = registered_repos(&backend)?;
    Ok((backend, repos, missing, opened))
}

/// The notes of repository `id` and its proposals. Blocks; run it off the
/// UI thread.
fn load_notes(backend: &Backend, id: &str) -> Result<(Value, Value), String> {
    let notes = backend.get(&format!("/v1/repos/{id}/notes"))?;
    let proposals = backend.get(&format!("/v1/repos/{id}/proposals"))?;
    Ok((notes, proposals))
}

/// How many notes auto explaining explains in a session, or `None` while it
/// is off: `auto-explain.txt` and `auto-explain-count.txt` in the data
/// directory, which the app reads itself, as it does the folders kept from
/// agents.
fn read_auto_explain() -> Option<cw_core::auto_explain::Count> {
    let data = cw_core::paths::data_dir();
    cw_core::auto_explain::load(&data).then(|| cw_core::auto_explain::load_count(&data))
}

fn parse_notes(value: &Value) -> Vec<NoteInfo> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| {
            Some(NoteInfo {
                path: n["path"].as_str()?.to_string(),
                title: n["title"].as_str()?.to_string(),
                state: n["state"].as_str().unwrap_or("").to_string(),
            })
        })
        .collect()
}

/// A theme as a row of a menu: its icon in a color of its own, its name, a
/// sample of its four colors, and a mark on the one in use. The toolbar's
/// theme menu and the theme select of the settings list themes with it, so
/// that a theme looks the same in both.
/// What the toolbar's Open recent menu lists: the registered repositories of
/// `recent`, newest first, by id and label, without the open one `current`,
/// and at most as many as the tray's Recent menu.
fn recent_menu_entries(
    recent: &[String],
    repos: &[Repo],
    current: Option<&str>,
) -> Vec<(String, String)> {
    recent
        .iter()
        .filter_map(|path| repos.iter().find(|repo| &repo.path == path))
        .filter(|repo| current != Some(repo.id.as_str()))
        .take(tray::RECENT_ROWS)
        .map(|repo| (repo.id.clone(), tray::recent_label(&repo.path)))
        .collect()
}

fn theme_menu_item(entry: &themes::Entry, in_use: bool, cx: &App) -> MenuItem {
    let mark = cx.theme().primary;
    MenuItem::new(entry.name.clone())
        .icon(icons::for_theme(&entry.name))
        .tint(Some(themes::glyph_tint(entry.swatches[1], cx)))
        .selected(in_use)
        .trailing(
            h_flex()
                .flex_shrink_0()
                .gap_2()
                .items_center()
                .child(feedback::dots(entry.swatches, cx))
                .child(div().size(px(THEME_MARK)).when(in_use, |slot| {
                    slot.child(
                        Icon::new(icons::CHECK)
                            .with_size(px(THEME_MARK))
                            .text_color(mark),
                    )
                })),
        )
}

/// Short name for a tab.
fn page_title(page: &Page) -> String {
    match page {
        Page::Message(_) | Page::Notice(_) => "CodeWiki".into(),
        Page::Home => "Home".into(),
        Page::Waiting => "Waiting notes".into(),
        Page::Note { path, .. } => {
            let name = path.rsplit('/').next().unwrap_or(path);
            match name.trim_end_matches(".md") {
                WIKI_MAP => "Wiki map".into(),
                "_index" => "Overview".into(),
                title => title.to_string(),
            }
        }
        Page::Generated { title, .. } => title.clone(),
        Page::Review { .. } => "Review".into(),
        Page::Graph => "Graph".into(),
        Page::Settings(_) => "Settings".into(),
    }
}

/// `01-Core` -> `Core`.
fn zone_label(zone: &str) -> String {
    match zone.split_once('-') {
        Some((number, rest)) if number.len() == 2 && number.chars().all(|c| c.is_ascii_digit()) => {
            rest.to_string()
        }
        _ => zone.to_string(),
    }
}

/// A drawn diagram of a note, as wide as its labels need to read like the
/// text around it and no wider than the column. GPUI shows a picture pixel
/// for pixel, so the picture is shown at its size in diagram units (its
/// pixels over the pixels per unit it has), times the zoom. A click opens it
/// in the viewer.
fn diagram_block(
    diagrams: &[diagrams::Picture<RenderImage>],
    index: usize,
    view: &WeakEntity<AppView>,
) -> AnyElement {
    let Some(picture) = diagrams.get(index) else {
        return div().into_any_element();
    };
    let image = &picture.image;
    let (width, height) = diagram_view::units(picture.pixels, picture.scale);
    let view = view.clone();
    div()
        .w_full()
        .py_2()
        .child(
            div()
                .id(("diagram", index))
                .w(px(width))
                .max_w(relative(1.))
                .aspect_ratio(width / height)
                .cursor_pointer()
                .on_click(move |_, window, cx| {
                    _ = view.update(cx, |this, cx| this.open_diagram(index, window, cx));
                })
                .child(
                    img(ImageSource::Render(image.clone()))
                        .size_full()
                        .object_fit(ObjectFit::Contain),
                ),
        )
        .into_any_element()
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = if cx.theme().is_dark() {
            cw_mermaid::Palette::Dark
        } else {
            cw_mermaid::Palette::Light
        };
        self.display_scale = window.scale_factor();
        if palette != self.palette {
            self.palette = palette;
            // The viewer's diagram is drawn in the palette that was left.
            self.close_diagram(cx);
            self.prepare_page();
        } else if self.diagram_scale != self.wanted_diagram_scale() {
            // A new zoom level or display: the page asks for its diagrams at
            // the new scale.
            self.prepare_page();
        }
        self.release_dropped_diagrams(Some(window), cx);
        // The viewer closed, in whichever way: the keys are the app's again.
        if !self.diagram_open && self.diagram_focus.is_focused(window) {
            window.focus(&self.focus, cx);
        }
        // So are they once the Open recent menu closed with its page.
        if !self.recent_menu_open && self.recent_menu_focus.is_focused(window) {
            window.focus(&self.focus, cx);
        }
        if std::mem::take(&mut self.home_search_pending) && matches!(self.page, Page::Home) {
            let focus = !self.palette_open;
            let shown = self.home_shows_search();
            self.home_search.update(cx, |input, cx| {
                input.set_value("", window, cx);
                if focus && shown {
                    input.focus(window, cx);
                }
            });
            // Home without its search field, as on a first start: the focus
            // goes to the app, or it would be on a field that is not drawn
            // and no shortcut would run until a click.
            if focus && !shown {
                window.focus(&self.focus, cx);
            }
        }
        // Another repository was opened: its sidebar starts unfiltered, and
        // without the field.
        if std::mem::take(&mut self.filter_reset) {
            self.clear_filter(window, cx);
        }
        // The filter was just shown, so its field is drawn now.
        if std::mem::take(&mut self.filter_focus_pending) {
            self.sidebar_filter
                .update(cx, |input, cx| input.focus(window, cx));
        }
        self.draw_queued_diagrams(cx);
        // A start argument carried out in the last frame has been drawn now.
        self.start_settling = false;
        if let Some(query) = self.pending_palette.take() {
            self.toggle_palette(window, cx);
            self.palette_input
                .update(cx, |input, cx| input.set_value(query, window, cx));
            self.start_settling = true;
        }
        if self.pending_edit && matches!(self.page, Page::Note { .. }) {
            self.pending_edit = false;
            self.start_edit(window, cx);
            self.start_settling = true;
        }
        if let Some(command) = self.pending_command.take() {
            self.run_command(command, window, cx);
            self.start_settling = true;
        }
        if self.start_settling {
            // The notifies above were made while a frame is built and ask
            // for no frame. Without one on a window where nothing else
            // moves (no drift, reduced motion), what they changed, a new
            // focus included, waited for the next input.
            doc_view::notify_after_draw(cx.entity_id(), cx);
        }
        // The inputs of the settings take the values that arrived since the
        // last frame; that needs the window.
        self.sync_settings_fields(window, cx);
        // The note's view and the outline's glide, before either is drawn.
        self.sync_reader(cx);
        self.sync_find(window, cx);
        self.step_outline(window, cx);
        self.announce_page(cx);
        // A menu hangs from where its button was when it opened; a new zoom
        // level moved the button.
        let zoom = zoom::percent(cx);
        if zoom != self.zoom_seen {
            self.zoom_seen = zoom;
            self.close_theme_menu(true, window, cx);
            self.close_recent_menu(true, window, cx);
            self.close_settings_menu(window, cx);
            self.close_context_menu(true, window, cx);
        }
        // Read once so unused-field lints stay honest about what the UI shows.
        let _ = self.notes.iter().filter(|n| n.state == "stale").count();
        self.page_placed.set(false);
        self.margins_placed.set(false);
        self.panes_placed.set([false; 2]);
        self.glass = glass::Levels::for_window(window, cx);
        // Components that draw their own surfaces read the levels from here.
        if cx.try_global::<glass::Levels>() != Some(&self.glass) {
            cx.set_global(self.glass);
            // The page is drawn cached and reads the levels; draw it again.
            doc_view::notify_after_draw(self.doc_page.entity_id(), cx);
        }
        // Links in notes take their hover look from the kit's text view.
        reading::sync_link_hover(cx);
        // A pane the user hides or shows slides out or in; the page takes
        // the width that is left, frame by frame.
        self.sidebar_shown = mui::motion::drawer("sidebar-shown", self.sidebar_open, window, cx);
        self.filter_reveal = mui::motion::drawer("filter-shown", self.filter_shown, window, cx);
        self.details_shown = mui::motion::drawer("details-shown", self.details_open, window, cx);
        let chrome = if self.fills_window() {
            0.0
        } else {
            self.side_width() + self.review_queue_width()
        };
        self.pane_width = (window.viewport_size().width / px(1.) - chrome).max(0.0);
        // The palette stays drawn for a moment after it closes, to fade out.
        let palette = Presence::new("palette-presence", self.palette_open)
            .transition(Transition::new(mui::motion::scaled(mui::motion::EXIT)))
            .sample(window, cx);
        let theme_menu = Presence::new("theme-menu-presence", self.theme_menu_open)
            .transition(Transition::new(mui::motion::scaled(mui::motion::EXIT)))
            .sample(window, cx);
        let recent_menu = Presence::new("recent-menu-presence", self.recent_menu_open)
            .transition(Transition::new(mui::motion::scaled(mui::motion::EXIT)))
            .sample(window, cx);
        let diagram = Presence::new("diagram-presence", self.diagram_open)
            .transition(Transition::new(mui::motion::scaled(mui::motion::EXIT)))
            .sample(window, cx);
        let diagram_viewer = diagram
            .should_render()
            .then(|| self.diagram_viewer_view(diagram.progress, cx))
            .flatten();
        self.settle_diagrams(diagram.should_render(), window, cx);
        let toasts = self.toasts_view(window, cx);
        let root = v_flex()
            .id("root")
            .relative()
            .track_focus(&self.focus)
            .map(|root| shortcuts(root, cx.entity().downgrade()))
            // The inputs of the palette and of the search field would
            // otherwise use these keys themselves.
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                if this.palette_open {
                    this.toggle_palette(window, cx);
                    cx.stop_propagation();
                } else if this.suggestions.is_open() {
                    this.suggestions.close();
                    cx.stop_propagation();
                    cx.notify();
                } else if this.find_focused(window, cx) {
                    this.close_find(window, cx);
                    cx.stop_propagation();
                } else if this.filter_focused(window, cx) {
                    this.filter_escape(window, cx);
                    cx.stop_propagation();
                }
            }))
            // Escape closes the find bar wherever the focus is on the page,
            // once nothing under the focus took it: an input hands its
            // Escape on when it has nothing to undo, and the note's view has
            // no Escape action at all, so it comes as a plain key there.
            .on_action(cx.listener(|this, _: &Escape, window, cx| {
                if this.find_takes_escape() {
                    this.close_find(window, cx);
                } else {
                    cx.propagate();
                }
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape"
                    && !event.keystroke.modifiers.modified()
                    && this.find_takes_escape()
                {
                    this.close_find(window, cx);
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, window, cx| {
                if this.palette_open {
                    let count = this.palette_matches(cx).len();
                    this.palette_selected =
                        (this.palette_selected + 1).min(count.saturating_sub(1));
                    cx.stop_propagation();
                    cx.notify();
                } else if this.suggestions.is_open() {
                    this.suggestions.down();
                    cx.stop_propagation();
                    cx.notify();
                } else if this.filter_focused(window, cx) {
                    this.sidebar_matches.down();
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveUp, window, cx| {
                if this.palette_open {
                    this.palette_selected = this.palette_selected.saturating_sub(1);
                    cx.stop_propagation();
                    cx.notify();
                } else if this.suggestions.is_open() {
                    this.suggestions.up();
                    cx.stop_propagation();
                    cx.notify();
                } else if this.filter_focused(window, cx) {
                    this.sidebar_matches.up();
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .size_full()
            .text_color(cx.theme().foreground)
            .when(palette.should_render(), |root| {
                root.child(self.palette_view(palette.progress, cx))
            })
            .when(theme_menu.should_render(), |root| {
                root.children(self.theme_menu_view(theme_menu.progress, window, cx))
            })
            .when(recent_menu.should_render(), |root| {
                root.children(self.recent_menu_view(recent_menu.progress, cx))
            })
            // The list of a select of the Settings page, while one is open.
            .children(self.settings_menu_view(cx))
            .children(self.context_menu_view(cx))
            .children(self.suggestions_view(cx))
            .children(diagram_viewer)
            .children(toasts)
            // The place of the title bar, which the shell draws.
            .child(div().h(TITLE_BAR_HEIGHT).w_full().flex_none())
            .child(glass::hairline(cx))
            .child(self.body(window, cx));
        // The note to reveal has its folder open in this frame; the list
        // scrolls to its row once the frame has placed it.
        self.follow_reveal(window);
        // With no generated page in this frame, the shell has none to draw.
        if !self.page_placed.get() {
            self.page_slot.set(None, cx);
        }
        // Nor, without clear margins, any sky.
        if !self.margins_placed.get() {
            self.margins.set(None, cx);
        }
        // Nor behind a side pane that is hidden, or that the page has none of.
        for (pane, placed) in self.panes_placed.get().into_iter().enumerate() {
            if !placed {
                self.margins.set_pane(pane, None, cx);
            }
        }
        root
    }
}

/// How the app's window opens: at GPUI's default size, cut to what the screen
/// has free of the taskbar, in the middle of that. GPUI itself measures
/// against the whole screen, so on a screen less tall than its default the
/// bottom of the window lay under the taskbar.
fn window_options(cx: &App) -> WindowOptions {
    let mut options = TitleBar::window_options();
    options.window_min_size = Some(min_window_size());
    // Started for the tray (`--tray`, as Windows starts the app at sign-in):
    // the window is made, so that the app is whole, but not shown. A click
    // on the tray icon shows it.
    let in_tray = startup::launch().tray;
    options.show = !in_tray;
    options.focus = !in_tray;
    if let Some(display) = cx.primary_display() {
        options.window_bounds = Some(WindowBounds::Windowed(first_bounds(
            display.visible_bounds(),
        )));
    }
    options
}

/// The smallest the window may be made. The window's own measures are the
/// screen's pixels, whatever the zoom.
#[allow(clippy::disallowed_methods)]
fn min_window_size() -> Size<Pixels> {
    size(gpui_kit::px(MIN_WINDOW.0), gpui_kit::px(MIN_WINDOW.1))
}

/// The first window's place on a screen whose free area is `free`: GPUI's
/// default size, or what the free area holds with a margin around it.
// The screen's pixels, whatever the zoom.
#[allow(clippy::disallowed_methods)]
fn first_bounds(free: Bounds<Pixels>) -> Bounds<Pixels> {
    let room = size(
        (free.size.width - gpui_kit::px(2.0 * SCREEN_MARGIN)).max(gpui_kit::px(MIN_WINDOW.0)),
        (free.size.height - gpui_kit::px(2.0 * SCREEN_MARGIN)).max(gpui_kit::px(MIN_WINDOW.1)),
    );
    let fitted = DEFAULT_WINDOW_SIZE.min(&room);
    let centre = free.center();
    Bounds::new(
        point(
            centre.x - fitted.width / 2.0,
            centre.y - fitted.height / 2.0,
        ),
        fitted,
    )
}

/// Whether ending the app also stops the backend. `remote` says that the
/// backend is the one `CODEWIKI_URL` names; `installing` that an update is
/// being installed or waits for a restart.
fn stops_backend_on_quit(remote: bool, installing: bool) -> bool {
    !remote && !installing
}

/// How much of the toolbar shows. Its buttons with labels need more room
/// than a window about 1000 px wide leaves it, or one at 125% zoom: they ran
/// past its right edge, and Sync, Review and To explain could not be
/// reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ToolbarFit {
    /// Every button with its label.
    Full,
    /// Agent view, Edit, Commands and Sync as icons, with their names in
    /// the tooltip; Review and To explain as an icon and their count.
    Compact,
    /// Compact, without Graph and Hotspots, which the palette also opens.
    Tight,
}

/// The toolbar's fit for a toolbar `width` design units wide; `update` says
/// that the update button is shown. The widths are what a note's toolbar
/// takes, its widest, with room for the search field: a short hint at
/// [`ToolbarFit::Full`], the magnifier alone below it.
fn toolbar_fit(width: f32, update: bool) -> ToolbarFit {
    let (full, compact) = if update { (154.0, 94.0) } else { (0.0, 0.0) };
    if width >= 980.0 + full {
        ToolbarFit::Full
    } else if width >= 560.0 + compact {
        ToolbarFit::Compact
    } else {
        ToolbarFit::Tight
    }
}

/// The projects Home lists from `repos`. A worktree is no project; the one
/// that is open (`current`) is still shown, so that Home says where the app
/// is. A project's row says how many worktrees it has, counted in `all`.
/// Home's list, its search and the keys of the search all go by this.
fn listed<'a>(
    repos: &'a [Repo],
    all: &'a [Repo],
    kept: &'a std::collections::HashMap<String, live::Kept>,
    current: Option<&str>,
) -> Vec<live::Project<'a>> {
    repos
        .iter()
        .filter(|repo| repo.worktree_of.is_none() || current == Some(repo.id.as_str()))
        .map(|repo| live::Project {
            id: &repo.id,
            name: &repo.name,
            path: &repo.path,
            kept: kept.get(&repo.id).unwrap_or(&live::OPEN),
            worktrees: all
                .iter()
                .filter(|other| other.worktree_of.as_deref() == Some(repo.id.as_str()))
                .count(),
            // By name when the repository is registered, else by the id the
            // backend gave.
            worktree_of: repo.worktree_of.as_deref().map(|main| {
                all.iter()
                    .find(|other| other.id == main)
                    .map_or(main, |other| other.name.as_str())
            }),
        })
        .collect()
}

/// The search field's placeholder, whole and short.
const SEARCH_HINT: &str = "Search notes, symbols, files…";
const SEARCH_HINT_SHORT: &str = "Search…";
/// The placeholder of Home's search.
const HOME_SEARCH_HINT: &str = "Find a recent project…";
/// The placeholder of the sidebar's filter.
const FILTER_HINT: &str = "Filter notes";
/// The placeholder of find in note.
const FIND_HINT: &str = "Find in note";
/// The longest text selected in the note that opens find in note with it.
const FIND_PREFILL: usize = 200;
/// The find bar's field, and the room its counter keeps, in design units.
const FIND_FIELD_WIDTH: f32 = 280.0;
const FIND_COUNTER_WIDTH: f32 = 72.0;
/// The room under the sidebar's filter field, and the height of its row:
/// the field and that room.
const FILTER_ROW_GAP: f32 = 8.0;
const FILTER_ROW_HEIGHT: f32 = mui::text_field::HEIGHT + FILTER_ROW_GAP;

/// How far the find field shrinks before the card gives up a part: its
/// icon and a word of seven letters still fit (at 120 the seventh was cut).
const FIND_FIELD_MIN_WIDTH: f32 = 150.0;
/// The least the find field shrinks to, with only close beside it: its icon
/// and two or three letters.
const FIND_FIELD_LEAST: f32 = 80.0;
/// A small icon button of gpui-mui: its padding on both sides of the icon.
const FIND_ICON_BUTTON: f32 = 28.0;
/// The find card's border and padding, left and right together.
const FIND_CARD_FRAME: f32 = 2.0 + 16.0;
/// The gap between two parts of the find card.
const FIND_CARD_GAP: f32 = 4.0;

/// What the find card holds beside its field and close, and how far its
/// field shrinks, in the room it has.
#[derive(Debug, Clone, Copy, PartialEq)]
struct FindCard {
    /// The counter, "3/12".
    counter: bool,
    /// The buttons for the previous and the next match.
    steps: bool,
    /// The least width of the field.
    field_min: f32,
}

impl FindCard {
    /// The width of everything but the field: the border and padding, close,
    /// the parts held, and a gap before each.
    fn rest(counter: bool, steps: bool) -> f32 {
        let part = |held: bool, width: f32| if held { FIND_CARD_GAP + width } else { 0.0 };
        FIND_CARD_FRAME
            + part(counter, FIND_COUNTER_WIDTH)
            + part(steps, 2.0 * FIND_ICON_BUTTON + FIND_CARD_GAP)
            + part(true, FIND_ICON_BUTTON)
    }

    /// The least width of the card: its field at its least and the rest.
    fn min_width(self) -> f32 {
        self.field_min + Self::rest(self.counter, self.steps)
    }
}

/// The find card for `room` design units between the margins of its page, so
/// that it never reaches out of the page, over the pane beside it. With room
/// to spare it holds every part and the field shrinks, down to
/// `FIND_FIELD_MIN_WIDTH`. With less it gives up the two step buttons, whose
/// keys still work, then the counter, which says where those keys are and
/// when nothing is found, so it stays longer; then the field shrinks
/// further, down to `FIND_FIELD_LEAST`.
fn find_card(room: f32) -> FindCard {
    for (counter, steps) in [(true, true), (true, false)] {
        if room >= FindCard::rest(counter, steps) + FIND_FIELD_MIN_WIDTH {
            return FindCard {
                counter,
                steps,
                field_min: FIND_FIELD_MIN_WIDTH,
            };
        }
    }
    FindCard {
        counter: false,
        steps: false,
        field_min: (room - FindCard::rest(false, false))
            .clamp(FIND_FIELD_LEAST, FIND_FIELD_MIN_WIDTH),
    }
}
/// The shadow of the find card, as the menus' (gpui-mui `surfaces::paper`).
const FIND_ELEVATION: usize = 8;
/// How far the find card is from the top of the page, and from its left
/// edge when the pane is narrow.
const FIND_CARD_TOP: f32 = 8.0;
/// How far it is from the right edge: the page's scrollbar is 16 wide, and
/// the card keeps 8 clear of it.
const FIND_CARD_RIGHT: f32 = 24.0;
/// How far below the top of the note a revealed match is kept: clear of the
/// find card, which is its top gap, the field (the tallest part), its
/// vertical padding and border, and 8 of air. The room above the note's
/// start while find is open is as tall.
const FIND_REVEAL_INSET: f32 = FIND_CARD_TOP + mui::text_field::HEIGHT + 8.0 + 2.0 + 8.0;

/// The placeholder for a search field `width` design units wide (icon and
/// padding included): the whole hint, a short one, or none, where the
/// magnifier says it alone. Never a hint cut in the middle.
fn search_hint(width: f32) -> &'static str {
    if width >= 270.0 {
        SEARCH_HINT
    } else if width >= 120.0 {
        SEARCH_HINT_SHORT
    } else {
        ""
    }
}

/// The text of the title bar: the app's name, and the open repository's
/// while a page of it is shown. Home lists every repository and belongs to
/// none, so there the name alone.
fn window_title(repo: Option<&str>, home: bool) -> String {
    match repo {
        Some(name) if !home => format!("{} — {name}", cw_core::APP_NAME),
        _ => cw_core::APP_NAME.to_string(),
    }
}

/// The window's title bar. The shell draws it, not the app's view: the
/// buttons of a title bar that is part of a cached view stop answering (see
/// `backdrop`).
fn title_bar(app: &Entity<AppView>, window: &mut Window, cx: &mut App) -> AnyElement {
    let view = app.read(cx);
    let title = window_title(
        view.repo.as_ref().map(|repo| repo.name.as_str()),
        matches!(view.page, Page::Home),
    );
    let levels = glass::Levels::for_window(window, cx);
    // The zoom level, for a moment after it changes. Only shown: the bar
    // drags the window, so a click on it would never arrive.
    let zoom_chip = Presence::new("zoom-indicator", zoom::indicator_shown(cx))
        .transition(Transition::new(mui::motion::scaled(mui::motion::EXIT)))
        .sample(window, cx);
    let bar = TitleBar::new()
        .bg(levels.chrome(glass::tinted(cx.theme().title_bar, cx)))
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(img(icons::LOGO).size(px(16.)).flex_none())
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(title),
                )
                .when(zoom_chip.should_render(), |row| {
                    row.child(
                        feedback::chip(zoom::label(zoom::percent(cx)), Tone::Neutral, true, cx)
                            .opacity(zoom_chip.progress),
                    )
                }),
        );
    div()
        .w_full()
        .flex_none()
        // A press on the bar moves the window, and Windows keeps the release
        // of such a press to itself. The text selection of the page would
        // begin with the press and never end: the next turn of the wheel
        // then selected the note from its top to the pointer.
        .on_mouse_down(MouseButton::Left, |_, _, cx| {
            GlobalState::suppress_text_selection(cx);
        })
        .child(bar)
        .into_any_element()
}

/// The widest a line of `page` runs.
fn reading_measure(page: &Page) -> f32 {
    // Notes are prose; everything else is mostly tables and needs room.
    match page {
        Page::Note { .. } => reading::NOTE_MEASURE,
        _ => reading::WIDE_MEASURE,
    }
}

impl AppView {
    /// Whether the page takes the whole window, with no sidebar, toolbar,
    /// tabs or details: Home, the settings, and what shows before a
    /// repository has loaded, so the app does not flash its chrome on the
    /// way to Home.
    fn fills_window(&self) -> bool {
        match self.page {
            Page::Home | Page::Settings(_) => true,
            Page::Message(_) | Page::Notice(_) => !self.notes_loaded,
            _ => false,
        }
    }

    /// Fit the search field's placeholder to the field's width in the last
    /// frame. The field takes what the toolbar leaves, and a long hint in a
    /// narrow field was cut ("Searcl" at 125% zoom).
    fn fit_search_hint(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bounds) = self.suggestions.anchor.get() else {
            return;
        };
        let hint = search_hint(bounds.size.width / px(1.));
        if hint != self.search_hint {
            self.search_hint = hint;
            self.search
                .update(cx, |state, cx| state.set_placeholder(hint, window, cx));
        }
    }

    /// Everything below the title bar: sidebar, toolbar, tabs, page, details.
    fn body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        self.fit_search_hint(window, cx);
        // The pane's surface, unless the page lies on clear margins: then
        // the page brings its own (`on_reading_glass`) and what is above or
        // below it here takes this one.
        let pane = self
            .glass
            .pane(glass::tinted_pane(cx.theme().background, cx));
        let margins = self.reading_side(cx).is_some();
        if self.fills_window() {
            let column = v_flex()
                .flex_1()
                .min_h_0()
                .w_full()
                .when(!margins, |column| column.bg(pane))
                .when(self.busy.is_some(), |column| {
                    column.child(
                        div()
                            .when(margins, |strip| strip.bg(pane))
                            .child(feedback::linear_progress("busy", cx)),
                    )
                })
                .children(
                    self.reconnect_banner(cx)
                        .map(|banner| banner.when(margins, |banner| banner.bg(pane))),
                );
            if let Page::Settings(category) = self.page {
                return column.child(self.settings_frame(category, window, cx));
            }
            // Home has no sidebar to hold the way into the settings, so it
            // is at Home's own foot. The pages shown before a repository
            // has loaded have none: there is nothing to set up yet.
            let home = matches!(self.page, Page::Home);
            return column
                .child(
                    h_flex()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .child(self.page_view(cx)),
                )
                .when(home, |column| {
                    column.child(
                        v_flex()
                            .when(margins, |foot| foot.bg(pane))
                            .child(glass::hairline(cx))
                            .child(h_flex().child(self.settings_entry(cx))),
                    )
                });
        }
        h_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            // A pane keeps its width inside a frame that narrows, so its
            // text does not wrap anew while it slides. The sidebar is held
            // to the frame's right edge and so leaves to the left. Hidden
            // and at rest, a pane is not built at all.
            .when(self.sidebar_shown > 0.0, |row| {
                row.child(
                    div()
                        .flex()
                        .w(px(SIDEBAR_WIDTH * self.sidebar_shown))
                        .h_full()
                        .flex_none()
                        .justify_end()
                        .overflow_hidden()
                        .relative()
                        .child(self.sky_behind(backdrop::SIDEBAR))
                        .child(self.sidebar(cx)),
                )
            })
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child({
                        let view = cx.entity_id();
                        self.toolbar_anchor
                            .track(
                                self.toolbar(cx),
                                // A new width may show more or less of it.
                                move |_, cx| doc_view::notify_after_draw(view, cx),
                            )
                            .w_full()
                    })
                    .when(self.busy.is_some(), |column| {
                        column.child(feedback::linear_progress("busy", cx))
                    })
                    // With tabs turned off there is one view, and no strip.
                    .when(tab_prefs::tabs(cx), |column| column.child(self.tab_bar(cx)))
                    .children(self.reconnect_banner(cx))
                    .child(
                        h_flex()
                            .flex_1()
                            .min_h_0()
                            .child(
                                // The pane: denser glass than the chrome
                                // around it, because it carries the text.
                                h_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .when(!margins, |pane_view| pane_view.bg(pane))
                                    .child(if matches!(self.page, Page::Graph) {
                                        self.graph_view(window, cx)
                                    } else {
                                        self.page_view(cx)
                                    }),
                            )
                            .when(self.details_shown > 0.0, |row| {
                                row.child(
                                    div()
                                        .flex()
                                        .w(px(DETAILS_WIDTH * self.details_shown))
                                        .h_full()
                                        .flex_none()
                                        .overflow_hidden()
                                        .relative()
                                        .child(self.sky_behind(backdrop::DETAILS))
                                        .child(self.details(cx)),
                                )
                            }),
                    ),
            )
    }
}

fn main() {
    // Set `CODEWIKI_MOTION_SCALE` to a number above 1 to stretch every motion
    // by that factor, so that a window capture can catch an animation half
    // way. Read once, before anything moves.
    mui::motion::speed::set(mui::motion::parse_scale(
        std::env::var("CODEWIKI_MOTION_SCALE").ok().as_deref(),
    ));
    // A release build has no console, so nothing the app or GPUI reports
    // would be kept anywhere: every record at Info and above goes to
    // `logs\app.log`, GPUI's own included (it names the graphics adapter it
    // picked), and so does every panic.
    // The level is the one chosen in the settings, unless `CODEWIKI_LOG`
    // names another for this run.
    let level = prefs::read(settings_view::LOG_LEVEL_PREF)
        .and_then(|name| cw_core::logs::level_named(&name))
        .unwrap_or(log::LevelFilter::Info);
    // Error reports start with the log, when the user turned them on.
    let _telemetry = cw_telemetry::init("app", level);
    // Before anything of GPUI: a launch that hands over to the running app
    // ends here, with no window of its own.
    let (to_app, inbox) = async_channel::unbounded();
    let deliver = {
        let to_app = to_app.clone();
        move |request| to_app.try_send(Event::Handover(request)).is_ok()
    };
    match instance::acquire(startup::launch(), deliver) {
        instance::Acquired::HandedOver => return,
        instance::Acquired::Primary(held) => instance::hold(held),
        instance::Acquired::Separate => {}
    }
    // Stopped from the console (an IDE's Stop sends Ctrl+C), the app quits as
    // from the tray, and with it its backend.
    win32::on_console_stop({
        let to_app = to_app.clone();
        move || _ = to_app.try_send(Event::Quit)
    });
    let app = gpui_kit::application().with_assets(icons::AppAssets);
    app.run(move |cx| {
        gpui_kit::init(cx);
        // What the `mui` controls draw in the app's own way: its glass, its
        // brand colors, and the name and logo of a toast's header (the name
        // Windows shows above the app's notifications).
        let mut host = mui::Host {
            name: Some(cw_core::APP_NAME.into()),
            logo: Some(icons::LOGO.into()),
            ..mui::Host::DEFAULT
        };
        glass::lend(&mut host);
        themes::lend(&mut host);
        host.set(cx);
        motion::init(cx);
        backdrop::init(cx);
        tab_prefs::init(cx);
        fonts::register(cx);
        themes::init(cx);
        // After the themes: zoom takes the theme's sizes as they are now as
        // its sizes at 100%.
        zoom::init(cx);
        // Bound to the app, not to a view: the generated page is drawn beside
        // the app's view, and a focused button in it would not reach the
        // view's handlers.
        cx.on_action(|_: &ZoomIn, cx| zoom::step_by(1, cx));
        cx.on_action(|_: &ZoomOut, cx| zoom::step_by(-1, cx));
        cx.on_action(|_: &ZoomReset, cx| zoom::reset(cx));
        cx.bind_keys([
            KeyBinding::new("ctrl-k", TogglePalette, None),
            KeyBinding::new("ctrl-t", NewTab, None),
            KeyBinding::new("ctrl-w", CloseTab, None),
            KeyBinding::new("ctrl-tab", NextTab, None),
            KeyBinding::new("alt-left", GoBack, None),
            KeyBinding::new("ctrl-s", SaveNote, None),
            KeyBinding::new("ctrl-f", FindInNote, None),
            KeyBinding::new("ctrl-b", ToggleSidebar, None),
            KeyBinding::new("ctrl-alt-b", ToggleDetails, None),
            KeyBinding::new("ctrl-,", OpenSettings, None),
            KeyBinding::new("ctrl-=", ZoomIn, None),
            // Ctrl+Shift+= and the keypad's plus arrive as "+".
            KeyBinding::new("ctrl-+", ZoomIn, None),
            KeyBinding::new("ctrl--", ZoomOut, None),
            KeyBinding::new("ctrl-0", ZoomReset, None),
        ]);
        let (window, _) = gpui_kit::open_window(window_options(cx), cx, |window, cx| {
            window.set_window_title(cw_core::APP_NAME);
            // Windows 11 backdrop; older systems ignore it.
            window.set_background_appearance(WindowBackgroundAppearance::MicaBackdrop);
            let slot = Rc::new(doc_view::PageSlot::default());
            let app = cx.new(|cx| {
                let view = AppView::new(slot.clone(), (to_app.clone(), inbox), window, cx);
                // Shortcuts need a focused element to dispatch from.
                window.focus(&view.focus, cx);
                view
            });
            let page = app.read(cx).doc_page.clone();
            let margins = app.read(cx).margins.clone();
            // Closing the window hides it; the app stays in the tray, where
            // Quit ends it. The window is never really closed, so nothing in
            // it is lost: not the page, not unsaved edits. Without a tray
            // icon closing ends the app as it used to, and then unsaved edits
            // keep the window open, with a word, as leaving the page does.
            window.on_window_should_close(cx, {
                let app = app.clone();
                let to_app = to_app.clone();
                move |_, cx| {
                    if app.read(cx).tray.is_some() {
                        // Not here: GPUI is in the middle of this message.
                        return to_app.try_send(Event::Hide).is_err();
                    }
                    app.update(cx, |app, cx| {
                        let leave = app.can_leave();
                        if !leave {
                            cx.notify();
                        }
                        leave
                    })
                }
            });
            // A click on a Windows notification opens the window, and runs
            // the notice's action if it has one.
            cx.on_system_notification_response({
                let to_app = to_app.clone();
                move |response, _| {
                    _ = to_app.try_send(Event::Notification {
                        tag: response.tag.to_string(),
                        action_id: response.action_id.map(|id| id.to_string()),
                    })
                }
            });
            // The backend ends with the app. It finishes what it is doing
            // first (an update of the wiki, say) and then exits by itself;
            // the app does not wait for that. GPUI waits 200 ms for the
            // request itself, so asking a dead backend must fail fast.
            cx.on_app_quit({
                let app = app.clone();
                move |cx| {
                    // A launch from now on is the app itself.
                    instance::release();
                    // GPUI may end the process before `main` drops the
                    // reports' guard: send what is queued now.
                    cw_telemetry::flush();
                    let backend = app.read(cx).backend_to_stop();
                    cx.background_executor().spawn(async move {
                        let Some(backend) = backend else {
                            return;
                        };
                        match backend.shutdown() {
                            Ok(()) => log::info!("asked the backend to stop"),
                            Err(e) => log::warn!("could not ask the backend to stop: {e}"),
                        }
                    })
                }
            })
            .detach();
            // The shell draws the drifting backdrop and its sky, the app over
            // them, and the generated page in the place the app leaves for it.
            let bar = {
                let app = app.clone();
                Box::new(move |window: &mut Window, cx: &mut App| title_bar(&app, window, cx))
            };
            cx.new(|cx| backdrop::Shell::new(app, bar, page, slot, margins, window, cx))
        })
        .expect("failed to open the main window");
        // gpui-kit paints the theme background over the whole window, which
        // hides the backdrop. Clear it; the app's own surfaces are the glass.
        window
            .update(cx, |_, window, cx| {
                gpui_kit::base::Root::update(window, cx, |root, _, cx| {
                    root.style().background = Some(gpui_kit::transparent_black().into());
                    cx.notify();
                });
            })
            .expect("the main window was just opened");
    });
}

// The window's measures are in the screen's pixels.
#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests {
    // Not `super::*`: that brings in GPUI's `test` attribute in place of the
    // standard one.
    use serde_json::json;

    use gpui_kit::{Bounds, DEFAULT_WINDOW_SIZE, Keystroke, point, px, size};

    use super::{
        Repo, SEARCH_HINT, SEARCH_HINT_SHORT, ToolbarFit, first_bounds, min_window_size,
        parse_repos, recent_menu_entries, search_hint, stops_backend_on_quit, toolbar_fit, tray,
        window_title, zoom,
    };

    #[test]
    fn the_window_keeps_its_measures_at_every_zoom() {
        let free = Bounds::new(point(px(0.), px(0.)), size(px(1600.), px(852.)));
        let small = Bounds::new(point(px(0.), px(0.)), size(px(800.), px(500.)));
        for factor in [0.5, 2.0] {
            zoom::at_factor(factor, || {
                assert_eq!(min_window_size(), size(px(960.), px(600.)));
                assert_eq!(first_bounds(free).size.height, px(820.));
                assert_eq!(first_bounds(small).size, size(px(960.), px(600.)));
            });
        }
    }

    #[test]
    fn the_find_card_counts_its_icon_buttons_at_their_size() {
        let (padding, icon) =
            crate::mui::button::icon_button_metrics(crate::mui::button::Scale::Small);
        assert_eq!(super::FIND_ICON_BUTTON, 2.0 * padding + icon);
    }

    #[test]
    fn the_find_card_gives_up_parts_to_stay_in_its_page() {
        use super::{FIND_FIELD_LEAST, FIND_FIELD_MIN_WIDTH, FindCard, find_card};
        let card = |counter, steps, field_min| FindCard {
            counter,
            steps,
            field_min,
        };
        // Every part: the field at its least, the counter and three buttons.
        assert_eq!(FindCard::rest(true, true), 190.0);
        assert_eq!(find_card(900.0), card(true, true, FIND_FIELD_MIN_WIDTH));
        assert_eq!(find_card(340.0), card(true, true, FIND_FIELD_MIN_WIDTH));
        // The two step buttons go first, then the counter.
        assert_eq!(find_card(339.0), card(true, false, FIND_FIELD_MIN_WIDTH));
        assert_eq!(find_card(276.0), card(true, false, FIND_FIELD_MIN_WIDTH));
        assert_eq!(find_card(275.0), card(false, false, FIND_FIELD_MIN_WIDTH));
        assert_eq!(find_card(200.0), card(false, false, FIND_FIELD_MIN_WIDTH));
        // Then the field takes what is left, down to its least.
        assert_eq!(find_card(190.0), card(false, false, 140.0));
        assert_eq!(find_card(60.0), card(false, false, FIND_FIELD_LEAST));
        // Whatever it holds, the card fits in its room until the field is
        // at its least.
        for room in (130..=900).map(|room| room as f32) {
            assert!(find_card(room).min_width() <= room, "room {room}");
        }
    }

    #[test]
    fn the_zoom_keys_parse() {
        for (binding, key) in [
            ("ctrl-=", "="),
            ("ctrl-+", "+"),
            ("ctrl--", "-"),
            ("ctrl-0", "0"),
        ] {
            let keystroke = Keystroke::parse(binding).expect(binding);
            assert!(keystroke.modifiers.control, "{binding}");
            assert_eq!(keystroke.key, key, "{binding}");
        }
    }

    #[test]
    fn the_first_window_stays_inside_the_free_part_of_the_screen() {
        // A 1600x900 screen with a 48 px taskbar at the bottom: the window
        // is as wide as GPUI's default, and less tall than what is free by a
        // margin above and below.
        let free = Bounds::new(point(px(0.), px(0.)), size(px(1600.), px(852.)));
        let window = first_bounds(free);
        assert_eq!(window.size, size(DEFAULT_WINDOW_SIZE.width, px(820.)));
        assert_eq!(window.origin, point(px(32.), px(16.)));

        // A taskbar on the left moves the free area, and the window with it.
        let free = Bounds::new(point(px(60.), px(0.)), size(px(3780.), px(2160.)));
        let window = first_bounds(free);
        assert_eq!(window.size, DEFAULT_WINDOW_SIZE);
        assert!(window.origin.x >= px(60.));
        assert_eq!(
            window.origin.x + window.size.width / 2.0,
            px(60.) + px(3780.) / 2.0
        );
    }

    #[test]
    fn the_repository_list_splits_present_from_missing() {
        let listed = json!([
            {"id": "a1", "name": "alpha", "path": "C:/alpha", "present": true},
            {"id": "z9", "name": "zzzbot", "path": "C:/zzzbot", "present": false},
            // A backend from before `present` was listed.
            {"id": "b2", "name": "beta", "path": "C:/beta"},
            {"name": "no id"}
        ]);
        let (present, missing) = parse_repos(&listed);
        let names = |repos: &[Repo]| repos.iter().map(|r| r.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&present), ["alpha", "beta"]);
        assert_eq!(names(&missing), ["zzzbot"]);
        assert_eq!(missing[0].id, "z9");
        assert!(present.iter().all(|repo| repo.worktree_of.is_none()));
    }

    #[test]
    fn a_linked_worktree_is_known_as_one() {
        let listed = json!([
            {"id": "a1", "name": "alpha", "path": "C:/alpha", "present": true},
            {"id": "w7", "name": "ui-port", "path": "C:/alpha/.claude/worktrees/ui-port",
             "present": true, "worktree_of": "a1"}
        ]);
        let (present, _) = parse_repos(&listed);
        let worktrees: Vec<(&str, Option<&str>)> = present
            .iter()
            .filter(|repo| repo.worktree_of.is_some())
            .map(|repo| (repo.name.as_str(), repo.worktree_of.as_deref()))
            .collect();
        assert_eq!(worktrees, [("ui-port", Some("a1"))]);
    }

    #[test]
    fn closing_stops_a_local_backend_only_and_not_during_an_update() {
        assert!(stops_backend_on_quit(false, false));
        // One named by CODEWIKI_URL is not this app's to stop.
        assert!(!stops_backend_on_quit(true, false));
        // An update has stopped it, and may have started the next one.
        assert!(!stops_backend_on_quit(false, true));
    }

    #[test]
    fn the_toolbar_gives_up_labels_before_it_runs_past_its_edge() {
        // A 1600x900 screen at 100%: room for every label.
        assert_eq!(toolbar_fit(1256.0, false), ToolbarFit::Full);
        // A window about 1000 px wide with the sidebar shown, at 100% and at
        // 125%, where Sync, Review and To explain were cut off.
        assert_eq!(toolbar_fit(712.0, false), ToolbarFit::Compact);
        assert_eq!(toolbar_fit(570.0, false), ToolbarFit::Compact);
        // Narrower still: Graph and Hotspots go too.
        assert_eq!(toolbar_fit(480.0, false), ToolbarFit::Tight);
        // The update button needs room of its own.
        assert_eq!(toolbar_fit(1000.0, true), ToolbarFit::Compact);
    }

    #[test]
    fn the_search_hint_shortens_with_its_field_and_is_never_cut() {
        assert_eq!(search_hint(400.0), SEARCH_HINT);
        assert_eq!(search_hint(200.0), SEARCH_HINT_SHORT);
        // About what the field had at 125% zoom in a 1536 px window, where
        // the whole hint read "Searcl".
        assert_eq!(search_hint(90.0), "");
    }

    #[test]
    fn the_title_names_the_repository_except_on_home() {
        // "CodeWiki", or "CodeWiki Dev" in a debug build.
        let app = cw_core::APP_NAME;
        assert_eq!(
            window_title(Some("cw-core"), false),
            format!("{app} — cw-core")
        );
        // Home belongs to no repository, though one stays open behind it.
        assert_eq!(window_title(Some("cw-core"), true), app);
        assert_eq!(window_title(None, false), app);
    }

    fn repo(id: &str, path: &str) -> Repo {
        Repo {
            id: id.into(),
            name: id.into(),
            path: path.into(),
            worktree_of: None,
        }
    }

    #[test]
    fn open_recent_lists_registered_projects_newest_first_without_the_open_one() {
        let repos = [
            repo("a", r"C:\code\a"),
            repo("b", r"D:\b"),
            repo("c", r"C:\c"),
        ];
        // A folder no longer registered is left out.
        let recent = [r"D:\b", r"C:\gone", r"C:\code\a", r"C:\c"].map(String::from);
        assert_eq!(
            recent_menu_entries(&recent, &repos, Some("a")),
            [
                ("b".to_string(), r"b  (D:)".to_string()),
                ("c".to_string(), r"c  (C:)".to_string()),
            ]
        );
        let ids: Vec<String> = recent_menu_entries(&recent, &repos, None)
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        assert_eq!(ids, ["b", "a", "c"]);
        // A project never opened in the app is not recent.
        assert!(recent_menu_entries(&[], &repos, None).is_empty());
    }

    #[test]
    fn open_recent_lists_as_many_as_the_tray() {
        let repos: Vec<Repo> = (0..12)
            .map(|n| repo(&format!("r{n}"), &format!(r"C:\p\r{n}")))
            .collect();
        let recent: Vec<String> = repos.iter().map(|repo| repo.path.clone()).collect();
        let rows = recent_menu_entries(&recent, &repos, Some("r0"));
        assert_eq!(rows.len(), tray::RECENT_ROWS);
        assert_eq!(rows[0].0, "r1");
    }
}
