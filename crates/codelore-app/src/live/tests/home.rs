//! The tests of Home: its list of projects, its search and what it offers.

use super::*;

fn home<'a>(projects: &'a [Project<'a>], recent: &'a [String]) -> HomeInput<'a> {
    HomeInput {
        projects,
        recent,
        current: None,
        no_wiki: None,
        missing: &[],
        update: None,
        query: "",
        highlight: 0,
    }
}

const ALPHA: Project = Project {
    id: "a1",
    name: "alpha",
    path: r"C:\code\alpha",
    kept: &Kept::Open,
    worktrees: 0,
    worktree_of: None,
};
const BETA: Project = Project {
    id: "b2",
    name: "Beta",
    path: r"C:\code\beta",
    kept: &Kept::Open,
    worktrees: 0,
    worktree_of: None,
};
const GAMMA: Project = Project {
    id: "g3",
    name: "gamma",
    path: r"D:\gamma",
    kept: &Kept::Open,
    worktrees: 0,
    worktree_of: None,
};

#[test]
fn a_project_says_how_many_worktrees_it_has_and_an_open_worktree_whose_it_is() {
    let main = Project {
        worktrees: 2,
        ..ALPHA
    };
    let side = Project {
        id: "w7",
        name: "ui-port",
        path: r"C:\code\alpha\.claude\worktrees\ui-port",
        worktree_of: Some("alpha"),
        ..ALPHA
    };
    let page = home_page(&HomeInput {
        current: Some("w7"),
        ..home(&[main, side], &[])
    });
    let words = page.words();
    assert!(
        words.contains(r"alpha — 2 worktrees · C:\code\alpha"),
        "{words}"
    );
    assert!(
        words.contains(
            r"ui-port — Open now · Worktree of alpha · C:\code\alpha\.claude\worktrees\ui-port"
        ),
        "{words}"
    );
    let one = Project {
        worktrees: 1,
        ..ALPHA
    };
    assert!(
        home_page(&home(&[one], &[]))
            .words()
            .contains(r"alpha — 1 worktree · C:\code\alpha")
    );
}

#[test]
fn home_without_projects_asks_for_a_folder() {
    let page = home_page(&home(&[], &[]));
    assert_eq!(page.title, "CodeWiki");
    assert_eq!(page.blocks.first(), Some(&Block::Logo));
    assert!(page.words().contains("Open folder…"));
    assert!(page.words().contains("No projects yet"));
    assert!(page.headings().is_empty());
    assert_eq!(page.actions(), [Action::OpenFolder]);
}

#[test]
fn home_lists_recent_projects_first_then_the_rest_by_name() {
    // A folder in the recent list that is no longer registered is left
    // out.
    let recent = [GAMMA.path.to_string(), r"C:\gone".to_string()];
    let page = home_page(&home(&[ALPHA, BETA, GAMMA], &recent));
    assert_eq!(page.headings(), ["Recent projects"]);
    assert_eq!(
        page.actions(),
        [
            Action::OpenFolder,
            Action::OpenRepo("g3".into()),
            Action::KeepAgentsOut(r"D:\gamma".into()),
            Action::ForgetRepo("g3".into()),
            Action::OpenRepo("a1".into()),
            Action::KeepAgentsOut(r"C:\code\alpha".into()),
            Action::ForgetRepo("a1".into()),
            Action::OpenRepo("b2".into()),
            Action::KeepAgentsOut(r"C:\code\beta".into()),
            Action::ForgetRepo("b2".into()),
        ]
    );
    assert!(page.words().contains(r"gamma — D:\gamma"));
}

#[test]
fn home_marks_the_open_project() {
    let page = home_page(&HomeInput {
        current: Some("b2"),
        ..home(&[ALPHA, BETA], &[])
    });
    let Some(Block::Rows(rows)) = page.blocks.last() else {
        panic!("the projects are not the last block: {page:?}");
    };
    let selected: Vec<&str> = rows
        .iter()
        .filter(|row| row.selected)
        .map(|row| row.label.as_str())
        .collect();
    assert_eq!(selected, ["Beta"]);
    assert!(page.words().contains(r"Beta — Open now · C:\code\beta"));
    assert!(page.words().contains(r"alpha — C:\code\alpha"));
    assert_eq!(page.words().matches("Open now").count(), 1);
}

