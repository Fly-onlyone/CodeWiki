use super::*;

fn hand_note(title: &str, body: &str) -> String {
    format!("---\ntags: [notes]\n---\n\n# {title}\n\n> Mine.\n\n{body}\n")
}

const OLD_SERVICE: &str = "06-Notes/Old Service.md";

const TEXT_ONLY: &str = "06-Notes/Text Only.md";

const MIXED: &str = "06-Notes/Mixed.md";

const GLOSSARY: &str = "06-Notes/Glossary.md";

const MOVED_NOTE: &str = "06-Notes/Moved Tool.md";

/// The fixture as a git repository with five notes its owner wrote by hand
/// about files under `legacy/`, a first run done and everything committed.
fn hand_written() -> tempfile::TempDir {
    let dir = fixture();
    let r = dir.path();
    for file in ["service", "util", "moved"] {
        write(
            r,
            &format!("legacy/{file}.cfg"),
            &format!("# the {file} settings\nname = {file}\nmode = old\nretries = 3\n"),
        );
    }
    let vault = r.join("obsidian");
    write(
        &vault,
        OLD_SERVICE,
        &hand_note(
            "Old Service",
            "## Source\n\n- `legacy/service.cfg`\n\nIt also reads `legacy/util.cfg`.",
        ),
    );
    write(
        &vault,
        TEXT_ONLY,
        &hand_note("Text Only", "The helpers live in `legacy/util.cfg`."),
    );
    write(
        &vault,
        MIXED,
        &hand_note(
            "Mixed",
            "Old settings in `legacy/service.cfg`, the book in `crates/engine/src/book.rs`.",
        ),
    );
    write(
        &vault,
        GLOSSARY,
        &hand_note("Glossary", "A `tick` is the smallest step of a price."),
    );
    write(
        &vault,
        MOVED_NOTE,
        &hand_note("Moved Tool", "## Source\n\n- `legacy/moved.cfg`"),
    );
    run(r);
    git(r, &["init", "-q", "-b", "main"]);
    commit_all(r, "code and wiki");
    dir
}

/// Delete two of the legacy files and move the third.
fn retire_legacy(root: &Path) {
    fs::remove_file(root.join("legacy/service.cfg")).unwrap();
    fs::remove_file(root.join("legacy/util.cfg")).unwrap();
    fs::create_dir_all(root.join("tools")).unwrap();
    git(root, &["mv", "legacy/moved.cfg", "tools/moved.cfg"]);
}

fn retire_proposals(vault: &Path) -> Vec<proposal::Proposal> {
    proposal::list(vault)
        .unwrap()
        .into_iter()
        .filter(|p| p.kind == cl_vault::ProposalKind::Retire)
        .collect()
}

