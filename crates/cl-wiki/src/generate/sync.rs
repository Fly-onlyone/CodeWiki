//! The stages of a run around the write step: names, notes by hand, drafts,
//! removals and the closing records.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use cl_core::{Error, Result};
use cl_parse::RepoFacts;
use cl_vault::lint::{Mode, Severity, link_resolution_rate, lint};
use cl_vault::{Gone, NoteKind, Origin, Registry, RegistryEntry, VaultMeta, body_hash, proposal};

use super::adopt::{planned_path, read_optional};
use super::moves::{carry_moves, follow_units, movable, requalify_names};
use super::{KeptGone, Report, TEMPLATE_VERSION, lint_breakdown, write_note, write_readme};
use crate::backstage::{Backstage, Seen};
use crate::gone::{self, Verdict};
use crate::manifests::{self, PackageInfo};
use crate::plan::{Plan, Planned, Repo, Subject};
use crate::render::{HandZone, RenderCtx};

/// What a run of [`super::generate_with`] carries from stage to stage, apart
/// from the vault's manifest, which each stage is given.
pub(super) struct Run<'a> {
    pub(super) root: &'a Path,
    pub(super) vault: PathBuf,
    pub(super) report: Report,
    pub(super) git: gone::Git<'a>,
    pub(super) commit: Option<String>,
    /// The notes that wait in this run's one retire proposal, from the
    /// notes by hand and from the explained notes the plan dropped.
    pub(super) retire: Vec<proposal::Retired>,
    /// Whether the notes about features stay although none is planned: the
    /// list of features cannot be read.
    pub(super) keep_features: bool,
}

/// Files documented by adopted notes get no new module or type notes: each
/// maps to the id of the note that documents it.
pub(super) fn covered_files(meta: &VaultMeta) -> HashMap<String, String> {
    let mut covered: HashMap<String, String> = HashMap::new();
    for entry in meta.notes.values().filter(|e| e.origin == Origin::Adopted) {
        for source in &entry.sources {
            covered
                .entry(source.path.clone())
                .or_insert_with(|| entry.id.clone());
        }
    }
    covered
}

/// The types each file declares: their qualified names, by the file and the
/// plain name.
pub(super) struct TypesIn<'a>(HashMap<&'a str, HashMap<&'a str, Vec<&'a str>>>);

impl<'a> TypesIn<'a> {
    pub(super) fn of(facts: &'a RepoFacts) -> Self {
        let mut types: HashMap<&str, HashMap<&str, Vec<&str>>> = HashMap::new();
        for symbol in facts.symbols.iter().filter(|s| s.kind.is_type()) {
            types
                .entry(symbol.file.as_str())
                .or_default()
                .entry(symbol.name.as_str())
                .or_default()
                .push(symbol.qualified.as_str());
        }
        Self(types)
    }

    /// The qualified names of the types called `name` in `file`.
    pub(super) fn named(&self, file: &str, name: &str) -> &[&'a str] {
        self.0
            .get(file)
            .and_then(|names| names.get(name))
            .map_or(&[], Vec::as_slice)
    }
}

/// A note an agent explained keeps its place while its subject exists. A
/// type that is in its file under another qualified name (its library's root
/// file is another one now) still exists: its new id is pinned as well.
pub(super) fn pinned_ids(meta: &VaultMeta, types: &TypesIn) -> HashSet<String> {
    let mut pinned = HashSet::new();
    for entry in meta
        .notes
        .values()
        .filter(|e| e.origin == Origin::Generated && e.explained.is_some())
    {
        pinned.insert(entry.id.clone());
        if let (Some((kind @ ("type" | "pattern"), name)), Some(source)) =
            (movable(&entry.id), entry.sources.first())
            && let [qualified] = types.named(&source.path, name)
        {
            pinned.insert(format!("{kind}:{qualified}"));
        }
    }
    pinned
}

