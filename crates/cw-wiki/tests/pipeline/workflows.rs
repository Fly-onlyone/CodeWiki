use super::*;

const CI_WORKFLOW: &str = "05-Operations/CI Workflow (ci.yml).md";

const RELEASE_WORKFLOW: &str = "05-Operations/CI Workflow (release.yml).md";

const PUSH_TO_RELEASE: &str = "05-Operations/From Push to Release.md";

const CI_FILE: &str = ".github/workflows/ci.yml";

const SETUP_ACTION: &str = ".github/actions/setup/action.yml";

const CI_TEXT: &str = "name: CI\non:\n  push:\n    branches: [main, 'release/*']\n  pull_request:\n  schedule:\n    - cron: '0 3 * * 1'\njobs:\n  lint:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n      - uses: ./.github/actions/setup\n      - run: cargo fmt --all -- --check\n      - run: cargo clippy -p engine\n  test:\n    name: Test the engine\n    needs: [lint]\n    runs-on: ${{ matrix.os }}\n    strategy:\n      matrix:\n        os: [ubuntu-latest, windows-latest]\n    env:\n      RUST_LOG: debug\n    steps:\n      - name: Run the tests\n        run: |\n          cargo test -p engine\n          pwsh scripts/check.ps1\n  release:\n    needs: [lint, test]\n    uses: ./.github/workflows/release.yml\n    secrets: inherit\n";

const RELEASE_TEXT: &str = "name: Release\non:\n  workflow_call:\n  push:\n    tags: ['v*']\njobs:\n  publish:\n    runs-on: ubuntu-latest\n    steps:\n      - run: cargo build --release\n";

/// The fixture with tests, two workflows, a local action and a script.
fn ci_fixture() -> tempfile::TempDir {
    let dir = tested_fixture();
    let r = dir.path();
    write(r, CI_FILE, CI_TEXT);
    write(r, ".github/workflows/release.yml", RELEASE_TEXT);
    write(
        r,
        SETUP_ACTION,
        "name: setup\nruns:\n  using: composite\n  steps: []\n",
    );
    write(r, "scripts/check.ps1", "Write-Host check\n");
    dir
}

#[test]
fn a_workflow_file_gets_a_note_with_its_triggers_jobs_and_links() {
    let dir = ci_fixture();
    run_settled(dir.path());
    let vault = dir.path().join("obsidian");
    assert_eq!(
        read(&vault, CI_WORKFLOW),
        "---\ntags: [operations, ci-workflow]\n---\n\n# CI Workflow (ci.yml)\n\n> GitHub Actions workflow in `.github/workflows/ci.yml`, named `CI`: 3 jobs, started by `push`, `pull_request`, and `schedule`.\n\n## Source\n\n- `.github/workflows/ci.yml` — workflow file\n- `.github/actions/setup/action.yml` — local action\n\n## Triggers\n\n- `push` — branches: `main`, `release/*`.\n- `pull_request`\n- `schedule` — cron: `0 3 * * 1`.\n\n## Jobs\n\n```mermaid\nflowchart LR\n    n0[\"lint\"]\n    n1[\"test\"]\n    n2[\"release\"]\n    n0 --> n1\n    n0 --> n2\n    n1 --> n2\n```\n\n- `lint`: Runs on `ubuntu-latest`. Step labels: format and lint. Points at [[engine]].\n  - `actions/checkout@v4`\n  - `./.github/actions/setup`\n  - `cargo fmt --all -- --check` — format\n  - `cargo clippy -p engine` — lint\n- `test` (`Test the engine`): Runs on `${{ matrix.os }}`. Needs `lint`. Matrix: `os` = `ubuntu-latest, windows-latest`. Step labels: test. Points at [[engine]] and `scripts/check.ps1`. Environment variables: `RUST_LOG`.\n  - `Run the tests` — test\n- `release`: Needs `lint` and `test`. Calls [[CI Workflow (release.yml)]]. Passes on all its secrets.\n\n## See also\n\n- [[_index]]\n- [[From Push to Release]]\n- [[Testing]]\n- [[Build and Test]]\n"
    );
    // No job needs another: the list stands alone.
    assert_eq!(
        read(&vault, RELEASE_WORKFLOW),
        "---\ntags: [operations, ci-workflow]\n---\n\n# CI Workflow (release.yml)\n\n> GitHub Actions workflow in `.github/workflows/release.yml`, named `Release`: 1 job, started by `workflow_call` and `push`.\n\n## Source\n\n- `.github/workflows/release.yml` — workflow file\n\n## Triggers\n\n- `workflow_call`\n- `push` — tags: `v*`.\n\n## Jobs\n\n- `publish`: Runs on `ubuntu-latest`. Step labels: build.\n  - `cargo build --release` — build\n\n## See also\n\n- [[_index]]\n- [[From Push to Release]]\n- [[Build and Test]]\n"
    );
    let entry = entry_of(dir.path(), CI_WORKFLOW);
    assert_eq!(entry.kind, cw_vault::NoteKind::Workflow);
    assert_eq!(entry.id, "workflow:.github/workflows/ci.yml");
    let sources: Vec<&str> = entry.sources.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(sources, [CI_FILE, SETUP_ACTION]);
    // The map of the folder lists them.
    let map = read(&vault, "05-Operations/_index.md");
    assert!(map.contains("[[CI Workflow (ci.yml)]]"), "{map}");
    assert!(map.contains("[[From Push to Release]]"), "{map}");
}

