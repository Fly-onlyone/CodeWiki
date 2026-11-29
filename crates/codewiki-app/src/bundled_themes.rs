//! The themes that ship with the app: their files and the order the theme
//! menu lists them in. Both the theme registry (`themes`) and the contrast
//! standard (`standard`) read them, so they stand apart from both.

/// The bundled themes, in the order the theme menu lists them: the dark
/// ones, then the light ones.
pub(crate) const BUNDLED_NAMES: [&str; 12] = [
    "GitHub Dark Dimmed",
    "Everforest Dark",
    "Solarized Dark",
    "Ayu Mirage",
    "Dracula",
    "Nord",
    "Gruvbox Dark",
    "Rosé Pine",
    "GitHub Light",
    "Everforest Light",
    "Solarized Light",
    "Ayu Light",
];

/// The reference families: the four that come dark and light. `standard`
/// reads the levels of a user's theme from them. Kept apart from `BUNDLED`
/// so tests can check them alone.
pub(crate) const REFERENCE: [&str; 4] = [
    include_str!("../themes/github.json"),
    include_str!("../themes/everforest.json"),
    include_str!("../themes/solarized.json"),
    include_str!("../themes/ayu.json"),
];

pub(crate) const BUNDLED: [&str; 8] = [
    REFERENCE[0],
    REFERENCE[1],
    REFERENCE[2],
    REFERENCE[3],
    include_str!("../themes/dracula.json"),
    include_str!("../themes/nord.json"),
    include_str!("../themes/gruvbox.json"),
    include_str!("../themes/rose-pine.json"),
];
