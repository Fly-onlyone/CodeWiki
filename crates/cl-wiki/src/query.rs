//! Read-side queries served to the app and to agents.
//!
//! The vault holds curated concept notes only; file and symbol detail is
//! answered live from the index by the functions here.

use std::path::Path;

use cl_core::{Edge, EdgeKind, Error, Result, Symbol, VAULT_DIR, file_node};
use cl_graph::{Graph, shortest_path};
use cl_index::{Hit, Index};
use cl_vault::lifecycle::{self, NoteState};
use cl_vault::{NoteEntry, NoteKind, Origin, VaultMeta, proposal};
use serde::{Deserialize, Serialize};

use crate::analyze::DEPENDENCY_KINDS;
use crate::backstage::Backstage;
use crate::git::head_commit;
use crate::zones::ZONE_ARCHITECTURE;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteInfo {
    pub id: String,
    pub path: String,
    pub title: String,
    pub kind: NoteKind,
    pub origin: Origin,
    pub state: NoteState,
    pub sources: Vec<String>,
    /// Where the note's explanation stands.
    #[serde(default)]
    pub explanation: Explanation,
    /// Who explained the note, as the agent named itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explained_by: Option<String>,
    /// Why the explanation may be behind the code, when it is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub behind: Vec<String>,
    /// Why the note is still in the vault, when what it describes is gone
    /// from the repository (`state` is then `gone`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gone: Option<cl_vault::Gone>,
    /// The note is about code that is no part of the product: a list shows
    /// it behind the scenes ([`Backstage`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub backstage: bool,
    /// The note is the flow that starts the app: the first one of a list.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub leads: bool,
}

/// Where a note's explanation stands. Rules write a note's facts; what the
/// thing is for and how it works is a coding agent's to write.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Explanation {
    /// A note no agent explains: a map, a glossary entry, a decision, a
    /// note that was in the vault before CodeLore, or one nobody explained
    /// before the code it describes went.
    #[default]
    None,
    /// Rules wrote it; no agent has explained it yet.
    Waiting,
    /// An agent explained it.
    Explained,
    /// An agent explained it, and a file the explanation was written from
    /// changed since.
    Behind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteContent {
    pub info: NoteInfo,
    pub text: String,
    /// The note's pictures, each for one of its sections; empty in a view
    /// for an agent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<cl_illustrate::Picture>,
    /// Headings of the sections `text` leaves out, in a view that is not
    /// the whole note.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left_out: Vec<String>,
}

/// How much of a note a reader gets.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum View {
    /// The note as it is in the vault, with its illustration.
    #[default]
    Whole,
    /// What a coding agent needs: see [`agent_view`].
    Agent,
}

/// Sections a coding agent can do without, while rules wrote them.
///
/// `How it works` as rules write it walks through which function calls
/// which. An agent reads that from the code it is about to edit, and reads
/// it more exactly there. What the code does not say stays in: what the
/// thing is for, where it is, what each item does, what can go wrong, who
/// depends on it.
const AGENT_OMITS: [&str; 1] = ["How it works"];

