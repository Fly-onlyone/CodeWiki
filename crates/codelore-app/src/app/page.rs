use crate::*;

impl AppView {
    /// The centre pane for every page except the graph.
    pub(crate) fn page_view(&self, cx: &mut Context<Self>) -> AnyElement {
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

    pub(crate) fn viewer(&self, cx: &mut Context<Self>) -> Div {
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
            .when_some(self.no_features_notice(cx), |this, notice| {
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
    pub(crate) fn reading_side(&self, cx: &App) -> Option<glass::Side> {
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
    pub(crate) fn on_reading_glass(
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
    pub(crate) fn sky_behind(&self, pane: usize) -> impl IntoElement + use<> {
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
    pub(crate) fn page_content(&self, cx: &mut Context<Self>) -> AnyElement {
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
                Page::Features | Page::Feature(_) => {
                    return self.doc_element(&Rc::new(self.features_doc()), cx);
                }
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
    pub(crate) fn home_doc(&self, cx: &App) -> Doc {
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
    pub(crate) fn doc_element(&self, doc: &Rc<Doc>, cx: &mut Context<Self>) -> AnyElement {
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
    /// measuring drawing speed: `CODELORE_GRAPH_STRESS=50000`.
    pub(crate) fn stress_nodes() -> Option<usize> {
        cl_core::env::var("GRAPH_STRESS")?.parse().ok()
    }

    pub(crate) fn open_graph(&mut self, cx: &mut Context<Self>) {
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
}

/// The widest a line of `page` runs.
pub(crate) fn reading_measure(page: &Page) -> f32 {
    // Notes are prose; everything else is mostly tables and needs room.
    match page {
        Page::Note { .. } => reading::NOTE_MEASURE,
        _ => reading::WIDE_MEASURE,
    }
}
