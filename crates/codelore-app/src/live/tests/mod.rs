use super::*;
use serde_json::json;

mod features;
mod home;

#[test]
fn the_offline_page_names_the_log_and_offers_to_try_again() {
    let page = offline_page(r"C:\data\logs\backend.log", r"C:\data\logs", None);
    assert!(page.words().contains("not reachable"));
    // The app looks for the backend by itself; the button need not be
    // pressed.
    assert!(
        page.words().contains("CodeLore keeps trying to connect."),
        "{}",
        page.words()
    );
    assert!(page.words().contains(r"C:\data\logs\backend.log"));
    assert!(page.words().contains(r"Logs folder: C:\data\logs"));
    assert_eq!(page.actions(), [Action::Reconnect, Action::OpenLogs]);
}

#[test]
fn a_saved_backend_that_does_not_answer_offers_the_local_one() {
    let page = offline_page(
        r"C:\data\logs\backend.log",
        r"C:\data\logs",
        Some("http://nas:7411"),
    );
    let words = page.words();
    assert!(
        words.contains("The backend at http://nas:7411, chosen in Settings, does not answer."),
        "{words}"
    );
    assert!(words.contains("Use local backend | Open settings"));
    assert_eq!(
        page.actions(),
        [
            Action::UseLocalBackend,
            Action::Settings(Some(Category::Backend)),
            Action::Reconnect,
            Action::OpenLogs
        ]
    );
}

#[test]
fn renders_hotspots_and_file_pages() {
    let rows = json!([{"score": 100.0, "path": "src/core.rs", "commits": 6, "lines": 40,
        "top_owner": "Ann", "bus_factor": 1}]);
    let page = hotspots_page(&rows);
    assert_eq!(
        page.tables()[0].plain(),
        [["100.0", "src/core.rs", "6", "40", "Ann", "1"]]
    );
    assert_eq!(page.actions(), [Action::File("src/core.rs".into())]);
    assert!(
        hotspots_page(&json!([]))
            .words()
            .contains("No commit history")
    );

    let context = json!({"path": "src/core.rs", "language": "rust", "lines": 40,
        "symbols": [
            {"qualified": "demo::core", "kind": "module", "signature": "mod core"},
            {"qualified": "demo::core::compute", "kind": "function", "signature": "pub fn compute(x: u64) -> u64"}],
        "imports": [], "notes": ["01-Core/demo/Core Module.md"]});
    let risk = json!({"level": "high", "score": 70, "reasons": ["2 files depend on it (1 directly)"],
        "history": {"owners": [{"name": "Ann", "commits": 6, "share": 1.0}],
            "partners": [{"path": "src/api.rs", "together": 6}]}});
    let radius = json!({"direct": ["src/api.rs"], "transitive": ["src/cli.rs"]});
    let page = file_page(&context, &risk, &radius);
    let words = page.words();
    assert!(words.starts_with("core.rs\nRisk: high\nLines: 40\nLanguage: rust\nsrc/core.rs\n"));
    assert!(words.contains("2 files depend on it (1 directly)"));
    assert_eq!(page.tables()[0].plain(), [["Ann", "6", "100%"]]);
    assert!(words.contains("src/api.rs — together 6 times"));
    assert!(words.contains("Reached through further hops (1):"));
    assert!(words.contains("compute — pub fn compute(x: u64) -> u64"));
    assert!(
        !words.contains("mod core"),
        "the module's own symbol is not listed"
    );
    assert_eq!(
        page.headings(),
        [
            "Risk",
            "Ownership",
            "Usually changes with",
            "Blast radius",
            "Symbols",
            "Notes"
        ],
        "empty sections are dropped"
    );
    let actions = page.actions();
    assert!(actions.contains(&Action::Symbol("demo::core::compute".into())));
    assert!(actions.contains(&Action::Note("01-Core/demo/Core Module.md".into())));
    assert!(actions.contains(&Action::File("src/cli.rs".into())));
}

