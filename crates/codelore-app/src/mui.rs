//! The controls, drawn to Material UI's measurements: the `gpui-mui` crate,
//! under the name the app has always used for them. What the app lends the
//! crate (its glass, its brand colors, its name and logo, its zoom and its
//! motion factor) is set at start, in `main`.
//!
//! The crate's tests that need the app's bundled themes are here.

pub use gpui_mui::*;

#[cfg(test)]
mod tests {
    use crate::contrast::{self, AA, WHITE};

    /// The lighter surface of the suggestion list must not cost it its
    /// text: a row's label and the quieter line under it, in every bundled
    /// dark theme.
    #[test]
    fn the_lifted_list_keeps_every_bundled_dark_theme_readable() {
        let mut themes = 0;
        let mut least = 1.0_f32;
        for content in crate::bundled_themes::BUNDLED {
            let set: serde_json::Value = serde_json::from_str(content).unwrap();
            for theme in set["themes"].as_array().unwrap() {
                if theme["mode"] != "dark" {
                    continue;
                }
                let color = |key: &str| {
                    theme["colors"][key]
                        .as_str()
                        .and_then(contrast::parse_hex)
                        .unwrap_or_else(|| panic!("{} has no {key}", theme["name"]))
                };
                let popover = color("popover.background");
                let texts = [color("popover.foreground"), color("muted.foreground")];
                let share = super::autocomplete::lift(popover, &texts);
                let surface = contrast::over(WHITE, share, popover);
                for text in texts {
                    let ratio = contrast::ratio(text, surface);
                    assert!(ratio >= AA, "{}: {ratio} at {share}", theme["name"]);
                }
                least = least.min(share);
                themes += 1;
            }
        }
        assert!(themes >= 8, "{themes} dark themes");
        // Lighter than the plain surface in every theme, or the list does
        // not stand out there.
        assert!(least >= 0.04, "the least lift is {least}");
    }
}
