//! The write step of a run: what each planned note becomes on disk.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use cl_core::{Error, Result, sha256_hex};
use cl_vault::lifecycle::{self, Action, NoteState};
use cl_vault::{NoteEntry, NoteKind, Origin, Registry, SourceRef, VaultMeta, body_hash, proposal};

use super::adopt::read_optional;
use super::sync::Run;
use super::{CARRIED, MOVED, TEMPLATE_VERSION, changed_sources, write_note};
use crate::explanations;
use crate::gone;
use crate::opening;
use crate::plan::{Plan, Planned};
use crate::render::RenderCtx;

/// Which links of a note lead to a note once this run is over.
pub(super) struct Links<'a> {
    pub(super) registry: &'a Registry,
    /// Ids of the notes this run removes.
    pub(super) leaving: &'a HashSet<String>,
    /// The targets found dead since they were last taken, each once.
    pub(super) dead: std::cell::RefCell<Vec<String>>,
    /// The new name of each note this run renamed, by its old name and its
    /// old path without `.md`, both lowercased.
    pub(super) renamed: &'a HashMap<String, String>,
    /// Whether a link was pointed at a new name since this was last taken.
    pub(super) relinked: std::cell::Cell<bool>,
}

impl Links<'_> {
    fn alive(&self, target: &str, from_path: &str) -> bool {
        let alive = self
            .registry
            .resolve(target, from_path)
            .is_some_and(|entry| !self.leaving.contains(&entry.id));
        if !alive && !self.dead.borrow().iter().any(|dead| dead == target) {
            self.dead.borrow_mut().push(target.to_string());
        }
        alive
    }

    /// The dead targets met since the last call, in the order met.
    fn take_dead(&self) -> Vec<String> {
        std::mem::take(&mut self.dead.borrow_mut())
    }

    /// The name a link to `target` leads to now, when its note took another
    /// name in this run.
    fn renamed(&self, target: &str) -> Option<String> {
        let new = self.renamed.get(&target.to_lowercase())?;
        self.relinked.set(true);
        Some(new.clone())
    }

    /// Whether a link took a new name since the last call.
    fn take_relinked(&self) -> bool {
        self.relinked.replace(false)
    }
}

/// What the write step reads and never changes.
pub(super) struct Pass<'a> {
    pub(super) ctx: &'a RenderCtx<'a>,
    pub(super) plan: &'a Plan,
    /// Vault path of each planned note, by id.
    pub(super) paths: &'a HashMap<String, String>,
    /// The draft the rules wrote for each planned note, by id.
    pub(super) drafts: &'a BTreeMap<String, String>,
    pub(super) file_hashes: &'a HashMap<&'a str, &'a str>,
    pub(super) links: &'a Links<'a>,
}

/// One planned note, with what the step needs to decide about it.
struct NoteInput<'a> {
    note: &'a Planned,
    path: &'a String,
    draft: &'a String,
    full: PathBuf,
    disk: Option<String>,
    tested: bool,
    /// The test files the note lists now.
    listed: &'a [String],
    sources: Vec<SourceRef>,
    input_hash: String,
    commit: Option<String>,
}

impl NoteInput<'_> {
    /// The entry of a note written from `text`, as a run that wrote it
    /// records it.
    fn fresh_entry(&self, text: &str) -> NoteEntry {
        NoteEntry {
            id: self.note.id.clone(),
            path: self.path.clone(),
            kind: self.note.kind,
            origin: Origin::Generated,
            sources: self.sources.clone(),
            body_hash: body_hash(text),
            input_hash: self.input_hash.clone(),
            rejected_inputs: Vec::new(),
            commit: self.commit.clone(),
            model: None,
            illustration: None,
            explained: None,
            behind: Vec::new(),
            cited: Vec::new(),
            gone: None,
            tested: self.tested,
            test_sources: self.listed.to_vec(),
        }
    }
}

