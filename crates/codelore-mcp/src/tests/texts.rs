//! What the tools answer in words, and the ids notes are listed under.

use super::*;

#[test]
fn formats_the_contracts_of_one_repository() {
    let body = repo_contracts_text(&json!({
        "provided": [
            { "method": "GET", "path": "/v1/health", "file": "src/api.rs", "line": 7 }
        ],
        "consumed": [
            { "path": "/v1/repos/{id}/notes", "file": "src/main.rs", "line": 12 }
        ],
    }));
    assert!(body.starts_with("Provided endpoints (1):\n"), "{body}");
    assert!(
        body.contains("  GET     /v1/health  src/api.rs:7\n"),
        "{body}"
    );
    assert!(body.contains("Consumed URL paths (1):\n"), "{body}");
    assert!(
        body.contains("  /v1/repos/{id}/notes  src/main.rs:12\n"),
        "{body}"
    );
}

#[test]
fn a_note_of_something_gone_says_so_first() {
    let kept = note_text(&json!({
        "info": { "state": "gone", "gone": "history" },
        "text": "# Old Service\n\n> Mine.\n",
    }));
    assert_eq!(
        kept,
        "(What this note describes is gone from the repository; its owner keeps it as history. Do not take it for the code as it is now.)\n\n# Old Service\n\n> Mine.\n"
    );
    let live = note_text(&json!({
        "info": { "state": "generated" },
        "text": "# Scan Module\n",
    }));
    assert_eq!(live, "# Scan Module\n");
}

#[test]
fn a_sync_says_what_became_of_notes_of_code_that_is_gone() {
    let text = sync_text(&json!({
        "written": [], "kept": 4, "proposed": [], "removed": ["01-Core/a/Old.md"],
        "adopted": [], "notes_total": 4,
        "summary": [
            "Removed 1 note whose subject is gone: `01-Core/a/Old.md`.",
            "2 notes written by hand name only files that are gone."
        ]
    }));
    assert!(
        text.ends_with(
            "Total notes: 4. Removed 1 note whose subject is gone: `01-Core/a/Old.md`. 2 notes written by hand name only files that are gone."
        ),
        "{text}"
    );
    // A backend from before the lines existed.
    let old = sync_text(&json!({
        "written": [], "kept": 4, "proposed": [], "removed": [], "adopted": [], "notes_total": 4
    }));
    assert!(old.ends_with("Total notes: 4."), "{old}");
}

#[test]
fn what_approve_everything_applied_is_not_counted_as_waiting() {
    let sync = sync_text(&json!({
        "written": [], "kept": 4, "proposed": [], "approved": ["01-Core/a/A.md"],
        "removed": [], "adopted": [], "notes_total": 4
    }));
    assert!(
        sync.contains("0 proposals queued for human review"),
        "{sync}"
    );
    assert!(
        sync.contains(" 1 proposals applied at once, not queued: approve everything is on."),
        "{sync}"
    );
    // Nothing applied: nothing said.
    let plain = sync_text(&json!({
        "written": [], "kept": 4, "proposed": ["01-Core/a/A.md"], "removed": [],
        "adopted": [], "notes_total": 4
    }));
    assert!(!plain.contains("applied at once"), "{plain}");

    let applied = outcome_text(&json!({
        "outcome": "proposed", "path": "01-Core/a/A.md", "proposal": "note-agent-abc",
        "message": "it waits in the review queue.", "approved": true,
    }));
    assert!(
        applied.starts_with("Saved, applied at once: approve everything is on.")
            && applied.contains("note-agent-abc")
            && !applied.contains("waits in the review queue"),
        "{applied}"
    );
}

#[test]
fn a_cut_note_says_what_was_left_out() {
    let cut = note_text(&json!({
        "text": "# Scan Module\n\n## Items\n\n- `scan`\n",
        "left_out": ["How it works"],
    }));
    assert_eq!(
        cut,
        "# Scan Module\n\n## Items\n\n- `scan`\n\n(Left out: `How it works`. Call read_note with `full: true` to read it.)\n"
    );
    // A whole note is given as it is.
    let whole = note_text(&json!({ "text": "# Crate Dependency Flow\n" }));
    assert_eq!(whole, "# Crate Dependency Flow\n");
    assert_eq!(note_text(&json!({})), "");
}

