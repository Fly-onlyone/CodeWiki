//! The commands that build, check and test a repository, read off its build
//! files, each with what it does. The operations note prints them in this
//! order; a step of continuous integration is labelled with the same words.

use cw_core::Language;
use cw_parse::PmInfo;

use crate::plan::Repo;
use crate::units::{Unit, is_test_file};

/// What a command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Label {
    Build,
    Test,
    Lint,
    Format,
    Package,
}

/// One command line and what it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Command {
    pub(crate) line: String,
    /// `None` for a command that installs dependencies or runs the program.
    pub(crate) label: Option<Label>,
}

impl Command {
    fn new(line: impl Into<String>, label: Option<Label>) -> Self {
        Self {
            line: line.into(),
            label,
        }
    }
}

/// Programs, the first word after them that is no flag, and what the
/// command does; a word of `None` stands for any. These are the commands
/// [`operations`] and the test map print.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "no step of continuous integration is labelled yet"
    )
)]
const LABELS: [(&str, Option<&str>, Label); 31] = [
    ("cargo", Some("build"), Label::Build),
    ("cargo", Some("test"), Label::Test),
    ("cargo", Some("fmt"), Label::Format),
    ("cargo", Some("clippy"), Label::Lint),
    ("cargo", Some("deny"), Label::Lint),
    ("python", Some("pytest"), Label::Test),
    ("pytest", None, Label::Test),
    ("npm", Some("build"), Label::Build),
    ("npm", Some("test"), Label::Test),
    ("npm", Some("lint"), Label::Lint),
    ("pnpm", Some("build"), Label::Build),
    ("pnpm", Some("test"), Label::Test),
    ("pnpm", Some("lint"), Label::Lint),
    ("yarn", Some("build"), Label::Build),
    ("yarn", Some("test"), Label::Test),
    ("yarn", Some("lint"), Label::Lint),
    ("bun", Some("build"), Label::Build),
    ("bun", Some("test"), Label::Test),
    ("bun", Some("lint"), Label::Lint),
    ("dotnet", Some("build"), Label::Build),
    ("dotnet", Some("test"), Label::Test),
    ("go", Some("build"), Label::Build),
    ("go", Some("test"), Label::Test),
    ("cmake", None, Label::Build),
    ("ctest", None, Label::Test),
    ("mvn", Some("package"), Label::Package),
    ("mvn", Some("test"), Label::Test),
    ("gradle", Some("build"), Label::Build),
    ("gradle", Some("test"), Label::Test),
    ("./gradlew", Some("build"), Label::Build),
    ("./gradlew", Some("test"), Label::Test),
];

/// What a command does, told by its program and the first word after it
/// that is no flag (`cargo test --workspace` is `cargo`, `test`); for a
/// package manager's `run`, the word is the script's name (`npm run build`
/// is `npm`, `build`). `None` for a command none of the build files this
/// module reads would print, and for one that installs or runs.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "no step of continuous integration is labelled yet"
    )
)]
pub(crate) fn label_of(program: &str, first_word: &str) -> Option<Label> {
    LABELS
        .iter()
        .find(|(p, word, _)| *p == program && word.is_none_or(|w| w == first_word))
        .map(|(_, _, label)| *label)
}

/// The commands of the operations note, in its order: Cargo's when the
/// repository has a crate, then each other unit's, each line once.
/// `sources` are the note's source files.
pub(crate) fn operations(repo: &Repo, sources: &[String]) -> Vec<Command> {
    let mut commands: Vec<Command> = Vec::new();
    if repo.units.list.iter().any(|u| u.is_rust()) {
        commands.extend([
            Command::new("cargo build --workspace", Some(Label::Build)),
            Command::new("cargo test --workspace", Some(Label::Test)),
            Command::new("cargo fmt --all", Some(Label::Format)),
            Command::new(
                "cargo clippy --workspace --all-targets -- -D warnings",
                Some(Label::Lint),
            ),
        ]);
        if sources.iter().any(|s| s == "deny.toml") {
            commands.push(Command::new("cargo deny check", Some(Label::Lint)));
        }
    }
    for unit in repo.units.list.iter().filter(|u| !u.is_rust()) {
        for command in unit_commands(repo, unit) {
            if !commands.iter().any(|c| c.line == command.line) {
                commands.push(command);
            }
        }
    }
    commands
}

