//! Explanations: what a coding agent writes into a note, and how.
//!
//! Rules write every note from the code. They state facts and cannot say
//! what a thing is for. A coding agent can: it reads the code. This module
//! is its way in, and the only one:
//!
//! - [`queue`] lists the notes that wait for an explanation.
//! - [`brief`] gives the agent one note: its text, which sections are the
//!   agent's, the files to read, and the limits.
//! - [`submit`] takes the agent's sections and pictures. It checks them and
//!   weaves them into the note. The agent never sends a whole note, so it
//!   cannot change a fact.
//!
//! A note its owner edited is never written: what the agent sends for it
//! is filed as a proposal for the owner to review.

use std::collections::HashMap;
use std::path::Path;

use cl_core::{Error, Result, VAULT_DIR};
use cl_illustrate::Picture;
use cl_vault::proposal::{self, ProposalKind};
use cl_vault::{Explained, NoteEntry, NoteKind, Origin, TESTS_SECTION, VaultMeta, body_hash};
use serde::{Deserialize, Serialize};

use crate::generate::{CHANGED, GONE, changed_sources, file_hash, hash_holds};
use crate::query::{find_entry, title_of};

mod submit;

pub(crate) use submit::agent_name;
pub use submit::submit;

/// Notes a queue lists when the caller names no number.
pub const DEFAULT_LIMIT: usize = 5;
/// Notes a queue lists at most. An agent writes a note at a time, and each
/// costs its user's allowance.
pub const MAX_LIMIT: usize = 20;
/// Words an agent's text for one section holds at most.
pub const MAX_SECTION_WORDS: usize = 300;
/// Files beside the note's sources that a submission may name as read.
pub const MAX_READ: usize = 40;

/// How many notes wait for an agent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counts {
    /// Explained, and a file the explanation was written from changed.
    pub behind: usize,
    /// Written by rules; no agent has explained them yet.
    pub unexplained: usize,
    /// Explained and up to date, but a section the agent writes was added
    /// since and is still empty.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub incomplete: usize,
}

impl Counts {
    pub fn total(self) -> usize {
        self.behind + self.unexplained + self.incomplete
    }
}

/// Why a note waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// Its explanation may be behind the code. These come first: a wrong
    /// explanation is worse than none.
    Behind,
    /// No agent has explained it.
    Unexplained,
    /// It is explained and up to date, but a section its agent writes was
    /// added since and is still empty. These come last: what the note has
    /// is right.
    Incomplete,
}

/// One note of the queue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waiting {
    pub path: String,
    pub title: String,
    pub kind: NoteKind,
    pub why: Why,
    /// For a note that is behind: what changed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub behind: Vec<String>,
    /// The files the note is about.
    pub sources: Vec<String>,
    /// Another agent holds the note.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub claimed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Queue {
    /// The first notes to write, at most the limit asked for.
    pub notes: Vec<Waiting>,
    /// How many notes fit what was asked for, listed or not.
    pub matching: usize,
    /// How many notes that fit were left out because another agent holds
    /// them.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub claimed: usize,
    /// How many notes wait in the whole vault.
    pub waiting: Counts,
}

pub(crate) fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// Which waiting notes a queue lists.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scope {
    /// Only notes in this folder of the vault, such as `01-Core/engine`.
    pub folder: Option<String>,
    /// Only notes about one of these repository files.
    pub files: Vec<String>,
    /// How many to list; [`DEFAULT_LIMIT`] when left out.
    pub limit: Option<usize>,
    /// Vault paths of notes another agent holds; the queue leaves them out.
    pub claimed: Vec<String>,
}

/// A repository or vault path as the manifest writes it.
fn tidy(path: &str) -> String {
    path.trim()
        .replace('\\', "/")
        .trim_start_matches("./")
        .trim_matches('/')
        .to_string()
}

/// Whether the note is as CodeLore last wrote it: nobody edited it.
fn untouched(vault: &Path, entry: &NoteEntry) -> bool {
    entry.origin == Origin::Generated
        && std::fs::read_to_string(vault.join(&entry.path))
            .is_ok_and(|text| body_hash(&text) == entry.body_hash)
}