#[test]
fn home_search_sits_above_open_folder_whenever_a_project_is_listed() {
    let page = home_page(&home(&[ALPHA, BETA], &[]));
    let search = page.blocks.iter().position(|b| *b == Block::Search);
    let folder = page.blocks.iter().position(|b| matches!(b, Block::Rows(_)));
    assert_eq!(search, Some(1), "under the logo: {page:?}");
    assert_eq!(folder, Some(2));
    assert!(!home_page(&home(&[], &[])).blocks.contains(&Block::Search));
}

#[test]
fn home_has_its_search_only_with_a_listed_project() {
    assert!(home_has_search(1));
    assert!(!home_has_search(0));
}

fn names<'a>(projects: &[Project<'a>]) -> Vec<&'a str> {
    projects.iter().map(|project| project.name).collect()
}

#[test]
fn home_matches_finds_name_or_folder_ignoring_case_newest_first() {
    let recent = [
        GAMMA.path.to_string(),
        BETA.path.to_string(),
        ALPHA.path.to_string(),
    ];
    let projects = [ALPHA, BETA, GAMMA];
    assert_eq!(names(&home_matches(&projects, &recent, "BET")), ["Beta"]);
    // `code` is in the folders of alpha and Beta only.
    assert_eq!(
        names(&home_matches(&projects, &recent, " code ")),
        ["Beta", "alpha"]
    );
    assert_eq!(
        names(&home_matches(&projects, &recent, "a")),
        ["gamma", "Beta", "alpha"]
    );
    assert!(home_matches(&projects, &recent, "zzz").is_empty());
    assert!(home_matches(&projects, &recent, "  ").is_empty());
}

#[test]
fn home_matches_finds_a_folder_only_where_a_word_starts() {
    const BASE: &str = r"C:\Users\PC\AppData\Local\Temp\work";
    let paths = ["alpha-tools", "beta-service", "wiki-demo"].map(|name| format!(r"{BASE}\{name}"));
    let projects: Vec<Project> = paths
        .iter()
        .zip(["alpha-tools", "beta-service", "wiki-demo"])
        .map(|(path, name)| Project {
            id: name,
            name,
            path,
            kept: &Kept::Open,
            worktrees: 0,
            worktree_of: None,
        })
        .collect();
    let find = |query: &str| names(&home_matches(&projects, &paths, query)).join(",");
    // "Local" holds "al" mid-word; only the name alpha-tools starts it.
    assert_eq!(find("al"), "alpha-tools");
    assert_eq!(find("ppdata"), "", "not where a folder name starts");
    // Folders every path goes through still match from their start.
    assert_eq!(find("local"), "alpha-tools,beta-service,wiki-demo");
    // A word starts after '-', '_', '.' or a space too.
    assert!(path_matches(r"d:\src\beta-service", "serv"));
    assert!(path_matches(r"d:\src\my_app.core", "core"));
    assert!(!path_matches(r"d:\src\beta-service", "ervice"));
    // A separator names a piece of the path, matched anywhere.
    assert_eq!(find(r"rk\wiki"), "wiki-demo");
    assert_eq!(find("temp/"), "", "the path has no '/'");
}

#[test]
fn home_matches_puts_name_hits_before_folder_hits() {
    let recent = [ALPHA.path.to_string(), BETA.path.to_string()];
    let renamed = Project {
        name: "code-review",
        ..BETA
    };
    // alpha is newer, but only its folder holds "code"; the name of the
    // other project does.
    let hits = home_matches(&[ALPHA, renamed], &recent, "code");
    assert_eq!(names(&hits), ["code-review", "alpha"]);
}

#[test]
fn home_matches_covers_projects_never_opened_and_worktrees() {
    let side = Project {
        id: "w7",
        name: "code-side",
        path: r"C:\code\alpha\.claude\worktrees\side",
        worktree_of: Some("alpha"),
        ..ALPHA
    };
    let recent = [BETA.path.to_string()];
    // Beta was opened; alpha and the worktree never, and come by name.
    let hits = home_matches(&[ALPHA, BETA, GAMMA, side], &recent, "code");
    assert_eq!(names(&hits), ["code-side", "Beta", "alpha"]);
}

