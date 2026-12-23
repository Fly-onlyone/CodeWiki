use crate::*;

/// Whether the editor a start argument `asked` for (at that page's serial)
/// opens on the page of `serial`: on a note, and not on the one that was open
/// before. An editor opened there was closed again by the note that arrived.
pub(crate) fn edit_is_due(asked: Option<usize>, serial: usize, on_note: bool) -> bool {
    on_note && asked.is_some_and(|at| at != serial)
}

impl AppView {
    pub(crate) fn start_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
    pub(crate) fn sync_reader(&mut self, cx: &mut Context<Self>) {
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
    pub(crate) fn body_state(&self) -> Option<&Entity<TextViewState>> {
        match &self.editing {
            Some(editing) => Some(&editing.preview),
            None => self.reader.as_ref().map(|reader| &reader.state),
        }
    }

    /// Whether a layer is open over the page that keeps the keys to itself:
    /// the palette, the diagram viewer or a menu.
    pub(crate) fn layer_open(&self) -> bool {
        self.palette_open
            || self.diagram_open
            || self.theme_menu_open
            || self.recent_menu_open
            || self.context_menu.is_some()
    }

    /// Start the glide of the body to the heading in block `block_ix`. It
    /// does not go into the history: Back leaves the note, not the place.
    pub(crate) fn jump_to_heading(&mut self, block_ix: usize, cx: &mut Context<Self>) {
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
    pub(crate) fn step_outline(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
    pub(crate) fn outline_entries(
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
                        let height = list.viewport_bounds().size.height / px(1.);
                        outline::spy(&tops, scroll, max, outline::line(height))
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

    pub(crate) fn discard_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editing = None;
        self.error = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Write the edited note. The backend then treats it as edited by hand,
    /// so later syncs propose changes instead of overwriting it.
    pub(crate) fn save_edit(&mut self, cx: &mut Context<Self>) {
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

    /// The editor beside a live preview of what is typed.
    pub(crate) fn edit_view(&self, editing: &Editing, cx: &mut Context<Self>) -> Div {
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
}