/// Why the note waits for an agent, if it does. A note its owner edited
/// does not: what an agent wrote for it would only be a proposal, again at
/// every run. A sync counts by this rule too, so that its report and the
/// queue agree.
pub(crate) fn waits(vault: &Path, entry: &NoteEntry) -> Option<Why> {
    // A note kept after its subject went has nothing left to explain.
    if !entry.kind.explainable() || entry.gone.is_some() {
        return None;
    }
    let why = match &entry.explained {
        Some(explained) if entry.behind.is_empty() => {
            if !lacks_tests_section(entry, &explained.sections) {
                return None;
            }
            Why::Incomplete
        }
        Some(_) => Why::Behind,
        None => Why::Unexplained,
    };
    untouched(vault, entry).then_some(why)
}

/// The agent's sections of a note: those of its kind, less the one about
/// tests when no test reaches the note's code.
fn agent_sections(entry: &NoteEntry) -> Vec<&'static str> {
    entry
        .kind
        .agent_sections()
        .iter()
        .copied()
        .filter(|h| entry.tested || *h != TESTS_SECTION)
        .collect()
}

/// Whether a note a test reaches has an explanation without the section
/// about its tests. `written` holds the sections an agent wrote.
fn lacks_tests_section(entry: &NoteEntry, written: &[String]) -> bool {
    agent_sections(entry).contains(&TESTS_SECTION) && !written.iter().any(|h| h == TESTS_SECTION)
}

fn count(waiting: &[(Why, &NoteEntry)]) -> Counts {
    let of = |reason: Why| waiting.iter().filter(|(why, _)| *why == reason).count();
    Counts {
        behind: of(Why::Behind),
        unexplained: of(Why::Unexplained),
        incomplete: of(Why::Incomplete),
    }
}

/// Every waiting note: those behind first, then those never explained, then
/// the incomplete; each by path.
fn all_waiting<'a>(vault: &Path, meta: &'a VaultMeta) -> Vec<(Why, &'a NoteEntry)> {
    let mut waiting: Vec<(Why, &NoteEntry)> = meta
        .notes
        .values()
        .filter_map(|entry| Some((waits(vault, entry)?, entry)))
        .collect();
    waiting.sort_by(|a, b| (a.0, &a.1.path).cmp(&(b.0, &b.1.path)));
    waiting
}

/// How many notes of the repository at `root` wait for an agent.
pub fn waiting_counts(root: &Path) -> Result<Counts> {
    let vault = root.join(VAULT_DIR);
    let meta = VaultMeta::load(&vault)?;
    Ok(count(&all_waiting(&vault, &meta)))
}

fn row(why: Why, entry: &NoteEntry) -> Waiting {
    Waiting {
        path: entry.path.clone(),
        title: title_of(entry),
        kind: entry.kind,
        why,
        behind: entry.behind.clone(),
        sources: entry.sources.iter().map(|s| s.path.clone()).collect(),
        claimed: false,
    }
}

/// Every waiting note that fits the folder and file filters of `scope`, in
/// queue order, and how many wait in the whole vault.
fn fits_all(root: &Path, scope: &Scope) -> Result<(Vec<Waiting>, Counts)> {
    let vault = root.join(VAULT_DIR);
    let meta = VaultMeta::load(&vault)?;
    let waiting = all_waiting(&vault, &meta);
    let counts = count(&waiting);
    let folder = scope.folder.as_deref().map(tidy).filter(|f| !f.is_empty());
    let files: Vec<String> = scope.files.iter().map(|f| tidy(f)).collect();
    let fits = |entry: &NoteEntry| {
        let in_folder = folder.as_deref().is_none_or(|folder| {
            entry
                .path
                .to_lowercase()
                .starts_with(&format!("{}/", folder.to_lowercase()))
        });
        let about = files.is_empty()
            || entry
                .sources
                .iter()
                .chain(entry.explained.iter().flat_map(|e| e.sources.iter()))
                .any(|source| files.contains(&source.path));
        in_folder && about
    };
    let matching = waiting
        .iter()
        .filter(|(_, entry)| fits(entry))
        .map(|(why, entry)| row(*why, entry))
        .collect();
    Ok((matching, counts))
}