#[test]
fn home_matches_has_no_cap() {
    let paths: Vec<String> = (0..12).map(|n| format!(r"C:\p\project{n}")).collect();
    let ids: Vec<String> = (0..12).map(|n| format!("id{n}")).collect();
    let projects: Vec<Project> = paths
        .iter()
        .zip(&ids)
        .map(|(path, id)| Project {
            id,
            name: "project",
            path,
            kept: &Kept::Open,
            worktrees: 0,
            worktree_of: None,
        })
        .collect();
    let hits = home_matches(&projects, &paths, "project");
    assert_eq!(hits.len(), 12);
    assert_eq!(hits[0].path, r"C:\p\project0");
}

/// The project rows on Home, with the highlight flags, in order.
fn listed(page: &Doc) -> Vec<(&str, bool)> {
    let Some(Block::Rows(rows)) = page.blocks.last() else {
        panic!("the projects are not the last block: {page:?}");
    };
    rows.iter()
        .map(|row| (row.label.as_str(), row.highlighted))
        .collect()
}

#[test]
fn home_filters_its_list_in_place_and_highlights_a_row() {
    let recent = [ALPHA.path.to_string(), BETA.path.to_string()];
    let renamed = Project {
        name: "code-review",
        ..BETA
    };
    let page = home_page(&HomeInput {
        query: "code",
        highlight: 1,
        ..home(&[ALPHA, renamed, GAMMA], &recent)
    });
    assert_eq!(listed(&page), [("code-review", false), ("alpha", true)]);
    assert!(page.blocks.contains(&Block::Search));
    // Without a query every project shows and none is highlighted.
    let page = home_page(&HomeInput {
        highlight: 1,
        ..home(&[ALPHA, renamed, GAMMA], &recent)
    });
    assert_eq!(
        listed(&page),
        [("alpha", false), ("code-review", false), ("gamma", false)]
    );
    // A highlight past the end is the last row.
    let page = home_page(&HomeInput {
        query: "code",
        highlight: 9,
        ..home(&[ALPHA, renamed, GAMMA], &recent)
    });
    assert_eq!(listed(&page), [("code-review", false), ("alpha", true)]);
}

#[test]
fn home_says_when_no_project_matches() {
    let page = home_page(&HomeInput {
        query: "zzz",
        ..home(&[ALPHA, BETA], &[])
    });
    assert_eq!(
        page.blocks.last(),
        Some(&Block::Empty("No recent project matches".into())),
        "{page:?}"
    );
    assert_eq!(page.headings(), ["Recent projects"]);
}

#[test]
fn home_hides_the_missing_folders_while_filtering() {
    let gone = Project {
        id: "x9",
        name: "ghost",
        path: r"Z:\ghost",
        ..ALPHA
    };
    let missing = [gone];
    let input = HomeInput {
        missing: &missing,
        ..home(&[ALPHA, BETA], &[])
    };
    assert_eq!(
        home_page(&input).headings(),
        ["Recent projects", "Folder not found"]
    );
    let page = home_page(&HomeInput {
        query: "alpha",
        ..input
    });
    assert_eq!(page.headings(), ["Recent projects"]);
    assert!(!page.words().contains("ghost"), "{}", page.words());
}

fn asides_of<'a>(page: &'a Doc, label: &str) -> Option<&'a [Aside]> {
    page.blocks.iter().find_map(|block| match block {
        Block::Rows(rows) => rows
            .iter()
            .find(|row| row.label == label)
            .map(|row| row.asides.as_slice()),
        _ => None,
    })
}

/// The first button at the end of the row `label`: its tooltip, its
/// action, and whether it is drawn switched on.
fn aside_of<'a>(page: &'a Doc, label: &str) -> Option<(&'a str, &'a Action, bool)> {
    asides_of(page, label)
        .and_then(<[_]>::first)
        .map(|aside| (aside.tooltip.as_str(), &aside.action, aside.on))
}

