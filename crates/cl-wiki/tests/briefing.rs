//! The session-start briefing against a real repository and vault.

mod support;

use std::fs;
use std::path::Path;
use std::process::Command;

use cl_core::auto_explain::{Count, DEFAULT};
use cl_core::proposal_review::Mode;
use cl_index::Index;
use cl_vault::features::{FEATURES_PROPOSAL, Feature, Features};
use cl_vault::proposal;
use cl_wiki::briefing::{self, Explain, Host, Review, review_for};
use cl_wiki::service;

fn git(root: &Path, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["-c", "user.name=Ann", "-c", "user.email=dev@example.com"])
        .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
        .args(args)
        .output()
        .expect("git is installed");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn commit(root: &Path, message: &str) {
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", message]);
}

/// Scan and generate the vault the way `codelore update` does, with the
/// index kept in memory.
fn update(root: &Path) {
    let mut index = Index::open_in_memory().unwrap();
    support::no_model_server();
    let facts = service::reindex(root, &mut index).unwrap();
    let metrics = index.metrics().unwrap();
    cl_wiki::generate(root, &facts, &metrics, cl_wiki::git::head_commit(root)).unwrap();
}

#[test]
fn reports_a_missing_wiki_then_its_state() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    git(r, &["init", "-q", "-b", "main"]);
    write(
        r,
        "Cargo.toml",
        "[package]\nname = \"demo\"\ndescription = \"Demo crate\"\n",
    );
    write(
        r,
        "src/lib.rs",
        "//! Demo crate.\npub mod math;\n\n/// Entry point.\npub fn run() -> u64 { math::double(21) }\n",
    );
    write(
        r,
        "src/math.rs",
        "//! Arithmetic helpers.\n\n/// Doubles a number.\npub fn double(x: u64) -> u64 { x * 2 }\n",
    );
    commit(r, "first");

    let none = briefing::session_start(r, Explain::Facts, Review::Off).unwrap();
    assert!(none.contains("no wiki has been generated"), "{none}");
    assert!(none.contains("`sync_wiki`") && none.contains("`get_overview`"));
    assert_eq!(briefing::vault_root(r), None);

    update(r);
    let fresh = briefing::session_start(r, Explain::Facts, Review::Off).unwrap();
    assert!(
        fresh.contains("Its home note is `obsidian/_HOME.md`."),
        "{fresh}"
    );
    assert!(
        fresh.contains("The wiki is up to date with the code at HEAD."),
        "{fresh}"
    );
    // Committing the wiki itself moves HEAD but changes no code, so the wiki
    // is still current.
    commit(r, "add the wiki");
    let committed = briefing::session_start(r, Explain::Facts, Review::Off).unwrap();
    assert!(
        committed.contains("The wiki is up to date with the code at HEAD."),
        "{committed}"
    );
    assert!(!service::is_stale(r).unwrap());
    assert!(fresh.contains("Pending proposals: 0.\n"), "{fresh}");
    // Rules wrote the notes; none has an explanation yet.
    let waiting = cl_wiki::explanations::waiting_counts(r).unwrap();
    assert!(
        waiting.unexplained >= 2 && waiting.behind == 0,
        "{waiting:?}"
    );
    assert!(
        fresh.contains(&format!(
            "Notes waiting for an explanation: {} (0 whose explanation may be behind the code, {} never explained).",
            waiting.unexplained, waiting.unexplained
        )),
        "{fresh}"
    );
    assert!(
        fresh.contains("`list_waiting_notes`, `get_note_brief` and `submit_note`")
            && fresh.contains("write notes when the user asks"),
        "{fresh}"
    );
    assert!(fresh.contains("`get_overview`") && fresh.contains("`get_context`"));
    assert!(
        fresh.lines().count() <= 6,
        "the briefing stays short:\n{fresh}"
    );
    // A session started in a subfolder finds the repository's vault.
    assert_eq!(briefing::vault_root(&r.join("src")).as_deref(), Some(r));

    // A human edit followed by a source change queues a proposal, and a new
    // commit leaves the wiki behind HEAD.
    let note = r.join("obsidian/01-Core/demo/Math Module.md");
    let text = fs::read_to_string(&note).unwrap();
    fs::write(&note, text + "\n## Gotchas\n\n- Mine.\n").unwrap();
    write(
        r,
        "src/math.rs",
        "//! Arithmetic helpers for the demo.\n\n/// Doubles a number.\npub fn double(x: u64) -> u64 { x * 2 }\n",
    );
    update(r);
    assert_eq!(proposal::list(&r.join("obsidian")).unwrap().len(), 1);
    commit(r, "second");
    let stale = briefing::session_start(r, Explain::Facts, Review::Off).unwrap();
    assert!(stale.contains("The wiki is stale"), "{stale}");
    assert!(stale.contains("Pending proposals: 1 ("), "{stale}");
}

