//! Mermaid diagram rendering for CodeLore.
//!
//! All rendering goes through this crate so the renderer can be replaced in
//! one place. Flowcharts, sequence diagrams and state diagrams are supported;
//! any other diagram type returns an error and the caller shows the source.

use merman::{
    LayoutBackend, OperationControl, PngRequest, RenderOutput, RenderRequest, Renderer, SvgRequest,
};

/// The renderer, laying graphs out with Dagre as merman did before 0.12.
/// Mermaid 12 picks ELK by default, which needs the `layout-elk` feature and
/// its EPL-2.0 notices in every package; Dagre keeps the diagrams as they were.
fn renderer() -> Renderer {
    Renderer::builder()
        .with_default_layout(LayoutBackend::Dagre)
        .build()
        .expect("the builder fails only on unbounded limits, and none are set")
}

/// Diagram palette. Chosen to match the surface the diagram is drawn on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Palette {
    Light,
    Dark,
}

/// What the dark palette sets on top of `redux-dark-color`, as Mermaid's
/// `themeVariables`. The theme's own nodes are near black (`#111113`) with a
/// white border, which sits hard on the app's slate and violet surfaces. Here
/// a node is a faint lift of whatever surface shows through (the canvas is
/// clear, so a translucent fill follows every dark theme), with a soft
/// border and light text, and edges are a quiet blue grey.
const DARK_VARIABLES: &[(&str, &str)] = &[
    // Flowchart and state nodes.
    ("mainBkg", "#ffffff14"),
    ("nodeBorder", "#8e98bd"),
    ("primaryColor", "#ffffff14"),
    ("primaryBorderColor", "#8e98bd"),
    ("primaryTextColor", "#e4e6ee"),
    ("nodeTextColor", "#e4e6ee"),
    ("textColor", "#e4e6ee"),
    // Edges, arrows and their labels.
    ("lineColor", "#a3acc8"),
    ("arrowheadColor", "#a3acc8"),
    ("edgeLabelBackground", "#2a2f3c"),
    // Subgraphs.
    ("clusterBkg", "#ffffff0a"),
    ("clusterBorder", "#59627f"),
    // State diagrams: their states, start and end marks, transitions and
    // composite states.
    ("stateBkg", "#ffffff14"),
    ("stateBorder", "#8e98bd"),
    ("stateLabelColor", "#e4e6ee"),
    ("specialStateColor", "#a3acc8"),
    ("innerEndBackground", "#a3acc8"),
    ("compositeBackground", "#ffffff0a"),
    ("compositeTitleBackground", "#ffffff14"),
    ("compositeBorder", "#59627f"),
    ("transitionColor", "#a3acc8"),
    ("transitionLabelColor", "#e4e6ee"),
    ("labelBackgroundColor", "#2a2f3c"),
    // Sequence diagrams.
    ("actorBkg", "#ffffff14"),
    ("actorBorder", "#8e98bd"),
    ("actorTextColor", "#e4e6ee"),
    ("actorLineColor", "#7d87a8"),
    ("signalColor", "#a3acc8"),
    ("signalTextColor", "#e4e6ee"),
    ("labelBoxBkgColor", "#2a2f3c"),
    ("labelBoxBorderColor", "#8e98bd"),
    ("labelTextColor", "#e4e6ee"),
    ("loopTextColor", "#e4e6ee"),
    ("noteBkgColor", "#3a3a4d"),
    ("noteBorderColor", "#8e98bd"),
    ("noteTextColor", "#e4e6ee"),
    ("activationBkgColor", "#3b4259"),
    ("activationBorderColor", "#8e98bd"),
    ("sequenceNumberColor", "#1e2230"),
];

/// Apply a palette with Mermaid's own `init` directive, unless the diagram
/// already carries one.
fn themed(source: &str, palette: Palette) -> String {
    if palette == Palette::Light || source.trim_start().starts_with("%%{") {
        return source.to_string();
    }
    // Mermaid 12 draws in "redux-color" by default; its dark twin keeps the
    // same font and shapes.
    let variables: Vec<String> = DARK_VARIABLES
        .iter()
        .map(|(name, color)| format!("\"{name}\": \"{color}\""))
        .collect();
    format!(
        "%%{{init: {{\"theme\": \"redux-dark-color\", \"themeVariables\": {{{}}}}}}}%%\n{source}",
        variables.join(", ")
    )
}