#[test]
fn a_workflow_file_that_does_not_parse_still_gets_its_note() {
    let dir = ci_fixture();
    write(dir.path(), ".github/workflows/broken.yml", "jobs: [oops\n");
    write(dir.path(), ".github/workflows/empty.yml", "");
    run_settled(dir.path());
    let vault = dir.path().join("obsidian");
    let broken = read(&vault, "05-Operations/CI Workflow (broken.yml).md");
    assert!(
        broken.contains(
            "> GitHub Actions workflow in `.github/workflows/broken.yml`, which CodeWiki could not read.\n\n## Source\n\n- `.github/workflows/broken.yml` — workflow file\n\n## Jobs\n\nCodeWiki could not read this file: line 1, column "
        ),
        "{broken}"
    );
    assert!(!broken.contains("## Triggers"), "{broken}");
    assert!(!broken.contains("oops"), "{broken}");
    let empty = read(&vault, "05-Operations/CI Workflow (empty.yml).md");
    assert!(
        empty.contains("## Jobs\n\nCodeWiki could not read this file: The file is empty.\n"),
        "{empty}"
    );
    // The others are rendered as before.
    assert!(read(&vault, CI_WORKFLOW).contains("## Triggers\n\n- `push` — branches:"));
}

const HOSTILE: &str = "name: '[[x]]'\non:\n  push:\n    branches: ['![[y]]', '# Heading', 'a`b', 'x|y', 'q\"]', '-->', 'src/main.rs:12', '', '日本語']\njobs:\n  '[[x]]':\n    name: '# Heading'\n    runs-on: \"a\\tb\"\n    steps:\n      - name: '![[y]]'\n        run: echo x\n      - name: \"a `b` | c \\\"q\\\"] --> d\"\n        run: |\n          cargo test src/main.rs:12 && ./run`x`.sh\n          echo \"# not a heading\"\n      - name: \"line one\\nline two\"\n        run: cargo build\n      - name: 'src/main.rs:12'\n      - name: ''\n      - uses: 'x/y@v1 [[z]]'\n      - run: \"```\\n## Heading\\n[[w]]\"\n      - run: \"## Heading [[w]] #tag\"\n      - run: 'cargo test --manifest-path src/main.rs:12'\n  '```':\n    needs: ['[[x]]', ghost, '```']\n    steps:\n      - name: '```mermaid'\n        run: cargo test\n  '\"]-->':\n    runs-on: 'x\"] --> y[\"'\n    needs: ['```']\n";

#[test]
fn nothing_a_workflow_file_says_can_fail_the_lint() {
    let dir = ci_fixture();
    write(dir.path(), ".github/workflows/hostile.yml", HOSTILE);
    write(dir.path(), ".github/workflows/a [b] #c.yml", HOSTILE);
    // A backtick, comment marks, math marks and a direction override in a
    // file name, a file name of 120 characters, and a job that calls the
    // first of them.
    let odd_name = "odd `x` %%c%% $m$ \u{202e}d.yml";
    write(
        dir.path(),
        &format!(".github/workflows/{odd_name}"),
        HOSTILE,
    );
    let long_name = format!("{}.yml", "l".repeat(120));
    write(
        dir.path(),
        &format!(".github/workflows/{long_name}"),
        HOSTILE,
    );
    write(
        dir.path(),
        ".github/workflows/caller.yml",
        &format!("on: push\njobs:\n  call:\n    uses: ./.github/workflows/{odd_name}\n"),
    );
    // File names of 80 CJK characters, and of 70 of them and 30 ASCII ones,
    // are 244 bytes long; the note's file name must fit 255 bytes too.
    let cjk_name = format!("{}.yml", "日".repeat(80));
    write(
        dir.path(),
        &format!(".github/workflows/{cjk_name}"),
        RELEASE_TEXT,
    );
    let mixed_name = format!("{}{}.yml", "語".repeat(70), "m".repeat(30));
    write(
        dir.path(),
        &format!(".github/workflows/{mixed_name}"),
        RELEASE_TEXT,
    );
    // `run_settled` lints each written note in strict mode and runs a second
    // sync that must write nothing.
    run_settled(dir.path());
    let vault = dir.path().join("obsidian");
    let weird = read(&vault, "05-Operations/CI Workflow (odd 'x' c m d.yml).md");
    assert!(
        weird.contains("- `.github/workflows/odd 'x' %%c%% $m$ d.yml` — workflow file"),
        "{weird}"
    );
    assert!(
        weird.starts_with(
            "---\ntags: [operations, ci-workflow]\n---\n\n# CI Workflow (odd 'x' c m d.yml)\n"
        ),
        "{weird}"
    );
    let caller = read(&vault, "05-Operations/CI Workflow (caller.yml).md");
    assert!(
        caller.contains("Calls [[CI Workflow (odd 'x' c m d.yml)]]."),
        "{caller}"
    );
    assert!(
        read(&vault, PUSH_TO_RELEASE).contains("[[CI Workflow (odd 'x' c m d.yml)]] — started by"),
    );
    let long_title = format!("CI Workflow ({}…)", "l".repeat(100));
    assert!(
        read(&vault, &format!("05-Operations/{long_title}.md")).contains("`.github/workflows/llll"),
    );
    let hostile = read(&vault, "05-Operations/CI Workflow (hostile.yml).md");
    assert!(hostile.contains("`[[x]]`"), "{hostile}");
    assert!(hostile.contains("`![[y]]`"), "{hostile}");
    assert!(hostile.contains("`# Heading`"), "{hostile}");
    assert!(hostile.contains("`src/main.rs:12 `"), "{hostile}");
    assert!(hostile.contains("`line one line two`"), "{hostile}");
    assert!(hostile.contains("`(empty)`"), "{hostile}");
    assert!(hostile.contains("`a'b`"), "{hostile}");
    // The diagram keeps one line for each node.
    let diagram = &hostile[hostile.find("```mermaid").unwrap()..];
    let diagram = &diagram[..diagram[3..].find("```").unwrap() + 6];
    assert!(
        diagram.contains("n1[\"job 2\"]") && diagram.contains("n0 --> n1"),
        "{diagram}"
    );
    for line in diagram.lines().skip(2).take_while(|l| *l != "```") {
        assert!(line.starts_with("    n"), "{line:?}");
    }
    // A file name no vault accepts is made fit, and the note is linked.
    let odd = read(&vault, "05-Operations/CI Workflow (a b c.yml).md");
    assert!(odd.contains("- `.github/workflows/a [b] #c.yml` — workflow file"));
    assert!(read(&vault, PUSH_TO_RELEASE).contains("[[CI Workflow (a b c.yml)]]"));
    let mut cjk_notes = 0;
    for entry in std::fs::read_dir(vault.join("05-Operations")).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        assert!(name.len() <= 255, "{} bytes: {name}", name.len());
        if name.starts_with("CI Workflow (日") || name.starts_with("CI Workflow (語") {
            cjk_notes += 1;
        }
    }
    assert_eq!(cjk_notes, 2);
    let again = run(dir.path());
    assert!(again.written.is_empty(), "{:?}", again.written);
}