/// The text of a note for a coding agent: the note without the sections in
/// [`AGENT_OMITS`], and the headings that were left out. Only a note about a
/// module, a crate or a type is cut. In a flow note `How it works` is the
/// diagram, which is the note.
///
/// `by_agent` are the headings an agent wrote. Such a section stays: it
/// holds reasons, conditions and error paths, which the code does not say
/// in one place.
pub fn agent_view(text: &str, kind: NoteKind, by_agent: &[String]) -> (String, Vec<String>) {
    if kind != NoteKind::Concept {
        return (text.to_string(), Vec::new());
    }
    let mut kept = String::with_capacity(text.len());
    let mut left_out = Vec::new();
    let mut in_fence = false;
    let mut skipping = false;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_end();
        if trimmed.trim_start().starts_with("```") {
            in_fence = !in_fence;
        } else if !in_fence && let Some(heading) = trimmed.strip_prefix("## ") {
            // A `## ` line inside a code block is code, not a heading.
            let heading = heading.trim();
            skipping = AGENT_OMITS.contains(&heading) && !by_agent.iter().any(|h| h == heading);
            if skipping {
                left_out.push(heading.to_string());
            }
        }
        if !skipping {
            kept.push_str(line);
        }
    }
    (kept, left_out)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Status {
    pub files: usize,
    pub symbols: usize,
    pub edges: usize,
    pub notes: usize,
    pub pending_proposals: usize,
    pub vault_commit: Option<String>,
    pub head_commit: Option<String>,
    pub stale: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Overview {
    pub status: Status,
    /// Text of `_HOME.md`, empty before the first generation.
    pub home: String,
    pub crates: Vec<cl_parse::CrateInfo>,
    /// What the software does, when the repository has a list of it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<FeatureCount>,
    /// How many notes about the code no feature of that list holds.
    #[serde(default)]
    pub not_placed: usize,
}

/// A feature with its sentence and how many notes it holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeatureCount {
    pub name: String,
    pub says: String,
    pub notes: usize,
}

/// A related symbol with how sure the resolver is of the relation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Related {
    pub qualified: String,
    pub kind: String,
    pub relation: String,
    pub confidence: String,
    pub file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbolDetail {
    pub symbol: Symbol,
    pub members: Vec<Symbol>,
    pub depends_on: Vec<Related>,
    pub used_by: Vec<Related>,
    /// Vault paths of notes that cite the symbol's file.
    pub notes: Vec<String>,
    /// The features these notes belong to ([`features_of`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileContext {
    pub path: String,
    pub language: String,
    pub lines: u32,
    pub symbols: Vec<Symbol>,
    /// Files this file imports from.
    pub imports: Vec<String>,
    /// Files that import this file.
    pub imported_by: Vec<String>,
    pub notes: Vec<String>,
    /// The features these notes belong to ([`features_of`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Context {
    File(FileContext),
    Symbol(Box<SymbolDetail>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Answer {
    pub question: String,
    /// Assembled from the best-matching notes; no LLM is involved here.
    pub answer: String,
    pub sources: Vec<Hit>,
}

pub(crate) fn title_of(entry: &NoteEntry) -> String {
    let stem = entry.path.rsplit('/').next().unwrap_or(&entry.path);
    stem.trim_end_matches(".md").to_string()
}

fn info(entry: &NoteEntry, vault: &Path) -> NoteInfo {
    let disk = std::fs::read_to_string(vault.join(&entry.path)).ok();
    // A note whose code is gone waits for no agent, as in the agents' queue
    // (`explanations::waits`), and has no code to be behind.
    let live = entry.gone.is_none();
    let explanation = match &entry.explained {
        _ if !entry.kind.explainable() => Explanation::None,
        Some(_) if live && !entry.behind.is_empty() => Explanation::Behind,
        Some(_) => Explanation::Explained,
        None if live && entry.origin == Origin::Generated => Explanation::Waiting,
        None => Explanation::None,
    };
    NoteInfo {
        id: entry.id.clone(),
        path: entry.path.clone(),
        title: title_of(entry),
        kind: entry.kind,
        origin: entry.origin,
        state: lifecycle::state(entry, disk.as_deref(), false),
        sources: entry.sources.iter().map(|s| s.path.clone()).collect(),
        explanation,
        explained_by: entry.explained.as_ref().and(entry.model.clone()),
        behind: if live {
            entry.behind.clone()
        } else {
            Vec::new()
        },
        gone: entry.gone,
        // Said of the notes of a list, where they are told apart.
        backstage: false,
        leads: false,
    }
}

/// The flow the overview of the architecture lists first: a sync puts the
/// one that starts the app there (`units::main_program`).
pub(crate) fn leading_flow(vault: &Path) -> Option<String> {
    let overview = vault.join(ZONE_ARCHITECTURE).join("_index.md");
    let text = std::fs::read_to_string(overview).ok()?;
    let first = text.lines().find_map(|line| line.strip_prefix("- [["))?;
    let name = first.split([']', '|']).next()?;
    Some(format!("{ZONE_ARCHITECTURE}/{name}.md"))
}

pub fn list_notes(root: &Path) -> Result<Vec<NoteInfo>> {
    let vault = root.join(VAULT_DIR);
    let meta = VaultMeta::load(&vault)?;
    let backstage = Backstage::of(&meta, &vault);
    let leading = leading_flow(&vault);
    let mut notes: Vec<NoteInfo> = meta
        .notes
        .values()
        .map(|entry| NoteInfo {
            backstage: backstage.holds(entry),
            leads: leading.as_deref() == Some(entry.path.as_str()),
            ..info(entry, &vault)
        })
        .collect();
    notes.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(notes)
}

/// Reject vault paths that could escape the vault folder.
fn check_vault_path(path: &str) -> Result<()> {
    let bad = path.is_empty()
        || path.contains('\\')
        || path.contains(':')
        || path.starts_with('/')
        || path
            .split('/')
            .any(|s| s.is_empty() || s == "." || s == ".." || s.starts_with('.'));
    if bad || !path.ends_with(".md") {
        return Err(Error::invalid(format!("invalid note path '{path}'")));
    }
    Ok(())
}

/// The note with the vault path or the name `path_or_name`. A vault path may
/// leave out `.md`, as a link does (`[[01-Core/engine/_index|engine/]]`). A
/// name is a feature's only when no other note has it: the links of the wiki
/// name notes about the code.
pub(crate) fn find_entry<'a>(meta: &'a VaultMeta, path_or_name: &str) -> Result<&'a NoteEntry> {
    let entry = meta
        .by_path(path_or_name)
        .or_else(|| meta.by_path(&format!("{}.md", path_or_name.trim_end_matches(".md"))))
        .or_else(|| {
            let wanted = path_or_name.trim_end_matches(".md").to_lowercase();
            meta.notes
                .values()
                .find(|e| title_of(e).to_lowercase() == wanted)
                .or_else(|| meta.notes.get(&crate::features::id_of(&wanted)))
        })
        .ok_or_else(|| Error::not_found(format!("note '{path_or_name}'")))?;
    check_vault_path(&entry.path)?;
    Ok(entry)
}