#[test]
fn hand_written_notes_about_deleted_code_wait_in_one_retire_proposal() {
    let dir = hand_written();
    let r = dir.path();
    let vault = r.join("obsidian");
    let before: Vec<String> = [OLD_SERVICE, TEXT_ONLY, MIXED, GLOSSARY]
        .iter()
        .map(|note| read(&vault, note))
        .collect();
    retire_legacy(r);

    // Not committed yet: the files may come back. Until the commit git
    // does not call the third file moved either.
    let report = run(r);
    assert_eq!(
        kept_gone(&report),
        [
            (MOVED_NOTE, cl_vault::Gone::Uncommitted),
            (OLD_SERVICE, cl_vault::Gone::Uncommitted),
            (TEXT_ONLY, cl_vault::Gone::Uncommitted)
        ],
        "{report:?}"
    );
    assert!(report.retire.is_empty() && retire_proposals(&vault).is_empty());

    commit_all(r, "retire legacy");
    let report = run(r);
    assert_eq!(report.retire, [OLD_SERVICE, TEXT_ONLY], "{report:?}");
    assert!(report.removed.is_empty(), "nothing is deleted: {report:?}");
    assert_eq!(report.partly_gone, [MIXED]);
    assert!(report.kept_gone.is_empty(), "{report:?}");
    // The notes are as they were, and marked.
    for (note, text) in [OLD_SERVICE, TEXT_ONLY, MIXED, GLOSSARY]
        .iter()
        .zip(&before)
    {
        assert_eq!(&read(&vault, note), text, "{note}");
    }
    assert_eq!(entry_of(r, OLD_SERVICE).gone, Some(cl_vault::Gone::Pending));
    assert_eq!(entry_of(r, TEXT_ONLY).gone, Some(cl_vault::Gone::Pending));
    assert_eq!(entry_of(r, MIXED).gone, None);
    assert_eq!(entry_of(r, GLOSSARY).gone, None);
    assert_eq!(
        entry_of(r, OLD_SERVICE).cited,
        ["legacy/service.cfg", "legacy/util.cfg"]
    );
    // A path named only in the text counts, with no `Source` section.
    assert_eq!(entry_of(r, TEXT_ONLY).cited, ["legacy/util.cfg"]);
    assert!(entry_of(r, GLOSSARY).cited.is_empty());

    let pending = retire_proposals(&vault);
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].status, ProposalStatus::Pending);
    let listed: Vec<(&str, &[String])> = pending[0]
        .retire
        .iter()
        .map(|n| (n.path.as_str(), n.cited.as_slice()))
        .collect();
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].0, OLD_SERVICE);
    assert_eq!(listed[0].1, ["legacy/service.cfg", "legacy/util.cfg"]);
    assert_eq!(listed[1].0, TEXT_ONLY);

    // The run says so in words, the same for every program that shows them.
    assert!(
        report.summary.iter().any(|line| line.starts_with(
            "2 notes written by hand name only files that are gone: `06-Notes/Old Service.md`, `06-Notes/Text Only.md`. None was deleted."
        )),
        "{:?}",
        report.summary
    );
    assert!(
        report.summary.iter().any(|line| line.starts_with(
            "1 note written by hand name files that are gone beside files that exist"
        )),
        "{:?}",
        report.summary
    );
    // Notes that wait to be retired are no notes of the wiki.
    let meta = VaultMeta::load(&vault).unwrap();
    assert_eq!(report.notes_total, meta.notes.len() - 2);

    // The next run finds the same and leaves the proposal alone.
    let again = run(r);
    assert_eq!(again.retire, [OLD_SERVICE, TEXT_ONLY]);
    assert_eq!(retire_proposals(&vault), pending);
}

const PLACEHOLDER: &str = "06-Notes/Placeholder.md";

const LIVE_PLACEHOLDER: &str = "06-Notes/Live Placeholder.md";

const ONLY_LINKS: &str = "06-Notes/Only Links.md";

const MIXED_LINKS: &str = "06-Notes/Mixed Links.md";

const MAP_LINKS: &str = "06-Notes/Map Links.md";

const PLAIN: &str = "06-Notes/Plain.md";

/// Notes written by hand that name no path git ever held, or no path at
/// all, in a repository with a folder `frontend/` that git holds, a first
/// run done and everything committed.
fn hand_written_without_known_paths() -> tempfile::TempDir {
    let dir = fixture();
    let r = dir.path();
    write(
        r,
        "frontend/src/store/real.ts",
        "export const real = 1;
",
    );
    write(
        r,
        "frontend/main.ts",
        "import './src/store/real';
",
    );
    let vault = r.join("obsidian");
    write(
        &vault,
        PLACEHOLDER,
        &hand_note(
            "Placeholder",
            "The state lives in `frontend/src/store/xxxStore.ts`.",
        ),
    );
    write(
        &vault,
        LIVE_PLACEHOLDER,
        &hand_note(
            "Live Placeholder",
            "A new file goes into `crates/engine/src/xxx.rs`.",
        ),
    );
    write(
        &vault,
        ONLY_LINKS,
        &hand_note(
            "Only Links",
            "See [[Sidecar Binary]], [[Tauri v2]] and [[Backend Port 7000 vs 7001]].",
        ),
    );
    write(
        &vault,
        MIXED_LINKS,
        &hand_note("Mixed Links", "See [[Sidecar Binary]] and [[Plain]]."),
    );
    write(
        &vault,
        MAP_LINKS,
        &hand_note("Map Links", "Back to [[_HOME]] and [[_index]]."),
    );
    write(
        &vault,
        PLAIN,
        &hand_note("Plain", "Words, and no file named."),
    );
    run(r);
    git(r, &["init", "-q", "-b", "main"]);
    commit_all(r, "code and wiki");
    dir
}