#[test]
fn a_workflow_file_with_thousands_of_names_gets_a_short_note() {
    let dir = ci_fixture();
    let mut text = String::from("on:\n");
    for i in 0..5_000 {
        text.push_str(&format!("  ev{i}:\n"));
    }
    text.push_str("jobs:\n  big:\n    runs-on: ubuntu-latest\n    steps:\n      - run: |\n");
    let mut secrets = String::new();
    for i in 0..5_000 {
        secrets.push_str(&format!(" ${{{{ secrets.S{i} }}}}"));
    }
    text.push_str(&format!("          echo{secrets}\n"));
    text.push_str("      - run: |\n");
    for i in 0..5_000 {
        write(dir.path(), &format!("scripts/t{i}.sh"), "echo hi\n");
        text.push_str(&format!("          bash scripts/t{i}.sh\n"));
    }
    write(dir.path(), ".github/workflows/big.yml", &text);
    let started = std::time::Instant::now();
    run_settled(dir.path());
    assert!(started.elapsed() < std::time::Duration::from_secs(120));
    let big = read(
        &dir.path().join("obsidian"),
        "05-Operations/CI Workflow (big.yml).md",
    );
    let more = ", and 4980 more";
    let summary = big.lines().find(|l| l.starts_with("> ")).unwrap();
    assert!(summary.contains(&format!("`ev19`{more}.")), "{summary}");
    assert!(summary.len() < 600, "{} bytes", summary.len());
    let triggers = &big[big.find("## Triggers").unwrap()..big.find("## Jobs").unwrap()];
    assert_eq!(triggers.matches("\n- `ev").count(), 20, "{triggers}");
    assert!(triggers.contains("\n- and 4980 more\n"), "{triggers}");
    let job = big.lines().find(|l| l.starts_with("- `big`")).unwrap();
    assert!(job.contains(&format!("`S19`{more}.")), "{job}");
    // The 5,000 scripts share the note of their folder: one link.
    assert!(
        job.contains("Points at [[Scripts Folder]]. Secrets:"),
        "{job}"
    );
    assert!(job.len() < 3_000, "{} bytes", job.len());
}

#[test]
fn a_script_with_a_note_of_its_own_links_to_that_note() {
    let dir = ci_fixture();
    write(
        dir.path(),
        ".github/workflows/py.yml",
        "on: push\njobs:\n  tool:\n    steps:\n      - run: wc -l crates/engine/src/book.rs\n      - run: pwsh scripts/check.ps1\n",
    );
    run_settled(dir.path());
    let vault = dir.path().join("obsidian");
    let meta = VaultMeta::load(&vault).unwrap();
    let own = meta
        .notes
        .values()
        .find(|e| {
            e.sources
                .iter()
                .any(|s| s.path == "crates/engine/src/book.rs")
                && e.id.starts_with("mod:")
        })
        .expect("a note of the script");
    let stem = own.path.trim_end_matches(".md").rsplit('/').next().unwrap();
    let note = read(&vault, "05-Operations/CI Workflow (py.yml).md");
    let job = note.lines().find(|l| l.starts_with("- `tool`")).unwrap();
    assert!(job.contains(&format!("[[{stem}]]")), "{job}");
}