/// The line of `text` about waiting notes.
fn waiting_line(text: &str) -> &str {
    text.lines()
        .find(|l| l.starts_with("Notes waiting for an explanation:"))
        .unwrap_or_else(|| panic!("no waiting line in {text}"))
}

#[test]
fn the_waiting_line_names_the_notes_that_lack_the_section_about_their_tests() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(
        r,
        "Cargo.toml",
        "[package]\nname = \"demo\"\ndescription = \"Demo crate\"\n",
    );
    write(
        r,
        "src/lib.rs",
        "//! Demo crate.\npub mod math;\n\n/// Entry point.\npub fn run() -> u64 { math::double(21) }\n",
    );
    write(
        r,
        "src/math.rs",
        "//! Arithmetic helpers.\n\n/// Doubles a number.\npub fn double(x: u64) -> u64 { x * 2 }\n",
    );
    write(
        r,
        "tests/math.rs",
        "use demo::math::double;\n\n#[test]\nfn doubles() {\n    assert_eq!(double(2), 4);\n}\n",
    );
    update(r);
    let other = tempfile::tempdir().unwrap();

    // None lacks it: the line is as it always was.
    let waiting = cl_wiki::explanations::waiting_counts(r).unwrap();
    assert_eq!((waiting.behind, waiting.incomplete), (0, 0), "{waiting:?}");
    let n = waiting.unexplained;
    let text = briefing::session_start(r, Explain::Facts, Review::Off).unwrap();
    assert!(
        waiting_line(&text).starts_with(&format!(
            "Notes waiting for an explanation: {n} (0 whose explanation may be behind the code, {n} never explained). CodeLore writes each note's facts"
        )),
        "{text}"
    );
    let text = briefing::other_project_briefing(other.path(), r)
        .unwrap()
        .unwrap();
    assert_eq!(
        waiting_line(&text),
        format!(
            "Notes waiting for an explanation: {n} (0 whose explanation may be behind the code, {n} never explained)."
        )
    );

    // An agent explains the tested module but says nothing of its tests.
    let note = "01-Core/demo/Math Module.md";
    let brief = cl_wiki::explanations::brief(r, note).unwrap();
    assert!(
        brief
            .yours
            .iter()
            .any(|y| y.heading == cl_vault::TESTS_SECTION)
    );
    let sent = cl_wiki::explanations::Submission {
        base: brief.base,
        sections: vec![cl_wiki::explanations::Written {
            heading: "How it works".into(),
            text: "Each helper is one multiplication.".into(),
        }],
        ..Default::default()
    };
    assert!(matches!(
        cl_wiki::explanations::submit(r, note, &sent).unwrap(),
        cl_wiki::explanations::Outcome::Saved { .. }
    ));
    let u = n - 1;
    let all = u + 1;
    let text = briefing::session_start(r, Explain::Facts, Review::Off).unwrap();
    assert!(
        waiting_line(&text).starts_with(&format!(
            "Notes waiting for an explanation: {all} (0 whose explanation may be behind the code, {u} never explained, 1 without the section about their tests). CodeLore writes each note's facts"
        )),
        "{text}"
    );
    let text = briefing::other_project_briefing(other.path(), r)
        .unwrap()
        .unwrap();
    assert_eq!(
        waiting_line(&text),
        format!(
            "Notes waiting for an explanation: {all} (0 whose explanation may be behind the code, {u} never explained, 1 without the section about their tests)."
        )
    );
}

