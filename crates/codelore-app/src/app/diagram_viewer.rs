use crate::*;

impl AppView {
    /// Open a diagram of the page in the viewer, fitted into the window. A
    /// note narrows a wide diagram to its column; here it can be enlarged.
    pub(crate) fn open_diagram(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
    pub(crate) fn close_diagram(&mut self, cx: &mut Context<Self>) {
        if self.diagram_open {
            self.diagram_open = false;
            cx.notify();
        }
    }

    /// Draw the viewer's diagram again with more pixels, off the UI thread,
    /// at `scale` pixels per unit, and show that once it is there. The note's
    /// picture has the pixels its zoom needs, which blur as soon as the viewer
    /// enlarges it.
    pub(crate) fn sharpen_diagram(
        &mut self,
        key: diagrams::Key,
        scale: f32,
        cx: &mut Context<Self>,
    ) {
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
    pub(crate) fn move_diagram(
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
    pub(crate) fn zoom_diagram(&mut self, factor: f32, cx: &mut Context<Self>) {
        self.move_diagram(cx, |camera, _, stage| {
            diagram_view::zoom_by(camera, stage.0 / 2.0, stage.1 / 2.0, factor, stage)
        });
    }

    /// The diagram viewer, drawn over everything else: a diagram of the note
    /// at a size it can be read at. The wheel zooms about the pointer and a
    /// drag moves the diagram. `shown` runs from 0 to 1 as for the palette.
    /// `None` when no diagram was opened.
    pub(crate) fn diagram_viewer_view(
        &mut self,
        shown: f32,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let open = self.diagram_open;
        let [_, _, width, height] = self.diagram_bounds.get();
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
        let header = Self::diagram_header(camera, muted, cx);
        let stage = self.diagram_stage(camera, size, image, stage_color, cx);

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

    /// The viewer's header: what the pointer does, the zoom, and the buttons
    /// that zoom, fit, show the natural size and close.
    fn diagram_header(camera: Option<graph::Camera>, muted: Hsla, cx: &mut Context<Self>) -> Div {
        h_flex()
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
                // Named for what it does: as "100%" it read as a second copy
                // of the zoom beside it, and disagreed with it at any other.
                Button::new("diagram-actual")
                    .label("Actual size")
                    .text()
                    .small()
                    .tooltip("Show at actual size (1)")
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
            )
    }

    /// The stage the diagram is shown on: a drag moves it and the wheel
    /// zooms it. The stage reports where it is, and the diagram is placed
    /// in it once it has been measured.
    fn diagram_stage(
        &self,
        camera: Option<graph::Camera>,
        size: (f32, f32),
        image: std::sync::Arc<RenderImage>,
        stage_color: Hsla,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let open = self.diagram_open;
        let [bx, by, width, height] = self.diagram_bounds.get();
        let measured = width > 0.0 && height > 0.0;
        let rel =
            move |position: Point<Pixels>| (position.x / px(1.) - bx, position.y / px(1.) - by);
        let bounds_cell = self.diagram_bounds.clone();
        let view = cx.entity_id();
        div()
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
            })
    }
}