#[test]
fn the_guide_draws_at_most_thirty_nodes_and_counts_the_rest() {
    let dir = ci_fixture();
    for i in 0..40 {
        write(
            dir.path(),
            &format!(".github/workflows/w{i}.yml"),
            &format!("on: e{i}\njobs:\n  a:\n    runs-on: x\n"),
        );
    }
    for i in 0..25 {
        write(
            dir.path(),
            &format!(".github/actions/u{i:02}/action.yml"),
            "name: spare\nruns:\n  using: composite\n  steps: []\n",
        );
    }
    run_settled(dir.path());
    let guide = read(&dir.path().join("obsidian"), PUSH_TO_RELEASE);
    assert!(
        guide.contains(
            "— local action no workflow uses\n- and 5 more local actions no workflow uses\n- `.github/workflows/"
        ),
        "{guide}"
    );
    assert_eq!(guide.matches("— local action no workflow uses").count(), 20);
    let diagram = &guide[guide.find("```mermaid").unwrap()..];
    let diagram = &diagram[..diagram[3..].find("```").unwrap() + 6];
    let nodes = diagram.lines().filter(|l| l.contains("[\"")).count();
    // The 14 workflows drawn start 16 events; `pull_request` and `schedule`
    // start the same workflow (ci.yml) and share a node, so 15 event nodes
    // and 14 workflow nodes make 29.
    assert_eq!(nodes, 29, "{diagram}");
    // 44 events and 42 workflows exist; a workflow is drawn with its events.
    assert!(
        guide.contains("```\n\nThe diagram leaves out 28 events and 28 workflows.\n"),
        "{guide}"
    );
    assert!(diagram.contains(" --> w13\n"), "{diagram}");
    assert!(!diagram.contains("    w14["), "{diagram}");
}

/// The diagram of the guide of the repository under `root`.
fn guide_diagram(root: &Path) -> String {
    let guide = read(&root.join("obsidian"), PUSH_TO_RELEASE);
    let diagram = &guide[guide.find("```mermaid").unwrap()..];
    diagram[..diagram[3..].find("```").unwrap() + 6].to_string()
}

#[test]
fn events_that_start_the_same_workflows_are_one_node_of_the_guide() {
    let dir = tested_fixture();
    for name in ["a", "b", "c", "d", "e"] {
        write(
            dir.path(),
            &format!(".github/workflows/{name}.yml"),
            "on: [push, pull_request]\njobs:\n  x:\n    runs-on: x\n",
        );
    }
    run_settled(dir.path());
    // Two events and five workflows: one node for the events, five arrows.
    assert_eq!(
        guide_diagram(dir.path()),
        "```mermaid\nflowchart LR\n    e0[\"push, pull_request\"]\n    w0[\"a.yml\"]\n    w1[\"b.yml\"]\n    w2[\"c.yml\"]\n    w3[\"d.yml\"]\n    w4[\"e.yml\"]\n    e0 --> w0\n    e0 --> w1\n    e0 --> w2\n    e0 --> w3\n    e0 --> w4\n```"
    );
}

#[test]
fn events_with_different_sets_stay_nodes_of_their_own_in_the_guide() {
    let dir = tested_fixture();
    for (name, event) in [("a", "push"), ("b", "pull_request"), ("c", "schedule")] {
        write(
            dir.path(),
            &format!(".github/workflows/{name}.yml"),
            &format!("on: {event}\njobs:\n  x:\n    runs-on: x\n"),
        );
    }
    run_settled(dir.path());
    // No two events share their workflows: one node for each, as before.
    assert_eq!(
        guide_diagram(dir.path()),
        "```mermaid\nflowchart LR\n    e0[\"push\"]\n    e1[\"pull_request\"]\n    e2[\"schedule\"]\n    w0[\"a.yml\"]\n    w1[\"b.yml\"]\n    w2[\"c.yml\"]\n    e0 --> w0\n    e1 --> w1\n    e2 --> w2\n```"
    );
}

#[test]
fn two_workflow_files_with_one_cleaned_title_get_two_notes() {
    let dir = ci_fixture();
    write(dir.path(), ".github/workflows/a%b.yml", RELEASE_TEXT);
    write(dir.path(), ".github/workflows/a$b.yml", RELEASE_TEXT);
    run_settled(dir.path());
    let meta = VaultMeta::load(&dir.path().join("obsidian")).unwrap();
    let paths: Vec<&str> = meta
        .notes
        .values()
        .filter(|e| e.id.starts_with("workflow:.github/workflows/a"))
        .map(|e| e.path.as_str())
        .collect();
    assert_eq!(paths.len(), 2, "{paths:?}");
    assert_ne!(paths[0], paths[1]);
    let guide = read(&dir.path().join("obsidian"), PUSH_TO_RELEASE);
    for path in &paths {
        let stem = path.rsplit('/').next().unwrap().trim_end_matches(".md");
        assert!(guide.contains(&format!("[[{stem}]]")), "{stem}: {guide}");
    }
}

#[test]
fn a_local_action_a_workflow_uses_is_a_source_of_its_note() {
    let dir = ci_fixture();
    run(dir.path());
    explain(
        dir.path(),
        CI_WORKFLOW,
        &[("What it checks", "It formats, lints and tests the engine.")],
        "",
    );
    write(
        dir.path(),
        SETUP_ACTION,
        "name: setup the toolchain\nruns:\n  using: composite\n  steps: []\n",
    );
    let report = run(dir.path());
    assert_eq!(report.behind, [CI_WORKFLOW], "{report:?}");
    let entry = entry_of(dir.path(), CI_WORKFLOW);
    assert_eq!(
        entry.behind,
        [format!("{SETUP_ACTION} changed")],
        "{entry:?}"
    );
    assert!(
        read(&dir.path().join("obsidian"), CI_WORKFLOW)
            .contains("It formats, lints and tests the engine.")
    );
}