/// The notes that wait for an agent, as far as `scope` asks. Notes another
/// agent holds are left out before the limit applies.
pub fn queue(root: &Path, scope: &Scope) -> Result<Queue> {
    let (matching, waiting) = fits_all(root, scope)?;
    let total = matching.len();
    let limit = scope.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let (held, free): (Vec<Waiting>, Vec<Waiting>) = matching
        .into_iter()
        .partition(|note| scope.claimed.contains(&note.path));
    Ok(Queue {
        notes: free.into_iter().take(limit).collect(),
        matching: total,
        claimed: held.len(),
        waiting,
    })
}

/// Every waiting note, with no limit and no filter, in queue order. Notes
/// in `claimed` are marked.
pub fn every(root: &Path, claimed: &[String]) -> Result<Queue> {
    let (mut notes, waiting) = fits_all(root, &Scope::default())?;
    for note in &mut notes {
        note.claimed = claimed.contains(&note.path);
    }
    Ok(Queue {
        matching: notes.len(),
        claimed: notes.iter().filter(|n| n.claimed).count(),
        notes,
        waiting,
    })
}

/// One of the agent's sections of a note, in a [`Brief`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Yours {
    pub heading: String,
    /// What the section holds now; empty when the note has none. In a
    /// section whose code blocks are facts, the prose alone.
    pub text: String,
    /// `agent`, `rules`, or `nobody` for a section the note lacks.
    pub written_by: String,
    /// The section's code blocks are facts that rules write: send prose,
    /// and no code block.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub prose_only: bool,
}

/// A file a note is about, in a [`Brief`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BriefSource {
    pub path: String,
    /// It reads otherwise than when the note was last explained.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub changed: bool,
}

/// What a submission must stay within.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
    /// Words of the text for one section, at most.
    pub section_words: usize,
    /// The limits of pictures, in words.
    pub pictures: String,
    /// The components a picture is made of, one signature a line.
    pub components: String,
}

/// All an agent needs to explain one note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Brief {
    pub path: String,
    pub title: String,
    pub kind: NoteKind,
    /// The note as it is.
    pub text: String,
    /// Names this version of the note. A submission sends it back, so that
    /// one written against an older version is not woven into a newer.
    pub base: String,
    /// The sections an agent writes in this note, in their order: those of
    /// its kind, less the one about tests when no test reaches its code.
    pub yours: Vec<Yours>,
    /// The sections rules write. They are facts; a submission cannot
    /// change them.
    pub rules: Vec<String>,
    /// The files to read before writing.
    pub sources: Vec<BriefSource>,
    /// Why the explanation may be behind, when it is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub behind: Vec<String>,
    /// What to do about a file that changed, in a sentence; present when a
    /// source reads otherwise than when the note was explained.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_clear: Option<String>,
    /// The note's pictures now.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<Picture>,
    /// Who explained the note, if anyone did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explained_by: Option<String>,
    /// Its owner edited the note: a submission becomes a proposal for the
    /// owner to review, and the note stays as it is.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub edited_by_hand: bool,
    /// The code under the note changed since the last sync, so its facts
    /// are old: sync before writing, or the submission is refused.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sync_first: bool,
    pub limits: Limits,
}

fn note_text(vault: &Path, entry: &NoteEntry) -> Result<Option<String>> {
    let full = vault.join(&entry.path);
    match std::fs::read_to_string(&full) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::io(full, e)),
    }
}

/// The note's sources that read otherwise than at the last sync. A file
/// too large to hash has no hash on record: it counts only once it is gone.
fn changed_since_sync(root: &Path, entry: &NoteEntry) -> Vec<String> {
    entry
        .sources
        .iter()
        .filter(|s| {
            if s.hash.is_empty() {
                file_hash(root, &s.path).is_none()
            } else {
                !hash_holds(root, &s.path, &s.hash)
            }
        })
        .map(|s| s.path.clone())
        .collect()
}

