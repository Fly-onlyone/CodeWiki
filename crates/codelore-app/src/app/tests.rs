//! The tests of the app's view and of the window it opens.

// The window's measures are in the screen's pixels.
#![allow(clippy::disallowed_methods)]

// Not `super::*`: that brings in GPUI's `test` attribute in place of the
// standard one.
use serde_json::json;

use gpui_kit::{Bounds, DEFAULT_WINDOW_SIZE, Keystroke, point, px, size};

use super::toolbar::{ToolbarFit, search_hint, toolbar_fit};
use crate::{
    Command, Event, Repo, SEARCH_HINT, SEARCH_HINT_SHORT, first_bounds, in_screen_pixels,
    min_window_size, names_no_view, parse_repos, recent_menu_entries, startup_command,
    stops_backend_on_quit, tray, window_title, zoom,
};

#[test]
fn a_start_argument_names_a_view_or_is_no_note() {
    assert!(matches!(
        startup_command("hotspots:"),
        Some(Command::Hotspots)
    ));
    assert!(matches!(startup_command("health:"), Some(Command::Health)));
    assert!(startup_command("xyz:").is_none());

    // A mistyped view is not tried as a note; a note name, a drive and the
    // forms handled elsewhere are.
    assert!(names_no_view("xyz:"));
    assert!(!names_no_view("hotspots:"));
    assert!(!names_no_view("C:"));
    assert!(!names_no_view("file:"));
    assert!(!names_no_view("Backend"));
    assert!(!names_no_view("01-Core/App Module.md"));
}

#[test]
fn a_folder_handed_over_wakes_the_idle_app_as_the_tray_does() {
    let request = crate::instance::Request {
        repo: Some(r"D:\code\app".into()),
        view: None,
        tray: false,
    };
    assert!(Event::Handover(request).is_use());
    assert!(Event::TrayTouched.is_use());
    assert!(Event::Menu(tray::Command::Sync).is_use());
    // Hiding the window is the end of its use.
    assert!(!Event::Hide.is_use());
}

#[test]
fn the_window_keeps_its_measures_at_every_zoom() {
    let free = Bounds::new(point(px(0.), px(0.)), size(px(1600.), px(852.)));
    let small = Bounds::new(point(px(0.), px(0.)), size(px(800.), px(500.)));
    for factor in [0.5, 2.0] {
        zoom::at_factor(factor, || {
            assert_eq!(min_window_size(None), size(px(960.), px(600.)));
            assert_eq!(min_window_size(Some(free.size)), size(px(960.), px(600.)));
            assert_eq!(first_bounds(free).size.height, px(820.));
            // A screen less than the least window: the window takes the
            // free area, and may be made no larger than it.
            assert_eq!(first_bounds(small).size, size(px(800.), px(500.)));
            assert_eq!(min_window_size(Some(small.size)), size(px(800.), px(500.)));
        });
    }
}

#[test]
fn the_first_place_is_scaled_to_the_screens_own_pixels() {
    // A screen of 2400 x 1350 pixels at 150 %, its taskbar on the left.
    let free = Bounds::new(point(px(40.), px(0.)), size(px(1560.), px(900.)));
    let work = crate::win32::Area {
        left: 60,
        top: 0,
        right: 2400,
        bottom: 1350,
    };
    let bounds = Bounds::new(point(px(60.), px(30.)), size(px(1000.), px(600.)));
    let place = in_screen_pixels(bounds, free, work);
    assert_eq!(
        (place.left, place.top, place.right, place.bottom),
        (90, 45, 1590, 945)
    );
}

#[test]
fn the_find_card_counts_its_icon_buttons_at_their_size() {
    let (padding, icon) = crate::mui::button::icon_button_metrics(crate::mui::button::Scale::Small);
    assert_eq!(super::find_card::FIND_ICON_BUTTON, 2.0 * padding + icon);
}

#[test]
fn the_find_card_gives_up_parts_to_stay_in_its_page() {
    use super::find_card::{FIND_FIELD_LEAST, FIND_FIELD_MIN_WIDTH, FindCard, find_card};
    let card = |counter, steps, field_min| FindCard {
        counter,
        steps,
        field_min,
    };
    // Every part: the field at its least, the counter and three buttons.
    assert_eq!(FindCard::rest(true, true), 190.0);
    assert_eq!(find_card(900.0), card(true, true, FIND_FIELD_MIN_WIDTH));
    assert_eq!(find_card(340.0), card(true, true, FIND_FIELD_MIN_WIDTH));
    // The two step buttons go first, then the counter.
    assert_eq!(find_card(339.0), card(true, false, FIND_FIELD_MIN_WIDTH));
    assert_eq!(find_card(276.0), card(true, false, FIND_FIELD_MIN_WIDTH));
    assert_eq!(find_card(275.0), card(false, false, FIND_FIELD_MIN_WIDTH));
    assert_eq!(find_card(200.0), card(false, false, FIND_FIELD_MIN_WIDTH));
    // Then the field takes what is left, down to its least.
    assert_eq!(find_card(190.0), card(false, false, 140.0));
    assert_eq!(find_card(60.0), card(false, false, FIND_FIELD_LEAST));
    // Whatever it holds, the card fits in its room until the field is
    // at its least.
    for room in (130..=900).map(|room| room as f32) {
        assert!(find_card(room).min_width() <= room, "room {room}");
    }
}

