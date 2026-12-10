use super::*;
use crate::plan::Repo;

fn lines(script: &str) -> Vec<(String, Option<Label>)> {
    command_lines(script)
        .into_iter()
        .map(|c| (c.text, c.label))
        .collect()
}

fn expect(script: &str, want: &[(&str, Option<Label>)]) {
    let want: Vec<(String, Option<Label>)> =
        want.iter().map(|(t, l)| (t.to_string(), *l)).collect();
    assert_eq!(lines(script), want, "{script:?}");
}

#[test]
fn a_script_is_split_into_its_commands() {
    expect(
        "cargo build && cargo test || echo failed; cargo fmt --all\n",
        &[
            ("cargo build", Some(Label::Build)),
            ("cargo test", Some(Label::Test)),
            ("cargo fmt --all", Some(Label::Format)),
        ],
    );
    expect(
        "cargo test 2>&1 | tee test.log | grep ok && cargo clippy\n",
        &[
            ("cargo test 2>&1", Some(Label::Test)),
            ("cargo clippy", Some(Label::Lint)),
        ],
    );
    expect(
        "# a comment\n\n   \ncargo \\\n  test \\\n  --workspace\nset -e\necho hi\n",
        &[("cargo test --workspace", Some(Label::Test))],
    );
    expect(
        "if [ -f x ]; then\n  npm test\nfi\nfor f in a b; do\n  ./run.sh $f\ndone\n",
        &[("npm test", Some(Label::Test)), ("./run.sh $f", None)],
    );
    expect(
        "cargo test # run it\r\ncargo fmt\r\n",
        &[
            ("cargo test", Some(Label::Test)),
            ("cargo fmt", Some(Label::Format)),
        ],
    );
    // A line ending in a backtick goes on, as in PowerShell.
    expect(
        "cargo build `\n  --release\n",
        &[("cargo build --release", Some(Label::Build))],
    );
}

#[test]
fn a_title_keeps_nothing_that_marks_text_up() {
    assert_eq!(title_name("ci.yml"), "ci.yml");
    assert_eq!(title_name("a`b.yml"), "a'b.yml");
    assert_eq!(
        title_name("x%%y $x$ ~z~ =a= *b* _c_.yml"),
        "x y x z a b c .yml"
    );
    assert_eq!(title_name("a[b]#c|d^e<f>.yml"), "a b c d e f .yml");
    assert_eq!(
        title_name("a\u{202e}b\u{200b}c\u{feff}d\te\n.yml"),
        "a b c d e .yml"
    );
    assert_eq!(title_name("%$"), "workflow");
    assert_eq!(title_name(""), "workflow");
    let long = format!("{}.yml", "é".repeat(300));
    let cut = title_name(&long);
    assert_eq!(cut.len(), MAX_TITLE_NAME_BYTES + '…'.len_utf8());
    assert!(cut.ends_with('…') && cut.starts_with("éé"));
    let cjk = format!("{}.yml", "日".repeat(80));
    let cut = title_name(&cjk);
    assert_eq!(cut.len(), 99 + '…'.len_utf8());
    assert!(cut.ends_with('…') && cut.starts_with("日日"));
    let mixed = format!("{}{}.yml", "日".repeat(70), "a".repeat(30));
    let cut = title_name(&mixed);
    assert_eq!(cut.len(), 99 + '…'.len_utf8());
    assert!(cut.ends_with("日…"), "{cut}");
    let ascii = format!("{}.yml", "a".repeat(96));
    assert_eq!(title_name(&ascii), ascii);
    assert!(is_invisible('\u{ad}') && is_invisible('\u{2069}') && !is_invisible('a'));
    for c in [
        '\u{e0000}',
        '\u{e0001}',
        '\u{e007f}',
        '\u{fe00}',
        '\u{fe0f}',
        '\u{e0100}',
        '\u{e01ef}',
        '\u{180e}',
        '\u{34f}',
        '\u{115f}',
        '\u{1160}',
        '\u{3164}',
        '\u{ffa0}',
    ] {
        assert!(is_invisible(c), "{c:?}");
        assert_eq!(title_name(&format!("a{c}b.yml")), "a b.yml", "{c:?}");
    }
    assert!(!is_invisible('\u{e0080}') && !is_invisible('\u{fe10}') && !is_invisible('\u{e01f0}'));
}