/// Read a whole note by vault path or by name.
pub fn read_note(root: &Path, path_or_name: &str) -> Result<NoteContent> {
    read_note_as(root, path_or_name, View::Whole)
}

/// Read a note by vault path or by name, as much of it as `view` says.
pub fn read_note_as(root: &Path, path_or_name: &str, view: View) -> Result<NoteContent> {
    let vault = root.join(VAULT_DIR);
    let meta = VaultMeta::load(&vault)?;
    let entry = find_entry(&meta, path_or_name)?;
    let full = vault.join(&entry.path);
    // A file deleted or renamed outside the app leaves its entry until the
    // next sync: that is a missing note, not a failure of the backend.
    let text = match std::fs::read_to_string(&full) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(Error::not_found(format!(
                "note '{}': its file is gone from the vault. A sync will update the wiki",
                entry.path
            )));
        }
        Err(e) => return Err(Error::io(full, e)),
    };
    if view == View::Agent {
        let by_agent: &[String] = entry
            .explained
            .as_ref()
            .map(|explained| explained.sections.as_slice())
            .unwrap_or(&[]);
        let (text, left_out) = agent_view(&text, entry.kind, by_agent);
        return Ok(NoteContent {
            info: info(entry, &vault),
            text,
            // A picture is for the eye.
            pictures: Vec::new(),
            left_out,
        });
    }
    let pictures = std::fs::read_to_string(vault.join(cl_illustrate::file_for(&entry.path)))
        .map(|file| cl_illustrate::parse_pictures(&file))
        .unwrap_or_default();
    Ok(NoteContent {
        info: info(entry, &vault),
        text,
        pictures,
        left_out: Vec::new(),
    })
}

