//! What a program offers the person in front of it, as its code names it:
//! menu entries, commands and routes. They are hints for the agent that
//! writes the list of features, and no feature by themselves.
//!
//! The files are read as text, in any language, and only what stands in a
//! string right after a call that is known is taken. A name that is missed is
//! a hint less, never a wrong list.

use std::collections::BTreeMap;
use std::path::Path;

use cl_vault::VaultMeta;
use serde::{Deserialize, Serialize};

use crate::backstage::{Backstage, is_backstage_path};

/// Names given of one package at most.
const SHOWN: usize = 12;
/// A file longer than this is data, not a menu.
const MAX_BYTES: u64 = 1_000_000;

/// What one package offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    /// Folder of the package's notes in the vault, or the folder of the code
    /// when it has none.
    pub folder: String,
    /// Menu entries, commands and routes, as a reader of the screen or a
    /// caller sees them.
    pub names: Vec<String>,
    /// How many more there are.
    #[serde(default)]
    pub more: usize,
}

/// Calls whose first string is the name of something on the screen.
const NAMED: [&str; 11] = [
    // GPUI
    "MenuItem::action(",
    "MenuItem::os_action(",
    "MenuItem::submenu(",
    // Electron, VS Code and web menus
    "registerCommand(",
    // Qt
    "QAction(",
    ".addAction(",
    ".addMenu(",
    // Swing
    "new JMenuItem(",
    "new JMenu(",
    // Tkinter
    "add_command(label=",
    // argparse
    "add_parser(",
];

/// Calls whose first string is a path that a caller asks for.
const ROUTED: [&str; 40] = [
    ".route(",
    "@app.route(",
    "app.get(",
    "app.post(",
    "app.put(",
    "app.patch(",
    "app.delete(",
    "router.get(",
    "router.post(",
    "router.put(",
    "router.patch(",
    "router.delete(",
    "Route::get(",
    "Route::post(",
    "Route::put(",
    "Route::patch(",
    "Route::delete(",
    "Route::any(",
    "Route::view(",
    "@GetMapping(",
    "@PostMapping(",
    "@PutMapping(",
    "@PatchMapping(",
    "@DeleteMapping(",
    "@RequestMapping(",
    "[HttpGet(",
    "[HttpPost(",
    "[HttpPut(",
    "[HttpPatch(",
    "[HttpDelete(",
    ".MapGet(",
    ".MapPost(",
    ".MapPut(",
    ".MapDelete(",
    "HandleFunc(",
    ".GET(",
    ".POST(",
    ".PUT(",
    ".PATCH(",
    ".DELETE(",
];

/// The string literal `text` starts with, after blanks, in any quotes.
fn literal(text: &str) -> Option<&str> {
    let text = text.trim_start();
    let quote = text.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let rest = &text[1..];
    let end = rest.find(quote)?;
    let found = &rest[..end];
    (!found.contains('\n')).then_some(found)
}

/// `ToggleLeftDock` as `Toggle Left Dock`.
fn spaced(name: &str) -> String {
    let mut out = String::new();
    let mut before = ' ';
    for c in name.chars() {
        if c.is_uppercase() && before.is_lowercase() {
            out.push(' ');
        }
        out.push(c);
        before = c;
    }
    out
}

/// The commands that GPUI's `actions!(area, [One, Two])` declares in `text`.
fn actions(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for after in text.split("actions!(").skip(1) {
        let Some(list) = after
            .split_once('[')
            .and_then(|(_, rest)| rest.split_once(']'))
            .map(|(list, _)| list)
        else {
            continue;
        };
        for line in list.lines() {
            let line = line.trim();
            if line.starts_with("//") || line.starts_with('#') {
                continue;
            }
            found.extend(
                line.split(',')
                    .map(str::trim)
                    .filter(|name| {
                        name.starts_with(char::is_uppercase)
                            && name.chars().all(char::is_alphanumeric)
                    })
                    .map(spaced),
            );
        }
    }
    found
}

/// `text` up to the tests a Rust file ends with, whose routes and menus are
/// made up.
fn without_tests(text: &str) -> &str {
    let at = text.match_indices("#[cfg(test)]").find(|(at, mark)| {
        let next = text[at + mark.len()..].trim_start().lines().next();
        next.is_some_and(|line| line.starts_with("mod ") && line.trim_end().ends_with('{'))
    });
    at.map_or(text, |(at, _)| &text[..at])
}

