//! The operations note, the index of each folder and the home note.

use super::*;

/// The planned notes by folder, built once for the maps of every folder: a
/// pass over every note for each folder grows with folders times notes.
pub(super) struct Dirs<'a> {
    /// The notes of each folder, in plan order.
    in_dir: HashMap<&'a str, Vec<&'a Planned>>,
    /// The map notes of the folders right below each folder, in plan order.
    child_maps: HashMap<&'a str, Vec<&'a Planned>>,
    /// How many notes other than maps each folder and the folders below it
    /// hold.
    below: HashMap<&'a str, usize>,
}

impl<'a> Dirs<'a> {
    pub(super) fn new(plan: &'a Plan) -> Self {
        let mut dirs = Self {
            in_dir: HashMap::new(),
            child_maps: HashMap::new(),
            below: HashMap::new(),
        };
        for note in &plan.notes {
            let dir = note.dir.as_str();
            dirs.in_dir.entry(dir).or_default().push(note);
            if note.kind == NoteKind::Index {
                if let Some((parent, _)) = dir.rsplit_once('/') {
                    dirs.child_maps.entry(parent).or_default().push(note);
                }
                continue;
            }
            // The folder itself and each folder that holds it.
            *dirs.below.entry(dir).or_default() += 1;
            for (at, _) in dir.match_indices('/') {
                *dirs.below.entry(&dir[..at]).or_default() += 1;
            }
        }
        dirs
    }

    /// The notes of the folder `dir`, in plan order.
    pub(super) fn in_dir(&self, dir: &str) -> &[&'a Planned] {
        self.in_dir.get(dir).map_or(&[], Vec::as_slice)
    }
}

