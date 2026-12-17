//! The architecture flows: how the crates depend on each other, and what an entry point calls.

use super::*;

impl RenderCtx<'_> {
    pub(super) fn render_crate_flow(&self, doc: &mut Doc, note: &Planned) {
        let crates = &self.repo.units.list;
        let rust = self.repo.units.all_rust();
        doc.section(
            "Source",
            note.sources
                .iter()
                .map(|s| format!("- {} — declares dependencies", path_span(s)))
                .collect::<Vec<_>>()
                .join("\n"),
        );
        let index: HashMap<&str, usize> = crates
            .iter()
            .enumerate()
            .map(|(i, c)| (c.name.as_str(), i))
            .collect();
        let mut diagram = String::from("```mermaid\nflowchart LR\n");
        for (i, c) in crates.iter().enumerate() {
            let plain = c
                .package
                .chars()
                .all(|ch| ch.is_alphanumeric() || matches!(ch, '-' | '_'));
            if plain {
                diagram.push_str(&format!("    n{i}[{}]\n", c.package));
            } else {
                diagram.push_str(&format!(
                    "    n{i}[\"{}\"]\n",
                    c.package.replace(['"', '[', ']'], " ")
                ));
            }
        }
        let mut dependents: HashMap<&str, usize> = HashMap::new();
        let mut internal_deps: HashMap<&str, usize> = HashMap::new();
        for (i, c) in crates.iter().enumerate() {
            for dep in &c.deps {
                if let Some(&j) = index.get(dep.as_str()) {
                    diagram.push_str(&format!("    n{i} --> n{j}\n"));
                    *dependents.entry(dep.as_str()).or_default() += 1;
                    *internal_deps.entry(c.name.as_str()).or_default() += 1;
                }
            }
        }
        diagram.push_str("```");
        let names = |pick: &dyn Fn(&str) -> bool| -> Vec<String> {
            crates
                .iter()
                .filter(|c| pick(&c.name))
                .map(|c| path_span(&c.package))
                .collect()
        };
        let foundations = names(&|n| !internal_deps.contains_key(n) && dependents.contains_key(n));
        let tops = names(&|n| !dependents.contains_key(n) && internal_deps.contains_key(n));
        let csharp = crates.iter().any(|c| c.language == Language::CSharp);
        let go = crates.iter().any(|c| c.language == Language::Go);
        let mut prose = vec![if rust {
            "An arrow points from a crate to a crate it depends on.".to_string()
        } else if go {
            let mut declaring: Vec<String> = Vec::new();
            if csharp || crates.iter().any(|c| c.is_rust()) {
                declaring.push("Rust crates".to_string());
            }
            if csharp {
                declaring.push("C# projects".to_string());
            }
            declaring.push("Go modules".to_string());
            format!(
                "An arrow points from a package to a package it depends on. {} declare their dependencies; for other languages they are read from imports.",
                join_and(&declaring)
            )
        } else if csharp {
            "An arrow points from a package to a package it depends on. Rust crates and C# projects declare their dependencies; for other languages they are read from imports.".to_string()
        } else {
            "An arrow points from a package to a package it depends on. Rust crates declare their dependencies; for other languages they are read from imports.".to_string()
        }];
        if !foundations.is_empty() {
            prose.push(if rust {
                format!(
                    "Foundations with no workspace dependencies: {}.",
                    join_and(&foundations)
                )
            } else {
                format!(
                    "Foundations that depend on no other package here: {}.",
                    join_and(&foundations)
                )
            });
        }
        if !tops.is_empty() {
            prose.push(format!(
                "Nothing in the {} depends on {}.",
                if rust { "workspace" } else { "repository" },
                join_and(&tops)
            ));
        }
        doc.section("How it works", format!("{diagram}\n\n{}", prose.join(" ")));
        let links: Vec<String> = crates
            .iter()
            .filter_map(|c| {
                let link = self.link(&format!("crate:{}", c.name))?;
                let count = dependents.get(c.name.as_str()).copied().unwrap_or(0);
                let s = if count == 1 { "" } else { "s" };
                Some(if rust {
                    format!("- {link} — used by {count} workspace crate{s}")
                } else {
                    format!("- {link} — used by {count} other package{s}")
                })
            })
            .collect();
        doc.section("Depends on", links.join("\n"));
        doc.section("See also", self.see_also(&[]));
    }

    pub(super) fn render_startup_flow(
        &self,
        doc: &mut Doc,
        note: &Planned,
        entry: &str,
        messages: &[crate::plan::FlowMessage],
    ) {
        doc.section(
            "Source",
            note.sources
                .iter()
                .map(|s| format!("- {} — entry point", path_span(s)))
                .collect::<Vec<_>>()
                .join("\n"),
        );
        let mut participants: Vec<&str> = Vec::new();
        for m in messages {
            for id in [m.from.as_str(), m.to.as_str()] {
                if !participants.contains(&id) {
                    participants.push(id);
                }
            }
        }
        let alias = |id: &str| {
            format!(
                "p{}",
                participants.iter().position(|p| *p == id).unwrap_or(0)
            )
        };
        let mut diagram = String::from("```mermaid\nsequenceDiagram\n    autonumber\n");
        for id in &participants {
            diagram.push_str(&format!(
                "    participant {} as {}\n",
                alias(id),
                self.name(id)
            ));
        }
        for m in messages {
            diagram.push_str(&format!(
                "    {}->>{}: {}\n",
                alias(&m.from),
                alias(&m.to),
                m.label
            ));
        }
        diagram.push_str("```");
        let label = self.entry_label(entry);
        let limit = if self
            .repo
            .symbols
            .get(entry)
            .is_none_or(|s| Language::from_path(&s.file) == Language::Rust)
        {
            "Calls reached through trait objects or macros do not appear."
        } else {
            "Calls on values whose type is not known before the program runs may be missing."
        };
        doc.section(
            "How it works",
            format!(
                "{diagram}\n\nThe sequence follows resolved calls outward from `{label}`, keeping only calls that cross from one documented part into another. {limit}"
            ),
        );
        let links: Vec<String> = participants
            .iter()
            .filter_map(|id| self.link(id))
            .map(|l| format!("- {l}"))
            .collect();
        doc.section("Depends on", links.join("\n"));
        doc.section("See also", self.see_also(&[self.link("flow:crates")]));
    }
}