#[test]
fn renders_symbol_and_search_pages() {
    let detail = json!({
        "symbol": {"name": "double", "qualified": "demo::math::double", "kind": "function",
            "visibility": "public", "signature": "pub fn double(x: u64) -> u64",
            "doc": "Doubles a number.", "file": "src/math.rs", "start_line": 4, "end_line": 4},
        "members": [],
        "depends_on": [],
        "used_by": [{"qualified": "demo::run", "relation": "calls", "file": "src/lib.rs"}],
        "notes": ["01-Core/demo/Math Module.md"],
    });
    let page = symbol_page(&detail);
    let words = page.words();
    assert!(words.starts_with("double\ndemo::math::double [function, public]\n"));
    assert!(words.contains("pub fn double(x: u64) -> u64"));
    assert!(words.contains("Doubles a number."));
    assert!(words.contains("src/math.rs — lines 4 to 4"));
    assert_eq!(
        page.headings(),
        ["demo::math::double", "Used by", "Notes"],
        "empty sections are dropped"
    );
    assert!(words.contains("run — calls demo::run in src/lib.rs"));
    assert_eq!(
        page.actions(),
        [
            Action::File("src/math.rs".into()),
            Action::Symbol("demo::run".into()),
            Action::Note("01-Core/demo/Math Module.md".into())
        ]
    );
    assert!(
        words.contains("Math Module"),
        "a note row is named by its file name"
    );

    let hits = json!([
        {"kind": "note", "key": "a/B.md", "title": "B", "snippet": "x\ny"},
        {"kind": "symbol", "key": "demo::run"},
        {"kind": "file", "key": "src/lib.rs"},
        {"kind": "commit", "key": "abc"}
    ]);
    let search = search_page("q", &hits);
    assert_eq!(search.title, "Search: q");
    assert_eq!(search.headings(), ["Notes", "Symbols", "Files"]);
    assert!(search.words().contains("B — x y"));
    assert_eq!(
        search.actions(),
        [
            Action::Note("a/B.md".into()),
            Action::Symbol("demo::run".into()),
            Action::File("src/lib.rs".into())
        ]
    );
    assert!(search_page("q", &json!([])).words().contains("No results."));
}

#[test]
fn a_note_hit_opens_the_note_by_its_vault_path() {
    // The backend finds a note by its whole vault path or by its bare
    // name; a folder path without `.md` is neither.
    let hits = json!([{"kind": "note", "key": "01-Backend/exchange/OKX REST Client.md",
        "title": "OKX REST Client", "snippet": ""}]);
    assert_eq!(
        search_page("okx", &hits).actions(),
        [Action::Note(
            "01-Backend/exchange/OKX REST Client.md".into()
        )]
    );
    let target = hit_target(&hits[0]).unwrap();
    assert_eq!(target.label, "OKX REST Client");
    assert_eq!(
        target.action,
        Action::Note("01-Backend/exchange/OKX REST Client.md".into())
    );
}

#[test]
fn hit_targets_name_what_each_hit_opens() {
    let symbol = hit_target(&json!({"kind": "symbol", "key": "app::okx::OKXClient"})).unwrap();
    assert_eq!(
        (symbol.label.as_str(), symbol.detail.as_str(), symbol.code),
        ("OKXClient", "app::okx::OKXClient", true)
    );
    assert_eq!(symbol.action, Action::Symbol("app::okx::OKXClient".into()));
    let file = hit_target(&json!({"kind": "file", "key": "src/okx.py"})).unwrap();
    assert_eq!((file.label.as_str(), file.code), ("src/okx.py", true));
    assert_eq!(file.action, Action::File("src/okx.py".into()));
    let untitled = hit_target(&json!({"kind": "note", "key": "a/Plain Note.md"})).unwrap();
    assert_eq!(untitled.label, "Plain Note");
    assert!(hit_target(&json!({"kind": "commit", "key": "abc"})).is_none());
}

#[test]
fn a_suggestion_detail_does_not_start_with_the_notes_title() {
    let detail = |title: &str, snippet: &str| {
        hit_target(
            &json!({"kind": "note", "key": "a/Error.md", "title": title, "snippet": snippet}),
        )
        .unwrap()
        .detail
    };
    assert_eq!(
        detail("Error", "# Error The error every engine crate returns"),
        "The error every engine crate returns"
    );
    assert_eq!(
        detail("Error", "… where the Error is raised"),
        "… where the Error is raised",
        "a match in the body stays"
    );
    assert_eq!(
        detail("Error", "# Error"),
        "Error",
        "a snippet that is only the title keeps it"
    );
}

