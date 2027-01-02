//! Notes found in the vault that CodeLore did not write.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use cl_core::{Error, Result};
use cl_parse::RepoFacts;
use cl_vault::{Note, NoteEntry, NoteKind, Origin, SourceRef, VaultMeta, body_hash};

use super::Report;
use crate::plan::{Planned, Subject};

pub(super) fn read_optional(path: &Path) -> Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::io(path, e)),
    }
}

/// Vault-relative paths of every Markdown note on disk.
fn list_notes(vault: &Path) -> Result<Vec<String>> {
    fn walk(dir: &Path, vault: &Path, out: &mut Vec<String>) -> Result<()> {
        let entries = match std::fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(Error::io(dir, e)),
        };
        for entry in entries {
            let entry = entry.map_err(|e| Error::io(dir, e))?;
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if path.is_dir() {
                if !name.starts_with('.') && name != "_Templates" && name != "_Attachments" {
                    walk(&path, vault, out)?;
                }
            } else if name.ends_with(".md")
                && let Ok(rel) = path.strip_prefix(vault)
            {
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(vault, vault, &mut out)?;
    out.sort();
    Ok(out)
}

/// Kind of a note that CodeLore did not write, from its name and tags.
fn adopted_kind(path: &str, note: &Note) -> NoteKind {
    let file = path.rsplit('/').next().unwrap_or(path);
    if let Some(kind) = NoteKind::from_file_name(file) {
        return kind;
    }
    let has = |tag: &str| note.tags.iter().any(|t| t == tag);
    if has("pattern") {
        NoteKind::Pattern
    } else if has("integration") || has("integrations") {
        NoteKind::Integration
    } else if has("decision") || has("adr") {
        NoteKind::Decision
    } else if has("glossary") {
        NoteKind::Glossary
    } else if has("test-suite") {
        NoteKind::Suite
    } else if has("ci-workflow") {
        NoteKind::Workflow
    } else if has("operations") {
        NoteKind::Operations
    } else if has("flow") {
        NoteKind::Flow
    } else {
        NoteKind::Concept
    }
}

/// Source files named in a note's `## Source` section that exist in the repo.
fn cited_sources(note: &Note, file_hashes: &HashMap<&str, &str>) -> Vec<SourceRef> {
    let Some(section) = note.section("Source") else {
        return Vec::new();
    };
    let mut out: Vec<SourceRef> = Vec::new();
    for span in section.body.split('`').skip(1).step_by(2) {
        let path = span.trim().trim_end_matches('/');
        if let Some(hash) = file_hashes.get(path)
            && !out.iter().any(|s| s.path == path)
        {
            out.push(SourceRef {
                path: path.to_string(),
                symbols: Vec::new(),
                hash: hash.to_string(),
            });
        }
    }
    out
}

/// Register notes found on disk that the manifest does not know.
pub(super) fn adopt_existing(
    vault: &Path,
    meta: &mut VaultMeta,
    facts: &RepoFacts,
    report: &mut Report,
) -> Result<()> {
    let file_hashes: HashMap<&str, &str> = facts
        .files
        .iter()
        .map(|f| (f.path.as_str(), f.hash.as_str()))
        .collect();
    let known: HashSet<String> = meta.notes.values().map(|e| e.path.to_lowercase()).collect();
    // Wikilinks name notes by title, so two notes cannot share one. A
    // hand-written vault may contain such a pair; the second is left unmanaged
    // and reported rather than failing the whole run.
    let stem_of = |path: &str| {
        let file = path.rsplit('/').next().unwrap_or(path);
        file.trim_end_matches(".md").to_lowercase()
    };
    let mut names: HashSet<String> = meta
        .notes
        .values()
        .filter(|e| !matches!(e.kind, NoteKind::Home | NoteKind::Index))
        .map(|e| stem_of(&e.path))
        .collect();
    for path in list_notes(vault)? {
        if path == "README.md" || known.contains(&path.to_lowercase()) {
            continue;
        }
        let file = path.rsplit('/').next().unwrap_or(&path);
        if NoteKind::from_file_name(file).is_none() && !names.insert(stem_of(&path)) {
            report.skipped.push(path);
            continue;
        }
        let text = std::fs::read_to_string(vault.join(&path))
            .map_err(|e| Error::io(vault.join(&path), e))?;
        let note = Note::parse(&text);
        let entry = NoteEntry {
            id: format!("adopted:{path}"),
            path: path.clone(),
            kind: adopted_kind(&path, &note),
            origin: Origin::Adopted,
            sources: cited_sources(&note, &file_hashes),
            body_hash: body_hash(&text),
            // Empty until a planned note is first matched against it.
            input_hash: String::new(),
            rejected_inputs: Vec::new(),
            commit: None,
            model: None,
            illustration: None,
            explained: None,
            behind: Vec::new(),
            cited: Vec::new(),
            gone: None,
            tested: false,
            test_sources: Vec::new(),
        };
        report.adopted.push(path);
        meta.notes.insert(entry.id.clone(), entry);
    }
    Ok(())
}

pub(super) fn planned_path(note: &Planned) -> String {
    let file = format!("{}.md", cl_vault::sanitize_name(&note.title));
    let file = match note.kind {
        // A map that has a name of its own.
        NoteKind::Index if matches!(note.subject, Subject::Feature(_)) => {
            format!("{}.md", crate::features::file_name(&note.title))
        }
        NoteKind::Home => "_HOME.md".to_string(),
        NoteKind::Index => "_index.md".to_string(),
        _ => file,
    };
    if note.dir.is_empty() {
        file
    } else {
        format!("{}/{file}", note.dir)
    }
}