#[test]
fn a_note_about_a_placeholder_in_a_folder_that_is_gone_waits_to_be_retired() {
    let dir = hand_written_without_known_paths();
    let r = dir.path();
    let vault = r.join("obsidian");
    fs::remove_dir_all(r.join("frontend")).unwrap();
    commit_all(r, "drop the frontend");
    let report = run(r);
    assert!(report.retire.iter().any(|p| p == PLACEHOLDER), "{report:?}");
    assert!(!report.retire.iter().any(|p| p == LIVE_PLACEHOLDER));
    assert_eq!(entry_of(r, PLACEHOLDER).gone, Some(cl_vault::Gone::Pending));
    // Nothing is deleted.
    assert!(vault.join(PLACEHOLDER).exists());
    let pending = retire_proposals(&vault);
    let note = pending[0]
        .retire
        .iter()
        .find(|n| n.path == PLACEHOLDER)
        .expect("the note is in the proposal");
    assert!(note.cited.is_empty(), "git never held the file");
    assert_eq!(
        note.inferred,
        [cl_vault::Inferred {
            path: "frontend/src/store/xxxStore.ts".into(),
            folder: "frontend/src/store".into()
        }]
    );
    let text = proposal::proposed_text(&vault, &pending[0].id).unwrap();
    assert!(
        text.contains("its folder `frontend/src/store/` is gone"),
        "{text}"
    );
    // A placeholder under a folder that is still there is not judged.
    assert_eq!(entry_of(r, LIVE_PLACEHOLDER).gone, None);
    assert!(report.unjudged.iter().any(|p| p == LIVE_PLACEHOLDER));
}

#[test]
fn a_placeholder_whose_folder_deletion_is_not_committed_waits() {
    let dir = hand_written_without_known_paths();
    let r = dir.path();
    fs::remove_dir_all(r.join("frontend")).unwrap();
    let report = run(r);
    assert!(
        !report.retire.iter().any(|p| p == PLACEHOLDER),
        "{report:?}"
    );
    assert_eq!(entry_of(r, PLACEHOLDER).gone, None);
}

#[test]
fn a_note_whose_links_all_lead_nowhere_waits_to_be_retired() {
    let dir = hand_written_without_known_paths();
    let r = dir.path();
    let vault = r.join("obsidian");
    let report = run(r);
    assert_eq!(report.retire, [ONLY_LINKS], "{report:?}");
    assert_eq!(entry_of(r, ONLY_LINKS).gone, Some(cl_vault::Gone::Pending));
    assert!(vault.join(ONLY_LINKS).exists(), "nothing is deleted");
    let pending = retire_proposals(&vault);
    let note = &pending[0].retire[0];
    assert_eq!(note.path, ONLY_LINKS);
    assert!(note.cited.is_empty() && note.inferred.is_empty());
    assert_eq!(
        note.links,
        ["Sidecar Binary", "Tauri v2", "Backend Port 7000 vs 7001"]
    );
    let text = proposal::proposed_text(&vault, &pending[0].id).unwrap();
    assert!(text.contains("[[Sidecar Binary]], [[Tauri v2]]"), "{text}");
    // Approving deletes it, as for any note of the proposal.
    cl_wiki::explanations::approve(r, &pending[0].id).unwrap();
    assert!(!vault.join(ONLY_LINKS).exists());
    // The note that linked to a missing note and to a live one stays.
    assert!(vault.join(MIXED_LINKS).exists());
}

#[test]
fn notes_with_a_live_link_or_no_judgeable_link_stay_unjudged() {
    let dir = hand_written_without_known_paths();
    let r = dir.path();
    let report = run(r);
    for note in [MIXED_LINKS, MAP_LINKS, PLAIN] {
        assert_eq!(entry_of(r, note).gone, None, "{note}");
        assert!(!report.retire.iter().any(|p| p == note), "{note}");
    }
    // A note that links to a map, and a note with no link, are not judged;
    // a note with one live link is judged by nothing either, and the run
    // says which notes it could not judge.
    for note in [MAP_LINKS, PLAIN, MIXED_LINKS, LIVE_PLACEHOLDER] {
        assert!(report.unjudged.iter().any(|p| p == note), "{note}");
    }
    let mut sorted = report.unjudged.clone();
    sorted.sort();
    assert_eq!(report.unjudged, sorted);
    assert!(
        report.summary.iter().any(|line| line
            .contains("written by hand name no file CodeLore can check:")
            && line.contains("`06-Notes/Plain.md`")
            && line.ends_with("They stay as they are.")),
        "{:?}",
        report.summary
    );
}