#[test]
fn a_hit_shows_the_sentence_of_its_note() {
    let hit = json!({
        "kind": "note", "key": "a/Committer.md", "title": "Committer",
        "snippet": "… The display form is not tested. Gotchas",
        "says": "`Committer` is who made a [[Commit|commit]]."
    });
    let target = hit_target(&hit).unwrap();
    assert_eq!(target.detail, "Committer is who made a commit.");
}

#[test]
fn a_snippet_reads_as_plain_text() {
    assert_eq!(
        plain_snippet(
            "---\ntags: [integrations]\n---\n# python-okx SDK\n> Official SDK for [[OKX Exchange]] — `REST` **clients**.\n## Used for\n- Placing orders"
        ),
        "python-okx SDK Official SDK for OKX Exchange — REST clients. Used for Placing orders"
    );
    // A hit that only the embedder found carries the note's opening with
    // its whitespace flattened.
    assert_eq!(
        plain_snippet(
            "--- tags: [core, demo] --- # Math Module > Arithmetic helpers. ## Source - `src/math.rs` — module `demo::math` ---"
        ),
        "Math Module Arithmetic helpers. Source src/math.rs — module demo::math"
    );
    assert_eq!(
        plain_snippet("see [[01-Core/Parser|the parser]] and [[Lexer"),
        "see the parser and Lexer",
        "an alias names a link; a link cut off by the snippet keeps its text"
    );
    assert_eq!(
        plain_snippet("05-Operations/_index|All operations]] lists [[CI Workflow (ci.yml)]]"),
        "All operations lists CI Workflow (ci.yml)",
        "a snippet that starts inside a link shows the link's alias, not its target and brackets"
    );
    assert_eq!(
        plain_snippet("Workflow (ci.yml)]] always runs"),
        "Workflow (ci.yml) always runs",
        "a link without an alias, cut at its start, keeps what is left of its name"
    );
    assert_eq!(
        plain_snippet("---\ntags: [a]"),
        "tags: [a]",
        "frontmatter cut off by the snippet keeps its text"
    );
    assert_eq!(plain_snippet(" … a **b**\n\n  c … "), "… a b c …");
    assert_eq!(
        plain_snippet("root. | Task | Command | |---|---| | Re"),
        "root. Task Command Re",
        "a table keeps its cells"
    );
    assert_eq!(
        plain_snippet("calls `__init__` once"),
        "calls __init__ once",
        "underscores are code more often than emphasis"
    );
}

#[test]
fn a_proposal_shows_its_patch_as_a_diff() {
    let page = proposal_page(&json!({
        "proposal": {"note_path": "01-Core/Parser.md", "reason": "source changed"},
        "patch": "@@ -1 +1 @@\n-old\n+new\n\n"
    }));
    let words = page.words();
    assert!(words.contains("01-Core/Parser.md — source changed"));
    assert!(words.contains("Nothing is written until you approve."));
    let diff = page.blocks.iter().find_map(|block| match block {
        Block::Code { language, text } if language == "diff" => Some(text.as_str()),
        _ => None,
    });
    assert_eq!(diff, Some("@@ -1 +1 @@\n-old\n+new"));
    assert!(!words.contains("picture"));
}

#[test]
fn a_held_proposal_opens_with_who_held_it_and_why() {
    let held = json!({"by": "claude-code", "reason": "the code changed in a way I cannot check", "at": "2026-12-10"});
    let page = proposal_page(&json!({
        "proposal": {"note_path": "01-Core/Parser.md", "reason": "source changed", "held": held},
        "patch": "@@ -1 +1 @@\n-old\n+new\n"
    }));
    assert!(matches!(
        page.blocks.first(),
        Some(Block::Alert { tone: Tone::Warning, text, button: None })
            if text == "claude-code held this for you: the code changed in a way I cannot check"
    ));
    let retire = proposal_page(&json!({
        "proposal": {"kind": "retire", "reason": "1 note", "retire": [],
                     "held": {"by": "codex", "reason": "notes are deleted by a person"}},
        "patch": ""
    }));
    assert!(
        retire
            .words()
            .contains("codex held this for you: notes are deleted by a person")
    );
    // No `held`: the page is as before.
    let plain = proposal_page(&json!({
        "proposal": {"note_path": "A.md", "reason": "r"}, "patch": ""
    }));
    assert!(!plain.words().contains("held this for you"));
}