#[test]
fn a_folder_over_the_cap_names_no_unit_and_a_long_one_costs_little() {
    assert_eq!(MAX_DIR_BYTES, 1_024);
    assert!(join_dir(None, &"a".repeat(1_024)).is_some());
    assert_eq!(join_dir(None, &"a".repeat(1_025)), None);
    let base = join_dir(None, &"a".repeat(1_000)).unwrap();
    assert_eq!(join_dir(Some(&base), &"b".repeat(24)), None);
    assert!(join_dir(Some(&base), &"b".repeat(23)).is_some());
    let huge = "a/".repeat(50_000);
    let script = "x;".repeat(50_000);
    let started = std::time::Instant::now();
    let found = command_lines_from(&script, join_dir(None, &huge));
    assert_eq!(found.len(), MAX_STEP_COMMANDS);
    assert!(found.iter().all(|c| c.cwd.is_none()));
    let cd = format!("cd {huge}\n{script}");
    assert_eq!(command_lines(&cd).len(), MAX_STEP_COMMANDS);
    assert!(started.elapsed().as_secs() < 5);
}

#[test]
fn a_group_in_parentheses_ends_the_folder_a_cd_in_it_moved_to() {
    let found = command_lines("(cd web && npm ci)\ncargo test\n");
    let cwd: Vec<Option<&str>> = found.iter().map(|c| c.cwd.as_deref()).collect();
    assert_eq!(cwd, [Some("web"), None]);
    let found = command_lines("cd api\n(cd ../web && npm ci)\nmake\n");
    let cwd: Vec<Option<&str>> = found.iter().map(|c| c.cwd.as_deref()).collect();
    assert_eq!(cwd, [Some("web"), Some("api")]);
    // A group of braces runs in the shell itself and keeps the folder.
    let found = command_lines("{ cd web; npm ci; }\ncargo test\n");
    let cwd: Vec<Option<&str>> = found.iter().map(|c| c.cwd.as_deref()).collect();
    assert_eq!(cwd, [Some("web"), Some("web")]);
    let found = command_lines("(cd web)\ncargo test\n");
    assert_eq!(found[0].cwd, None);
}

#[test]
fn a_group_ends_at_its_own_close_whatever_follows_it() {
    let cwds = |script: &str| -> Vec<Option<String>> {
        command_lines(script)
            .iter()
            .map(|c| c.cwd.as_deref().map(str::to_string))
            .collect()
    };
    let some = |s: &str| Some(s.to_string());
    // A redirection after the `)` does not keep the group open.
    assert_eq!(
        cwds("(cd web && npm ci) > log\ncargo test\n"),
        [some("web"), None]
    );
    assert_eq!(
        cwds("(cd docs && make) 2>&1 | tee x\ncargo test\n"),
        [some("docs"), None]
    );
    // The `)` of a `$(` inside an open group closes no group.
    assert_eq!(
        cwds("(\ncd web\nx=$(cd a && pwd)\nnpm ci\n)\ncargo test\n"),
        [some("web"), some("web"), some("web"), None]
    );
    // Nor does the `)` that ends a pattern of a `case`.
    assert_eq!(
        cwds("(\ncd web\ncase $x in\n  a) npm ci ;;\n  b|c) make ;;\nesac\n)\ncargo test\n"),
        [some("web"), some("web"), None]
    );
    assert_eq!(
        cwds("(cd web; case $x in a) npm ci;; esac)\ncargo test\n"),
        [None]
    );
    // A pattern in a one-line `case` ends at its `)`; the group goes on.
    assert_eq!(
        cwds("(cd web; case $x in a) npm ci;; esac; make)\ncargo test\n"),
        [some("web"), None]
    );
    // A `$(` that spans lines keeps its `)` from closing the group.
    assert_eq!(
        cwds("(\ncd web\nx=$(\npwd\n)\nnpm ci\n)\ncargo test\n"),
        [some("web"), some("web"), some("web"), some("web"), None]
    );
}

