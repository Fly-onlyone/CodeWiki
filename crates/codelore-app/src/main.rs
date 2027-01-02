//! CodeLore desktop app.
//!
//! A native viewer for the vault and the live index. All data comes from the
//! backend over HTTP; this binary links none of the engine crates. The one
//! thing it does outside the backend is update its own installation
//! (`cl-update`).

// Release builds are a GUI app: no console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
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
mod efficiency;
mod entrances;
mod features;
mod find;
mod fonts;
mod glass;
mod graph;
mod icons;
mod identity;
mod illustration;
mod instance;
mod legacy_entries;
mod live;
mod long_list;
mod markdown;
mod motion;
mod mui;
mod names;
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
mod sidebar_features;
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

use cl_client::{Backend, encode};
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

use app::*;
use doc::{Action, Doc};
use entrances::AppEntrances as _;
use markdown::NOTE_SCHEME;
use mui::autocomplete::{Choice, Group, Listbox};
use mui::button::{Button, IconButton};
use mui::feedback::{self, Tone};
use mui::list::{self, ListItemButton};
use mui::menu::{AnchorBounds, Menu, MenuItem, MenuSection};
use mui::motion::{Enter, EnterExt as _, EnterPresets as _};
use mui::surfaces;
use mui::tabs::{Tab as TabItem, Tabs};
use mui::text_field::TextField;
use mui::tokens::Variant;
use names::{note_name, zone_label};
use palette::Command;
use panes::Pane;
use zoom::px;