#[test]
fn a_hand_written_note_follows_a_file_that_moved() {
    let dir = hand_written();
    let r = dir.path();
    let vault = r.join("obsidian");
    retire_legacy(r);
    commit_all(r, "retire legacy");

    let report = run(r);
    assert_eq!(report.repathed, [MOVED_NOTE], "{report:?}");
    assert!(!report.retire.iter().any(|p| p == MOVED_NOTE));
    let note = read(&vault, MOVED_NOTE);
    assert!(
        note.contains("- `tools/moved.cfg`") && !note.contains("legacy/moved.cfg"),
        "{note}"
    );
    let entry = entry_of(r, MOVED_NOTE);
    assert_eq!(entry.gone, None);
    assert_eq!(entry.cited, ["tools/moved.cfg"]);
    // It is its owner's note still, and the run settles.
    assert_eq!(entry.origin, Origin::Adopted);
    assert!(run(r).repathed.is_empty());
}

/// Git may be out of reach when the user decides: it was installed while
/// CodeLore ran, or the notes are no longer committed as they are. Nothing
/// is deleted then, and the proposal is not taken for decided.
#[test]
fn an_approval_that_deletes_nothing_says_so_and_waits_on() {
    let dir = hand_written();
    let r = dir.path();
    let vault = r.join("obsidian");
    retire_legacy(r);
    commit_all(r, "retire legacy");
    run(r);
    let id = retire_proposals(&vault)[0].id.clone();
    fs::rename(r.join(".git"), r.join("no-git")).unwrap();

    let error = cl_wiki::explanations::approve(r, &id)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("no note was deleted") && error.contains(OLD_SERVICE),
        "{error}"
    );
    assert!(vault.join(OLD_SERVICE).exists() && vault.join(TEXT_ONLY).exists());
    let waits = &retire_proposals(&vault)[0];
    assert_eq!(
        (waits.id.as_str(), waits.status),
        (id.as_str(), ProposalStatus::Pending)
    );

    // With git back the same click deletes them.
    fs::rename(r.join("no-git"), r.join(".git")).unwrap();
    let done = cl_wiki::explanations::approve(r, &id).unwrap();
    assert!(done.stayed.is_empty());
    assert!(!vault.join(OLD_SERVICE).exists() && !vault.join(TEXT_ONLY).exists());
}

#[test]
fn approving_a_retire_proposal_deletes_all_but_the_notes_left_out() {
    let dir = hand_written();
    let r = dir.path();
    let vault = r.join("obsidian");
    retire_legacy(r);
    commit_all(r, "retire legacy");
    run(r);
    let id = retire_proposals(&vault)[0].id.clone();

    let done = cl_wiki::explanations::approve_keeping(r, &id, &[TEXT_ONLY.to_string()]).unwrap();
    assert_eq!(done.status, ProposalStatus::Approved);
    assert!(!vault.join(OLD_SERVICE).exists());
    assert!(
        VaultMeta::load(&vault)
            .unwrap()
            .by_path(OLD_SERVICE)
            .is_none()
    );
    // The one left out stays, as history, and is never proposed again.
    assert!(vault.join(TEXT_ONLY).exists());
    assert_eq!(entry_of(r, TEXT_ONLY).gone, Some(cl_vault::Gone::History));
    let report = run(r);
    assert!(
        report.retire.is_empty() && report.kept_gone.is_empty(),
        "{report:?}"
    );
    assert_eq!(entry_of(r, TEXT_ONLY).gone, Some(cl_vault::Gone::History));
    assert_eq!(
        retire_proposals(&vault)
            .iter()
            .filter(|p| p.status == ProposalStatus::Pending)
            .count(),
        0
    );
    // A second decision on it is refused.
    assert!(cl_wiki::explanations::approve(r, &id).is_err());
}