#[test]
fn a_long_run_of_closing_parentheses_in_a_case_is_read_in_one_pass() {
    // Checks the time: a scan that reread the segment for each `)` would
    // take seconds on this input.
    let script = format!("case x in\na{}\ncargo test\n", ")".repeat(200_000));
    let started = std::time::Instant::now();
    let found = command_lines(&script);
    assert!(found.iter().any(|c| c.text == "cargo test"));
    let spaced = format!("case x in\n{}\n", "a) ".repeat(70_000));
    assert!(command_lines(&spaced).len() <= MAX_STEP_COMMANDS);
    assert!(started.elapsed().as_secs() < 3);
}

#[test]
fn a_here_document_ignores_a_comment_and_arithmetic_and_ends_at_a_delimiter_mark() {
    expect(
        "make # see <<EOF\ncargo test\n",
        &[("make", None), ("cargo test", Some(Label::Test))],
    );
    let found = lines("(( a<<b ))\ncargo test\n");
    assert_eq!(found.last().unwrap().0, "cargo test");
    expect(
        "cat <<EOF-1\ncargo test\nEOF-1\ncargo fmt\n",
        &[("cat <<EOF-1", None), ("cargo fmt", Some(Label::Format))],
    );
    expect(
        "cat <<EOF>out\ncargo test\nEOF\ncargo fmt\n",
        &[("cat <<EOF>out", None), ("cargo fmt", Some(Label::Format))],
    );
    expect(
        "(cat <<'EOF')\ncargo test\nEOF\ncargo fmt\n",
        &[("cat <<'EOF'", None), ("cargo fmt", Some(Label::Format))],
    );
}

#[test]
fn a_here_document_starts_only_at_a_real_redirection() {
    // Arithmetic and quoted text hold no here-document.
    expect(
        "echo $((1<<2))\ncargo test\n",
        &[("cargo test", Some(Label::Test))],
    );
    expect(
        "echo \"a << b\"\ncargo test\n",
        &[("cargo test", Some(Label::Test))],
    );
    expect(
        "echo 'x <<EOF'\ncargo test\n",
        &[("cargo test", Some(Label::Test))],
    );
    expect(
        "let x=1<<2\ncargo test\n",
        &[("let x=1<<2", None), ("cargo test", Some(Label::Test))],
    );
    // A here-string opens none.
    expect(
        "cat <<<EOF\ncargo test\n",
        &[("cat <<<EOF", None), ("cargo test", Some(Label::Test))],
    );
    // A delimiter may start with a letter, an underscore or a quote.
    expect(
        "cat <<_END\ncargo test\n_END\ncargo fmt\n",
        &[("cat <<_END", None), ("cargo fmt", Some(Label::Format))],
    );
    expect(
        "cat << \"EOF\"\ncargo test\nEOF\ncargo fmt\n",
        &[("cat << \"EOF\"", None), ("cargo fmt", Some(Label::Format))],
    );
    // A real one after an arithmetic expression on the same line.
    expect(
        "echo $((1<<2)); cat <<EOF\ncargo test\nEOF\ncargo fmt\n",
        &[("cat <<EOF", None), ("cargo fmt", Some(Label::Format))],
    );
}

