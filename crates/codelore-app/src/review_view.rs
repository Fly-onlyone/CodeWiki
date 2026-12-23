//! The review page as the app's view draws and runs it.
//!
//! The queue of pending proposals is at the left, the open proposal at the
//! right, drawn by the cached page view (`doc_element`), and above it the
//! buttons that decide. A click on a row shows its proposal in place, with
//! no history entry. One proposal is decided by its own routes, which every
//! backend has; several go to the backend in one call. After a decision the
//! queue loads again quietly and the next proposal opens.
//!
//! The status poll says what waits in every repository; a proposal the app
//! did not know is news, and a queue that is no longer what waits loads
//! again (`take_proposal_counts`). What is selected, what opens next and
//! what the user is told is worked out in `review.rs`.

use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use cl_client::{Backend, DecideResult};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::json;

use crate::doc::Doc;
use crate::mui::base::{Base, Ink, OnClick, focus_ring};
use crate::mui::button::Button;
use crate::mui::checkbox::{Check, Checkbox};
use crate::mui::feedback::{self, Tone};
use crate::mui::interaction;
use crate::mui::list;
use crate::mui::surfaces;
use crate::mui::tokens::Variant;
use crate::review::{self, Click, Kind};
use crate::zoom::px;
use crate::{AppView, Page, glass, live};

/// The widest the queue beside the open proposal gets.
pub const QUEUE_WIDTH: f32 = 300.0;
/// The narrowest the queue gets: its rows still show a note's name.
const QUEUE_MIN: f32 = 200.0;
/// The share of the centre pane the queue takes between those two. At a
/// fixed 300 the queue left the open proposal about 100 in a narrow window,
/// and "Proposed change" broke inside its words.
const QUEUE_SHARE: f32 = 0.35;

/// How wide the queue is in a centre pane `center` wide: a share of it, no
/// wider than [`QUEUE_WIDTH`] and no narrower than [`QUEUE_MIN`], nor than
/// the pane itself.
pub(crate) fn queue_width(center: f32) -> f32 {
    (center * QUEUE_SHARE)
        .clamp(QUEUE_MIN, QUEUE_WIDTH)
        .min(center.max(0.0))
}

/// The least the open proposal keeps beside the queue before the details
/// pane makes way: "Proposed change", a note's path and a diff line.
const PROPOSAL_MIN: f32 = 400.0;

/// Whether the details pane makes way for the open proposal: on the review
/// page (`review`), whose details only repeat the queue's counts, when a
/// centre pane `center` wide with the details shown would leave the proposal
/// less than [`PROPOSAL_MIN`] beside the queue. In a 992 wide window with
/// the sidebar it had about 250, and its text wrapped word by word (VM test
/// 2026-12-17).
pub(crate) fn details_make_way(review: bool, center: f32) -> bool {
    review && center - queue_width(center) < PROPOSAL_MIN
}
/// The row above the queue, with the checkbox that selects every row:
/// `ListSubheader.js`, `lineHeight: '48px'`.
const QUEUE_HEAD: f32 = 48.0;
/// How tall the list of a retire proposal's notes grows before it scrolls:
/// the text of the proposal under it must stay in sight.
const RETIRE_LIST_HEIGHT: f32 = 240.0;

/// Where the review page shows a proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Show {
    /// As a new page, with the page left kept in the history or not.
    Page { remember: bool },
    /// In place of what the review page shows, with no history entry, and
    /// only while the user stays on it.
    InPlace,
}

/// The review page when nothing waits.
fn empty_review() -> Page {
    Page::Review {
        open: None,
        doc: Rc::new(live::review_empty_page()),
    }
}

/// One row of the review queue. `ListItemButton` keeps a name to one line
/// and puts a chip at its end; in a queue 190 px wide that left "Math..". The
/// name here takes the row's width and may run to two lines, and the chip
/// leads the line under it. The fill, the bar and the ripple follow the
/// list's rows.
#[derive(IntoElement)]
struct QueueRow {
    id: ElementId,
    name: SharedString,
    check: Checkbox,
    chip: Div,
    about: SharedString,
    selected: bool,
    on_click: OnClick,
}

