//! What the app calls the parts of a wiki. The vault's folders and the words
//! of its maps are those of whoever builds a wiki (`01-Core`, `Patterns`);
//! on screen they are plain words, the same ones in the sidebar, the tabs,
//! the palette, the search and the notes. The files keep theirs: links from
//! outside, Obsidian and the coding agents go by them.

use crate::WIKI_MAP;

/// A zone's folder, the name its maps give it, and the name on screen.
const ZONES: [(&str, &str, &str); 5] = [
    ("00-Architecture", "Architecture", "How It Fits Together"),
    ("01-Core", "Core", "Code"),
    ("03-Integrations", "Integrations", "Libraries"),
    ("04-Patterns", "Patterns", "How To Add One More"),
    ("05-Operations", "Operations", "Build And Release"),
];

/// The headings of the wiki map over each zone, and the headings on screen.
const MAP_HEADINGS: [(&str, &str); 7] = [
    (
        "## 🧭 Start here — Architecture flows",
        "## 🧭 Start here — How It Fits Together",
    ),
    ("## 📦 Core", "## 📦 Code"),
    ("## 🦀 Core", "## 🦀 Code"),
    ("## 🔌 External Integrations", "## 🔌 Libraries"),
    ("## 🧩 Patterns", "## 🧩 How To Add One More"),
    ("## 🛠️ Operations", "## 🛠️ Build And Release"),
    ("## ✨ What it does", "## ✨ What It Does"),
];

/// How the title of a folder's overview ends in the file. On screen it is the
/// name alone, as in the sidebar.
const OVERVIEW_TITLE: &str = " — Map of Content";

/// The list of code that is no part of the product.
pub const BACKSTAGE: &str = "Behind The Scenes";

/// What the zone in the folder `zone` is called. A zone of the owner's has
/// the name its folder gives it: `06-Runbooks` is Runbooks.
pub fn zone_label(zone: &str) -> String {
    if let Some((_, _, label)) = ZONES.iter().find(|(folder, _, _)| *folder == zone) {
        return label.to_string();
    }
    match zone.split_once('-') {
        Some((number, rest)) if number.len() == 2 && number.chars().all(|c| c.is_ascii_digit()) => {
            rest.to_string()
        }
        _ => zone.to_string(),
    }
}

/// What the overview of the folder `folder` is called where the folder is
/// not shown around it.
pub fn overview_label(folder: &str) -> String {
    format!("{} overview", zone_label(folder))
}

/// What the note at the vault path `path`, with or without `.md`, is called
/// where nothing around it says which folder it is in: a tab, the palette, a
/// search hit.
pub fn note_name(path: &str) -> String {
    let path = path.trim_end_matches(".md");
    match path.rsplit_once('/') {
        None if path == WIKI_MAP => "Wiki map".to_string(),
        Some((folder, "_index")) => overview_label(folder.rsplit('/').next().unwrap_or(folder)),
        Some((_, name)) => name.to_string(),
        None => path.to_string(),
    }
}

/// What a link to `target` that a note shows as `alias` is shown as: a link
/// of CodeLore's to a zone's overview (`[[01-Core/_index|Core]]`, `All
/// patterns`) has the name the app gives it. Any other alias stays.
pub fn link_alias<'a>(target: &str, alias: &'a str) -> std::borrow::Cow<'a, str> {
    let zone = target
        .strip_suffix("/_index")
        .and_then(|folder| ZONES.iter().find(|(zone, _, _)| *zone == folder));
    match zone {
        Some((_, name, label)) if alias == *name => (*label).into(),
        Some((folder, _, _)) if alias.starts_with("All ") => overview_label(folder).into(),
        _ => alias.into(),
    }
}