#[test]
fn a_prefix_a_group_and_a_here_document_do_not_hide_or_add_commands() {
    expect(
        "if ! cargo fmt --check; then\n  exit 1\nfi\nwhile cargo test; do sleep 1; done\nif [ -f x ]; then npm test; fi\nuntil ! cargo build; do sleep 2; done\n",
        &[
            ("cargo fmt --check", Some(Label::Format)),
            ("cargo test", Some(Label::Test)),
            ("sleep 1", None),
            ("npm test", Some(Label::Test)),
            ("cargo build", Some(Label::Build)),
            ("sleep 2", None),
        ],
    );
    expect(
        "RUST_BACKTRACE=1 cargo test -p a\nCI=true npm test\nxvfb-run -a npm test\n",
        &[
            ("RUST_BACKTRACE=1 cargo test -p a", Some(Label::Test)),
            ("CI=true npm test", Some(Label::Test)),
            ("xvfb-run -a npm test", Some(Label::Test)),
        ],
    );
    expect(
        "(cd web && npm test)\n{ cargo fmt; cargo clippy; }\necho $(date) ${HOME}\n",
        &[
            ("npm test", Some(Label::Test)),
            ("cargo fmt", Some(Label::Format)),
            ("cargo clippy", Some(Label::Lint)),
        ],
    );
    expect(
        "cat <<EOF > a.txt\ncargo test\nEOF\ncat <<-'END'\n\tcargo build\n\tEND\ncat <<< cargo\ncargo fmt\n",
        &[
            ("cat <<EOF > a.txt", None),
            ("cat <<-'END'", None),
            ("cat <<< cargo", None),
            ("cargo fmt", Some(Label::Format)),
        ],
    );
}

#[test]
fn a_quote_and_an_expression_hold_no_separator() {
    expect(
        "echo x\nmake \"a && b\" && npm test\n",
        &[("make \"a && b\"", None), ("npm test", Some(Label::Test))],
    );
    expect(
        "if [ \"${{ a && b || c }}\" = x ]; then cargo test; fi\n",
        &[("cargo test", Some(Label::Test))],
    );
    expect(
        "cargo test -- --skip 'a;b' # c && d\n",
        &[("cargo test -- --skip 'a;b'", Some(Label::Test))],
    );
}

#[test]
fn a_cd_moves_the_commands_after_it() {
    let found = command_lines("cd web && npm test\ncd ../api\nmake\ncd /abs\nls\n");
    let cwd: Vec<Option<&str>> = found.iter().map(|c| c.cwd.as_deref()).collect();
    assert_eq!(cwd, [Some("web"), Some("api"), None]);
    let found = command_lines("cd a/b\ncd ..\nmake\n");
    assert_eq!(found[0].cwd.as_deref(), Some("a"));
    assert_eq!(command_lines("cd web\ncd -\nmake\n")[0].cwd, None);
}

fn write(root: &std::path::Path, files: &[(&str, &str)]) {
    for (rel, text) in files {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
}

/// A repository with two crates, a web package and scripts.
fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(
        dir.path(),
        &[
            (
                "Cargo.toml",
                "[workspace]\nmembers = [\"crates/core\", \"crates/cli\"]\nresolver = \"2\"\n",
            ),
            (
                "crates/core/Cargo.toml",
                "[package]\nname = \"shapes-core\"\nversion = \"0.1.0\"\n",
            ),
            ("crates/core/src/lib.rs", "pub fn area() -> u8 { 1 }\n"),
            (
                "crates/cli/Cargo.toml",
                "[package]\nname = \"shapes-cli\"\nversion = \"0.1.0\"\n",
            ),
            ("crates/cli/src/main.rs", "fn main() {}\n"),
            (
                "web/package.json",
                "{ \"name\": \"@acme/web\", \"scripts\": { \"test\": \"jest\" } }\n",
            ),
            (
                "web/src/index.ts",
                "export function a(): number { return 1; }\n",
            ),
            ("scripts/vm/test-release.ps1", "Write-Host hi\n"),
            ("scripts/check.sh", "echo hi\n"),
            (
                ".github/actions/setup/action.yml",
                "name: setup\nruns:\n  using: composite\n  steps: []\n",
            ),
            (
                ".github/actions/spare/action.yaml",
                "name: spare\nruns:\n  using: composite\n  steps: []\n",
            ),
            (".github/dependabot.yml", "version: 2\nupdates: []\n"),
            (
                ".github/workflows/ci.yml",
                "name: CI\non:\n  push:\n    branches: [main]\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: ./.github/actions/setup\n      - uses: ./.github/actions/missing\n      - uses: actions/checkout@v4\n      - run: cargo test -p shapes-core\n  deploy:\n    needs: test\n    uses: ./.github/workflows/release.yaml\n",
            ),
            (
                ".github/workflows/release.yaml",
                "on: workflow_call\njobs:\n  ship:\n    runs-on: ubuntu-latest\n    steps:\n      - run: pwsh scripts/vm/test-release.ps1\n",
            ),
            (".github/workflows/sub/nested.yml", "on: push\njobs: {}\n"),
        ],
    );
    dir
}

