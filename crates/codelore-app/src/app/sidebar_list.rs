//! The list of the sidebar: the tree of notes, by folder (`sidebar_tree`) or
//! by feature (`sidebar_features`), as rows.
//!
//! Only the rows in view are drawn (`long_list`). A folder's row and the
//! rows under it stand in one flat list, so that a folder of a thousand notes
//! costs no more than one of ten; while a folder opens or closes, its rows
//! are in a box that grows or shrinks.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;

use crate::long_list::{self, LongList, Part};
use crate::sidebar_tree::{BACKSTAGE, Content, Folder, Kind, Row, Zone};
use crate::*;

/// `list.rs`, `SUBHEADER_HEIGHT`: the heading over a zone.
const HEADING_HEIGHT: f32 = 48.0;
/// `list.rs`, `INSET`, `PADDING`, `INDENT`, `ICON`, `ICON_GAP` and `FONT`:
/// the measures that say how much room a row leaves its label.
const ROW_SIDES: f32 = 2.0 * (8.0 + 8.0);
const INDENT: f32 = 16.0;
const ICON: f32 = 20.0;
const ICON_GAP: f32 = 12.0;
const FONT: f32 = 14.0;
/// Between the number of a folder's notes and its arrow.
const COUNT_GAP: f32 = 4.0;
/// Under the last row.
const FOOT: f32 = 8.0;
/// Over the folder behind the scenes, which has no heading.
const BACKSTAGE_GAP: f32 = 12.0;

/// How high the heading over `zone` is. By feature there is one list, under
/// one heading that stands close to the row of the first page.
fn heading(zone: &Zone, by_feature: bool) -> f32 {
    match (zone.name, by_feature) {
        (BACKSTAGE, true) => 0.0,
        (BACKSTAGE, false) => BACKSTAGE_GAP,
        (_, true) => list::ROW_HEIGHT,
        (_, false) => HEADING_HEIGHT,
    }
}

/// What the rows of one frame are drawn from.
struct Frame<'a> {
    /// The note on show.
    current: &'a str,
    /// The feature on show.
    feature: Option<&'a str>,
    /// The note the keys highlight in a filtered list.
    keyed: Option<&'a str>,
    /// The note whose menu is open.
    menu_on: &'a str,
    /// The folder whose menu is open, and whether it is behind the scenes.
    menu_folder: Option<&'a (String, bool)>,
    /// Whether a menu is open, of a row or of a tab.
    menu: bool,
    /// Whether the filter holds text.
    filtering: bool,
    /// How much of each folder's rows shows, from 0 (closed) to 1 (open);
    /// a folder inside a closed one is not in it.
    shown: HashMap<&'a str, f32>,
    /// The row the keyboard was on in the last frame.
    focused: Option<SharedString>,
}

impl Frame<'_> {
    fn shown(&self, folder: &Folder) -> f32 {
        self.shown.get(folder.id.as_str()).copied().unwrap_or(0.0)
    }

    /// How high `content` is drawn.
    fn height(&self, content: &Content) -> f32 {
        let folders = content.every_folder();
        let rows = content.before.len() + content.after.len() + folders.count();
        let inner = |folder: &Folder| match self.shown(folder) {
            0.0 => 0.0,
            shown => shown * self.height(&folder.content),
        };
        rows as f32 * list::ROW_HEIGHT + content.every_folder().map(inner).sum::<f32>()
    }
}

/// The rows as elements, each gap as an empty box.
fn elements(rows: LongList<AnyElement>) -> Div {
    v_flex().children(rows.finish().into_iter().map(|part| match part {
        Part::Gap(height) => div().h(px(height)).flex_shrink_0().into_any_element(),
        Part::Item(row) => row,
    }))
}