#[test]
fn the_line_about_waiting_notes_goes_when_none_waits() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "Cargo.toml", "[package]\nname = \"demo\"\n");
    write(r, "src/lib.rs", "//! Demo crate.\npub fn run() {}\n");
    update(r);
    assert!(
        briefing::session_start(r, Explain::Facts, Review::Off)
            .unwrap()
            .contains("Notes waiting for an explanation:")
    );
    // Every note is explained, as after an agent wrote them all.
    let vault = r.join("obsidian");
    let mut meta = cl_vault::VaultMeta::load(&vault).unwrap();
    for entry in meta.notes.values_mut().filter(|e| e.kind.explainable()) {
        entry.explained = Some(cl_vault::Explained {
            sections: vec![],
            sources: vec![],
            commit: None,
        });
    }
    meta.save(&vault).unwrap();
    list_features(r);
    for explain in [
        Explain::Facts,
        Explain::ClaudeCode(DEFAULT),
        Explain::Codex(Count::All),
    ] {
        let text = briefing::session_start(r, explain, Review::Off).unwrap();
        assert!(
            !text.contains("waiting for an explanation") && !text.contains("auto explaining"),
            "{explain:?}: {text}"
        );
        assert!(text.contains("Pending proposals: 0.\n"), "{text}");
    }
}

/// Give the wiki at `root` a list of features that holds every note of it.
fn list_features(root: &Path) {
    list_of(root, "01-Core")
        .save(&root.join("obsidian"))
        .unwrap();
}

/// A list of one feature, which holds the notes `member` names.
fn list_of(root: &Path, member: &str) -> Features {
    let mut list = Features {
        commit: cl_wiki::git::head_commit(root),
        features: vec![Feature {
            name: "Everything".into(),
            says: "All that the program does.".into(),
            members: vec![member.into()],
            ..Feature::default()
        }],
        ..Features::default()
    };
    list.mark_written();
    list
}

/// Mark every note that can be explained as explained, as after an agent
/// wrote them all.
fn explain_all(root: &Path) {
    let vault = root.join("obsidian");
    let mut meta = cl_vault::VaultMeta::load(&vault).unwrap();
    for entry in meta.notes.values_mut().filter(|e| e.kind.explainable()) {
        entry.explained = Some(cl_vault::Explained {
            sections: vec![],
            sources: vec![],
            commit: None,
        });
    }
    meta.save(&vault).unwrap();
}

/// The case nothing covered: every note is explained, then the code moves
/// on. Which notes are behind is only found by a sync, so no note waits and
/// the batch order has nothing to hang on.
#[test]
fn a_wiki_behind_the_code_with_no_note_waiting_orders_a_sync() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    git(r, &["init", "-q", "-b", "main"]);
    write(r, ".codeloreignore", "docs/guide/\n");
    write(r, "Cargo.toml", "[package]\nname = \"demo\"\n");
    write(r, "src/lib.rs", "//! Demo crate.\npub fn run() {}\n");
    commit(r, "first");
    update(r);
    explain_all(r);
    list_features(r);
    commit(r, "the wiki");
    let synced = cl_wiki::git::head_commit(r).unwrap();
    assert_eq!(cl_wiki::explanations::waiting_counts(r).unwrap().total(), 0);

    // Up to date: nothing is ordered, by the briefing or at a turn's end.
    let fresh = briefing::brief(r, Explain::ClaudeCode(DEFAULT), Review::Off, false).unwrap();
    assert!(fresh.text.contains("up to date"), "{}", fresh.text);
    assert!(!fresh.text.contains("auto explaining"), "{}", fresh.text);
    assert_eq!(fresh.ordered_head, None);
    assert_eq!(
        briefing::stop(r, DEFAULT, None, false).unwrap(),
        briefing::Stop::Judged(synced.clone())
    );
    assert_eq!(
        briefing::stop(r, DEFAULT, Some(&synced), false).unwrap(),
        briefing::Stop::Silent
    );

    // A commit a sync would not read changes nothing.
    write(r, "docs/guide/page.md", "# Page\n");
    commit(r, "the guide");
    let guide = cl_wiki::git::head_commit(r).unwrap();
    assert!(
        briefing::session_start(r, Explain::ClaudeCode(DEFAULT), Review::Off)
            .unwrap()
            .contains("up to date")
    );
    assert_eq!(
        briefing::stop(r, DEFAULT, Some(&synced), false).unwrap(),
        briefing::Stop::Judged(guide)
    );

    // The code moves on.
    write(
        r,
        "src/lib.rs",
        "//! Demo crate.\npub fn run() {}\npub fn more() {}\n",
    );
    commit(r, "more code");
    let head = cl_wiki::git::head_commit(r).unwrap();
    assert_eq!(cl_wiki::explanations::waiting_counts(r).unwrap().total(), 0);

    let facts = briefing::brief(r, Explain::Facts, Review::Off, false).unwrap();
    assert!(facts.text.contains("The wiki is stale"), "{}", facts.text);
    assert!(!facts.text.contains("auto explaining"), "{}", facts.text);
    assert_eq!(facts.ordered_head, None);

    let claude = briefing::brief(r, Explain::ClaudeCode(Count::All), Review::Off, false).unwrap();
    assert!(
        claude.text.contains("The MCP tool `sync_wiki` brings it up to date. The user turned on auto explaining:")
            && claude.text.contains("launch the `codelore:note-writer` agent in the background to sync the wiki and explain up to 20 of the notes that wait after it"),
        "{}",
        claude.text
    );
    assert!(
        !claude.text.contains("waiting for an explanation"),
        "{}",
        claude.text
    );
    assert_eq!(claude.ordered_head.as_deref(), Some(head.as_str()));

    let codex = briefing::brief(r, Explain::Codex(DEFAULT), Review::Off, false).unwrap();
    assert!(
        codex
            .text
            .contains("call `sync_wiki`, then explain up to 20 of the notes that wait after it")
            && !codex.text.contains("note-writer"),
        "{}",
        codex.text
    );
    assert_eq!(codex.ordered_head.as_deref(), Some(head.as_str()));

    for text in [&facts.text, &claude.text, &codex.text] {
        assert!(text.lines().count() <= 5, "{text}");
    }

    // At the end of a turn: once for this commit.
    match briefing::stop(r, Count::All, Some(&synced), false).unwrap() {
        briefing::Stop::Order {
            head: ordered,
            reason,
        } => {
            assert_eq!(ordered, head);
            assert!(
                reason.contains("the wiki is behind the code")
                    && reason.contains("call the MCP tool `sync_wiki` once")
                    && reason.contains(&format!("HEAD is {}", &head[..10])),
                "{reason}"
            );
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        briefing::stop(r, Count::All, Some(&head), false).unwrap(),
        briefing::Stop::Silent
    );

    // The sync brings it up to date, and marks what the change left behind.
    update(r);
    assert_eq!(
        briefing::stop(r, Count::All, None, false).unwrap(),
        briefing::Stop::Judged(head)
    );
}

