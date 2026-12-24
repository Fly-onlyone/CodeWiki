//! The commands that build, check and test a repository, read off its build
//! files, each with what it does. The operations note prints them in this
//! order; a step of continuous integration is labelled with the same words.

use std::collections::{BTreeSet, HashSet};

use cl_core::Language;
use cl_parse::PmInfo;

use crate::plan::Repo;
use crate::suites::unit_of_file;
use crate::testmap::TestFile;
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

impl Label {
    /// The word a note uses for the label.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Build => "build",
            Self::Test => "test",
            Self::Lint => "lint",
            Self::Format => "format",
            Self::Package => "package",
        }
    }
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
/// command does; a word of `None` stands for any. They cover the commands
/// [`operations`] prints and the commands the test map derives, but for two
/// kinds that [`label_of_line`] leaves unlabelled: a test program the build
/// made (`./build/tests/geo_tests --gtest_filter=…`) and `node --test`.
const LABELS: [(&str, Option<&str>, Label); 37] = [
    ("cargo", Some("build"), Label::Build),
    ("cargo", Some("test"), Label::Test),
    ("cargo", Some("fmt"), Label::Format),
    ("cargo", Some("clippy"), Label::Lint),
    ("cargo", Some("deny"), Label::Lint),
    ("python", Some("pytest"), Label::Test),
    ("python", Some("unittest"), Label::Test),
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
    ("vitest", None, Label::Test),
    ("jest", None, Label::Test),
    ("mocha", None, Label::Test),
    ("ava", None, Label::Test),
    ("playwright", Some("test"), Label::Test),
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

/// The flags of a program that take the next word as their value, before
/// its first word: `npm --prefix web run build`, `mvn -f java/pom.xml
/// package`, `gradle -p kt build`, `go build -C svc ./...`.
const VALUE_FLAGS: [(&str, &[&str]); 9] = [
    ("cargo", &["--manifest-path", "--config", "-Z", "-C"]),
    ("npm", &["--prefix", "-w", "--workspace"]),
    ("pnpm", &["--filter", "-F", "-C", "--dir"]),
    ("yarn", &["--cwd"]),
    ("bun", &["--filter", "--cwd"]),
    (
        "mvn",
        &[
            "-f",
            "--file",
            "-pl",
            "--projects",
            "-P",
            "-s",
            "--settings",
        ],
    ),
    ("gradle", &["-p", "--project-dir", "-x", "--exclude-task"]),
    (
        "./gradlew",
        &["-p", "--project-dir", "-x", "--exclude-task"],
    ),
    ("go", &["-C"]),
];

/// Programs that run another program's command line after a word of their
/// own: `uv run pytest`, `poetry run python -m unittest`.
const RUNNERS: [&str; 4] = ["uv", "poetry", "pdm", "hatch"];

/// The package managers, which run a script by `run <script>` and a
/// program of the dependencies by `exec`.
const MANAGERS: [&str; 4] = ["npm", "pnpm", "yarn", "bun"];

/// What a command does, told by its program and the first word after it
/// that is no flag (`cargo test --workspace` is `cargo`, `test`); for a
/// package manager's `run`, the word is the script's name (`npm run build`
/// is `npm`, `build`). `None` for a command [`LABELS`] does not hold, and
/// for one that installs or runs.
pub(crate) fn label_of(program: &str, first_word: &str) -> Option<Label> {
    LABELS
        .iter()
        .find(|(p, word, _)| *p == program && word.is_none_or(|w| w == first_word))
        .map(|(_, _, label)| *label)
}

/// What a whole command line does, as [`label_of`] tells it once the line
/// is taken apart: flags and the values of the flags in [`VALUE_FLAGS`] are
/// skipped, a package manager's `run <script>` is the script, `exec`,
/// `npx`, `bunx` and the runners of [`RUNNERS`] give way to the program
/// they run, and leading `cd <folder> &&` steps are dropped. A Gradle task
/// is its last part (`:app:test` is `test`), and the test tasks of a source
/// set (`jvmTest`, `allTests`) are `test`. Any other chaining (`&&` after a
/// step that is no `cd`, `;`, `|`) gives `None`: such a line does more than
/// one thing.
pub(crate) fn label_of_line(line: &str) -> Option<Label> {
    let words = words_of(line);
    let steps: Vec<&[String]> = words.split(|w| w == "&&").collect();
    let (last, before) = steps.split_last()?;
    if before.iter().any(|step| step.len() != 2 || step[0] != "cd")
        || last.iter().any(|w| matches!(w.as_str(), ";" | "|" | "||"))
    {
        return None;
    }
    label_of_words(last)
}

/// The words of a command line, a quoted part one word without its quotes.
pub(crate) fn words_of(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quote: Option<char> = None;
    let mut started = false;
    for c in line.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => word.push(c),
            (None, '"' | '\'') => {
                quote = Some(c);
                started = true;
            }
            (None, c) if c.is_whitespace() => {
                if started {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            (None, c) => {
                word.push(c);
                started = true;
            }
        }
    }
    if started {
        words.push(word);
    }
    words
}

/// Where the first word of `words` that is no flag is, skipping the values
/// of `program`'s flags in [`VALUE_FLAGS`].
fn first_word(program: &str, words: &[String]) -> Option<usize> {
    let valued: &[&str] = VALUE_FLAGS
        .iter()
        .find(|(p, _)| *p == program)
        .map_or(&[], |(_, flags)| flags);
    let mut at = 0;
    while let Some(word) = words.get(at) {
        if !word.starts_with('-') && !word.starts_with('+') {
            return Some(at);
        }
        at += if valued.contains(&word.as_str()) {
            2
        } else {
            1
        };
    }
    None
}

fn label_of_words(words: &[String]) -> Option<Label> {
    let (program, rest) = without_prefixes(words).split_first()?;
    // The wrapper script is named with or without its folder.
    let program = match program.as_str() {
        "gradlew" => "./gradlew",
        program => program,
    };
    let Some(at) = first_word(program, rest) else {
        let asks = rest.iter().any(|w| {
            matches!(w.as_str(), "--version" | "--help" | "-h") || (w == "-V" && program != "ctest")
        });
        return if asks { None } else { label_of(program, "") };
    };
    let word = rest[at].as_str();
    let after = &rest[at + 1..];
    match (program, word) {
        ("npx" | "bunx", _) => label_of_words(&rest[at..]),
        (runner, "run") if RUNNERS.contains(&runner) => label_of_words(after),
        (manager, "exec") if MANAGERS.contains(&manager) => match after {
            [dashes, program @ ..] if dashes == "--" => label_of_words(program),
            _ => label_of_words(after),
        },
        (manager, "run") if MANAGERS.contains(&manager) => {
            let script = first_word(manager, after)?;
            label_of(manager, &after[script])
        }
        // `yarn workspace <name> <command>`, and `yarn <program>` for a
        // program of the dependencies.
        ("yarn", "workspace") => {
            let command: Vec<String> = std::iter::once("yarn".to_string())
                .chain(after.iter().skip(1).cloned())
                .collect();
            label_of_words(&command)
        }
        ("yarn", _) => label_of("yarn", word).or_else(|| label_of_words(&rest[at..])),
        ("gradle" | "./gradlew", task) => {
            let task = task.rsplit(':').next().unwrap_or(task);
            let task = if task == "allTests" || is_test_task(task) {
                "test"
            } else {
                task
            };
            label_of(program, task)
        }
        _ => label_of(program, word),
    }
}

/// Whether a Gradle task runs tests: it ends in `Test` (`jvmTest`,
/// `connectedAndroidTest`, `integrationTest`) or is `test` followed by a
/// capital (`testDebugUnitTest`), unless it only builds, packages or
/// publishes what the tests use.
fn is_test_task(task: &str) -> bool {
    const BUILDS: [&str; 8] = [
        "assemble",
        "compile",
        "bundle",
        "publish",
        "package",
        "install",
        "upload",
        "testClasses",
    ];
    if BUILDS.iter().any(|prefix| task.starts_with(prefix)) {
        return false;
    }
    (task.len() > 4 && task.ends_with("Test"))
        || task
            .strip_prefix("test")
            .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_uppercase()))
}

