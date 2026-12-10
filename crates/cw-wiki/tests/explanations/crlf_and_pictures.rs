use super::*;

/// Give the repository file `rel` CRLF line endings, as git hands it out on
/// Windows with `core.autocrlf`.
fn to_crlf(root: &Path, rel: &str) {
    let text = read(root, rel).replace('\n', "\r\n");
    write(root, rel, &text);
}

/// Explain `Price` from a checkout whose files have CRLF line endings, the
/// agent having read the file of `OrderBook` too.
fn explain_price_from_crlf(root: &Path) {
    to_crlf(root, "crates/engine/src/pricing.rs");
    to_crlf(root, "crates/engine/src/book.rs");
    sync(root);
    // The facts were made from the files as they are, so nothing waits for
    // a sync.
    assert!(!explanations::brief(root, PRICE).unwrap().sync_first);
    let mut sent = submission(root, PRICE, &[("Gotchas", GOTCHA)]);
    sent.read = vec!["crates/engine/src/book.rs".into()];
    assert!(matches!(submit(root, PRICE, &sent), Outcome::Saved { .. }));
}

#[test]
fn a_file_with_crlf_line_endings_holds_up_no_note() {
    let dir = repo();
    let root = dir.path();
    explain_price_from_crlf(root);
    // What the agent read was recorded as a scan hashes it: nothing is
    // behind, and no file reads as changed.
    assert!(sync(root).behind.is_empty());
    let brief = explanations::brief(root, PRICE).unwrap();
    assert!(!brief.sync_first);
    assert!(brief.sources.iter().all(|s| !s.changed));
}

#[test]
fn an_explanation_recorded_from_raw_bytes_is_behind_only_when_they_change() {
    let dir = repo();
    let root = dir.path();
    explain_price_from_crlf(root);
    // Before CRLF was read as LF, a hash was of the file's raw bytes, and
    // the wiki kept it so.
    let vault = root.join("obsidian");
    let mut meta = VaultMeta::load(&vault).unwrap();
    let id = meta.by_path(PRICE).unwrap().id.clone();
    let explained = meta.notes.get_mut(&id).unwrap().explained.as_mut().unwrap();
    for source in &mut explained.sources {
        source.hash = cw_core::sha256_hex(fs::read(root.join(&source.path)).unwrap());
    }
    meta.save(&vault).unwrap();

    // The bytes are the same, so the explanation is not behind.
    assert!(sync(root).behind.is_empty());
    let brief = explanations::brief(root, PRICE).unwrap();
    assert!(brief.sources.iter().all(|s| !s.changed));

    // A change to them still is.
    let book = read(root, "crates/engine/src/book.rs")
        .replace("self.best = price;", "self.best = price; let _ = 0;");
    write(root, "crates/engine/src/book.rs", &book);
    assert_eq!(sync(root).behind, [PRICE]);
}

#[test]
fn a_sync_renews_a_raw_byte_hash_so_another_checkout_agrees() {
    let dir = repo();
    let root = dir.path();
    explain_price_from_crlf(root);
    // The wiki kept hashes of raw bytes, taken from files with CRLF.
    let vault = root.join("obsidian");
    let mut meta = VaultMeta::load(&vault).unwrap();
    let id = meta.by_path(PRICE).unwrap().id.clone();
    let explained = meta.notes.get_mut(&id).unwrap().explained.as_mut().unwrap();
    for source in &mut explained.sources {
        source.hash = cw_core::sha256_hex(fs::read(root.join(&source.path)).unwrap());
    }
    meta.save(&vault).unwrap();

    // A sync where the files still have those bytes records them as a scan
    // hashes them.
    assert!(sync(root).behind.is_empty());
    let meta = VaultMeta::load(&vault).unwrap();
    let explained = meta.notes[&id].explained.as_ref().unwrap();
    assert!(!explained.sources.is_empty());
    for source in &explained.sources {
        let bytes = fs::read(root.join(&source.path)).unwrap();
        assert_eq!(source.hash, cw_core::source_hash(&bytes), "{}", source.path);
    }

    // The same commit checked out with LF line endings, as on a CI runner:
    // nothing changed, so nothing is behind.
    for rel in ["crates/engine/src/pricing.rs", "crates/engine/src/book.rs"] {
        let text = read(root, rel).replace("\r\n", "\n");
        write(root, rel, &text);
    }
    assert!(sync(root).behind.is_empty());
    let brief = explanations::brief(root, PRICE).unwrap();
    assert!(!brief.sync_first);
    assert!(brief.sources.iter().all(|s| !s.changed));
}

