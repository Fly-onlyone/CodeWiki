//! The icons the components draw, and the asset source that serves them.
//!
//! Each is a Material Icon, as an SVG file in `icons/` built from the path
//! data of `@mui/icons-material`, embedded in the binary here. A host draws
//! its own icons as [`Glyph`]s too, named with [`Glyph::new`].

use std::borrow::Cow;

use gpui_kit::assets::{Assets as KitAssets, IconNamed};
use gpui_kit::{AssetSource, Result, SharedString};

/// An icon: the path its SVG is served under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Glyph(&'static str);

impl Glyph {
    /// The icon served under `path` by the host's asset source.
    pub const fn new(path: &'static str) -> Self {
        Self(path)
    }

    /// The path the icon is served under.
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

impl IconNamed for Glyph {
    fn path(self) -> SharedString {
        self.0.into()
    }
}

/// Where this crate's icons are served.
const FOLDER_PATH: &str = "gpui-mui/icons/";

/// Declare the crate's icons: embed each file, and name it as a constant.
macro_rules! icons {
    ($($name:ident = $file:literal),* $(,)?) => {
        $(pub const $name: Glyph = Glyph(concat!("gpui-mui/icons/", $file, ".svg"));)*
        /// Every icon above, with its bytes.
        const EMBEDDED: &[(Glyph, &[u8])] = &[
            $(($name, include_bytes!(concat!("../icons/", $file, ".svg")))),*
        ];
    };
}

icons! {
    CLOSE = "close",
    SUCCESS = "check-circle-outline",
    INFO = "info-outlined",
    WARNING = "report-problem-outlined",
    ERROR = "error-outline",
    // The arrow of a select.
    DROP_DOWN = "arrow-drop-down",
    // The three states of a checkbox, as MUI's `Checkbox` draws them.
    CHECK_BOX = "check-box",
    CHECK_BOX_BLANK = "check-box-outline-blank",
    CHECK_BOX_INDETERMINATE = "indeterminate-check-box",
}

/// The crate's asset source: its own icons, then gpui-kit's defaults, which
/// the kit's components need. A host with icons of its own serves them first
/// and hands every other path to this one.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match EMBEDDED.iter().find(|(glyph, _)| glyph.0 == path) {
            Some((_, bytes)) => Ok(Some(Cow::Borrowed(bytes))),
            None => KitAssets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths: Vec<SharedString> = EMBEDDED
            .iter()
            .filter(|(glyph, _)| glyph.0.starts_with(path) || FOLDER_PATH.starts_with(path))
            .map(|(glyph, _)| glyph.0.into())
            .collect();
        for path in KitAssets.list(path)? {
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
        Ok(paths)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_loads_as_svg() {
        for (glyph, _) in EMBEDDED {
            let path = glyph.path();
            assert!(path.starts_with(FOLDER_PATH), "{path}");
            let bytes = Assets
                .load(&path)
                .unwrap_or_else(|error| panic!("{path}: {error}"))
                .unwrap_or_else(|| panic!("{path} is not embedded"));
            // A Material icon is drawn on a 24 unit grid and filled.
            let svg = std::str::from_utf8(&bytes).unwrap();
            assert!(svg.starts_with("<svg"), "{path} is not an SVG");
            assert!(svg.contains(r#"viewBox="0 0 24 24""#), "{path}");
            assert!(svg.contains("<path d=\""), "{path} has no path");
        }
    }

    #[test]
    fn the_kit_icons_still_load_and_an_unknown_path_is_an_error() {
        assert!(matches!(Assets.load("icons/chevron-down.svg"), Ok(Some(_))));
        assert!(Assets.load("gpui-mui/icons/no-such-icon.svg").is_err());
        let paths = Assets.list("gpui-mui/").unwrap();
        assert_eq!(paths.len(), EMBEDDED.len());
    }
}
