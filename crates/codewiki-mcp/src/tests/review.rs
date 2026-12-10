//! The tools of the agent that reviews wiki proposals.

use super::*;

#[test]
fn the_bridge_has_the_two_review_tools_and_31_in_all() {
    let names: Vec<String> = Bridge::tool_router()
        .list_all()
        .iter()
        .map(|tool| tool.name.to_string())
        .collect();
    for tool in ["get_proposals", "decide_proposal"] {
        assert!(names.iter().any(|name| name == tool), "{tool}");
    }
    assert_eq!(names.len(), 31, "{names:?}");
}

#[test]
fn a_reviewer_may_decide_only_while_auto_review_is_on() {
    use cw_core::proposal_review::{Mode, save_in};
    for mode in [Mode::Ask, Mode::ApproveAll] {
        let (root, data, closed, open) = scene("review-off");
        save_in(&data, mode).unwrap();
        let backend = review_backend(&root, &closed, &open);
        let session = Session::start_with(&open, &data, None, Some(&backend.url));
        let bridge = Bridge::default();
        for (decision, reason) in [("approve", None), ("hold", Some("why"))] {
            assert_eq!(
                decide_it(&bridge, "p1", decision, reason),
                "The user decides proposals: auto review is off. Leave them for the user.",
                "{mode:?}"
            );
        }
        assert!(backend.seen().is_empty(), "{:?}", backend.seen());
        drop(session);
        let _ = std::fs::remove_dir_all(root);
    }
    // A missing or damaged file is Ask.
    let (root, data, closed, open) = scene("review-missing");
    let backend = review_backend(&root, &closed, &open);
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let answer = decide_it(&Bridge::default(), "p1", "approve", None);
    assert!(answer.starts_with("The user decides proposals"), "{answer}");
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_proposal_that_deletes_notes_is_never_approved_by_a_reviewer() {
    let (root, data, closed, open) = scene("review-retire");
    cw_core::proposal_review::save_in(&data, cw_core::proposal_review::Mode::Auto).unwrap();
    let backend = review_backend(&root, &closed, &open);
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let answer = decide_it(&Bridge::default(), "p2", "approve", Some("looks right"));
    assert_eq!(
        answer,
        "Deleting notes always waits for the user: hold this proposal with your reason."
    );
    assert!(decided_nothing(&backend), "{:?}", backend.seen());
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn under_auto_review_a_reviewer_approves_or_holds() {
    let (root, data, closed, open) = scene("review-auto");
    cw_core::proposal_review::save_in(&data, cw_core::proposal_review::Mode::Auto).unwrap();
    let backend = review_backend(&root, &closed, &open);
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let bridge = Bridge::default();

    let answer = decide_it(&bridge, "p1", "approve", None);
    assert!(
        answer.starts_with("Approved proposal p1") && answer.contains("01-Core/Math.md"),
        "{answer}"
    );
    let answer = decide_it(&bridge, "p1", "hold", Some("cannot check the claim"));
    assert!(
        answer.starts_with("Held proposal p1") && answer.ends_with("cannot check the claim"),
        "{answer}"
    );
    // A hold says why, and a decision is one of two words.
    let answer = decide_it(&bridge, "p1", "hold", Some("  "));
    assert!(answer.starts_with("Not held"), "{answer}");
    let answer = decide_it(&bridge, "p1", "reject", Some("no"));
    assert!(answer.contains("never rejects"), "{answer}");
    let seen = backend.seen();
    // Both decisions go through the one route; none uses the person's.
    let review = "POST /v1/repos/open-1/proposals/p1/review".to_string();
    assert_eq!(seen.iter().filter(|r| **r == review).count(), 2, "{seen:?}");
    assert!(
        seen.iter()
            .all(|r| !r.ends_with("/approve") && !r.ends_with("/hold")),
        "{seen:?}"
    );
    assert!(
        seen.iter().all(|r| !r.contains("reject")),
        "no request rejects: {seen:?}"
    );
    // A backend's error reaches the reviewer.
    let answer = decide_it(&bridge, "nope", "hold", Some("why"));
    assert!(answer.contains("not here"), "{answer}");
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_decision_goes_to_the_review_route_on_one_line() {
    let (root, data, closed, open) = scene("review-one-line");
    cw_core::proposal_review::save_in(&data, cw_core::proposal_review::Mode::Auto).unwrap();
    let backend = review_backend(&root, &closed, &open);
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    let answer = said(run(bridge.decide_proposal(Parameters(DecideParams {
        id: "p1".to_string(),
        decision: "hold".to_string(),
        reason: Some("  first line\n\nsecond\tline \r\n".to_string()),
        model: " claude-sonnet-5-5\n(extra) ".to_string(),
        repo: None,
    }))));
    assert!(answer.ends_with("first line second line"), "{answer}");
    let sent = backend.body_of("POST /v1/repos/open-1/proposals/p1/review");
    assert_eq!(sent["decision"], "hold", "{sent}");
    assert_eq!(
        sent["by"], "auto review (claude-sonnet-5-5 (extra))",
        "{sent}"
    );
    assert_eq!(sent["reason"], "first line second line", "{sent}");
    let _ = decide_it(&bridge, "p1", "approve", None);
    let sent = backend.body_of("POST /v1/repos/open-1/proposals/p1/review");
    assert_eq!(sent["decision"], "approve", "{sent}");
    assert_eq!(sent["by"], "auto review (claude-sonnet-5-5)", "{sent}");
    assert!(sent["reason"].is_null(), "{sent}");
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_pending_proposals_are_listed_one_line_each() {
    let queue = json!([
        { "id": "a", "status": "pending", "kind": "agent", "note_path": "01/A.md", "reason": "an agent wrote it" },
        { "id": "b", "status": "approved", "kind": "sync", "note_path": "01/B.md", "reason": "r" },
        { "id": "c", "status": "pending", "kind": "retire", "note_path": "", "reason": "gone",
          "retire": [{ "path": "01/C.md", "cited": [] }, { "path": "01/D.md", "cited": [] }],
          "held": { "by": "auto review (m)", "reason": "deletes notes", "at": "t" } },
        { "id": "d", "status": "pending", "note_path": "01/E.md", "reason": "old" },
    ]);
    let body = proposals_text(&queue);
    let lines: Vec<&str> = body.lines().collect();
    assert_eq!(
        lines[0], "3 proposals wait, 1 of them held for the user:",
        "{body}"
    );
    assert_eq!(lines[1], "a [agent] 01/A.md - an agent wrote it", "{body}");
    // A proposal from before kinds were recorded is a sync's.
    assert_eq!(lines[2], "d [sync] 01/E.md - old", "{body}");
    // The held one comes last and says to skip it.
    assert_eq!(
        lines[3],
        "c [retire] 2 notes to delete - gone (held: skip) - held by auto review (m): deletes notes",
        "{body}"
    );
    assert!(lines[4].starts_with("Skip the held ones"), "{body}");
    assert_eq!(proposals_text(&json!([])), "No proposal waits.\n");
}

#[test]
fn one_proposal_is_read_with_its_diff_cut_at_400_lines() {
    let patch: String = (0..450).map(|n| format!("+line {n}\n")).collect();
    let found = json!({
        "proposal": {
            "id": "p9", "status": "pending", "kind": "agent", "model": "claude-code",
            "note_path": "01/A.md", "reason": "claude-code explained this note",
            "held": { "by": "auto review (m)", "reason": "unsure", "at": "t" },
        },
        "patch": patch,
    });
    let body = proposal_text("p9", &found);
    assert!(
        body.starts_with("Proposal p9 (pending), kind agent\n"),
        "{body}"
    );
    assert!(body.contains("Written by the agent claude-code."), "{body}");
    assert!(body.contains("held by auto review (m): unsure"), "{body}");
    assert!(body.contains("+line 399\n") && !body.contains("+line 400\n"));
    assert!(body.ends_with("... 50 more lines\n"), "{body}");

    let retire = json!({
        "proposal": {
            "id": "p2", "status": "pending", "kind": "retire", "note_path": "",
            "reason": "the code is gone",
            "retire": [{ "path": "01/Old.md", "cited": ["src/old.rs"] }],
        },
        "patch": "",
    });
    let body = proposal_text("p2", &retire);
    assert!(
        body.contains("It would delete these notes:\n- 01/Old.md"),
        "{body}"
    );
    assert!(body.contains("src/old.rs"), "{body}");
    assert!(!body.contains("Diff"), "{body}");
}

#[test]
fn get_proposals_lists_and_reads_through_the_backend() {
    let (root, data, closed, open) = scene("review-read");
    let backend = review_backend(&root, &closed, &open);
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    let read = |id: Option<&str>| {
        said(run(bridge.get_proposals(Parameters(ProposalsParams {
            id: id.map(str::to_string),
            repo: None,
        }))))
    };
    let listed = read(None);
    assert!(listed.starts_with("2 proposals wait:"), "{listed}");
    let one = read(Some("p1"));
    assert!(one.contains("+new line"), "{one}");
    // Reading changes nothing, also while auto review is off.
    assert!(decided_nothing(&backend), "{:?}", backend.seen());
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}