/// Save a human edit to an existing note. The manifest is left alone, so the
/// note's changed hash marks it as human-edited from now on.
pub fn write_note(root: &Path, path: &str, text: &str) -> Result<()> {
    check_vault_path(path)?;
    let vault = root.join(VAULT_DIR);
    let meta = VaultMeta::load(&vault)?;
    if meta.by_path(path).is_none() {
        return Err(Error::not_found(format!("note '{path}'")));
    }
    let full = vault.join(path);
    std::fs::write(&full, text).map_err(|e| Error::io(full, e))
}

pub fn status(root: &Path, index: &Index) -> Result<Status> {
    let vault = root.join(VAULT_DIR);
    let meta = VaultMeta::load(&vault)?;
    let head = head_commit(root);
    let pending = proposal::list(&vault)?
        .iter()
        .filter(|p| p.status == proposal::ProposalStatus::Pending)
        .count();
    Ok(Status {
        files: index.files()?.len(),
        symbols: index.symbols()?.len(),
        edges: index.edges()?.len(),
        notes: meta.live_notes(),
        pending_proposals: pending,
        stale: crate::git::vault_is_behind(root, meta.manifest.last_indexed_commit.as_deref()),
        vault_commit: meta.manifest.last_indexed_commit,
        head_commit: head,
    })
}

pub fn overview(root: &Path, index: &Index) -> Result<Overview> {
    let home = std::fs::read_to_string(root.join(VAULT_DIR).join("_HOME.md")).unwrap_or_default();
    Ok(Overview {
        status: status(root, index)?,
        home,
        crates: index.crates()?,
        features: index
            .features()?
            .into_iter()
            .map(|f| FeatureCount {
                name: f.name,
                says: f.says,
                notes: f.notes,
            })
            .collect(),
        not_placed: index.notes_without_a_feature()?.len(),
    })
}

fn related(index: &Index, edges: Vec<Edge>, outgoing: bool) -> Result<Vec<Related>> {
    let mut out = Vec::new();
    for e in edges
        .into_iter()
        .filter(|e| DEPENDENCY_KINDS.contains(&e.kind))
    {
        let other = if outgoing { &e.dst } else { &e.src };
        if let Some(symbol) = index.symbol(other)? {
            out.push(Related {
                qualified: symbol.qualified,
                kind: symbol.kind.as_str().to_string(),
                relation: e.kind.as_str().to_string(),
                confidence: e.confidence.as_str().to_string(),
                file: symbol.file,
            });
        }
    }
    Ok(out)
}

fn notes_citing(root: &Path, file: &str) -> Result<Vec<String>> {
    let meta = VaultMeta::load(&root.join(VAULT_DIR))?;
    let mut notes: Vec<String> = meta
        .notes_for_source(file)
        .iter()
        .map(|e| e.path.clone())
        .collect();
    notes.sort();
    Ok(notes)
}

/// The features the notes at the vault paths `notes` belong to, each once:
/// `Git`, or `Git, The Commit Window` for a part of it.
fn features_of(index: &Index, notes: &[String]) -> Result<Vec<String>> {
    let mut found: Vec<String> = Vec::new();
    for note in notes {
        if let Some((feature, part)) = index.feature_of(note)? {
            let name = match part {
                Some(part) => format!("{feature}, {part}"),
                None => feature,
            };
            if !found.contains(&name) {
                found.push(name);
            }
        }
    }
    Ok(found)
}

/// Detail for one symbol, by qualified or bare name.
pub fn symbol_detail(root: &Path, index: &Index, name: &str) -> Result<SymbolDetail> {
    let symbol = match index.symbol(name)? {
        Some(s) => s,
        None => index
            .find_symbols(name, 1)?
            .into_iter()
            .next()
            .ok_or_else(|| Error::not_found(format!("symbol '{name}'")))?,
    };
    // A type's relations include those of its methods.
    let members: Vec<Symbol> = index
        .symbols_in_file(&symbol.file)?
        .into_iter()
        .filter(|s| s.parent.as_deref() == Some(symbol.qualified.as_str()))
        .collect();
    let mut depends_on = related(index, index.edges_from(&symbol.qualified)?, true)?;
    let mut used_by = related(index, index.edges_to(&symbol.qualified)?, false)?;
    for member in &members {
        depends_on.extend(related(index, index.edges_from(&member.qualified)?, true)?);
        used_by.extend(related(index, index.edges_to(&member.qualified)?, false)?);
    }
    let own = |r: &Related| {
        r.qualified == symbol.qualified
            || r.qualified.starts_with(&format!("{}::", symbol.qualified))
    };
    for list in [&mut depends_on, &mut used_by] {
        list.retain(|r| !own(r));
        list.sort_by(|a, b| {
            a.qualified
                .cmp(&b.qualified)
                .then(a.relation.cmp(&b.relation))
        });
        list.dedup_by(|a, b| a.qualified == b.qualified && a.relation == b.relation);
    }
    let notes = notes_citing(root, &symbol.file)?;
    Ok(SymbolDetail {
        features: features_of(index, &notes)?,
        notes,
        symbol,
        members,
        depends_on,
        used_by,
    })
}