/// Freeze names. Existing notes keep their paths; a planned note that
/// collides with an adopted note by path or name takes over its entry.
///
/// By name it does so only where the adopted note's folder has a map: what a
/// planned note says links the map of its folder, and a link that leads
/// nowhere fails the whole run. Elsewhere both stay, and the registry gives
/// the planned note a name that is free.
pub(super) fn freeze_names(meta: &mut VaultMeta, notes: &[Planned]) {
    let maps: HashSet<String> = meta
        .notes
        .values()
        .filter(|e| e.kind == NoteKind::Index)
        .map(|e| e.path.clone())
        .chain(
            notes
                .iter()
                .filter(|n| n.kind == NoteKind::Index)
                .map(planned_path),
        )
        .collect();
    let beside_a_map = |path: &str| {
        let folder = path.rfind('/').map_or("", |at| &path[..=at]);
        maps.contains(&format!("{folder}_index.md"))
    };
    let mut by_path: HashMap<String, String> = meta
        .notes
        .values()
        .map(|e| (e.path.to_lowercase(), e.id.clone()))
        .collect();
    let mut by_name: HashMap<String, String> = meta
        .notes
        .values()
        .filter(|e| !matches!(e.kind, NoteKind::Home | NoteKind::Index))
        .map(|e| {
            let stem = e.path.rsplit('/').next().unwrap_or(&e.path);
            (stem.trim_end_matches(".md").to_lowercase(), e.id.clone())
        })
        .collect();
    for note in notes {
        if meta.notes.contains_key(&note.id) {
            continue;
        }
        let path = planned_path(note);
        let name = cl_vault::sanitize_name(&note.title).to_lowercase();
        let taken = by_path.get(&path.to_lowercase()).or_else(|| {
            (!matches!(note.kind, NoteKind::Home | NoteKind::Index))
                .then(|| by_name.get(&name))
                .flatten()
                .filter(|id| meta.notes.get(*id).is_some_and(|e| beside_a_map(&e.path)))
        });
        // Only an adopted note is taken over. When a generated note with
        // another id owns the name (for example a type that moved between
        // crates), its entry must stay so the stale file is cleaned up below;
        // the registry then picks a different name for the new note.
        if let Some(old_id) = taken.cloned()
            && meta
                .notes
                .get(&old_id)
                .is_some_and(|e| e.origin == Origin::Adopted)
            && let Some(mut entry) = meta.notes.remove(&old_id)
        {
            by_path.insert(entry.path.to_lowercase(), note.id.clone());
            by_name.insert(name, note.id.clone());
            entry.id = note.id.clone();
            meta.notes.insert(entry.id.clone(), entry);
        }
    }
}

/// The folders of the notes written by hand, for the home note. A note
/// that waits to be retired is on its way out and is not counted.
pub(super) fn hand_zones(meta: &VaultMeta, notes: &[Planned]) -> BTreeMap<String, HandZone> {
    let in_plan: HashSet<&str> = notes.iter().map(|n| n.id.as_str()).collect();
    let mut hand_zones: BTreeMap<String, HandZone> = BTreeMap::new();
    for entry in meta.notes.values().filter(|e| {
        e.origin == Origin::Adopted
            && !in_plan.contains(e.id.as_str())
            && e.gone != Some(Gone::Pending)
    }) {
        let Some((folder, rest)) = entry.path.split_once('/') else {
            continue;
        };
        let zone = hand_zones.entry(folder.to_string()).or_default();
        if rest == "_index.md" {
            zone.index = true;
        } else if !matches!(entry.kind, NoteKind::Home | NoteKind::Index) {
            let file = rest.rsplit('/').next().unwrap_or(rest);
            zone.notes.push(file.trim_end_matches(".md").to_string());
        }
    }
    hand_zones
}

/// The ids of the planned flows that are behind the scenes, by the rule and
/// by what a person chose.
pub(super) fn behind(
    ctx: &RenderCtx,
    paths: &HashMap<String, String>,
    vault: &Path,
) -> HashSet<String> {
    let notes = &ctx.plan.notes;
    let app = notes.iter().find(|note| ctx.starts_the_app(note));
    let seen = notes.iter().map(|note| Seen {
        id: &note.id,
        path: &paths[&note.id],
        kind: note.kind,
        files: note.sources.iter().map(String::as_str).collect(),
    });
    let app = app.map(|note| paths[&note.id].as_str());
    let backstage = Backstage::seen(seen, app, vault);
    notes
        .iter()
        .filter(|note| note.kind == NoteKind::Flow)
        .filter(|note| {
            let start = note.sources.first().map(String::as_str);
            backstage.hides(&note.id, &paths[&note.id], note.kind, start)
        })
        .map(|note| note.id.clone())
        .collect()
}