/// A sync's, an agent's and a retire proposal wait; one call approves all
/// of them and records who decided.
#[test]
fn approving_what_waits_decides_a_sync_an_agent_and_a_retire_proposal() {
    let dir = hand_written();
    let r = dir.path();
    let vault = r.join("obsidian");
    retire_legacy(r);
    commit_all(r, "retire legacy");
    run(r);
    let retire_id = retire_proposals(&vault)[0].id.clone();
    let sync = proposal::create(
        &vault,
        "extra-sync",
        "01-Core/ExtraSync.md",
        "",
        "# Sync\n",
        "inputhash0001",
        "code changed",
    )
    .unwrap();
    let agent = proposal::create_agent(
        &vault,
        "extra-agent",
        "01-Core/ExtraAgent.md",
        "",
        "# Agent\n",
        "explained",
        cl_vault::Offer {
            explained: cl_vault::Explained {
                sections: vec!["How it works".into()],
                sources: Vec::new(),
                commit: None,
            },
            model: Some("a model".into()),
            pictures: String::new(),
        },
    )
    .unwrap();
    // A hold does not keep it from the approval of everything.
    cl_wiki::explanations::hold(
        r,
        &sync.id,
        cl_vault::Held::now("auto review (a model)", "cannot check it"),
    )
    .unwrap();
    let waiting = proposal::pending_ids(&vault).unwrap();
    for id in [&retire_id, &sync.id, &agent.id] {
        assert!(waiting.contains(id), "{waiting:?}");
    }

    let done = cl_wiki::explanations::approve_waiting(r, "approve everything");
    let mut decided: Vec<&str> = done.iter().map(|d| d.id.as_str()).collect();
    decided.sort_unstable();
    assert_eq!(
        decided,
        waiting.iter().map(String::as_str).collect::<Vec<_>>()
    );
    assert!(done.iter().all(|d| d.ok), "{done:?}");
    assert!(proposal::pending_ids(&vault).unwrap().is_empty());
    for id in &waiting {
        let found = proposal::get(&vault, id).unwrap();
        assert_eq!(found.status, ProposalStatus::Approved, "{id}");
        assert_eq!(found.decided_by.as_deref(), Some("approve everything"));
    }
    assert!(
        proposal::get(&vault, &sync.id)
            .unwrap()
            .held
            .is_some_and(|held| held.reason == "cannot check it"),
        "the hold stays on record"
    );
    assert_eq!(read(&vault, "01-Core/ExtraSync.md"), "# Sync\n");
    assert_eq!(read(&vault, "01-Core/ExtraAgent.md"), "# Agent\n");
    // The retire proposal went with all its notes: none was left out.
    assert!(!vault.join(OLD_SERVICE).exists());
    assert!(!vault.join(TEXT_ONLY).exists());
    // Nothing waits any more.
    assert!(cl_wiki::explanations::approve_waiting(r, "approve everything").is_empty());
}

#[test]
fn a_batch_decision_by_a_reviewer_records_who_decided() {
    let dir = hand_written();
    let r = dir.path();
    let vault = r.join("obsidian");
    let first = proposal::create(
        &vault,
        "n1",
        "01-Core/N1.md",
        "",
        "# N1\n",
        "hash000000001",
        "r",
    )
    .unwrap();
    let second = proposal::create(
        &vault,
        "n2",
        "01-Core/N2.md",
        "",
        "# N2\n",
        "hash000000002",
        "r",
    )
    .unwrap();
    let by = "auto review (a model)";
    let ids = [first.id.clone()];
    let done = cl_wiki::explanations::decide_all_by(
        r,
        cl_wiki::explanations::Decision::Reject,
        &ids,
        Some(by),
    );
    assert!(done[0].ok, "{done:?}");
    let found = proposal::get(&vault, &first.id).unwrap();
    assert_eq!(found.status, ProposalStatus::Rejected);
    assert_eq!(found.decided_by.as_deref(), Some(by));
    // The plain batch is a person's decision.
    let ids = [second.id.clone()];
    cl_wiki::explanations::decide_all(r, cl_wiki::explanations::Decision::Approve, &ids);
    assert_eq!(proposal::get(&vault, &second.id).unwrap().decided_by, None);
}

#[test]
fn rejecting_a_retire_proposal_keeps_every_note_as_history() {
    let dir = hand_written();
    let r = dir.path();
    let vault = r.join("obsidian");
    retire_legacy(r);
    commit_all(r, "retire legacy");
    run(r);
    let id = retire_proposals(&vault)[0].id.clone();

    let done = cl_wiki::explanations::reject(r, &id).unwrap();
    assert_eq!(done.status, ProposalStatus::Rejected);
    for note in [OLD_SERVICE, TEXT_ONLY] {
        assert!(vault.join(note).exists());
        assert_eq!(entry_of(r, note).gone, Some(cl_vault::Gone::History));
    }
    let report = run(r);
    assert!(report.retire.is_empty(), "{report:?}");
    assert_eq!(retire_proposals(&vault).len(), 1, "only the rejected one");
}