#[test]
fn an_empty_review_says_that_nothing_waits_and_what_would() {
    let page = review_empty_page();
    let words = page.words();
    assert!(words.contains("Nothing waits for review"), "{words}");
    assert!(words.contains("A sync proposes a change to a note you edited by hand"));
    assert!(words.contains("a coding agent proposes its explanation"));
    // A note rules wrote and its owner edited is deleted with its code, when
    // git holds it: only these two kinds wait here.
    assert!(
        words.contains("Notes you wrote yourself, and notes a coding agent explained, are proposed for deletion when their code is gone."),
        "{words}"
    );
    // Nothing on it to press.
    assert!(
        page.blocks
            .iter()
            .all(|block| !matches!(block, Block::Buttons(_)))
    );
}

#[test]
fn a_retire_proposal_lists_each_note_with_the_files_that_are_gone() {
    let page = proposal_page(&json!({
        "proposal": {
            "id": "retire-1", "kind": "retire", "note_path": "",
            "reason": "2 notes describe code that is gone",
            "retire": [
                {"path": "06-Notes/Old Service.md", "cited": ["legacy/service.cfg"]},
                {"path": "06-Notes/Big.md",
                 "cited": ["legacy/a.cfg", "legacy/b.cfg", "legacy/c.cfg", "legacy/d.cfg", "legacy/e.cfg"]},
            ]
        },
        "patch": "- 06-Notes/Old Service.md\n- 06-Notes/Big.md\n"
    }));
    assert_eq!(page.title, "Notes about code that is gone");
    let words = page.words();
    assert!(
        words.contains("2 notes describe code that is gone"),
        "{words}"
    );
    assert!(words.contains("Approving deletes the ticked notes from the wiki."));
    assert!(words.contains("Git keeps every one of them"));
    assert!(words.contains("06-Notes/Old Service.md — legacy/service.cfg is gone"));
    assert!(words.contains(
        "06-Notes/Big.md — legacy/a.cfg, legacy/b.cfg, legacy/c.cfg and 2 more are gone"
    ));
    // It is no change to a note that someone edited.
    assert!(!words.contains("edited by hand"), "{words}");
}

#[test]
fn a_retire_proposal_says_why_a_note_with_no_known_path_is_listed() {
    let page = proposal_page(&json!({
        "proposal": {
            "id": "retire-2", "kind": "retire", "note_path": "",
            "reason": "2 notes describe code that is gone",
            "retire": [
                {"path": "06-Notes/Store.md", "cited": [],
                 "inferred": [{"path": "frontend/src/store/xxxStore.ts",
                               "folder": "frontend/src/store"}]},
                {"path": "06-Notes/Links.md", "cited": [],
                 "links": ["Sidecar Binary", "Tauri v2"]},
            ]
        },
        "patch": ""
    }));
    let words = page.words();
    assert!(
        words.contains("06-Notes/Store.md — the folder frontend/src/store/ is gone"),
        "{words}"
    );
    assert!(
        words.contains(
            "06-Notes/Links.md — every link leads to a note that does not exist: [[Sidecar Binary]], [[Tauri v2]]"
        ),
        "{words}"
    );
}

