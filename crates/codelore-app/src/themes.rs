//! Bundled color themes and theme switching.
//!
//! Every bundled theme was written for CodeLore from a palette its author
//! publishes, with the bundled fonts and a tighter radius; every file carries
//! the palette author's name and URL. GitHub, Everforest, Solarized and Ayu
//! come dark and light, and are the reference families (`bundled_themes`).
//! Dracula, Nord, Gruvbox and Rosé Pine are dark only. Backgrounds, surfaces
//! and borders are the published values, or a mix of two of them where the
//! palette has no solid tone for the job. A color drawn as text or as an
//! icon, or as a fill that carries text, keeps its published hue and is as
//! much lighter (darker, in a light theme) as it takes to be read on the
//! app's glass.
//!
//! No two bundled themes of one mode share a main color: their hues stand at
//! least `MAIN_APART` apart, so that each theme has a look of its own.
//!
//! User themes dropped into `%APPDATA%\CodeLore\themes` are loaded as well,
//! and redrawn on the reference families' levels (`standard.rs`).

use std::rc::Rc;

use gpui_kit::component::{ActiveTheme as _, Theme, ThemeConfig, ThemeRegistry};
use gpui_kit::{App, Global, Hsla, Pixels, Rgba, SharedString};

use crate::bundled_themes::{BUNDLED, BUNDLED_NAMES};
use crate::contrast::{self, Rgb};
use crate::{prefs, standard};

/// Name of the setting that remembers the chosen theme.
const SETTING: &str = "theme";

/// Theme applied on first start.
const DEFAULT_THEME: &str = "GitHub Dark Dimmed";

/// Theme applied when the saved one is gone and its name says it was light.
const DEFAULT_LIGHT_THEME: &str = "GitHub Light";

/// The least the main colors of two bundled themes of one mode sit apart, in
/// degrees of hue. Ayu Mirage's orange and Gruvbox's yellow are the nearest
/// pair, 23 degrees apart.
#[cfg(test)]
const MAIN_APART: f64 = 20.0;

/// A theme the user can choose.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: SharedString,
    pub dark: bool,
    /// Samples of the theme as it is drawn: its page, then its primary,
    /// secondary and tertiary colors.
    pub swatches: [Hsla; 4],
}

/// The three colors a theme is known by. Each has its own work, so that a
/// theme shows more than one hue:
///
/// - `primary` fills what the user acts on and what is chosen: buttons, the
///   active tab, the selection, the focus ring.
/// - `secondary` is the color of links and of what is drawn as one: section
///   labels, a note's title, list markers.
/// - `tertiary` marks what stands apart from both: the bar of the selected
///   row, kind labels, quotes, table heads and second-level headings.
///
/// A theme file carries them in keys the kit already reads:
/// `primary.background`, `link` and `sidebar.primary.background`. The kit
/// draws nothing of its own in the third.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brand {
    pub primary: Hsla,
    pub secondary: Hsla,
    pub tertiary: Hsla,
}

impl Brand {
    pub fn of(theme: &Theme) -> Self {
        Self {
            primary: theme.primary,
            secondary: theme.link,
            tertiary: theme.sidebar_primary,
        }
    }
}

/// The brand colors of the active theme.
pub fn brand(cx: &App) -> Brand {
    Brand::of(cx.theme())
}

/// Lend the `mui` controls the brand: their secondary and tertiary accents
/// are the theme's.
pub fn lend(host: &mut gpui_mui::Host) {
    host.secondary = |theme| Brand::of(theme).secondary;
    host.tertiary = |theme| Brand::of(theme).tertiary;
}

/// An icon needs WCAG's 3:1 for graphics against what it is drawn on.
const ICON_CONTRAST: f32 = 3.0;

/// The themes on offer, built once at start.
struct Catalog(Vec<Entry>);

impl Global for Catalog {}

fn user_theme_dir() -> Option<std::path::PathBuf> {
    prefs::dir().map(|dir| dir.join("themes"))
}