/// What the text of one file offers, in its order.
fn offered(text: &str) -> Vec<String> {
    let text = without_tests(text);
    let mut found: Vec<(usize, String)> = Vec::new();
    for call in NAMED {
        for (at, _) in text.match_indices(call) {
            if let Some(name) = literal(&text[at + call.len()..])
                && !name.trim().is_empty()
                && name.chars().count() <= 60
            {
                found.push((at, name.trim().to_string()));
            }
        }
    }
    for call in ROUTED {
        for (at, _) in text.match_indices(call) {
            // Laravel writes a path without the first slash.
            let php = call.starts_with("Route::");
            if let Some(path) = literal(&text[at + call.len()..])
                && (path.starts_with('/') || php && !path.is_empty())
                && path.len() <= 120
                && !path.contains(' ')
            {
                found.push((at, format!("/{}", path.trim_start_matches('/'))));
            }
        }
    }
    found.sort();
    let mut names: Vec<String> = found.into_iter().map(|(_, name)| name).collect();
    names.extend(actions(text));
    names
}

/// What the `files` of the repository at `root` offer, by package, the one
/// that offers the most first.
pub(super) fn offers<'a>(
    root: &Path,
    files: impl Iterator<Item = &'a str>,
    meta: &VaultMeta,
    vault: &Path,
) -> Vec<Offer> {
    let backstage = Backstage::of(meta, vault);
    let mut by_folder: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for path in files.filter(|path| !is_backstage_path(path)) {
        let full = root.join(path);
        if std::fs::metadata(&full).map_or(true, |m| m.len() > MAX_BYTES) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&full) else {
            continue;
        };
        let names = offered(&text);
        if names.is_empty() {
            continue;
        }
        let folder = backstage
            .unit_folder(path)
            .unwrap_or_else(|| super::folder(path))
            .to_string();
        let all = by_folder.entry(folder).or_default();
        for name in names {
            if !all.contains(&name) {
                all.push(name);
            }
        }
    }
    let mut offers: Vec<Offer> = by_folder
        .into_iter()
        .map(|(folder, mut names)| {
            let more = names.len().saturating_sub(SHOWN);
            names.truncate(SHOWN);
            Offer {
                folder,
                names,
                more,
            }
        })
        .collect();
    offers.sort_by_key(|o| std::cmp::Reverse(o.names.len() + o.more));
    offers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menus_commands_and_routes_are_found_in_every_language() {
        for (text, names) in [
            (
                "MenuItem::action(\"New File\", workspace::NewFile),\nMenuItem::action(\n    \"Commit…\",\n    git::Commit),",
                vec!["New File", "Commit…"],
            ),
            (
                "actions!(\n    git,\n    [\n        /// Commits.\n        Commit,\n        StageAll,\n    ]\n);",
                vec!["Commit", "Stage All"],
            ),
            ("Route::get('login', [A::class, 'b']);", vec!["/login"]),
            ("app.get(\"/orders/:id\", show);", vec!["/orders/:id"]),
            ("@GetMapping(\"/orders\")", vec!["/orders"]),
            ("[HttpGet(\"/orders\")]", vec!["/orders"]),
            ("http.HandleFunc(\"/orders\", show)", vec!["/orders"]),
            ("@app.route('/orders')", vec!["/orders"]),
            // A map's `get` and a path in a variable are no routes.
            ("app.get(\"trust proxy\"); app.get(path, show);", vec![]),
            // The tests of a file offer nothing, and a `mod` beside it ends
            // nothing.
            (
                "#[cfg(test)]\nmod tests;\napp.get(\"/a\", a);\n#[cfg(test)]\nmod more {\n    app.get(\"/b\", b);\n}\n",
                vec!["/a"],
            ),
        ] {
            let mut found = offered(text);
            found.dedup();
            assert_eq!(found, names, "{text}");
        }
    }

    #[test]
    fn a_string_that_does_not_end_is_none() {
        assert_eq!(literal(" \"a b\" x"), Some("a b"));
        assert_eq!(literal("'a"), None);
        assert_eq!(literal("\"a\nb\""), None);
        assert_eq!(literal("name"), None);
        assert_eq!(literal(""), None);
    }
}