/// With notes waiting, the batch that is ordered syncs first, so the stale
/// line stays a fact; the commit is still the one the briefing ordered for.
#[test]
fn a_wiki_behind_the_code_with_notes_waiting_keeps_the_batch_order() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    git(r, &["init", "-q", "-b", "main"]);
    write(r, "Cargo.toml", "[package]\nname = \"demo\"\n");
    write(r, "src/lib.rs", "//! Demo crate.\npub fn run() {}\n");
    commit(r, "first");
    update(r);
    write(r, "src/more.rs", "//! More.\npub fn more() {}\n");
    commit(r, "more code");
    let head = cl_wiki::git::head_commit(r).unwrap();

    let claude = briefing::brief(r, Explain::ClaudeCode(DEFAULT), Review::Off, false).unwrap();
    assert!(
        claude
            .text
            .contains("The MCP tool `sync_wiki` brings it up to date.\n"),
        "{}",
        claude.text
    );
    assert!(
        claude.text.contains("Notes waiting for an explanation:")
            && claude.text.contains(
                "launch the `codelore:note-writer` agent in the background to explain up to"
            ),
        "{}",
        claude.text
    );
    assert!(!claude.text.contains("to sync the wiki"), "{}", claude.text);
    assert_eq!(claude.ordered_head.as_deref(), Some(head.as_str()));
    assert!(claude.text.lines().count() <= 6, "{}", claude.text);
}

/// A hook never orders the first wiki of a repository, and has nothing to
/// compare without a commit.
#[test]
fn the_end_of_a_turn_orders_nothing_without_a_wiki_or_a_commit() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "src/lib.rs", "//! Demo crate.\npub fn run() {}\n");
    assert_eq!(
        briefing::stop(r, DEFAULT, None, false).unwrap(),
        briefing::Stop::Silent
    );
    git(r, &["init", "-q", "-b", "main"]);
    assert_eq!(
        briefing::stop(r, DEFAULT, None, false).unwrap(),
        briefing::Stop::Silent
    );
    commit(r, "first");
    assert_eq!(
        briefing::stop(r, DEFAULT, None, false).unwrap(),
        briefing::Stop::Silent
    );
}

