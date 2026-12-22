//! Machine metadata stored in `obsidian/.codelore/`.
//!
//! Notes keep the owner's frontmatter convention (tags only), so everything the
//! generator needs to track a note lives here instead. The files are plain text
//! and sorted, so they diff and merge cleanly in git.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use cw_core::{Error, Result, normalize_text, sha256_hex};
use serde::{Deserialize, Serialize};

use crate::note::NoteKind;
use crate::registry::{Registry, RegistryEntry};

pub const MANIFEST_SCHEMA: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub schema: u32,
    pub template_pack: String,
    pub template_version: u32,
    /// Commit the vault was last brought up to date with.
    pub last_indexed_commit: Option<String>,
}

impl Default for Manifest {
    fn default() -> Self {
        Self {
            schema: MANIFEST_SCHEMA,
            template_pack: "default".into(),
            template_version: 1,
            last_indexed_commit: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// Written by CodeLore.
    Generated,
    /// Existed before CodeLore managed the vault.
    Adopted,
}

/// A source file a note describes, with the content hash seen at generation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceRef {
    pub path: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub symbols: Vec<String>,
    pub hash: String,
}

/// What a coding agent explained a note from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Explained {
    /// Headings of the sections the agent wrote. Every other section of the
    /// note is the rules'.
    pub sections: Vec<String>,
    /// The files the explanation was written from, each with the hash it
    /// had then: the note's sources and the files the agent says it read.
    /// One that has another hash now means the explanation may be behind.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<SourceRef>,
    /// Commit the repository stood at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
}

/// Why a note is still in the vault although what it describes is gone
/// from the repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gone {
    /// It waits in a retire proposal for its owner's decision.
    Pending,
    /// Its owner keeps it as history. It is never proposed again.
    History,
    /// The deletion of what it describes is not committed yet.
    Uncommitted,
    /// Git could not bring the note back: it is not tracked, or it changed
    /// since its last commit.
    Unsaved,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteEntry {
    pub id: String,
    /// Vault-relative path.
    pub path: String,
    pub kind: NoteKind,
    pub origin: Origin,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<SourceRef>,
    /// Hash of the normalized note text as CodeLore last wrote or adopted it.
    pub body_hash: String,
    /// Hash of everything that fed generation; unchanged input means no rewrite.
    pub input_hash: String,
    /// Inputs a human rejected a proposal for; never proposed again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rejected_inputs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// Who explained the note, as the agent names itself; absent for a
    /// note only rules wrote.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Vault-relative path of the file that keeps the note's pictures, if
    /// it has any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub illustration: Option<String>,
    /// Set once a coding agent explained the note. Rules then write only
    /// their own sections of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explained: Option<Explained>,
    /// Why the explanation may be behind the code, one line for each
    /// reason; empty when it is not. Written at each sync and cleared when
    /// an agent explains the note again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub behind: Vec<String>,
    /// Repository paths a note that CodeLore did not write names anywhere
    /// in its text, whether they still exist or not. Read again at each
    /// sync; a note none of whose cited paths exists describes nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cited: Vec<String>,
    /// Set while the note stays although what it describes is gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gone: Option<Gone>,
    /// Whether a test reaches the note's code, set by every sync. It decides
    /// whether the note has the section `What the tests protect`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tested: bool,
    /// The test files the `Tested by` section of the note listed at the last
    /// sync. They are among `sources`. A file that leaves this list no longer
    /// makes the explanation behind.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub test_sources: Vec<String>,
}

/// Hash used to tell whether a note changed on disk.
pub fn body_hash(text: &str) -> String {
    sha256_hex(normalize_text(text))
}

/// A line of `notes.jsonl` this version cannot read, likely written by a
/// newer CodeLore.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unreadable {
    /// One-based line number in `notes.jsonl`.
    pub line: usize,
    pub reason: String,
}

/// What a user is told when a line of `notes.jsonl` cannot be read: where it
/// is, and what to do. `more` is empty or says how many other lines are left
/// out too. It holds no parser error.
fn refusal(line: usize, more: &str) -> String {
    format!(
        "notes.jsonl line {line} cannot be read by this version of CodeLore{more}; \
         it was likely written by a newer CodeLore. Update CodeLore to change this wiki."
    )
}