#[test]
fn home_offers_remove_on_every_row_the_open_one_too() {
    let parent = Kept::Under(PathBuf::from(r"C:\code"));
    let under = Project {
        kept: &parent,
        ..BETA
    };
    let page = home_page(&HomeInput {
        current: Some("a1"),
        missing: &[GAMMA],
        ..home(&[ALPHA, under], &[])
    });
    for (label, id) in [("alpha", "a1"), ("Beta", "b2")] {
        let asides = asides_of(&page, label).unwrap();
        // After the button about agents, which stays first.
        assert_eq!(asides.len(), 2, "{label}");
        assert_eq!(
            asides.last(),
            Some(&Aside::new(
                icons::CLOSE,
                "Remove from list",
                Action::ForgetRepo(id.into())
            )),
            "{label}"
        );
    }
    // A project whose folder is gone keeps its one Remove.
    assert_eq!(
        page.actions()
            .iter()
            .filter(|a| **a == Action::ForgetRepo("g3".into()))
            .count(),
        1
    );
}

#[test]
fn home_offers_keep_agents_out() {
    let page = home_page(&home(&[ALPHA], &[]));
    assert_eq!(
        aside_of(&page, "alpha"),
        Some((
            "Keep agents out",
            &Action::KeepAgentsOut(r"C:\code\alpha".into()),
            false
        ))
    );
    assert_eq!(asides_of(&page, "alpha").unwrap()[0].icon, icons::KEEP_OUT);
    assert!(!page.words().contains("ept from agents"));
}

#[test]
fn home_offers_let_agents_in_for_an_exact_entry() {
    let own = Project {
        kept: &Kept::Own,
        ..ALPHA
    };
    let page = home_page(&home(&[own, BETA], &[]));
    assert_eq!(
        aside_of(&page, "alpha"),
        Some((
            "Let agents in",
            &Action::LetAgentsIn(r"C:\code\alpha".into()),
            true
        ))
    );
    assert_eq!(asides_of(&page, "alpha").unwrap()[0].icon, icons::KEPT);
    // Another project's row is its own.
    assert_eq!(
        aside_of(&page, "Beta").map(|a| (a.0, a.2)),
        Some(("Keep agents out", false))
    );
}

#[test]
fn home_names_the_parent_entry_and_offers_no_button() {
    let parent = Kept::Under(PathBuf::from(r"C:\code"));
    let under = Project {
        kept: &parent,
        ..ALPHA
    };
    for current in [None, Some("a1")] {
        let page = home_page(&HomeInput {
            current,
            ..home(&[under], &[])
        });
        // No button that changes the list of kept folders; only a way
        // to Settings.
        // The shield is filled: the project is kept.
        assert_eq!(
            aside_of(&page, "alpha"),
            Some((
                "Kept by a folder above. Change it in Settings",
                &Action::Settings(Some(Category::Repositories)),
                true
            ))
        );
        assert!(
            page.words()
                .contains(r"Kept from agents by code · C:\code\alpha"),
            "{}",
            page.words()
        );
        assert!(!page.words().contains(r"by C:\code"));
        assert!(
            page.actions()
                .iter()
                .all(|a| !matches!(a, Action::KeepAgentsOut(_) | Action::LetAgentsIn(_)))
        );
    }
}

#[test]
fn an_exact_entry_gets_a_short_marker() {
    let own = Project {
        kept: &Kept::Own,
        ..ALPHA
    };
    let page = home_page(&home(&[own], &[]));
    assert!(
        page.words()
            .contains(r"alpha — Kept from agents · C:\code\alpha"),
        "{}",
        page.words()
    );
}

#[test]
fn kept_by_tells_an_exact_entry_from_a_parent_and_a_subfolder() {
    let entries = [
        PathBuf::from(r"C:\work\exact"),
        PathBuf::from(r"C:\parent"),
        PathBuf::from(r"C:\work\inside\sub"),
    ];
    assert_eq!(kept_by(&entries, r"C:\WORK\exact"), Kept::Own);
    assert_eq!(
        kept_by(&entries, r"C:\parent\child"),
        Kept::Under(PathBuf::from(r"C:\parent"))
    );
    assert_eq!(
        kept_by(&entries, r"C:\work\inside"),
        Kept::Contains(PathBuf::from(r"C:\work\inside\sub"))
    );
    assert_eq!(kept_by(&entries, r"C:\work\insid"), Kept::Open);
    assert_eq!(kept_by(&[], r"C:\work\exact"), Kept::Open);
}

