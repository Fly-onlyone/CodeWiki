use crate::*;

impl AppView {
    /// The scale the note's diagrams are drawn at now, as a store key.
    pub(crate) fn wanted_diagram_scale(&self) -> u32 {
        diagrams::scale_key(diagrams::drawing_scale(zoom::factor(), self.display_scale))
    }

    /// Build the viewer's Markdown for the current page. Nothing is drawn
    /// here: a diagram comes from the store, and one the store does not have
    /// yet leaves a line in its place until `draw_queued_diagrams` has it.
    pub(crate) fn prepare_page(&mut self) {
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
            | Page::Features
            | Page::Feature(_)
            | Page::Waiting
            | Page::Settings(_) => String::new(),
        };
        // The pictures at other scales go, except those that stand in for one
        // still being drawn.
        self.diagram_store.drop_other_scales(scale, &asked);
    }

    /// Let go of the viewer's pictures, its note picture and the sharper one:
    /// the store releases each once nothing else holds it.
    pub(crate) fn retire_viewer_pictures(&mut self) {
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
    pub(crate) fn settle_diagrams(
        &mut self,
        viewer_shown: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
    pub(crate) fn release_dropped_diagrams(
        &mut self,
        mut window: Option<&mut Window>,
        cx: &mut App,
    ) {
        for image in self.diagram_store.take_released() {
            cx.drop_image(image, window.as_deref_mut());
        }
    }

    /// Draw the diagrams `prepare_page` found missing, off the UI thread, then
    /// show them. Drawing one takes seconds in a debug build, and the first of
    /// a session also reads every installed font.
    pub(crate) fn draw_queued_diagrams(&mut self, cx: &mut Context<Self>) {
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
                            let picture = match cl_mermaid::render_png_drawn(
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
}

/// A drawn diagram of a note, as wide as its labels need to read like the
/// text around it and no wider than the column. GPUI shows a picture pixel
/// for pixel, so the picture is shown at its size in diagram units (its
/// pixels over the pixels per unit it has), times the zoom. A click opens it
/// in the viewer.
pub(crate) fn diagram_block(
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