#[test]
fn a_note_changed_after_the_proposal_is_not_deleted_by_it() {
    let dir = hand_written();
    let r = dir.path();
    let vault = r.join("obsidian");
    retire_legacy(r);
    commit_all(r, "retire legacy");
    run(r);
    let id = retire_proposals(&vault)[0].id.clone();
    // The owner writes in one of the notes before deciding.
    let edited = read(&vault, OLD_SERVICE) + "\nKeep this thought.\n";
    write(&vault, OLD_SERVICE, &edited);

    let done = cl_wiki::explanations::approve(r, &id).unwrap();
    assert_eq!(done.stayed, [OLD_SERVICE]);
    assert_eq!(read(&vault, OLD_SERVICE), edited);
    assert!(!vault.join(TEXT_ONLY).exists());
    // It is still a note about nothing, but git does not hold it now.
    let report = run(r);
    assert_eq!(kept_gone(&report), [(OLD_SERVICE, cl_vault::Gone::Unsaved)]);
}

#[test]
fn a_file_that_comes_back_takes_its_note_out_of_the_proposal() {
    let dir = hand_written();
    let r = dir.path();
    let vault = r.join("obsidian");
    retire_legacy(r);
    commit_all(r, "retire legacy");
    run(r);
    assert_eq!(retire_proposals(&vault).len(), 1);

    write(r, "legacy/util.cfg", "# back\n");
    write(r, "legacy/service.cfg", "# back\n");
    let report = run(r);
    assert!(report.retire.is_empty(), "{report:?}");
    assert!(retire_proposals(&vault).is_empty());
    assert_eq!(entry_of(r, OLD_SERVICE).gone, None);
}

#[test]
fn the_home_note_reaches_every_folder_of_hand_written_notes() {
    let dir = fixture();
    let r = dir.path();
    let vault = r.join("obsidian");
    // A folder with a map note of its owner's, and one without.
    write(
        &vault,
        "07-Desktop/_index.md",
        "---\ntags: [moc]\n---\n\n# Desktop\n\n> The desktop app.\n\n- [[Shell Behaviour]]\n- [[Risk Gate]]\n",
    );
    write(
        &vault,
        "07-Desktop/Shell Behaviour.md",
        &hand_note("Shell Behaviour", "The window hides to the tray."),
    );
    write(
        &vault,
        "07-Desktop/Risk Gate.md",
        &hand_note("Risk Gate", "Every order passes the gate."),
    );
    write(
        &vault,
        GLOSSARY,
        &hand_note("Glossary", "A `tick` is the smallest step of a price."),
    );

    let report = run(r);
    assert_eq!(report.link_rate, 1.0, "{report:?}");
    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains(
            "## 📝 Notes written by hand\n\n- 06-Notes/ — 1 note: [[Glossary]]\n- [[07-Desktop/_index|07-Desktop/]] — 2 notes\n"
        ),
        "{home}"
    );
    // The folders rules write are linked where they always were, once.
    assert!(home.contains("**Start with the architecture flows**"));
    assert!(!home.contains("- 01-Core/"), "{home}");
    assert!(run(r).written.is_empty());
}

#[test]
fn a_wiki_synced_in_a_linked_worktree_keeps_the_name_of_its_repository() {
    let (dir, root) = named_repo(
        "acme",
        &[
            ("Cargo.toml", "[package]\nname = \"acme\"\n"),
            ("src/lib.rs", "//! Acme.\npub fn run() {}\n"),
        ],
    );
    git(&root, &["init", "-q", "-b", "main"]);
    commit_all(&root, "first");
    // A second copy for one task, in a folder named after the task.
    let side = dir.path().join("fix-the-thing");
    git(
        &root,
        &[
            "worktree",
            "add",
            "-q",
            side.to_str().unwrap(),
            "-b",
            "side",
        ],
    );
    assert_eq!(cl_wiki::git::repo_name(&root).as_deref(), Some("acme"));
    assert_eq!(cl_wiki::git::repo_name(&side).as_deref(), Some("acme"));

    run(&side);
    let home = read(&side.join("obsidian"), "_HOME.md");
    assert!(home.contains("# acme — Knowledge Vault"), "{home}");
    assert!(!home.contains("fix-the-thing"), "{home}");
    // The wiki written in the main checkout is the same, name for name.
    run(&root);
    assert_eq!(read(&root.join("obsidian"), "_HOME.md"), home);
}