#[test]
fn an_exact_entry_under_a_parent_entry_is_kept_by_the_parent() {
    let child = PathBuf::from(r"C:\parent\child");
    let parent = PathBuf::from(r"C:\parent");
    // Either order in the file: removing the child's entry would not let
    // agents in, so Home offers no toggle.
    for entries in [
        [child.clone(), parent.clone()],
        [parent.clone(), child.clone()],
    ] {
        assert_eq!(
            kept_by(&entries, r"C:\parent\child"),
            Kept::Under(parent.clone())
        );
    }
    assert_eq!(kept_by(&[child, parent], r"C:\parent"), Kept::Own);
}

#[test]
fn home_names_an_entry_inside_and_offers_no_button() {
    let inside = Kept::Contains(PathBuf::from(r"C:\code\alpha\vendor\acme"));
    let holder = Project {
        kept: &inside,
        ..ALPHA
    };
    let page = home_page(&home(&[holder], &[]));
    // The shield stays outlined: the project itself is not kept.
    assert_eq!(
        aside_of(&page, "alpha"),
        Some((
            "A folder inside is kept. Change it in Settings",
            &Action::Settings(Some(Category::Repositories)),
            false
        ))
    );
    assert!(
        page.words()
            .contains(r"alpha — Kept from agents (contains acme) · C:\code\alpha"),
        "{}",
        page.words()
    );
    assert!(
        page.actions()
            .iter()
            .all(|a| !matches!(a, Action::KeepAgentsOut(_) | Action::LetAgentsIn(_)))
    );
}

#[test]
fn home_offers_sync_when_the_open_project_has_no_wiki() {
    let page = home_page(&HomeInput {
        current: Some("a1"),
        no_wiki: Some("alpha"),
        ..home(&[ALPHA], &[])
    });
    assert!(page.words().contains("alpha has no wiki yet"));
    assert_eq!(page.actions()[0], Action::Sync);

    let page = home_page(&HomeInput {
        current: Some("a1"),
        ..home(&[ALPHA], &[])
    });
    assert!(!page.words().contains("no wiki yet"));
    assert!(!page.actions().contains(&Action::Sync));
}

#[test]
fn home_keeps_a_project_whose_folder_is_not_found_and_offers_to_remove_it() {
    let page = home_page(&HomeInput {
        missing: &[GAMMA, BETA],
        ..home(&[ALPHA], &[])
    });
    assert_eq!(page.headings(), ["Recent projects", "Folder not found"]);
    assert!(page.words().contains(r"Beta: C:\code\beta"));
    assert!(page.words().contains(r"gamma: D:\gamma"));
    // It cannot be opened, only removed, and the list is by name.
    assert_eq!(
        page.actions(),
        [
            Action::OpenFolder,
            Action::OpenRepo("a1".into()),
            Action::KeepAgentsOut(r"C:\code\alpha".into()),
            Action::ForgetRepo("a1".into()),
            Action::ForgetRepo("b2".into()),
            Action::ForgetRepo("g3".into()),
        ]
    );

    // With no folder there at all, the missing ones still show.
    let page = home_page(&HomeInput {
        missing: &[GAMMA],
        ..home(&[], &[])
    });
    assert_eq!(page.headings(), ["Folder not found"]);
    assert!(!page.words().contains("No projects yet"));

    let page = home_page(&home(&[ALPHA], &[]));
    assert!(!page.words().contains("not found"));
}

#[test]
fn home_offers_a_waiting_update() {
    let page = home_page(&HomeInput {
        update: Some("0.2.0"),
        ..home(&[ALPHA], &[])
    });
    assert!(page.words().contains("CodeWiki 0.2.0 is available."));
    assert_eq!(page.actions()[0], Action::InstallUpdate);

    let page = home_page(&home(&[ALPHA], &[]));
    assert!(!page.actions().contains(&Action::InstallUpdate));
}