#[test]
fn a_proposal_of_an_agent_says_who_proposes_and_what_comes_with_it() {
    let page = proposal_page(&json!({
        "proposal": {"note_path": "01-Core/Parser.md", "kind": "agent",
                     "reason": "claude-code explained this note"},
        "patch": "@@ -1 +1 @@\n+new\n",
        "pictures": [{"section": "How it works", "source": "root = Picture([])"},
                     {"section": "Gotchas", "source": "root = Picture([])"}],
    }));
    let words = page.words();
    assert!(words.contains("01-Core/Parser.md — claude-code explained this note"));
    assert!(words.contains("A coding agent wrote an explanation for this note."));
    assert!(words.contains("Nothing is written until you approve."));
    assert!(words.contains("Approving also gives the note 2 pictures."));
    let one = proposal_page(&json!({
        "proposal": {"kind": "agent"}, "pictures": [{"section": "Gotchas"}],
    }));
    assert!(one.words().contains("gives the note 1 picture."));
}

#[test]
fn the_agent_view_says_what_it_leaves_out() {
    assert_eq!(
        agent_view_line(&["How it works".to_string()]),
        "Agent view: the note as a coding agent reads it. Left out: How it works, which is a walk-through made by rule that the code shows, and the pictures."
    );
    assert_eq!(
        agent_view_line(&[]),
        "Agent view: the note as a coding agent reads it. The text is whole; the pictures are left out."
    );
}

#[test]
fn the_details_say_where_a_notes_explanation_stands() {
    assert_eq!(
        explanation_lines("waiting", "", &[], false),
        ["Facts written by rules. Waits for a coding agent to explain it."]
    );
    assert_eq!(
        explanation_lines("waiting", "", &[], true),
        ["No coding agent is asked to explain it while it has your edit."]
    );
    assert_eq!(
        explanation_lines("explained", "claude-code", &[], false),
        ["Explained by claude-code."]
    );
    assert_eq!(
        explanation_lines("explained", "", &[], false),
        ["Explained by a coding agent."]
    );
    assert_eq!(
        explanation_lines("behind", "claude-code", &["src/a.rs changed".into()], false),
        [
            "Explained by claude-code.",
            "The explanation may be behind the code:",
            "• src/a.rs changed"
        ]
    );
    // A map of the vault, or a backend that does not say.
    assert!(explanation_lines("none", "", &[], false).is_empty());
    assert!(explanation_lines("", "", &[], false).is_empty());
}

#[test]
fn a_sync_reports_what_it_did() {
    let page = sync_page(&json!({
        "written": ["a", "b"], "kept": 5, "proposed": ["p"], "removed": [],
        "adopted": [], "notes_total": 8, "link_rate": 0.975
    }));
    let words = page.words();
    assert!(words.contains("2 notes written, 5 unchanged."));
    assert!(words.contains("Queued for review: 1"));
    assert!(words.contains("Notes in all: 8"));
    assert!(words.contains("Links that resolve: 97.5%"));
    // Nothing about explanations when nothing waits.
    assert!(!words.contains("wait for a coding agent"));
    assert!(!words.contains("Not explained yet"));
    // Nor about notes of code that is gone when the run met none.
    assert!(!words.contains("gone or moved"));

    let page = sync_page(&json!({
        "written": [], "kept": 8, "proposed": [], "removed": ["06-Notes/Old.md"],
        "adopted": [], "notes_total": 8, "link_rate": 1.0,
        "summary": [
            "Removed 1 note whose subject is gone: `06-Notes/Old.md`.",
            "2 notes written by hand name only files that are gone."
        ]
    }));
    let words = page.words();
    assert!(
        words.contains("Notes of code that is gone or moved"),
        "{words}"
    );
    assert!(words.contains("Removed 1 note whose subject is gone: 06-Notes/Old.md."));
    assert!(words.contains("2 notes written by hand name only files that are gone."));

    let page = sync_page(&json!({
        "written": [], "kept": 8, "proposed": [], "removed": [], "adopted": [],
        "notes_total": 8, "link_rate": 1.0,
        "merged": ["a"], "behind": ["a", "b"], "unexplained": 3
    }));
    let words = page.words();
    assert!(
        words.contains("Facts refreshed, explanation kept: 1"),
        "{words}"
    );
    assert!(words.contains("Explanation may be behind: 2"));
    assert!(words.contains("Not explained yet: 3"));
    assert!(words.contains("5 notes wait for a coding agent to explain them."));
    assert!(words.contains(WRITE_NOTES));
    assert!(!words.contains("edited by hand"), "{words}");

    // A note its owner edited is shown apart and waits for no agent.
    let page = sync_page(&json!({
        "written": [], "kept": 8, "proposed": [], "removed": [], "adopted": [],
        "notes_total": 8, "link_rate": 1.0,
        "merged": [], "behind": [], "behind_edited": ["a"], "unexplained": 0
    }));
    let words = page.words();
    assert!(words.contains("Explanation may be behind: 0"), "{words}");
    assert!(words.contains("Behind, edited by hand: 1"), "{words}");
    assert!(!words.contains("wait for a coding agent"), "{words}");
}