impl RenderOnce for QueueRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = Base::new(&self.id, false, window, cx);
        let look = interaction::current(cx);
        let theme = cx.theme();
        let (primary, foreground, muted) =
            (theme.primary, theme.foreground, theme.muted_foreground);
        let radius = theme.radius / px(1.);
        let accent = interaction::lift(look.selected_label.color(theme), look.label_lift);
        let strength = match (self.selected, base.hovered) {
            (true, true) => look.row_selected_hover,
            (true, false) => look.row_selected,
            (false, true) => look.row_hover,
            (false, false) => 0.0,
        };
        let fill = interaction::pressed(primary.opacity(strength), look.row_pressed, base.press);
        let name = div()
            .line_clamp(2)
            .text_ellipsis()
            .font_weight(if self.selected {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            })
            .text_color(if self.selected { accent } else { foreground })
            .child(self.name);
        let line = h_flex().gap(px(6.)).items_center().child(self.chip).child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(12.))
                .text_color(muted)
                .child(self.about),
        );
        let mut row = h_flex()
            .id(self.id.clone())
            .relative()
            .mx(px(8.))
            .px(px(8.))
            .py(px(6.))
            .min_h(px(36.))
            .gap(px(12.))
            .items_center()
            .rounded(px(radius))
            .bg(fill)
            .text_size(px(14.))
            .text_color(foreground)
            .child(self.check)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(name)
                    .child(line),
            );
        if self.selected {
            row = row.child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .w(px(look.bar_width))
                            .h(px(24.))
                            .rounded_r(px(4.))
                            .bg(primary),
                    ),
            );
        }
        if base.focused {
            row = row.shadow(vec![focus_ring(primary)]);
        }
        let ink = Ink {
            radius,
            centered: false,
            color: primary,
        };
        base.attach(row, ink, false, Some(self.on_click), cx)
    }
}

impl AppView {
    /// The ids of the queue, in its order.
    pub(crate) fn review_order(&self) -> Vec<String> {
        self.pending_proposals
            .iter()
            .map(|item| item.id.clone())
            .collect()
    }

    /// How much of the centre pane, `center` wide, the queue takes: none on
    /// another page, and none when nothing waits.
    pub(crate) fn review_queue_width(&self, center: f32) -> f32 {
        if matches!(self.page, Page::Review { .. }) && !self.pending_proposals.is_empty() {
            queue_width(center)
        } else {
            0.0
        }
    }

    /// The proposal open on the review page.
    fn review_open(&self) -> Option<&str> {
        match &self.page {
            Page::Review { open, .. } => open.as_deref(),
            _ => None,
        }
    }