/// The heading `line` of a map CodeLore writes, in the app's words; `None`
/// for a line that holds none of the vault's.
pub fn map_heading(line: &str) -> Option<String> {
    if let Some((_, shown)) = MAP_HEADINGS.iter().find(|(heading, _)| *heading == line) {
        return Some(shown.to_string());
    }
    // `# Core / agent — Map of Content`
    let path = line.strip_prefix("# ")?.strip_suffix(OVERVIEW_TITLE)?;
    let (zone, inner) = path
        .split_once(" / ")
        .map_or((path, None), |(zone, inner)| (zone, Some(inner)));
    let label = ZONES
        .iter()
        .find(|(_, name, _)| *name == zone)
        .map_or(zone, |(_, _, label)| label);
    Some(match inner {
        Some(inner) => format!("# {label} / {inner}"),
        None => format!("# {label}"),
    })
}

/// What the sidebar calls the note at `path`, whose label is `label`: the
/// file of a note about a feature is called `Git (feature).md`, so that no
/// link to a note about the code leads to it, and stands under the heading
/// that says so.
pub fn feature_label<'a>(path: &str, label: &'a str) -> &'a str {
    match label.strip_suffix(" (feature)") {
        Some(name) if path.starts_with("Features/") => name,
        _ => label,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zone_has_a_plain_name_and_the_owners_keeps_its_own() {
        assert_eq!(zone_label("00-Architecture"), "How It Fits Together");
        assert_eq!(zone_label("01-Core"), "Code");
        assert_eq!(zone_label("06-Runbooks"), "Runbooks");
        assert_eq!(zone_label("Notes"), "Notes");
        assert_eq!(zone_label("agent"), "agent");
        // The notes about the features themselves.
        assert_eq!(zone_label("Features"), "Features");
    }

    #[test]
    fn a_note_has_one_name_wherever_it_stands_alone() {
        assert_eq!(note_name("_HOME.md"), "Wiki map");
        assert_eq!(note_name("01-Core/_index.md"), "Code overview");
        assert_eq!(note_name("01-Core/agent/tools/_index.md"), "tools overview");
        assert_eq!(note_name("01-Core/agent/Thread.md"), "Thread");
        assert_eq!(note_name("Loose.md"), "Loose");
    }

    #[test]
    fn a_link_to_a_zone_says_what_the_sidebar_says() {
        assert_eq!(link_alias("01-Core/_index", "Core"), "Code");
        assert_eq!(
            link_alias("04-Patterns/_index", "All patterns"),
            "How To Add One More overview"
        );
        // What its owner wrote, and a link to another note.
        assert_eq!(link_alias("01-Core/_index", "the code"), "the code");
        assert_eq!(link_alias("01-Core/agent/_index", "agent/"), "agent/");
        assert_eq!(link_alias("Core", "Core"), "Core");
    }

    #[test]
    fn the_maps_have_the_same_headings() {
        assert_eq!(
            map_heading("# Core — Map of Content").as_deref(),
            Some("# Code")
        );
        assert_eq!(
            map_heading("# Core / agent / tools — Map of Content").as_deref(),
            Some("# Code / agent / tools")
        );
        assert_eq!(
            map_heading("## 🛠️ Operations").as_deref(),
            Some("## 🛠️ Build And Release")
        );
        assert_eq!(
            map_heading("## ✨ What it does").as_deref(),
            Some("## ✨ What It Does")
        );
        // A folder of the owner's has its own name.
        assert_eq!(
            map_heading("# Runbooks — Map of Content").as_deref(),
            Some("# Runbooks")
        );
        for other in ["# Core", "## Core", "Core"] {
            assert_eq!(map_heading(other), None, "{other}");
        }
    }

    #[test]
    fn a_note_about_a_feature_is_called_as_the_feature_is() {
        let label = |path| feature_label(path, "Git (feature)");
        assert_eq!(label("Features/Git (feature).md"), "Git");
        assert_eq!(label("01-Core/a/Git (feature).md"), "Git (feature)");
        assert_eq!(feature_label("Features/Plans.md", "Plans"), "Plans");
    }
}