#[test]
fn the_waiting_line_orders_a_batch_for_each_host() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "Cargo.toml", "[package]\nname = \"demo\"\n");
    write(r, "src/lib.rs", "//! Demo crate.\npub fn run() {}\n");
    update(r);
    // The demo has fewer notes than one agent is lent, so one agent gets
    // them all, whatever the count.
    let waiting = cl_wiki::explanations::waiting_counts(r).unwrap().total();
    assert!(
        (1..cl_wiki::explanations::MAX_LIMIT).contains(&waiting),
        "{waiting}"
    );
    let up_to = format!("up to {waiting} waiting notes");

    let facts = briefing::session_start(r, Explain::Facts, Review::Off).unwrap();
    assert!(facts.contains("write notes when the user asks"), "{facts}");
    assert!(!facts.contains("auto explaining"), "{facts}");

    let claude = briefing::session_start(r, Explain::ClaudeCode(Count::All), Review::Off).unwrap();
    assert!(
        claude.contains("launch the `codelore:note-writer` agent")
            && claude.contains(&up_to)
            && claude.contains("plan mode"),
        "{claude}"
    );
    assert!(
        !claude.contains("write notes when the user asks"),
        "{claude}"
    );

    let codex = briefing::session_start(r, Explain::Codex(DEFAULT), Review::Off).unwrap();
    assert!(
        codex.contains("`write-notes`") && codex.contains(&up_to),
        "{codex}"
    );
    assert!(!codex.contains("note-writer"), "{codex}");

    for text in [&facts, &claude, &codex] {
        assert!(text.lines().count() <= 6, "{text}");
    }
}

#[test]
fn a_folder_without_git_is_not_called_stale() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "Cargo.toml", "[package]\nname = \"demo\"\n");
    write(r, "src/lib.rs", "//! Demo crate.\npub fn run() {}\n");
    update(r);
    let text = briefing::session_start(r, Explain::Facts, Review::Off).unwrap();
    assert!(text.contains("no git HEAD"), "{text}");
    assert!(!text.contains("stale"), "{text}");
}

#[test]
fn a_linked_worktree_is_told_from_the_main_checkout() {
    let dir = tempfile::tempdir().unwrap();
    let main = dir.path().join("main");
    fs::create_dir(&main).unwrap();
    git(&main, &["init", "-q", "-b", "main"]);
    write(&main, "a.txt", "one\n");
    git(&main, &["add", "-A"]);
    git(&main, &["commit", "-q", "-m", "first"]);
    assert!(!cl_wiki::git::is_linked_worktree(&main));

    let linked = dir.path().join("linked");
    git(
        &main,
        &[
            "worktree",
            "add",
            "-q",
            linked.to_str().unwrap(),
            "-b",
            "side",
        ],
    );
    assert!(cl_wiki::git::is_linked_worktree(&linked));
    assert!(!cl_wiki::git::is_linked_worktree(&main));

    let bare = tempfile::tempdir().unwrap();
    assert!(!cl_wiki::git::is_linked_worktree(bare.path()));
}

#[test]
fn a_note_that_waits_to_be_retired_is_no_note_of_the_wiki() {
    const NOTE: &str = "06-Notes/Quokka Settings.md";
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    git(r, &["init", "-q", "-b", "main"]);
    write(r, "Cargo.toml", "[package]\nname = \"demo\"\n");
    write(r, "src/lib.rs", "//! Demo crate.\npub fn run() {}\n");
    write(r, "legacy/quokka.cfg", "mode = old\nretries = 3\n");
    write(
        r,
        &format!("obsidian/{NOTE}"),
        "---\ntags: [notes]\n---\n\n# Quokka Settings\n\n> Mine, about the quokka.\n\n## Source\n\n- `legacy/quokka.cfg`\n",
    );
    update(r);
    commit(r, "code and wiki");
    fs::remove_dir_all(r.join("legacy")).unwrap();
    commit(r, "retire legacy");
    update(r);

    let meta = cl_vault::VaultMeta::load(&r.join("obsidian")).unwrap();
    assert_eq!(
        meta.by_path(NOTE).unwrap().gone,
        Some(cl_vault::Gone::Pending)
    );
    let live = meta.notes.len() - 1;
    assert_eq!(meta.live_notes(), live);

    // The briefing and the status count the notes that describe something.
    let text = briefing::session_start(r, Explain::Facts, Review::Off).unwrap();
    assert!(
        text.contains(&format!("a maintained wiki of {live} notes")),
        "{text}"
    );
    let mut index = Index::open_in_memory().unwrap();
    support::no_model_server();
    service::reindex(r, &mut index).unwrap();
    assert_eq!(cl_wiki::query::status(r, &index).unwrap().notes, live);
    // A search does not answer from it.
    assert_eq!(service::index_notes(r, &mut index).unwrap(), live);
    // Read by name, it says what it is.
    let note = cl_wiki::query::read_note(r, NOTE).unwrap();
    assert_eq!(note.info.state, cl_vault::NoteState::Gone);
    assert_eq!(note.info.gone, Some(cl_vault::Gone::Pending));
    // One finding, not one for each path it names.
    let drift = cl_wiki::health::doc_drift(r, &index).unwrap().drift;
    let found: Vec<_> = drift.iter().filter(|d| d.note == NOTE).collect();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].kind, cl_wiki::health::DriftKind::SubjectGone);
    assert!(found[0].detail.contains("retire proposal"), "{found:?}");
}