impl AppView {
    /// The notes of the sidebar, by feature or by zone and folder, as the
    /// filter leaves them.
    pub(crate) fn sidebar_list(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let current = match &self.page {
            Page::Note { path, .. } => path.as_str(),
            _ => "",
        };
        let notes = self.sidebar_notes();
        let filter = self.sidebar_filter.read(cx).value().to_string();
        let filtering = !filter.trim().is_empty();
        let zones = self.sidebar_zones(&notes, &filter);
        let by_feature = self.by_feature().is_some();
        if filtering && zones.is_empty() {
            return v_flex().pb(px(FOOT)).child(
                surfaces::text(
                    Variant::Body2,
                    format!("No notes match “{}”", filter.trim()),
                )
                .px_4()
                .py_3()
                .text_color(cx.theme().muted_foreground),
            );
        }
        let menu_folder = match self.context_menu.as_ref().map(|menu| &menu.target) {
            Some(MenuTarget::Folder { folder, backstage }) => Some((folder.clone(), *backstage)),
            _ => None,
        };
        let mut frame = Frame {
            menu_folder: menu_folder.as_ref(),
            current,
            feature: self.feature_on_show(),
            keyed: self.filter_highlight(),
            // The row whose menu is open is marked while it is.
            menu_on: match self.context_menu.as_ref().map(|menu| &menu.target) {
                Some(MenuTarget::Note(path)) => path.as_str(),
                _ => "",
            },
            menu: self.context_menu.is_some(),
            filtering,
            focused: self.sidebar_focus.id.take(),
            shown: HashMap::new(),
        };
        for zone in &zones {
            self.measure(&zone.content, &mut frame, window, cx);
        }

        // The first page is no note, which the filter looks for.
        let first_page = by_feature && !filtering;
        let height = zones
            .iter()
            .map(|zone| heading(zone, by_feature) + frame.height(&zone.content))
            .sum::<f32>()
            + if first_page { list::ROW_HEIGHT } else { 0.0 }
            + FOOT;
        // The list is as high as the window at most. Its own height is known
        // only from the last frame, and a window that grew shows more.
        let shown = window.viewport_size().height / px(1.);
        let offset = -(self.sidebar_scroll.offset().y / px(1.));
        let view = long_list::view(offset, shown, height);

        let mut rows = LongList::new(0.0, view);
        if first_page {
            rows.push(list::ROW_HEIGHT, false, |_, _| {
                self.first_page_row(&frame, window, cx)
            });
        }
        for zone in &zones {
            let label = if zone.name.is_empty() {
                "Wiki".to_string()
            } else {
                zone_label(zone.name)
            };
            let height = heading(zone, by_feature);
            rows.push(height, false, |_, _| match zone.name {
                // The folder under it is its own heading.
                BACKSTAGE => div().h(px(height)).into_any_element(),
                _ => list::subheader(label, cx).h(px(height)).into_any_element(),
            });
            self.content_rows(&zone.content, 0, &frame, &mut rows, window, cx);
        }
        elements(rows).pb(px(FOOT))
    }