#[test]
fn a_sync_says_what_waits_for_an_agent() {
    let quiet = sync_text(&json!({
        "written": ["a.md"], "kept": 4, "proposed": [], "removed": [], "adopted": [],
        "notes_total": 5, "merged": [], "behind": [], "unexplained": 0,
    }));
    assert_eq!(
        quiet,
        "Wiki updated: 1 notes written, 4 unchanged, 0 proposals queued for human review, 0 removed, 0 adopted. Total notes: 5."
    );
    // A report of an older backend has no such fields.
    assert!(!sync_text(&json!({ "kept": 1, "notes_total": 1 })).contains("wait"));
    assert!(!sync_text(&json!({ "kept": 1, "notes_total": 1 })).contains("Lint"));
    let linted = sync_text(&json!({
        "written": [], "kept": 4, "proposed": [], "removed": [], "adopted": [],
        "notes_total": 5, "lint_warnings": 4,
        "lint_rules": [
            { "rule": "length", "count": 3, "notes": ["a.md"], "more": 0 },
            { "rule": "mermaid-placement", "count": 1, "notes": ["b.md"], "more": 0 },
        ],
    }));
    assert!(
        linted.ends_with("Total notes: 5. Lint warnings by rule: length 3, mermaid-placement 1."),
        "{linted}"
    );
    let busy = sync_text(&json!({
        "written": [], "kept": 4, "proposed": [], "removed": [], "adopted": [],
        "notes_total": 5, "merged": ["a.md"], "behind": ["a.md", "b.md"], "unexplained": 3,
    }));
    assert!(
        busy.ends_with(
            "Total notes: 5. 1 explained notes got new facts and kept their explanation. 5 notes wait for an explanation: 2 behind the code, 3 never explained. Call list_waiting_notes to see them."
        ),
        "{busy}"
    );
    // A note its owner edited is no note of the queue: it is not in the
    // count an agent acts on.
    let edited = sync_text(&json!({
        "written": [], "kept": 4, "proposed": [], "removed": [], "adopted": [],
        "notes_total": 5, "merged": [], "behind": [], "behind_edited": ["a.md", "b.md"],
        "unexplained": 0,
    }));
    assert!(!edited.contains("wait for an explanation"), "{edited}");
    assert!(
        edited.ends_with(
            "Total notes: 5. 2 notes edited by hand may also be behind the code. They are not in the queue: their owner updates them."
        ),
        "{edited}"
    );
}

#[test]
fn the_queue_reads_as_a_list_of_work() {
    let body = waiting_text(
        &json!({
            "waiting": { "behind": 1, "unexplained": 7 },
            "matching": 3,
            "notes": [
                { "path": "01-Core/app/Tray Module.md", "why": "behind",
                  "behind": ["src/tray.rs changed"], "sources": ["src/tray.rs"] },
                { "path": "01-Core/app/Autostart Module.md", "why": "unexplained",
                  "sources": ["src/autostart.rs", "src/main.rs"] },
            ],
        }),
        false,
    );
    assert!(
        body.starts_with(
            "8 notes wait for an explanation: 1 behind the code, 7 never explained.\n3 fit what you asked for; the first 2:\n\n1. 01-Core/app/Tray Module.md  (behind the code)\n   - src/tray.rs changed\n   about: src/tray.rs\n2. 01-Core/app/Autostart Module.md  (never explained)\n   about: src/autostart.rs, src/main.rs\n"
        ),
        "{body}"
    );
    assert!(body.contains("call get_note_brief"), "{body}");
    assert_eq!(
        waiting_text(
            &json!({ "waiting": { "behind": 0, "unexplained": 0 }, "notes": [] }),
            false
        ),
        "No note waits for an explanation.\n"
    );
    let none = waiting_text(
        &json!({
            "waiting": { "behind": 0, "unexplained": 2 }, "matching": 0, "notes": [],
        }),
        false,
    );
    assert!(
        none.ends_with("None of them fits what you asked for.\n"),
        "{none}"
    );
}