#[test]
fn the_zoom_keys_parse() {
    for (binding, key) in [
        ("ctrl-=", "="),
        ("ctrl-+", "+"),
        ("ctrl--", "-"),
        ("ctrl-0", "0"),
    ] {
        let keystroke = Keystroke::parse(binding).expect(binding);
        assert!(keystroke.modifiers.control, "{binding}");
        assert_eq!(keystroke.key, key, "{binding}");
    }
}

#[test]
fn the_first_window_stays_inside_the_free_part_of_the_screen() {
    // A 1600x900 screen with a 48 px taskbar at the bottom: the window
    // is as wide as GPUI's default, and less tall than what is free by a
    // margin above and below.
    let free = Bounds::new(point(px(0.), px(0.)), size(px(1600.), px(852.)));
    let window = first_bounds(free);
    assert_eq!(window.size, size(DEFAULT_WINDOW_SIZE.width, px(820.)));
    assert_eq!(window.origin, point(px(32.), px(16.)));

    // A taskbar on the left moves the free area, and the window with it.
    let free = Bounds::new(point(px(60.), px(0.)), size(px(3780.), px(2160.)));
    let window = first_bounds(free);
    assert_eq!(window.size, DEFAULT_WINDOW_SIZE);
    assert!(window.origin.x >= px(60.));
    assert_eq!(
        window.origin.x + window.size.width / 2.0,
        px(60.) + px(3780.) / 2.0
    );
}

#[test]
fn the_keys_come_back_to_the_app_once_home_is_left() {
    use super::focus_leaves_home;
    // A recent project was clicked: Home is left with its field focused.
    assert!(focus_leaves_home(false, true));
    // On Home the field keeps it; elsewhere a focus of its own is kept.
    assert!(!focus_leaves_home(true, true));
    assert!(!focus_leaves_home(false, false));
    assert!(!focus_leaves_home(true, false));
}

#[test]
fn homes_field_takes_the_keys_also_when_it_comes_after_the_page() {
    use super::HomeOpening::{Asked, Over, Waits};
    // Opened from another page, whatever had the focus there.
    assert!(Asked.moves_focus(false, false));
    // A start opened Home before the projects were read; nothing was touched.
    assert!(Waits.moves_focus(false, true));
    // Meanwhile the palette or a menu took the focus from the app.
    assert!(!Asked.moves_focus(true, false));
    assert!(!Waits.moves_focus(true, false));
    assert!(!Waits.moves_focus(false, false));
    // The field had its turn: the focus is the user's.
    assert!(!Over.moves_focus(false, true));
}

#[test]
fn a_focus_on_nothing_drawn_waits_for_its_field_before_the_app_takes_it() {
    use super::{Adrift, FRAMES_ADRIFT, focus_adrift};
    // Home was opened: its search field has the focus and is drawn in the
    // frames that follow.
    assert_eq!(
        focus_adrift(true, false, FRAMES_ADRIFT),
        Adrift::Wait(FRAMES_ADRIFT - 1)
    );
    assert_eq!(focus_adrift(true, true, FRAMES_ADRIFT - 1), Adrift::Over);
    // The focus went elsewhere meanwhile: nobody takes it from there.
    assert_eq!(focus_adrift(false, false, 3), Adrift::Over);
    // A link that Enter followed left with its note and is never drawn.
    let mut frames = FRAMES_ADRIFT;
    let mut looks = 0;
    while let Adrift::Wait(left) = focus_adrift(true, false, frames) {
        frames = left;
        looks += 1;
    }
    assert_eq!(looks, FRAMES_ADRIFT);
    assert_eq!(focus_adrift(true, false, frames), Adrift::ToApp);
}

