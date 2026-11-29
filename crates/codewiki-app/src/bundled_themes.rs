//! The themes that ship with the app: their files and the order the theme
//! menu lists them in. Both the theme registry (`themes`) and the contrast
//! standard (`standard`) read them, so they stand apart from both.

/// The bundled themes, in the order the theme menu lists them: the dark
/// ones, then the light ones.
pub(crate) const BUNDLED_NAMES: [&str; 12] = [
    "CodeWiki Violet",
    "CodeWiki Ember",
    "CodeWiki Lagoon",
    "CodeWiki Tide",
    "Dracula",
    "Nord",
    "Gruvbox Dark",
    "Rosé Pine",
    "CodeWiki Violet Light",
    "CodeWiki Ember Light",
    "CodeWiki Lagoon Light",
    "CodeWiki Tide Light",
];

/// The CodeWiki family. Kept apart from `BUNDLED` so tests can check it alone.
pub(crate) const CODEWIKI: &str = include_str!("../themes/codewiki.json");

pub(crate) const BUNDLED: [&str; 5] = [
    CODEWIKI,
    include_str!("../themes/dracula.json"),
    include_str!("../themes/nord.json"),
    include_str!("../themes/gruvbox.json"),
    include_str!("../themes/rose-pine.json"),
];