/// The words of a command without what only sets it up: `NAME=value`
/// words, `!`, and the wrappers `env`, `sudo`, `time`, `nohup` and
/// `xvfb-run` with their flags. What the label of a line and the unit it
/// points at are read from.
pub(crate) fn without_prefixes(words: &[String]) -> &[String] {
    let mut rest = words;
    while let Some(first) = rest.first() {
        let flags: &[&str] = match first.as_str() {
            "env" => &["-u", "-C"],
            "time" | "nohup" => &[],
            "sudo" => &["-u", "-g"],
            "xvfb-run" => &[
                "-s",
                "--server-args",
                "-e",
                "--error-file",
                "-f",
                "--auth-file",
                "-n",
                "--server-num",
                "-l",
                "-w",
                "--wait",
            ],
            word if word == "!" || is_assignment(word) => &[],
            _ => return rest,
        };
        let mut skip = 1;
        if !is_assignment(first) && first != "!" {
            while let Some(word) = rest.get(skip) {
                if !word.starts_with('-') {
                    break;
                }
                skip += if flags.contains(&word.as_str()) { 2 } else { 1 };
            }
        }
        rest = rest.get(skip..).unwrap_or(&[]);
    }
    rest
}

/// `NAME=value`.
fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// The commands of the operations note, in its order: Cargo's when the
/// repository has a crate, then each other unit's, each line once.
/// `sources` are the note's source files.
pub(crate) fn operations(repo: &Repo, sources: &[String]) -> Vec<Command> {
    let mut commands: Vec<Command> = Vec::new();
    if repo.units.list.iter().any(|u| u.is_rust()) {
        commands.extend(rust_commands(sources));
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

/// The commands that run the tests of one unit: `cargo test -p` for a
/// crate, the test commands of [`unit_commands`] for any other unit.
pub(crate) fn unit_tests(repo: &Repo, unit: &Unit) -> Vec<String> {
    if unit.is_rust() {
        return vec![format!("cargo test -p {}", unit.package)];
    }
    unit_commands(repo, unit)
        .into_iter()
        .filter(|c| c.label == Some(Label::Test))
        .map(|c| c.line)
        .collect()
}

/// `path` in double quotes when it holds a space.
fn quote(path: &str) -> String {
    if path.contains(' ') {
        format!("\"{path}\"")
    } else {
        path.to_string()
    }
}

/// The last part of `path`.
fn file_name(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_string()
}

/// The folder of `path`, empty for a file at the root.
fn dir_of(path: &str) -> String {
    path.rsplit_once('/').map_or("", |(d, _)| d).to_string()
}

/// Cargo's commands for the workspace, and `cargo deny` when the note's
/// sources hold its `deny.toml`.
fn rust_commands(sources: &[String]) -> Vec<Command> {
    let mut out = vec![
        Command::new("cargo build --workspace", Some(Label::Build)),
        Command::new("cargo test --workspace", Some(Label::Test)),
        Command::new("cargo fmt --all", Some(Label::Format)),
        Command::new(
            "cargo clippy --workspace --all-targets -- -D warnings",
            Some(Label::Lint),
        ),
    ];
    if sources.iter().any(|s| s == "deny.toml") {
        out.push(Command::new("cargo deny check", Some(Label::Lint)));
    }
    out
}

/// Commands that install, run and test a unit written in another
/// language than Rust, read off its build files and entry points.
fn unit_commands(repo: &Repo, unit: &Unit) -> Vec<Command> {
    match unit.language {
        Language::Python => python_commands(repo, unit),
        Language::TypeScript | Language::JavaScript => js_commands(unit),
        Language::CSharp => dotnet_commands(repo, unit),
        Language::Go => go_commands(repo, unit),
        Language::C | Language::Cpp => c_commands(repo, unit),
        Language::Java | Language::Kotlin => java_commands(repo, unit),
        _ => Vec::new(),
    }
}

/// pip installs, the program's first entry point, and what runs the tests
/// when the repository has Python tests.
fn python_commands(repo: &Repo, unit: &Unit) -> Vec<Command> {
    let mut out: Vec<Command> = Vec::new();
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
        let tests = python_tests(repo, unit);
        out.extend(
            tests
                .into_iter()
                .map(|line| Command::new(line, Some(Label::Test))),
        );
    }
    out
}

/// The commands that run the Python tests of `unit` with the runner the test
/// map found for them, which the notes of its suites print: `python -m
/// pytest`, or unittest when that runs every one of them.
///
/// The discovery of unittest enters packages only: from the repository root it
/// finds nothing in a `tests` folder that has no `__init__.py`. So it starts
/// at the nearest folder above each test file that is no package.
fn python_tests(repo: &Repo, unit: &Unit) -> Vec<String> {
    let pytest = || vec!["python -m pytest".to_string()];
    let tests: Vec<&TestFile> = repo
        .tests
        .test_files
        .iter()
        .filter(|t| Language::from_path(&t.path) == Language::Python)
        .collect();
    if tests.is_empty() {
        return pytest();
    }
    // A test file that no Python unit holds may test any of them. A unit
    // without a file of its own adds no command: the others run the tests.
    let own: Vec<&TestFile> = tests
        .into_iter()
        .filter(|t| {
            unit_of_file(&repo.units, &t.path)
                .map(|index| &repo.units.list[index])
                .filter(|u| u.language == Language::Python)
                .is_none_or(|u| u.name == unit.name)
        })
        .collect();
    if own.iter().any(|t| !t.command.contains(" -m unittest ")) {
        return pytest();
    }
    let packages: HashSet<String> = repo
        .facts
        .files
        .iter()
        .filter(|f| file_name(&f.path) == "__init__.py")
        .map(|f| dir_of(&f.path))
        .collect();
    let runs: BTreeSet<String> = own
        .iter()
        .map(|t| {
            let mut from = dir_of(&t.path);
            while !from.is_empty() && packages.contains(&from) {
                from = dir_of(&from);
            }
            let mut line = "python -m unittest discover".to_string();
            if !from.is_empty() {
                line.push_str(&format!(" -s {}", quote(&from)));
            }
            // Discovery takes `test*.py` when no pattern says otherwise.
            let name = file_name(&t.path);
            if !name.starts_with("test") {
                line.push_str(&if name.ends_with("_test.py") {
                    " -p \"*_test.py\"".to_string()
                } else {
                    format!(" -p {}", quote(&name))
                });
            }
            line
        })
        .collect();
    runs.into_iter().collect()
}

/// The package manager's install, then its `build`, `test`, `lint` and
/// `start` scripts that the package has.
fn js_commands(unit: &Unit) -> Vec<Command> {
    let mut out: Vec<Command> = Vec::new();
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
    out
}

/// `dotnet build` and `dotnet test` of the solution above the project, or
/// of the project without one, and `dotnet run` of a project with an entry
/// point.
fn dotnet_commands(repo: &Repo, unit: &Unit) -> Vec<Command> {
    let mut out: Vec<Command> = Vec::new();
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
    out
}

/// `go build`, `go test` when the module has tests, and `go run` of each
/// entry point, all from the repository root.
fn go_commands(repo: &Repo, unit: &Unit) -> Vec<Command> {
    let mut out: Vec<Command> = Vec::new();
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
    out
}

/// CMake's configure and build, and CTest when CMake registers tests.
fn c_commands(repo: &Repo, unit: &Unit) -> Vec<Command> {
    let mut out: Vec<Command> = Vec::new();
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
    out
}

/// Maven's `package` for each `pom.xml`, Gradle's `build` (through the
/// wrapper when there is one) for each other build file.
fn java_commands(repo: &Repo, unit: &Unit) -> Vec<Command> {
    let mut out: Vec<Command> = Vec::new();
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

    #[test]
    fn a_whole_line_is_labelled_past_its_flags_and_wrappers() {
        for (line, label) in [
            ("cargo test -p shapes --test area", Label::Test),
            ("cargo +nightly fmt --all", Label::Format),
            ("cargo deny check advisories bans sources", Label::Lint),
            ("npm --prefix web run build", Label::Build),
            ("npm -w \"@acme/ui\" run lint", Label::Lint),
            ("cd web && pnpm run test", Label::Test),
            ("bun run --filter ui build", Label::Build),
            ("yarn workspace web run test", Label::Test),
            ("yarn workspace web jest src/app.test.ts", Label::Test),
            ("npx vitest run src/a.test.ts", Label::Test),
            ("npx playwright test e2e/login.spec.js", Label::Test),
            ("npm -w web exec -- jest src/app.test.ts", Label::Test),
            (
                "pnpm --filter \"@acme/ui\" exec vitest run src/button.test.ts",
                Label::Test,
            ),
            ("python -m pytest", Label::Test),
            (
                "cd svc && uv run pytest tests/test_x.py::test_a",
                Label::Test,
            ),
            (
                "poetry run python -m unittest tests.test_invoice",
                Label::Test,
            ),
            ("mvn -f java/pom.xml package", Label::Package),
            ("mvn -pl billing test -Dtest=InvoiceTest", Label::Test),
            ("gradle -p kt build", Label::Build),
            (
                "./gradlew :app:test --tests \"com.acme.AppTest\"",
                Label::Test,
            ),
            ("gradle -p lib :core:jvmTest", Label::Test),
            ("./gradlew allTests", Label::Test),
            ("go test -C svc ./... -run '^(TestOpen)$'", Label::Test),
            ("dotnet test dotnet/Shop.sln", Label::Test),
            ("cmake -S . -B build", Label::Build),
            ("ctest --test-dir build -R '^Square\\.Zero$'", Label::Test),
        ] {
            assert_eq!(label_of_line(line), Some(label), "{line}");
        }
        for line in [
            "npm --prefix web ci",
            "yarn install --frozen-lockfile",
            "python -m pip install -e py",
            "python -m shop",
            "go run -C svc .",
            "dotnet run --project dotnet/App/App.csproj",
            "npm --prefix web run start",
            "./build/tests/geo_tests --gtest_filter=Circle.Area",
            "node --test src/a.test.js",
            "cargo build && cargo test",
            "cargo test | tee log",
            "make all",
            "",
        ] {
            assert_eq!(label_of_line(line), None, "{line}");
        }
    }

    #[test]
    fn a_query_a_skipped_task_and_a_task_that_only_ends_in_test_are_no_runs() {
        for line in [
            "cmake --version",
            "pytest --version",
            "pytest -h",
            "cmake --help",
            "pytest -V",
            "gradle -x test",
            "./gradlew -x test --console plain",
            "gradle publishTest",
            "./gradlew :lib:publishTest",
            "./gradlew assembleDebugAndroidTest",
            "./gradlew compileTestKotlin",
            "./gradlew bundleTest",
            "./gradlew packageTest installTest uploadTest",
            "./gradlew testClasses",
            "sudo make install",
            "RUST_LOG=debug ./run.sh",
            "mvn publishTest",
            "mvn deployTest",
        ] {
            assert_eq!(label_of_line(line), None, "{line}");
        }
        for (line, label) in [
            ("gradle -x test build", Label::Build),
            ("gradle --exclude-task lint test", Label::Test),
            ("gradle build -x test", Label::Build),
            ("./gradlew iosX64Test", Label::Test),
            ("./gradlew :lib:desktopTest", Label::Test),
            ("cmake --build build", Label::Build),
            ("pytest -x tests", Label::Test),
            ("./gradlew testDebugUnitTest", Label::Test),
            ("./gradlew connectedAndroidTest", Label::Test),
            ("./gradlew :app:connectedDebugAndroidTest", Label::Test),
            ("gradle integrationTest", Label::Test),
            ("gradle functionalTest", Label::Test),
            ("gradlew test", Label::Test),
            ("RUST_BACKTRACE=1 cargo test -p a", Label::Test),
            ("CI=true npm test", Label::Test),
            ("env X=1 cargo build", Label::Build),
            ("env -i X=1 Y=2 cargo build", Label::Build),
            ("sudo -E cargo build", Label::Build),
            ("time cargo build", Label::Build),
            ("xvfb-run -a npm test", Label::Test),
            ("xvfb-run -s \"-screen 0 1x1x8\" npm test", Label::Test),
            ("nohup cargo test", Label::Test),
            ("! cargo fmt --check", Label::Format),
            ("ctest -V", Label::Test),
        ] {
            assert_eq!(label_of_line(line), Some(label), "{line}");
        }
    }

    fn write(root: &std::path::Path, files: &[(&str, &str)]) {
        for (rel, text) in files {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
    }

    /// The commands of the operations note of the repository at `root`.
    fn operations_at(root: &std::path::Path) -> Vec<Command> {
        let facts = cl_parse::scan_repo(root).unwrap();
        let metrics = crate::analyze(&facts);
        let repo = Repo::at(root, &facts, &metrics);
        operations(&repo, &["deny.toml".to_string()])
    }

    #[test]
    fn each_command_of_the_operations_note_has_the_label_of_its_line() {
        // Every build file the table reads, in two layouts: below the root,
        // and at the root with a Gradle wrapper and a pnpm workspace.
        let below = tempfile::tempdir().unwrap();
        write(
            below.path(),
            &[
                ("Cargo.toml", "[package]\nname = \"core\"\n"),
                ("src/lib.rs", "pub fn add(a: u8, b: u8) -> u8 { a + b }\n"),
                ("deny.toml", "[advisories]\n"),
                ("py/requirements.txt", "requests>=2\n"),
                ("py/pyproject.toml", "[project]\nname = \"shop\"\n"),
                ("py/shop/__init__.py", "\"\"\"The shop.\"\"\"\n"),
                (
                    "py/shop/__main__.py",
                    "def main():\n    return 1\n\n\nif __name__ == \"__main__\":\n    main()\n",
                ),
                (
                    "py/tests/test_shop.py",
                    "from shop.__main__ import main\n\n\ndef test_main():\n    assert main()\n",
                ),
                (
                    "web/package.json",
                    "{ \"name\": \"web\", \"scripts\": { \"build\": \"tsc\", \"test\": \"jest\", \"lint\": \"eslint .\", \"start\": \"node dist\" } }\n",
                ),
                ("web/package-lock.json", "{ \"lockfileVersion\": 3 }\n"),
                (
                    "web/src/index.ts",
                    "export function serve(): number {\n  return 1;\n}\n",
                ),
                ("svc/go.mod", "module example.com/svc\n\ngo 1.22\n"),
                (
                    "svc/main.go",
                    "package main\n\nimport \"example.com/svc/store\"\n\nfunc main() {\n\tstore.Open()\n}\n",
                ),
                (
                    "svc/store/store.go",
                    "package store\n\nfunc Open() int { return 1 }\n",
                ),
                (
                    "svc/store/store_test.go",
                    "package store\n\nimport \"testing\"\n\nfunc TestOpen(t *testing.T) { Open() }\n",
                ),
                ("dotnet/Shop.sln", "Microsoft Visual Studio Solution File\n"),
                (
                    "dotnet/App/App.csproj",
                    "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType></PropertyGroup></Project>\n",
                ),
                (
                    "dotnet/App/Program.cs",
                    "namespace App;\n\npublic static class Program\n{\n    public static void Main() { }\n}\n",
                ),
                (
                    "dotnet/App.Tests/App.Tests.csproj",
                    "<Project Sdk=\"Microsoft.NET.Sdk\"><ItemGroup><PackageReference Include=\"xunit\" Version=\"2.9.0\" /></ItemGroup></Project>\n",
                ),
                (
                    "dotnet/App.Tests/ProgramTests.cs",
                    "using Xunit;\n\nnamespace App.Tests;\n\npublic class ProgramTests\n{\n    [Fact]\n    public void Runs() { App.Program.Main(); }\n}\n",
                ),
                (
                    "CMakeLists.txt",
                    "project(tool C)\nadd_executable(tool native/main.c)\nenable_testing()\nadd_executable(tool_test native/tests/tool_test.c)\nadd_test(NAME tool_test COMMAND tool_test)\n",
                ),
                ("native/main.c", "int main(void) { return 0; }\n"),
                ("native/tests/tool_test.c", "int main(void) { return 0; }\n"),
                (
                    "java/pom.xml",
                    "<project><artifactId>billing</artifactId></project>\n",
                ),
                (
                    "java/src/main/java/com/acme/Billing.java",
                    "package com.acme;\n\npublic class Billing {\n    public static void main(String[] args) { }\n}\n",
                ),
                ("kt/build.gradle.kts", "plugins { kotlin(\"jvm\") }\n"),
                (
                    "kt/src/main/kotlin/com/acme/report/Report.kt",
                    "package com.acme.report\n\nfun main() {\n    println(\"report\")\n}\n",
                ),
            ],
        );
        let at_root = tempfile::tempdir().unwrap();
        write(
            at_root.path(),
            &[
                (
                    "pom.xml",
                    "<project><artifactId>billing</artifactId></project>\n",
                ),
                (
                    "src/main/java/com/acme/Billing.java",
                    "package com.acme;\n\npublic class Billing {\n    public static void main(String[] args) { }\n}\n",
                ),
                ("gradlew", "#!/bin/sh\n"),
                ("kt/build.gradle.kts", "plugins { kotlin(\"jvm\") }\n"),
                (
                    "kt/src/main/kotlin/com/acme/report/Report.kt",
                    "package com.acme.report\n\nfun main() {\n    println(\"report\")\n}\n",
                ),
                (
                    "package.json",
                    "{ \"name\": \"root\", \"private\": true, \"packageManager\": \"pnpm@9.1.0\" }\n",
                ),
                ("pnpm-workspace.yaml", "packages:\n  - 'packages/*'\n"),
                ("pnpm-lock.yaml", "lockfileVersion: '9.0'\n"),
                (
                    "packages/ui/package.json",
                    "{ \"name\": \"@acme/ui\", \"scripts\": { \"build\": \"tsc\", \"test\": \"vitest run\", \"lint\": \"eslint .\" } }\n",
                ),
                (
                    "packages/ui/src/button.ts",
                    "export function Button() { return 'b'; }\n",
                ),
                (
                    "setup.py",
                    "from setuptools import setup\n\nsetup(name=\"tool\")\n",
                ),
                ("tool/cli.py", "def main():\n    return 1\n"),
                ("go.mod", "module example.com/app\n\ngo 1.22\n"),
                ("main.go", "package main\n\nfunc main() {}\n"),
            ],
        );
        let mut seen: Vec<Option<Label>> = Vec::new();
        for root in [below.path(), at_root.path()] {
            for command in operations_at(root) {
                assert_eq!(
                    label_of_line(&command.line),
                    command.label,
                    "{}",
                    command.line
                );
                seen.push(command.label);
            }
        }
        for label in [
            Some(Label::Build),
            Some(Label::Test),
            Some(Label::Lint),
            Some(Label::Format),
            Some(Label::Package),
            None,
        ] {
            assert!(seen.contains(&label), "no command labelled {label:?}");
        }
    }
}