#[test]
fn the_guide_cites_dependabot_and_the_actions_no_workflow_uses() {
    let dir = ci_fixture();
    write(
        dir.path(),
        ".github/dependabot.yml",
        "version: 2\nupdates: []\n",
    );
    write(
        dir.path(),
        ".github/actions/spare/action.yaml",
        "name: spare\nruns:\n  using: composite\n  steps: []\n",
    );
    run_settled(dir.path());
    let vault = dir.path().join("obsidian");
    let guide = read(&vault, PUSH_TO_RELEASE);
    assert!(
        guide.contains(
            "## Source\n\n- `.github/dependabot.yml` — Dependabot configuration\n- `.github/actions/spare/action.yaml` — local action no workflow uses\n- `.github/workflows/ci.yml` — workflow file\n- `.github/workflows/release.yml` — workflow file\n"
        ),
        "{guide}"
    );
    assert!(
        guide.contains(
            "```mermaid\nflowchart LR\n    e0[\"push\"]\n    e1[\"pull_request, schedule\"]\n    e2[\"workflow_call\"]\n    w0[\"ci.yml\"]\n    w1[\"release.yml\"]\n    e0 --> w0\n    e1 --> w0\n    e2 --> w1\n    e0 --> w1\n    w0 --> w1\n```\n"
        ),
        "{guide}"
    );
    assert!(
        guide.contains(
            "## Depends on\n\n- [[CI Workflow (ci.yml)]] — started by `push`, `pull_request`, and `schedule`\n- [[CI Workflow (release.yml)]] — started by `workflow_call` and `push`\n\n## See also\n\n- [[_index]]\n- [[Build and Test]]\n- [[Testing]]\n"
        ),
        "{guide}"
    );
    let entry = entry_of(dir.path(), PUSH_TO_RELEASE);
    assert_eq!(entry.kind, cw_vault::NoteKind::Operations);
    assert_eq!(entry.id, "ops:push-to-release");
    // The note about the workflow that uses the setup action cites it.
    assert!(
        !entry.sources.iter().any(|s| s.path == SETUP_ACTION),
        "{entry:?}"
    );

    explain(
        dir.path(),
        PUSH_TO_RELEASE,
        &[(
            "How it works",
            "A push starts the checks; a version tag starts the release.",
        )],
        "",
    );
    let woven = read(&vault, PUSH_TO_RELEASE);
    assert!(woven.contains("e0 --> w0"), "the diagram stays: {woven}");
    write(
        dir.path(),
        ".github/dependabot.yml",
        "version: 2\nupdates:\n  - package-ecosystem: cargo\n",
    );
    let report = run(dir.path());
    assert_eq!(report.behind, [PUSH_TO_RELEASE], "{report:?}");
    assert_eq!(
        entry_of(dir.path(), PUSH_TO_RELEASE).behind,
        [".github/dependabot.yml changed"]
    );
}

#[test]
fn a_repository_without_workflow_files_has_no_notes_about_them() {
    let dir = fixture();
    run_settled(dir.path());
    let notes = notes_of(dir.path());
    assert!(
        notes
            .keys()
            .all(|p| !p.contains("CI Workflow") && !p.contains("From Push to Release")),
        "{:?}",
        notes.keys()
    );
    let meta = VaultMeta::load(&dir.path().join("obsidian")).unwrap();
    assert!(
        meta.notes
            .values()
            .all(|e| e.kind != cw_vault::NoteKind::Workflow && e.id != "ops:push-to-release")
    );
    // A workflow file added later brings its notes, and removing it takes
    // them away again.
    write(dir.path(), CI_FILE, CI_TEXT);
    let added = run(dir.path());
    assert_eq!(added.link_rate, 1.0, "{added:?}");
    assert!(notes_of(dir.path()).contains_key(CI_WORKFLOW));
    fs::remove_file(dir.path().join(CI_FILE)).unwrap();
    run(dir.path());
    assert_eq!(notes_of(dir.path()).keys().collect::<Vec<_>>(), {
        notes.keys().collect::<Vec<_>>()
    });
}

#[test]
fn the_workflow_notes_wait_for_an_agent_and_name_its_sections() {
    let dir = ci_fixture();
    run(dir.path());
    let root = dir.path();
    let queue = cw_wiki::explanations::queue(
        root,
        &cw_wiki::explanations::Scope {
            limit: Some(500),
            ..Default::default()
        },
    )
    .unwrap();
    for path in [CI_WORKFLOW, RELEASE_WORKFLOW, PUSH_TO_RELEASE] {
        let waiting = queue
            .notes
            .iter()
            .find(|n| n.path == path)
            .unwrap_or_else(|| panic!("{path} does not wait"));
        assert_eq!(waiting.why, cw_wiki::explanations::Why::Unexplained);
    }
    let brief = cw_wiki::explanations::brief(root, CI_WORKFLOW).unwrap();
    let yours: Vec<&str> = brief.yours.iter().map(|y| y.heading.as_str()).collect();
    assert_eq!(yours, ["What it checks", "When it fails", "Run it locally"]);
    assert!(
        brief.sources.iter().any(|s| s.path == SETUP_ACTION),
        "{:?}",
        brief.sources
    );
    for heading in ["Source", "Triggers", "Jobs", "See also"] {
        assert!(
            brief.rules.iter().any(|r| r == heading),
            "{:?}",
            brief.rules
        );
    }
}

#[test]
fn line_ends_change_no_workflow_note() {
    let source = ci_fixture();
    let notes: Vec<_> = ["\n", "\r\n"]
        .iter()
        .map(|ending| {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().join("repo");
            copy_with_line_ends(source.path(), &root, ending);
            run(&root);
            (dir, notes_of(&root))
        })
        .collect();
    assert!(notes[0].1.contains_key(CI_WORKFLOW));
    assert!(notes[0].1.contains_key(PUSH_TO_RELEASE));
    assert_eq!(notes[0].1, notes[1].1);
}