fn pictures_of(vault: &Path, entry: &NoteEntry) -> Vec<Picture> {
    std::fs::read_to_string(vault.join(cl_illustrate::file_for(&entry.path)))
        .map(|file| cl_illustrate::parse_pictures(&file))
        .unwrap_or_default()
}

fn not_explainable(entry: &NoteEntry) -> Error {
    Error::invalid(format!(
        "'{}' is a note no agent explains: only notes about a module, a type, an integration, a flow, a pattern or operations are",
        entry.path
    ))
}

/// What an agent needs to explain the note at vault path or name
/// `path_or_name`.
pub fn brief(root: &Path, path_or_name: &str) -> Result<Brief> {
    let vault = root.join(VAULT_DIR);
    let meta = VaultMeta::load(&vault)?;
    let entry = find_entry(&meta, path_or_name)?;
    if !entry.kind.explainable() {
        return Err(not_explainable(entry));
    }
    let text = note_text(&vault, entry)?
        .ok_or_else(|| Error::not_found(format!("the file of note '{}'", entry.path)))?;
    let (_, sections) = cl_vault::note::split(&text);
    let by_agent: &[String] = entry
        .explained
        .as_ref()
        .map(|e| e.sections.as_slice())
        .unwrap_or(&[]);
    let yours = agent_sections(entry)
        .into_iter()
        .map(|heading| {
            let prose_only = entry.kind.fact_fences(heading);
            let body = sections
                .iter()
                .find(|s| s.heading == *heading)
                .map(|s| s.body.as_str());
            // Read through `extract`, which leaves the rules' code blocks
            // out of a section that holds both.
            let own = cl_vault::extract(&text, entry.kind, &[heading.to_string()]);
            Yours {
                heading: heading.to_string(),
                text: own.first().map(|s| s.body.clone()).unwrap_or_default(),
                written_by: match body {
                    None => "nobody",
                    Some(_) if by_agent.iter().any(|h| h == heading) => "agent",
                    Some(_) => "rules",
                }
                .to_string(),
                prose_only,
            }
        })
        .collect();
    let explained_from = entry.explained.as_ref().map(|e| e.sources.as_slice());
    let mut sources: Vec<BriefSource> = Vec::new();
    for source in entry
        .sources
        .iter()
        .chain(explained_from.unwrap_or(&[]).iter())
    {
        if sources.iter().any(|s| s.path == source.path) {
            continue;
        }
        // Against the hash the explanation was written from, if there is
        // one; a note never explained has nothing that could be behind.
        let then = explained_from
            .and_then(|all| all.iter().find(|s| s.path == source.path))
            .map(|s| s.hash.as_str());
        sources.push(BriefSource {
            path: source.path.clone(),
            changed: then
                .is_some_and(|then| !then.is_empty() && !hash_holds(root, &source.path, then)),
        });
    }
    let changed: Vec<&str> = sources
        .iter()
        .filter(|s| s.changed)
        .map(|s| s.path.as_str())
        .collect();
    let to_clear = (!changed.is_empty()).then(|| how_to_clear(&changed));
    Ok(Brief {
        path: entry.path.clone(),
        title: title_of(entry),
        kind: entry.kind,
        base: body_hash(&text),
        yours,
        rules: entry
            .kind
            .sections()
            .iter()
            .filter(|h| !entry.kind.agent_sections().contains(h))
            .map(|h| h.to_string())
            .collect(),
        sources,
        behind: entry.behind.clone(),
        to_clear,
        pictures: pictures_of(&vault, entry),
        explained_by: entry.explained.as_ref().and(entry.model.clone()),
        edited_by_hand: entry.origin == Origin::Adopted || body_hash(&text) != entry.body_hash,
        sync_first: !changed_since_sync(root, entry).is_empty(),
        limits: Limits {
            section_words: MAX_SECTION_WORDS,
            pictures: cl_illustrate::limits(),
            components: cl_illustrate::library().signatures(),
        },
        text,
    })
}

