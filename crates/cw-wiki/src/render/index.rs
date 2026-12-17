//! The operations note, the index of each folder and the home note.

use super::*;

impl RenderCtx<'_> {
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
            .plan
            .notes
            .iter()
            .filter(|n| n.dir == dir && !matches!(n.kind, NoteKind::Index | NoteKind::Home))
            .collect();
        notes.sort_by_key(|a| a.title.to_lowercase());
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
        let prefix = format!("{dir}/");
        let folders: Vec<String> = self
            .plan
            .notes
            .iter()
            .filter(|n| {
                n.kind == NoteKind::Index
                    && n.dir.starts_with(&prefix)
                    && !n.dir[prefix.len()..].contains('/')
            })
            .filter_map(|n| {
                let count = self
                    .plan
                    .notes
                    .iter()
                    .filter(|m| {
                        (m.dir == n.dir || m.dir.starts_with(&format!("{}/", n.dir)))
                            && !matches!(m.kind, NoteKind::Index)
                    })
                    .count();
                Some(format!("- {} — {count} notes", self.link(&n.id)?))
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
            "A graph-linked tour of the codebase, mapped at file level: its projects, its folders and the files in them."
                .to_string()
        } else if self.repo.units.list.is_empty() {
            "A graph-linked tour of the repository.".to_string()
        } else {
            format!(
                "A graph-linked tour of the codebase. **Start with the architecture flows**, then drill into {}, modules and patterns.",
                if self.repo.units.all_rust() {
                    "crates"
                } else {
                    "packages"
                }
            )
        };
        out.push_str(&format!(
            "# {} — Knowledge Vault\n\n{tour}\n\n> {}\n",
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
            notes.sort_by(|a, b| a.title.cmp(&b.title));
            notes
        };
        let zone_link = |zone: &str, label: &str| -> Option<String> {
            let entry = self.registry.by_id(&format!("index:{zone}"))?;
            let stem = entry.path.strip_suffix(".md").unwrap_or(&entry.path);
            Some(format!("[[{stem}|{label}]]"))
        };

        let flows = in_zone(ZONE_ARCHITECTURE);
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
                    out.push_str(&format!(
                        "- [[{dir}/_index|{}/]] — {}\n",
                        title_safe(package),
                        lower_first(summary)
                    ));
                    if !reached.contains(&ZONE_CORE) {
                        reached.push(ZONE_CORE);
                    }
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