/// Context for a file path or a symbol name: what an agent should know before
/// touching it.
pub fn context(root: &Path, index: &Index, target: &str) -> Result<Context> {
    let normalized = target.replace('\\', "/");
    let files = index.files()?;
    if let Some(file) = files.iter().find(|f| f.path == normalized) {
        let node = file_node(&file.path);
        let strip = |n: &str| n.strip_prefix("file:").unwrap_or(n).to_string();
        let imports = index
            .edges_from(&node)?
            .iter()
            .filter(|e| e.kind == EdgeKind::Imports)
            .map(|e| strip(&e.dst))
            .collect();
        let imported_by = index
            .edges_to(&node)?
            .iter()
            .filter(|e| e.kind == EdgeKind::Imports)
            .map(|e| strip(&e.src))
            .collect();
        let notes = notes_citing(root, &file.path)?;
        return Ok(Context::File(FileContext {
            path: file.path.clone(),
            language: file.language.as_str().to_string(),
            lines: file.lines,
            symbols: index.symbols_in_file(&file.path)?,
            imports,
            imported_by,
            features: features_of(index, &notes)?,
            notes,
        }));
    }
    symbol_detail(root, index, target).map(|d| Context::Symbol(Box::new(d)))
}

/// Shortest dependency chain between two symbols, by qualified or bare name.
pub fn dependency_path(index: &Index, from: &str, to: &str) -> Result<Vec<String>> {
    let resolve = |name: &str| -> Result<String> {
        if let Some(s) = index.symbol(name)? {
            return Ok(s.qualified);
        }
        index
            .find_symbols(name, 1)?
            .into_iter()
            .next()
            .map(|s| s.qualified)
            .ok_or_else(|| Error::not_found(format!("symbol '{name}'")))
    };
    let (from, to) = (resolve(from)?, resolve(to)?);
    let edges = index.edges()?;
    let graph = Graph::from_edges(Vec::new(), &edges, &DEPENDENCY_KINDS);
    let (Some(a), Some(b)) = (graph.id(&from), graph.id(&to)) else {
        return Ok(Vec::new());
    };
    Ok(shortest_path(&graph, a, b)
        .map(|path| path.into_iter().map(|i| graph.nodes[i].clone()).collect())
        .unwrap_or_default())
}

/// A search hit, and for a note the sentence under its title.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Found {
    #[serde(flatten)]
    pub hit: Hit,
    /// What the note says it is about: the text around the match is often
    /// half a thought. Empty for what is no note.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub says: String,
}

/// `hits` with the sentence of each note among them.
pub fn with_sentences(root: &Path, hits: Vec<Hit>) -> Vec<Found> {
    let vault = root.join(VAULT_DIR);
    let sentence = |hit: &Hit| {
        let text = std::fs::read_to_string(vault.join(&hit.key)).ok()?;
        cl_vault::Note::parse(&text).summary
    };
    hits.into_iter()
        .map(|hit| Found {
            says: (hit.kind == "note")
                .then(|| sentence(&hit))
                .flatten()
                .unwrap_or_default(),
            hit,
        })
        .collect()
}