/// A synced demo repository with `count` proposals that wait.
fn repo_with_proposals(count: usize) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "Cargo.toml", "[package]\nname = \"demo\"\n");
    write(r, "src/lib.rs", "//! Demo crate.\npub fn run() {}\n");
    update(r);
    let vault = r.join("obsidian");
    for n in 0..count {
        proposal::create(
            &vault,
            &format!("extra{n}"),
            &format!("01-Core/Extra{n}.md"),
            "",
            "# Extra\n",
            &format!("inputhash{n:04}"),
            "code changed",
        )
        .unwrap();
    }
    assert_eq!(proposal::pending_count(&vault).unwrap(), count);
    dir
}

#[test]
fn the_proposals_line_orders_a_review_for_each_host() {
    let dir = repo_with_proposals(3);
    let r = dir.path();

    let claude = briefing::session_start(r, Explain::Facts, Review::ClaudeCode).unwrap();
    assert!(
        claude.contains("The user turned on auto review: when the user sends their first message")
            && claude.contains("unless you are in plan mode")
            && claude.contains("launch the `codelore:proposal-reviewer` agent in the background")
            && claude.contains("to review the 3 proposals that wait")
            && claude.contains("it is reviewing wiki proposals")
            && claude.contains("Do not decide these proposals yourself."),
        "{claude}"
    );
    assert!(!claude.contains("review-proposals"), "{claude}");
    assert!(claude.contains("Pending proposals: 3 "), "{claude}");

    let codex = briefing::session_start(r, Explain::Facts, Review::Codex).unwrap();
    assert!(
        codex.contains("The user turned on auto review: after you finish the user's first request")
            && codex.contains("unless you are in plan mode")
            && codex.contains("review the 3 proposals that wait with the `review-proposals` skill")
            && codex.contains("how many you approved and how many you held for them."),
        "{codex}"
    );
    assert!(!codex.contains("proposal-reviewer"), "{codex}");

    // The briefing is the facts plus the one line.
    let facts = briefing::session_start(r, Explain::Facts, Review::Off).unwrap();
    assert!(!facts.contains("auto review"), "{facts}");
    for (text, key) in [(&claude, "proposal-reviewer"), (&codex, "review-proposals")] {
        let extra: Vec<&str> = text.lines().filter(|l| !facts.contains(l)).collect();
        assert_eq!(extra.len(), 1, "{extra:?}");
        assert!(extra[0].contains(key), "{extra:?}");
    }
}

#[test]
fn one_proposal_is_named_in_the_singular() {
    let dir = repo_with_proposals(1);
    let r = dir.path();
    let claude = briefing::session_start(r, Explain::Facts, Review::ClaudeCode).unwrap();
    assert!(
        claude.contains("to review the 1 proposal that wait"),
        "{claude}"
    );
    assert!(!claude.contains("1 proposals"), "{claude}");
    let codex = briefing::session_start(r, Explain::Facts, Review::Codex).unwrap();
    assert!(codex.contains("review the 1 proposal that wait"), "{codex}");
    assert!(!codex.contains("1 proposals"), "{codex}");
}