    /// Open the review page of the open repository, as the user asked. On
    /// the page already, nothing changes.
    pub(crate) fn open_review(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.page, Page::Review { .. }) {
            self.show_review(Show::Page { remember: true }, cx);
        }
    }

    /// Show the review page on its first proposal, which is selected alone,
    /// or that nothing waits.
    pub(crate) fn show_review(&mut self, show: Show, cx: &mut Context<Self>) {
        if self.repo.is_none() {
            return;
        }
        let order = self.review_order();
        match (order.first().cloned(), show) {
            (Some(first), _) => {
                self.review.selection.click(&order, &first, Click::Plain);
                self.show_proposal(first, show, cx);
            }
            (None, Show::Page { remember }) => {
                self.review.selection.clear();
                self.set_page(empty_review(), remember);
                cx.notify();
            }
            (None, Show::InPlace) if matches!(self.page, Page::Review { .. }) => {
                self.set_page(empty_review(), false);
                cx.notify();
            }
            (None, Show::InPlace) => {}
        }
    }

    /// Open the review page of the repository `id`, as a click on a notice
    /// asked: at once when it is the open one, else once it has loaded.
    pub(crate) fn open_review_of(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.backend.is_none() {
            return;
        }
        if self.repo.as_ref().is_some_and(|repo| repo.id == id) {
            self.open_review(cx);
            return;
        }
        if let Some(repo) = self.repos.iter().find(|repo| repo.id == id).cloned() {
            self.select_repo(repo, crate::Landing::Review, cx);
        }
    }

    /// Show proposal `id` on the review page, as `show` says. It loads
    /// quietly, with no progress bar, so the queue does not flicker; only the
    /// last one asked for is shown.
    fn show_proposal(&mut self, id: String, show: Show, cx: &mut Context<Self>) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        self.review.wanted = Some(id.clone());
        let route = format!("/v1/repos/{}/proposals/{id}", repo.id);
        self.settings_request(
            cx,
            move |b| b.get(&route),
            move |this, result, _| {
                if this.review.wanted.as_deref() != Some(id.as_str())
                    || this.repo.as_ref().is_none_or(|open| open.id != repo.id)
                {
                    return;
                }
                this.review.wanted = None;
                let remember = match show {
                    Show::Page { remember } => remember,
                    Show::InPlace if matches!(this.page, Page::Review { .. }) => false,
                    // The user left the page meanwhile.
                    Show::InPlace => return,
                };
                match result {
                    Ok(detail) => {
                        // The error of a proposal that did not load goes
                        // once one does. The page change below clears any
                        // other error as well (`show_page`).
                        if let Some(failed) = this.review.load_error.take()
                            && this.error.as_ref() == Some(&failed)
                        {
                            this.error = None;
                        }
                        // The notes a retire proposal names; what the user
                        // left out stays left out while the same notes show.
                        this.review.retire = review::retire_notes(&detail);
                        let listed = this.review.retire.clone();
                        this.review.keep.retain(|path| listed.contains(path));
                        this.set_page(
                            Page::Review {
                                open: Some(id),
                                doc: Rc::new(live::proposal_page(&detail)),
                            },
                            remember,
                        );
                    }
                    Err(error) => {
                        log::warn!("could not load the proposal {id}: {error}");
                        this.review.load_error = Some(error.clone());
                        this.error = Some(error);
                    }
                }
            },
        );
    }

    /// A click on the row `id` of the queue.
    fn click_review_row(&mut self, id: &str, how: Click, cx: &mut Context<Self>) {
        let order = self.review_order();
        if let Some(open) = self.review.selection.click(&order, id, how)
            && self.review_open() != Some(open.as_str())
        {
            self.show_proposal(open, Show::InPlace, cx);
        }
        cx.notify();
    }

    /// The id of the open proposal, when it is a retire proposal whose notes
    /// are loaded.
    fn open_retire(&self) -> Option<&str> {
        let open = self.review_open()?;
        let retire = self
            .pending_proposals
            .iter()
            .any(|item| item.id == open && item.kind == Kind::Retire);
        (retire && !self.review.retire.is_empty()).then_some(open)
    }

    /// The notes of the open retire proposal, each with a check box: a
    /// ticked note is deleted when the proposal is approved, and one the
    /// user unticks stays, as history.
    fn review_retire(&self, cx: &mut Context<Self>) -> Option<Div> {
        self.open_retire()?;
        let muted = cx.theme().muted_foreground;
        let rows: Vec<Div> = self
            .review
            .retire
            .iter()
            .map(|path| {
                let toggled = path.clone();
                h_flex()
                    .gap_1()
                    .items_center()
                    .child(
                        Checkbox::new(SharedString::from(format!("retire-check:{path}")))
                            .check(Check::of(!self.review.keep.contains(path)))
                            .edge_start()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.review.keep.remove(&toggled) {
                                    this.review.keep.insert(toggled.clone());
                                }
                                cx.notify();
                            })),
                    )
                    .child(div().text_sm().child(path.clone()))
            })
            .collect();
        Some(
            v_flex()
                .flex_shrink_0()
                .border_b_1()
                .border_color(cx.theme().border)
                .child(
                    div()
                        .px(px(list::ROW_START))
                        .pt_2()
                        .text_xs()
                        .text_color(muted)
                        .child("A ticked note is deleted. Untick a note to keep it as history."),
                )
                .child(
                    div()
                        .id("review-retire")
                        .max_h(px(RETIRE_LIST_HEIGHT))
                        .overflow_y_scrollbar()
                        .child(v_flex().px(px(list::ROW_START)).pb_2().children(rows)),
                ),
        )
    }

    /// What the buttons decide: the selection whenever it holds anything,
    /// the open proposal only while nothing is selected.
    fn review_targets(&self) -> review::Targets {
        review::targets(
            &self.review_order(),
            &self.review.selection,
            self.review_open(),
            self.review.wanted.as_deref(),
        )
    }

    /// Forget the pages of the notes an approval wrote, in every tab's
    /// history: going back to one would show the note as it was, and an
    /// edit there would save that over the approved text. A tab that shows
    /// one loads it again: the other tabs when they are shown, the page on
    /// screen at once.
    fn forget_written_notes(&mut self, written: &[String], cx: &mut Context<Self>) {
        fn note(page: &Page) -> Option<&str> {
            match page {
                Page::Note { path, .. } => Some(path.as_str()),
                _ => None,
            }
        }
        if written.is_empty() {
            return;
        }
        review::forget_written(&mut self.history, written, note);
        for tab in &mut self.tabs {
            review::forget_written(&mut tab.history, written, note);
        }
        let pages = self.tabs.iter().map(|tab| note(&tab.page));
        let marks = review::to_reload(pages, self.active_tab, written);
        for (tab, reload) in self.tabs.iter_mut().zip(marks) {
            tab.reload |= reload;
        }
        // The user may have gone to such a note while the decision ran.
        if note(&self.page).is_some_and(|path| written.iter().any(|w| w == path)) {
            self.reload_note(cx);
        }
    }

    /// Load the note on the page again, in place, as it is shown (whole or
    /// as an agent reads it): an approval wrote it since it was loaded.
    pub(crate) fn reload_note(&mut self, cx: &mut Context<Self>) {
        if let Page::Note { path, agent, .. } = &self.page {
            let (path, agent) = (path.clone(), *agent);
            log::info!("loading {path} again: an approval wrote it");
            self.open_note_as(path, crate::Place::Here { remember: false }, agent, cx);
        }
    }

    /// Approve or reject what the buttons decide.
    fn decide_review(&mut self, approve: bool, cx: &mut Context<Self>) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        let ids = self.review_targets().ids();
        if ids.is_empty() {
            return;
        }
        // The open retire proposal goes with the notes the user left out.
        let keep: Option<(String, Vec<String>)> = self
            .open_retire()
            .filter(|open| approve && ids.iter().any(|id| id == open))
            .map(|open| (open.to_string(), self.review.keep.iter().cloned().collect()));
        let (order, items) = (self.review_order(), self.pending_proposals.clone());
        let current = self.review_open().map(str::to_string);
        log::info!(
            "{} {} proposals of {}",
            if approve { "approving" } else { "rejecting" },
            ids.len(),
            repo.name
        );
        self.run(
            if approve { "Approving" } else { "Rejecting" },
            cx,
            move |b| decide(b, &repo.id, approve, &ids, keep.as_ref()),
            move |this, results, cx| {
                for notice in review::decided_notices(approve, &results, &items) {
                    this.notify_user(notice, cx);
                }
                this.forget_written_notes(&review::written(approve, &results, &items), cx);
                let decided: Vec<String> = results.into_iter().map(|result| result.id).collect();
                this.reload_notes(cx, move |this, cx| {
                    if !matches!(this.page, Page::Review { .. }) {
                        return;
                    }
                    let pending = this.review_order();
                    match review::after_decision(&order, &pending, &decided, current.as_deref()) {
                        Some(next) if current.as_deref() == Some(next.as_str()) => {}
                        Some(next) => this.show_proposal(next, Show::InPlace, cx),
                        None => this.set_page(empty_review(), false),
                    }
                });
            },
        );
    }

    /// Take what waits for review from an answer of `GET /v1/status`: the
    /// `counts` of each repository, and the `ids` when the backend names the
    /// proposals. `None` counts when there is no answer that counts them.
    ///
    /// A proposal the app did not know is news: the user is told. By the ids
    /// that is also one that took the place of another, which leaves the
    /// count as it was; a backend that only counts tells a count that rose.
    /// The open repository's queue loads again, quietly, whenever it is no
    /// longer what waits.
    pub(crate) fn take_proposal_counts(
        &mut self,
        counts: Option<HashMap<String, usize>>,
        ids: Option<HashMap<String, BTreeSet<String>>>,
        cx: &mut Context<Self>,
    ) {
        let Some(counts) = counts else {
            self.review.counts = None;
            self.review.ids = None;
            return;
        };
        let open = self.repo.as_ref().map(|repo| repo.id.clone());
        let own_work = review::own_work(self.review.own_work, self.busy.as_deref())
            || self.review.asked_during_own_work;
        let news = match &ids {
            Some(ids) => review::arrivals(self.review.ids.as_ref(), ids, open.as_deref(), own_work),
            None => review::news(
                self.review.counts.as_ref(),
                &counts,
                open.as_deref(),
                own_work,
            ),
        };
        review::take_counts(&mut self.review.counts, counts);
        // What the status names for the open repository, to hold the loaded
        // queue against.
        let named = open
            .as_ref()
            .and_then(|open| ids.as_ref()?.get(open).cloned());
        let counted_only = ids.is_none();
        match ids {
            Some(ids) => review::take_counts(&mut self.review.ids, ids),
            None => self.review.ids = None,
        }
        self.reload_stale_queue(named, own_work, cx);
        // The page reads the mode when it opens; a poll reads it only when
        // something came. One that approve everything leaves to a person
        // still shows in the Review count.
        let quiet = !news.is_empty() && review::applied_at_once(cl_core::proposal_review::load());
        for (id, count, increase) in news {
            log::info!("{increase} new proposals in {id}; {count} wait");
            if counted_only && open.as_deref() == Some(id.as_str()) && self.notes_loaded {
                // The loaded queue opens its first on an empty review page.
                self.reload_notes(cx, |_, _| {});
            }
            if quiet {
                continue;
            }
            let name = self
                .repos
                .iter()
                .chain(&self.missing)
                .find(|repo| repo.id == id)
                .map_or_else(|| id.clone(), |repo| repo.name.clone());
            // While its notice is still before the user, it says all that
            // came since it was first shown, not this poll's share alone.
            let live = self
                .toasts
                .live(&review::rise_key(&id), std::time::Instant::now());
            // Never more than wait: a proposal replaced while its notice was
            // live came twice and waits once.
            let total = self.review.told.rose(&id, increase, live).min(count);
            self.notify_user(review::rise_notice(&id, &name, total), cx);
        }
    }

    /// Load the open repository's queue again, quietly, when it is not what
    /// the status `named` for it (`review::stale`): a proposal came, or one
    /// left, replaced by a newer one or decided elsewhere. Not during the
    /// app's own work, which loads the queue itself when it ends, and once
    /// for each answer. A proposal on the page that no longer waits gives way
    /// to the next.
    fn reload_stale_queue(
        &mut self,
        named: Option<BTreeSet<String>>,
        own_work: bool,
        cx: &mut Context<Self>,
    ) {
        let (Some(named), Some(repo)) = (named, self.repo.as_ref().map(|repo| repo.id.clone()))
        else {
            return;
        };
        if own_work || self.busy.is_some() || !self.notes_loaded {
            return;
        }
        let order = self.review_order();
        let asked_for = self
            .review
            .reloaded_for
            .as_ref()
            .filter(|(asked, _)| *asked == repo)
            .map(|(_, ids)| ids);
        if !review::stale(&order, Some(&named), asked_for) {
            return;
        }
        log::info!(
            "the review queue of {repo} is not what waits ({} loaded, {} wait); loading it again",
            order.len(),
            named.len()
        );
        self.review.reloaded_for = Some((repo, named));
        let current = self.review_open().map(str::to_string);
        self.reload_notes(cx, move |this, cx| {
            // An empty review page is opened on the first by the load itself
            // (`review_queue_grew`).
            let Some(current) = current else {
                return;
            };
            if !matches!(this.page, Page::Review { .. }) {
                return;
            }
            let pending = this.review_order();
            if pending.contains(&current) {
                return;
            }
            match review::after_decision(&order, &pending, &[], Some(&current)) {
                Some(next) => this.show_proposal(next, Show::InPlace, cx),
                None => this.set_page(empty_review(), false),
            }
        });
    }

    /// The queue has loaded. The review page that says nothing waits, shown
    /// before new proposals came or while the queue loaded, opens the first.
    pub(crate) fn review_queue_grew(&mut self, cx: &mut Context<Self>) {
        if matches!(self.page, Page::Review { open: None, .. })
            && !self.pending_proposals.is_empty()
            && self.review.wanted.is_none()
        {
            self.show_review(Show::InPlace, cx);
        }
    }

    /// The review page: the queue beside the open proposal, and above the
    /// proposal the buttons that decide. With nothing waiting, the page
    /// alone says so.
    pub(crate) fn review_page(&self, doc: &Rc<Doc>, cx: &mut Context<Self>) -> AnyElement {
        let detail = v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .children(
                review::approve_all_notice(self.review.mode)
                    .map(|notice| div().p_2().child(feedback::alert(Tone::Error, notice, cx))),
            )
            .children(self.review_actions(cx))
            .children(self.review_clash(cx))
            .children(self.review_retire(cx))
            .child(self.doc_element(doc, cx));
        if self.pending_proposals.is_empty() {
            return detail.into_any_element();
        }
        h_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(self.review_queue(cx))
            .child(detail)
            .into_any_element()
    }

    /// The pending proposals, each with its checkbox, its note, its kind and
    /// why it was made; above them the checkbox that selects every one.
    fn review_queue(&self, cx: &mut Context<Self>) -> Div {
        let order = self.review_order();
        let selection = &self.review.selection;
        let open = self.review_open();
        let muted = cx.theme().muted_foreground;
        let label = match selection.len() {
            0 => format!("{} waiting", order.len()),
            selected => format!("{selected} of {} selected", order.len()),
        };
        let rows: Vec<QueueRow> = self
            .pending_proposals
            .iter()
            .map(|item| {
                let (row, check) = (item.id.clone(), item.id.clone());
                let tone = match item.kind {
                    Kind::Sync => Tone::Info,
                    Kind::Agent => Tone::Tertiary,
                    Kind::Retire => Tone::Warning,
                };
                let checkbox =
                    Checkbox::new(SharedString::from(format!("review-check:{}", item.id)))
                        .check(Check::of(selection.contains(&item.id)))
                        .edge_start()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.review.selection.toggle(&check);
                            cx.notify();
                        }));
                // The chip leads the quieter line under the name, so the name
                // keeps the whole row. Both chips beside it took the width of a
                // narrow queue and left the name as ".." (992 px window, VM
                // test 2026-12-17). A held row's line says why it was made;
                // the kind stays in the note's own page.
                let held = item.held.is_some();
                let chip = if held {
                    feedback::chip("Held", Tone::Warning, false, cx)
                } else {
                    feedback::chip(item.kind.label(), tone, false, cx)
                };
                let about = match (held, item.reason.is_empty()) {
                    (true, true) => item.kind.label().to_string(),
                    (_, true) => String::new(),
                    (_, false) => item.reason.clone(),
                };
                QueueRow {
                    id: SharedString::from(format!("review-row:{}", item.id)).into(),
                    name: item.name().to_string().into(),
                    check: checkbox,
                    chip,
                    about: about.into(),
                    selected: open == Some(item.id.as_str()),
                    on_click: Rc::new(cx.listener(move |this, event: &ClickEvent, _, cx| {
                        let keys = event.modifiers();
                        this.click_review_row(&row, Click::with_keys(keys.control, keys.shift), cx);
                    })),
                }
            })
            .collect();
        // The same width as `queue_width` gives the page's measure, laid out
        // by the row that holds the queue and the proposal, which is as wide
        // as the centre pane.
        v_flex()
            .w(relative(QUEUE_SHARE))
            .min_w(px(QUEUE_MIN))
            .max_w(px(QUEUE_WIDTH))
            .h_full()
            .flex_shrink_0()
            .border_r_1()
            .border_color(glass::tinted_border(cx))
            .child(
                h_flex()
                    .h(px(QUEUE_HEAD))
                    .flex_shrink_0()
                    .px(px(list::ROW_START))
                    .gap_1()
                    .items_center()
                    .child(
                        Checkbox::new("review-all")
                            .check(selection.header(&order))
                            .edge_start()
                            .on_click(cx.listener(|this, _, _, cx| {
                                let order = this.review_order();
                                this.review.selection.toggle_all(&order);
                                cx.notify();
                            })),
                    )
                    .child(div().text_sm().text_color(muted).child(label)),
            )
            .child(
                div()
                    .id("review-queue")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(v_flex().pb_2().children(rows)),
            )
    }

    /// The buttons above the open proposal: for the selection whenever it
    /// holds anything, for the open proposal while nothing is selected.
    fn review_actions(&self, cx: &mut Context<Self>) -> Option<Div> {
        let targets = self.review_targets();
        let (mut approve, mut reject) = targets.labels()?;
        // A retire proposal alone: the buttons say what becomes of its notes,
        // and the red one is the one that deletes, not the one that refuses.
        let retire = self
            .open_retire()
            .is_some_and(|open| targets.ids() == [open.to_string()]);
        let mut deletes = false;
        if retire {
            let (notes, kept) = (self.review.retire.len(), self.review.keep.len());
            deletes = notes > kept;
            approve = review::retire_label(notes, kept);
            reject = "Keep all as history".to_string();
        }
        let busy = self.busy.is_some();
        Some(
            h_flex()
                // In a narrow window the proposal's column is narrower than
                // both buttons: Reject then goes under Approve instead of
                // running under the details pane, where no click reaches it
                // (a 1024x768 screen in the clean-Windows test, 2026-11-25).
                .flex_wrap()
                .gap_2()
                .p_2()
                .border_b_1()
                .border_color(cx.theme().border)
                .child(
                    Button::new("approve")
                        .label(approve)
                        .small()
                        .contained()
                        .when(deletes, |button| button.error())
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, _, cx| this.decide_review(true, cx))),
                )
                .child(
                    Button::new("reject")
                        .label(reject)
                        .small()
                        .when(!retire, |button| button.error())
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, _, cx| this.decide_review(false, cx))),
                ),
        )
    }

    /// The warning while a sync's and an agent's proposal for one note are
    /// both selected.
    fn review_clash(&self, cx: &App) -> Option<Div> {
        if self.review.selection.len() < 2 {
            return None;
        }
        let warning = review::clash_warning(&self.pending_proposals, &self.review.selection)?;
        Some(
            div()
                .p_2()
                .child(feedback::alert(Tone::Warning, warning, cx)),
        )
    }

    /// The details pane beside the review page: how many proposals wait, of
    /// which kind, and how many are selected.
    pub(crate) fn review_details(&self, cx: &App) -> Div {
        let muted = cx.theme().muted_foreground;
        let lines = review::counts(&self.pending_proposals, self.review.selection.len());
        v_flex()
            .gap_3()
            .child(surfaces::text(Variant::Overline, "REVIEW").text_color(cx.theme().link))
            .child(
                v_flex().gap_1().children(
                    lines
                        .into_iter()
                        .map(|line| div().text_xs().text_color(muted).child(line)),
                ),
            )
    }
}

