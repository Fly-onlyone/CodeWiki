//! C# tests: the methods that carry a test framework's attribute, run by
//! `dotnet test` on the project nearest above the file, narrowed to the
//! file's test classes under VSTest.

use cw_core::{Language, Symbol, SymbolKind};

use super::{Env, ImpactedTestFile, TestCase, TestKind, TestLanguage};
use crate::units::{is_csharp_test_attribute, is_test_file, xml_attribute, xml_elements};

pub(super) struct CSharpTests;

impl CSharpTests {
    /// The project file of the folder nearest above `path`.
    fn project<'e>(env: &'e Env, path: &str) -> Option<&'e String> {
        let mut dir = path.rsplit_once('/').map_or("", |(d, _)| d);
        loop {
            if let Some(found) = env.projects.get(dir) {
                return Some(found);
            }
            if dir.is_empty() {
                return None;
            }
            dir = dir.rsplit_once('/').map_or("", |(d, _)| d);
        }
    }

    /// The types that stand outermost above the test methods of `path`: a
    /// filter on one matches the types nested in it too.
    fn test_types(env: &Env, path: &str) -> Vec<String> {
        let symbols = env.symbols_of(path);
        let mut out: Vec<String> = Vec::new();
        for symbol in symbols.iter().filter(|s| is_csharp_test(s)) {
            let mut owner = symbol.parent.as_deref();
            let mut outermost = None;
            while let Some(q) = owner {
                match env
                    .symbols_by_file
                    .get(path)
                    .and_then(|all| all.iter().find(|s| s.qualified == q))
                    .filter(|s| s.kind.is_type())
                {
                    Some(ty) => {
                        outermost = Some(ty.qualified.clone());
                        owner = ty.parent.as_deref();
                    }
                    None => break,
                }
            }
            if let Some(name) = outermost.map(|q| q.replace("::", "."))
                && !out.contains(&name)
            {
                out.push(name);
            }
        }
        out
    }
}

/// A test method: an attribute of a test framework on a method.
fn is_csharp_test(symbol: &Symbol) -> bool {
    symbol.kind == SymbolKind::Method && symbol.attrs.iter().any(|a| is_csharp_test_attribute(a))
}

impl TestLanguage for CSharpTests {
    /// The language this entry follows: C#.
    fn language(&self) -> Language {
        Language::CSharp
    }

    /// A file of a test project, or one named or placed as tests are.
    fn is_test_file(&self, env: &Env, path: &str) -> bool {
        is_test_file(path)
            || Self::project(env, path).is_some_and(|project| env.test_projects.contains(project))
    }

    /// The methods that carry a test framework's attribute, named `Class.method`.
    fn tests(&self, env: &Env, path: &str, _: &str) -> Vec<TestCase> {
        env.symbols_of(path)
            .iter()
            .filter(|s| is_csharp_test(s))
            .map(|s| TestCase {
                name: format!(
                    "{}.{}",
                    s.parent
                        .as_deref()
                        .and_then(|p| p.rsplit("::").next())
                        .unwrap_or(""),
                    s.name
                ),
                line: s.start_line,
            })
            .collect()
    }

    /// One run for each project, over every class of its impacted files; a
    /// file whose command names no class makes the run the whole project.
    fn commands(&self, files: &[&ImpactedTestFile]) -> Vec<String> {
        // Project command -> the classes to run, or `None` for all of them.
        let mut runs: Vec<(String, Option<Vec<String>>)> = Vec::new();
        for file in files.iter().filter(|f| !f.command.is_empty()) {
            let (base, filter) = match file.command.split_once(" --filter \"") {
                Some((base, rest)) => (
                    base.to_string(),
                    Some(
                        rest.trim_end_matches('"')
                            .split('|')
                            .map(str::to_string)
                            .collect::<Vec<_>>(),
                    ),
                ),
                None => (file.command.clone(), None),
            };
            match runs.iter_mut().find(|(known, _)| *known == base) {
                Some((_, known)) => {
                    *known = match (known.take(), filter) {
                        (Some(mut have), Some(more)) => {
                            for part in more {
                                if !have.contains(&part) {
                                    have.push(part);
                                }
                            }
                            Some(have)
                        }
                        _ => None,
                    };
                }
                None => runs.push((base, filter)),
            }
        }
        runs.into_iter()
            .map(|(base, filter)| match filter {
                Some(parts) => format!("{base} --filter \"{}\"", parts.join("|")),
                None => base,
            })
            .collect()
    }

    /// `dotnet test <project>`, narrowed to the test classes of the file
    /// when the project runs under VSTest, whose `--filter` is the same in
    /// xunit, NUnit and MSTest. A project on Microsoft.Testing.Platform has
    /// another filter syntax, so it runs whole.
    fn command(&self, env: &Env, path: &str, _: TestKind, _: &[TestCase]) -> String {
        let Some(project) = Self::project(env, path) else {
            return String::new();
        };
        let quoted = |p: &str| {
            if p.contains(' ') {
                format!("\"{p}\"")
            } else {
                p.to_string()
            }
        };
        let mut command = format!("dotnet test {}", quoted(project));
        let platform = env
            .read("global.json")
            .is_some_and(|text| text.contains("Microsoft.Testing.Platform"));
        let vstest = !platform
            && env.read(project).is_some_and(|text| {
                xml_elements(&text, "PackageReference")
                    .iter()
                    .filter_map(|(attributes, _)| xml_attribute(attributes, "Include"))
                    .any(|id| id.eq_ignore_ascii_case("Microsoft.NET.Test.Sdk"))
            });
        let types = Self::test_types(env, path);
        if vstest && !types.is_empty() {
            let filter: Vec<String> = types
                .iter()
                .map(|t| format!("FullyQualifiedName~{t}"))
                .collect();
            command.push_str(&format!(" --filter \"{}\"", filter.join("|")));
        }
        command
    }
}