#[test]
fn pictures_follow_the_sections_that_are_sent() {
    let dir = repo();
    let root = dir.path();
    let vault = root.join("obsidian");
    explain_price(root);

    // One section again, without a picture: its picture explained the old
    // text and goes. The other section was not sent; its picture stays.
    let sent = submission(root, PRICE, &[("Gotchas", "- Ticks are whole numbers.")]);
    match submit(root, PRICE, &sent) {
        Outcome::Saved {
            pictures, sections, ..
        } => {
            assert_eq!(pictures, 1);
            assert_eq!(sections, ["How it works", "Gotchas"]);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        read(&vault, PRICE_PICTURES),
        format!("# section: How it works\n{FLOW_PICTURE}")
    );
    let note = read(&vault, PRICE);
    assert!(note.contains(WORKS) && note.contains("- Ticks are whole numbers."));
    assert!(!note.contains(GOTCHA));

    // The other section, without a picture: the note has none left, and
    // no file is kept for none.
    let sent = submission(root, PRICE, &[("How it works", WORKS)]);
    assert!(matches!(
        submit(root, PRICE, &sent),
        Outcome::Saved { pictures: 0, .. }
    ));
    assert!(!vault.join(PRICE_PICTURES).exists());
    assert_eq!(entry(root, PRICE).illustration, None);
}

#[test]
fn the_diagram_of_a_flow_stays_above_the_agents_words() {
    let dir = repo();
    let root = dir.path();
    let vault = root.join("obsidian");
    let before = read(&vault, FLOW);
    let diagram: String = before
        .split("```")
        .nth(1)
        .map(|block| format!("```{block}```"))
        .unwrap();
    let words = "The command line program depends on the engine and on nothing else.";
    let sent = submission(root, FLOW, &[("How it works", words)]);
    assert!(matches!(submit(root, FLOW, &sent), Outcome::Saved { .. }));
    let note = read(&vault, FLOW);
    assert!(
        note.contains(&format!("## How it works\n\n{diagram}\n\n{words}\n")),
        "{note}"
    );
    // The agent's part of that section is the prose alone.
    let brief = explanations::brief(root, FLOW).unwrap();
    let works = brief
        .yours
        .iter()
        .find(|y| y.heading == "How it works")
        .unwrap();
    assert_eq!(
        (works.text.as_str(), works.written_by.as_str()),
        (words, "agent")
    );
    assert!(sync(root).written.is_empty());
}

#[test]
fn a_note_its_owner_edited_gets_a_proposal_and_is_not_written() {
    let dir = repo();
    let root = dir.path();
    let vault = root.join("obsidian");
    let edited = read(&vault, PRICE).replace(
        "## See also",
        "## Gotchas\n\n- My own warning.\n\n## See also",
    );
    write(&vault, PRICE, &edited);
    // It left the queue, and the brief says what will happen.
    assert!(explanations::brief(root, PRICE).unwrap().edited_by_hand);
    let listed = explanations::queue(
        root,
        &Scope {
            limit: Some(20),
            ..Scope::default()
        },
    )
    .unwrap();
    assert!(!listed.notes.iter().any(|n| n.path == PRICE));

    let mut sent = submission(root, PRICE, &[("How it works", WORKS)]);
    sent.pictures = vec![picture("How it works", FLOW_PICTURE)];
    let id = match submit(root, PRICE, &sent) {
        Outcome::Proposed {
            path,
            proposal,
            message,
            approved,
        } => {
            assert!(!approved, "the library never approves");
            assert_eq!(path, PRICE);
            assert!(message.contains("review queue"), "{message}");
            proposal
        }
        other => panic!("{other:?}"),
    };
    assert_eq!(read(&vault, PRICE), edited, "the note is untouched");
    assert_eq!(entry(root, PRICE).explained, None);
    assert!(!vault.join(PRICE_PICTURES).exists());

    let filed = proposal::get(&vault, &id).unwrap();
    assert_eq!(filed.kind, ProposalKind::Agent);
    assert_eq!(filed.status, ProposalStatus::Pending);
    assert_eq!(filed.reason, "test-agent explained this note");
    let proposed = proposal::proposed_text(&vault, &id).unwrap();
    assert!(proposed.contains(WORKS) && proposed.contains("- My own warning."));

    // Rejected: nothing changes, and an agent may offer another.
    explanations::reject(root, &id).unwrap();
    assert_eq!(read(&vault, PRICE), edited);
    assert!(entry(root, PRICE).rejected_inputs.is_empty());
    let id = match submit(root, PRICE, &sent) {
        Outcome::Proposed { proposal, .. } => proposal,
        other => panic!("{other:?}"),
    };

    // Approved: the note, its pictures and who explained it.
    let done = explanations::approve(root, &id).unwrap();
    assert_eq!(done.status, ProposalStatus::Approved);
    assert_eq!(read(&vault, PRICE), proposed);
    assert_eq!(
        read(&vault, PRICE_PICTURES),
        format!("# section: How it works\n{FLOW_PICTURE}")
    );
    let saved = entry(root, PRICE);
    assert_eq!(saved.model.as_deref(), Some("test-agent"));
    assert_eq!(saved.explained.clone().unwrap().sections, ["How it works"]);
    // It stays its owner's note: the next change of its facts is proposed,
    // and the proposal keeps both the owner's line and the agent's words.
    assert_ne!(saved.body_hash, cw_vault::body_hash(&proposed));
    let pricing = read(root, "crates/engine/src/pricing.rs")
        .replace("integer ticks", "integer ticks of one cent");
    write(root, "crates/engine/src/pricing.rs", &pricing);
    let report = sync(root);
    assert_eq!(report.proposed, [PRICE], "{report:?}");
    assert_eq!(read(&vault, PRICE), proposed);
    assert!(vault.join(PRICE_PICTURES).exists());
    let pending: Vec<_> = proposal::list(&vault)
        .unwrap()
        .into_iter()
        .filter(|p| p.status == ProposalStatus::Pending)
        .collect();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].kind, ProposalKind::Sync);
    let text = proposal::proposed_text(&vault, &pending[0].id).unwrap();
    assert!(
        text.contains("of one cent") && text.contains(WORKS) && text.contains("- My own warning.")
    );

    // A sync's proposal is approved as before: that input counts as seen.
    let done = explanations::approve(root, &pending[0].id).unwrap();
    assert_eq!(entry(root, PRICE).input_hash, done.input_hash);
    assert!(sync(root).proposed.is_empty());
}

#[test]
fn a_fault_the_owner_wrote_is_not_held_against_the_agent() {
    let dir = repo();
    let root = dir.path();
    let vault = root.join("obsidian");
    // The owner's own section and a link that leads nowhere.
    let edited = read(&vault, PRICE).replace(
        "## See also",
        "## History\n\nSee [[A Note I Plan]].\n\n## See also",
    );
    write(&vault, PRICE, &edited);
    let sent = submission(root, PRICE, &[("Gotchas", GOTCHA)]);
    let id = match submit(root, PRICE, &sent) {
        Outcome::Proposed { proposal, .. } => proposal,
        other => panic!("{other:?}"),
    };
    let proposed = proposal::proposed_text(&vault, &id).unwrap();
    assert!(proposed.contains("## History\n\nSee [[A Note I Plan]].\n"));
    assert!(proposed.contains(GOTCHA));
    // A fault of the agent's own is still one.
    let sent = submission(root, PRICE, &[("Gotchas", "See [[Another Missing Note]].")]);
    let found = issues(submit(root, PRICE, &sent));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("Another Missing Note"));
}