#[test]
fn no_review_is_ordered_when_nothing_waits() {
    let dir = repo_with_proposals(0);
    let r = dir.path();
    for review in [Review::ClaudeCode, Review::Codex] {
        let text = briefing::session_start(r, Explain::Facts, review).unwrap();
        assert!(!text.contains("auto review"), "{review:?}: {text}");
        assert!(text.contains("Pending proposals: 0.\n"), "{text}");
    }
    // A decided proposal does not wait.
    let vault = r.join("obsidian");
    let made = proposal::create(
        &vault,
        "n",
        "01-Core/N.md",
        "",
        "# N\n",
        "inputhash0001",
        "r",
    )
    .unwrap();
    proposal::reject(&vault, &made.id).unwrap();
    let text = briefing::session_start(r, Explain::Facts, Review::ClaudeCode).unwrap();
    assert!(!text.contains("auto review"), "{text}");
}

#[test]
fn a_review_is_ordered_only_for_proposals_no_reviewer_held() {
    let dir = repo_with_proposals(3);
    let r = dir.path();
    let vault = r.join("obsidian");
    let ids = proposal::pending_ids(&vault).unwrap();
    proposal::hold(
        &vault,
        &ids[0],
        proposal::Held::now("auto review (m)", "why"),
    )
    .unwrap();

    // The fact line counts all three; the order names the two left.
    let claude = briefing::session_start(r, Explain::Facts, Review::ClaudeCode).unwrap();
    assert!(claude.contains("Pending proposals: 3 "), "{claude}");
    assert!(
        claude.contains("to review the 2 proposals that wait"),
        "{claude}"
    );
    let codex = briefing::session_start(r, Explain::Facts, Review::Codex).unwrap();
    assert!(
        codex.contains("review the 2 proposals that wait"),
        "{codex}"
    );

    // Every one held: still pending, but nothing to order.
    for id in &ids[1..] {
        proposal::hold(&vault, id, proposal::Held::now("auto review (m)", "why")).unwrap();
    }
    for review in [Review::ClaudeCode, Review::Codex] {
        let text = briefing::session_start(r, Explain::Facts, review).unwrap();
        assert!(text.contains("Pending proposals: 3 "), "{text}");
        assert!(!text.contains("auto review"), "{review:?}: {text}");
    }
}

#[test]
fn off_orders_no_review_and_the_other_project_is_told_none() {
    let dir = repo_with_proposals(2);
    let r = dir.path();
    let off = briefing::session_start(r, Explain::Facts, Review::Off).unwrap();
    assert!(!off.contains("auto review"), "{off}");
    assert!(off.contains("Pending proposals: 2 "), "{off}");
    let other = tempfile::tempdir().unwrap();
    let text = briefing::other_project_briefing(other.path(), r)
        .unwrap()
        .expect("a briefing for the other project");
    assert!(!text.contains("auto review"), "{text}");
}

#[test]
fn a_review_is_ordered_only_for_auto_review_in_a_fresh_plain_session() {
    for (host, review) in [
        (Host::ClaudeCode, Review::ClaudeCode),
        (Host::Codex, Review::Codex),
    ] {
        for source in ["startup", "resume", "clear"] {
            assert_eq!(
                review_for(host, Mode::Auto, Some(source), false, false),
                review,
                "{source}"
            );
        }
        // Not the other modes: a person decides, or the backend does.
        for mode in [Mode::Ask, Mode::ApproveAll] {
            assert_eq!(
                review_for(host, mode, Some("startup"), false, false),
                Review::Off,
                "{mode:?}"
            );
        }
        // Not in plan mode, not in a linked checkout.
        assert_eq!(
            review_for(host, Mode::Auto, Some("startup"), true, false),
            Review::Off
        );
        assert_eq!(
            review_for(host, Mode::Auto, Some("startup"), false, true),
            Review::Off
        );
        // Not when the session is not a fresh one, or the source is unknown.
        for source in [Some("compact"), Some("other"), None] {
            assert_eq!(
                review_for(host, Mode::Auto, source, false, false),
                Review::Off,
                "{source:?}"
            );
        }
    }
}

/// The line of `text` about the list of features, if it has one.
fn features_line(text: &str) -> Option<&str> {
    text.lines().find(|l| l.starts_with("Features: "))
}