impl Run<'_> {
    /// Write, merge, propose or keep each planned note.
    pub(super) fn write_notes<'a>(&mut self, meta: &mut VaultMeta, pass: &Pass<'a>) -> Result<()> {
        // Which notes name a test is set anew by every sync; a note that is not
        // planned names none.
        for entry in meta.notes.values_mut() {
            entry.tested = false;
        }
        let plan: &'a Plan = pass.plan;
        for note in &plan.notes {
            self.sync_note(meta, pass, note)?;
        }
        Ok(())
    }

    fn input_of<'a>(&self, pass: &Pass<'a>, note: &'a Planned) -> Result<NoteInput<'a>> {
        let (paths, drafts, ctx) = (pass.paths, pass.drafts, pass.ctx);
        let path = &paths[&note.id];
        let draft = &drafts[&note.id];
        let full = self.vault.join(path);
        let disk = read_optional(&full)?;
        let listed = ctx.test_sources(&note.id);
        // The test files the note lists are what it is written from too:
        // a change to one may make what an agent wrote of them wrong.
        let mut cited: Vec<&String> = note.sources.iter().collect();
        for test in listed {
            if !cited.contains(&test) {
                cited.push(test);
            }
        }
        let sources: Vec<SourceRef> = cited
            .into_iter()
            .filter_map(|p| {
                Some(SourceRef {
                    path: p.clone(),
                    symbols: Vec::new(),
                    hash: pass.file_hashes.get(p.as_str())?.to_string(),
                })
            })
            .collect();
        Ok(NoteInput {
            note,
            path,
            draft,
            full,
            disk,
            tested: ctx.tested(&note.id),
            listed,
            sources,
            // The hash covers what the note is written from, never the note.
            input_hash: sha256_hex(format!("v{TEMPLATE_VERSION}\n{draft}")),
            commit: self.commit.clone(),
        })
    }

    fn sync_note<'a>(
        &mut self,
        meta: &mut VaultMeta,
        pass: &Pass<'a>,
        note: &'a Planned,
    ) -> Result<()> {
        let input = self.input_of(pass, note)?;
        let Some(entry) = meta.notes.get_mut(&note.id) else {
            // A file nobody recorded, as one that was left out because another
            // note has its name, is not CodeLore's to write over. It becomes
            // the note as it is, and its owner's.
            if let Some(text) = &input.disk
                && body_hash(text) != body_hash(input.draft)
            {
                let mut entry = input.fresh_entry(input.draft);
                entry.origin = Origin::Adopted;
                entry.body_hash = body_hash(text);
                self.report.skipped.retain(|path| path != input.path);
                self.report.adopted.push(input.path.clone());
                meta.notes.insert(note.id.clone(), entry);
                return Ok(());
            }
            write_note(&input.full, input.draft)?;
            self.report.written.push(input.path.clone());
            self.report.unexplained += usize::from(note.kind.explainable());
            meta.notes
                .insert(note.id.clone(), input.fresh_entry(input.draft));
            return Ok(());
        };
        // It has a place in the plan, so what it describes exists.
        entry.gone = None;
        entry.tested = input.tested;
        // The test files the note listed at the last sync and lists no more,
        // and that are no source of the note itself: a source that is gone
        // or changed stays a reason, whatever its path looks like.
        let dropped_tests: Vec<String> = entry
            .test_sources
            .iter()
            .filter(|p| !input.listed.contains(p) && !note.sources.contains(p))
            .cloned()
            .collect();
        entry.test_sources = input.listed.to_vec();
        // First contact with an adopted note: record what a regeneration
        // would say now, so only later source changes raise a proposal.
        if entry.origin == Origin::Adopted && entry.input_hash.is_empty() {
            entry.input_hash = input.input_hash;
            if entry.sources.is_empty() {
                entry.sources = input.sources;
            }
            self.report.kept += 1;
            return Ok(());
        }
        let changed = entry.input_hash != input.input_hash;
        let state = lifecycle::state(entry, input.disk.as_deref(), changed);
        let moved = self.apply_action(entry, pass, &input, state)?;
        self.update_behind(entry, pass, &input, &dropped_tests, moved);
        Ok(())
    }

    /// Do what the lifecycle says to a note that has an entry. Returns the
    /// reasons this run itself gives for the explanation being behind.
    fn apply_action(
        &mut self,
        entry: &mut NoteEntry,
        pass: &Pass,
        input: &NoteInput,
        state: NoteState,
    ) -> Result<Vec<String>> {
        let (note, path, draft) = (input.note, input.path, input.draft);
        let links = pass.links;
        let mut moved: Vec<String> = Vec::new();
        match lifecycle::action(entry, state, &input.input_hash) {
            Action::Keep => {
                // No fact changed, but a cited file may have, in a way no
                // fact shows. Record the files as this run read them, or a
                // brief would ask for a sync that changes nothing.
                entry.sources = input.sources.clone();
                self.report.kept += 1;
                // A link of the agent's may have died while the facts
                // stayed: its note left in an earlier run. Only a note
                // nobody edited is mended here; its owner's is theirs.
                // A link of the agent's to a note this run renamed follows
                // it the same way.
                let untouched = matches!(state, NoteState::Generated | NoteState::Stale);
                if let (true, Some(current)) = (entry.explained.is_some() && untouched, &input.disk)
                {
                    links.take_relinked();
                    let woven = weave_kept(entry, current, current, note.kind, links, false);
                    let dead = links.take_dead();
                    let relinked = links.take_relinked();
                    let sections = entry.explained.as_ref().map(|e| e.sections.clone());
                    let sections = sections.unwrap_or_default();
                    if (relinked || !dead.is_empty()) && woven.text != *current {
                        let text = opening::settle(&woven.text, draft, &sections);
                        write_note(&input.full, &text)?;
                        entry.body_hash = body_hash(&text);
                        if !dead.is_empty() {
                            self.report.unlinked.push(path.clone());
                        }
                        for name in dead {
                            moved.push(format!("{}`{name}`", gone::UNLINKED));
                        }
                    } else {
                        // An explanation from before notes opened with its
                        // first sentence, or a sentence that is no longer
                        // right: this line changes, and no other.
                        let led = opening::settle(current, draft, &sections);
                        if led != *current {
                            write_note(&input.full, &led)?;
                            entry.body_hash = body_hash(&led);
                            self.report.merged.push(path.clone());
                        }
                    }
                }
            }
            Action::Merge => {
                // The facts are the fresh draft's; the explanation is the
                // agent's, as it stands in the note.
                let current = input.disk.clone().unwrap_or_default();
                let woven = weave_kept(entry, &current, draft, note.kind, links, false);
                write_note(&input.full, &woven.text)?;
                self.report.merged.push(path.clone());
                // The agent's own words changed: a link became plain.
                for name in links.take_dead() {
                    moved.push(format!("{}`{name}`", gone::UNLINKED));
                }
                for heading in &woven.folded {
                    moved.push(format!(
                        "{MOVED}`{heading}` is no section of this kind of note any more; its text was moved"
                    ));
                }
                entry.kind = note.kind;
                entry.sources = input.sources.clone();
                entry.body_hash = body_hash(&woven.text);
                entry.input_hash = input.input_hash.clone();
                entry.commit = self.commit.clone();
                if let Some(explained) = entry.explained.as_mut() {
                    explained.sections = woven.written;
                }
                keep_placed_pictures(&self.vault, entry, &woven.text)?;
            }
            Action::Regenerate => {
                write_note(&input.full, draft)?;
                self.report.written.push(path.clone());
                let rejected = std::mem::take(&mut entry.rejected_inputs);
                *entry = input.fresh_entry(draft);
                entry.rejected_inputs = rejected;
            }
            Action::Propose => {
                debug_assert_eq!(state, NoteState::HumanEditedStale);
                self.propose_change(entry, links, input)?;
            }
        }
        Ok(moved)
    }

    /// Queue a proposal for a note its owner edited, unless the same one
    /// waits already.
    fn propose_change(
        &mut self,
        entry: &mut NoteEntry,
        links: &Links,
        input: &NoteInput,
    ) -> Result<()> {
        let (note, path) = (input.note, input.path);
        let current = input.disk.clone().unwrap_or_default();
        let pending_same = proposal::list(&self.vault)?.iter().any(|p| {
            p.note_id == note.id
                && p.input_hash == input.input_hash
                && p.status == proposal::ProposalStatus::Pending
        });
        if pending_same {
            self.report.proposed.push(path.clone());
            return Ok(());
        }
        // The proposal is about the facts. What an agent
        // wrote stays in what is proposed, and so does a
        // section the owner added that rules do not write.
        let mut proposed = weave_kept(entry, &current, input.draft, note.kind, links, true).text;
        // The line under the title is its owner's now: it is the
        // explanation's only where it was before.
        let explained: &[String] = entry.explained.as_ref().map_or(&[], |e| &e.sections);
        if opening::taken(&current, explained) {
            proposed = opening::lead(&proposed, explained, false);
        } else {
            proposed = opening::keep(&proposed, &current);
        }
        // Its owner sees the change in the proposal, or, when
        // there is none, in nothing: the text does not change.
        links.take_dead();
        if proposed == current {
            // The input changed in a way the note does not
            // show (a list cut off at "And N more", a fact
            // this kind does not print). Nothing to review:
            // record the input as approving would, or every
            // run would come back to it. The note stays its
            // owner's, so its file and body hash are kept.
            entry.input_hash = input.input_hash.clone();
            self.report.kept += 1;
        } else {
            proposal::create(
                &self.vault,
                &note.id,
                path,
                &current,
                &proposed,
                &input.input_hash,
                "cited source code changed",
            )?;
            self.report.proposed.push(path.clone());
        }
        Ok(())
    }

    /// Set the reasons the explanation of a note may be behind the code, and
    /// which list of the report the note joins.
    fn update_behind(
        &mut self,
        entry: &mut NoteEntry,
        pass: &Pass,
        input: &NoteInput,
        dropped_tests: &[String],
        moved: Vec<String>,
    ) {
        let path = input.path;
        let Some(explained) = &mut entry.explained else {
            entry.behind.clear();
            // The rule of the agents' queue counts, so that a sync and the
            // queue say the same number. A note its owner changed is not in
            // the queue: what an agent wrote for it would only be a proposal.
            self.report.unexplained +=
                usize::from(explanations::waits(&self.vault, entry).is_some());
            return;
        };
        // A test file the note no longer lists, because no test reaches the
        // note any more (`weave_kept` dropped what the agent wrote of its
        // tests) or because the file is gone or reaches something else, is
        // no longer something the explanation is written from.
        if entry.origin == Origin::Generated {
            explained
                .sources
                .retain(|source| !dropped_tests.contains(&source.path));
        }
        // The explanation was written from files. One that reads otherwise
        // now may have made it wrong; only an agent can tell.
        let mut behind = changed_sources(self.root, &mut explained.sources, pass.file_hashes);
        // What an agent wrote of the note's tests may miss what a test file
        // listed since covers. An explanation that says nothing of its tests
        // is not behind for one: the note waits for that section instead.
        if explained
            .sections
            .iter()
            .any(|h| h == cl_vault::TESTS_SECTION)
        {
            for test in input.listed {
                if !explained.sources.iter().any(|s| s.path == *test) {
                    behind.push(format!("{test} now tests this code"));
                }
            }
        }
        // A section that moved, a subject that moved and a link that became
        // plain words stay a reason until an agent writes again.
        behind.extend(
            entry
                .behind
                .iter()
                .filter(|l| {
                    l.starts_with(MOVED) || l.starts_with(CARRIED) || l.starts_with(gone::UNLINKED)
                })
                .cloned(),
        );
        behind.extend(moved);
        entry.behind = behind;
        // The rule of the agents' queue says which of these wait for an
        // agent, so that a sync and the queue name the same notes. A note
        // its owner changed keeps its reasons, and is told apart.
        if !entry.behind.is_empty() && entry.kind.explainable() {
            match explanations::waits(&self.vault, entry) {
                Some(_) => self.report.behind.push(path.clone()),
                None => self.report.behind_edited.push(path.clone()),
            }
        } else if explanations::waits(&self.vault, entry) == Some(explanations::Why::Incomplete) {
            self.report.incomplete += 1;
        }
    }
}