/// Fonts, radius and shadow as they were before any theme was applied.
///
/// A theme file sets these only when it names them, and the values then stay
/// for every later theme. Without a reset, a theme that names none of them
/// would inherit the fonts and radius of whichever theme was active before.
///
/// Captured before `zoom` starts, so the sizes are those at 100%.
#[derive(Clone)]
struct Baseline {
    font_family: SharedString,
    font_size: Pixels,
    mono_font_family: SharedString,
    mono_font_size: Pixels,
    radius: Pixels,
    radius_lg: Pixels,
    shadow: bool,
}

impl Global for Baseline {}

impl Baseline {
    fn capture(theme: &Theme) -> Self {
        Self {
            font_family: theme.font_family.clone(),
            font_size: theme.font_size,
            mono_font_family: theme.mono_font_family.clone(),
            mono_font_size: theme.mono_font_size,
            radius: theme.radius,
            radius_lg: theme.radius_lg,
            shadow: theme.shadow,
        }
    }

    fn restore(self, theme: &mut Theme) {
        theme.font_family = self.font_family;
        theme.font_size = self.font_size;
        theme.mono_font_family = self.mono_font_family;
        theme.mono_font_size = self.mono_font_size;
        theme.radius = self.radius;
        theme.radius_lg = self.radius_lg;
        theme.shadow = self.shadow;
    }
}

fn apply(name: &str, cx: &mut App) -> bool {
    let Some(config) = ThemeRegistry::global(cx).themes().get(name).cloned() else {
        return false;
    };
    // A bundled theme is drawn as its file has it; one of the user's own, on
    // the reference families' levels in its own hues.
    let config = Rc::new(standard::standardize(&config));
    let baseline = cx.try_global::<Baseline>().cloned();
    Theme::update(cx, |theme| {
        if let Some(baseline) = baseline {
            baseline.restore(theme);
        }
        theme.apply_config(&config);
    });
    // Windows draws the tray icon's menu; it takes the theme's mode from here.
    crate::win32::prefer_menu_mode(cx.theme().is_dark());
    // The theme now holds its sizes at 100%; zoom scales them again.
    crate::zoom::rebase_theme(cx);
    cx.refresh_windows();
    true
}

/// Load bundled and user themes, then apply the saved or default theme.
pub fn init(cx: &mut App) {
    let baseline = Baseline::capture(cx.theme());
    cx.set_global(baseline);
    for content in BUNDLED {
        if let Err(error) = ThemeRegistry::global_mut(cx).load_themes_from_str(content) {
            eprintln!("codelore: skipping a bundled theme: {error}");
        }
    }
    if let Some(dir) = user_theme_dir()
        && let Ok(entries) = std::fs::read_dir(&dir)
    {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "json")
                && let Ok(content) = std::fs::read_to_string(&path)
                && let Err(error) = ThemeRegistry::global_mut(cx).load_themes_from_str(&content)
            {
                eprintln!("codelore: skipping theme {}: {error}", path.display());
            }
        }
    }
    // The kit's own two themes stay loaded but are not on offer.
    let entries = catalog(
        ThemeRegistry::global(cx)
            .sorted_themes()
            .iter()
            .filter(|theme| !theme.is_default)
            .map(|theme| Entry {
                name: theme.name.clone(),
                dark: theme.mode.is_dark(),
                swatches: swatches(&standard::standardize(theme)),
            }),
    );
    let (wanted, stale) = resolve(prefs::read(SETTING).as_deref(), &entries);
    cx.set_global(Catalog(entries));
    if !apply(&wanted, cx) {
        apply(DEFAULT_THEME, cx);
    }
    if stale {
        prefs::write(SETTING, &wanted);
    }
}

/// The themes on offer, in menu order: the dark ones, then the light ones.
/// In each mode the bundled themes come first, in `BUNDLED_NAMES` order,
/// then the user's own by name.
fn catalog(loaded: impl Iterator<Item = Entry>) -> Vec<Entry> {
    let position = |name: &str| BUNDLED_NAMES.iter().position(|bundled| *bundled == name);
    let mut entries: Vec<Entry> = loaded.collect();
    entries.sort_by(|a, b| {
        let (a_at, b_at) = (position(&a.name), position(&b.name));
        b.dark
            .cmp(&a.dark)
            .then(a_at.is_none().cmp(&b_at.is_none()))
            .then(a_at.cmp(&b_at))
            .then_with(|| a.name.cmp(&b.name))
    });
    entries
}