/// The text an agent wrote for one section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Written {
    pub heading: String,
    pub text: String,
}

/// What an agent sends for one note.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Submission {
    /// The `base` of the brief the agent wrote from.
    pub base: String,
    /// The sections it wrote. One it leaves out stays as it is.
    #[serde(default)]
    pub sections: Vec<Written>,
    /// At most one picture for a section. A section sent without one loses
    /// the picture it had, which explained the old text; the pictures of
    /// sections that are not sent stay.
    #[serde(default)]
    pub pictures: Vec<Picture>,
    /// Repository files it read beside the note's sources. A later change
    /// to one of them marks the explanation behind.
    #[serde(default)]
    pub read: Vec<String>,
    /// The agent, as it names itself.
    #[serde(default)]
    pub model: Option<String>,
}

/// What became of a submission. Each is an answer, not an error: an agent
/// acts on every one of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Outcome {
    /// The note is written.
    Saved {
        path: String,
        /// The sections of the note that hold an agent's text now.
        sections: Vec<String>,
        /// How many pictures the note has now.
        pictures: usize,
        /// How many notes still wait.
        waiting: Counts,
        /// Why the note still waits, when the sections kept from before
        /// stand on files that read otherwise now: one line each.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        behind: Vec<String>,
        /// The sections kept from before, when the note is behind.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        kept: Vec<String>,
        /// What to do about it, in a sentence, when the note is behind.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
    /// Nothing was written. Fix what each line names and send again.
    Issues { issues: Vec<String> },
    /// The note changed since the brief. Read the brief again.
    Changed { message: String },
    /// The code under the note changed since the last sync. Sync, then
    /// read the brief again.
    SyncFirst { message: String },
    /// Its owner edited the note, so it was not written: the submission
    /// waits in the review queue.
    Proposed {
        path: String,
        proposal: String,
        message: String,
        /// True when the backend approved the proposal at once, because the
        /// user turned on approve everything: the note holds the text now.
        /// The backend sets it after the submission; `submit` never does.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        approved: bool,
    },
}

/// The files that the lines of [`NoteEntry::behind`] say read otherwise.
fn changed_files(behind: &[String]) -> Vec<&str> {
    behind
        .iter()
        .filter_map(|line| line.strip_suffix(CHANGED))
        .collect()
}

/// The files that the lines of [`NoteEntry::behind`] say are gone.
fn gone_files(behind: &[String]) -> Vec<&str> {
    behind
        .iter()
        .filter_map(|line| line.strip_suffix(GONE))
        .collect()
}

