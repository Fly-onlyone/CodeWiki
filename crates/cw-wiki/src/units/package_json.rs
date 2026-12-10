//! What a `package.json` says about its package.

const JS_EXTENSIONS: [&str; 8] = ["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];

/// What a `package.json` says about its package.
#[derive(Default)]
pub(super) struct PackageJson {
    pub(super) name: String,
    pub(super) description: String,
    /// Paths named by `main`, `bin` and the `start` script, in that order.
    pub(super) entries: Vec<String>,
    pub(super) scripts: Vec<String>,
}

pub(super) fn parse_package_json(text: &str) -> PackageJson {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return PackageJson::default();
    };
    let text_of = |key: &str| {
        value
            .get(key)
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let mut entries = vec![text_of("main")];
    match value.get("bin") {
        Some(serde_json::Value::String(path)) => entries.push(path.clone()),
        Some(serde_json::Value::Object(map)) => {
            entries.extend(map.values().filter_map(|v| v.as_str()).map(str::to_string));
        }
        _ => {}
    }
    let scripts = value.get("scripts").and_then(|s| s.as_object());
    if let Some(start) = scripts
        .and_then(|s| s.get("start"))
        .and_then(|s| s.as_str())
    {
        entries.extend(
            start
                .split_whitespace()
                .filter(|token| {
                    JS_EXTENSIONS
                        .iter()
                        .any(|ext| token.ends_with(&format!(".{ext}")))
                })
                .map(str::to_string),
        );
    }
    entries.retain(|e| !e.is_empty());
    PackageJson {
        name: text_of("name"),
        description: text_of("description"),
        entries,
        scripts: scripts
            .map(|s| s.keys().cloned().collect())
            .unwrap_or_default(),
    }
}