fn to_hsla(rgb: Rgb) -> Hsla {
    Rgba {
        r: rgb[0],
        g: rgb[1],
        b: rgb[2],
        a: 1.0,
    }
    .into()
}

fn to_rgb(color: Hsla) -> Rgb {
    let rgba = Rgba::from(color);
    [rgba.r, rgba.g, rgba.b]
}

/// The samples of a theme for the menu. A color the theme does not set is
/// drawn as the kit would draw it: a link or a sidebar accent falls back to
/// the primary color.
fn swatches(config: &ThemeConfig) -> [Hsla; 4] {
    let colors = &config.colors;
    let read = |value: &Option<SharedString>| value.as_deref().and_then(contrast::parse_hex);
    let gray = [0.5; 3];
    let primary = read(&colors.primary).unwrap_or(gray);
    [
        read(&colors.background).unwrap_or(gray),
        primary,
        read(&colors.link).unwrap_or(primary),
        read(&colors.sidebar_primary).unwrap_or(primary),
    ]
    .map(to_hsla)
}

/// `color` for an icon on the active theme's menu. The icon of a theme in
/// the menu is drawn in that theme's primary color, which was chosen for
/// its own surfaces, not for these; it is lightened or darkened here, in its
/// own hue, until it stands out.
pub fn glyph_tint(color: Hsla, cx: &App) -> Hsla {
    let theme = cx.theme();
    to_hsla(standard::readable_on(
        to_rgb(color),
        to_rgb(theme.popover),
        theme.is_dark(),
        ICON_CONTRAST,
    ))
}

/// The theme to start with, and whether the saved name must be replaced. A
/// saved theme that is no longer on offer gives way to the default of its
/// mode, as far as its name tells the mode.
fn resolve(saved: Option<&str>, entries: &[Entry]) -> (String, bool) {
    match saved {
        None => (DEFAULT_THEME.to_string(), false),
        Some(name) if entries.iter().any(|entry| entry.name.as_ref() == name) => {
            (name.to_string(), false)
        }
        Some(name) if name.ends_with(" Light") => (DEFAULT_LIGHT_THEME.to_string(), true),
        Some(_) => (DEFAULT_THEME.to_string(), true),
    }
}

/// The themes the user can choose, in menu order.
pub fn entries(cx: &App) -> &[Entry] {
    cx.try_global::<Catalog>()
        .map_or(&[], |catalog| catalog.0.as_slice())
}

/// Apply a theme by name and remember the choice. Returns false when no
/// theme has that name.
pub fn select(name: &str, cx: &mut App) -> bool {
    if !apply(name, cx) {
        return false;
    }
    prefs::write(SETTING, name);
    true
}

#[cfg(test)]
mod tests {
    use super::{
        BUNDLED, BUNDLED_NAMES, DEFAULT_LIGHT_THEME, DEFAULT_THEME, Entry, MAIN_APART, catalog,
        resolve, swatches, to_hsla,
    };
    use crate::bundled_themes::REFERENCE;
    use crate::contrast::{AA, BLACK, WHITE, over, parse_hex, ratio, worst_ratio};
    use crate::fonts;
    use crate::glass::{PANE_FLOOR, PANE_TINT};
    use gpui_kit::component::ThemeConfigColors;
    use std::collections::BTreeSet;

    fn bundled_themes() -> Vec<serde_json::Value> {
        BUNDLED
            .into_iter()
            .flat_map(|content| {
                let set: serde_json::Value = serde_json::from_str(content).unwrap();
                set["themes"].as_array().unwrap().clone()
            })
            .collect()
    }