/// The fresh `draft` of a note with the sections an agent wrote, as they
/// stand in `current`, the note on disk. A link of the agent's to a note
/// that is gone becomes plain words.
///
/// With `owners_too`, for a note its owner edited: a section that rules do
/// not write at all, such as `Gotchas`, is kept as well. It can only be the
/// owner's, and the draft has nothing to put in its place.
///
/// A note no test reaches ([`NoteEntry::tested`] false) keeps no
/// `What the tests protect`: the tests it described are gone.
fn weave_kept(
    entry: &NoteEntry,
    current: &str,
    draft: &str,
    kind: NoteKind,
    links: &Links,
    owners_too: bool,
) -> cl_vault::Woven {
    let mut headings: Vec<String> = entry
        .explained
        .as_ref()
        .map(|explained| explained.sections.clone())
        .unwrap_or_default();
    if owners_too {
        let (_, drafted) = cl_vault::note::split(draft);
        for heading in kind.agent_sections() {
            let by_rules = drafted.iter().any(|s| s.heading == *heading);
            if !by_rules && !headings.iter().any(|h| h == heading) {
                headings.push(heading.to_string());
            }
        }
    }
    if !entry.tested {
        headings.retain(|h| h != cl_vault::TESTS_SECTION);
    }
    let mut agent = cl_vault::extract(current, kind, &headings);
    for section in &mut agent {
        let body = cl_vault::rename_links(&section.body, |target| links.renamed(target));
        section.body = cl_vault::unlink_dead(&body, |target| links.alive(target, &entry.path));
    }
    let mut woven = cl_vault::weave(draft, &agent, kind);
    if !owners_too {
        woven.text = opening::lead(&woven.text, &woven.written, false);
    }
    woven
}

/// Keep the pictures of a note whose section the note `text` still has. A
/// picture stands inside a section and has no place without it.
fn keep_placed_pictures(vault: &Path, entry: &mut NoteEntry, text: &str) -> Result<()> {
    let relative = cl_illustrate::file_for(&entry.path);
    let full = vault.join(&relative);
    let Some(file) = read_optional(&full)? else {
        entry.illustration = None;
        return Ok(());
    };
    let (_, sections) = cl_vault::note::split(text);
    let mut pictures = cl_illustrate::parse_pictures(&file);
    let before = pictures.len();
    pictures.retain(|picture| sections.iter().any(|s| s.heading == picture.section));
    if pictures.is_empty() {
        std::fs::remove_file(&full).map_err(|e| Error::io(&full, e))?;
        entry.illustration = None;
    } else {
        if pictures.len() != before {
            write_note(&full, &cl_illustrate::serialize_pictures(&pictures))?;
        }
        entry.illustration = Some(relative);
    }
    Ok(())
}
