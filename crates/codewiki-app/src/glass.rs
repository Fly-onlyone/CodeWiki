//! Glass: how see-through each surface is.
//!
//! The window sits on the Windows Mica backdrop and every surface is the
//! theme's color at less than full opacity. gpui-kit cannot blur inside a
//! window, so the backdrop is the only source of the glass look.
//!
//! Two kinds of surface exist. The *pane* carries the page: long text that
//! must stay readable whatever is behind the window. The *chrome* is
//! everything around it — title bar, sidebar, toolbar, tabs, details — and
//! shows more of the backdrop.
//!
//! How opaque each must be is worked out from the theme, not fixed: a surface
//! is as clear as it can be while its text keeps the contrast `contrast`
//! asks for. A theme with weak contrast therefore gets denser glass.
//!
//! A third kind is the *margin*: the empty sides of a page beside its reading
//! column. It carries no text, so it can be clearer than the chrome, and the
//! backdrop's sky shows through it. Soft fades join it to the column.
//!
//! The sky also shows behind the sidebar and the details pane, which are
//! chrome and carry text. There each of its colors is drawn only as strongly
//! as that text allows ([`sky_behind_chrome`]): the chrome keeps its opacity,
//! and the sky gives way.
//!
//! The chrome, the page and the borders are all tinted a little toward the
//! theme's primary color, so that every theme has a mood of its own. The tint
//! is faint: the theme's three brand colors carry its hues, and surfaces that
//! are as colored as they are would drown them.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{
    App, Div, Hsla, ParentElement as _, Styled as _, Window, WindowAppearance, div,
    linear_color_stop, linear_gradient, px,
};

use crate::contrast::{self, BLACK, Rgb, WHITE};

/// The least opaque the reading pane may be. Every text color of the CodeWiki
/// themes is checked at this value; at 0.85 the status colors of the light
/// themes fall below AA.
pub const PANE_FLOOR: f32 = 0.88;

/// How strongly a shape of the drifting backdrop colors it at its middle.
/// The chrome's opacity is fitted to it, so it is kept here; `backdrop`
/// reads it from here, and asks this module how strong its sky may be behind
/// the chrome ([`sky_behind_chrome`]), so the two modules need each other in
/// one direction only.
pub const BACKDROP_STRENGTH: f32 = 0.26;
// A tint, not a wash: the chrome allows for this much behind it, and a strong
// backdrop would force the chrome nearly opaque.
const _: () = assert!(BACKDROP_STRENGTH <= 0.3);

/// Chrome opacity when the backdrop is known to be on the theme's side: a
/// dark theme on a dark system, or light on light.
pub(crate) const CHROME_MATCHED_FLOOR: f32 = 0.62;
/// Chrome opacity when it is not: a dark theme over a light backdrop needs
/// far denser glass to keep muted text readable.
const CHROME_FLOOR: f32 = 0.86;

/// Margin opacity when the backdrop is on the theme's side. A margin holds no
/// text, so this is a matter of taste, not of contrast; chosen by eye on
/// 2026-11-24. On the other side the
/// margin takes the chrome's opacity: a dark page on clear light glass looks
/// like a hole.
pub(crate) const MARGIN_MATCHED: f32 = 0.35;
/// Width of the fade from a margin to the reading column where there is room
/// for all of it, in design units.
const FADE: f32 = 96.0;
/// Space at the column's full opacity on each side of its text, so that the
/// fade never runs under a letter, in design units.
const COLUMN_INSET: f32 = 12.0;
/// The most of a side that its fade may take. A side narrower than
/// `FADE / FADE_SHARE` gets a shorter fade, so that most of it stays a clear
/// margin: a side that is nearly all fade shows the sky too dimly to see.
const FADE_SHARE: f32 = 0.4;
/// The narrowest a side may be, margin and fade together, in design units. A
/// narrower one is left at the column's opacity.
const MIN_SIDE: f32 = 48.0;

