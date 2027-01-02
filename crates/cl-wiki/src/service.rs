//! High-level operations shared by the CLI, the server and the MCP tools.

use std::path::Path;
use std::time::Instant;

use cl_core::paths::{index_path, index_path_in};
use cl_core::{Result, VAULT_DIR};
use cl_index::{Document, Index};
use cl_parse::{RepoFacts, scan_repo};
use cl_vault::{Note, VaultMeta};

use crate::analyze::analyze;
use crate::generate::{Report, generate_with};
use crate::git::head_commit;
use crate::manifests::Machine;

/// Meta key holding the commit the index was last built from.
pub const META_COMMIT: &str = "indexed_commit";

/// Open the index of the repository at `root` in the default data directory.
pub fn open_index(root: &Path) -> Result<Index> {
    built(root, Index::open(&index_path(root))?)
}

/// Open the index of the repository at `root` under `data_dir`.
pub fn open_index_in(data_dir: &Path, root: &Path) -> Result<Index> {
    built(root, Index::open(&index_path_in(data_dir, root))?)
}

/// Open the index of the repository at `root` under `data_dir` when it has
/// been built; `None` when there is none yet. Unlike [`open_index_in`] this
/// never scans the repository: work that only wants to add to an index, as
/// embedding its documents again does, must not build one as a side effect.
pub fn open_existing_index_in(data_dir: &Path, root: &Path) -> Result<Option<Index>> {
    let path = index_path_in(data_dir, root);
    if !path.is_file() {
        return Ok(None);
    }
    let index = Index::open(&path)?;
    Ok(index.meta(META_BUILT)?.is_some().then_some(index))
}

/// The kinds of search document an index holds: [`reindex`] writes symbols
/// and files, [`index_notes`] the notes.
pub const DOCUMENT_KINDS: [&str; 3] = ["symbol", "file", "note"];

/// Meta key set once the index has been filled from the repository.
const META_BUILT: &str = "built";

/// Fill an index that has never been built. The index is a cache: a new data
/// directory, or a schema change, leaves it empty while the vault already
/// exists, and every query would then answer as if the repository were empty.
fn built(root: &Path, mut index: Index) -> Result<Index> {
    if index.meta(META_BUILT)?.is_none() {
        log::info!(
            "building the index of {} for the first time",
            root.display()
        );
        reindex(root, &mut index)?;
        if root.join(VAULT_DIR).is_dir() {
            index_notes(root, &mut index)?;
        }
    }
    Ok(index)
}

/// Scan the repository and rewrite the structural index. Notes are not touched.
pub fn reindex(root: &Path, index: &mut Index) -> Result<RepoFacts> {
    #[cfg(test)]
    tests::SCANS.with(|scans| scans.set(scans.get() + 1));
    let started = Instant::now();
    // How long each stage took, for the line that ends the function.
    let mut last = started;
    let mut lap = || {
        let now = Instant::now();
        let ms = (now - last).as_millis();
        last = now;
        ms
    };
    let facts = scan_repo(root)?;
    let scan = lap();
    let metrics = analyze(&facts);
    let graph = lap();
    index.replace_facts(&facts)?;
    index.replace_metrics(&metrics)?;
    index.set_meta(META_BUILT, "1")?;
    let store = lap();
    let documents: Vec<Document> = facts
        .symbols
        .iter()
        .map(|s| Document {
            kind: "symbol".into(),
            key: s.qualified.clone(),
            title: s.name.clone(),
            body: format!("{}\n{}\n{}", s.qualified, s.signature, s.doc),
        })
        .chain(facts.files.iter().map(|f| Document {
            kind: "file".into(),
            key: f.path.clone(),
            title: f.path.rsplit('/').next().unwrap_or(&f.path).to_string(),
            body: f.path.replace(['/', '.', '-'], " "),
        }))
        .collect();
    index.replace_documents(&["symbol", "file"], &documents)?;
    let search = lap();
    crate::semantic::refresh(index, &["symbol", "file"], &documents);
    let meaning = lap();
    index.set_meta(META_COMMIT, head_commit(root).as_deref().unwrap_or(""))?;
    crate::gitintel::save(index, &crate::gitintel::mine(root))?;
    let history = lap();
    log::info!(
        "indexed {} files and {} symbols of {} in {} ms: {scan} ms scanning, {graph} ms on the graph, {store} ms storing, {search} ms on the search text, {meaning} ms on the search by meaning, {history} ms on git's history",
        facts.files.len(),
        facts.symbols.len(),
        root.display(),
        started.elapsed().as_millis()
    );
    Ok(facts)
}

