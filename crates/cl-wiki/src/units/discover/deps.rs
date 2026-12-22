//! The last step of discovery: which unit depends on which.

use std::collections::{BTreeSet, HashMap, HashSet};

use cw_core::EdgeKind;
use cw_parse::parse_go_mod;

use super::super::xml::{xml_attribute, xml_elements};
use super::super::{Units, parent_dir, resolve_relative};
use super::{Build, Ctx};

impl Ctx<'_> {
    /// Fill in what each unit depends on, and say which units are done
    /// with their imports.
    pub(super) fn link_units(&self, build: Build) -> Units {
        let Build {
            mut units,
            go_unit_paths,
            c_unit_of_target,
            ..
        } = build;
        let project_deps = csharp_deps(&units);
        let go_deps = go_deps(&units, &go_unit_paths);
        units.c_tests = !self.cmake.tests.is_empty()
            || units.tests.iter().any(|f| {
                self.lang_of
                    .get(f.as_str())
                    .is_some_and(|l| l.is_c_family())
            });
        let c_deps = self.c_deps(&units, &c_unit_of_target);
        let mut referencing: HashSet<usize> = HashSet::new();
        for (index, names) in project_deps.into_iter().chain(go_deps).chain(c_deps) {
            referencing.insert(index);
            units.list[index].deps = names;
        }
        self.js_deps(&mut units);
        self.import_deps(&mut units, &referencing);
        units
    }

    /// A target depends on the targets of the repository it links.
    fn c_deps(
        &self,
        units: &Units,
        c_unit_of_target: &HashMap<String, usize>,
    ) -> Vec<(usize, Vec<String>)> {
        let mut c_deps: Vec<(usize, Vec<String>)> = Vec::new();
        for target in &self.cmake.targets {
            let Some(&from) = c_unit_of_target.get(&target.name) else {
                continue;
            };
            let mut names: Vec<String> = Vec::new();
            for link in &target.links {
                if let Some(&to) = c_unit_of_target.get(link)
                    && to != from
                    && !names.contains(&units.list[to].name)
                {
                    names.push(units.list[to].name.clone());
                }
            }
            if !names.is_empty() {
                c_deps.push((from, names));
            }
        }
        c_deps
    }

    /// A package depends on the packages of the repository its `package.json`
    /// names: `workspace:*`, or a version of a package that is in the repository.
    fn js_deps(&self, units: &mut Units) {
        let by_package_name: HashMap<String, usize> = units
            .list
            .iter()
            .enumerate()
            .filter(|(_, u)| u.pm.is_some())
            .filter_map(|(i, u)| Some((self.js_repo.package_at(&u.dir)?.name.clone(), i)))
            .filter(|(name, _)| !name.is_empty())
            .collect();
        for index in 0..units.list.len() {
            if units.list[index].pm.is_none() {
                continue;
            }
            let Some(package) = self.js_repo.package_at(&units.list[index].dir) else {
                continue;
            };
            for (name, _) in package.dependencies() {
                if let Some(&to) = by_package_name.get(&name)
                    && to != index
                {
                    let target = units.list[to].name.clone();
                    if !units.list[index].deps.contains(&target) {
                        units.list[index].deps.push(target);
                    }
                }
            }
        }
    }

    /// A unit depends on the units whose files its own files import.
    fn import_deps(&self, units: &mut Units, referencing: &HashSet<usize>) {
        let mut deps: BTreeSet<(usize, usize)> = BTreeSet::new();
        for edge in self
            .facts
            .edges
            .iter()
            .filter(|e| e.kind == EdgeKind::Imports)
        {
            let unit = |node: &str| {
                node.strip_prefix("file:")
                    .and_then(|f| units.by_file.get(f))
                    .copied()
            };
            if let (Some(from), Some(to)) = (unit(&edge.src), unit(&edge.dst))
                && from != to
                && !referencing.contains(&from)
            {
                deps.insert((from, to));
            }
        }
        for (from, to) in deps {
            let name = units.list[to].name.clone();
            if !units.list[from].deps.contains(&name) {
                units.list[from].deps.push(name);
            }
        }
    }
}

/// A C# project depends on the projects it references. One that names
/// none, or whose file was not read, is read from its imports like the
/// units of other languages.
fn csharp_deps(units: &Units) -> Vec<(usize, Vec<String>)> {
    let by_project: HashMap<String, usize> = units
        .list
        .iter()
        .enumerate()
        .filter_map(|(i, u)| Some((u.manifests.first()?.path.clone(), i)))
        .filter(|(path, _)| path.ends_with(".csproj"))
        .collect();
    let mut project_deps: Vec<(usize, Vec<String>)> = Vec::new();
    for (index, unit) in units.list.iter().enumerate() {
        let Some(project) = unit
            .manifests
            .first()
            .filter(|m| m.path.ends_with(".csproj"))
        else {
            continue;
        };
        let dir = parent_dir(&project.path);
        let mut names: Vec<String> = Vec::new();
        for (attributes, _) in xml_elements(&project.text, "ProjectReference") {
            let Some(target) = xml_attribute(attributes, "Include")
                .and_then(|include| resolve_relative(dir, &include))
            else {
                continue;
            };
            if let Some(&to) = by_project.get(&target)
                && to != index
                && !names.contains(&units.list[to].name)
            {
                names.push(units.list[to].name.clone());
            }
        }
        if !names.is_empty() {
            project_deps.push((index, names));
        }
    }
    project_deps
}

/// A Go module depends on the modules of the repository its `go.mod`
/// requires, or replaces by a path of this machine.
fn go_deps(units: &Units, go_unit_paths: &[(usize, String)]) -> Vec<(usize, Vec<String>)> {
    let by_path: HashMap<&str, usize> = go_unit_paths
        .iter()
        .map(|(i, path)| (path.as_str(), *i))
        .collect();
    let by_dir: HashMap<String, usize> = go_unit_paths
        .iter()
        .map(|(i, _)| (units.list[*i].dir.clone(), *i))
        .collect();
    let mut go_deps: Vec<(usize, Vec<String>)> = Vec::new();
    for (index, _) in go_unit_paths {
        let unit = &units.list[*index];
        let Some(go_mod) = unit
            .manifests
            .first()
            .filter(|m| m.path.ends_with("go.mod"))
            .map(|m| parse_go_mod(&m.text))
        else {
            continue;
        };
        let mut targets: Vec<usize> = go_mod
            .requires
            .iter()
            .filter_map(|r| by_path.get(r.path.as_str()).copied())
            .collect();
        for replace in &go_mod.replaces {
            if let Some(&to) = by_path.get(replace.old.as_str()) {
                targets.push(to);
            }
            if replace.new_version.is_empty()
                && let Some(dir) = resolve_relative(&unit.dir, &replace.new)
                && let Some(&to) = by_dir.get(&dir)
            {
                targets.push(to);
            }
        }
        let mut names: Vec<String> = Vec::new();
        for to in targets {
            let name = units.list[to].name.clone();
            if to != *index && !names.contains(&name) {
                names.push(name);
            }
        }
        if !names.is_empty() {
            go_deps.push((*index, names));
        }
    }
    go_deps
}