#[test]
fn the_queue_tells_about_claimed_notes() {
    let queue = json!({
        "waiting": { "behind": 0, "unexplained": 4 },
        "matching": 2,
        "claimed": 2,
        "notes": [
            { "path": "01-Core/a.md", "why": "unexplained", "sources": ["a.rs"] },
        ],
    });
    let plain = waiting_text(&queue, false);
    assert!(
        plain.contains("2 more are being written by another agent.\n"),
        "{plain}"
    );
    assert!(!plain.contains("kept for you"), "{plain}");
    let kept = waiting_text(&queue, true);
    let minutes = format!(
        "These notes are kept for you for {} minutes.\n",
        cl_core::CLAIM_MINUTES
    );
    assert!(kept.contains(&minutes), "{kept}");
    let none = waiting_text(
        &json!({ "waiting": { "behind": 0, "unexplained": 4 }, "notes": [] }),
        false,
    );
    assert!(!none.contains("another agent"), "{none}");
    // Every note that fits is held: none is free, though some fit.
    let busy = waiting_text(
        &json!({
            "waiting": { "behind": 0, "unexplained": 4 }, "matching": 3,
            "claimed": 3, "notes": [],
        }),
        true,
    );
    assert!(
        busy.ends_with(
            "None is free now: another agent is writing the 3 that fit what you asked for.\n"
        ),
        "{busy}"
    );
    assert!(!busy.contains("None of them fits"), "{busy}");
    assert!(!busy.contains("kept for you"), "{busy}");
}

#[test]
fn incomplete_notes_are_counted_and_worded_apart() {
    // No incomplete note: the text is what it was.
    assert_eq!(
        waiting_line(&json!({ "behind": 1, "unexplained": 2 })),
        "3 notes wait for an explanation: 1 behind the code, 2 never explained."
    );
    assert_eq!(
        waiting_line(&json!({ "behind": 1, "unexplained": 2, "incomplete": 0 })),
        "3 notes wait for an explanation: 1 behind the code, 2 never explained."
    );
    assert_eq!(
        waiting_line(&json!({ "behind": 1, "unexplained": 2, "incomplete": 4 })),
        "7 notes wait for an explanation: 1 behind the code, 2 never explained, 4 without the section about their tests."
    );
    // A queue of incomplete notes alone is not empty.
    assert_eq!(
        waiting_line(&json!({ "behind": 0, "unexplained": 0, "incomplete": 1 })),
        "1 notes wait for an explanation: 0 behind the code, 0 never explained, 1 without the section about their tests."
    );
    let sync = sync_text(&json!({
        "written": [], "kept": 4, "proposed": [], "removed": [], "adopted": [],
        "notes_total": 5, "merged": [], "behind": ["a.md"], "unexplained": 1,
        "incomplete": 2,
    }));
    assert!(
        sync.ends_with(
            "4 notes wait for an explanation: 1 behind the code, 1 never explained, 2 without the section about their tests. Call list_waiting_notes to see them."
        ),
        "{sync}"
    );
    let saved = outcome_text(&json!({
        "outcome": "saved", "path": "a.md", "sections": ["Gotchas"], "pictures": 0,
        "waiting": { "behind": 0, "unexplained": 0, "incomplete": 3 },
    }));
    assert!(
        saved.ends_with(
            "Pictures: 0. 3 notes wait for an explanation: 0 behind the code, 0 never explained, 3 without the section about their tests.\n"
        ),
        "{saved}"
    );
    let queue = waiting_text(
        &json!({
            "waiting": { "behind": 0, "unexplained": 0, "incomplete": 1 },
            "matching": 1,
            "notes": [
                { "path": "01-Core/app/Tray Module.md", "why": "incomplete",
                  "sources": ["src/tray.rs"] },
            ],
        }),
        false,
    );
    assert!(
        queue.contains(
            "1. 01-Core/app/Tray Module.md  (lacks the section `What the tests protect`; send that section alone)\n   about: src/tray.rs\n"
        ),
        "{queue}"
    );
}

#[test]
fn an_impacted_test_file_names_its_suite_note() {
    let plain = json!({
        "path": "tests/math.rs", "kind": "integration", "distance": 1,
        "tests": ["doubles"],
    });
    assert_eq!(
        impacted_file_text(&plain),
        "\ntests/math.rs (integration, 1 hops): doubles\n"
    );
    let noted = json!({
        "path": "tests/math.rs", "kind": "integration", "distance": 1,
        "tests": ["doubles"], "note": "01-Core/demo/Tests of demo.md",
    });
    assert_eq!(
        impacted_file_text(&noted),
        "\ntests/math.rs (integration, 1 hops): doubles (suite note: 01-Core/demo/Tests of demo.md)\n"
    );
}

#[test]
fn the_agent_id_is_made_once() {
    let id = agent_id();
    assert!(!id.is_empty());
    assert!(id.starts_with(&format!("{}-", std::process::id())));
    assert_eq!(id, agent_id());
}