/// Answer a question from the vault without an LLM: the best-matching notes'
/// summaries, with their sources. An LLM-backed answer can build on the same
/// retrieval.
pub fn answer(root: &Path, index: &Index, question: &str) -> Result<Answer> {
    let mut sources = index.search(question, Some("note"), 4)?;
    sources.extend(index.search(question, Some("symbol"), 4)?);
    let vault = root.join(VAULT_DIR);
    let mut parts = Vec::new();
    for hit in sources.iter().filter(|h| h.kind == "note").take(3) {
        if let Ok(text) = std::fs::read_to_string(vault.join(&hit.key)) {
            let note = cl_vault::Note::parse(&text);
            if let Some(summary) = note.summary {
                parts.push(format!(
                    "{} — {summary} (see `{}/{}`)",
                    hit.title, VAULT_DIR, hit.key
                ));
            }
        }
    }
    let answer = if parts.is_empty() {
        "No note in the vault matches this question. Try `search` with different words, or `context` on a file or symbol.".to_string()
    } else {
        parts.join("\n")
    };
    Ok(Answer {
        question: question.to_string(),
        answer,
        sources,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unsafe_vault_paths() {
        for bad in [
            "../x.md",
            "a/../b.md",
            "/abs.md",
            "C:/x.md",
            "a\\b.md",
            ".codelore/x.md",
            "a/b.txt",
            "",
        ] {
            assert!(check_vault_path(bad).is_err(), "{bad}");
        }
        assert!(check_vault_path("01-Core/engine/Price.md").is_ok());
        assert!(check_vault_path("_HOME.md").is_ok());
    }

    #[test]
    fn an_agent_gets_a_note_without_its_walk_through() {
        let note = "---\ntags: [core]\n---\n\n# Settings Module\n\n> Keeps the one setting.\n\n## What it does\n\nIt is a file.\n\n```text\n## How it works\nnot a heading\n```\n\n## Source\n\n- `src/settings.rs` — module\n\n## How it works\n\n1. `main` calls `enabled`.\n\n```rust\n## Items\n```\n\nCalls are listed in the order of the source.\n\n## Items\n\n- `pub fn enabled() -> bool` — whether it is on.\n\n## See also\n\n- [[_index]]\n";
        let (text, left_out) = agent_view(note, NoteKind::Concept, &[]);
        assert_eq!(left_out, ["How it works"]);
        // The section goes whole, up to the next heading that is one: a
        // `## ` line in a code block is code.
        assert_eq!(
            text,
            "---\ntags: [core]\n---\n\n# Settings Module\n\n> Keeps the one setting.\n\n## What it does\n\nIt is a file.\n\n```text\n## How it works\nnot a heading\n```\n\n## Source\n\n- `src/settings.rs` — module\n\n## Items\n\n- `pub fn enabled() -> bool` — whether it is on.\n\n## See also\n\n- [[_index]]\n"
        );

        // A flow's `How it works` is its diagram: the note stays whole.
        let (flow, left_out) = agent_view(note, NoteKind::Flow, &[]);
        assert_eq!(flow, note);
        assert!(left_out.is_empty());

        // Once an agent wrote `How it works`, it says what the code does
        // not: the note stays whole. Another section of the agent's does
        // not keep the rule-made walk-through in.
        let (kept, left_out) = agent_view(note, NoteKind::Concept, &["How it works".to_string()]);
        assert_eq!(kept, note);
        assert!(left_out.is_empty());
        let (_, left_out) = agent_view(note, NoteKind::Concept, &["Gotchas".to_string()]);
        assert_eq!(left_out, ["How it works"]);

        // Nothing to leave out, and the section as the last one.
        let plain = "# T\n\n> S.\n\n## Items\n\n- `a`\n";
        assert_eq!(
            agent_view(plain, NoteKind::Concept, &[]),
            (plain.to_string(), Vec::new())
        );
        let last = "# T\n\n> S.\n\n## How it works\n\n1. Step.";
        assert_eq!(
            agent_view(last, NoteKind::Concept, &[]),
            (
                "# T\n\n> S.\n\n".to_string(),
                vec!["How it works".to_string()]
            )
        );
    }
}
