//! Taking what an agent wrote for a note, one check after another.

use std::ops::ControlFlow;
use std::path::Path;

use cl_core::{Error, Result, VAULT_DIR};
use cl_illustrate::Picture;
use cl_vault::lint::{Mode, Severity, lint};
use cl_vault::proposal::{self, Offer};
use cl_vault::{
    Explained, NoteEntry, NoteKind, Origin, Registry, Section, SourceRef, TESTS_SECTION, VaultMeta,
    body_hash,
};

use super::{
    MAX_READ, MAX_SECTION_WORDS, Outcome, Submission, Written, agent_sections, all_waiting,
    changed_since_sync, count, not_explainable, note_text, pictures_of, record, still_behind, tidy,
};
use crate::generate::file_hash;
use crate::opening;
use crate::query::find_entry;

fn words(text: &str) -> usize {
    text.split_whitespace()
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .count()
}

/// What is wrong with the text for one section, before it is woven in.
fn review_section(kind: NoteKind, written: &Written, issues: &mut Vec<String>) {
    let heading = &written.heading;
    if written.text.trim().is_empty() {
        issues.push(format!(
            "`{heading}`: the text is empty; leave a section out to keep it as it is"
        ));
        return;
    }
    let count = words(&written.text);
    if count > MAX_SECTION_WORDS {
        issues.push(format!(
            "`{heading}`: {count} words; at most {MAX_SECTION_WORDS}"
        ));
    }
    let mut in_fence = false;
    let mut fenced = false;
    for line in written.text.lines() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            fenced = true;
        } else if !in_fence && (line.starts_with("# ") || line.starts_with("## ")) {
            // It would end the section, or start one of the rules'.
            issues.push(format!(
                "`{heading}`: a section's text holds no `#` or `##` heading; use `###` or plain text"
            ));
            break;
        }
    }
    if in_fence {
        issues.push(format!("`{heading}`: a code block is not closed"));
    }
    if fenced && kind.fact_fences(heading) {
        issues.push(format!(
            "`{heading}`: the code blocks of this section are facts that CodeLore writes; send prose only"
        ));
    }
}

/// The name an agent gave itself, fit to be stored and shown.
pub(super) fn agent_name(model: Option<&str>) -> String {
    let name: String = model
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .take(80)
        .collect();
    let name = name.trim();
    if name.is_empty() {
        "a coding agent".to_string()
    } else {
        name.to_string()
    }
}

/// A submission and the note it is for, as the checks read them.
struct Review<'a> {
    root: &'a Path,
    entry: &'a NoteEntry,
    submission: &'a Submission,
    /// The sections of the note that an agent writes.
    owned: Vec<&'static str>,
}