/// Share of the primary color mixed into every chrome surface.
pub(crate) const CHROME_TINT: f32 = 0.06;
/// Share of the primary color mixed into the reading pane, as much as the
/// chrome so that the page and its frame read as one surface.
pub const PANE_TINT: f32 = 0.06;
/// How far borders are pulled toward the primary color.
const BORDER_PULL: f32 = 0.25;

/// Mica is the wallpaper, blurred and pulled toward the system mode's base
/// color. These are the lightest dark Mica and the darkest light Mica.
const DARK_MICA_LIMIT: Rgb = [0.25; 3];
const LIGHT_MICA_LIMIT: Rgb = [0.78; 3];
/// Any backdrop at all.
const UNKNOWN: [Rgb; 2] = [BLACK, WHITE];

/// What can be behind the chrome when the system is in the theme's mode:
/// Mica, with the drifting backdrop over it. The drifting shapes are theme
/// colors at [`BACKDROP_STRENGTH`]; taking them as pure white on a dark system
/// and pure black on a light one bounds any color they can be.
pub(crate) fn matched_backdrop(system_dark: bool) -> [Rgb; 2] {
    if system_dark {
        let lightest = contrast::over(WHITE, BACKDROP_STRENGTH, DARK_MICA_LIMIT);
        [BLACK, lightest]
    } else {
        let darkest = contrast::over(BLACK, BACKDROP_STRENGTH, LIGHT_MICA_LIMIT);
        [darkest, WHITE]
    }
}

/// Opacity of the two kinds of surface, from 0 (clear) to 1 (solid).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Levels {
    pub pane: f32,
    pub chrome: f32,
    /// The empty sides of a page, beside its reading column.
    pub margin: f32,
}

/// The levels of the frame being drawn, for components that are not handed
/// them.
impl gpui_kit::Global for Levels {}

impl Levels {
    /// Solid surfaces, for before the first frame.
    pub const OPAQUE: Self = Self {
        pane: 1.0,
        chrome: 1.0,
        margin: 1.0,
    };

    /// The levels for the active theme in this window.
    pub fn for_window(window: &Window, cx: &App) -> Self {
        let theme = cx.theme();
        Self::compute(
            rgb(tint(theme.background, theme.primary, PANE_TINT)),
            chrome_surface(cx),
            &texts(cx),
            theme.is_dark(),
            system_dark(window),
        )
    }

    /// Each surface is the theme's background with its tint mixed in.
    fn compute(
        pane_surface: Rgb,
        chrome_surface: Rgb,
        texts: &[Rgb],
        theme_dark: bool,
        system_dark: bool,
    ) -> Self {
        let pane = contrast::fit_alpha(pane_surface, texts, PANE_FLOOR, UNKNOWN);
        let matched = theme_dark == system_dark;
        let chrome = if matched {
            let behind = matched_backdrop(system_dark);
            contrast::fit_alpha(chrome_surface, texts, CHROME_MATCHED_FLOOR, behind)
        } else {
            contrast::fit_alpha(chrome_surface, texts, CHROME_FLOOR, UNKNOWN)
        };
        // Chrome is never denser than the pane it frames.
        let chrome = chrome.min(pane);
        Self {
            pane,
            chrome,
            margin: if matched {
                MARGIN_MATCHED.min(chrome)
            } else {
                chrome
            },
        }
    }

    /// A margin surface in `color`.
    pub fn margin(self, color: Hsla) -> Hsla {
        color.opacity(self.margin)
    }

    /// A pane surface in `color`.
    pub fn pane(self, color: Hsla) -> Hsla {
        color.opacity(self.pane)
    }

    /// A chrome surface in `color`.
    pub fn chrome(self, color: Hsla) -> Hsla {
        color.opacity(self.chrome)
    }
}

fn rgb(color: Hsla) -> Rgb {
    let color = color.to_rgb();
    [color.r, color.g, color.b]
}