/// The registry of every note of the vault with the names the planned notes
/// reserve, and the vault path of each planned note by id. The titles
/// follow the reserved file names so `# Title` matches the link.
pub(super) fn reserve_paths(
    meta: &VaultMeta,
    notes: &mut [Planned],
) -> Result<(Registry, HashMap<String, String>)> {
    let mut registry = Registry::new();
    for entry in meta.notes.values() {
        registry.insert(RegistryEntry {
            id: entry.id.clone(),
            path: entry.path.clone(),
            kind: entry.kind,
        })?;
    }
    let mut paths: HashMap<String, String> = HashMap::new();
    for note in notes.iter() {
        let path = match meta.notes.get(&note.id) {
            Some(entry) => entry.path.clone(),
            None => match note.kind {
                NoteKind::Home | NoteKind::Index => {
                    let path = planned_path(note);
                    registry.insert(RegistryEntry {
                        id: note.id.clone(),
                        path: path.clone(),
                        kind: note.kind,
                    })?;
                    path
                }
                _ => {
                    registry
                        .reserve(&note.id, &note.dir, &note.title, note.kind)
                        .path
                }
            },
        };
        paths.insert(note.id.clone(), path);
    }
    // Titles follow the reserved file names so `# Title` matches the link.
    for note in notes.iter_mut() {
        if !matches!(note.kind, NoteKind::Home | NoteKind::Index) {
            let path = &paths[&note.id];
            let stem = path.rsplit('/').next().unwrap_or(path);
            note.title = stem.trim_end_matches(".md").to_string();
        }
    }
    Ok((registry, paths))
}

/// The ids of the planned notes.
pub(super) fn planned_ids(plan: &Plan) -> HashSet<&str> {
    plan.notes.iter().map(|n| n.id.as_str()).collect()
}

/// A picture explains what a note says, and rules cannot tell what a
/// thing is for: they draw none. Only an agent that explained a note
/// gives it pictures, in `<Note>.openui` beside it. A picture file of a
/// note no agent explained is one that rules drew before; it goes.
pub(super) fn drop_unexplained_pictures(vault: &Path, meta: &mut VaultMeta) -> Result<()> {
    for entry in meta.notes.values_mut().filter(|e| e.explained.is_none()) {
        entry.illustration = None;
        let full = vault.join(cl_illustrate::file_for(&entry.path));
        match std::fs::remove_file(&full) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(Error::io(&full, e)),
        }
    }
    Ok(())
}