#[test]
fn a_yaml_file_is_a_workflow_and_a_file_in_a_subfolder_is_not() {
    let dir = ci_fixture();
    write(
        dir.path(),
        ".github/workflows/deploy.yaml",
        "on: workflow_dispatch\njobs:\n  ship:\n    runs-on: ubuntu-latest\n    steps:\n      - run: cargo build\n",
    );
    write(
        dir.path(),
        ".github/workflows/sub/nested.yml",
        "on: push\njobs:\n  a:\n    runs-on: ubuntu-latest\n",
    );
    write(dir.path(), ".github/workflows/README.md", "Notes.\n");
    let first = run_settled(dir.path());
    let notes = notes_of(dir.path());
    let deploy = notes
        .get("05-Operations/CI Workflow (deploy.yaml).md")
        .expect("the .yaml file has its note");
    assert!(deploy.contains("- `workflow_dispatch`\n"), "{deploy}");
    assert!(
        notes
            .keys()
            .all(|p| !p.contains("nested") && !p.contains("README"))
    );
    assert_eq!(
        notes.keys().filter(|p| p.contains("CI Workflow")).count(),
        3
    );
    assert!(first.written.len() > 3);
}

const LUA_FILES: [(&str, &str); 6] = [
    ("tools/a.lua", "local function a() return 1 end\nreturn a\n"),
    ("tools/b.lua", "local function b() return 2 end\nreturn b\n"),
    ("tools/c.lua", "local function c() return 3 end\nreturn c\n"),
    ("tools/d.lua", "local function d() return 4 end\nreturn d\n"),
    ("tools/e.lua", "local function e() return 5 end\nreturn e\n"),
    ("build.lua", "local function f() return 6 end\nreturn f\n"),
];

#[test]
fn a_script_links_to_the_note_of_its_folder_or_its_unit() {
    let mut files: Vec<(&str, &str)> = LUA_FILES.to_vec();
    files.push((
        ".github/workflows/lua.yml",
        "on: push\njobs:\n  go:\n    runs-on: ubuntu-latest\n    steps:\n      - run: lua tools/c.lua && lua build.lua\n",
    ));
    let (_dir, root) = named_repo("luarepo", &files);
    run_settled(&root);
    let note = read(
        &root.join("obsidian"),
        "05-Operations/CI Workflow (lua.yml).md",
    );
    assert!(
        note.contains(
            "- `go`: Runs on `ubuntu-latest`. Points at [[Tools Folder]] and [[luarepo]].\n"
        ),
        "{note}"
    );

    // A script inside a Rust crate is linked to the crate's note.
    let dir = ci_fixture();
    write(dir.path(), "crates/engine/gen.sh", "echo gen\n");
    write(
        dir.path(),
        ".github/workflows/gen.yml",
        "on: push\njobs:\n  gen:\n    runs-on: ubuntu-latest\n    steps:\n      - run: bash crates/engine/gen.sh\n",
    );
    run_settled(dir.path());
    let note = read(
        &dir.path().join("obsidian"),
        "05-Operations/CI Workflow (gen.yml).md",
    );
    assert!(note.contains("Points at [[engine]]."), "{note}");
}

#[test]
fn a_source_file_whose_name_holds_a_backtick_does_not_fail_the_lint() {
    let mut files: Vec<(&str, &str)> = LUA_FILES.to_vec();
    files.push((
        "tools/a`b #x`.lua",
        "local function g() return 7 end\nreturn g\n",
    ));
    files.push((
        "tools/c`d [[x]] `.lua",
        "local function h() return 8 end\nreturn h\n",
    ));
    let (_dir, root) = named_repo("luarepo", &files);
    run_settled(&root);
    let vault = root.join("obsidian");
    let map = read(&vault, "01-Core/luarepo/tools/Tools Folder.md");
    assert!(map.contains("- `tools/a'b #x'.lua`"), "{map}");
    assert!(map.contains("- `tools/c'd [[x]] '.lua`"), "{map}");
}

#[test]
fn a_folder_named_with_marks_gets_a_note_the_lint_and_its_links_accept() {
    let mut owned: Vec<(String, String)> = Vec::new();
    for dir in ["tools", "tools/a`b", "tools/a%%b", "tools/$x$"] {
        for n in 0..5 {
            owned.push((
                format!("{dir}/f{n}.lua"),
                format!("local function f{n}() return {n} end\nreturn f{n}\n"),
            ));
        }
    }
    let files: Vec<(&str, &str)> = owned
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    let (_dir, root) = named_repo("luarepo", &files);
    run_settled(&root);
    let vault = root.join("obsidian");
    let meta = VaultMeta::load(&vault).unwrap();
    let titles: Vec<String> = meta
        .notes
        .values()
        .map(|e| {
            e.path
                .rsplit('/')
                .next()
                .unwrap()
                .trim_end_matches(".md")
                .to_string()
        })
        .collect();
    for title in ["A'b Folder", "A b Folder", "X Folder"] {
        assert!(titles.iter().any(|t| t == title), "{title}: {titles:?}");
    }
    let tools = read(&vault, "01-Core/luarepo/tools/Tools Folder.md");
    for link in ["[[A'b Folder]]", "[[A b Folder]]", "[[X Folder]]"] {
        assert!(tools.contains(link), "{link}: {tools}");
    }
}