/// `a`, `b` and `c` as one list of names in code style.
fn named(items: &[&str]) -> String {
    items
        .iter()
        .map(|item| format!("`{item}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// What a writer reads when a submission leaves the note behind: which
/// files changed, which sections were kept from before, and the two ways to
/// clear it.
fn still_behind(behind: &[String], kept: &[String]) -> String {
    let changed = changed_files(behind);
    let gone = gone_files(behind);
    let kept: Vec<&str> = kept.iter().map(String::as_str).collect();
    let mut what: Vec<String> = Vec::new();
    if !changed.is_empty() {
        what.push(format!("{} changed", named(&changed)));
    }
    if !gone.is_empty() {
        what.push(format!("{} is gone", named(&gone)));
    }
    let mut text = format!(
        "The note still waits: {} since the sections kept from before ({}) were written.",
        what.join(" and "),
        named(&kept)
    );
    if changed.len() + gone.len() > MAX_READ {
        text.push_str(&format!(
            " That is more files than one submit can name in `read` ({MAX_READ}). Get the brief again, read the files, check the kept sections against the code as it is, and send the kept sections again."
        ));
    } else {
        let files = if gone.is_empty() {
            "those files"
        } else if changed.is_empty() {
            "the gone files"
        } else {
            "those files, the gone ones too,"
        };
        text.push_str(&format!(
            " Get the brief again, read the changed files, and check the kept sections against the code as it is. Then either send the kept sections again, or, when they still hold, send the submit again with the new base and {files} named in `read`."
        ));
    }
    text
}

/// What a writer reads in the brief of a note that is behind.
fn how_to_clear(files: &[&str]) -> String {
    let mut text = format!(
        "Read each changed file ({}), check every section that is yours, send the corrected ones, and name every changed file you read in `read`, so that the sections you leave as they are stay valid.",
        named(files)
    );
    if files.len() > MAX_READ {
        text.push_str(&format!(
            " One submit names at most {MAX_READ} files: send every section that is yours again to clear them all."
        ));
    }
    text
}

/// Record on `entry` that an agent explained the note, and keep its
/// pictures beside it. `text` is the note as it now is on disk.
///
/// The note is behind at once when a file its kept sections were written
/// from reads otherwise now, by the rule a sync uses.
fn record(
    root: &Path,
    entry: &mut NoteEntry,
    text: &str,
    mut explained: Explained,
    model: String,
    pictures_file: &str,
) -> Result<()> {
    let vault = root.join(VAULT_DIR);
    let relative = cl_illustrate::file_for(&entry.path);
    let full = vault.join(&relative);
    if pictures_file.trim().is_empty() {
        match std::fs::remove_file(&full) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(Error::io(&full, e)),
        }
        entry.illustration = None;
    } else {
        std::fs::write(&full, pictures_file).map_err(|e| Error::io(&full, e))?;
        entry.illustration = Some(relative);
    }
    entry.body_hash = body_hash(text);
    entry.behind = changed_sources(root, &mut explained.sources, &HashMap::new());
    entry.explained = Some(explained);
    entry.model = Some(model);
    Ok(())
}

/// Approve the pending proposal `id`: write the note, and for an agent's
/// proposal its pictures and the record of who explained it.
///
/// After a sync's proposal the note counts as reviewed for that input, so
/// the same change is not proposed again. After an agent's proposal the
/// note stays its owner's: it was edited by hand and nothing overwrites
/// it, so the next change of its facts is a proposal again.
pub fn approve(root: &Path, id: &str) -> Result<proposal::Proposal> {
    approve_keeping(root, id, &[])
}

/// [`approve`], for a retire proposal with some of its notes left out:
/// `keep` holds the vault paths of the notes that stay, as history. The
/// others are deleted where git holds them ([`crate::gone`]). Any other
/// proposal is about one note and takes no `keep`.
pub fn approve_keeping(root: &Path, id: &str, keep: &[String]) -> Result<proposal::Proposal> {
    approve_keeping_by(root, id, keep, None)
}

/// [`approve_keeping`], recording who decided when it was not a person
/// ([`proposal::Proposal::decided_by`]), for instance `approve everything`.
pub fn approve_keeping_by(
    root: &Path,
    id: &str,
    keep: &[String],
    by: Option<&str>,
) -> Result<proposal::Proposal> {
    let vault = root.join(VAULT_DIR);
    if proposal::get(&vault, id)?.kind == ProposalKind::Retire {
        return crate::gone::retire(root, id, keep, by);
    }
    if !keep.is_empty() {
        return Err(Error::invalid(format!(
            "proposal {id} is about one note; only a retire proposal leaves notes out"
        )));
    }
    // Read before the approval, which may be refused. The metadata too: a
    // wiki this version cannot write back is refused before the note is.
    let pictures = proposal::pictures_text(&vault, id)?;
    let mut meta = VaultMeta::load_for_change(&vault)?;
    let done = proposal::approve_by(&vault, id, by)?;
    let Some(entry) = meta.notes.get_mut(&done.note_id) else {
        return Ok(done);
    };
    match (done.kind, &done.explained) {
        (ProposalKind::Agent, Some(explained)) => {
            // The owner's hand stays on the note: the hash on record is
            // not the new text's.
            let owner_hash = entry.body_hash.clone();
            let text = proposal::proposed_text(&vault, id)?;
            let model = agent_name(done.model.as_deref());
            record(root, entry, &text, explained.clone(), model, &pictures)?;
            entry.body_hash = owner_hash;
        }
        _ => entry.input_hash = done.input_hash.clone(),
    }
    meta.save(&vault)?;
    Ok(done)
}

/// Reject the pending proposal `id`. A sync's input is recorded, so the
/// same change is not proposed again. An agent's text is dropped, and an
/// agent may offer another.
pub fn reject(root: &Path, id: &str) -> Result<proposal::Proposal> {
    reject_by(root, id, None)
}

/// [`reject`], recording who decided when it was not a person.
pub fn reject_by(root: &Path, id: &str, by: Option<&str>) -> Result<proposal::Proposal> {
    let vault = root.join(VAULT_DIR);
    // The notes of a rejected retire proposal stay, as history.
    if proposal::get(&vault, id)?.kind == ProposalKind::Retire {
        return crate::gone::keep_all(root, id, by);
    }
    // Loaded first, so a wiki this version cannot write back is refused
    // before the proposal is marked.
    let mut meta = VaultMeta::load_for_change(&vault)?;
    let done = proposal::reject_by(&vault, id, by)?;
    if done.kind == ProposalKind::Sync
        && let Some(entry) = meta.notes.get_mut(&done.note_id)
    {
        entry.rejected_inputs.push(done.input_hash.clone());
        meta.save(&vault)?;
    }
    Ok(done)
}

/// What a batch does with each proposal it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Approve,
    Reject,
}

/// The outcome for one proposal of a batch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Decided {
    pub id: String,
    pub ok: bool,
    /// Vault-relative path of the note, when the decision went through.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note_path: Option<String>,
    /// Why the decision did not go through.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Apply `decision` to each of the proposals `ids`, in order. A proposal
/// that is missing, superseded or already decided is reported and the rest
/// still run. The caller holds the repository's write lock for the whole
/// batch, and indexes the notes once afterwards when an approval went
/// through.
pub fn decide_all(root: &Path, decision: Decision, ids: &[String]) -> Vec<Decided> {
    decide_all_by(root, decision, ids, None)
}

/// [`decide_all`], recording who decided when it was not a person.
pub fn decide_all_by(
    root: &Path,
    decision: Decision,
    ids: &[String],
    by: Option<&str>,
) -> Vec<Decided> {
    ids.iter()
        .map(|id| {
            let done = match decision {
                Decision::Approve => approve_keeping_by(root, id, &[], by),
                Decision::Reject => reject_by(root, id, by),
            };
            match done {
                Ok(done) => Decided {
                    id: id.clone(),
                    ok: true,
                    note_path: Some(done.note_path),
                    error: None,
                },
                Err(e) => Decided {
                    id: id.clone(),
                    ok: false,
                    note_path: None,
                    error: Some(e.to_string()),
                },
            }
        })
        .collect()
}

/// Approve every proposal of the repository at `root` that waits, retire
/// proposals included with all their notes (none is left out), and record
/// `by` as who decided. The proposals are taken in the order of
/// [`proposal::pending_ids`]; one that cannot be approved is reported and
/// the rest still run. When the queue cannot be read, the one result is a
/// failure with an empty id.
///
/// The caller holds the repository's write lock for the whole batch, and
/// indexes the notes once afterwards when an approval went through.
pub fn approve_waiting(root: &Path, by: &str) -> Vec<Decided> {
    match proposal::pending_ids(&root.join(VAULT_DIR)) {
        Ok(ids) => decide_all_by(root, Decision::Approve, &ids, Some(by)),
        Err(e) => vec![Decided {
            id: String::new(),
            ok: false,
            note_path: None,
            error: Some(e.to_string()),
        }],
    }
}

/// Record that a reviewer looked at the pending proposal `id` of the
/// repository at `root` and left it for a person ([`proposal::hold`]).
pub fn hold(root: &Path, id: &str, held: proposal::Held) -> Result<proposal::Proposal> {
    proposal::hold(&root.join(VAULT_DIR), id, held)
}