/// Take what an agent wrote for the note at vault path or name
/// `path_or_name`: check it, weave it into the note, save its pictures and
/// record what it was written from. See [`Outcome`] for what can come of
/// it. The search index is the caller's to refresh after `Saved`.
pub fn submit(root: &Path, path_or_name: &str, submission: &Submission) -> Result<Outcome> {
    let vault = root.join(VAULT_DIR);
    let mut meta = VaultMeta::load_for_change(&vault)?;
    let entry = find_entry(&meta, path_or_name)?.clone();
    let kind = entry.kind;
    if !kind.explainable() {
        return Err(not_explainable(&entry));
    }
    let current = match check_base(root, &entry, submission)? {
        ControlFlow::Continue(current) => current,
        ControlFlow::Break(outcome) => return Ok(outcome),
    };

    let review = Review {
        root,
        entry: &entry,
        submission,
        owned: agent_sections(&entry),
    };
    let mut issues: Vec<String> = Vec::new();
    let agent = review.sections(&mut issues);
    let mut woven = cl_vault::weave(&current, &agent, kind);
    // The sentence under the title is the explanation's first, where no
    // author wrote one.
    let was: &[String] = entry.explained.as_ref().map_or(&[], |e| &e.sections);
    let mine: Vec<String> = was.iter().chain(&woven.written).cloned().collect();
    woven.text = opening::lead(&woven.text, &mine, opening::taken(&current, was));
    review.faults(&meta.registry()?, &current, &woven.text, &mut issues);

    // The pictures the note has after this: those sent, and those of the
    // sections that were not sent.
    let (_, sections) = cl_vault::note::split(&woven.text);
    let mut pictures = review.pictures(&agent, &sections, &mut issues);
    if !issues.is_empty() {
        return Ok(Outcome::Issues { issues });
    }
    // In the order of the note's sections, as the app shows them.
    pictures.sort_by_key(|p| sections.iter().position(|s| s.heading == p.section));
    let pictures_file = cl_illustrate::serialize_pictures(&pictures);

    let (explained, kept_sections) = review.explained(&agent, &woven);
    let model = agent_name(submission.model.as_deref());

    if entry.origin == Origin::Adopted || body_hash(&current) != entry.body_hash {
        let offer = Offer {
            explained,
            model: Some(model),
            pictures: pictures_file,
        };
        return review.file_proposal(&current, &woven.text, offer);
    }

    // What to put back when the record cannot be saved: a note whose file
    // changed and whose record did not would look edited by hand, and every
    // later write of it would wait for the owner as a proposal.
    let undo = Undo::take(&vault, &entry.path, &meta)?;
    let full = vault.join(&entry.path);
    std::fs::write(&full, &woven.text).map_err(|e| Error::io(&full, e))?;
    let saved = meta
        .notes
        .get_mut(&entry.id)
        .ok_or_else(|| Error::not_found(format!("note '{}'", entry.path)))?;
    if let Err(e) = record(root, saved, &woven.text, explained, model, &pictures_file) {
        undo.apply(&vault, &entry.path, &current);
        return Err(e);
    }
    let sections = saved
        .explained
        .as_ref()
        .map(|e| e.sections.clone())
        .unwrap_or_default();
    let behind = saved.behind.clone();
    // Only a section kept from before stands on files that may read
    // otherwise now: a section just written stands on files just hashed.
    let kept: Vec<String> = if behind.is_empty() {
        Vec::new()
    } else {
        kept_sections
    };
    let message = (!behind.is_empty()).then(|| still_behind(&behind, &kept));
    if let Err(e) = meta.save(&vault) {
        undo.apply(&vault, &entry.path, &current);
        return Err(e);
    }
    Ok(Outcome::Saved {
        path: entry.path,
        sections,
        pictures: pictures.len(),
        waiting: count(&all_waiting(&vault, &meta)),
        behind,
        kept,
        message,
    })
}

/// The state a submission changes, kept so that a submission whose record
/// cannot be saved puts it all back: the note's pictures and the record.
struct Undo {
    pictures: Option<String>,
    meta: VaultMeta,
}