#[test]
fn each_claiming_listing_has_an_id_of_its_own() {
    let claims = ClaimIds::default();
    let (first, second) = (claims.next(), claims.next());
    assert_ne!(first, second);
    for id in [&first, &second] {
        assert!(id.starts_with(&format!("{}-", agent_id())), "{id}");
        assert!(id.chars().count() <= 64, "{id}");
    }
    let tray = "01-Core/app/Tray Module.md";
    let autostart = "01-Core/app/Autostart Module.md";
    claims.hold("r1", &first, &json!({ "notes": [{ "path": tray }] }));
    claims.hold("r1", &second, &json!({ "notes": [{ "path": autostart }] }));
    // A listed note goes with its listing's id, named by path or by name.
    assert_eq!(claims.agent_for("r1", tray), first);
    assert_eq!(claims.agent_for("r1", "Tray Module"), first);
    assert_eq!(claims.agent_for("r1", "autostart module.md"), second);
    // A note not claimed here, or in another repository, goes with the
    // bridge's own id.
    assert_eq!(claims.agent_for("r1", "01-Core/Other.md"), agent_id());
    assert_eq!(claims.agent_for("r2", tray), agent_id());
}

#[test]
fn a_saved_or_proposed_note_is_forgotten_and_a_fault_keeps_it() {
    let claims = ClaimIds::default();
    let id = claims.next();
    let tray = "01-Core/app/Tray Module.md";
    let autostart = "01-Core/app/Autostart Module.md";
    claims.hold(
        "r1",
        &id,
        &json!({ "notes": [{ "path": tray }, { "path": autostart }] }),
    );
    claims.settle(
        "r1",
        "Tray Module",
        &json!({ "outcome": "issues", "issues": ["Items is not yours"] }),
    );
    assert_eq!(claims.agent_for("r1", tray), id);
    claims.settle(
        "r1",
        "Tray Module",
        &json!({ "outcome": "saved", "path": tray }),
    );
    assert_eq!(claims.agent_for("r1", tray), agent_id());
    claims.settle(
        "r1",
        autostart,
        &json!({ "outcome": "proposed", "path": autostart }),
    );
    assert_eq!(claims.agent_for("r1", autostart), agent_id());
}

#[test]
fn a_brief_tells_an_agent_what_is_its_own() {
    let body = brief_text(&json!({
        "path": "00-Architecture/app Startup Flow.md",
        "base": "abc123",
        "text": "# app Startup Flow\n\n> Call sequence.\n",
        "yours": [
            { "heading": "How it works", "text": "", "written_by": "rules", "prose_only": true },
            { "heading": "Gotchas", "text": "", "written_by": "nobody" },
        ],
        "rules": ["Source", "See also"],
        "sources": [{ "path": "src/main.rs", "changed": true }, { "path": "src/app.rs" }],
        "behind": ["src/main.rs changed"],
        "pictures": [{ "section": "Gotchas", "source": "root = Picture([c])\nc = Callout(\"x\")\n" }],
        "limits": { "section_words": 300, "pictures": "At most 4 pictures.", "components": "Picture(children: array)" },
    }));
    for expected in [
        "Note: 00-Architecture/app Startup Flow.md\nbase: abc123  (send this value back in submit_note)\n",
        "The explanation may be behind the code:\n- src/main.rs changed\n",
        "- How it works: holds text made by rule from the code; replace it with an explanation. Its code block is a fact CodeLore writes: send prose only, it goes under the block\n",
        "- Gotchas: not in the note yet\n",
        "you cannot change them: Source, See also.\n",
        "- src/main.rs  (changed since the note was explained)\n- src/app.rs\n",
        "at most 300 words for a section",
        "Pictures: At most 4 pictures.\nComponents:\nPicture(children: array)\n",
        "# section: Gotchas\nroot = Picture([c])\nc = Callout(\"x\")\n",
        "----- The note as it is -----\n# app Startup Flow\n\n> Call sequence.\n",
    ] {
        assert!(body.contains(expected), "missing `{expected}` in:\n{body}");
    }
    assert!(!body.contains("STOP") && !body.contains("by hand"));
    let warned = brief_text(&json!({ "sync_first": true, "edited_by_hand": true }));
    assert!(warned.contains("STOP: the code under this note changed"));
    assert!(warned.contains("queued for the owner to review"));
}