/// Decide the proposals `ids` of the repository `repo`. One goes by its own
/// route, which every backend has, and a refusal is its result; several go
/// in one call, which an older backend refuses with an error that says so.
/// Blocks; run it off the UI thread.
///
/// `keep` names a retire proposal among them and the notes of it to keep:
/// only its own route takes those, so it goes there by itself and the
/// others as before; the results come back in the order of `ids`.
fn decide(
    backend: &Backend,
    repo: &str,
    approve: bool,
    ids: &[String],
    keep: Option<&(String, Vec<String>)>,
) -> Result<Vec<DecideResult>, String> {
    if let Some((retire, _)) = keep
        && ids.len() > 1
    {
        let others: Vec<String> = ids.iter().filter(|id| *id != retire).cloned().collect();
        let mut results = decide(backend, repo, approve, std::slice::from_ref(retire), keep)?;
        results.extend(decide(backend, repo, approve, &others, None)?);
        results.sort_by_key(|result| ids.iter().position(|id| *id == result.id));
        return Ok(results);
    }
    let [id] = ids else {
        return backend.decide_proposals(repo, approve, ids);
    };
    let verb = if approve { "approve" } else { "reject" };
    let body = match keep {
        Some((_, kept)) if approve => json!({ "keep": kept }),
        _ => json!({}),
    };
    let answer = backend.post(&format!("/v1/repos/{repo}/proposals/{id}/{verb}"), &body);
    Ok(vec![match answer {
        Ok(done) => DecideResult {
            id: id.clone(),
            ok: true,
            note_path: done["note_path"].as_str().map(str::to_string),
            // Notes of a retire proposal that are still there.
            error: done["stayed"].as_array().map(|notes| {
                let notes: Vec<&str> = notes.iter().filter_map(|note| note.as_str()).collect();
                notes.join(", ")
            }),
        },
        Err(error) => DecideResult {
            id: id.clone(),
            ok: false,
            note_path: None,
            error: Some(error),
        },
    }])
}

