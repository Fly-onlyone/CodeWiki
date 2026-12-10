//! Mermaid diagram rendering for CodeWiki.
//!
//! All rendering goes through this crate so the renderer can be replaced in
//! one place. Flowcharts, sequence diagrams and state diagrams are supported;
//! any other diagram type returns an error and the caller shows the source.

use merman::{OperationControl, PngRequest, RenderOutput, RenderRequest, Renderer, SvgRequest};

/// Diagram palette. Chosen to match the surface the diagram is drawn on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Palette {
    Light,
    Dark,
}

/// Apply a palette with Mermaid's own `init` directive, unless the diagram
/// already carries one.
fn themed(source: &str, palette: Palette) -> String {
    if palette == Palette::Light || source.trim_start().starts_with("%%{") {
        return source.to_string();
    }
    format!("%%{{init: {{\"theme\": \"dark\"}}}}%%\n{source}")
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
    let source = &lenient(source);
    let output = Renderer::new()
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
    let mut request = PngRequest {
        svg: SvgRequest::default(),
        options: Default::default(),
    };
    request.options.scale = scale;
    let output = Renderer::new()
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
/// does, from the `viewBox` of its SVG.
fn natural_size(source: &str) -> Option<(u32, u32)> {
    let svg = render_svg(source).ok()?;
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
/// SVG.
pub fn render_png_drawn(source: &str, palette: Palette, asked: f32) -> Result<Drawn, String> {
    let png = render_png_scaled(source, palette, asked)?;
    let scale = match png_size(&png) {
        Some((width, height))
            if width.max(height) >= MAX_SIDE
                || u64::from(width) * u64::from(height) * 100 >= MAX_PIXELS * 98 =>
        {
            natural_size(source).map_or(asked, |natural| used_scale(natural, asked))
        }
        _ => asked,
    };
    Ok(Drawn { png, scale })
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_diagram_wider_than_the_limit_reports_the_scale_it_really_has() {
        let chain: Vec<String> = (0..70).map(|n| format!("N{n}[Node {n}]")).collect();
        let source = format!("flowchart LR\n    {}\n", chain.join(" --> "));
        let (natural_width, _) = natural_size(&source).unwrap();
        assert!(natural_width > MAX_SIDE, "{natural_width}");
        for asked in [1.0, 2.0] {
            let drawn = render_png_drawn(&source, Palette::Light, asked).unwrap();
            let (width, _) = png_size(&drawn.png).unwrap();
            assert!(width <= MAX_SIDE);
            assert!(drawn.scale < 1.0, "{}", drawn.scale);
            // Its pixels are the diagram's units times the scale it reports.
            let expected = f64::from(natural_width) * f64::from(drawn.scale);
            assert!(
                (expected - f64::from(width)).abs() <= 2.0,
                "{expected} {width}"
            );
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
            "flowchart LR\n    n0[cw-core]\n    n1[cw-parse] --> n0\n",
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