impl Undo {
    fn take(vault: &Path, note_path: &str, meta: &VaultMeta) -> Result<Self> {
        let pictures = vault.join(cl_illustrate::file_for(note_path));
        let pictures = match std::fs::read_to_string(&pictures) {
            Ok(text) => Some(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(Error::io(&pictures, e)),
        };
        Ok(Self {
            pictures,
            meta: meta.clone(),
        })
    }

    /// Put the note, its pictures and the record back as they were. Each
    /// step is tried whatever the others do: the error the caller returns
    /// is the one that made the submission fail.
    fn apply(&self, vault: &Path, note_path: &str, note: &str) {
        let _ = std::fs::write(vault.join(note_path), note);
        let pictures = vault.join(cl_illustrate::file_for(note_path));
        let _ = match &self.pictures {
            Some(text) => std::fs::write(&pictures, text),
            None => std::fs::remove_file(&pictures),
        };
        let _ = self.meta.save(vault);
    }
}

/// The note as it is on disk, when the agent wrote from it and the code
/// under it has not changed since the last sync; else the answer to send.
fn check_base(
    root: &Path,
    entry: &NoteEntry,
    submission: &Submission,
) -> Result<ControlFlow<Outcome, String>> {
    let vault = root.join(VAULT_DIR);
    let Some(current) = note_text(&vault, entry)? else {
        return Ok(ControlFlow::Break(Outcome::SyncFirst {
            message: format!(
                "the file of '{}' is gone; a sync writes it again",
                entry.path
            ),
        }));
    };
    if submission.base != body_hash(&current) {
        return Ok(ControlFlow::Break(Outcome::Changed {
            message: format!(
                "'{}' changed since you read its brief; read the brief again and write from it",
                entry.path
            ),
        }));
    }
    let stale = changed_since_sync(root, entry);
    if !stale.is_empty() {
        return Ok(ControlFlow::Break(Outcome::SyncFirst {
            message: format!(
                "the code under '{}' changed since the last sync ({}), so the facts of the note are old; sync, then read the brief again",
                entry.path,
                stale.join(", ")
            ),
        }));
    }
    Ok(ControlFlow::Continue(current))
}

impl Review<'_> {
    /// The sections the agent sent, checked one by one; what is wrong with
    /// them goes to `issues`.
    fn sections(&self, issues: &mut Vec<String>) -> Vec<Section> {
        let (entry, submission, owned) = (self.entry, self.submission, &self.owned);
        let kind = entry.kind;
        if submission.sections.is_empty() {
            issues.push(format!(
                "no section was sent; write at least one of: {}",
                owned.join(", ")
            ));
        }
        let mut agent: Vec<Section> = Vec::new();
        for written in &submission.sections {
            let heading = written.heading.trim();
            // The section about tests, of a kind that has one, in a note no test
            // reaches. Any other heading that is not the note's gets the general
            // answer below.
            if heading == TESTS_SECTION
                && kind.agent_sections().contains(&TESTS_SECTION)
                && !entry.tested
            {
                issues.push(format!(
                    "`{heading}` is not a section of this note: no test reaches its code"
                ));
                continue;
            }
            if !owned.contains(&heading) {
                issues.push(format!(
                    "`{heading}` is not a section an agent writes in this kind of note; yours are: {}",
                    owned.join(", ")
                ));
                continue;
            }
            if agent.iter().any(|s| s.heading == heading) {
                issues.push(format!("`{heading}` was sent twice"));
                continue;
            }
            review_section(kind, written, issues);
            agent.push(Section {
                heading: heading.to_string(),
                body: written.text.trim().to_string(),
            });
        }
        agent
    }