impl RenderCtx<'_> {
    /// Whether the note is the flow of the program a newcomer means by "the
    /// app": the lists of flows begin with it.
    pub(crate) fn starts_the_app(&self, note: &Planned) -> bool {
        let main = self.main_program.get_or_init(|| {
            crate::units::main_program(&self.repo.units).map(|unit| unit.name.clone())
        });
        matches!(&note.subject, Subject::StartupFlow { krate, .. } if Some(krate) == main.as_ref())
    }

    pub(super) fn render_operations(&self, doc: &mut Doc, note: &Planned) {
        let units = &self.repo.units.list;
        let role = |path: &str| -> &str {
            if path.starts_with(".github/workflows/") {
                "CI workflow"
            } else if path.contains("Dockerfile") {
                "container image"
            } else if path == "deny.toml" {
                "license and advisory policy"
            } else if path == "rust-toolchain.toml" {
                "pinned toolchain"
            } else if path.ends_with("Cargo.toml") {
                "workspace manifest"
            } else {
                build_role(path)
            }
        };
        doc.section(
            "Source",
            note.sources
                .iter()
                .map(|s| format!("- {} — {}", path_span(s), role(s)))
                .collect::<Vec<_>>()
                .join("\n"),
        );
        let crates = units.iter().filter(|u| u.is_rust()).count();
        let commands: Vec<String> = commands::operations(self.repo, &note.sources)
            .into_iter()
            .map(|c| c.line)
            .collect();
        let mut body = if self.repo.units.all_rust() {
            let packages = if crates == 1 { "package" } else { "packages" };
            format!(
                "The repository is a Cargo workspace of {crates} {packages}. Run every command from the repository root."
            )
        } else {
            format!(
                "The repository holds {}. Run every command from the repository root.",
                join_and(&self.composition().1)
            )
        };
        if commands.is_empty() {
            body.push_str(" No build file was found, so the code runs from source as it is.");
        } else {
            body.push_str(&format!("\n\n```sh\n{}\n```", commands.join("\n")));
        }
        let ci: Vec<String> = note
            .sources
            .iter()
            .filter(|s| s.starts_with(".github/workflows/"))
            .map(|s| path_span(s))
            .collect();
        if !ci.is_empty() {
            body.push_str(&format!(
                "\n\nContinuous integration runs the same checks from {}.",
                join_and(&ci)
            ));
        }
        doc.section("How it works", body);
        let crates: Vec<String> = units
            .iter()
            .filter(|c| c.has_bin)
            .filter_map(|c| {
                let link = self.link(&format!("crate:{}", c.name))?;
                Some(match c.entries.first().filter(|_| !c.is_rust()) {
                    Some(entry) => {
                        format!("- {link} — runs from `{}`", self.entry_label(&entry.symbol))
                    }
                    None => format!("- {link} — builds a binary"),
                })
            })
            .collect();
        doc.section("Depends on", crates.join("\n"));
        doc.section("See also", self.see_also(&[self.link("flow:crates")]));
    }

    pub(super) fn render_index(&self, note: &Planned, dir: &str) -> String {
        let label = dir
            .split('/')
            .map(zone_label)
            .collect::<Vec<_>>()
            .join(" / ");
        let mut out = front(&note.tags);
        out.push_str(&format!(
            "# {label} — Map of Content\n\n> {}\n",
            self.summaries[&note.id]
        ));
        let mut notes: Vec<&Planned> = self
            .dirs
            .in_dir(dir)
            .iter()
            .copied()
            .filter(|n| !matches!(n.kind, NoteKind::Index | NoteKind::Home))
            .collect();
        notes.sort_by_key(|n| (!self.starts_the_app(n), n.title.to_lowercase()));
        let bullets: Vec<String> = notes
            .iter()
            .filter_map(|n| {
                Some(format!(
                    "- {} — {}",
                    self.link(&n.id)?,
                    lower_first(&self.summaries[&n.id])
                ))
            })
            .collect();
        if !bullets.is_empty() {
            out.push_str(&format!("\n## Notes\n\n{}\n", bullets.join("\n")));
        }
        let folders: Vec<String> = self
            .dirs
            .child_maps
            .get(dir)
            .into_iter()
            .flatten()
            .filter_map(|n| {
                let count = self.dirs.below.get(n.dir.as_str()).copied().unwrap_or(0);
                let notes = if count == 1 { "note" } else { "notes" };
                Some(format!("- {} — {count} {notes}", self.link(&n.id)?))
            })
            .collect();
        if !folders.is_empty() {
            out.push_str(&format!("\n## Folders\n\n{}\n", folders.join("\n")));
        }
        let mut see = vec!["- [[_HOME]]".to_string()];
        if let Some((parent, _)) = dir.rsplit_once('/')
            && let Some(link) = self.link(&format!("index:{parent}"))
        {
            see.push(format!("- {link}"));
        }
        out.push_str(&format!("\n## See also\n\n{}\n", see.join("\n")));
        out
    }

    pub(super) fn render_home(&self, note: &Planned) -> String {
        let mut out = front(&note.tags);
        // Without a unit there are no flows, crates or modules to name.
        let tour = if self.repo.units.list.is_empty() && !self.plan.files.is_empty() {
            "Notes about the code, mapped at file level: its projects, its folders and the files in them."
                .to_string()
        } else if self.repo.units.list.is_empty() {
            "Notes about the repository.".to_string()
        } else {
            let units = if self.repo.units.all_rust() {
                "crates"
            } else {
                "packages"
            };
            let featured = |n: &Planned| matches!(n.subject, Subject::Feature(_));
            if self.plan.notes.iter().any(featured) || self.kept_features.is_some() {
                format!(
                    "Notes about the code, each linked to those it has to do with. **Start with what it does**, then read about the {units} you need."
                )
            // A repository of one unit that starts no program has none.
            } else if self.plan.notes.iter().any(|n| n.kind == NoteKind::Flow) {
                format!(
                    "Notes about the code, each linked to those it has to do with. **Start with how it fits together**, then read about the {units} you need."
                )
            } else {
                format!(
                    "Notes about the code, each linked to those it has to do with. **Start with the {units}**, then read about their modules and patterns."
                )
            }
        };
        out.push_str(&format!(
            "# {} Wiki\n\n{tour}\n\n> {}\n",
            self.repo_name, self.summaries[&note.id]
        ));
        // Top folders a section of this note links.
        let mut reached: Vec<&str> = Vec::new();
        let in_zone = |zone: &str| -> Vec<&Planned> {
            let mut notes: Vec<&Planned> = self
                .plan
                .notes
                .iter()
                .filter(|n| n.dir == zone && !matches!(n.kind, NoteKind::Index | NoteKind::Home))
                .collect();
            notes.sort_by_key(|n| (!self.starts_the_app(n), &n.title));
            notes
        };
        let zone_link = |zone: &str, label: &str| -> Option<String> {
            let entry = self.registry.by_id(&format!("index:{zone}"))?;
            let stem = entry.path.strip_suffix(".md").unwrap_or(&entry.path);
            Some(format!("[[{stem}|{label}]]"))
        };

        let features: Vec<String> = self
            .plan
            .notes
            .iter()
            .filter(|n| matches!(n.subject, Subject::Feature(_)))
            .filter_map(|n| {
                let entry = self.registry.by_id(&n.id)?;
                let stem = entry.path.strip_suffix(".md").unwrap_or(&entry.path);
                let says = lower_first(&self.summaries[&n.id]);
                Some(format!("- [[{stem}|{}]] — {says}", n.title))
            })
            .collect();
        if !features.is_empty() {
            let heading = crate::features::HOME_HEADING;
            out.push_str(&format!("\n{heading}\n\n{}\n", features.join("\n")));
        } else if let Some(kept) = &self.kept_features {
            out.push_str(&format!("\n{kept}\n"));
        }

        // The flows of the maintainers' tools are in the overview of the zone.
        let mut flows = in_zone(ZONE_ARCHITECTURE);
        flows.retain(|n| !self.behind.contains(&n.id));
        if !flows.is_empty() {
            out.push_str("\n## 🧭 Start here — Architecture flows\n\n");
            for n in &flows {
                if let Some(link) = self.link(&n.id) {
                    out.push_str(&format!(
                        "- {link} — {}\n",
                        lower_first(&self.summaries[&n.id])
                    ));
                }
            }
            if let Some(link) = zone_link(ZONE_ARCHITECTURE, "All architecture concepts") {
                out.push_str(&format!("\n→ {link}\n"));
                reached.push(ZONE_ARCHITECTURE);
            }
        }

        let crates = &self.repo.units.list;
        if !crates.is_empty() || !self.plan.files.is_empty() {
            out.push_str(
                if self.repo.units.all_rust() && self.plan.files.is_empty() {
                    "\n## 🦀 Core\n\n"
                } else {
                    "\n## 📦 Core\n\n"
                },
            );
            // What is behind the scenes is in the overview of the zone. Where
            // all of it is, the repository is about nothing else.
            let (mut shown, mut hidden) = (String::new(), String::new());
            let parts = crates
                .iter()
                .map(|c| (format!("crate:{}", c.name), &c.slug, &c.package))
                .chain(
                    self.plan
                        .files
                        .units
                        .iter()
                        .map(|u| (format!("unit:{}", u.name), &u.slug, &u.package)),
                );
            for (id, slug, package) in parts {
                let dir = format!("{ZONE_CORE}/{slug}");
                if self.registry.by_id(&format!("index:{dir}")).is_some() {
                    let summary = &self.summaries[&id];
                    let lines = if self.behind.contains(&id) {
                        &mut hidden
                    } else {
                        &mut shown
                    };
                    lines.push_str(&format!(
                        "- [[{dir}/_index|{}/]] — {}\n",
                        title_safe(package),
                        lower_first(summary)
                    ));
                    if !reached.contains(&ZONE_CORE) {
                        reached.push(ZONE_CORE);
                    }
                }
            }
            if shown.is_empty() {
                out.push_str(&hidden);
            } else {
                out.push_str(&shown);
                if !hidden.is_empty()
                    && let Some(link) = zone_link(ZONE_CORE, "All of the code")
                {
                    out.push_str(&format!("\n→ {link}, with the tests and the tools\n"));
                }
            }
        }

        for (zone, heading, label) in [
            (
                ZONE_INTEGRATIONS,
                "🔌 External Integrations",
                "All integrations",
            ),
            (ZONE_PATTERNS, "🧩 Patterns", "All patterns"),
            (ZONE_OPERATIONS, "🛠️ Operations", "All operations"),
        ] {
            let notes = in_zone(zone);
            let Some(link) = zone_link(zone, label) else {
                continue;
            };
            let names: Vec<&str> = notes.iter().take(10).map(|n| n.title.as_str()).collect();
            out.push_str(&format!(
                "\n## {heading}\n\n→ {link} — {}.\n",
                names.join(", ")
            ));
            reached.push(zone);
        }

        out.push_str(&self.hand_zone_section(&reached));

        out.push_str(&self.reading_path(&flows));
        out
    }

    /// The section that links the folders of notes their owner wrote, which
    /// no rule knows and no other section of the home note reached.
    fn hand_zone_section(&self, reached: &[&str]) -> String {
        let mut out = String::new();
        let by_hand: Vec<(&String, &HandZone)> = self
            .hand_zones
            .iter()
            .filter(|(folder, zone)| {
                !reached.contains(&folder.as_str()) && (zone.index || !zone.notes.is_empty())
            })
            .collect();
        if !by_hand.is_empty() {
            out.push_str("\n## 📝 Notes written by hand\n\n");
            for (folder, zone) in by_hand {
                let count = match zone.notes.len() {
                    1 => "1 note".to_string(),
                    n => format!("{n} notes"),
                };
                if zone.index {
                    out.push_str(&format!("- [[{folder}/_index|{folder}/]] — {count}\n"));
                } else {
                    let mut names: Vec<&str> = zone.notes.iter().map(String::as_str).collect();
                    names.sort_unstable();
                    let more = names.len().saturating_sub(MAX_HAND_NOTES);
                    let mut links: Vec<String> = names
                        .iter()
                        .take(MAX_HAND_NOTES)
                        .map(|name| format!("[[{name}]]"))
                        .collect();
                    if more > 0 {
                        links.push(format!("and {more} more"));
                    }
                    out.push_str(&format!("- {folder}/ — {count}: {}\n", links.join(", ")));
                }
            }
        }
        out
    }

    /// The reading path of a new contributor: a flow, then the most
    /// depended-upon crate, then its top type.
    fn reading_path(&self, flows: &[&Planned]) -> String {
        let mut out = String::new();
        let mut path: Vec<String> = Vec::new();
        if let Some(flow) = flows.first().and_then(|n| self.link(&n.id)) {
            path.push(flow);
        }
        let mut ranked: Vec<&Planned> = self
            .plan
            .notes
            .iter()
            .filter(|n| matches!(n.subject, Subject::Crate(_)))
            .collect();
        ranked.sort_by(|a, b| {
            let used = |n: &Planned| self.used_by.get(&n.id).map(|m| m.len()).unwrap_or(0);
            used(b).cmp(&used(a)).then(a.title.cmp(&b.title))
        });
        if let Some(top) = ranked.first() {
            path.extend(self.link(&top.id));
            let mut types: Vec<&Planned> = self
                .plan
                .notes
                .iter()
                .filter(|n| matches!(&n.subject, Subject::Type(_)) && n.dir.starts_with(&top.dir))
                .collect();
            types.sort_by(|a, b| {
                let rank = |n: &Planned| match &n.subject {
                    Subject::Type(q) => self.repo.subtree_rank(q),
                    _ => 0.0,
                };
                rank(b).total_cmp(&rank(a)).then(a.title.cmp(&b.title))
            });
            path.extend(types.first().and_then(|n| self.link(&n.id)));
        }
        path.extend(self.link("ops:build"));
        if path.len() >= 2 {
            out.push_str(&format!(
                "\n## 🎯 Reading paths\n\n**New contributor:** {}\n",
                path.join(" → ")
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn the_notes_by_folder_are_the_ones_a_pass_over_all_notes_finds() {
        let dir = crate::plan::tests::sample_repo();
        let facts = cl_parse::scan_repo(dir.path()).unwrap();
        let repo = Repo::at(dir.path(), &facts, &[]);
        let plan = crate::plan::plan(&repo, &HashMap::new(), &HashSet::new());
        let dirs = Dirs::new(&plan);
        let folders: BTreeSet<&str> = plan.notes.iter().map(|n| n.dir.as_str()).collect();
        assert!(
            folders.iter().any(|d| d.matches('/').count() >= 2),
            "{folders:?}"
        );
        let ids = |notes: &[&Planned]| notes.iter().map(|n| n.id.clone()).collect::<Vec<_>>();
        for dir in folders.iter().copied().chain(["", "missing"]) {
            let in_dir: Vec<&Planned> = plan.notes.iter().filter(|n| n.dir == dir).collect();
            assert_eq!(ids(dirs.in_dir(dir)), ids(&in_dir), "{dir}");
            let prefix = format!("{dir}/");
            let maps: Vec<&Planned> = plan
                .notes
                .iter()
                .filter(|n| {
                    n.kind == NoteKind::Index
                        && n.dir.starts_with(&prefix)
                        && !n.dir[prefix.len()..].contains('/')
                })
                .collect();
            let child_maps = dirs.child_maps.get(dir).map_or(&[][..], Vec::as_slice);
            assert_eq!(ids(child_maps), ids(&maps), "{dir}");
            let below = plan
                .notes
                .iter()
                .filter(|m| {
                    (m.dir == dir || m.dir.starts_with(&prefix)) && m.kind != NoteKind::Index
                })
                .count();
            assert_eq!(dirs.below.get(dir).copied().unwrap_or(0), below, "{dir}");
        }
    }
}