/// A note's text as the search index holds it: without the source of its
/// diagrams. A diagram is drawn, not read: its node names and arrows
/// (`w1["ci.yml"]`, `e0 --> w1`) are no words of the note, and a snippet cut
/// from them stood as raw text on the Search page. The fence lines go with
/// the source; every other line stays as it is.
fn search_text(note: &str) -> String {
    let mut text = String::with_capacity(note.len());
    let mut diagram = false;
    for line in note.split_inclusive('\n') {
        let fence = line.trim_start().starts_with("```");
        if diagram {
            diagram = !fence;
        } else if fence && line.trim_start()[3..].trim() == "mermaid" {
            diagram = true;
        } else {
            text.push_str(line);
        }
    }
    text
}

/// What the search index holds of a note; `None` for one it leaves out: a
/// note whose file cannot be read, and one that waits to be retired, which
/// describes nothing and is on its way out. One its owner chose to keep as
/// history stays findable.
fn note_document(vault: &Path, entry: &cl_vault::NoteEntry) -> Option<Document> {
    if entry.gone == Some(cl_vault::Gone::Pending) {
        return None;
    }
    let text = std::fs::read_to_string(vault.join(&entry.path)).ok()?;
    let note = Note::parse(&text);
    let stem = entry.path.rsplit('/').next().unwrap_or(&entry.path);
    Some(Document {
        kind: "note".into(),
        key: entry.path.clone(),
        title: note
            .title
            .unwrap_or_else(|| stem.trim_end_matches(".md").to_string()),
        body: search_text(&text),
    })
}

/// Bring the search index up to date with the one note at the vault path
/// `path`, after a write that changed no other. [`index_notes`] reads and
/// writes every note of the vault, which agents that submit one note after
/// another would each pay for, one behind the other (issue 36).
pub fn index_note(root: &Path, index: &mut Index, path: &str) -> Result<()> {
    let vault = root.join(VAULT_DIR);
    let meta = VaultMeta::load(&vault)?;
    let document = meta
        .by_path(path)
        .and_then(|entry| note_document(&vault, entry));
    index.replace_document("note", path, document.as_ref())?;
    if let Some(document) = &document {
        crate::semantic::refresh_one(index, document);
    }
    Ok(())
}

/// Bring what the index knows of the features up to date with the vault.
pub fn index_features(root: &Path, index: &mut Index) -> Result<()> {
    let vault = root.join(VAULT_DIR);
    let meta = VaultMeta::load(&vault)?;
    index.replace_features(&crate::features::for_index(&vault, &meta))
}

/// Load every vault note into the search index, and the features that hold
/// them.
pub fn index_notes(root: &Path, index: &mut Index) -> Result<usize> {
    let started = Instant::now();
    let vault = root.join(VAULT_DIR);
    let meta = VaultMeta::load(&vault)?;
    let documents: Vec<Document> = meta
        .notes
        .values()
        .filter_map(|entry| note_document(&vault, entry))
        .collect();
    index.replace_documents(&["note"], &documents)?;
    index.replace_features(&crate::features::for_index(&vault, &meta))?;
    crate::semantic::refresh(index, &["note"], &documents);
    log::info!(
        "indexed {} notes of {} in {} ms",
        documents.len(),
        root.display(),
        started.elapsed().as_millis()
    );
    Ok(documents.len())
}

/// Bring index and vault up to date with the working tree.
pub fn update(root: &Path) -> Result<Report> {
    update_in(&cl_core::paths::data_dir(), root)
}

/// [`update`] with an explicit data directory.
pub fn update_in(data_dir: &Path, root: &Path) -> Result<Report> {
    let started = Instant::now();
    log::info!("update of {} started", root.display());
    let result = run_update(data_dir, root);
    let ms = started.elapsed().as_millis();
    match &result {
        Ok(report) => log::info!(
            "update of {} done in {ms} ms: {} notes written, {} proposed, {} removed, {} kept, {} in all; {} lint warnings",
            root.display(),
            report.written.len(),
            report.proposed.len(),
            report.removed.len(),
            report.kept,
            report.notes_total,
            report.lint_warnings
        ),
        Err(e) => log::warn!("update of {} failed after {ms} ms: {e}", root.display()),
    }
    result
}

fn run_update(data_dir: &Path, root: &Path) -> Result<Report> {
    // Opened without [`built`]: the update scans and indexes the notes
    // itself, and a first sync would otherwise scan the repository twice.
    let mut index = Index::open(&index_path_in(data_dir, root))?;
    let facts = reindex(root, &mut index)?;
    let metrics = index.metrics()?;
    let started = Instant::now();
    let packages = Machine::new(root);
    let report = generate_with(root, &facts, &metrics, head_commit(root), &packages)?;
    log::info!(
        "generated the notes of {} in {} ms",
        root.display(),
        started.elapsed().as_millis()
    );
    index_notes(root, &mut index)?;
    Ok(report)
}