#[test]
fn a_sync_counts_notes_without_their_tests_section() {
    let page = sync_page(&json!({
        "written": [], "kept": 8, "proposed": [], "removed": [], "adopted": [],
        "notes_total": 8, "link_rate": 1.0,
        "merged": [], "behind": ["a"], "unexplained": 1, "incomplete": 4
    }));
    let words = page.words();
    assert!(
        words.contains("Without the section about their tests: 4"),
        "{words}"
    );
    assert!(
        words.contains("6 notes wait for a coding agent to explain them."),
        "{words}"
    );
    // Only incomplete notes wait: the page still points at the agent.
    let page = sync_page(&json!({
        "written": [], "kept": 8, "proposed": [], "removed": [], "adopted": [],
        "notes_total": 8, "link_rate": 1.0, "unexplained": 0, "incomplete": 2
    }));
    let words = page.words();
    assert!(
        words.contains("2 notes wait for a coding agent to explain them."),
        "{words}"
    );
    // None incomplete: the stat is not there.
    let page = sync_page(&json!({
        "written": [], "kept": 8, "proposed": [], "removed": [], "adopted": [],
        "notes_total": 8, "link_rate": 1.0, "behind": ["a"], "unexplained": 1
    }));
    assert!(!page.words().contains("their tests"), "{}", page.words());
}

#[test]
fn the_waiting_page_lists_notes_that_lack_their_tests_section() {
    let queue = json!({
        "notes": [
            { "path": "01-Core/Parser.md", "title": "Parser", "kind": "module",
              "why": "unexplained", "sources": ["src/parse.rs"] },
            { "path": "01-Core/Lexer.md", "title": "Lexer", "kind": "module",
              "why": "incomplete", "sources": ["src/lex.rs"] },
        ],
        "matching": 2,
        "waiting": { "behind": 0, "unexplained": 1, "incomplete": 1 }
    });
    let page = waiting_page(Some(&queue), None);
    let words = page.words();
    assert!(
        words.contains("Without the section about their tests: 1"),
        "{words}"
    );
    let details: Vec<Option<&str>> = rows(&page).iter().map(|r| r.detail.as_deref()).collect();
    assert_eq!(
        details,
        [
            Some("never explained"),
            Some("lacks the section about its tests")
        ]
    );
    assert_eq!(waiting_count(Some(&queue)), 2);
    // None incomplete: no such stat.
    let page = waiting_page(Some(&self::queue()), None);
    assert!(
        !page
            .words()
            .contains("Without the section about their tests")
    );
}

/// A queue as `GET /explanations?all=true` answers it: behind first, a
/// note an agent holds marked, `claimed` left out when it is 0.
fn queue() -> Value {
    json!({
        "notes": [
            { "path": "01-Core/engine/Engine.md", "title": "Engine", "kind": "module",
              "why": "behind", "behind": ["src/engine.rs changed"],
              "sources": ["src/engine.rs"] },
            { "path": "01-Core/Parser.md", "title": "Parser", "kind": "module",
              "why": "unexplained", "sources": ["src/parse.rs"], "claimed": true },
            { "path": "02-Api/Routes.md", "title": "", "kind": "module",
              "why": "unexplained", "sources": ["src/api.rs"] }
        ],
        "matching": 3,
        "claimed": 1,
        "waiting": { "behind": 1, "unexplained": 2 }
    })
}

fn rows(page: &Doc) -> Vec<&Row> {
    page.blocks
        .iter()
        .filter_map(|block| match block {
            Block::Rows(rows) => Some(rows),
            _ => None,
        })
        .flatten()
        .collect()
}