/// Everything under `.codelore/`, loaded.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VaultMeta {
    pub manifest: Manifest,
    /// Keyed by note id.
    pub notes: BTreeMap<String, NoteEntry>,
    /// Lines of `notes.jsonl` left out of `notes`. Saving would drop them, so
    /// `save` and `load_for_change` refuse while any is here.
    pub unreadable: Vec<Unreadable>,
}

impl VaultMeta {
    /// The meta folder of `vault`: `.codelore/`, or `.codewiki/` in a vault
    /// made before the rename ([`cw_core::vault_meta::dir`]).
    pub fn dir(vault: &Path) -> PathBuf {
        cw_core::vault_meta::dir(vault)
    }

    /// Load metadata; a vault with none yields the default (empty) state. A
    /// line that parses as JSON but not as a note (an unknown kind, a missing
    /// field) is listed in `unreadable` so a reader still shows the rest; a
    /// line that is not valid JSON fails the load.
    pub fn load(vault: &Path) -> Result<Self> {
        let dir = Self::dir(vault);
        let manifest_path = dir.join("manifest.json");
        let manifest = match std::fs::read_to_string(&manifest_path) {
            Ok(text) => serde_json::from_str(&text)
                .map_err(|e| Error::external("parsing manifest.json", e))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Manifest::default(),
            Err(e) => return Err(Error::io(manifest_path, e)),
        };
        let notes_path = dir.join("notes.jsonl");
        let mut notes = BTreeMap::new();
        let mut unreadable = Vec::new();
        match std::fs::read_to_string(&notes_path) {
            Ok(text) => {
                for (number, line) in text.lines().enumerate() {
                    if line.trim().is_empty() {
                        continue;
                    }
                    match serde_json::from_str::<NoteEntry>(line) {
                        Ok(entry) => {
                            notes.insert(entry.id.clone(), entry);
                        }
                        Err(e) if e.classify() == serde_json::error::Category::Data => {
                            unreadable.push(Unreadable {
                                line: number + 1,
                                reason: e.to_string(),
                            });
                        }
                        Err(e) => {
                            return Err(Error::external(
                                format!("parsing notes.jsonl line {}", number + 1),
                                e,
                            ));
                        }
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(Error::io(notes_path, e)),
        }
        Ok(Self {
            manifest,
            notes,
            unreadable,
        })
    }

    /// Load metadata to change it. Refuses when a line was left out, since
    /// writing the wiki back would lose that line.
    pub fn load_for_change(vault: &Path) -> Result<Self> {
        let meta = Self::load(vault)?;
        meta.refuse_if_unreadable()?;
        Ok(meta)
    }

    fn refuse_if_unreadable(&self) -> Result<()> {
        let Some(first) = self.unreadable.first() else {
            return Ok(());
        };
        let more = match self.unreadable.len() - 1 {
            0 => String::new(),
            n => format!(" (and {n} more)"),
        };
        // The parser's reason ("unknown variant ...") is for the log; the
        // message is what the user reads in a banner. The words "cannot be
        // read by this version of CodeLore" stay in both, so a log line can be
        // told from a bare parser error.
        log::warn!(
            "notes.jsonl line {} cannot be read by this version of CodeLore: {}{more}",
            first.line,
            first.reason
        );
        Err(Error::invalid(refusal(first.line, &more)))
    }

    /// Write metadata. `registry.json` is derived from the note entries so the
    /// two can never disagree.
    ///
    /// Each file is written whole under another name and then put in place of
    /// the old one; it is never cut short and written again. Another program
    /// may be reading the old file: git maps a file over 32 KB to hash it,
    /// and Windows refuses to cut a mapped file short (os error 1224). All
    /// drafts are written before any file is replaced, so a failed write
    /// leaves the old files whole, and `manifest.json` goes last, so it never
    /// records a sync that the notes lack.
    pub fn save(&self, vault: &Path) -> Result<()> {
        self.refuse_if_unreadable()?;
        let dir = Self::dir(vault);
        std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
        let pretty = |value: &dyn erased::Json| value.pretty();
        let mut lines = String::new();
        for entry in self.notes.values() {
            lines.push_str(
                &serde_json::to_string(entry)
                    .map_err(|e| Error::external("encoding a note entry", e))?,
            );
            lines.push('\n');
        }
        let registry: Vec<RegistryEntry> = self.registry()?.entries().cloned().collect();
        let files = [
            ("notes.jsonl", lines),
            ("registry.json", pretty(&registry)? + "\n"),
            ("manifest.json", pretty(&self.manifest)? + "\n"),
        ];

        // A name of its own for each save, so two saves at once never write
        // into one draft.
        static SAVES: AtomicU64 = AtomicU64::new(0);
        let save = SAVES.fetch_add(1, Ordering::Relaxed);
        let process = std::process::id();
        let discard = |drafts: &[(PathBuf, PathBuf)]| {
            for (draft, _) in drafts {
                let _ = std::fs::remove_file(draft);
            }
        };
        let mut drafts = Vec::with_capacity(files.len());
        for (name, text) in files {
            let draft = dir.join(format!(".{name}.{process}-{save}.draft"));
            let path = dir.join(name);
            drafts.push((draft.clone(), path));
            if let Err(e) = std::fs::write(&draft, text) {
                discard(&drafts);
                return Err(Error::io(draft, e));
            }
        }
        for (done, (draft, path)) in drafts.iter().enumerate() {
            if let Err(e) = std::fs::rename(draft, path) {
                discard(&drafts[done..]);
                return Err(Error::io(path, e));
            }
        }
        Ok(())
    }

    /// Build the name registry from the note entries.
    pub fn registry(&self) -> Result<Registry> {
        let mut registry = Registry::new();
        for entry in self.notes.values() {
            registry.insert(RegistryEntry {
                id: entry.id.clone(),
                path: entry.path.clone(),
                kind: entry.kind,
            })?;
        }
        Ok(registry)
    }

    /// How many notes the wiki has: those that describe something. A note
    /// kept after what it describes went is in the vault and not of the
    /// wiki, whatever the reason it stays for.
    pub fn live_notes(&self) -> usize {
        self.notes.values().filter(|e| e.gone.is_none()).count()
    }

    pub fn by_path(&self, path: &str) -> Option<&NoteEntry> {
        self.notes.values().find(|e| e.path == path)
    }

    /// Ids of notes that cite `source_path`.
    pub fn notes_for_source(&self, source_path: &str) -> Vec<&NoteEntry> {
        self.notes
            .values()
            .filter(|e| e.sources.iter().any(|s| s.path == source_path))
            .collect()
    }
}

/// Small helper so `save` can pretty-print different types through one closure.
mod erased {
    use cw_core::{Error, Result};

    pub trait Json {
        fn pretty(&self) -> Result<String>;
    }

    impl<T: serde::Serialize> Json for T {
        fn pretty(&self) -> Result<String> {
            serde_json::to_string_pretty(self).map_err(|e| Error::external("encoding metadata", e))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, path: &str, source: &str) -> NoteEntry {
        NoteEntry {
            id: id.into(),
            path: path.into(),
            kind: NoteKind::Concept,
            origin: Origin::Generated,
            sources: vec![SourceRef {
                path: source.into(),
                symbols: vec!["demo::run".into()],
                hash: "h".into(),
            }],
            body_hash: body_hash("# T\n"),
            input_hash: "i".into(),
            rejected_inputs: vec![],
            commit: Some("abc".into()),
            model: None,
            illustration: None,
            explained: None,
            behind: Vec::new(),
            cited: Vec::new(),
            gone: None,
            tested: false,
            test_sources: Vec::new(),
        }
    }

    #[test]
    fn the_tested_flag_is_written_only_when_set() {
        let mut e = entry("a", "01-Core/A.md", "src/a.rs");
        let off = serde_json::to_string(&e).unwrap();
        assert!(!off.contains("tested"), "{off}");
        assert!(!serde_json::from_str::<NoteEntry>(&off).unwrap().tested);
        e.tested = true;
        let on = serde_json::to_string(&e).unwrap();
        assert!(on.contains(r#""tested":true"#), "{on}");
        assert_eq!(serde_json::from_str::<NoteEntry>(&on).unwrap(), e);
    }

    #[test]
    fn a_new_vault_gets_the_new_meta_folder() {
        let dir = tempfile::tempdir().unwrap();
        let mut meta = VaultMeta::default();
        meta.notes
            .insert("a".into(), entry("a", "01-Core/A.md", "src/a.rs"));
        meta.save(dir.path()).unwrap();
        assert!(dir.path().join(".codelore/notes.jsonl").is_file());
        assert!(!dir.path().join(".codewiki").exists());
    }

    #[test]
    fn an_old_vault_is_read_and_written_in_place() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join(".codewiki");
        std::fs::create_dir_all(&old).unwrap();
        let line = serde_json::to_string(&entry("a", "01-Core/A.md", "src/a.rs")).unwrap();
        std::fs::write(old.join("notes.jsonl"), format!("{line}\n")).unwrap();

        let mut meta = VaultMeta::load_for_change(dir.path()).unwrap();
        assert_eq!(VaultMeta::dir(dir.path()), old);
        assert!(meta.notes.contains_key("a"));
        meta.notes
            .insert("b".into(), entry("b", "01-Core/B.md", "src/b.rs"));
        meta.save(dir.path()).unwrap();

        let jsonl = std::fs::read_to_string(old.join("notes.jsonl")).unwrap();
        assert!(jsonl.contains("\"id\":\"b\""), "{jsonl}");
        assert!(old.join("registry.json").is_file());
        assert!(!dir.path().join(".codelore").exists());
    }

    #[test]
    fn a_gone_note_is_remembered_and_an_older_line_still_loads() {
        let dir = tempfile::tempdir().unwrap();
        let mut meta = VaultMeta::default();
        let mut kept = entry("a", "01-Core/A.md", "src/a.rs");
        kept.cited = vec!["src/a.rs".into(), "src/b.rs".into()];
        kept.gone = Some(Gone::History);
        meta.notes.insert(kept.id.clone(), kept);
        meta.save(dir.path()).unwrap();
        let jsonl = std::fs::read_to_string(dir.path().join(".codelore/notes.jsonl")).unwrap();
        assert!(jsonl.contains(r#""gone":"history""#), "{jsonl}");
        assert_eq!(VaultMeta::load(dir.path()).unwrap(), meta);

        // A line written before the two fields existed.
        let old = serde_json::to_string(&entry("b", "01-Core/B.md", "src/b.rs")).unwrap();
        assert!(!old.contains("gone") && !old.contains("cited"), "{old}");
        let loaded: NoteEntry = serde_json::from_str(&old).unwrap();
        assert_eq!(loaded.gone, None);
        assert!(loaded.cited.is_empty());
    }

    #[test]
    fn a_line_of_an_unknown_kind_is_left_out_and_blocks_changes() {
        let dir = tempfile::tempdir().unwrap();
        let mut meta = VaultMeta::default();
        let first = entry("a", "01-Core/A.md", "src/a.rs");
        meta.notes.insert(first.id.clone(), first);
        meta.save(dir.path()).unwrap();
        let path = dir.path().join(".codelore/notes.jsonl");
        let line = std::fs::read_to_string(&path).unwrap();
        let future = line
            .trim_end()
            .replace(r#""id":"a""#, r#""id":"b""#)
            .replace(r#""kind":"concept""#, r#""kind":"future_kind""#);
        assert!(future.contains("future_kind"), "{future}");
        std::fs::write(&path, format!("{line}{future}\n")).unwrap();
        let before = std::fs::read(&path).unwrap();

        let loaded = VaultMeta::load(dir.path()).unwrap();
        assert_eq!(loaded.notes.keys().collect::<Vec<_>>(), ["a"]);
        assert_eq!(loaded.unreadable.len(), 1);
        assert_eq!(loaded.unreadable[0].line, 2);
        assert!(
            loaded.unreadable[0].reason.contains("future_kind"),
            "{}",
            loaded.unreadable[0].reason
        );

        match VaultMeta::load_for_change(dir.path()) {
            Err(Error::Invalid(text)) => {
                assert!(text.contains("line 2"), "{text}");
                assert!(text.contains("written by a newer CodeLore"), "{text}");
                // The parser's reason is for the log, not for the banner.
                assert!(
                    !text.contains("future_kind") && !text.contains("unknown variant"),
                    "{text}"
                );
            }
            other => panic!("expected Invalid, got {other:?}"),
        }
        assert!(loaded.save(dir.path()).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }

    #[test]
    fn a_garbled_line_still_fails_the_load() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join(".codelore")).unwrap();
        std::fs::write(dir.path().join(".codelore/notes.jsonl"), "{\"id\":\n").unwrap();
        assert!(VaultMeta::load(dir.path()).is_err());
    }

    #[test]
    fn saves_and_loads() {
        let dir = tempfile::tempdir().unwrap();
        let mut meta = VaultMeta::default();
        meta.manifest.last_indexed_commit = Some("abc".into());
        for e in [
            entry("b", "01-Core/B.md", "src/b.rs"),
            entry("a", "01-Core/A.md", "src/a.rs"),
        ] {
            meta.notes.insert(e.id.clone(), e);
        }
        meta.save(dir.path()).unwrap();
        assert_eq!(VaultMeta::load(dir.path()).unwrap(), meta);

        let jsonl = std::fs::read_to_string(dir.path().join(".codelore/notes.jsonl")).unwrap();
        let ids: Vec<&str> = jsonl.lines().map(|l| &l[7..8]).collect();
        assert_eq!(ids, ["a", "b"], "entries are written sorted by id");
        assert!(
            !jsonl.contains("rejected_inputs"),
            "empty fields are omitted"
        );
        assert!(dir.path().join(".codelore/registry.json").exists());
    }

    /// git maps a file over 32 KB to hash it for `git status`, and Windows
    /// refuses to cut a mapped file short (os error 1224). A save while
    /// another program holds such a view must still go through.
    #[cfg(windows)]
    #[test]
    fn saves_while_another_program_maps_the_files() {
        let dir = tempfile::tempdir().unwrap();
        let mut meta = VaultMeta::default();
        let e = entry("a", "01-Core/A.md", "src/a.rs");
        meta.notes.insert(e.id.clone(), e);
        meta.save(dir.path()).unwrap();
        let files = dir.path().join(".codelore");
        let views = ["manifest.json", "notes.jsonl", "registry.json"]
            .map(|name| mapped::View::new(&files.join(name)));

        meta.manifest.last_indexed_commit = Some("abc".into());
        meta.notes.get_mut("a").unwrap().tested = true;
        meta.save(dir.path()).unwrap();
        assert_eq!(VaultMeta::load(dir.path()).unwrap(), meta);
        drop(views);
        let names: Vec<_> = std::fs::read_dir(&files)
            .unwrap()
            .map(|f| f.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(names.len(), 3, "no draft is left behind: {names:?}");
    }

    /// A read-only view of a whole file, made the way git makes one.
    #[cfg(windows)]
    #[allow(unsafe_code)]
    mod mapped {
        use std::fs::File;
        use std::os::windows::io::AsRawHandle;
        use std::path::Path;
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Memory::{
            CreateFileMappingW, FILE_MAP_READ, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile,
            PAGE_READONLY, UnmapViewOfFile,
        };

        pub struct View {
            _file: File,
            address: MEMORY_MAPPED_VIEW_ADDRESS,
        }

        impl View {
            pub fn new(path: &Path) -> Self {
                let file = File::open(path).unwrap();
                // SAFETY: the handle is that of `file`, open for reading;
                // null attributes and a null name are allowed, and a size of
                // 0 maps the whole file.
                let mapping = unsafe {
                    CreateFileMappingW(
                        file.as_raw_handle(),
                        std::ptr::null(),
                        PAGE_READONLY,
                        0,
                        0,
                        std::ptr::null(),
                    )
                };
                assert!(!mapping.is_null(), "{}", std::io::Error::last_os_error());
                // SAFETY: `mapping` is the valid read-only mapping made above.
                let address = unsafe { MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, 0) };
                let error = std::io::Error::last_os_error();
                // SAFETY: `mapping` is valid and closed once; the view keeps
                // the section alive without it.
                unsafe { CloseHandle(mapping) };
                assert!(!address.Value.is_null(), "{error}");
                Self {
                    _file: file,
                    address,
                }
            }
        }

        impl Drop for View {
            fn drop(&mut self) {
                // SAFETY: `address` is the view mapped in `new`, unmapped
                // only here.
                unsafe { UnmapViewOfFile(self.address) };
            }
        }
    }

    #[test]
    fn missing_metadata_loads_as_empty() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(VaultMeta::load(dir.path()).unwrap(), VaultMeta::default());
    }

    #[test]
    fn looks_up_by_path_and_source() {
        let mut meta = VaultMeta::default();
        let e = entry("a", "01-Core/A.md", "src/a.rs");
        meta.notes.insert(e.id.clone(), e);
        assert_eq!(meta.by_path("01-Core/A.md").unwrap().id, "a");
        assert_eq!(meta.notes_for_source("src/a.rs").len(), 1);
        assert!(meta.notes_for_source("src/z.rs").is_empty());
        assert_eq!(meta.registry().unwrap().by_name("A").unwrap().id, "a");
    }

    #[test]
    fn body_hash_ignores_line_endings() {
        assert_eq!(body_hash("# T\r\n\r\nBody\r\n"), body_hash("# T\n\nBody\n"));
        assert_ne!(body_hash("# T\n\nBody\n"), body_hash("# T\n\nBody!\n"));
    }
}