#[test]
fn a_repository_without_code_gets_a_home_note_that_names_no_crates() {
    let (_dir, root) = named_repo(
        "papers",
        &[
            ("README.md", "# Papers\n\nNotes on reading.\n"),
            ("docs/plan.txt", "one\ntwo\n"),
        ],
    );
    let vault = root.join("obsidian");
    write(
        &vault,
        "07-Desktop/Shell Behaviour.md",
        &hand_note("Shell Behaviour", "The window hides to the tray."),
    );
    let report = run(&root);
    assert_eq!(report.link_rate, 1.0, "{report:?}");
    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains("A graph-linked tour of the repository.\n"),
        "{home}"
    );
    assert!(
        !home.contains("crates") && !home.contains("packages"),
        "{home}"
    );
    assert!(
        home.contains("- 07-Desktop/ — 1 note: [[Shell Behaviour]]\n"),
        "{home}"
    );
}

#[test]
fn a_proposal_that_waits_for_a_note_of_something_gone_cannot_be_approved() {
    let dir = explained_price();
    let r = dir.path();
    let vault = r.join("obsidian");
    // Its owner edits the note, the code changes: a proposal waits.
    let edited = read(&vault, PRICE).replace(PRICE_GOTCHA, &format!("{PRICE_GOTCHA}\n- Mine."));
    write(&vault, PRICE, &edited);
    run(r);
    change_the_price_comment(r);
    assert_eq!(run(r).proposed, [PRICE]);
    let waiting = proposal::list(&vault).unwrap();
    assert_eq!(waiting.len(), 1);

    // Then the type goes. Without git the note stays, as it is.
    remove_pricing(r);
    let report = run(r);
    assert_eq!(report.superseded, [PRICE], "{report:?}");
    assert_eq!(
        proposal::get(&vault, &waiting[0].id).unwrap().status,
        ProposalStatus::Superseded
    );
    assert!(cl_wiki::explanations::approve(r, &waiting[0].id).is_err());
    assert_eq!(read(&vault, PRICE), edited);
    // Said once: the next run has nothing to overtake.
    assert!(run(r).superseded.is_empty());
}

const BOOK: &str = "01-Core/engine/OrderBook.md";

const LINKER: &str = "06-Notes/Linker.md";

const DIRTY: &str = "06-Notes/Dirty.md";

#[test]
fn links_to_retired_notes_become_plain_words_and_their_attachments_go() {
    let dir = hand_written();
    let r = dir.path();
    let vault = r.join("obsidian");
    // The note that will be retired has a picture of its own and shares one.
    write(
        &vault,
        OLD_SERVICE,
        &hand_note(
            "Old Service",
            "## Source\n\n- `legacy/service.cfg`\n\n![[old-diagram.png]]\n\n![[shared.png]]",
        ),
    );
    write(&vault, "_Attachments/old-diagram.png", "png one");
    write(&vault, "_Attachments/shared.png", "png two");
    write(
        &vault,
        LINKER,
        &hand_note(
            "Linker",
            "Read [[Old Service|the old service]] and [[OrderBook]].\n\n![[shared.png]]\n\n![[missing.png]]",
        ),
    );
    write(&vault, DIRTY, &hand_note("Dirty", "See [[Old Service]]."));
    run(r);
    explain(
        r,
        BOOK,
        &[("How it works", "The settings were in [[Old Service]] once.")],
        "",
    );
    commit_all(r, "more notes");
    retire_legacy(r);
    commit_all(r, "retire legacy");
    run(r);
    // Changed after its last commit: git does not hold it as it is.
    let dirty = read(&vault, DIRTY) + "\nA thought of today.\n";
    write(&vault, DIRTY, &dirty);
    let id = retire_proposals(&vault)[0].id.clone();

    cl_wiki::explanations::approve(r, &id).unwrap();
    assert!(!vault.join(OLD_SERVICE).exists());

    // A note of its owner: the link is plain words, the rest is as it was.
    let linker = read(&vault, LINKER);
    assert!(
        linker.contains("Read the old service and [[OrderBook]].")
            && linker.contains("![[shared.png]]")
            && linker.contains("![[missing.png]]"),
        "{linker}"
    );
    // A note an agent explained: plain words too, and an agent looks again.
    let book = read(&vault, BOOK);
    assert!(
        book.contains("The settings were in Old Service once."),
        "{book}"
    );
    assert_eq!(
        entry_of(r, BOOK).behind,
        ["a note it linked was removed: `Old Service`"]
    );
    // Nothing that git could not give back is touched.
    assert_eq!(read(&vault, DIRTY), dirty);
    // The picture only the retired note showed goes; the shared one stays.
    assert!(!vault.join("_Attachments/old-diagram.png").exists());
    assert!(vault.join("_Attachments/shared.png").exists());

    // The reason stays until an agent writes the note again.
    let report = run(r);
    assert_eq!(report.behind, [BOOK], "{report:?}");
    assert_eq!(read(&vault, BOOK), book);
}