#[test]
fn each_answer_to_a_submission_says_what_to_do_next() {
    assert_eq!(
        outcome_text(&json!({
            "outcome": "saved", "path": "01-Core/app/Tray Module.md",
            "sections": ["What it does", "Gotchas"], "pictures": 1,
            "waiting": { "behind": 0, "unexplained": 2 },
        })),
        "Saved 01-Core/app/Tray Module.md. An agent's text is in: What it does, Gotchas. Pictures: 1. 2 notes wait for an explanation: 0 behind the code, 2 never explained.\n"
    );
    let last = outcome_text(&json!({
        "outcome": "saved", "path": "a.md", "sections": ["Gotchas"], "pictures": 0,
        "waiting": { "behind": 0, "unexplained": 0 },
    }));
    assert!(
        last.ends_with("Pictures: 0. No note waits any more.\n"),
        "{last}"
    );
    let behind = outcome_text(&json!({
        "outcome": "saved", "path": "a.md", "sections": ["Gotchas"], "pictures": 0,
        "waiting": { "behind": 1, "unexplained": 0 },
        "behind": ["src/a.rs changed"], "kept": ["What it does"],
        "message": "The note still waits: `src/a.rs` changed.",
    }));
    assert!(
        behind.ends_with("The note still waits: `src/a.rs` changed.\n"),
        "{behind}"
    );
    let brief = brief_text(&json!({
        "behind": ["src/a.rs changed"],
        "to_clear": "Read each changed file (`src/a.rs`), then send.",
    }));
    assert!(
        brief.contains("- src/a.rs changed\nRead each changed file (`src/a.rs`), then send.\n"),
        "{brief}"
    );
    assert_eq!(
        outcome_text(
            &json!({ "outcome": "issues", "issues": ["`Items` is not yours", "too long"] })
        ),
        "Not saved. Fix each of these, then call submit_note again with the same base:\n- `Items` is not yours\n- too long\n"
    );
    let proposed = outcome_text(&json!({
        "outcome": "proposed", "proposal": "note-agent-abc", "message": "it waits in the review queue.",
    }));
    assert_eq!(
        proposed,
        "Not written: it waits in the review queue. Proposal note-agent-abc.\n"
    );
    assert!(
        outcome_text(&json!({ "outcome": "sync_first", "message": "the code changed" }))
            .ends_with("Call sync_wiki, then get_note_brief again.\n")
    );
    assert!(
        outcome_text(&json!({ "outcome": "changed", "message": "the note changed" }))
            .ends_with("Call get_note_brief again.\n")
    );
}

#[test]
fn formats_workspace_contracts() {
    let body = workspace_contracts_text(&json!({
        "repos": [
            { "repo": "server", "provided": 2, "consumed": 0 },
            { "repo": "client", "provided": 0, "consumed": 2 }
        ],
        "errors": [{ "repo": "gone", "error": "not found: folder 'x'" }],
        "matched": [{
            "repo": "client", "path": "/v1/items", "file": "src/main.rs", "line": 3,
            "providers": [
                { "repo": "server", "method": "GET", "path": "/v1/items" },
                { "repo": "server", "method": "POST", "path": "/v1/items" }
            ]
        }],
        "unprovided": [
            { "repo": "client", "path": "/v1/missing", "file": "src/main.rs", "line": 4 }
        ],
        "unconsumed": [],
    }));
    assert!(body.contains("server: 2 provided, 0 consumed\n"), "{body}");
    assert!(body.contains("gone: not read: not found: folder 'x'\n"));
    assert!(
        body.contains("  /v1/items  client:src/main.rs:3  <- server (2 routes)\n"),
        "{body}"
    );
    assert!(body.contains("provided by no registered repository (1):\n"));
    assert!(body.contains("  /v1/missing  client:src/main.rs:4\n"));
    assert!(
        body.ends_with("Provided, consumed by nothing (0):\n"),
        "{body}"
    );
}

#[test]
fn the_instructions_name_the_skill_of_the_plugin_that_started_the_server() {
    let new = crate::server::instructions(false);
    let old = crate::server::instructions(true);
    assert!(new.contains("the using-codelore skill"), "{new}");
    assert!(!new.contains("using-codewiki"), "{new}");
    assert!(old.contains("the using-codewiki skill"), "{old}");
    assert!(!old.contains("using-codelore"), "{old}");
    // Nothing else of the text differs.
    assert_eq!(new.replace("using-codelore", "using-codewiki"), old);
}