    /// `resolve` tells the mode of a theme that is gone by its name, and the
    /// two defaults are one family.
    #[test]
    fn each_reference_family_is_a_dark_theme_and_a_light_one() {
        let mut defaults = 0;
        for content in REFERENCE {
            let set: serde_json::Value = serde_json::from_str(content).unwrap();
            let themes = set["themes"].as_array().unwrap();
            let family = set["name"].as_str().unwrap();
            let named = |mode: &str| -> Vec<&str> {
                themes
                    .iter()
                    .filter(|theme| theme["mode"] == mode)
                    .map(|theme| theme["name"].as_str().unwrap())
                    .collect()
            };
            let (dark, light) = (named("dark"), named("light"));
            assert_eq!((dark.len(), light.len()), (1, 1), "{family}");
            assert!(!dark[0].ends_with(" Light"), "{}", dark[0]);
            assert_eq!(light[0], format!("{family} Light"));
            if dark[0] == DEFAULT_THEME {
                assert_eq!(light[0], DEFAULT_LIGHT_THEME);
                defaults += 1;
            }
        }
        assert_eq!(defaults, 1, "the default theme is not a reference theme");
    }

    /// Every theme has a look of its own: no two of one mode are known by
    /// the same main color.
    #[test]
    fn no_two_bundled_themes_of_one_mode_share_a_main_color() {
        use crate::standard::{hue_apart, to_oklch};
        let themes = bundled_themes();
        let main = |theme: &serde_json::Value| {
            to_oklch(parse_hex(theme["colors"]["primary.background"].as_str().unwrap()).unwrap())[2]
        };
        let mut failures = Vec::new();
        for (index, first) in themes.iter().enumerate() {
            for second in &themes[index + 1..] {
                if first["mode"] != second["mode"] {
                    continue;
                }
                let apart = hue_apart(main(first), main(second));
                if apart < MAIN_APART {
                    failures.push(format!(
                        "{} and {} are {apart:.0} degrees apart",
                        first["name"], second["name"]
                    ));
                }
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
    }

    fn entry(name: &str, dark: bool) -> Entry {
        Entry {
            name: name.to_string().into(),
            dark,
            swatches: [gpui_kit::black(); 4],
        }
    }

    fn offered() -> Vec<Entry> {
        BUNDLED_NAMES
            .iter()
            .enumerate()
            .map(|(index, name)| entry(name, index < 8))
            .collect()
    }

    #[test]
    fn the_bundled_themes_are_the_twelve_on_the_menu() {
        let mut found = Vec::new();
        for content in BUNDLED {
            let set: serde_json::Value = serde_json::from_str(content).unwrap();
            for theme in set["themes"].as_array().unwrap() {
                let name = theme["name"].as_str().unwrap().to_string();
                found.push((name, theme["mode"] == "dark"));
            }
        }
        found.sort();
        // Eight dark themes, then the four light ones.
        let mut expected: Vec<(String, bool)> = offered()
            .into_iter()
            .map(|entry| (entry.name.to_string(), entry.dark))
            .collect();
        expected.sort();
        assert_eq!(found, expected);
        assert!(BUNDLED_NAMES.contains(&DEFAULT_THEME));
        assert!(BUNDLED_NAMES.contains(&DEFAULT_LIGHT_THEME));
    }

    #[test]
    fn the_catalog_lists_each_mode_with_bundled_themes_before_the_users() {
        let loaded = [
            ("Zebra", true),
            ("Nord", true),
            ("Solarized Light", false),
            ("Apricot", false),
            ("GitHub Dark Dimmed", true),
        ];
        let entries = catalog(loaded.into_iter().map(|(name, dark)| entry(name, dark)));
        let listed: Vec<(&str, bool)> = entries
            .iter()
            .map(|entry| (entry.name.as_ref(), entry.dark))
            .collect();
        assert_eq!(
            listed,
            [
                ("GitHub Dark Dimmed", true),
                ("Nord", true),
                ("Zebra", true),
                ("Solarized Light", false),
                ("Apricot", false),
            ]
        );
    }

    #[test]
    fn a_theme_is_sampled_by_its_page_and_its_three_hues() {
        let theme = |colors: serde_json::Value| -> gpui_kit::component::ThemeConfig {
            serde_json::from_value(serde_json::json!({
                "name": "Sample",
                "mode": "dark",
                "colors": colors,
            }))
            .unwrap()
        };
        let hex = |value: &str| to_hsla(crate::contrast::parse_hex(value).unwrap());
        let full = swatches(&theme(serde_json::json!({
            "background": "#101010",
            "primary.background": "#7C4DEE",
            "link": "#F59F2E",
            "sidebar.primary.background": "#2DD4A7",
        })));
        assert_eq!(
            full,
            [
                hex("#101010"),
                hex("#7C4DEE"),
                hex("#F59F2E"),
                hex("#2DD4A7")
            ]
        );
        // The kit draws a missing link or sidebar accent in the primary color.
        let bare = swatches(&theme(serde_json::json!({
            "background": "#101010",
            "primary.background": "#7C4DEE",
        })));
        assert_eq!(bare[2], hex("#7C4DEE"));
        assert_eq!(bare[3], hex("#7C4DEE"));
    }

    #[test]
    fn a_saved_theme_that_is_gone_gives_way_to_the_default_of_its_mode() {
        let entries = offered();
        assert_eq!(resolve(None, &entries), (DEFAULT_THEME.to_string(), false));
        assert_eq!(resolve(Some("Nord"), &entries), ("Nord".to_string(), false));
        assert_eq!(
            resolve(Some("One Dark"), &entries),
            (DEFAULT_THEME.to_string(), true)
        );
        assert_eq!(
            resolve(Some("One Light"), &entries),
            (DEFAULT_LIGHT_THEME.to_string(), true)
        );
        // The kit's own themes are loaded but not on offer.
        assert_eq!(
            resolve(Some("Default Dark"), &entries),
            (DEFAULT_THEME.to_string(), true)
        );
    }

    #[test]
    fn every_bundled_theme_names_the_bundled_fonts() {
        for theme in bundled_themes() {
            assert_eq!(theme["font.family"], fonts::UI_FAMILY);
            assert_eq!(theme["mono_font.family"], fonts::MONO_FAMILY);
        }
    }

    /// Every color that carries text in the reading pane must pass WCAG AA
    /// there, whatever is behind the window.
    #[test]
    fn every_bundled_theme_passes_aa_on_the_reading_pane() {
        const TEXT_KEYS: [&str; 10] = [
            "foreground",
            "muted.foreground",
            "link",
            "sidebar.primary.background",
            "success.background",
            "warning.background",
            "danger.background",
            "info.background",
            "base.magenta",
            "base.cyan",
        ];
        let mut failures = Vec::new();
        for theme in bundled_themes() {
            let name = theme["name"].as_str().unwrap();
            let color = |key: &str| {
                let hex = theme["colors"][key]
                    .as_str()
                    .unwrap_or_else(|| panic!("{name} has no {key}"));
                parse_hex(hex).unwrap_or_else(|| panic!("{name}: {key} is not a hex color"))
            };
            // The page, a card on it (drawn in the secondary color, as dense
            // as the page), and the page with its primary tint.
            let tinted_page = over(color("primary.background"), PANE_TINT, color("background"));
            let surfaces = [
                ("background", color("background")),
                ("secondary.background", color("secondary.background")),
                ("the tinted page", tinted_page),
            ];
            for (surface, fill) in surfaces {
                for key in TEXT_KEYS {
                    let worst = worst_ratio(color(key), fill, PANE_FLOOR, [BLACK, WHITE]);
                    if worst < AA {
                        failures.push(format!("{name}: {key} on {surface} is {worst:.2}:1"));
                    }
                }
            }
            for fill in ["primary.background", "sidebar.primary.background"] {
                let text = fill.replace("background", "foreground");
                let on_fill = ratio(color(&text), color(fill));
                if on_fill < AA {
                    failures.push(format!("{name}: text on {fill} is {on_fill:.2}:1"));
                }
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
    }

    /// Icons in the sidebar and the toolbar are drawn in these colors
    /// (`icons::Hue`). An icon is not text, so it needs WCAG's 3:1 for
    /// graphics (1.4.11), on the page and in the sidebar.
    #[test]
    fn every_bundled_theme_has_icon_hues_that_stand_out() {
        const NON_TEXT: f32 = 3.0;
        const ICON_KEYS: [&str; 9] = [
            "link",
            "sidebar.primary.background",
            "base.red",
            "base.green",
            "base.yellow",
            "base.blue",
            "base.magenta",
            "base.cyan",
            "warning.background",
        ];
        let mut failures = Vec::new();
        for theme in bundled_themes() {
            let name = theme["name"].as_str().unwrap();
            let color = |key: &str| parse_hex(theme["colors"][key].as_str().unwrap()).unwrap();
            for surface in ["background", "sidebar.background"] {
                for key in ICON_KEYS {
                    let worst = worst_ratio(color(key), color(surface), PANE_FLOOR, [BLACK, WHITE]);
                    if worst < NON_TEXT {
                        failures.push(format!("{name}: {key} on {surface} is {worst:.2}:1"));
                    }
                }
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
    }

    /// The looks of `mui::interaction` read on every bundled theme: the
    /// selected row's label on its fill, a hovered link on the page (AA for
    /// both), and a switched-on icon button's icon on its fill (3:1, an
    /// icon being a graphic).
    #[test]
    fn every_bundled_theme_reads_in_its_selected_and_hovered_states() {
        use crate::glass::CHROME_TINT;
        use crate::mui::interaction::{Accent, DARK, lift};
        const NON_TEXT: f32 = 3.0;
        let key = |accent: Accent| match accent {
            Accent::Primary => "primary.background",
            Accent::Secondary => "link",
        };
        let rgb = |color: gpui_kit::Hsla| {
            let color = color.to_rgb();
            [color.r, color.g, color.b]
        };
        let mut failures = Vec::new();
        for theme in bundled_themes() {
            let name = theme["name"].as_str().unwrap();
            let look = DARK.for_mode(theme["mode"] == "dark");
            let color = |key: &str| parse_hex(theme["colors"][key].as_str().unwrap()).unwrap();
            let primary = color("primary.background");
            let chrome = over(primary, CHROME_TINT, color("sidebar.background"));
            let pane = over(primary, PANE_TINT, color("background"));

            let row = over(primary, look.row_selected_hover, chrome);
            let label = rgb(lift(
                to_hsla(color(key(look.selected_label))),
                look.label_lift,
            ));
            let worst = worst_ratio(label, row, PANE_FLOOR, [BLACK, WHITE]);
            if worst < AA {
                failures.push(format!("{name}: selected label is {worst:.2}:1"));
            }

            let link = rgb(lift(to_hsla(color("link")), look.link_lift));
            let worst = worst_ratio(link, pane, PANE_FLOOR, [BLACK, WHITE]);
            if worst < AA {
                failures.push(format!("{name}: hovered link is {worst:.2}:1"));
            }

            let on = over(primary, look.toggled + look.hover, chrome);
            let icon = rgb(lift(
                to_hsla(color(key(look.toggled_icon))),
                look.toggled_icon_lift,
            ));
            let worst = worst_ratio(icon, on, PANE_FLOOR, [BLACK, WHITE]);
            if worst < NON_TEXT {
                failures.push(format!("{name}: switched-on icon is {worst:.2}:1"));
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
    }

    /// Text found by a search keeps its own color over the theme's yellow
    /// wash (`interaction::found`), and must still read, AA on every bundled
    /// theme: a sidebar row's label, plain and selected, under the filter's
    /// wash, and a note's body text and its links and headings (the link
    /// color) under find in note's wash and under the stronger one of the
    /// match it is at.
    #[test]
    fn every_bundled_theme_reads_on_the_wash_of_found_text() {
        /// The least distance in sRGB that tells a wash from what is under it.
        const FOUND_APART: f32 = 0.05;
        /// The least distance that tells the current match from the others
        /// at a glance, on a light and on a dark theme. At 0.07 to 0.13 on
        /// the dark themes, the amber of the current match was taken for one
        /// of the others, and at 0.16 a half-red orange still was. On a
        /// light theme the stronger yellow reads apart from 0.17.
        const CURRENT_APART: [f32; 2] = [0.15, 0.20];
        use crate::glass::CHROME_TINT;
        use crate::mui::interaction::{Accent, DARK, found_wash, lift};
        let rgb = |color: gpui_kit::Hsla| {
            let color = color.to_rgb();
            [color.r, color.g, color.b]
        };
        let mut failures = Vec::new();
        for theme in bundled_themes() {
            let name = theme["name"].as_str().unwrap();
            let look = DARK.for_mode(theme["mode"] == "dark");
            let color = |key: &str| parse_hex(theme["colors"][key].as_str().unwrap()).unwrap();
            let primary = color("primary.background");
            let yellow = to_hsla(color("base.yellow"));
            let red = to_hsla(color("base.red"));
            let dark = theme["mode"] == "dark";
            let chrome = to_hsla(over(primary, CHROME_TINT, color("sidebar.background")));
            let pane = to_hsla(over(primary, PANE_TINT, color("background")));
            // A quote's fill: the tertiary color laid over the pane.
            let quote = to_hsla(over(
                color("sidebar.primary.background"),
                crate::reading::QUOTE_FILL,
                over(primary, PANE_TINT, color("background")),
            ));
            // Matches are washed as the app washes them; the other matches'
            // wash is translucent and is seen laid over what is under it.
            let wash = |under: gpui_kit::Hsla, at| {
                rgb(if at {
                    crate::app::current_find_wash(yellow, red, under, &look, dark)
                } else {
                    gpui_kit::Hsla { a: 1.0, ..under }
                        .blend(crate::app::other_find_wash(yellow, &look))
                })
            };
            // A row's wash in the sidebar is gpui-mui's, opaque.
            let row_wash = |under| rgb(found_wash(yellow, under, &look, false));
            let accent = match look.selected_label {
                Accent::Primary => "primary.background",
                Accent::Secondary => "link",
            };
            let selected_label = rgb(lift(to_hsla(color(accent)), look.label_lift));
            let cases = [
                ("a row", color("foreground"), row_wash(chrome)),
                ("a selected row", selected_label, row_wash(chrome)),
                ("a match", color("foreground"), wash(pane, false)),
                (
                    "a match in a quote",
                    color("foreground"),
                    wash(quote, false),
                ),
                ("a link match", color("link"), wash(pane, false)),
                ("the current match", color("foreground"), wash(pane, true)),
                ("the current link match", color("link"), wash(pane, true)),
            ];
            // Each fill as it is seen on the opaque pane; the glass behind
            // the pane is left out.
            for (what, text, fill) in cases {
                let contrast = ratio(text, fill);
                if contrast < AA {
                    failures.push(format!("{name}: text on {what} is {contrast:.2}:1"));
                }
            }
            // The match find in note is at stands out from the others, and
            // every match from the page; by hue as much as by lightness, so
            // by their distance in sRGB.
            let apart = |a: [f32; 3], b: [f32; 3]| {
                a.iter()
                    .zip(b)
                    .map(|(a, b)| (a - b).powi(2))
                    .sum::<f32>()
                    .sqrt()
            };
            let (page, any, at) = (rgb(pane), wash(pane, false), wash(pane, true));
            for (what, distance, least) in [
                ("a match", apart(page, any), FOUND_APART),
                (
                    "a match in a quote",
                    apart(rgb(quote), wash(quote, false)),
                    FOUND_APART,
                ),
                (
                    "the current match",
                    apart(any, at),
                    CURRENT_APART[usize::from(dark)],
                ),
            ] {
                if distance < least {
                    failures.push(format!(
                        "{name}: {what} is {distance:.3} from what is under it"
                    ));
                }
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
    }

    /// A theme is told by three hues, not one: the secondary color is a
    /// neighbour of the primary one, the tertiary color sits far from both,
    /// and neither can be taken for a status color.
    #[test]
    fn every_bundled_theme_has_three_brand_hues_that_stand_apart() {
        use crate::standard::{
            BRAND_APART, MIN_CHROMA, SECONDARY_APART, TERTIARY_APART, hue_apart, to_oklch,
        };
        /// The least a brand hue sits from a status hue of the same theme.
        const STATUS_APART: f64 = 30.0;
        /// Rosé Pine publishes six hues, and a theme has seven jobs for
        /// them: three brand colors and four status colors. Its foam serves
        /// as both tertiary and info.
        const TOO_FEW_HUES: [&str; 1] = ["Rosé Pine"];
        let mut failures = Vec::new();
        for theme in bundled_themes() {
            let name = theme["name"].as_str().unwrap();
            let hue = |key: &str| {
                let [_, chroma, hue] =
                    to_oklch(parse_hex(theme["colors"][key].as_str().unwrap()).unwrap());
                assert!(chroma >= MIN_CHROMA, "{name}: {key} is gray");
                hue
            };
            let primary = hue("primary.background");
            let secondary = hue("link");
            let tertiary = hue("sidebar.primary.background");
            let near = hue_apart(primary, secondary);
            if !(SECONDARY_APART.0..=SECONDARY_APART.1).contains(&near) {
                failures.push(format!("{name}: secondary is {near:.0} from primary"));
            }
            let far = hue_apart(primary, tertiary);
            if far < TERTIARY_APART {
                failures.push(format!("{name}: tertiary is {far:.0} from primary"));
            }
            let between = hue_apart(secondary, tertiary);
            if between < BRAND_APART {
                failures.push(format!("{name}: tertiary is {between:.0} from secondary"));
            }
            let statuses: &[&str] = if TOO_FEW_HUES.contains(&name) {
                &[]
            } else {
                &["success", "warning", "danger", "info"]
            };
            for status in statuses {
                let status_hue = hue(&format!("{status}.background"));
                for (brand, brand_hue) in [("secondary", secondary), ("tertiary", tertiary)] {
                    let apart = hue_apart(brand_hue, status_hue);
                    if apart < STATUS_APART {
                        failures.push(format!("{name}: {brand} is {apart:.0} from {status}"));
                    }
                }
            }
            // The link and its two states are one color.
            for state in ["link.hover", "link.active"] {
                assert_eq!(theme["colors"][state], theme["colors"]["link"], "{name}");
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
    }

    /// In the theme menu, the icon of each theme is drawn on the menu of
    /// whichever theme is in use.
    #[test]
    fn a_theme_icon_stands_out_on_the_menu_of_every_other_theme() {
        use crate::standard::readable_on;
        let themes = bundled_themes();
        let color = |theme: &serde_json::Value, key: &str| {
            parse_hex(theme["colors"][key].as_str().unwrap()).unwrap()
        };
        for active in &themes {
            let menu = color(active, "popover.background");
            let dark = active["mode"] == "dark";
            for listed in &themes {
                let icon = readable_on(
                    color(listed, "primary.background"),
                    menu,
                    dark,
                    super::ICON_CONTRAST,
                );
                assert!(
                    ratio(icon, menu) >= super::ICON_CONTRAST,
                    "{} on the menu of {}",
                    listed["name"],
                    active["name"]
                );
            }
        }
    }

    /// The theme loader ignores color keys it does not know, so a misspelt key
    /// is a color that silently never applies.
    #[test]
    fn bundled_themes_use_only_schema_color_keys() {
        let schema = serde_json::to_value(ThemeConfigColors::default()).unwrap();
        let known: BTreeSet<&str> = schema
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert!(known.contains("link.hover"), "schema keys were not read");

        let mut unknown = BTreeSet::new();
        for content in BUNDLED {
            let set: serde_json::Value = serde_json::from_str(content).unwrap();
            for theme in set["themes"].as_array().unwrap() {
                let name = theme["name"].as_str().unwrap();
                for key in theme["colors"].as_object().unwrap().keys() {
                    if !known.contains(key.as_str()) {
                        unknown.insert(format!("{name}: {key}"));
                    }
                }
            }
        }
        assert!(unknown.is_empty(), "unknown color keys: {unknown:#?}");
    }
}