#[test]
fn the_view_finds_actions_called_workflows_and_dependabot() {
    let dir = fixture();
    let facts = cw_parse::scan_repo(dir.path()).unwrap();
    let view = WorkflowView::new(&facts);
    let paths: Vec<&str> = view.workflows.iter().map(|w| w.path).collect();
    assert_eq!(
        paths,
        [".github/workflows/ci.yml", ".github/workflows/release.yaml"]
    );
    let ci = &view.workflows[0];
    assert_eq!(ci.id, "workflow:.github/workflows/ci.yml");
    assert_eq!(ci.title, "CI Workflow (ci.yml)");
    assert_eq!(ci.actions, [".github/actions/setup/action.yml"]);
    assert_eq!(ci.called, [".github/workflows/release.yaml"]);
    assert_eq!(ci.events(), ["push"]);
    assert!(view.workflows[1].actions.is_empty());
    assert!(view.workflows[1].called.is_empty());
    assert_eq!(view.unused_actions, [".github/actions/spare/action.yaml"]);
    assert_eq!(view.dependabot.as_deref(), Some(".github/dependabot.yml"));
    assert_eq!(
        view.guide_sources(),
        [
            ".github/dependabot.yml",
            ".github/actions/spare/action.yaml",
            ".github/workflows/ci.yml",
            ".github/workflows/release.yaml",
        ]
    );
}