#[test]
fn a_page_asked_for_later_is_not_replaced_by_an_older_run() {
    let mut runs = super::Runs::default();
    let sync = runs.start("Syncing wiki");
    let graph = runs.start("Loading graph");
    // The newer run shows its page; the older one is still under way.
    assert_eq!(runs.finish(graph), (true, Some("Syncing wiki".into())));
    runs.asked();
    // The older run's result comes last: it keeps the page, and the busy
    // line clears only now.
    assert_eq!(runs.finish(sync), (false, None));

    // Alone, a run shows its page; a page the user opened meanwhile wins.
    let alone = runs.start("Loading graph");
    assert_eq!(runs.finish(alone), (true, None));
    let late = runs.start("Loading graph");
    runs.asked();
    assert_eq!(runs.finish(late), (false, None));
}

#[test]
fn the_first_window_fits_a_small_screen_at_150_percent() {
    // 1600x900 at 150 % with a taskbar: 1067x552 free, below a strip at the
    // top. The window was 607 tall, its title bar above the screen.
    let free = Bounds::new(point(px(0.), px(12.)), size(px(1067.), px(552.)));
    let window = first_bounds(free);
    assert!(window.origin.y >= free.origin.y, "{window:?}");
    assert!(window.origin.x >= free.origin.x, "{window:?}");
    assert!(window.bottom() <= free.bottom(), "{window:?}");
    assert!(window.right() <= free.right(), "{window:?}");
    assert!(min_window_size(Some(free.size)).height <= free.size.height);
}

#[test]
fn the_repository_list_splits_present_from_missing() {
    let listed = json!([
        {"id": "a1", "name": "alpha", "path": "C:/alpha", "present": true},
        {"id": "z9", "name": "zzzbot", "path": "C:/zzzbot", "present": false},
        // A backend from before `present` was listed.
        {"id": "b2", "name": "beta", "path": "C:/beta"},
        {"name": "no id"}
    ]);
    let (present, missing) = parse_repos(&listed);
    let names = |repos: &[Repo]| repos.iter().map(|r| r.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&present), ["alpha", "beta"]);
    assert_eq!(names(&missing), ["zzzbot"]);
    assert_eq!(missing[0].id, "z9");
    assert!(present.iter().all(|repo| repo.worktree_of.is_none()));
}

#[test]
fn a_linked_worktree_is_known_as_one() {
    let listed = json!([
        {"id": "a1", "name": "alpha", "path": "C:/alpha", "present": true},
        {"id": "w7", "name": "ui-port", "path": "C:/alpha/.claude/worktrees/ui-port",
         "present": true, "worktree_of": "a1"}
    ]);
    let (present, _) = parse_repos(&listed);
    let worktrees: Vec<(&str, Option<&str>)> = present
        .iter()
        .filter(|repo| repo.worktree_of.is_some())
        .map(|repo| (repo.name.as_str(), repo.worktree_of.as_deref()))
        .collect();
    assert_eq!(worktrees, [("ui-port", Some("a1"))]);
}

#[test]
fn closing_stops_a_local_backend_only_and_not_during_an_update() {
    assert!(stops_backend_on_quit(false, false));
    // One named by CODELORE_URL is not this app's to stop.
    assert!(!stops_backend_on_quit(true, false));
    // An update has stopped it, and may have started the next one.
    assert!(!stops_backend_on_quit(false, true));
}

#[test]
fn the_toolbar_gives_up_labels_before_it_runs_past_its_edge() {
    // A 1600x900 screen at 100%: room for every label, editing too.
    assert_eq!(toolbar_fit(1256.0, false, false), ToolbarFit::Full);
    assert_eq!(toolbar_fit(1256.0, false, true), ToolbarFit::Full);
    // A window about 1000 px wide with the sidebar shown, at 100% and at
    // 125%, where Sync, Review and To explain were cut off.
    assert_eq!(toolbar_fit(712.0, false, false), ToolbarFit::Compact);
    assert_eq!(toolbar_fit(570.0, false, false), ToolbarFit::Compact);
    // The same window without the sidebar: every label left the search
    // field about 90 wide, with no hint, and less while editing.
    assert_eq!(toolbar_fit(992.0, false, false), ToolbarFit::Compact);
    assert_eq!(toolbar_fit(1040.0, false, false), ToolbarFit::Full);
    assert_eq!(toolbar_fit(1040.0, false, true), ToolbarFit::Compact);
    // Editing in that window: Compact, whose Save and Close editor are icons
    // (checked on screen), so the search field keeps what it has unedited.
    assert_eq!(toolbar_fit(992.0, false, true), ToolbarFit::Compact);
    // Narrower still: Graph and Hotspots go too.
    assert_eq!(toolbar_fit(480.0, false, false), ToolbarFit::Tight);
    // The update button needs room of its own.
    assert_eq!(toolbar_fit(1000.0, true, false), ToolbarFit::Compact);
}

