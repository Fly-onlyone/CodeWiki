use crate::*;

impl AppView {
    /// The dependency graph: a canvas for edges and nodes, labels on top.
    pub(crate) fn graph_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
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
        // Take more candidates than the cap, then drop every label that would
        // sit on a higher-ranked one, so names stay readable. The check runs
        // on the screen positions of this frame, so it follows pan and zoom.
        let candidates = graph::label_candidates(&data, &visible, 80);
        let labels = graph::place_labels(
            &candidates,
            |index, x, y| {
                let node = &data.nodes[index];
                let radius = graph::radius(node.rank, data.max_rank, camera.zoom);
                graph::label_box(x, y, radius, graph::label_width(&node.name))
            },
            28,
        );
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
        let view = div()
            .id("graph")
            .relative()
            .flex_1()
            .min_h_0()
            .h_full()
            .overflow_hidden();
        let mut view = Self::graph_pointer(view, bx, by, cx).child(
            canvas(
                |bounds, _, _| bounds,
                move |_, bounds: Bounds<Pixels>, window, _| {
                    let started = std::time::Instant::now();
                    let (ox, oy) = (bounds.origin.x / px(1.), bounds.origin.y / px(1.));
                    let (w, h) = (bounds.size.width / px(1.), bounds.size.height / px(1.));
                    bounds_cell.set([ox, oy, w, h]);

                    paint_graph(
                        &paint_data,
                        &camera,
                        [ox, oy, w, h],
                        &palette,
                        edge_color,
                        window,
                    );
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
        for (index, [left, top, _, _]) in labels {
            view = view.child(
                div()
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .h(px(graph::LABEL_HEIGHT))
                    .px(px(graph::LABEL_PAD))
                    .flex()
                    .items_center()
                    .rounded(px(4.))
                    .bg(theme.background.opacity(0.72))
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

    /// The graph's pointer: a drag pans it, a click that did not drag opens
    /// the node under the cursor, and the wheel zooms about the cursor.
    fn graph_pointer(view: Stateful<Div>, bx: f32, by: f32, cx: &Context<Self>) -> Stateful<Div> {
        let rel =
            move |position: Point<Pixels>| (position.x / px(1.) - bx, position.y / px(1.) - by);
        view.on_mouse_down(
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
                if !moved && let (Some(data), Some(camera)) = (this.graph.clone(), this.camera) {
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
    }
}

/// Paints the graph's edges and nodes in `[ox, oy, w, h]`: one stroked path
/// carries every edge, and the shapes are batched into one filled path per
/// color.
fn paint_graph(
    data: &graph::GraphData,
    camera: &graph::Camera,
    [ox, oy, w, h]: [f32; 4],
    palette: &[Hsla; 6],
    edge_color: Hsla,
    window: &mut Window,
) {
    // One stroked path carries every edge; edges are
    // sampled when too many are in view.
    let in_view = graph::visible_nodes(data, camera, w, h);
    // Zoomed out on a large graph, drawing every node costs
    // more than a frame. Draw density cells instead; detail
    // returns as the user zooms in.
    let overview = in_view.len() > graph::DETAIL_LIMIT;
    let edge_budget = if overview { 1200 } else { 2500 };
    let edges = graph::visible_edges(data, camera, w, h, edge_budget);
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
    let mut batches: Vec<Option<PathBuilder>> = (0..palette.len()).map(|_| None).collect();
    let mut add = |color: usize, points: &[Point<Pixels>]| {
        batches[color % palette.len()]
            .get_or_insert_with(PathBuilder::fill)
            .add_polygon(points, true);
    };
    if overview {
        let side = graph::cell_size(w, h) - 1.0;
        for cell in graph::density_cells(data, camera, w, h) {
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
            let node = &data.nodes[index];
            let r = graph::radius(node.rank, data.max_rank, camera.zoom);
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
}