#[test]
fn a_wiki_without_a_list_of_features_orders_one_and_then_says_nothing_of_it() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "Cargo.toml", "[package]\nname = \"demo\"\n");
    write(r, "src/lib.rs", "//! Demo crate.\npub fn run() {}\n");
    // No wiki yet: a list comes after one.
    let none = briefing::session_start(r, Explain::ClaudeCode(DEFAULT), Review::Off).unwrap();
    assert_eq!(features_line(&none), None, "{none}");
    update(r);

    let order = |explain| {
        let text = briefing::session_start(r, explain, Review::Off).unwrap();
        features_line(&text).map(str::to_string)
    };
    let claude = order(Explain::ClaudeCode(DEFAULT)).unwrap();
    assert!(
        claude.contains("launch the `codelore:feature-writer` agent in the background to write the list of features"),
        "{claude}"
    );
    let codex = order(Explain::Codex(DEFAULT)).unwrap();
    assert!(
        codex.contains("write the list of features with the `write-features` skill"),
        "{codex}"
    );
    let facts = order(Explain::Facts).unwrap();
    assert!(
        facts.contains("has no list") && !facts.contains("auto explaining"),
        "{facts}"
    );

    // The plugin of before the rename has nothing that writes it, and the
    // agent of another project is told nothing of it.
    let legacy = briefing::brief(r, Explain::ClaudeCode(DEFAULT), Review::Off, true).unwrap();
    assert_eq!(features_line(&legacy.text), None, "{}", legacy.text);
    let other = tempfile::tempdir().unwrap();
    let text = briefing::other_project_briefing(other.path(), r)
        .unwrap()
        .unwrap();
    assert_eq!(features_line(&text), None, "{text}");

    // A list that holds every note ends it.
    list_features(r);
    for explain in [
        Explain::Facts,
        Explain::ClaudeCode(DEFAULT),
        Explain::Codex(DEFAULT),
    ] {
        assert_eq!(order(explain), None, "{explain:?}");
    }

    // One that cannot be read breaks no briefing.
    fs::write(
        cl_vault::features::features_file(&r.join("obsidian")),
        "{ nope",
    )
    .unwrap();
    assert_eq!(order(Explain::ClaudeCode(DEFAULT)), None);
    let text = briefing::session_start(r, Explain::ClaudeCode(DEFAULT), Review::Off).unwrap();
    assert!(text.contains("Pending proposals: 0.\n"), "{text}");
}

#[test]
fn a_list_that_leaves_notes_out_orders_an_update_unless_a_new_one_waits() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "Cargo.toml", "[package]\nname = \"demo\"\n");
    write(r, "src/lib.rs", "//! Demo crate.\npub fn run() {}\n");
    update(r);
    // Its one member is gone, so it holds nothing.
    let vault = r.join("obsidian");
    let list = list_of(r, "01-Core/gone");
    list.save(&vault).unwrap();
    let (missing, all) = cl_wiki::features::unplaced(r).unwrap().unwrap();
    assert!(missing * 10 > all, "{missing} of {all}");

    let text = briefing::session_start(r, Explain::ClaudeCode(DEFAULT), Review::Off).unwrap();
    let line = features_line(&text).unwrap();
    assert!(
        line.starts_with(&format!(
            "Features: {missing} of {all} notes about the code are in no feature of the list."
        )) && line.contains("`codelore:feature-writer`")
            && line.contains("to update the list of features"),
        "{line}"
    );
    let facts = briefing::session_start(r, Explain::Facts, Review::Off).unwrap();
    assert_eq!(features_line(&facts), None, "{facts}");

    // A person edited the list and an agent's new one waits for them: the
    // next session writes no other.
    let made = proposal::create(
        &vault,
        FEATURES_PROPOSAL,
        ".codelore/features.json",
        &list.to_text().unwrap(),
        "{}",
        "inputhash0001",
        "a new list",
    )
    .unwrap();
    let text = briefing::session_start(r, Explain::ClaudeCode(DEFAULT), Review::Off).unwrap();
    assert_eq!(features_line(&text), None, "{text}");
    // They turn it down: no session writes the same list again, until clearly
    // more notes are in none than then.
    let now = 100 * missing / all;
    proposal::record_not_placed(&vault, &made.id, now).unwrap();
    proposal::reject(&vault, &made.id).unwrap();
    let text = briefing::session_start(r, Explain::ClaudeCode(DEFAULT), Review::Off).unwrap();
    assert_eq!(features_line(&text), None, "{text}");
    proposal::record_not_placed(&vault, &made.id, now - 10).unwrap();
    let text = briefing::session_start(r, Explain::ClaudeCode(DEFAULT), Review::Off).unwrap();
    assert!(features_line(&text).is_some(), "{text}");
}