#[test]
fn a_working_directory_is_where_the_commands_of_a_step_start() {
    let dir = fixture();
    write(
        dir.path(),
        &[(
            ".github/workflows/dirs.yml",
            "on: push\ndefaults:\n  run:\n    working-directory: web\njobs:\n  top:\n    steps:\n      - run: npm test\n  own:\n    defaults:\n      run:\n        working-directory: crates/core\n    steps:\n      - run: cargo test\n      - run: npm test\n        working-directory: web\n      - run: make\n        working-directory: ${{ github.workspace }}/web\n      - run: cd ../cli && cargo build\n  moved:\n    steps:\n      - run: cd .. && cd crates/cli && make\n        working-directory: web\n",
        )],
    );
    let facts = cw_parse::scan_repo(dir.path()).unwrap();
    let metrics = crate::analyze(&facts);
    let repo = Repo::at(dir.path(), &facts, &metrics);
    let view = WorkflowView::new(&facts);
    let unit = |name: &str| {
        repo.units
            .list
            .iter()
            .position(|u| u.package == name)
            .unwrap()
    };
    let item = view.by_path(".github/workflows/dirs.yml").unwrap();
    let targets = |at: usize| {
        let job = &item.workflow.jobs[at];
        view.job_facts(item.workflow, job, &repo.units)
            .steps
            .iter()
            .map(|lines| {
                lines
                    .iter()
                    .flat_map(|l| view.targets(l, &repo.units))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    };
    // The workflow's default.
    assert_eq!(targets(0), [vec![Target::Unit(unit("@acme/web"))]]);
    // The job's default, a step's own folder, an expression, a `cd`.
    assert_eq!(
        targets(1),
        [
            vec![Target::Unit(unit("shapes-core"))],
            vec![Target::Unit(unit("@acme/web"))],
            vec![],
            vec![Target::Unit(unit("shapes-cli"))],
        ]
    );
    // A `cd` inside the step moves on from the folder of the step.
    assert_eq!(targets(2), [vec![Target::Unit(unit("shapes-cli"))]]);
}

#[test]
fn a_command_points_at_units_and_files() {
    let dir = fixture();
    let facts = cw_parse::scan_repo(dir.path()).unwrap();
    let metrics = crate::analyze(&facts);
    let repo = Repo::at(dir.path(), &facts, &metrics);
    let view = WorkflowView::new(&facts);
    let unit = |name: &str| {
        repo.units
            .list
            .iter()
            .position(|u| u.package == name)
            .unwrap_or_else(|| panic!("no unit {name}"))
    };
    let targets = |script: &str| -> Vec<Target> {
        let mut all = Vec::new();
        for line in command_lines(script) {
            all.extend(view.targets(&line, &repo.units));
        }
        all
    };
    assert_eq!(
        targets("cargo test -p shapes-core"),
        [Target::Unit(unit("shapes-core"))]
    );
    assert_eq!(
        targets("cargo build --package=shapes-cli"),
        [Target::Unit(unit("shapes-cli"))]
    );
    assert_eq!(
        targets("cargo test --manifest-path crates/core/Cargo.toml"),
        [
            Target::Unit(unit("shapes-core")),
            Target::File("crates/core/Cargo.toml".into())
        ]
    );
    assert_eq!(
        targets("npm -w @acme/web test"),
        [Target::Unit(unit("@acme/web"))]
    );
    assert_eq!(
        targets("cd web && npm test"),
        [Target::Unit(unit("@acme/web"))]
    );
    assert_eq!(targets("cd nowhere && make"), []);
    // A working folder is a directory: the unit that holds it.
    assert_eq!(
        targets("cd crates/core/src && make"),
        [Target::Unit(unit("shapes-core"))]
    );
    assert_eq!(
        targets("cd web && bash ../scripts/check.sh"),
        [
            Target::Unit(unit("@acme/web")),
            Target::File("scripts/check.sh".into())
        ]
    );
    assert_eq!(targets("cd .. && bash ../scripts/check.sh"), []);
    assert_eq!(
        targets("RUST_BACKTRACE=1 cargo test -p shapes-core"),
        [Target::Unit(unit("shapes-core"))]
    );
    assert_eq!(
        targets("env X=1 pnpm -F @acme/web test"),
        [Target::Unit(unit("@acme/web"))]
    );
    assert_eq!(
        targets("sudo cargo build -p shapes-cli"),
        [Target::Unit(unit("shapes-cli"))]
    );
    assert_eq!(
        targets("gradlew -p web build"),
        [Target::Unit(unit("@acme/web"))]
    );
    assert_eq!(
        targets("(cd web && npm test)"),
        [Target::Unit(unit("@acme/web"))]
    );
    assert_eq!(
        targets("pwsh -File .\\scripts\\vm\\test-release.ps1 \"x\""),
        [Target::File("scripts/vm/test-release.ps1".into())]
    );
    assert_eq!(
        targets("cd scripts\n./check.sh"),
        [Target::File("scripts/check.sh".into())]
    );
    assert_eq!(targets("cargo test -p no-such-crate"), []);
    let job = &view.workflows[0].workflow.jobs[0];
    let facts = view.job_facts(view.workflows[0].workflow, job, &repo.units);
    assert_eq!(facts.labels, [Label::Test]);
    assert_eq!(facts.targets, [Target::Unit(unit("shapes-core"))]);
    assert_eq!(facts.steps.len(), 4);
    assert!(facts.steps[0].is_empty());
}