/// Repair a mistake common in hand-written flowcharts: a node label that
/// is a URL path, `Agent[/ws/agent]`. Mermaid reads `[/` as the start of a
/// slanted shape and rejects the diagram when no `/]` or `\]` closes it.
/// Such labels are quoted, `Agent["/ws/agent"]`; real slanted shapes and
/// other diagram types are left alone.
pub fn lenient(source: &str) -> String {
    let kind = source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"))
        .unwrap_or("");
    if !(kind.starts_with("flowchart") || kind.starts_with("graph")) {
        return source.to_string();
    }
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(open) = rest.find("[/") {
        let (before, tail) = rest.split_at(open);
        out.push_str(before);
        let line_end = tail.find('\n').unwrap_or(tail.len());
        match tail[..line_end].find(']') {
            Some(close)
                if !tail[..close].ends_with('/')
                    && !tail[..close].ends_with('\\')
                    && !tail[..close].contains('"') =>
            {
                out.push_str(&format!("[\"{}\"]", &tail[1..close]));
                rest = &tail[close + 1..];
            }
            _ => {
                out.push_str("[/");
                rest = &tail[2..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Render Mermaid source to an SVG document.
pub fn render_svg(source: &str) -> Result<String, String> {
    svg_of(&lenient(source))
}

/// The SVG of Mermaid source that is ready to render.
fn svg_of(source: &str) -> Result<String, String> {
    let output = renderer()
        .render(RenderRequest::svg(
            source,
            OperationControl::new(),
            SvgRequest::default(),
        ))
        .map_err(|e| e.to_string())?;
    match output {
        RenderOutput::Svg(Some(svg)) => Ok(svg.svg().to_string()),
        _ => Err("no Mermaid diagram detected".to_string()),
    }
}

/// Render Mermaid source to PNG bytes, one pixel per unit of the diagram.
pub fn render_png(source: &str, palette: Palette) -> Result<Vec<u8>, String> {
    render_png_scaled(source, palette, 1.0)
}

/// [`render_png`] with `scale` pixels per unit of the diagram, for a view
/// that enlarges it. The renderer holds an image to 4096 pixels a side, so a
/// large diagram comes back smaller than `scale` asks for, in its ratio.
pub fn render_png_scaled(source: &str, palette: Palette, scale: f32) -> Result<Vec<u8>, String> {
    let source = &themed(&lenient(source), palette);
    // A clear canvas: a dark theme would paint a plate behind the diagram,
    // and the note's own surface shows around the shapes in both palettes.
    // The theme's background stays, as its line colours derive from it.
    let mut request = PngRequest {
        svg: SvgRequest::default().with_background(merman::theme::Color::rgba(0, 0, 0, 0)),
        options: Default::default(),
    };
    request.options.scale = scale;
    let output = renderer()
        .render(RenderRequest::png(source, OperationControl::new(), request))
        .map_err(|e| e.to_string())?;
    match output {
        RenderOutput::Png(Some(png)) => Ok(png.into_bytes()),
        _ => Err("no Mermaid diagram detected".to_string()),
    }
}

/// Longest side, and most pixels, a picture of the renderer has.
pub const MAX_SIDE: u32 = 4096;
pub const MAX_PIXELS: u64 = MAX_SIDE as u64 * MAX_SIDE as u64;

/// The pixels per unit a picture really has when `asked` is the scale it was
/// drawn with: the renderer shrinks a picture that would pass [`MAX_SIDE`] or
/// [`MAX_PIXELS`]. `natural` is the diagram's size at one pixel per unit.
pub fn used_scale(natural: (u32, u32), asked: f32) -> f32 {
    let (width, height) = (f64::from(natural.0.max(1)), f64::from(natural.1.max(1)));
    let by_side = f64::from(MAX_SIDE) / width.max(height);
    let by_area = (MAX_PIXELS as f64 / (width * height)).sqrt();
    asked.min(by_side as f32).min(by_area as f32)
}

/// A drawn diagram and the pixels per unit it has.
pub struct Drawn {
    pub png: Vec<u8>,
    pub scale: f32,
}

/// Width and height of a PNG, from its header.
fn png_size(png: &[u8]) -> Option<(u32, u32)> {
    let field = |at: usize| Some(u32::from_be_bytes(png.get(at..at + 4)?.try_into().ok()?));
    Some((field(16)?, field(20)?))
}

/// The size of a diagram in units, whole units rounded up as the renderer
/// does, from the `viewBox` of the SVG of the source as it is drawn in
/// `palette`.
fn natural_size(source: &str, palette: Palette) -> Option<(u32, u32)> {
    let svg = svg_of(&themed(&lenient(source), palette)).ok()?;
    let root = &svg[svg.find("<svg")?..];
    let root = &root[..root.find('>')?];
    let view_box = root.split("viewBox=\"").nth(1)?.split('"').next()?;
    let numbers: Vec<f64> = view_box
        .split([' ', ','])
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse().ok())
        .collect();
    let [_, _, width, height] = numbers[..] else {
        return None;
    };
    Some((width.ceil().max(1.0) as u32, height.ceil().max(1.0) as u32))
}

/// [`render_png_scaled`] with the scale the picture really has. For a picture
/// the renderer held to its limits, the diagram's natural size comes from its
/// SVG, or, when that has none, from drawing it at one pixel per unit.
pub fn render_png_drawn(source: &str, palette: Palette, asked: f32) -> Result<Drawn, String> {
    let png = render_png_scaled(source, palette, asked)?;
    let scale = match png_size(&png) {
        Some((width, height))
            if width.max(height) >= MAX_SIDE
                || u64::from(width) * u64::from(height) * 100 >= MAX_PIXELS * 98 =>
        {
            let natural = natural_size(source, palette)
                .or_else(|| png_size(&render_png_scaled(source, palette, 1.0).ok()?));
            natural.map_or(asked, |natural| used_scale(natural, asked))
        }
        _ => asked,
    };
    Ok(Drawn { png, scale })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fill and the stroke of the nodes' rule in the SVG's style sheet.
    fn node_paint(svg: &str) -> (String, String) {
        let rule = svg
            .split("#merman .node rect")
            .nth(1)
            .and_then(|rest| rest.split('{').nth(1))
            .and_then(|rest| rest.split('}').next())
            .unwrap_or_else(|| panic!("no node rule in {svg:.200}"));
        let value = |name: &str| {
            let tail = rule.split(&format!("{name}:")).nth(1).unwrap_or("");
            tail.split(';').next().unwrap_or("").to_ascii_lowercase()
        };
        (value("fill"), value("stroke"))
    }

    #[test]
    fn the_dark_palettes_nodes_are_not_black_with_a_white_border() {
        let flowchart = "flowchart LR\n  A[Start here] --> B[Then this]\n";
        let dark = svg_of(&themed(flowchart, Palette::Dark)).unwrap();
        let (fill, stroke) = node_paint(&dark);
        // The theme's own nodes: near black, outlined in white.
        for plain in ["", "#000", "#000000", "#111113", "#fff", "#ffffff"] {
            assert_ne!(fill, plain);
            assert_ne!(stroke, plain);
        }
        assert_eq!((fill.as_str(), stroke.as_str()), ("#ffffff14", "#8e98bd"));
        // A state's fill is set too, and the look's own rule, which comes
        // after the plain one, gives its border.
        let state = "stateDiagram-v2\n    [*] --> Idle\n    Idle --> Busy\n";
        let dark = svg_of(&themed(state, Palette::Dark)).unwrap();
        assert_eq!(node_paint(&dark).0, "#ffffff14");
        assert!(
            dark.contains("[data-look=\"neo\"].node rect") && dark.contains("stroke:#8e98bd;"),
            "{dark:.300}"
        );
        // The light palette keeps the theme's colors.
        let light = svg_of(&themed(flowchart, Palette::Light)).unwrap();
        assert_ne!(node_paint(&light).0, "#ffffff14");
    }

    #[test]
    fn the_light_palette_and_a_diagram_with_its_own_directive_are_left_as_written() {
        let source = "flowchart LR\n  A --> B\n";
        assert_eq!(themed(source, Palette::Light), source);
        let own = "%%{init: {\"theme\": \"forest\"}}%%\nflowchart LR\n  A --> B\n";
        assert_eq!(themed(own, Palette::Dark), own);
        let dark = themed(source, Palette::Dark);
        assert!(
            dark.ends_with(source) && dark.starts_with("%%{init:"),
            "{dark}"
        );
        // The directive is JSON that Mermaid reads: every name once.
        let names: std::collections::HashSet<&str> =
            DARK_VARIABLES.iter().map(|(name, _)| *name).collect();
        assert_eq!(names.len(), DARK_VARIABLES.len());
    }

    #[test]
    fn a_picture_past_the_limits_has_less_than_the_scale_asked_for() {
        assert_eq!(used_scale((300, 100), 2.0), 2.0);
        // 2000 units tall, at 2.5 the picture would be 5000 pixels.
        let used = used_scale((300, 2000), 2.5);
        assert!((used - 2.048).abs() < 1e-3, "{used}");
        // A square one is held by the pixel count: 4096 pixels a side.
        assert!(used_scale((3000, 3000), 2.0) <= 4096.0 / 3000.0 + 1e-3);
        assert_eq!(used_scale((0, 0), 1.0), 1.0);
    }

    #[test]
    fn the_pixel_count_never_holds_a_picture_back_before_its_side_does() {
        // Both sides are at most 4096, so the area limit is never the first.
        let used = used_scale((4000, 4090), 2.0);
        assert!((used - 4096.0 / 4090.0).abs() < 1e-4, "{used}");
    }

    /// A chain of 70 nodes, which passes 4096 units along its direction.
    fn chain(direction: &str) -> String {
        let nodes: Vec<String> = (0..70).map(|n| format!("N{n}[Node {n}]")).collect();
        format!("flowchart {direction}\n    {}\n", nodes.join(" --> "))
    }

    #[test]
    fn a_diagram_past_the_limit_reports_the_scale_it_really_has() {
        // Wide, held back by its width, and tall, held back by its height;
        // in both palettes, at scale 1 and 2.
        for (direction, by_width) in [("LR", true), ("TD", false)] {
            let source = chain(direction);
            for palette in [Palette::Light, Palette::Dark] {
                let (natural_width, natural_height) = natural_size(&source, palette).unwrap();
                let side = if by_width {
                    natural_width
                } else {
                    natural_height
                };
                assert!(side > MAX_SIDE, "{direction}: {side}");
                for asked in [1.0, 2.0] {
                    let drawn = render_png_drawn(&source, palette, asked).unwrap();
                    let (width, height) = png_size(&drawn.png).unwrap();
                    assert!(width.max(height) <= MAX_SIDE);
                    assert!(drawn.scale < 1.0, "{}", drawn.scale);
                    // Its pixels are the diagram's units times the scale it
                    // reports.
                    let (pixels, units) = if by_width {
                        (width, natural_width)
                    } else {
                        (height, natural_height)
                    };
                    let expected = f64::from(units) * f64::from(drawn.scale);
                    assert!(
                        (expected - f64::from(pixels)).abs() <= 2.0,
                        "{direction} {asked}: {expected} {pixels}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_small_diagram_is_drawn_at_the_scale_asked_for() {
        let drawn = render_png_drawn("flowchart LR\n    A --> B\n", Palette::Light, 1.5).unwrap();
        assert_eq!(drawn.scale, 1.5);
        assert_eq!(&drawn.png[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn quotes_path_labels_and_keeps_real_shapes() {
        let broken = "flowchart LR\n    Agent[/ws/agent] --> Market[/ws/market]\n";
        assert!(render_svg("flowchart LR\n    A[plain]\n").is_ok());
        let fixed = lenient(broken);
        assert_eq!(
            fixed,
            "flowchart LR\n    Agent[\"/ws/agent\"] --> Market[\"/ws/market\"]\n"
        );
        let svg = render_svg(broken).unwrap();
        assert!(svg.contains("/ws/agent"), "{svg:.80}");
        // Parallelograms, trapezoids and quoted labels are valid as written.
        for valid in [
            "flowchart LR\n    A[/input/] --> B[/wide\\]\n",
            "graph TD\n    A[\"/already/quoted\"]\n",
        ] {
            assert_eq!(lenient(valid), valid);
        }
        // Other diagram kinds are never rewritten.
        let sequence = "sequenceDiagram\n    a->>b: GET [/x]\n";
        assert_eq!(lenient(sequence), sequence);
    }

    #[test]
    fn renders_the_diagram_kinds_notes_use() {
        for source in [
            "flowchart LR\n    n0[cl-core]\n    n1[cl-parse] --> n0\n",
            "sequenceDiagram\n    autonumber\n    participant a as App\n    participant b as Backend\n    a->>b: update()\n",
            "stateDiagram-v2\n    [*] --> Idle\n    Idle --> Busy\n",
        ] {
            let svg = render_svg(source).unwrap_or_else(|e| panic!("{e}: {source}"));
            assert!(svg.starts_with("<svg"), "{svg:.40}");
            let png = render_png(source, Palette::Light).unwrap();
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
            let dark = render_png(source, Palette::Dark).unwrap();
            assert_ne!(png, dark, "the dark palette changes the image");
        }
    }

    /// The RGBA rows of a PNG and its width.
    fn rgba(png: &[u8]) -> (usize, Vec<u8>) {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
        decoder.set_transformations(png::Transformations::EXPAND);
        let mut reader = decoder.read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels).unwrap();
        assert_eq!(info.color_type, png::ColorType::Rgba, "{info:?}");
        pixels.truncate(info.buffer_size());
        (info.width as usize, pixels)
    }

    #[test]
    fn a_dark_diagram_has_no_plate_and_the_light_ones_lines_and_size() {
        let source = "flowchart LR\n  A[Start here] --> B[Then this]\n";
        let light = render_png(source, Palette::Light).unwrap();
        let dark = render_png(source, Palette::Dark).unwrap();
        assert_eq!(size(&dark), size(&light), "the labels keep their font");
        // The note's own surface shows around the shapes in both palettes.
        let (width, light) = rgba(&light);
        let (_, dark) = rgba(&dark);
        assert_eq!(dark[3], 0, "{:?}", &dark[..4]);
        assert_eq!(light[3], 0, "{:?}", &light[..4]);
        // The middle row crosses both boxes and the edge between them. The
        // dark boxes are a faint wash, so any ink counts.
        let drawn = |pixels: &[u8]| {
            let row = pixels.len() / (width * 4) / 2 * width * 4;
            pixels[row..row + width * 4]
                .chunks(4)
                .filter(|pixel| pixel[3] > 0)
                .count()
        };
        let (light, dark) = (drawn(&light), drawn(&dark));
        assert!(
            light > 0 && dark.abs_diff(light) * 10 <= light,
            "{dark} of {light}"
        );
    }

    /// Width and height a PNG states in its header.
    fn size(png: &[u8]) -> (u32, u32) {
        let field = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
        (field(16), field(20))
    }

    #[test]
    fn a_scaled_diagram_has_that_many_times_the_pixels() {
        let source = "flowchart LR\n    A --> B\n";
        let (width, height) = size(&render_png(source, Palette::Light).unwrap());
        let double = size(&render_png_scaled(source, Palette::Light, 2.0).unwrap());
        // The renderer rounds a size up to whole pixels before it scales.
        assert!(double.0.abs_diff(width * 2) <= 2, "{double:?} of {width}");
        assert!(double.1.abs_diff(height * 2) <= 2, "{double:?} of {height}");
    }

    #[test]
    fn reports_bad_input_instead_of_panicking() {
        assert!(render_svg("this is not a diagram").is_err());
        assert!(render_png("flowchart LR\n    A[unclosed\n", Palette::Dark).is_err());
        assert!(
            render_svg("pie title Pets\n    \"Dogs\" : 3\n").is_err(),
            "unsupported kinds are errors"
        );
    }
}