#[test]
fn a_workflow_with_a_long_working_folder_and_many_commands_renders() {
    let dir = fixture();
    let folder = format!("{}a", "a/".repeat(499));
    assert_eq!(folder.len(), 999);
    let commands = vec!["x"; 5_000].join("; ");
    write(
        dir.path(),
        ".github/workflows/long.yml",
        &format!(
            "on: push\njobs:\n  a:\n    runs-on: ubuntu-latest\n    defaults:\n      run:\n        working-directory: {folder}\n    steps:\n      - run: {commands}\n"
        ),
    );
    let started = std::time::Instant::now();
    run_settled(dir.path());
    let note = read(
        &dir.path().join("obsidian"),
        "05-Operations/CI Workflow (long.yml).md",
    );
    assert!(note.contains("1 job, started by `push`"), "{note}");
    assert!(started.elapsed().as_secs() < 60);
}

#[test]
fn a_workflow_with_an_empty_name_is_not_called_empty() {
    let dir = fixture();
    write(
        dir.path(),
        ".github/workflows/blank.yml",
        "name: \"\"\non: push\njobs:\n  a:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo hi\n",
    );
    write(
        dir.path(),
        ".github/workflows/hidden.yml",
        "name: \"\\u200b\\u200b\"\non: push\njobs:\n  a:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo hi\n",
    );
    run_settled(dir.path());
    for file in ["blank.yml", "hidden.yml"] {
        let note = read(
            &dir.path().join("obsidian"),
            &format!("05-Operations/CI Workflow ({file}).md"),
        );
        assert!(
            note.contains(&format!(
                "> GitHub Actions workflow in `.github/workflows/{file}`: 1 job, started by `push`."
            )),
            "{note}"
        );
        assert!(!note.contains("(empty)"), "{note}");
    }
}

/// A small Python package for the tests about odd file names.
fn py_files() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "pyproject.toml",
            "[project]\nname = \"shop\"\ndependencies = []\n",
        ),
        ("shop/__init__.py", "\"\"\"Order handling.\"\"\"\n"),
        (
            "shop/pricing.py",
            "\"\"\"Price arithmetic.\"\"\"\n\n\ndef total(items):\n    \"\"\"Sum of all order lines.\"\"\"\n    return sum(items)\n\n\ndef tax(amount):\n    return amount * 0.2\n\n\nclass Price:\n    \"\"\"A price.\"\"\"\n\n    def add(self, other):\n        return other\n",
        ),
        (
            "shop/orders.py",
            "\"\"\"Orders.\"\"\"\nfrom shop.pricing import total\n\n\nclass OrderBook:\n    \"\"\"Holds orders.\"\"\"\n\n    def add(self, quantity):\n        return total([quantity])\n",
        ),
        (
            "tests/test_pricing.py",
            "from shop.pricing import total\n\n\ndef test_total():\n    assert total([1]) == 1\n",
        ),
    ]
}

#[test]
fn a_workflow_file_whose_name_holds_a_backtick_does_not_fail_the_lint_in_build_and_test() {
    let mut files = py_files();
    files.push((
        ".github/workflows/a`b #x`.yml",
        "on: push\njobs:\n  t:\n    runs-on: ubuntu-latest\n    steps:\n      - run: pytest\n",
    ));
    let (_dir, root) = named_repo("pyshop", &files);
    run_settled(&root);
    let ops = read(&root.join("obsidian"), "05-Operations/Build and Test.md");
    assert!(ops.contains("- `.github/workflows/a'b #x'.yml`"), "{ops}");
    assert!(
        ops.contains("from `.github/workflows/a'b #x'.yml`."),
        "{ops}"
    );
}

#[test]
fn source_and_test_files_with_odd_names_do_not_fail_the_lint() {
    let mut files = py_files();
    files.push((
        "shop/a`b #x`.py",
        "\"\"\"Odd one.\"\"\"\n\n\ndef odd(items):\n    return items\n",
    ));
    // Enough tests for a suite note of its own, beside another test file.
    let odd_tests = format!(
        "from shop.pricing import total\n\n\n{}",
        (0..40)
            .map(|n| format!("def test_odd{n}():\n    assert total([2]) == 2\n"))
            .collect::<Vec<_>>()
            .join("\n\n")
    );
    files.push(("tests/test_a`b #x`.py", odd_tests.as_str()));
    let (_dir, root) = named_repo("pyshop", &files);
    run_settled(&root);
    let vault = root.join("obsidian");
    let meta = VaultMeta::load(&vault).unwrap();
    for entry in meta.notes.values() {
        for line in read(&vault, &entry.path).lines() {
            assert!(
                !line.contains("`shop/a`b") && !line.contains("`tests/test_a`b"),
                "{}: raw backtick name: {line}",
                entry.path
            );
        }
    }
    // The odd test file has a suite note of its own, which lists it, and the
    // unit's note and a code note's "Tested by" link to that note.
    let suite = read(&vault, "01-Core/shop/Tests of shop (test_a'b x'.py).md");
    assert!(
        suite.contains("- `tests/test_a'b #x'.py` — 40 tests"),
        "{suite}"
    );
    let link = "[[Tests of shop (test_a'b x'.py)]]";
    let unit = read(&vault, "01-Core/shop/shop.md");
    assert!(unit.contains(link), "{unit}");
    let pricing = read(&vault, "01-Core/shop/Pricing Module.md");
    assert!(
        pricing.contains(&format!("- {link} — `tests/test_a'b #x'.py`")),
        "{pricing}"
    );
}