#[test]
fn the_search_hint_shortens_with_its_field_and_is_never_cut() {
    assert_eq!(search_hint(400.0), SEARCH_HINT);
    assert_eq!(search_hint(200.0), SEARCH_HINT_SHORT);
    // What the field had beside "Syncing wiki…", where the whole hint, which
    // needs 286 with its paddings, lost the end of its "…".
    assert_eq!(search_hint(280.0), SEARCH_HINT_SHORT);
    assert_eq!(search_hint(290.0), SEARCH_HINT);
    // About what the field had at 125% zoom in a 1536 px window, where
    // the whole hint read "Searcl".
    assert_eq!(search_hint(90.0), "");
}

#[test]
fn the_title_names_the_repository_except_on_home() {
    // "CodeLore", or "CodeLore Dev" in a debug build.
    let app = cl_core::APP_NAME;
    assert_eq!(
        window_title(Some("cl-core"), false),
        format!("{app} — cl-core")
    );
    // Home belongs to no repository, though one stays open behind it.
    assert_eq!(window_title(Some("cl-core"), true), app);
    assert_eq!(window_title(None, false), app);
}

fn repo(id: &str, path: &str) -> Repo {
    Repo {
        id: id.into(),
        name: id.into(),
        path: path.into(),
        worktree_of: None,
    }
}

#[test]
fn open_recent_lists_registered_projects_newest_first_without_the_open_one() {
    let repos = [
        repo("a", r"C:\code\a"),
        repo("b", r"D:\b"),
        repo("c", r"C:\c"),
    ];
    // A folder no longer registered is left out.
    let recent = [r"D:\b", r"C:\gone", r"C:\code\a", r"C:\c"].map(String::from);
    assert_eq!(
        recent_menu_entries(&recent, &repos, Some("a")),
        [
            ("b".to_string(), r"b  (D:)".to_string()),
            ("c".to_string(), r"c  (C:)".to_string()),
        ]
    );
    let ids: Vec<String> = recent_menu_entries(&recent, &repos, None)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    assert_eq!(ids, ["b", "a", "c"]);
    // A project never opened in the app is not recent.
    assert!(recent_menu_entries(&[], &repos, None).is_empty());
}

#[test]
fn a_press_on_a_feature_opens_its_page_and_then_folds_its_folder() {
    use super::features::FeaturePress;
    assert_eq!(FeaturePress::of(false, false, false), FeaturePress::Open);
    assert_eq!(FeaturePress::of(true, false, false), FeaturePress::Toggle);
    // Ctrl asks for the page in a tab of its own, also for the one on show.
    assert_eq!(FeaturePress::of(true, true, false), FeaturePress::Open);
    // While a filter holds every folder open there is none to fold.
    assert_eq!(FeaturePress::of(false, false, true), FeaturePress::Open);
    assert_eq!(FeaturePress::of(true, false, true), FeaturePress::Nothing);
}

#[test]
fn a_page_of_a_feature_that_is_gone_gives_way() {
    use super::features::instead;
    use crate::Page;
    use crate::features::{Feature, View};
    let view = View {
        listed: true,
        features: vec![Feature {
            name: "Git".into(),
            ..Feature::default()
        }],
        ..View::default()
    };
    let (git, fax) = (Page::Feature("Git".into()), Page::Feature("Fax".into()));
    assert!(instead(&git, Some(&view)).is_none());
    assert!(instead(&Page::Features, Some(&view)).is_none());
    assert!(matches!(instead(&fax, Some(&view)), Some(Page::Features)));
    // A backend that knows no features took over.
    assert!(matches!(instead(&git, None), Some(Page::Home)));
    assert!(matches!(instead(&Page::Features, None), Some(Page::Home)));
    assert!(instead(&Page::Graph, None).is_none());
}

#[test]
fn open_recent_lists_as_many_as_the_tray() {
    let repos: Vec<Repo> = (0..12)
        .map(|n| repo(&format!("r{n}"), &format!(r"C:\p\r{n}")))
        .collect();
    let recent: Vec<String> = repos.iter().map(|repo| repo.path.clone()).collect();
    let rows = recent_menu_entries(&recent, &repos, Some("r0"));
    assert_eq!(rows.len(), tray::RECENT_ROWS);
    assert_eq!(rows[0].0, "r1");
}

#[test]
fn the_editor_waits_for_the_note_it_was_asked_on() {
    use super::editing::edit_is_due;
    // An open app shows another note while the one asked for loads.
    assert!(!edit_is_due(Some(7), 7, true));
    assert!(edit_is_due(Some(7), 8, true));
    // The start page, or the page of an error, is no note.
    assert!(!edit_is_due(Some(7), 8, false));
    assert!(!edit_is_due(None, 8, true));
}