#[test]
fn a_dead_link_of_the_agents_is_mended_in_a_note_whose_facts_did_not_change() {
    let dir = fixture();
    let r = dir.path();
    let vault = r.join("obsidian");
    run(r);
    // As after a note the agent linked was removed by an earlier run.
    explain(
        r,
        BOOK,
        &[(
            "How it works",
            "Prices come from [[No Such Note|the old rules]]. See [[Price]].",
        )],
        "",
    );

    let report = run(r);
    assert_eq!(report.unlinked, [BOOK], "{report:?}");
    assert!(
        report.written.is_empty() && report.merged.is_empty(),
        "{report:?}"
    );
    let note = read(&vault, BOOK);
    assert!(
        note.contains("Prices come from the old rules. See [[Price]]."),
        "{note}"
    );
    assert_eq!(report.link_rate, 1.0);
    assert_eq!(
        entry_of(r, BOOK).behind,
        ["a note it linked was removed: `No Such Note`"]
    );
    assert_eq!(report.behind, [BOOK]);
    // Mended once: the next run changes nothing and keeps the reason.
    let again = run(r);
    assert!(again.unlinked.is_empty(), "{again:?}");
    assert_eq!(read(&vault, BOOK), note);
    assert_eq!(again.behind, [BOOK]);
}

#[test]
fn a_sync_unlinks_what_it_removes_in_the_notes_of_their_owner() {
    let dir = fixture();
    let r = dir.path();
    let vault = r.join("obsidian");
    let reader = "06-Notes/Reader.md";
    write(
        &vault,
        reader,
        &hand_note(
            "Reader",
            "Prices: [[Pricing Module]] and [[Price|the price type]]. Orders: [[OrderBook]].",
        ),
    );
    run(r);
    git(r, &["init", "-q", "-b", "main"]);
    commit_all(r, "code and wiki");
    remove_pricing(r);
    commit_all(r, "retire pricing");

    let report = run(r);
    assert_eq!(report.unlinked, [reader], "{report:?}");
    assert!(
        read(&vault, reader)
            .contains("Prices: Pricing Module and the price type. Orders: [[OrderBook]]."),
        "{}",
        read(&vault, reader)
    );
    assert!(run(r).unlinked.is_empty());
}

#[test]
fn folders_a_run_leaves_empty_are_removed() {
    let dir = fixture();
    let r = dir.path();
    let vault = r.join("obsidian");
    run(r);
    assert!(vault.join("01-Core/cli").is_dir());
    // Left behind by an earlier version, and two folders that are not notes'.
    fs::create_dir_all(vault.join("01-Core/stale/deep")).unwrap();
    fs::create_dir_all(vault.join(".obsidian/plugins")).unwrap();
    fs::create_dir_all(vault.join("_Templates")).unwrap();
    fs::create_dir_all(vault.join("_Attachments")).unwrap();

    fs::remove_dir_all(r.join("crates/cli")).unwrap();
    let report = run(r);
    assert!(
        report.removed.iter().any(|p| p.starts_with("01-Core/cli/")),
        "{report:?}"
    );
    assert!(!vault.join("01-Core/cli").exists());
    assert!(!vault.join("01-Core/stale").exists());
    assert!(vault.join("01-Core/engine").is_dir());
    for kept in [".obsidian/plugins", "_Templates", "_Attachments"] {
        assert!(vault.join(kept).is_dir(), "{kept}");
    }
}

#[test]
fn duplicate_names_in_an_existing_vault_do_not_abort() {
    let dir = fixture();
    let vault = dir.path().join("obsidian");
    let body = "---\ntags: [x]\n---\n\n# Setup\n\n> Mine.\n";
    write(&vault, "01-Backend/Setup.md", body);
    write(&vault, "05-Operations/setup.md", body);
    let report = run(dir.path());
    assert_eq!(report.adopted.len(), 1, "{report:?}");
    assert_eq!(report.skipped.len(), 1, "{report:?}");
    assert_eq!(read(&vault, "01-Backend/Setup.md"), body);
    assert_eq!(read(&vault, "05-Operations/setup.md"), body);
}