fn system_dark(window: &Window) -> bool {
    matches!(
        window.appearance(),
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

/// The chrome's surface in the active theme, opaque.
fn chrome_surface(cx: &App) -> Rgb {
    let theme = cx.theme();
    rgb(tint(theme.background, theme.primary, CHROME_TINT))
}

/// The text colors a surface must keep readable. Links on the page and
/// section labels in the chrome are drawn in the link color.
fn texts(cx: &App) -> [Rgb; 3] {
    let theme = cx.theme();
    [
        rgb(theme.foreground),
        rgb(theme.muted_foreground),
        rgb(theme.link),
    ]
}

/// The share of its strength at which each of the sky's `colors` may be
/// drawn behind the chrome of this window, from 0 (not at all) to 1.
/// `strongest` is the opacity of the strongest thing drawn there.
///
/// The chrome's opacity is fitted to the drifting shapes alone, and for some
/// themes exactly: nothing lighter may come behind it on a dark system. A sky
/// color that is darker than that limit costs the text nothing and is drawn
/// in full; a lighter one is drawn as weakly as the weakest text needs.
pub fn sky_behind_chrome<const N: usize>(
    colors: [Hsla; N],
    strongest: f32,
    window: &Window,
    cx: &App,
) -> [f32; N] {
    let (theme_dark, system_dark) = (cx.theme().is_dark(), system_dark(window));
    if theme_dark != system_dark {
        // The chrome is fitted to any backdrop at all.
        return [1.0; N];
    }
    let levels = Levels::for_window(window, cx);
    let (surface, texts) = (chrome_surface(cx), texts(cx));
    let behind = matched_backdrop(system_dark);
    colors.map(|color| {
        sky_share(
            rgb(color),
            strongest,
            surface,
            levels.chrome,
            &texts,
            behind,
        )
    })
}

/// The largest share of `strongest` at which `color` may be painted over a
/// backdrop between the two in `behind`, such that every color in `texts`
/// stays readable on `surface` at `alpha` over it. In twentieths.
fn sky_share(
    color: Rgb,
    strongest: f32,
    surface: Rgb,
    alpha: f32,
    texts: &[Rgb],
    behind: [Rgb; 2],
) -> f32 {
    const STEPS: u8 = 20;
    let readable = |share: f32| {
        behind.iter().all(|&under| {
            let backdrop = contrast::over(color, strongest * share, under);
            texts
                .iter()
                .all(|&text| contrast::readable(text, surface, alpha, backdrop))
        })
    };
    (0..=STEPS)
        .rev()
        .map(|step| f32::from(step) / f32::from(STEPS))
        .find(|&share| readable(share))
        .unwrap_or(0.0)
}

/// `surface` with `share` of `primary` mixed in.
pub fn tint(surface: Hsla, primary: Hsla, share: f32) -> Hsla {
    surface.blend(primary.opacity(share))
}

/// A chrome surface: `surface` tinted toward the active theme's primary
/// color. Pass the result to [`Levels::chrome`].
pub fn tinted(surface: Hsla, cx: &App) -> Hsla {
    tint(surface, cx.theme().primary, CHROME_TINT)
}

/// The reading pane's surface: `surface` tinted toward the active theme's
/// primary color. Pass the result to [`Levels::pane`].
pub fn tinted_pane(surface: Hsla, cx: &App) -> Hsla {
    tint(surface, cx.theme().primary, PANE_TINT)
}

/// The clear side of a reading pane: a margin, and the fade from it to the
/// reading column. In design units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Side {
    pub margin: f32,
    pub fade: f32,
}

impl Side {
    /// How far in from the pane's side the sky shows: across the margin and
    /// its fade.
    pub fn clear(self) -> f32 {
        self.margin + self.fade
    }
}

/// The clear side beside a reading column whose text starts `gutter` in from
/// the pane's sides; `None` when there is no room for one. A wide gutter gets
/// the full fade and a margin of what is left; a narrower one gets a shorter
/// fade and keeps most of its width clear, so that the sky does not go out
/// when a pane opens.
pub fn side(gutter: f32) -> Option<Side> {
    let room = gutter - COLUMN_INSET;
    if room < MIN_SIDE {
        return None;
    }
    let fade = FADE.min(room * FADE_SHARE);
    Some(Side {
        margin: room - fade,
        fade,
    })
}

/// The surface of a reading pane: a clear `side` (from [`side`]) at each
/// edge, margin then fade, and the column at the pane's opacity between
/// them. Lay it under the page, filling the pane.
pub fn reading_surface(levels: Levels, side: Side, cx: &App) -> Div {
    use crate::zoom::px;
    let Side {
        margin,
        fade: width,
    } = side;
    let color = tinted_pane(cx.theme().background, cx);
    let (edge, column) = (levels.margin(color), levels.pane(color));
    // 90 degrees runs left to right, 270 right to left.
    let fade = |angle: f32| {
        linear_gradient(
            angle,
            linear_color_stop(edge, 0.),
            linear_color_stop(column, 1.),
        )
    };
    let strip = || div().h_full().flex_none();
    div()
        .flex()
        .size_full()
        .child(strip().w(px(margin)).bg(edge))
        .child(strip().w(px(width)).bg(fade(90.)))
        .child(div().h_full().flex_1().bg(column))
        .child(strip().w(px(width)).bg(fade(270.)))
        .child(strip().w(px(margin)).bg(edge))
}

/// Lend the `mui` controls the glass: a card as dense as the reading pane of
/// the frame being drawn, chrome and borders tinted, and the hairline.
pub fn lend(host: &mut gpui_mui::Host) {
    host.pane_opacity = |cx| {
        cx.try_global::<Levels>()
            .copied()
            .unwrap_or(Levels::OPAQUE)
            .pane
    };
    host.tinted = tinted;
    host.border = tinted_border;
    host.hairline = hairline;
}

/// The theme's border, pulled toward its primary color.
pub fn tinted_border(cx: &App) -> Hsla {
    let theme = cx.theme();
    theme.border.blend(theme.primary.opacity(BORDER_PULL))
}

/// A one-pixel strip across the top of a surface that starts in the primary
/// color and fades out to the right. One pixel of the screen at every zoom,
/// as a border is.
#[allow(clippy::disallowed_methods)]
pub fn hairline(cx: &App) -> Div {
    let primary = cx.theme().primary;
    div().h(px(1.)).w_full().flex_shrink_0().bg(linear_gradient(
        90.,
        linear_color_stop(primary.opacity(0.75), 0.),
        linear_color_stop(primary.opacity(0.), 1.),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contrast::parse_hex;

    fn hex(value: &str) -> Rgb {
        parse_hex(value).unwrap()
    }

    // The default themes, GitHub Dark Dimmed and GitHub Light: background,
    // foreground, muted foreground, link, primary.
    const DEFAULT_DARK: [&str; 5] = ["#22272E", "#CDD9E5", "#AFBCCB", "#CBADFC", "#539BF5"];
    const DEFAULT_LIGHT: [&str; 5] = ["#FFFFFF", "#1F2328", "#515962", "#6D37C5", "#0969DA"];

    fn levels(theme: [&str; 5], theme_dark: bool, system_dark: bool) -> Levels {
        let background = hex(theme[0]);
        let primary = hex(theme[4]);
        Levels::compute(
            contrast::over(primary, PANE_TINT, background),
            contrast::over(primary, CHROME_TINT, background),
            &[hex(theme[1]), hex(theme[2]), hex(theme[3])],
            theme_dark,
            system_dark,
        )
    }

    #[test]
    fn a_tinted_surface_moves_toward_the_primary_color_and_stays_opaque() {
        let surface = gpui_kit::hsla(0.0, 0.0, 0.06, 1.0);
        let primary = gpui_kit::hsla(0.72, 0.8, 0.6, 1.0);
        let share = CHROME_TINT;
        let tinted = tint(surface, primary, share);
        assert_eq!(tinted.a, 1.0);
        let (from, toward, got) = (rgb(surface), rgb(primary), rgb(tinted));
        for channel in 0..3 {
            let expected = contrast::over(toward, share, from)[channel];
            assert!((got[channel] - expected).abs() < 1e-3, "{got:?}");
        }
        assert!(tinted.s > surface.s);
    }

    #[test]
    fn a_default_theme_gets_the_clearest_glass_on_a_matching_system() {
        let dark = levels(DEFAULT_DARK, true, true);
        assert_eq!(dark.pane, PANE_FLOOR);
        assert_eq!(dark.chrome, CHROME_MATCHED_FLOOR);
        let light = levels(DEFAULT_LIGHT, false, false);
        assert_eq!(light.pane, PANE_FLOOR);
        assert_eq!(light.chrome, CHROME_MATCHED_FLOOR);
    }

    /// A bundled theme whose text were too weak would get denser glass than
    /// the others, and would look like another app.
    #[test]
    fn every_bundled_theme_gets_the_clearest_glass_on_a_matching_system() {
        for content in crate::bundled_themes::BUNDLED {
            let set: serde_json::Value = serde_json::from_str(content).unwrap();
            for theme in set["themes"].as_array().unwrap() {
                let color = |key: &str| hex(theme["colors"][key].as_str().unwrap());
                let dark = theme["mode"] == "dark";
                let (background, primary) = (color("background"), color("primary.background"));
                let levels = Levels::compute(
                    contrast::over(primary, PANE_TINT, background),
                    contrast::over(primary, CHROME_TINT, background),
                    &[
                        color("foreground"),
                        color("muted.foreground"),
                        color("link"),
                    ],
                    dark,
                    dark,
                );
                let expected = Levels {
                    pane: PANE_FLOOR,
                    chrome: CHROME_MATCHED_FLOOR,
                    margin: MARGIN_MATCHED,
                };
                assert_eq!(levels, expected, "{}", theme["name"]);
            }
        }
    }

    /// The opacity of the strongest part of the sky behind the chrome, as
    /// `backdrop` draws it.
    const SKY: f32 = 0.6;

    #[test]
    fn the_sky_behind_the_chrome_leaves_every_bundled_text_readable() {
        let mut drawn = 0;
        for content in crate::bundled_themes::BUNDLED {
            let set: serde_json::Value = serde_json::from_str(content).unwrap();
            for theme in set["themes"].as_array().unwrap() {
                let color = |key: &str| theme["colors"][key].as_str().map(hex);
                let dark = theme["mode"] == "dark";
                let primary = color("primary.background").unwrap();
                let surface = contrast::over(primary, CHROME_TINT, color("background").unwrap());
                let texts = [
                    color("foreground").unwrap(),
                    color("muted.foreground").unwrap(),
                    color("link").unwrap(),
                ];
                let behind = matched_backdrop(dark);
                // The brand colors, which are the sky's.
                let brand = ["primary.background", "link", "sidebar.primary.background"];
                for sky in brand.into_iter().filter_map(color) {
                    let share = sky_share(sky, SKY, surface, CHROME_MATCHED_FLOOR, &texts, behind);
                    assert!((0.0..=1.0).contains(&share), "{share}");
                    for under in behind {
                        let backdrop = contrast::over(sky, SKY * share, under);
                        for text in texts {
                            assert!(
                                contrast::readable(text, surface, CHROME_MATCHED_FLOOR, backdrop),
                                "{} at {share}",
                                theme["name"]
                            );
                        }
                    }
                    drawn += usize::from(share > 0.0);
                }
            }
        }
        assert!(drawn > 0, "no theme shows any of the sky behind its chrome");
    }

    #[test]
    fn a_sky_color_no_lighter_than_the_backdrop_is_drawn_in_full_on_a_dark_theme() {
        let surface = contrast::over(hex(DEFAULT_DARK[4]), CHROME_TINT, hex(DEFAULT_DARK[0]));
        let texts = [
            hex(DEFAULT_DARK[1]),
            hex(DEFAULT_DARK[2]),
            hex(DEFAULT_DARK[3]),
        ];
        let behind = matched_backdrop(true);
        let share = |sky: Rgb| sky_share(sky, SKY, surface, CHROME_MATCHED_FLOOR, &texts, behind);
        assert_eq!(share(BLACK), 1.0);
        assert_eq!(share(behind[1]), 1.0);
        // White is as light as a backdrop gets: it must give way.
        assert!(share(WHITE) < 1.0, "{}", share(WHITE));
    }

    #[test]
    fn the_tinted_page_is_still_glass_and_the_chrome_no_denser() {
        for (theme, dark) in [(DEFAULT_DARK, true), (DEFAULT_LIGHT, false)] {
            let background = hex(theme[0]);
            let primary = hex(theme[4]);
            let levels = Levels::compute(
                contrast::over(primary, PANE_TINT, background),
                contrast::over(primary, CHROME_TINT, background),
                &[hex(theme[1]), hex(theme[2]), hex(theme[3])],
                dark,
                dark,
            );
            assert!(levels.pane < 1.0, "{levels:?}");
            assert!(levels.chrome <= levels.pane, "{levels:?}");
        }
    }

    #[test]
    fn chrome_is_denser_when_the_system_mode_is_the_other_one() {
        let dark_on_light = levels(DEFAULT_DARK, true, false);
        assert!(dark_on_light.chrome >= CHROME_FLOOR, "{dark_on_light:?}");
        let light_on_dark = levels(DEFAULT_LIGHT, false, true);
        assert!(light_on_dark.chrome >= CHROME_FLOOR, "{light_on_dark:?}");
    }

    #[test]
    fn chrome_is_never_denser_than_the_pane() {
        for (theme, dark) in [(DEFAULT_DARK, true), (DEFAULT_LIGHT, false)] {
            for system_dark in [true, false] {
                let levels = levels(theme, dark, system_dark);
                assert!(levels.chrome <= levels.pane, "{levels:?}");
            }
        }
    }

    #[test]
    fn a_margin_is_the_clearest_glass_and_follows_the_chrome_on_the_other_side() {
        for (theme, dark) in [(DEFAULT_DARK, true), (DEFAULT_LIGHT, false)] {
            let matched = levels(theme, dark, dark);
            assert_eq!(matched.margin, MARGIN_MATCHED);
            assert!(matched.margin < matched.chrome, "{matched:?}");
            let other = levels(theme, dark, !dark);
            assert_eq!(other.margin, other.chrome, "{other:?}");
        }
    }

    #[test]
    fn a_wide_gutter_gets_the_full_fade_and_a_narrow_one_a_smaller_side() {
        // A wide window: the margin is what the fade and the inset leave.
        let wide = side(300.0).unwrap();
        assert_eq!(wide.fade, FADE);
        assert_eq!(wide.margin, 300.0 - COLUMN_INSET - FADE);
        // Both panes open in a window of 1462: the side fills the gutter up
        // to the inset, and more of it is clear margin than fade.
        let narrow = side(121.0).unwrap();
        assert!(narrow.fade < FADE, "{narrow:?}");
        assert!(narrow.margin > narrow.fade, "{narrow:?}");
        assert!((narrow.clear() + COLUMN_INSET - 121.0).abs() < 1e-3);
        // No jump where the fade starts to shrink.
        let full = COLUMN_INSET + FADE / FADE_SHARE;
        let above = side(full + 0.5).unwrap();
        let below = side(full - 0.5).unwrap();
        assert!((above.fade - below.fade).abs() < 1.0, "{above:?} {below:?}");
        assert!((above.margin - below.margin).abs() < 1.0);
    }

    #[test]
    fn a_gutter_too_narrow_for_a_side_gets_none() {
        assert!(side(COLUMN_INSET + MIN_SIDE).is_some());
        assert_eq!(side(COLUMN_INSET + MIN_SIDE - 1.0), None);
        // The least gutter a page keeps.
        assert_eq!(side(24.0), None);
    }

    #[test]
    fn a_low_contrast_theme_gets_denser_glass_than_a_strong_one() {
        // Muted text at about 3:1 on its own background, as several of the
        // older bundled themes have.
        let weak = Levels::compute(
            hex("#1a1b26"),
            hex("#1a1b26"),
            &[hex("#c0caf5"), hex("#565f89")],
            true,
            false,
        );
        let strong = levels(DEFAULT_DARK, true, false);
        assert!(weak.pane > strong.pane, "{weak:?} vs {strong:?}");
        assert!(weak.pane <= 1.0);
    }
}
