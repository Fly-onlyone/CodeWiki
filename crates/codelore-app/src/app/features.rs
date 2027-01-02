//! What the app does with the features of the open repository: which view the
//! sidebar has, the pages of the features, and the switch between the views.

use crate::features::Sidebar;
use crate::mui::base::{Base, Ink, OnClick, focus_ring};
use crate::mui::interaction;
use crate::*;

/// The switch in the sidebar: its height, the room beside it and under it,
/// and the icon and the text of a half.
const SWITCH_HEIGHT: f32 = 34.0;
const SWITCH_INSET: f32 = 12.0;
pub(crate) const SWITCH_GAP: f32 = 6.0;
const SWITCH_ICON: f32 = 16.0;

/// What a press on the row of a feature does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FeaturePress {
    /// Show its page.
    Open,
    /// Open its folder, or close it.
    Toggle,
    Nothing,
}

impl FeaturePress {
    /// `shown` says that its page is on show, `new_tab` that a tab of its own
    /// is asked for, and `filtering` that the filter holds every folder open.
    pub(crate) fn of(shown: bool, new_tab: bool, filtering: bool) -> Self {
        match (shown && !new_tab, filtering) {
            (false, _) => Self::Open,
            (true, false) => Self::Toggle,
            (true, true) => Self::Nothing,
        }
    }
}

/// Whether two pages show the same feature, or both the first page.
fn same_page(a: &Page, b: &Page) -> bool {
    match (a, b) {
        (Page::Features, Page::Features) => true,
        (Page::Feature(a), Page::Feature(b)) => a == b,
        _ => false,
    }
}

/// The page that takes the place of `page` once the backend answered `view`:
/// a feature that is no longer in the list gives way to the first page, and a
/// backend that knows no features has neither. `None` keeps the page.
pub(crate) fn instead(page: &Page, view: Option<&features::View>) -> Option<Page> {
    match (page, view) {
        (Page::Features | Page::Feature(_), None) => Some(Page::Home),
        (Page::Feature(name), Some(view)) if view.feature(name).is_none() => Some(Page::Features),
        _ => None,
    }
}

impl AppView {
    /// What the sidebar shows the wiki by.
    pub(crate) fn sidebar_by(&self) -> Sidebar {
        Sidebar::in_effect(self.sidebar_chosen, self.features.as_ref())
    }

    /// The features, while the sidebar shows the wiki by them.
    pub(crate) fn by_feature(&self) -> Option<&features::View> {
        match self.sidebar_by() {
            Sidebar::Features => self.features.as_ref(),
            Sidebar::Folders => None,
        }
    }