/// True when code was committed after the vault was last generated.
pub fn is_stale(root: &Path) -> Result<bool> {
    let meta = VaultMeta::load(&root.join(VAULT_DIR))?;
    Ok(crate::git::vault_is_behind(
        root,
        meta.manifest.last_indexed_commit.as_deref(),
    ))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    thread_local! {
        /// How many times [`reindex`] scanned a repository on this thread.
        pub(super) static SCANS: Cell<usize> = const { Cell::new(0) };
    }

    fn write(root: &Path, rel: &str, text: &str) {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn the_first_sync_scans_the_repository_once() {
        crate::semantic::configure(&cl_core::settings::Resolved::from_parts(
            &Default::default(),
            |_| None,
        ));
        let repo = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        write(
            repo.path(),
            "Cargo.toml",
            "[package]\nname = \"engine\"\nversion = \"0.1.0\"\n",
        );
        write(
            repo.path(),
            "src/lib.rs",
            "//! Order matching.\n\n/// The best price.\npub fn best() -> u64 { 0 }\n",
        );
        SCANS.with(|scans| scans.set(0));
        update_in(data.path(), repo.path()).unwrap();
        assert_eq!(SCANS.with(Cell::get), 1, "one scan for the first sync");

        // The index is built, holds the code and the notes the sync wrote.
        let index = open_existing_index_in(data.path(), repo.path())
            .unwrap()
            .expect("the sync built the index");
        assert!(!index.files().unwrap().is_empty());
        assert!(
            index
                .search("best", Some("note"), 5)
                .is_ok_and(|hits| !hits.is_empty()),
            "the notes are in the index"
        );

        // A query on an index that was never built still fills it.
        let other = tempfile::tempdir().unwrap();
        SCANS.with(|scans| scans.set(0));
        let index = open_index_in(other.path(), repo.path()).unwrap();
        assert_eq!(SCANS.with(Cell::get), 1);
        assert!(!index.files().unwrap().is_empty());
    }

    #[test]
    fn indexing_one_note_leaves_every_other_document_alone() {
        crate::semantic::configure(&cl_core::settings::Resolved::from_parts(
            &Default::default(),
            |_| None,
        ));
        let repo = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        write(
            repo.path(),
            "Cargo.toml",
            "[package]\nname = \"engine\"\nversion = \"0.1.0\"\n",
        );
        write(repo.path(), "src/lib.rs", "//! Matching.\npub mod book;\n");
        write(repo.path(), "src/book.rs", "//! Orders.\npub fn add() {}\n");
        update_in(data.path(), repo.path()).unwrap();
        let mut index = open_index_in(data.path(), repo.path()).unwrap();
        let kinds = ["note", "symbol", "file"];
        let before = index.documents(&kinds).unwrap();

        // Two notes change on disk; one is indexed.
        let vault = repo.path().join(VAULT_DIR);
        let notes: Vec<String> = before
            .iter()
            .filter(|d| d.kind == "note")
            .map(|d| d.key.clone())
            .collect();
        for path in &notes[..2] {
            let text = std::fs::read_to_string(vault.join(path)).unwrap();
            std::fs::write(vault.join(path), text + "\nquicksilver\n").unwrap();
        }
        index_note(repo.path(), &mut index, &notes[0]).unwrap();
        let hits = index.search("quicksilver", None, 10).unwrap();
        let found: Vec<&str> = hits.iter().map(|hit| hit.key.as_str()).collect();
        assert_eq!(found, [notes[0].as_str()]);
        let after = index.documents(&kinds).unwrap();
        assert_eq!(after.len(), before.len());
        for old in before.iter().filter(|d| d.key != notes[0]) {
            assert!(after.contains(old), "{} changed", old.key);
        }

        // A note the vault does not have leaves the index.
        index_note(repo.path(), &mut index, "gone.md").unwrap();
        assert_eq!(index.documents(&kinds).unwrap().len(), before.len());
    }

    #[test]
    fn a_diagram_s_source_is_no_search_text() {
        let note = "# From Push to Release\n\n## How it works\n\n```mermaid\nflowchart LR\n    e0[\"push\"]\n    w1[\"ci.yml\"]\n    e0 --> w1\n```\n\nThe diagram shows which events start which workflow.\n\n```sh\ncargo test\n```\nLast line";
        assert_eq!(
            search_text(note),
            "# From Push to Release\n\n## How it works\n\n\nThe diagram shows which events start which workflow.\n\n```sh\ncargo test\n```\nLast line",
            "the diagram goes with its fence; prose and other code stay"
        );
    }

    #[test]
    fn a_diagram_left_open_takes_the_rest_and_a_note_without_one_is_kept_whole() {
        assert_eq!(search_text("a\n```mermaid\nflowchart LR\n  a --> b"), "a\n");
        let plain = "# Title\n\nText with `code`.\n";
        assert_eq!(search_text(plain), plain);
    }
}
