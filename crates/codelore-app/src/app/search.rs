use crate::*;

/// The narrowest the search field's suggestions get, in design units, where
/// the window has the room: as narrow as the field, they cut the sentence of
/// a note after a few words.
const SUGGESTIONS_MIN_WIDTH: f32 = 520.0;
/// What a window narrower than that leaves beside them.
const SUGGESTIONS_MARGIN: f32 = 16.0;

impl AppView {
    /// Look up the search field's `text` once typing pauses, and list its
    /// hits under the field. Each change replaces the lookup before it, so
    /// only the latest text's hits are shown. The lookup is quiet: it sets no
    /// busy line and no error, and a failed one only closes the list.
    pub(crate) fn suggest(&mut self, text: String, cx: &mut Context<Self>) {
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
                    Ok(hits) => {
                        this.backend_answered(cx);
                        this.suggestions.show(&query, &hits)
                    }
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
    pub(crate) fn choose_suggestion(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(action) = self.suggestions.target(index).map(|hit| hit.action.clone()) else {
            return;
        };
        self.suggestions.close();
        self.run_action(&action, cx);
        cx.notify();
    }

    /// The ids of the projects Home's list holds for `text`, among those it
    /// lists ([`listed`]), in the order it shows them.
    pub(crate) fn home_matches(&self, text: &str) -> Vec<String> {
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
    pub(crate) fn filter_recent(&mut self, cx: &mut Context<Self>) {
        self.home_highlight = 0;
        cx.notify();
    }

    /// A key typed in Home's search: Up and Down move the highlight through
    /// the filtered list, and Escape empties the field. Whether the key was
    /// used.
    pub(crate) fn home_search_key(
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
    pub(crate) fn open_highlighted_recent(&mut self, text: &str, cx: &mut Context<Self>) {
        let ids = self.home_matches(text);
        let Some(id) = ids.get(self.home_highlight.min(ids.len().saturating_sub(1))) else {
            return;
        };
        self.run_action(&Action::OpenRepo(id.clone()), cx);
        cx.notify();
    }

    pub(crate) fn run_search(&mut self, query: String, cx: &mut Context<Self>) {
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

    /// The search field's suggestions, under the field, while their list is
    /// open and the palette is not.
    pub(crate) fn suggestions_view(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Listbox> {
        if !self.suggestions.is_open() || self.palette_open {
            return None;
        }
        let mut anchor = self.suggestions.anchor.get()?;
        // The list is as wide as the bounds it is given and hangs from their
        // bottom left corner: wider bounds widen it to the right of a narrow
        // field, and it keeps clear of the window's edge by itself.
        let room = window.viewport_size().width - px(2.0 * SUGGESTIONS_MARGIN);
        let least = px(SUGGESTIONS_MIN_WIDTH).min(room);
        anchor.size.width = anchor.size.width.max(least);
        let mut listbox = Listbox::new("suggestions", anchor)
            .highlighted(self.suggestions.highlighted())
            .empty("No results");
        // The list holds its rows to a share of the window and cuts the one
        // that crosses its edge: give it the rows that fit whole.
        let groups = self.suggestions.groups();
        let fitted = suggest::fit(
            groups,
            self.suggestions.lead(),
            window.viewport_size().height / px(1.),
        );
        let total: usize = groups.iter().map(|(_, hits)| hits.len()).sum();
        let shown: usize = fitted.iter().sum();
        self.suggestions
            .set_shown((shown < total).then(|| fitted.clone()));
        for ((heading, hits), count) in groups.iter().zip(fitted) {
            let choices = hits
                .iter()
                .take(count)
                .map(|hit| {
                    let choice = Choice::new(hit.icon, hit.label.clone()).code(hit.code);
                    if hit.detail.is_empty() {
                        choice
                    } else {
                        choice.secondary(hit.detail.clone())
                    }
                })
                .collect();
            // A group with no row shows no heading either.
            listbox = listbox.group(Group::new(*heading, choices));
        }
        let view = cx.entity().downgrade();
        Some(listbox.on_select(move |index, _, cx| {
            _ = view.update(cx, |this, cx| this.choose_suggestion(index, cx));
        }))
    }
}