#[test]
fn a_unit_whose_folder_name_holds_a_backtick_syncs_clean() {
    let (_dir, root) = named_repo(
        "pyshop",
        &[
            (
                "a`b/pyproject.toml",
                "[project]\nname = \"a`b\"\ndependencies = []\n",
            ),
            ("a`b/shop/__init__.py", "\"\"\"Order handling.\"\"\"\n"),
            (
                "a`b/shop/pricing.py",
                "\"\"\"Price arithmetic.\"\"\"\n\n\ndef total(items):\n    return sum(items)\n",
            ),
            (
                "a`b/tests/test_pricing.py",
                "from shop.pricing import total\n\n\ndef test_total():\n    assert total([1]) == 1\n",
            ),
        ],
    );
    run_settled(&root);
}

fn workflow_with_jobs(jobs: usize, steps: usize) -> String {
    let mut text = String::from("on: push\njobs:\n");
    for i in 0..jobs {
        text.push_str(&format!("  j{i}:\n    runs-on: ubuntu-latest\n"));
        if i > 0 {
            text.push_str(&format!("    needs: j{}\n", i - 1));
        }
        text.push_str("    steps:\n");
        for s in 0..steps {
            text.push_str(&format!("      - run: echo s{s}\n"));
        }
    }
    text
}

#[test]
fn a_workflow_note_lists_at_most_thirty_jobs_and_twenty_steps() {
    let dir = fixture();
    write(
        dir.path(),
        ".github/workflows/big.yml",
        &workflow_with_jobs(31, 21),
    );
    run_settled(dir.path());
    let note = read(
        &dir.path().join("obsidian"),
        "05-Operations/CI Workflow (big.yml).md",
    );
    assert!(note.contains("\n- and 1 more\n"), "{note}");
    assert_eq!(
        note.matches("\n  - and 1 more").count(),
        30,
        "one for each job"
    );
    let nodes = note
        .lines()
        .filter(|l| l.starts_with("    n") && l.contains("[\""))
        .count();
    assert_eq!(nodes, 30, "{note}");
    assert!(!note.contains("n30"), "{note}");
    assert!(note.contains("> GitHub Actions workflow in `.github/workflows/big.yml`: 31 jobs,"));
}

#[test]
fn the_guide_cites_the_ten_workflow_files_with_the_most_jobs() {
    let dir = fixture();
    for i in 1..=11 {
        let jobs = match i {
            5 => 3,
            11 => 2,
            _ => 1,
        };
        write(
            dir.path(),
            &format!(".github/workflows/w{i:02}.yml"),
            &workflow_with_jobs(jobs, 1),
        );
    }
    run_settled(dir.path());
    let entry = entry_of(dir.path(), PUSH_TO_RELEASE);
    let sources: Vec<&str> = entry.sources.iter().map(|s| s.path.as_str()).collect();
    let expected: Vec<String> = [5, 11, 1, 2, 3, 4, 6, 7, 8, 9]
        .iter()
        .map(|i| format!(".github/workflows/w{i:02}.yml"))
        .collect();
    assert_eq!(sources, expected);
    // Every file still has its note and its line in the guide.
    let guide = read(&dir.path().join("obsidian"), PUSH_TO_RELEASE);
    assert!(guide.contains("[[CI Workflow (w10.yml)]]"), "{guide}");
}

#[test]
fn a_job_that_calls_a_workflow_that_cannot_be_read_links_to_its_note() {
    let dir = ci_fixture();
    write(dir.path(), ".github/workflows/broken.yml", "jobs: [oops\n");
    write(
        dir.path(),
        ".github/workflows/caller.yml",
        "on: push\njobs:\n  call:\n    uses: ./.github/workflows/broken.yml\n    secrets: inherit\n",
    );
    run_settled(dir.path());
    let note = read(
        &dir.path().join("obsidian"),
        "05-Operations/CI Workflow (caller.yml).md",
    );
    assert!(
        note.contains("- `call`: Calls [[CI Workflow (broken.yml)]]. Passes on all its secrets.\n"),
        "{note}"
    );
}

#[test]
fn what_a_workflow_file_holds_is_shown_as_it_is_and_never_too_long() {
    let dir = ci_fixture();
    let long = "b".repeat(10_000);
    write(
        dir.path(),
        ".github/workflows/odd.yml",
        &format!(
            "on:\n  push:\n    branches: ['{long}']\nenv:\n  A: 1\n  B: 2\njobs:\n  big:\n    runs-on: '{long}'\n    strategy:\n      matrix: ${{{{ fromJSON(needs.x.outputs.m) }}}}\n    secrets:\n      TOKEN: x\n    steps:\n      - run: echo hi\n  inherit:\n    uses: org/repo/.github/workflows/x.yml@v1\n    secrets: inherit\n"
        ),
    );
    run_settled(dir.path());
    let note = read(
        &dir.path().join("obsidian"),
        "05-Operations/CI Workflow (odd.yml).md",
    );
    for line in note.lines() {
        assert!(line.chars().count() < 400, "{}", line.chars().count());
    }
    assert!(
        note.contains(&format!("branches: `{}…`.", "b".repeat(120))),
        "{note}"
    );
    assert!(
        note.contains("## Jobs\n\nEnvironment variables for every job: `A` and `B`.\n\n- `big`:"),
        "{note}"
    );
    assert!(
        note.contains(" Matrix: `${{ fromJSON(needs.x.outputs.m) }}`."),
        "{note}"
    );
    assert!(note.contains(" Secrets: `TOKEN`."), "{note}");
    assert!(
        note.contains(
            "- `inherit`: Calls `org/repo/.github/workflows/x.yml@v1`. Passes on all its secrets.\n"
        ),
        "{note}"
    );
}