    /// Find how far each folder of `content` is open in this frame, and
    /// those inside it while it shows any of its rows.
    fn measure<'a>(
        &self,
        content: &'a Content,
        frame: &mut Frame<'a>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for folder in content.every_folder() {
            let open = sidebar_tree::drawn_open(&self.folders, &folder.id, frame.filtering);
            let id = ElementId::Name(format!("folder-shown:{}", folder.id).into());
            let shown = mui::motion::drawer(id, open, window, cx);
            if shown > 0.0 {
                frame.shown.insert(&folder.id, shown);
                self.measure(&folder.content, frame, window, cx);
            }
        }
    }

    /// Add the rows of `content`, `level` folders deep, to `rows`.
    fn content_rows(
        &self,
        content: &Content,
        level: usize,
        frame: &Frame,
        rows: &mut LongList<AnyElement>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for row in &content.before {
            self.push_note(row, level, frame, rows, window, cx);
        }
        for folder in &content.folders {
            self.folder_rows(folder, level, frame, rows, window, cx);
        }
        for row in &content.after {
            self.push_note(row, level, frame, rows, window, cx);
        }
        if let Some(rest) = &content.rest {
            self.folder_rows(rest, level, frame, rows, window, cx);
        }
    }

    /// Add the row of `folder` and as much of what it holds as shows.
    fn folder_rows(
        &self,
        folder: &Folder,
        level: usize,
        frame: &Frame,
        rows: &mut LongList<AnyElement>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = frame.shown(folder);
        let revealed = self.revealed(&folder.id).is_some();
        rows.push(list::ROW_HEIGHT, revealed, |_, _| {
            self.folder_row(folder, level, shown, frame, window, cx)
        });
        if shown >= 1.0 {
            self.content_rows(&folder.content, level + 1, frame, rows, window, cx);
        } else if shown > 0.0 {
            let height = shown * frame.height(&folder.content);
            // A row to scroll to may be in it, and is drawn to be found.
            rows.push(height, self.reveal.is_some(), |at, view: &Range<f32>| {
                let mut inner = LongList::new(at, view.clone());
                self.content_rows(&folder.content, level + 1, frame, &mut inner, window, cx);
                // Its height is known, so nothing is measured: a reveal
                // that measures shows nothing in its first frame.
                div()
                    .h(px(height))
                    .flex_shrink_0()
                    .overflow_hidden()
                    .child(elements(inner))
                    .into_any_element()
            });
        }
    }

    /// Where the row `row` (a note's path or a folder's id) says its place,
    /// while the list follows it (`follow_row`).
    fn revealed(&self, row: &str) -> Option<list::Placed> {
        let reveal = self.reveal.as_ref().filter(|reveal| reveal.row == row)?;
        Some(reveal.placed.clone())
    }

    fn push_note(
        &self,
        row: &Row,
        level: usize,
        frame: &Frame,
        rows: &mut LongList<AnyElement>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let placed = self.revealed(row.note.path);
        rows.push(list::ROW_HEIGHT, placed.is_some(), |_, _| {
            self.note_row(row, level, placed, frame, window, cx)
        });
    }

    /// The row of the first page, over the features.
    fn first_page_row(
        &self,
        frame: &Frame,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = SharedString::from("first-page");
        let name = self.project_name();
        let (holder, followed) = self.follow_focus(&id, frame, window, cx);
        let button = ListItemButton::new(id.clone(), name.clone())
            .icon(icons::HOME)
            .tint(icons::tint(icons::HOME, cx))
            .selected(matches!(self.page, Page::Features))
            .placed(followed)
            .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                this.open_features_page(Page::Features, event.modifiers().control, cx)
            }));
        let row = whole_name(id, &name, 0.0, frame.menu, button, window, cx);
        div().track_focus(&holder).child(row).into_any_element()
    }

    fn note_row(
        &self,
        row: &Row,
        level: usize,
        placed: Option<list::Placed>,
        frame: &Frame,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let note = row.note;
        let path = note.path.to_string();
        let pressed = path.clone();
        let view = cx.entity().downgrade();
        let icon = match note.title {
            "_index" => icons::OVERVIEW,
            WIKI_MAP => icons::MAP,
            _ => icons::NOTE,
        };
        let id = SharedString::from(format!("note:{}", note.path));
        let selected = note.path == frame.current;
        let (holder, followed) = self.follow_focus(&id, frame, window, cx);
        let button = ListItemButton::new(id.clone(), row.label().to_string())
            .found(row.matched.clone())
            .icon(icon)
            .tint(icons::tint(icon, cx))
            .level(level)
            .selected(selected)
            .highlighted(
                (!frame.menu_on.is_empty() && note.path == frame.menu_on)
                    || frame.keyed == Some(note.path),
            )
            .placed(placed.or(followed))
            // Ctrl+click opens the note in a tab of its own.
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                this.open_note_for_user(path.clone(), event.modifiers().control, cx)
            }))
            .on_secondary(move |button, at, window, cx| {
                _ = view.update(cx, |this, cx| {
                    this.note_secondary(pressed.clone(), button, at, window, cx)
                });
            });
        let taken = INDENT * level as f32;
        let row = whole_name(id, row.label(), taken, frame.menu, button, window, cx);
        div().track_focus(&holder).child(row).into_any_element()
    }

    fn folder_row(
        &self,
        folder: &Folder,
        level: usize,
        shown: f32,
        frame: &Frame,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let icon = match folder.kind {
            Kind::Folder => icons::Tinted::of(icons::FOLDER),
            Kind::Backstage => icons::Tinted::of(icons::BACKSTAGE),
            Kind::More => icons::Tinted {
                icon: icons::MORE,
                hue: None,
            },
            Kind::Feature(icon) => icon,
        };
        let count = folder.notes.to_string();
        let id = SharedString::from(format!("folder:{}", folder.id));
        let (holder, followed) = self.follow_focus(&id, frame, window, cx);
        let button = ListItemButton::new(id.clone(), folder.name.clone())
            .placed(self.revealed(&folder.id).or(followed))
            .found(folder.matched.clone())
            .icon(icon.icon)
            .tint(icon.tint(cx))
            .level(level)
            .trailing(
                h_flex()
                    .flex_shrink_0()
                    .gap(px(COUNT_GAP))
                    .text_xs()
                    .text_color(muted)
                    .child(count.clone())
                    // The arrow turns as the rows slide in.
                    .child(
                        Icon::new(icons::EXPAND)
                            .with_size(px(ICON))
                            .text_color(muted)
                            .rotate(radians(std::f32::consts::PI * shown)),
                    ),
            );
        let button = match folder.kind {
            Kind::Feature(_) => self.feature_button(button, folder, frame, cx),
            _ if frame.filtering => button,
            _ => {
                let (folder_id, joined) = (folder.id.clone(), folder.joined.clone());
                button.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.toggle_folder(&folder_id, &joined, cx)
                }))
            }
        };
        // Only a folder of the code can be placed.
        let button = match sidebar_tree::vault_folder(folder) {
            Some((path, backstage)) if sidebar_tree::place(path).0 == "01-Core" => {
                let (view, place) = (cx.entity().downgrade(), (path.to_string(), backstage));
                button
                    .highlighted(frame.menu_folder == Some(&place))
                    .on_secondary(move |button, at, window, cx| {
                        _ = view.update(cx, |this, cx| {
                            this.folder_secondary(place.clone(), button, at, window, cx)
                        });
                    })
            }
            _ => button,
        };
        let count = text_width(&count, 12.0, window, cx);
        let trailing = ICON_GAP + count + COUNT_GAP + ICON;
        let taken = INDENT * level as f32 + trailing;
        let row = whole_name(id, &folder.name, taken, frame.menu, button, window, cx);
        div().track_focus(&holder).child(row).into_any_element()
    }

    /// `button` as the row of the feature `folder`: a press shows its page,
    /// with Ctrl or the middle button in a tab of its own, as a note's does.
    fn feature_button(
        &self,
        button: ListItemButton,
        folder: &Folder,
        frame: &Frame,
        cx: &Context<Self>,
    ) -> ListItemButton {
        let (name, id) = (folder.name.clone(), folder.id.clone());
        let (view, pressed) = (cx.entity().downgrade(), name.clone());
        button
            .selected(frame.feature == Some(folder.name.as_str()))
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                this.press_feature(&name, &id, event.modifiers().control, cx)
            }))
            .on_secondary(move |button, _, _, cx| {
                if button == MouseButton::Middle {
                    _ = view.update(cx, |this, cx| this.open_feature(&pressed, true, cx));
                }
            })
    }

    /// Scroll the list to the row `id` when the keyboard has just moved the
    /// focus to it: only the rows around the view are drawn, and Tab finds
    /// no other. Returns what tells that the focus is in the row, for the
    /// element around it, and where the row is to say its place.
    fn follow_focus(
        &self,
        id: &SharedString,
        frame: &Frame,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (FocusHandle, Option<list::Placed>) {
        let key = ElementId::NamedChild(ElementId::Name(id.clone()).into(), "holder".into());
        let holder = window
            .use_keyed_state(key, cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        if !window.last_input_was_keyboard() || !holder.contains_focused(window, cx) {
            return (holder, None);
        }
        let row = self.sidebar_focus.row.clone();
        self.sidebar_focus.id.replace(Some(id.clone()));
        if frame.focused.as_ref() != Some(id) {
            row.set(None);
            self.scroll_to_row(row.clone(), window);
        }
        (holder, Some(row))
    }
}

/// The row of the list that the keyboard is on.
#[derive(Default)]
pub(crate) struct FocusedRow {
    id: RefCell<Option<SharedString>>,
    row: list::Placed,
}

/// `row` with a tooltip that shows its `label` whole when the row cuts it
/// off; `taken` is the room its indent and its far end take. While a `menu`
/// is open there is none: it would lie over the menu of that row.
fn whole_name(
    id: SharedString,
    label: &str,
    taken: f32,
    menu: bool,
    row: ListItemButton,
    window: &mut Window,
    cx: &App,
) -> AnyElement {
    let room = SIDEBAR_WIDTH - 1.0 - ROW_SIDES - ICON - ICON_GAP - taken;
    if text_width(label, FONT, window, cx) <= room {
        return row.into_any_element();
    }
    div()
        .id(ElementId::NamedChild(
            ElementId::Name(id).into(),
            "whole".into(),
        ))
        .when(!menu, |row| {
            row.tooltip(feedback::tooltip(label.to_string()))
        })
        .child(row)
        .into_any_element()
}

/// How wide the app's font sets `text` at `size`, in the weight of a
/// selected row, the widest it can be.
fn text_width(text: &str, size: f32, window: &mut Window, cx: &App) -> f32 {
    thread_local! {
        /// The same few rows are asked for in every frame.
        static WIDTHS: RefCell<HashMap<(String, u32), f32>> = RefCell::new(HashMap::new());
    }
    let key = (text.to_string(), size.to_bits());
    if let Some(width) = WIDTHS.with_borrow(|widths| widths.get(&key).copied()) {
        return width;
    }
    let mut font = font(cx.theme().font_family.clone());
    font.weight = FontWeight::SEMIBOLD;
    let run = TextRun {
        len: text.len(),
        font,
        color: cx.theme().foreground,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window
        .text_system()
        .shape_line(text.to_string().into(), px(size), &[run], None);
    let width = line.width() / px(1.);
    WIDTHS.with_borrow_mut(|widths| {
        // Names of repositories long closed.
        if widths.len() > 20_000 {
            widths.clear();
        }
        widths.insert(key, width);
    });
    width
}