    /// `notes` as the sidebar groups them now, with what `filter` leaves.
    pub(crate) fn sidebar_zones<'a>(
        &'a self,
        notes: &'a [sidebar_tree::Note<'a>],
        filter: &str,
    ) -> Vec<sidebar_tree::Zone<'a>> {
        match self.by_feature() {
            Some(view) => sidebar_features::layout(notes, view, filter),
            None => sidebar_tree::layout(notes, filter),
        }
    }

    /// What the software of the open repository is called.
    pub(crate) fn project_name(&self) -> String {
        let named = self.features.as_ref().map(|view| view.name.as_str());
        named
            .filter(|name| !name.is_empty())
            .or(self.repo.as_ref().map(|repo| repo.name.as_str()))
            .unwrap_or_default()
            .to_string()
    }

    /// The feature the page on show is about: its page, or the note the wiki
    /// has about it, which no list of notes holds.
    pub(crate) fn feature_on_show(&self) -> Option<&str> {
        match &self.page {
            Page::Feature(name) => Some(name),
            Page::Note { path, .. } => self
                .features
                .as_ref()?
                .features
                .iter()
                .find(|feature| feature.note.as_deref() == Some(path.as_str()))
                .map(|feature| feature.name.as_str()),
            _ => None,
        }
    }

    /// Keep the features as the backend answered them, `None` from one that
    /// does not know the route. An answer that failed keeps what was there.
    /// Returns whether they changed.
    pub(crate) fn take_features(&mut self, answer: Result<Option<features::View>, String>) -> bool {
        match answer {
            Ok(view) if view == self.features => return false,
            Ok(view) => self.features = view,
            Err(error) => {
                log::warn!("could not read the features: {error}");
                return false;
            }
        }
        // Back and the other tabs may still lead to a feature that is gone.
        let view = self.features.as_ref();
        let left = self.tabs.iter_mut().flat_map(|tab| {
            let history = tab.history.iter_mut();
            history.chain(std::iter::once(&mut tab.page))
        });
        for page in left.chain(&mut self.history) {
            if let Some(next) = instead(page, view) {
                *page = next;
            }
        }
        if let Some(next) = instead(&self.page, view) {
            self.page = next;
            self.show_page();
        }
        true
    }

    /// Show the wiki in the sidebar by `by` from now on, in every repository,
    /// with the row of the page on show in view.
    pub(crate) fn show_sidebar_by(&mut self, by: Sidebar, cx: &mut Context<Self>) {
        by.store();
        self.sidebar_chosen = Some(by);
        log::info!("the sidebar shows {}", by.label());
        if !self.sidebar_open {
            self.toggle_pane(Pane::Sidebar, cx);
        }
        let filter = self.sidebar_filter.read(cx).value().to_string();
        let keyed = self.filter_highlight().map(str::to_string);
        self.filter_notes(&filter, keyed.as_deref(), cx);
        self.show_row_of_page(true);
        cx.notify();
    }

    /// Open the folders of the sidebar around the note at `path`. Whether any
    /// was closed.
    pub(crate) fn open_folders_to(&mut self, path: &str) -> bool {
        if self.by_feature().is_none() {
            let backstage = self.is_backstage(path);
            return self.folders.reveal(path, backstage);
        }
        let mut folders = self.folders.clone();
        let opened = {
            let notes = self.sidebar_notes();
            let zones = self.sidebar_zones(&notes, "");
            folders.expand_all(sidebar_tree::way_to(&zones, path).unwrap_or_default())
        };
        self.folders = folders;
        opened
    }

    /// Open the folders of the sidebar down to the row of the page on show,
    /// the feature's own too, and with `scroll` bring that row into view.
    pub(crate) fn show_row_of_page(&mut self, scroll: bool) {
        let (row, opened) = match &self.page {
            Page::Note { path, .. } => {
                let path = path.clone();
                let opened = self.open_folders_to(&path);
                (path, opened)
            }
            Page::Feature(name) => {
                let id = sidebar_features::feature_id(name);
                let opened = self.folders.expand_all([id.as_str()]);
                (id, opened)
            }
            _ => return,
        };
        if opened {
            self.save_folders();
        }
        if scroll {
            self.follow_row(row);
        }
    }

    /// Show the page a repository opens on: what its software does, or the
    /// wiki map while the sidebar shows folders.
    pub(crate) fn open_first_page(&mut self, remember: bool, cx: &mut Context<Self>) {
        if self.by_feature().is_none() {
            self.open_note(WIKI_MAP.into(), remember, cx);
        } else if !matches!(self.page, Page::Features) {
            self.set_page(Page::Features, remember);
            cx.notify();
        }
    }

    /// Show the page of the feature `name`, if there is one.
    pub(crate) fn open_feature(&mut self, name: &str, new_tab: bool, cx: &mut Context<Self>) {
        let known = self.features.as_ref().and_then(|view| view.feature(name));
        if known.is_some() {
            self.open_features_page(Page::Feature(name.to_string()), new_tab, cx);
        }
    }

    /// Show the page of the feature a launch named, in any case; the first
    /// page, and a word about it, when there is none of that name.
    pub(crate) fn open_feature_named(&mut self, name: &str, cx: &mut Context<Self>) {
        let wanted = name.trim().to_lowercase();
        let found = self.features.as_ref().and_then(|view| {
            let mut features = view.features.iter();
            features.find(|feature| feature.name.to_lowercase() == wanted)
        });
        match found.map(|feature| feature.name.clone()) {
            Some(name) => self.set_page(Page::Feature(name), false),
            None if self.features.is_some() => {
                self.set_page(Page::Features, false);
                // After `set_page`, which clears the error of the page it
                // leaves.
                self.error = Some(format!(
                    "This project has no feature named '{name}'. Here is its first page."
                ));
            }
            None => self.open_first_page(false, cx),
        }
        cx.notify();
    }

    /// Show `page`, the first page or that of a feature: in this tab, or with
    /// `new_tab` in one of its own, which is the tab that shows it already
    /// when there is one.
    pub(crate) fn open_features_page(&mut self, page: Page, new_tab: bool, cx: &mut Context<Self>) {
        if !new_tab || !tab_prefs::tabs(cx) {
            if !same_page(&self.page, &page) {
                self.set_page(page, true);
            }
            cx.notify();
            return;
        }
        let shown = (0..self.tabs.len()).find(|&index| {
            self.tab_page(index)
                .is_some_and(|shown| same_page(shown, &page))
        });
        match shown {
            Some(index) => self.activate_tab(index, cx),
            None => self.push_tab(page, cx),
        }
    }

    /// A press on the sidebar's row of the feature `name`, whose folder has
    /// the id `id`.
    pub(crate) fn press_feature(
        &mut self,
        name: &str,
        id: &str,
        new_tab: bool,
        cx: &mut Context<Self>,
    ) {
        let shown = matches!(&self.page, Page::Feature(shown) if shown == name);
        let filtering = !self.sidebar_filter.read(cx).value().trim().is_empty();
        match FeaturePress::of(shown, new_tab, filtering) {
            FeaturePress::Open => self.open_feature(name, new_tab, cx),
            FeaturePress::Toggle => self.toggle_folder(id, &[], cx),
            FeaturePress::Nothing => {}
        }
    }

    /// The first page, or the page of the feature on show.
    pub(crate) fn features_doc(&self) -> Doc {
        let project = self.project_name();
        // Another repository is loading.
        let Some(view) = &self.features else {
            return live::no_features_yet(&project);
        };
        let notes = self.sidebar_notes();
        let feature = match &self.page {
            Page::Feature(name) => view.feature(name),
            _ => None,
        };
        match feature {
            Some(feature) => live::feature_page(view, feature, &notes),
            None => live::first_page(view, &project, &notes),
        }
    }

    /// The switch under the sidebar's header between the two views.
    pub(crate) fn sidebar_switch(&self, cx: &Context<Self>) -> Div {
        let chosen = self.sidebar_by();
        h_flex()
            .mx(px(SWITCH_INSET))
            .mb(px(SWITCH_GAP))
            .h(px(SWITCH_HEIGHT))
            .flex_shrink_0()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(glass::tinted_border(cx))
            .children(Sidebar::ALL.map(|by| SwitchHalf {
                by,
                chosen: by == chosen,
                on_click: Rc::new(
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.show_sidebar_by(by, cx)),
                ),
            }))
    }
}

