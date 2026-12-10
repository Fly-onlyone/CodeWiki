use super::report_text;

#[test]
fn report_breaks_the_lint_warnings_down_one_line_a_rule() {
    let report = cw_wiki::Report {
        lint_warnings: 4,
        lint_rules: vec![
            cw_wiki::LintRuleCount {
                rule: "length".into(),
                count: 3,
                notes: vec!["01-Core/a.md".into(), "01-Core/b.md".into()],
                more: 1,
            },
            cw_wiki::LintRuleCount {
                rule: "mermaid-placement".into(),
                count: 1,
                notes: vec!["01-Core/c.md".into()],
                more: 0,
            },
        ],
        ..Default::default()
    };
    let text = report_text(&report);
    assert!(
        text.contains(
            "lint warnings: 4\n  length: 3 (01-Core/a.md, 01-Core/b.md and 1 more)\n  mermaid-placement: 1 (01-Core/c.md)\nlinks resolved"
        ),
        "{text}"
    );
    let json = serde_json::to_value(&report).unwrap();
    assert_eq!(json["lint_rules"][1]["rule"], "mermaid-placement");
    assert!(
        !report_text(&cw_wiki::Report::default()).contains("  length"),
        "no rule, no line"
    );
}

#[test]
fn report_names_incomplete_notes_only_when_there_are_some() {
    let mut report = cw_wiki::Report {
        unexplained: 2,
        ..Default::default()
    };
    let text = report_text(&report);
    assert!(text.contains("not explained yet: 2\n"), "{text}");
    assert!(!text.contains("their tests"), "{text}");

    report.incomplete = 3;
    let text = report_text(&report);
    assert!(
        text.contains("not explained yet: 2\nwithout the section about their tests: 3\n"),
        "{text}"
    );
    assert!(text.contains("/codewiki:write-notes"), "{text}");

    // Only incomplete notes wait: the agent is still pointed at.
    let only = cw_wiki::Report {
        incomplete: 1,
        ..Default::default()
    };
    assert!(report_text(&only).contains("/codewiki:write-notes"));
    assert!(!report_text(&cw_wiki::Report::default()).contains("/codewiki:write-notes"));
}