actions!(
    codelore,
    [
        TogglePalette,
        NewTab,
        CloseTab,
        NextTab,
        PrevTab,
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
    let el = on::<PrevTab, _>(el, &view, |this, _, cx| this.prev_tab(cx));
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
/// taken for an installed CodeLore's.
const APP_IDENTITY: &str = if cl_core::DEV_BUILD {
    "CodeLore.App.Dev"
} else {
    "CodeLore.App"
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

/// The name the app shows for the note whose file name, without ".md", is
/// `stem`: the wiki map and a folder's overview have file names a reader
/// should not see.
pub(crate) fn note_label(stem: &str) -> &str {
    match stem {
        WIKI_MAP => "Wiki map",
        "_index" => "Overview",
        stem => stem,
    }
}

/// Where the app goes once a repository's notes have loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Landing {
    /// Stay on the current page.
    Stay,
    /// The app has just started: the view the second argument names, or
    /// Home; the first page when "Open the last repository" is on.
    Startup,
    /// The user picked the repository: its first page
    /// (`AppView::open_first_page`).
    FirstPage,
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
    /// A button went down on the tray icon: the user is about to use the
    /// app, so it wakes from efficiency mode before its menu opens.
    TrayTouched,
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

impl Event {
    /// Whether it shows that someone wants the app now, so that it wakes
    /// from efficiency mode before it carries the event out. The window back
    /// on screen wakes it by itself (`efficiency::visibility`).
    fn is_use(&self) -> bool {
        match self {
            Event::Handover(_) | Event::TrayTouched | Event::Menu(_) => true,
            Event::Hide | Event::Show | Event::Quit | Event::Notification { .. } => false,
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
struct NoteInfo {
    path: String,
    title: String,
    state: String,
    /// It is about code that is no part of the product, and is listed
    /// behind the scenes.
    backstage: bool,
    /// It is the flow that starts the app, the first of the flows.
    leads: bool,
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
    /// The sidebar's row of this folder of the vault, and whether it is
    /// behind the scenes.
    Folder { folder: String, backstage: bool },
}

/// A menu that a right-click opened where the pointer was.
struct ContextMenu {
    target: MenuTarget,
    at: Point<Pixels>,
    /// The row the keys act on.
    highlight: usize,
}

/// A note or a feature being shown in the sidebar (`follow_row`).
struct Reveal {
    /// The note's vault path, or the id of the feature's folder.
    row: String,
    /// Where its row was drawn in the last frame.
    placed: list::Placed,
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
    /// Move a folder of the vault behind the scenes, or back to the code.
    Place {
        folder: String,
        behind: bool,
    },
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
    /// What the software of the open repository does, feature by feature.
    /// Built from the app's state on every frame, as Home is.
    Features,
    /// The feature with this name, built on every frame too. One that is gone
    /// from the list gives way to the page of them all.
    Feature(String),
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
    /// Open the editor on the note a start argument asked for, once it has
    /// loaded: the page's serial when it was asked, which every page that
    /// loads later counts up. An app that was already open shows another note
    /// until then.
    pending_edit: Option<usize>,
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
    /// The backend's `notes_rev` for which `waiting` and the note list were
    /// last asked again.
    rev_seen: Option<u64>,
    /// The backend's `notes_rev` the app knew when it asked for the notes it
    /// shows; `None` when it knew none. A later number may come with the
    /// same notes, never an earlier one with other notes: by it a list that
    /// is out of date is told from one nobody said had changed
    /// (`status::missing`).
    list_rev: Option<u64>,
    /// The lookup of `waiting` under way; a newer one replaces it.
    waiting_task: Option<Task<()>>,
    /// How many notes auto explaining explains in a session, or `None` while
    /// it is off; read when the Waiting notes page opens.
    auto_explain: Option<cl_core::auto_explain::Count>,
    focus: FocusHandle,
    /// What has the focus and was not drawn in the last frame, and for how
    /// many more frames it may stay so (`tabs::focus_adrift`).
    focus_adrift: Option<(FocusHandle, u8)>,
    /// What had the focus when the palette opened, which gets it back when
    /// the palette closes with nothing chosen.
    palette_return: Option<FocusHandle>,
    /// What had the focus and was drawn, as last seen before a frame.
    focus_drawn: Option<FocusHandle>,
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
    sidebar_focus: app::FocusedRow,
    /// A note to show in the sidebar: its folder opens and the list scrolls
    /// to its row.
    reveal: Option<Reveal>,
    /// What the open repository's software does, as the backend says; `None`
    /// until it answered, and from one that does not know the route.
    features: Option<features::View>,
    /// Whether the user wants the sidebar by feature or by folder; `None`
    /// until they chose.
    sidebar_chosen: Option<features::Sidebar>,
    /// Which of the open repository's folders the sidebar shows open, in
    /// either view.
    folders: sidebar_tree::Tree,
    /// The note last shown, or the folder of the feature. When the note on
    /// show changes (a note opened, Back or Forward, another tab) its folder
    /// opens; the same note shown again (a reload, a sync) does not reopen a
    /// folder closed since (`sidebar_tree::opens_folder`).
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
    /// The label of the newest work under way, for the busy line.
    busy: Option<String>,
    /// The work `AppView::run` has under way.
    runs: app::Runs,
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
    /// Whether Home was just opened: on a frame, which has the window, its
    /// search is emptied and takes the focus.
    home_opening: HomeOpening,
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
    palette: cl_mermaid::Palette,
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
    /// Whether the details pane makes way for the open proposal in this
    /// frame (`review_view::details_make_way`); `details_open` stays.
    details_make_way: bool,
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

/// How the app's window opens: at GPUI's default size, cut to what the screen
/// has free of the taskbar, in the middle of that. GPUI itself measures
/// against the whole screen, so on a screen less tall than its default the
/// bottom of the window lay under the taskbar.
fn window_options(cx: &App) -> WindowOptions {
    let mut options = TitleBar::window_options();
    let free = cx.primary_display().map(|display| display.visible_bounds());
    options.window_min_size = Some(min_window_size(free.map(|free| free.size)));
    // Started for the tray (`--tray`, as Windows starts the app at sign-in):
    // the window is made, so that the app is whole, but not shown. A click
    // on the tray icon shows it.
    let in_tray = startup::launch().tray;
    options.show = !in_tray;
    options.focus = !in_tray;
    if let Some(free) = free {
        options.window_bounds = Some(WindowBounds::Windowed(first_bounds(free)));
    }
    options
}

/// The smallest the window may be made: [`MIN_WINDOW`], or less on a screen
/// whose free area (`free`) is smaller, such as a small screen at 150 %.
/// The window's own measures are the screen's pixels, whatever the zoom.
#[allow(clippy::disallowed_methods)]
fn min_window_size(free: Option<Size<Pixels>>) -> Size<Pixels> {
    let least = size(gpui_kit::px(MIN_WINDOW.0), gpui_kit::px(MIN_WINDOW.1));
    free.map_or(least, |free| least.min(&free))
}

/// The first window's place on a screen whose free area is `free`: GPUI's
/// default size, or what the free area holds with a margin around it, never
/// less than [`MIN_WINDOW`] unless the free area itself is less. It always
/// lies inside the free area.
// The screen's pixels, whatever the zoom.
#[allow(clippy::disallowed_methods)]
fn first_bounds(free: Bounds<Pixels>) -> Bounds<Pixels> {
    let room = size(
        (free.size.width - gpui_kit::px(2.0 * SCREEN_MARGIN)).max(gpui_kit::px(MIN_WINDOW.0)),
        (free.size.height - gpui_kit::px(2.0 * SCREEN_MARGIN)).max(gpui_kit::px(MIN_WINDOW.1)),
    )
    .min(&free.size);
    let fitted = DEFAULT_WINDOW_SIZE.min(&room);
    let centre = free.center();
    Bounds::new(
        point(
            (centre.x - fitted.width / 2.0).max(free.origin.x),
            (centre.y - fitted.height / 2.0).max(free.origin.y),
        ),
        fitted,
    )
}

/// [`first_bounds`] on the main screen as it is now, in Windows' pixels: where
/// a window goes that lies beside every screen.
fn first_place(cx: &App) -> Option<win32::Area> {
    let free = cx.primary_display()?.visible_bounds();
    Some(in_screen_pixels(
        first_bounds(free),
        free,
        win32::main_work_area()?,
    ))
}

/// `bounds`, which lie in a screen's free area, in Windows' pixels. That area
/// is `free` in GPUI's and `work` in Windows', so the two say the scale.
fn in_screen_pixels(
    bounds: Bounds<Pixels>,
    free: Bounds<Pixels>,
    work: win32::Area,
) -> win32::Area {
    let scale = (work.right - work.left) as f32 / f32::from(free.size.width);
    let scaled = |length: Pixels| (f32::from(length) * scale).round() as i32;
    let left = work.left + scaled(bounds.origin.x - free.origin.x);
    let top = work.top + scaled(bounds.origin.y - free.origin.y);
    win32::Area {
        left,
        top,
        right: left + scaled(bounds.size.width),
        bottom: top + scaled(bounds.size.height),
    }
}

/// How long stopping the backends may take as the app quits, within the
/// 200 ms GPUI gives every quit handler together.
const QUIT_STOP_BUDGET: std::time::Duration = std::time::Duration::from_millis(150);

/// Whether ending the app also stops the backend. `remote` says that the
/// backend is the one `CODELORE_URL` names; `installing` that an update is
/// being installed or waits for a restart.
fn stops_backend_on_quit(remote: bool, installing: bool) -> bool {
    !remote && !installing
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
/// The room under the sidebar's filter field, and the height of its row:
/// the field and that room.
const FILTER_ROW_GAP: f32 = 8.0;
const FILTER_ROW_HEIGHT: f32 = mui::text_field::HEIGHT + FILTER_ROW_GAP;

fn main() {
    // Before anything opens a file in the data folders: a user of CodeWiki
    // has them under the old names, which are renamed once here. Patiently:
    // CodeWiki 0.10's updater starts this app before the old one has ended.
    cl_core::paths::move_legacy_folders_patiently();
    // Set `CODELORE_MOTION_SCALE` to a number above 1 to stretch every motion
    // by that factor, so that a window capture can catch an animation half
    // way. Read once, before anything moves.
    mui::motion::speed::set(mui::motion::parse_scale(
        cl_core::env::var("MOTION_SCALE").as_deref(),
    ));
    // A release build has no console, so nothing the app or GPUI reports
    // would be kept anywhere: every record at Info and above goes to
    // `logs\app.log`, GPUI's own included (it names the graphics adapter it
    // picked), and so does every panic.
    // The level is the one chosen in the settings, unless `CODELORE_LOG`
    // names another for this run.
    let level = prefs::read(settings_view::LOG_LEVEL_PREF)
        .and_then(|name| cl_core::logs::level_named(&name))
        .unwrap_or(log::LevelFilter::Info);
    // Error reports start with the log, when the user turned them on.
    let _telemetry = cl_telemetry::init("app", level);
    win32::set_normal_priority();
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
        init_app(cx);
        open_main_window(to_app, inbox, cx);
    });
}

/// Sets up what the app's window draws with: the `mui` host, the motion,
/// the themes, the fonts and the zoom, and the keys bound to the app.
fn init_app(cx: &mut App) {
    gpui_kit::init(cx);
    // What the `mui` controls draw in the app's own way: its glass, its
    // brand colors, and the name and logo of a toast's header (the name
    // Windows shows above the app's notifications).
    let mut host = mui::Host {
        name: Some(cl_core::APP_NAME.into()),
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
        KeyBinding::new("ctrl-shift-tab", PrevTab, None),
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
}

/// Opens the app's window, with the app's view, the shell that draws it,
/// and what closing the window, a notification and quitting do.
fn open_main_window(
    to_app: async_channel::Sender<Event>,
    inbox: async_channel::Receiver<Event>,
    cx: &mut App,
) {
    let opened = gpui_kit::open_window(window_options(cx), cx, move |window, cx| {
        window.set_window_title(cl_core::APP_NAME);
        // gpui-kit paints the theme background over the whole window, which
        // hides the backdrop. Clear it; the app's own surfaces are the glass.
        // gpui-kit makes its root once this returns, and the window shows no
        // frame before what is deferred here has run.
        window.defer(cx, |window, cx| {
            gpui_kit::base::Root::update(window, cx, |root, _, cx| {
                root.style().background = Some(gpui_kit::transparent_black().into());
                cx.notify();
            });
        });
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
        // the app does not wait for that. GPUI gives the quit 200 ms in
        // all, so the requests run in the quit's future, within
        // `QUIT_STOP_BUDGET`: a backend this app started that does not
        // agree in time (suspended, hung) is ended.
        cx.on_app_quit({
            let app = app.clone();
            move |cx| {
                // A launch from now on is the app itself.
                instance::release();
                // GPUI may end the process before `main` drops the
                // reports' guard: send what is queued now.
                cl_telemetry::flush();
                let backend = app.read(cx).backend_to_stop();
                // Every backend this app started, not only the one in use:
                // a replaced one that still runs too.
                let stops = stops_backend_on_quit(
                    cl_client::uses_remote(),
                    app.read(cx).update.installing(),
                );
                cx.background_executor().spawn(async move {
                    if stops {
                        cl_client::stop_on_quit(backend.as_ref(), QUIT_STOP_BUDGET);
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
    });
    // The window opens once this frame is done; dropping the task would
    // cancel it.
    cx.spawn(async move |_| {
        opened.await.expect("failed to open the main window");
    })
    .detach();
}