impl Run<'_> {
    /// Notes whose subject moved, and notes of a unit that changed its name
    /// or its folder, follow it; a note named after a folder it left takes
    /// its own folder's name. Returns the renames the run makes once it
    /// can no longer fail before it writes.
    pub(super) fn carry(
        &mut self,
        meta: &mut VaultMeta,
        notes: &[Planned],
        types: &TypesIn,
    ) -> Result<Vec<(String, String)>> {
        let mut renames =
            carry_moves(&self.vault, meta, notes, types, &self.git, &mut self.report)?;
        renames.extend(follow_units(&self.vault, meta, notes, &mut self.report)?);
        renames.extend(requalify_names(&self.vault, meta, notes, &mut self.report)?);
        Ok(renames)
    }

    /// Say what each package from outside the repository is.
    pub(super) fn describe_packages(
        &self,
        repo: &mut Repo,
        notes: &[Planned],
        packages: &dyn PackageInfo,
    ) -> Result<()> {
        let integrations: Vec<&str> = notes
            .iter()
            .filter_map(|note| match &note.subject {
                Subject::Integration(package) => Some(package.as_str()),
                _ => None,
            })
            .collect();
        repo.packages.descriptions = manifests::describe(
            &repo.units,
            &repo.packages,
            &repo.facts.external_uses,
            &self.vault,
            &integrations,
            packages,
        )?;
        Ok(())
    }

    /// Notes their owner wrote are about the paths they name. One that
    /// names only paths that are gone describes nothing any more. It is
    /// never deleted by a run: the run proposes it, with the others, and
    /// its owner decides. This comes before the drafts, because the home
    /// note lists the folders of the notes written by hand that stay.
    pub(super) fn judge_hand_notes(
        &mut self,
        meta: &mut VaultMeta,
        notes: &[Planned],
    ) -> Result<()> {
        let in_plan: HashSet<&str> = notes.iter().map(|n| n.id.as_str()).collect();
        let by_hand: Vec<String> = meta
            .notes
            .values()
            .filter(|e| e.origin == Origin::Adopted && !in_plan.contains(e.id.as_str()))
            .map(|e| e.id.clone())
            .collect();
        let retire = &mut self.retire;
        // The vault as it is before this sync's retirements: a link to a note
        // that is retired in this run still leads somewhere.
        let known = meta.registry().ok();
        let planned: HashSet<String> = notes
            .iter()
            .map(|n| cl_vault::sanitize_name(&n.title).to_lowercase())
            .collect();
        let (vault, git, report) = (&self.vault, &self.git, &mut self.report);
        for id in by_hand {
            let Some(entry) = meta.notes.get_mut(&id) else {
                continue;
            };
            let full = vault.join(&entry.path);
            let Some(mut text) = read_optional(&full)? else {
                continue;
            };
            let mut cited = gone::cited(&text, git);
            // A file that moved: the note follows it, when git holds the note
            // as it is, so that the change can be taken back.
            if !cited.moved.is_empty() && git.holds(entry) {
                text = gone::repath(&text, &cited.moved);
                write_note(&full, &text)?;
                entry.body_hash = body_hash(&text);
                report.repathed.push(entry.path.clone());
                cited = gone::cited(&text, git);
            }
            entry.cited = cited.all();
            // A note that names no path is judged by the notes it links to.
            let links = match &known {
                Some(registry)
                    if cited.alive.is_empty()
                        && cited.moved.is_empty()
                        && cited.dead.is_empty()
                        && cited.inferred.is_empty() =>
                {
                    gone::dangling(&text, &entry.path, vault, registry, &planned)
                }
                _ => Vec::new(),
            };
            let hand = gone::of_adopted(entry, &cited, &links, git);
            if hand == gone::Hand::Unjudged
                && !matches!(entry.kind, NoteKind::Home | NoteKind::Index)
            {
                report.unjudged.push(entry.path.clone());
            }
            entry.gone = match hand {
                gone::Hand::Unjudged | gone::Hand::Alive => None,
                gone::Hand::PartlyGone => {
                    report.partly_gone.push(entry.path.clone());
                    None
                }
                gone::Hand::Gone(why) | gone::Hand::Dangling(why) => {
                    match why {
                        Gone::Pending => {
                            retire.push(proposal::Retired {
                                note_id: entry.id.clone(),
                                path: entry.path.clone(),
                                base_hash: body_hash(&text),
                                cited: cited.dead.clone(),
                                inferred: cited.inferred.clone(),
                                links: links.clone(),
                            });
                            report.retire.push(entry.path.clone());
                        }
                        // Decided once; no news.
                        Gone::History => {}
                        Gone::Uncommitted | Gone::Unsaved => report.kept_gone.push(KeptGone {
                            path: entry.path.clone(),
                            why,
                        }),
                    }
                    Some(why)
                }
            };
        }
        report.retire.sort();
        report.partly_gone.sort();
        report.unjudged.sort();
        report.repathed.sort();
        Ok(())
    }

    /// Queue the one retire proposal of this run, or drop the one that
    /// waits when no note is to be retired any more.
    pub(super) fn propose_retire(&mut self) -> Result<()> {
        proposal::create_retire(&self.vault, std::mem::take(&mut self.retire))?;
        Ok(())
    }

    /// Every draft must pass the linter: it is what the rules write, and what
    /// an agent's explanation is later woven into. Returns the drafts by
    /// note id.
    pub(super) fn render_drafts(
        &mut self,
        ctx: &RenderCtx,
        paths: &HashMap<String, String>,
        registry: &Registry,
    ) -> Result<BTreeMap<String, String>> {
        let mut drafts: BTreeMap<String, String> = BTreeMap::new();
        let mut errors: Vec<String> = Vec::new();
        let mut warned: BTreeMap<&'static str, (usize, Vec<String>)> = BTreeMap::new();
        for note in &ctx.plan.notes {
            let path = &paths[&note.id];
            let draft = ctx.render(note);
            for issue in lint(&draft, path, note.kind, registry, Mode::Strict) {
                match issue.severity {
                    Severity::Error => {
                        errors.push(format!("{path}: [{}] {}", issue.rule, issue.message))
                    }
                    Severity::Warning => {
                        self.report.lint_warnings += 1;
                        let (count, notes) = warned.entry(issue.rule).or_default();
                        *count += 1;
                        if notes.last() != Some(path) {
                            notes.push(path.clone());
                        }
                    }
                }
            }
            drafts.insert(note.id.clone(), draft);
        }
        self.report.lint_rules = lint_breakdown(warned);
        if !errors.is_empty() {
            errors.truncate(20);
            return Err(Error::invalid(format!(
                "generated notes failed the style linter:\n{}",
                errors.join("\n")
            )));
        }
        Ok(drafts)
    }

    /// The drafts are sound, so the run will write: the notes that follow
    /// their subject move now, before any of them is read.
    pub(super) fn apply_renames(&self, renames: &[(String, String)]) -> Result<()> {
        for (from, to) in renames {
            let (from, to) = (self.vault.join(from), self.vault.join(to));
            if let Some(parent) = to.parent() {
                std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
            }
            match std::fs::rename(&from, &to) {
                Ok(()) => {}
                // A picture file the manifest names may be gone already.
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(Error::io(&from, e)),
            }
        }
        Ok(())
    }

    /// Notes CodeLore wrote whose subject no longer exists go at the end of
    /// this run. They are known now, since a link to one of them is dead
    /// already. One that holds written work, an agent's explanation or its
    /// owner's edits, goes only when git can bring it back and the deletion
    /// of its subject is committed; until then it stays, marked. One an
    /// agent explained then waits in the retire proposal instead: a sync
    /// never deletes an explanation. Returns the ids of the notes that go.
    pub(super) fn choose_leaving(
        &mut self,
        meta: &mut VaultMeta,
        planned_ids: &HashSet<&str>,
    ) -> Result<HashSet<String>> {
        let mut leaving: HashSet<String> = HashSet::new();
        let mut staying: Vec<(String, Gone)> = Vec::new();
        for entry in meta
            .notes
            .values()
            .filter(|e| e.origin == Origin::Generated && !planned_ids.contains(e.id.as_str()))
            .filter(|e| !(self.keep_features && crate::features::is_feature(&e.id)))
        {
            let text = read_optional(&self.vault.join(&entry.path))?;
            let written_work = text.as_ref().is_some_and(|text| {
                entry.explained.is_some() || body_hash(text) != entry.body_hash
            });
            let Some(text) = text.filter(|_| written_work) else {
                leaving.insert(entry.id.clone());
                continue;
            };
            match gone::of_generated(entry, &self.git) {
                Verdict::Remove => {
                    leaving.insert(entry.id.clone());
                }
                Verdict::Keep(why) => {
                    if why == Gone::Pending {
                        self.retire.push(proposal::Retired {
                            note_id: entry.id.clone(),
                            path: entry.path.clone(),
                            base_hash: body_hash(&text),
                            cited: entry
                                .sources
                                .iter()
                                .filter(|s| !self.root.join(&s.path).exists())
                                .map(|s| s.path.clone())
                                .collect(),
                            inferred: Vec::new(),
                            links: Vec::new(),
                        });
                    }
                    staying.push((entry.id.clone(), why));
                }
            }
        }
        for (id, why) in staying {
            if let Some(entry) = meta.notes.get_mut(&id) {
                entry.gone = Some(why);
                // Decided once; no news.
                if why != Gone::History {
                    self.report.kept_gone.push(KeptGone {
                        path: entry.path.clone(),
                        why,
                    });
                }
            }
        }
        self.report.kept_gone.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(leaving)
    }

    /// Remove the notes whose subject no longer exists. Returns what each
    /// one said, for the notes that stay to be mended.
    pub(super) fn remove_leaving(
        &mut self,
        meta: &mut VaultMeta,
        leaving: HashSet<String>,
    ) -> Result<Vec<gone::Left>> {
        let mut leaving: Vec<String> = leaving.into_iter().collect();
        leaving.sort();
        let mut left: Vec<gone::Left> = Vec::new();
        for id in leaving {
            let Some(entry) = meta.notes.remove(&id) else {
                continue;
            };
            let full = self.vault.join(&entry.path);
            let text = read_optional(&full)?.unwrap_or_default();
            match std::fs::remove_file(&full) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(Error::io(&full, e)),
            }
            // Pictures have no meaning without their note.
            let _ = std::fs::remove_file(self.vault.join(cl_illustrate::file_for(&entry.path)));
            left.push(gone::Left {
                path: entry.path.clone(),
                text,
            });
            self.report.removed.push(entry.path);
        }
        Ok(left)
    }

    /// A proposal that waits for a note whose subject went would write
    /// facts about code that is not there. Nobody may approve it any more.
    pub(super) fn supersede_proposals(
        &mut self,
        meta: &VaultMeta,
        planned_ids: &HashSet<&str>,
        left: &[gone::Left],
    ) -> Result<()> {
        for waiting in proposal::list(&self.vault)? {
            if waiting.status != proposal::ProposalStatus::Pending
                || waiting.kind == proposal::ProposalKind::Retire
            {
                continue;
            }
            let outdated = match meta.notes.get(&waiting.note_id) {
                Some(entry) => {
                    entry.gone.is_some()
                        // A sync proposes from a draft, and there is none.
                        || (waiting.kind == proposal::ProposalKind::Sync
                            && !planned_ids.contains(entry.id.as_str()))
                }
                // The note about a feature that got a new name is another one.
                None => {
                    crate::features::is_feature(&waiting.note_id)
                        || left.iter().any(|note| note.path == waiting.note_path)
                }
            };
            if outdated {
                proposal::supersede(&self.vault, &waiting.id)?;
                self.report.superseded.push(waiting.note_path);
            }
        }
        self.report.superseded.sort();
        Ok(())
    }

    /// What the notes that stay still say of the ones that left, and what
    /// only those showed; then the records of the run, and its report.
    pub(super) fn finish(
        mut self,
        meta: &mut VaultMeta,
        left: &[gone::Left],
        repo_name: &str,
    ) -> Result<Report> {
        let cleanup = gone::after_removal(&self.vault, meta, &self.git, left)?;
        let report = &mut self.report;
        report.unlinked.extend(cleanup.unlinked);
        report.unlinked.sort();
        report.unlinked.dedup();
        report.attachments_removed = cleanup.attachments;
        gone::remove_empty_folders(&self.vault)?;

        write_readme(&self.vault, repo_name)?;
        meta.manifest.template_version = TEMPLATE_VERSION;
        meta.manifest.last_indexed_commit = self.commit;
        meta.save(&self.vault)?;

        let final_registry = meta.registry()?;
        let own: Vec<(String, String)> = meta
            .notes
            .values()
            // A note kept after its subject went is frozen, and may link what
            // left with the subject: the rate is that of the live wiki.
            .filter(|e| e.origin == Origin::Generated && e.gone.is_none())
            .filter_map(|e| {
                Some((
                    e.path.clone(),
                    read_optional(&self.vault.join(&e.path)).ok()??,
                ))
            })
            .collect();
        report.link_rate = link_resolution_rate(
            own.iter().map(|(p, t)| (p.as_str(), t.as_str())),
            &final_registry,
        );
        report.notes_total = meta.live_notes();
        report.summary = report.summarize();
        Ok(self.report)
    }
}