#[cfg(test)]
mod tests {
    // Named one by one: the module's glob of gpui_kit brings in a `test`
    // attribute of its own, which `#[test]` would then mean.
    use super::{PROPOSAL_MIN, QUEUE_MIN, QUEUE_SHARE, QUEUE_WIDTH, details_make_way, queue_width};

    #[test]
    fn the_details_make_way_for_a_squeezed_proposal_on_the_review_page_only() {
        // 992 wide with the sidebar (280) and the details (260): 452 left,
        // the proposal would get 252 beside the queue.
        assert!(details_make_way(true, 452.0));
        // Without the details it gets more than its least.
        assert!(712.0 - queue_width(712.0) >= PROPOSAL_MIN);
        // The sidebar hidden, or a wider window: the details stay.
        assert!(!details_make_way(true, 732.0));
        assert!(!details_make_way(true, 1100.0));
        // Another page keeps them at any width.
        assert!(!details_make_way(false, 300.0));
    }

    #[test]
    fn the_queue_gives_way_in_a_narrow_pane_and_keeps_its_width_in_a_wide_one() {
        // A wide window: the queue keeps its full width.
        assert_eq!(queue_width(1400.0), QUEUE_WIDTH);
        // The 992 wide window of the clean-Windows test, with the sidebar
        // and the details pane open: the open proposal keeps more than the
        // queue had left it at a fixed width.
        let center = 420.0;
        assert!(center - queue_width(center) > center - QUEUE_WIDTH);
        assert_eq!(queue_width(center), QUEUE_MIN);
        // Between the two, a share of the pane.
        assert!((queue_width(700.0) - 700.0 * QUEUE_SHARE).abs() < 0.01);
        // Never wider than the pane, nor below nothing.
        assert_eq!(queue_width(150.0), 150.0);
        assert_eq!(queue_width(-5.0), 0.0);
    }
}
