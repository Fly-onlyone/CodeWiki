//! Readers of the lock files that pin the versions of a JavaScript repository.

use std::collections::BTreeMap;

use serde_json::Value;

use super::parse_jsonc;

pub(super) fn npm_lock(text: &str) -> Option<BTreeMap<String, String>> {
    let value: Value = serde_json::from_str(text).ok()?;
    let version = value.get("lockfileVersion")?.as_u64()?;
    if !(1..=3).contains(&version) {
        return None;
    }
    let mut out = BTreeMap::new();
    if let Some(packages) = value.get("packages").and_then(Value::as_object) {
        for (path, entry) in packages {
            if let Some(v) = entry.get("version").and_then(Value::as_str)
                && path.contains("node_modules/")
            {
                out.insert(path.clone(), v.to_string());
            }
        }
    }
    // Version 1 names its packages under `dependencies`.
    if let Some(dependencies) = value.get("dependencies").and_then(Value::as_object) {
        for (name, entry) in dependencies {
            if let Some(v) = entry.get("version").and_then(Value::as_str) {
                out.entry(name.clone()).or_insert_with(|| v.to_string());
            }
        }
    }
    Some(out)
}

/// The importers of `pnpm-lock.yaml` (lockfileVersion '6.0' or '9.0'): the
/// part above `packages:` and `snapshots:`, read by indentation.
pub(super) fn pnpm_lock(text: &str) -> Option<BTreeMap<String, BTreeMap<String, String>>> {
    let mut lines = text.lines();
    let version = lines.find_map(|l| l.strip_prefix("lockfileVersion:"))?;
    let version = version.trim().trim_matches(['\'', '"']);
    if !matches!(version, "6.0" | "9.0") {
        return None;
    }
    let key = |s: &str| s.trim().trim_matches(['\'', '"']).to_string();
    let mut out: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    // Where the reader is: the importer, the table, the package.
    let mut importer: Option<String> = None;
    let mut in_importers = false;
    let mut table = false;
    let mut package: Option<String> = None;
    for line in text.lines() {
        let indent = line.len() - line.trim_start().len();
        let body = line.trim();
        if body.is_empty() || body.starts_with('#') {
            continue;
        }
        if indent == 0 {
            in_importers = body == "importers:";
            table = false;
            package = None;
            importer = None;
            if matches!(
                body,
                "dependencies:" | "devDependencies:" | "optionalDependencies:"
            ) {
                // A lock file of one project has no `importers`.
                importer = Some(".".to_string());
                table = true;
            }
            if body.starts_with("packages:") || body.starts_with("snapshots:") {
                break;
            }
            continue;
        }
        let (importer_indent, table_indent, package_indent) = if in_importers {
            (2, 4, 6)
        } else {
            (usize::MAX, 0, 2)
        };
        if in_importers && indent == importer_indent {
            importer = Some(key(body.trim_end_matches(':')));
            table = false;
            package = None;
        } else if indent == table_indent && importer.is_some() {
            table = matches!(
                body,
                "dependencies:" | "devDependencies:" | "optionalDependencies:"
            );
            package = None;
        } else if table && indent == package_indent {
            // `react:` with its `specifier` and `version` below, or the
            // short form `react: 18.2.0` of an older file.
            match body.split_once(':') {
                Some((name, rest)) if rest.trim().is_empty() => package = Some(key(name)),
                Some((name, rest)) => {
                    package = None;
                    if let Some(importer) = &importer {
                        out.entry(importer.clone())
                            .or_default()
                            .insert(key(name), pnpm_version(rest));
                    }
                }
                None => {}
            }
        } else if table
            && indent == package_indent + 2
            && let Some(value) = body.strip_prefix("version:")
            && let (Some(importer), Some(package)) = (&importer, &package)
        {
            out.entry(importer.clone())
                .or_default()
                .insert(package.clone(), pnpm_version(value));
        }
    }
    Some(out)
}

/// `18.2.0(react@18.2.0)` and `/react@18.2.0` are the version `18.2.0`.
fn pnpm_version(raw: &str) -> String {
    let raw = raw.trim().trim_matches(['\'', '"']);
    let raw = raw.split('(').next().unwrap_or(raw);
    raw.rsplit_once('@')
        .map_or(raw, |(_, version)| version)
        .to_string()
}

/// Yarn 1 (`# yarn lockfile v1`) and Berry (`__metadata:` with a version of
/// 4 to 8): each entry lists `name@range` keys and holds a `version`.
pub(super) fn yarn_lock(text: &str) -> Option<BTreeMap<String, String>> {
    let berry = text.contains("__metadata:");
    if !berry && !text.contains("# yarn lockfile v1") {
        return None;
    }
    if berry {
        let version = text
            .lines()
            .skip_while(|l| l.trim() != "__metadata:")
            .nth(1)
            .and_then(|l| l.trim().strip_prefix("version:"))
            .and_then(|v| v.trim().parse::<u32>().ok())?;
        if !(4..=9).contains(&version) {
            return None;
        }
    }
    let mut out = BTreeMap::new();
    let mut keys: Vec<String> = Vec::new();
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        if !line.starts_with(' ') && line.trim_end().ends_with(':') {
            keys = line
                .trim_end()
                .trim_end_matches(':')
                .split(',')
                .map(|k| k.trim().trim_matches('"').to_string())
                .collect();
            continue;
        }
        let body = line.trim();
        let version = if berry {
            body.strip_prefix("version:")
        } else {
            body.strip_prefix("version ")
        };
        if line.starts_with("  ")
            && !line.starts_with("   ")
            && let Some(version) = version
        {
            let version = version.trim().trim_matches('"').to_string();
            for key in keys.drain(..) {
                if key != "__metadata" {
                    out.insert(key, version.clone());
                }
            }
        }
    }
    Some(out)
}

/// `bun.lock`: JSONC with `lockfileVersion` and `packages`, each package an
/// array whose first item is `name@version`.
pub(super) fn bun_lock(text: &str) -> Option<BTreeMap<String, String>> {
    let value = parse_jsonc(text)?;
    let version = value.get("lockfileVersion")?.as_u64()?;
    if version > 1 {
        return None;
    }
    let mut out = BTreeMap::new();
    for (key, entry) in value.get("packages")?.as_object()? {
        let Some(first) = entry
            .as_array()
            .and_then(|a| a.first())
            .and_then(Value::as_str)
        else {
            continue;
        };
        // A workspace package is `name@workspace:folder`.
        if let Some((_, version)) = first[first.char_indices().nth(1).map_or(0, |(i, _)| i)..]
            .rsplit_once('@')
            .map(|(a, b)| (a, b.to_string()))
            && !version.starts_with("workspace:")
        {
            out.insert(key.clone(), version);
        }
    }
    Some(out)
}