#[test]
fn the_waiting_page_says_whether_agents_explain_by_themselves() {
    let alert = |auto: Option<Count>| {
        waiting_page(Some(&queue()), auto)
            .blocks
            .into_iter()
            .find_map(|block| match block {
                Block::Alert { text, button, .. } => Some((text, button)),
                _ => None,
            })
            .expect("the page has an alert")
    };
    let settings = Some((
        "Settings".to_string(),
        Action::Settings(Some(Category::Repositories)),
    ));
    assert_eq!(
        alert(Some(Count::Notes(50))),
        (
            format!(
                "Auto explaining is on: coding agents with the CodeLore plugin explain up to 50 \
                 of these at the start of a session. Run {WRITE_NOTES} to explain more."
            ),
            settings.clone()
        )
    );
    assert_eq!(
        alert(Some(Count::All)),
        (
            "Auto explaining is on: coding agents with the CodeLore plugin explain all of \
             these at the start of a session."
                .to_string(),
            settings.clone()
        )
    );
    assert_eq!(
        alert(None),
        (
            format!(
                "Auto explaining is off. Run {WRITE_NOTES} in Claude Code to explain these notes."
            ),
            settings
        )
    );
}

#[test]
fn the_waiting_page_lists_the_notes_in_the_backends_order() {
    let page = waiting_page(Some(&queue()), Some(Count::Notes(20)));
    assert_eq!(page.title, "Waiting notes");
    assert_eq!(
        page.lead.as_deref(),
        Some("These notes wait for a coding agent to explain what they are for and how they work.")
    );
    let words = page.words();
    assert!(words.contains("Behind the code: 1"), "{words}");
    assert!(words.contains("Never explained: 2"), "{words}");
    assert!(words.contains("Being written: 1"), "{words}");
    let rows = rows(&page);
    let listed: Vec<(&str, Option<&str>, &Action)> = rows
        .iter()
        .map(|row| (row.label.as_str(), row.detail.as_deref(), &row.action))
        .collect();
    assert_eq!(
        listed,
        [
            (
                "Engine",
                Some("behind the code"),
                &Action::Note("01-Core/engine/Engine.md".into())
            ),
            (
                "Parser",
                Some("never explained · an agent is writing it"),
                &Action::Note("01-Core/Parser.md".into())
            ),
            // A note with no title is named by its file.
            (
                "Routes",
                Some("never explained"),
                &Action::Note("02-Api/Routes.md".into())
            ),
        ]
    );
    assert!(!words.contains("Every note is explained."));
}

#[test]
fn the_waiting_page_says_when_nothing_waits() {
    let page = waiting_page(
        Some(&json!({
            "notes": [], "matching": 0,
            "waiting": { "behind": 0, "unexplained": 0 }
        })),
        None,
    );
    assert!(
        page.blocks
            .contains(&Block::Empty("Every note is explained.".into()))
    );
    assert!(rows(&page).is_empty());
    // No agent holds a note: the backend leaves `claimed` out.
    assert!(page.words().contains("Being written: 0"));
    assert_eq!(waiting_count(Some(&json!({ "notes": [] }))), 0);
}

#[test]
fn the_waiting_page_shows_that_it_is_reading() {
    let page = waiting_page(None, Some(Count::All));
    assert_eq!(page.title, "Waiting notes");
    assert!(
        page.blocks
            .contains(&Block::Empty("Reading the waiting notes…".into()))
    );
    assert!(rows(&page).is_empty());
    assert!(!page.words().contains("Every note is explained."));
    assert!(!page.words().contains("Behind the code"));
}

#[test]
fn the_notes_to_explain_are_those_behind_and_those_never_explained() {
    assert_eq!(waiting_count(Some(&queue())), 3);
    assert_eq!(waiting_count(None), 0);
}

#[test]
fn a_message_page_says_one_thing() {
    assert!(
        message_page("The backend is not reachable.")
            .words()
            .contains("The backend is not reachable.")
    );
    assert!(message_page("").blocks.is_empty());
}
