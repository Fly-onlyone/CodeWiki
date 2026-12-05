//! What the host application lends the components.
//!
//! The components draw from the active gpui-kit theme. A host that draws its
//! surfaces in its own way (translucent glass, tinted borders, colors of its
//! brand) tells them so through one [`Host`], set once at start with
//! [`Host::set`]. Without one, every field has a plain default: opaque
//! surfaces, the theme's own border, no accent line, and the theme's own
//! colors.

use gpui_kit::component::{ActiveTheme as _, Theme};
use gpui_kit::{App, Div, Global, Hsla, SharedString, div};

/// The host's look, as plain values and functions.
#[derive(Clone)]
pub struct Host {
    /// How opaque a card's fill is, from 0 (clear) to 1 (solid), in the
    /// frame being drawn. Default: 1.
    pub pane_opacity: fn(&App) -> f32,
    /// The surface a chrome color is drawn as: the sidebar's, behind a list
    /// whose labels wash the text a search found. Default: the color itself.
    pub tinted: fn(Hsla, &App) -> Hsla,
    /// The border of a card and of a raised paper. Default: the theme's
    /// `border`.
    pub border: fn(&App) -> Hsla,
    /// A line across the top edge of a card, between its rounded corners.
    /// Default: none.
    pub hairline: fn(&App) -> Div,
    /// The secondary accent: the color of a list's subheader. Default: the
    /// theme's `link`.
    pub secondary: fn(&Theme) -> Hsla,
    /// The tertiary accent: the bar on a selected row. Default: the theme's
    /// `primary`.
    pub tertiary: fn(&Theme) -> Hsla,
    /// The name a snackbar's header shows. Default: none.
    pub name: Option<SharedString>,
    /// The image a snackbar's header shows before the name, as a path the
    /// host's asset source serves. Default: none.
    pub logo: Option<SharedString>,
}

impl Global for Host {}

/// Used when no [`Host`] is set.
static DEFAULT: Host = Host::DEFAULT;

fn opaque(_: &App) -> f32 {
    1.0
}

fn untinted(color: Hsla, _: &App) -> Hsla {
    color
}

fn theme_border(cx: &App) -> Hsla {
    cx.theme().border
}

fn no_hairline(_: &App) -> Div {
    div()
}

fn link(theme: &Theme) -> Hsla {
    theme.link
}

fn primary(theme: &Theme) -> Hsla {
    theme.primary
}

impl Host {
    /// The plain look: what the components draw with when no host is set.
    pub const DEFAULT: Self = Self {
        pane_opacity: opaque,
        tinted: untinted,
        border: theme_border,
        hairline: no_hairline,
        secondary: link,
        tertiary: primary,
        name: None,
        logo: None,
    };

    /// The host in effect.
    pub fn of(cx: &App) -> &Self {
        cx.try_global::<Self>().unwrap_or(&DEFAULT)
    }

    /// Make this the host for every component from now on.
    pub fn set(self, cx: &mut App) {
        cx.set_global(self);
    }
}

impl Default for Host {
    fn default() -> Self {
        Self::DEFAULT
    }
}