/// Commands that install, run and test a unit written in another
/// language than Rust, read off its build files and entry points.
fn unit_commands(repo: &Repo, unit: &Unit) -> Vec<Command> {
    let quote = |path: &str| {
        if path.contains(' ') {
            format!("\"{path}\"")
        } else {
            path.to_string()
        }
    };
    let file_name = |path: &str| path.rsplit('/').next().unwrap_or(path).to_string();
    let dir_of = |path: &str| path.rsplit_once('/').map_or("", |(d, _)| d).to_string();
    let mut out: Vec<Command> = Vec::new();
    match unit.language {
        Language::Python => {
            let mut project = None;
            for m in &unit.manifests {
                let name = file_name(&m.path);
                if name.starts_with("requirements") {
                    out.push(Command::new(
                        format!("python -m pip install -r {}", quote(&m.path)),
                        None,
                    ));
                } else if matches!(name.as_str(), "pyproject.toml" | "setup.py") {
                    project = Some(dir_of(&m.path));
                }
            }
            if let Some(dir) = project {
                out.push(Command::new(
                    format!(
                        "python -m pip install -e {}",
                        if dir.is_empty() {
                            ".".to_string()
                        } else {
                            quote(&dir)
                        }
                    ),
                    None,
                ));
            }
            for entry in unit.entries.iter().take(1) {
                let Some(symbol) = repo.symbols.get(entry.symbol.as_str()) else {
                    continue;
                };
                let line = match symbol.qualified.strip_suffix("::__main__") {
                    Some(package) => format!("python -m {}", package.replace("::", ".")),
                    None => format!("python {}", quote(&symbol.file)),
                };
                out.push(Command::new(line, None));
            }
            let tested = repo
                .facts
                .files
                .iter()
                .any(|f| f.language == Language::Python && is_test_file(&f.path));
            if tested {
                out.push(Command::new("python -m pytest", Some(Label::Test)));
            }
        }
        Language::TypeScript | Language::JavaScript => {
            if unit.manifests.is_empty() {
                return out;
            }
            let pm = unit.pm.clone().unwrap_or_else(|| PmInfo::plain(&unit.dir));
            out.push(Command::new(crate::pm::install(&pm), None));
            for (script, label) in [
                ("build", Some(Label::Build)),
                ("test", Some(Label::Test)),
                ("lint", Some(Label::Lint)),
                ("start", None),
            ] {
                if unit.scripts.iter().any(|s| s == script) {
                    out.push(Command::new(
                        crate::pm::run_script(&pm, &unit.dir, script),
                        label,
                    ));
                }
            }
        }
        Language::CSharp => {
            // One solution builds and tests every project; without one
            // each project does.
            let solution = repo
                .facts
                .files
                .iter()
                .map(|f| f.path.as_str())
                .filter(|p| p.ends_with(".sln") || p.ends_with(".slnx"))
                .filter(|p| {
                    let dir = dir_of(p);
                    dir.is_empty() || unit.dir == dir || unit.dir.starts_with(&format!("{dir}/"))
                })
                .min_by_key(|p| (p.matches('/').count(), p.len()));
            let project = unit
                .manifests
                .first()
                .filter(|m| m.path.ends_with(".csproj"));
            match (solution, project) {
                (Some(solution), _) => {
                    out.push(Command::new(
                        format!("dotnet build {}", quote(solution)),
                        Some(Label::Build),
                    ));
                    if repo.units.list.iter().any(|u| u.tests) {
                        out.push(Command::new(
                            format!("dotnet test {}", quote(solution)),
                            Some(Label::Test),
                        ));
                    }
                }
                (None, Some(project)) => {
                    out.push(Command::new(
                        format!("dotnet build {}", quote(&project.path)),
                        Some(Label::Build),
                    ));
                    if unit.tests {
                        out.push(Command::new(
                            format!("dotnet test {}", quote(&project.path)),
                            Some(Label::Test),
                        ));
                    }
                }
                (None, None) => {}
            }
            if let Some(project) = project
                && !unit.entries.is_empty()
            {
                out.push(Command::new(
                    format!("dotnet run --project {}", quote(&project.path)),
                    None,
                ));
            }
        }
        Language::Go => {
            if !unit
                .manifests
                .first()
                .is_some_and(|m| m.path.ends_with("go.mod"))
            {
                return out;
            }
            // `-C` runs the command in the module's folder, so that every
            // command runs from the repository root.
            let from = if unit.dir.is_empty() {
                String::new()
            } else {
                format!(" -C {}", quote(&unit.dir))
            };
            out.push(Command::new(
                format!("go build{from} ./..."),
                Some(Label::Build),
            ));
            let tested = repo.facts.files.iter().any(|f| {
                f.path.ends_with("_test.go")
                    && repo
                        .units
                        .of_file(&f.path)
                        .is_some_and(|u| u.name == unit.name)
            });
            if tested {
                out.push(Command::new(
                    format!("go test{from} ./..."),
                    Some(Label::Test),
                ));
            }
            for entry in &unit.entries {
                let Some(symbol) = repo.symbols.get(entry.symbol.as_str()) else {
                    continue;
                };
                let folder = dir_of(&symbol.file);
                let relative = folder
                    .strip_prefix(unit.dir.as_str())
                    .unwrap_or(&folder)
                    .trim_start_matches('/');
                let line = if relative.is_empty() {
                    format!("go run{from} .")
                } else {
                    format!("go run{from} ./{}", quote(relative))
                };
                out.push(Command::new(line, None));
            }
        }
        Language::C | Language::Cpp => {
            // CMake builds in a folder next to the sources. Presets name
            // a folder of their own (`binaryDir`), so no command here
            // follows them: the reader sees `CMakePresets.json` among the
            // sources, and the commands that follow assume `build`.
            if !unit
                .manifests
                .iter()
                .any(|m| file_name(&m.path) == "CMakeLists.txt")
            {
                return out;
            }
            out.push(Command::new("cmake -S . -B build", Some(Label::Build)));
            out.push(Command::new("cmake --build build", Some(Label::Build)));
            if repo.units.c_tests() {
                out.push(Command::new("ctest --test-dir build", Some(Label::Test)));
            }
        }
        Language::Java | Language::Kotlin => {
            for m in &unit.manifests {
                let dir = dir_of(&m.path);
                if file_name(&m.path) == "pom.xml" {
                    let line = if dir.is_empty() {
                        "mvn package".to_string()
                    } else {
                        format!("mvn -f {} package", quote(&m.path))
                    };
                    out.push(Command::new(line, Some(Label::Package)));
                } else {
                    let wrapper = repo.facts.files.iter().any(|f| f.path == "gradlew");
                    let gradle = if wrapper { "./gradlew" } else { "gradle" };
                    let line = if dir.is_empty() {
                        format!("{gradle} build")
                    } else {
                        format!("{gradle} -p {} build", quote(&dir))
                    };
                    out.push(Command::new(line, Some(Label::Build)));
                }
            }
        }
        _ => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_is_labelled_by_its_program_and_first_word() {
        for (program, word, label) in [
            ("cargo", "build", Label::Build),
            ("cargo", "test", Label::Test),
            ("cargo", "clippy", Label::Lint),
            ("cargo", "deny", Label::Lint),
            ("cargo", "fmt", Label::Format),
            ("npm", "test", Label::Test),
            ("pnpm", "build", Label::Build),
            ("yarn", "lint", Label::Lint),
            ("python", "pytest", Label::Test),
            ("dotnet", "test", Label::Test),
            ("go", "build", Label::Build),
            ("cmake", "build", Label::Build),
            ("ctest", "build", Label::Test),
            ("mvn", "package", Label::Package),
            ("./gradlew", "build", Label::Build),
            ("gradle", "test", Label::Test),
        ] {
            assert_eq!(label_of(program, word), Some(label), "{program} {word}");
        }
        for (program, word) in [
            ("cargo", "run"),
            ("npm", "install"),
            ("python", "pip"),
            ("go", "run"),
            ("make", "all"),
            ("echo", "test"),
        ] {
            assert_eq!(label_of(program, word), None, "{program} {word}");
        }
    }
}