#[test]
fn the_brief_for_the_features_gives_an_agent_the_packages_and_the_list() {
    let none = features_brief_text(&json!({
        "base": "none", "edited": false, "notes": 41, "by_rule": 7,
        "packages": [
            { "folder": "01-Core/vcs", "says": "The commit window.", "notes": 40,
              "folders": [["01-Core/vcs/log", 9]] },
            { "folder": "01-Core/cli", "says": "A command.", "notes": 1 }
        ],
        "offers": [{ "folder": "01-Core/vcs", "names": ["Commit", "Push"], "more": 3 }],
        "flows": ["00-Architecture/cli Startup Flow.md"],
        "icons": ["branch", "terminal"], "not_placed": []
    }));
    assert!(
        none.starts_with(
            "base: none  (send this value back in submit_features)\n41 notes about the code to place.\n7 more are about tests, "
        ),
        "{none}"
    );
    for line in [
        "- 01-Core/vcs (40): The commit window.\n  folders: 01-Core/vcs/log (9)\n- 01-Core/cli (1): A command.\n",
        "- 01-Core/vcs: Commit, Push and 3 more\n",
        "How programs start: 00-Architecture/cli Startup Flow.md\n",
        "There is no list yet.\n",
        "Icons: branch, terminal\n",
    ] {
        assert!(none.contains(line), "{line}\n----\n{none}");
    }
    let edited = features_brief_text(&json!({
        "base": "a1", "edited": true, "notes": 1, "packages": [], "offers": [],
        "flows": [], "icons": [], "not_placed": ["01-Core/web/Page.md"],
        "present": { "schema": 1, "written": "x", "features": [{ "name": "Git" }] }
    }));
    assert!(
        edited.contains("it is queued for them to review"),
        "{edited}"
    );
    assert!(
        edited.contains("Not placed yet: 01-Core/web/Page.md\n"),
        "{edited}"
    );
    assert!(edited.contains("\"name\":\"Git\""), "{edited}");
    assert!(
        !edited.contains("written"),
        "what it is not to send: {edited}"
    );

    let notes = folder_notes_text(
        "01-Core/vcs",
        &json!({
            "notes": 301, "more": 1,
            "folder_notes": [{ "path": "01-Core/vcs/Panel.md", "says": "The window." }]
        }),
    );
    assert_eq!(
        notes,
        "301 notes in 01-Core/vcs:\n- 01-Core/vcs/Panel.md: The window.\nand 1 more; name a folder inside it to see them\n"
    );
}

#[test]
fn what_became_of_the_features_says_what_to_do_next() {
    let saved = features_outcome_text(&json!({
        "outcome": "saved", "features": [["Git", 12], ["Terminal", 3]],
        "not_placed": ["01-Core/web/Page.md"], "behind": 4, "base": "b2"
    }));
    assert_eq!(
        saved,
        "Saved 2 features, each with its notes: Git (12), Terminal (3). Behind the scenes: 4.\nNot placed yet: 01-Core/web/Page.md. To place them, send the whole list again with base b2.\nCall sync_wiki when the list is done: it writes one note for each feature.\n"
    );
    let whole = features_outcome_text(&json!({
        "outcome": "saved", "features": [["Git", 12]], "not_placed": [], "behind": 0, "base": "b3"
    }));
    assert!(whole.contains("\nNot placed yet: nothing.\n"), "{whole}");
    let refused = features_outcome_text(&json!({
        "outcome": "issues", "issues": ["`git_ui` is the name of a package"]
    }));
    assert!(refused.contains("call submit_features again"), "{refused}");
    assert!(refused.ends_with("- `git_ui` is the name of a package\n"));
    let changed = features_outcome_text(&json!({ "outcome": "changed", "message": "it changed" }));
    assert_eq!(
        changed,
        "Not saved: it changed. Call get_feature_brief again.\n"
    );
    let waits = features_outcome_text(&json!({
        "outcome": "proposed", "message": "it waits", "proposal": "features-agent-1"
    }));
    assert_eq!(waits, "Not written: it waits. Proposal features-agent-1.\n");
}

#[test]
fn the_overview_names_the_features_in_one_line() {
    assert_eq!(features_line(&json!({ "features": [] })), "");
    assert_eq!(
        features_line(&json!({
            "features": [{ "name": "Git", "says": "Commits.", "notes": 12 }], "not_placed": 2
        })),
        "Features: Git (12 notes). 2 notes are in no feature yet.\n"
    );
}