/// One half of the switch: `gpui-mui`'s toggle buttons have neither an icon
/// nor a width of their own to give.
#[derive(IntoElement)]
struct SwitchHalf {
    by: Sidebar,
    chosen: bool,
    on_click: OnClick,
}

impl RenderOnce for SwitchHalf {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (id, icon) = match self.by {
            Sidebar::Features => ("sidebar-by-feature", icons::OVERVIEW),
            Sidebar::Folders => ("sidebar-by-folder", icons::FOLDER),
        };
        let id = ElementId::from(id);
        let base = Base::new(&id, false, window, cx);
        let look = interaction::current(cx);
        let theme = cx.theme();
        let (primary, foreground, muted) =
            (theme.primary, theme.foreground, theme.muted_foreground);
        let radius = theme.radius;
        // A light theme's toggles are too faint beside the rows under them.
        let selected = look.selected.max(look.row_selected);
        let hover = if base.hovered { look.hover } else { 0.0 };
        let fill = if self.chosen {
            primary.opacity(selected + hover)
        } else {
            primary.opacity(hover)
        };
        let policy = gpui_kit::base::motion::Transition::new(mui::motion::scaled(
            mui::tokens::duration::SHORTER,
        ))
        .ease(mui::tokens::easing(mui::tokens::curve::EASE_IN_OUT));
        let fill =
            gpui_kit::base::motion::transition((id.clone(), "fill"), fill, policy, window, cx);
        let fill = interaction::pressed(fill, look.pressed, base.press);
        let (icon_color, color, weight) = if self.chosen {
            (primary, foreground, FontWeight::BOLD)
        } else {
            (muted, muted, FontWeight::MEDIUM)
        };
        let label = self.by.label();
        let element = h_flex()
            .id(id)
            .role(Role::RadioButton)
            .aria_label(label)
            .aria_toggled(if self.chosen {
                Toggled::True
            } else {
                Toggled::False
            })
            .relative()
            .flex_1()
            .h_full()
            .gap(px(8.))
            .items_center()
            .justify_center()
            .map(|half| match self.by {
                Sidebar::Features => half.rounded_l(radius),
                Sidebar::Folders => half.rounded_r(radius),
            })
            .bg(fill)
            .text_size(px(14.))
            .text_color(color)
            .font_weight(weight)
            .when(base.focused, |half| half.shadow(vec![focus_ring(primary)]))
            .child(
                Icon::new(icon)
                    .with_size(px(SWITCH_ICON))
                    .text_color(icon_color),
            )
            .child(label);
        let ink = Ink {
            radius: 0.0,
            centered: false,
            color: primary,
        };
        base.attach(element, ink, false, Some(self.on_click), cx)
    }
}