    /// The note with the agent's text must pass the check every note CodeLore
    /// writes passes. A fault the note had before is not the agent's: its
    /// owner may have written it, and the agent cannot mend it.
    fn faults(&self, registry: &Registry, current: &str, woven: &str, issues: &mut Vec<String>) {
        let entry = self.entry;
        let faults = |text: &str| -> Vec<(&'static str, String)> {
            lint(text, &entry.path, entry.kind, registry, Mode::Strict)
                .into_iter()
                .filter(|issue| issue.severity == Severity::Error)
                .map(|issue| (issue.rule, issue.message))
                .collect()
        };
        // A fault is the same one wherever its line moved to.
        let unplaced = |message: &str| -> String {
            message
                .strip_prefix("line ")
                .and_then(|rest| rest.split_once(": "))
                .map_or(message, |(_, what)| what)
                .to_string()
        };
        let mut before: Vec<(&'static str, String)> = faults(current)
            .into_iter()
            .map(|(rule, message)| (rule, unplaced(&message)))
            .collect();
        for (rule, message) in faults(woven) {
            let key = (rule, unplaced(&message));
            match before.iter().position(|known| *known == key) {
                Some(index) => {
                    before.swap_remove(index);
                }
                None => issues.push(format!("[{rule}] {}", key.1)),
            }
        }
    }

    /// The pictures the note has after this: those sent, and those of the
    /// sections that were not sent. `sections` are those of the woven note.
    fn pictures(
        &self,
        agent: &[Section],
        sections: &[Section],
        issues: &mut Vec<String>,
    ) -> Vec<Picture> {
        let owned = &self.owned;
        let mut pictures: Vec<Picture> = Vec::new();
        for picture in &self.submission.pictures {
            let section = picture.section.trim();
            if !owned.contains(&section) || !sections.iter().any(|s| s.heading == section) {
                issues.push(format!(
                    "a picture names the section `{section}`; it must stand in a section of yours that the note has"
                ));
                continue;
            }
            if pictures.iter().any(|p| p.section == section) {
                issues.push(format!(
                    "two pictures for `{section}`; a section has at most one"
                ));
                continue;
            }
            for issue in cl_illustrate::review(&picture.source) {
                issues.push(format!("picture for `{section}`: {issue}"));
            }
            pictures.push(Picture {
                section: section.to_string(),
                source: format!("{}\n", picture.source.trim()),
            });
        }
        let vault = self.root.join(VAULT_DIR);
        for old in pictures_of(&vault, self.entry) {
            let resent = agent.iter().any(|s| s.heading == old.section)
                || pictures.iter().any(|p| p.section == old.section);
            if !resent && sections.iter().any(|s| s.heading == old.section) {
                pictures.push(old);
            }
        }
        if pictures.len() > cl_illustrate::MAX_PICTURES {
            issues.push(format!(
                "the note would have {} pictures; at most {}",
                pictures.len(),
                cl_illustrate::MAX_PICTURES
            ));
        }
        pictures
    }

    /// What the explanation was written from, and the sections kept from
    /// before: the note's sources and the files the agent says it read,
    /// each as it reads now.
    fn explained(&self, agent: &[Section], woven: &cl_vault::Woven) -> (Explained, Vec<String>) {
        let (root, entry, owned) = (self.root, self.entry, &self.owned);
        let mut sources: Vec<SourceRef> = entry.sources.clone();
        // Files named as read that are gone: the writer checked the kept
        // sections against the code without them.
        let mut gone_read: Vec<String> = Vec::new();
        for path in self.submission.read.iter().map(|p| tidy(p)).take(MAX_READ) {
            if sources.iter().any(|s| s.path == path) {
                continue;
            }
            match file_hash(root, &path) {
                Some(hash) => sources.push(SourceRef {
                    path,
                    symbols: Vec::new(),
                    hash,
                }),
                None => gone_read.push(path),
            }
        }
        // The sections that hold an agent's text: those of before that the
        // kind still has, and those of now.
        let before: &[String] = entry
            .explained
            .as_ref()
            .map(|e| e.sections.as_slice())
            .unwrap_or(&[]);
        // A section that is kept was written from what its writer read then.
        // Those files stay in the record, as they read then: one that changed
        // since leaves the note behind at the next sync.
        // Only a section the writer can send now counts: one the note no longer
        // has a place for (the tests, once no test reaches the code) is not kept.
        let kept_sections: Vec<String> = before
            .iter()
            .filter(|h| owned.contains(&h.as_str()) && !agent.iter().any(|s| s.heading == **h))
            .cloned()
            .collect();
        if !kept_sections.is_empty()
            && let Some(earlier) = &entry.explained
        {
            for source in &earlier.sources {
                if !sources.iter().any(|s| s.path == source.path)
                    && !gone_read.contains(&source.path)
                {
                    sources.push(source.clone());
                }
            }
        }
        let explained = Explained {
            sections: entry
                .kind
                .agent_sections()
                .iter()
                .filter(|h| owned.contains(*h))
                .filter(|h| before.iter().any(|b| b == *h) || woven.written.iter().any(|w| w == *h))
                .map(|h| h.to_string())
                .collect(),
            sources,
            commit: crate::git::head_commit(root),
        };
        (explained, kept_sections)
    }

    /// File what the agent wrote for a note its owner edited, as a proposal
    /// for the owner to review.
    fn file_proposal(&self, current: &str, woven: &str, offer: Offer) -> Result<Outcome> {
        let entry = self.entry;
        let vault = self.root.join(VAULT_DIR);
        let model = offer.model.clone().unwrap_or_default();
        let filed = proposal::create_agent(
            &vault,
            &entry.id,
            &entry.path,
            current,
            woven,
            &format!("{model} explained this note"),
            offer,
        )?;
        Ok(Outcome::Proposed {
            path: entry.path.clone(),
            proposal: filed.id,
            message: format!(
                "'{}' was edited by its owner, so it was not written; your text waits in the review queue for the owner to approve",
                entry.path
            ),
            approved: false,
        })
    }
}
