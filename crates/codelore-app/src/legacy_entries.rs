//! The Windows entries a CodeWiki installation left under its old name.
//!
//! CodeLore was called CodeWiki. An installation of CodeWiki 0.10 updates
//! itself to CodeLore with its own updater, which only swaps the files: the
//! entries its install script and setup program made keep CodeWiki's name.
//! The app moves them at its start, once it runs from an installation:
//!
//! - the `Run` value `CodeWiki` becomes `CodeLore` (`autostart::migrate`),
//!   so that the start at sign-in stays on exactly when it was;
//! - the notification identity `CodeWiki.App` (`CodeWiki.App.Dev` of a
//!   development build) goes when its icon is a file of CodeWiki's data
//!   folder; `identity.rs` registers `CodeLore.App` before the first
//!   notification;
//! - the Start Menu shortcut `CodeWiki.lnk` becomes `CodeLore.lnk`, starting
//!   `codelore-app.exe` in the same folder (CodeWiki's install script set
//!   no AppUserModelID on it, so there is none to keep);
//! - the setup program's entry in Settings > Apps shows CodeLore's name, icon
//!   and publisher.
//!
//! Each step writes the new entry before it removes the old one, so a failure
//! leaves the old entry, and the next start tries again. A step finds nothing
//! to do once it is done. An entry of another copy is left alone: a value or
//! shortcut that starts a program elsewhere, or an Apps entry installed
//! elsewhere.

use std::path::{Path, PathBuf};

use windows_registry::CURRENT_USER;

use crate::win32::{self, Shortcut};

/// The key whose values Windows runs at sign-in.
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// CodeWiki's notification identity; a development build had its own.
const LEGACY_IDENTITY: &str = if cw_core::DEV_BUILD {
    r"Software\Classes\AppUserModelId\CodeWiki.App.Dev"
} else {
    r"Software\Classes\AppUserModelId\CodeWiki.App"
};
/// The shortcuts, in the user's Start Menu folder.
const LEGACY_SHORTCUT: &str = "CodeWiki.lnk";
const SHORTCUT: &str = "CodeLore.lnk";
/// The description `install.ps1` gives the shortcut.
const SHORTCUT_DESCRIPTION: &str = "CodeLore desktop app";
/// The programs CodeWiki's entries and CodeLore's start.
const LEGACY_PROGRAM: &str = "codewiki-app.exe";
const PROGRAM: &str = "codelore-app.exe";
/// The name the setup program gives the Apps entry (`UninstallDisplayName`).
const APPS_NAME: &str = "CodeLore";
/// The publisher the setup program gives the Apps entry (`AppPublisher`).
const APPS_PUBLISHER: &str = "CodeLore";

/// Where the entries are: Windows' own places, or a test's.
struct Places {
    run_key: String,
    legacy_identity: String,
    /// CodeWiki's data folder, where its identity's icon file is.
    legacy_data_dir: PathBuf,
    apps_entry: String,
    /// The user's Start Menu programs folder; `None` without `APPDATA`.
    start_menu: Option<PathBuf>,
}

impl Places {
    fn windows() -> Self {
        Self {
            run_key: RUN_KEY.into(),
            legacy_identity: LEGACY_IDENTITY.into(),
            legacy_data_dir: cw_core::paths::legacy_data_dir(),
            apps_entry: cw_update::APPS_ENTRY.into(),
            start_menu: std::env::var_os("APPDATA")
                .map(|dir| PathBuf::from(dir).join(r"Microsoft\Windows\Start Menu\Programs")),
        }
    }
}

/// Move CodeWiki's entries of the installation in `install`, which this app
/// runs from. Blocks: the shell's calls may take a moment. Call it once the
/// recovery of a cut-short update is over (`cw_update::recover_and_clean`):
/// undoing CodeWiki 0.10's swap puts `codelore-app.exe` back in the stage
/// folder, and entries moved to it then would start nothing while CodeWiki's
/// are gone. Nothing is moved unless [`program_in_place`].
pub fn migrate_installed(install: &Path) {
    if !program_in_place(install) {
        log::info!(
            "CodeWiki's entries stay: {PROGRAM} is not in {}",
            install.display()
        );
        return;
    }
    for outcome in migrate(install, &Places::windows()) {
        match outcome {
            Ok(done) => log::info!("CodeWiki's entries: {done}"),
            Err(e) => log::warn!("CodeWiki's entries: {e}; the next start tries again"),
        }
    }
}

/// Whether `codelore-app.exe`, which the moved entries start, is in
/// `install`.
fn program_in_place(install: &Path) -> bool {
    install.join(PROGRAM).is_file()
}

/// Move every entry in `places` for the installation in `install`. Returns
/// what was done and what failed, one line each; nothing when there was
/// nothing to do.
fn migrate(install: &Path, places: &Places) -> Vec<Result<String, String>> {
    let mut outcomes = Vec::new();
    match crate::autostart::migrate(&places.run_key, install) {
        Ok(true) => outcomes.push(Ok("the start at sign-in is now CodeLore's".into())),
        Ok(false) => {}
        Err(e) => outcomes.push(Err(e)),
    }
    if let Ok(identity) = CURRENT_USER.open(&places.legacy_identity) {
        let icon = identity.get_string("IconUri").ok();
        drop(identity);
        if icon_in_folder(icon.as_deref(), &places.legacy_data_dir) {
            outcomes.push(
                CURRENT_USER
                    .remove_tree(&places.legacy_identity)
                    .map(|()| "removed CodeWiki's notification identity".into())
                    .map_err(|e| format!("could not remove CodeWiki's identity: {e}")),
            );
        }
    }
    if let Some(menu) = &places.start_menu
        && let Some(outcome) = move_shortcut(install, menu)
    {
        outcomes.push(outcome);
    }
    if let Some(outcome) = rename_apps_entry(install, &places.apps_entry) {
        outcomes.push(outcome);
    }
    outcomes
}

/// Whether the identity's `IconUri`, as the registry holds it (not
/// expanded), names a file directly inside `dir`, CodeWiki's data folder,
/// which is how CodeWiki 0.10 wrote it. Another copy's names another folder;
/// without a value there is no telling. Case does not matter.
fn icon_in_folder(icon: Option<&str>, dir: &Path) -> bool {
    let fold = |text: &str| {
        text.trim_end_matches(['/', '\\'])
            .replace('/', "\\")
            .to_lowercase()
    };
    icon.and_then(|icon| {
        Path::new(icon)
            .parent()
            .map(|parent| fold(&parent.to_string_lossy()))
    })
    .is_some_and(|parent| parent == fold(&dir.to_string_lossy()))
}

/// Whether `path` is `program` in `install`. Windows reads paths without
/// regard to case.
fn is_program(path: &Path, install: &Path, program: &str) -> bool {
    path.to_string_lossy()
        .eq_ignore_ascii_case(&install.join(program).to_string_lossy())
}

/// What to do with CodeWiki's shortcut, `old`, when CodeLore's is there
/// (`new_exists`) or not.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ShortcutMove {
    /// Write this shortcut under CodeLore's name, then remove CodeWiki's.
    Write(Shortcut),
    /// CodeLore's is there already: remove CodeWiki's.
    RemoveOld,
}

/// The move for CodeWiki's shortcut `old` of the installation in `install`;
/// `None` for one that starts another copy. The new one starts CodeLore's
/// app with the old one's arguments and in its folder, the installation when
/// it named none.
fn shortcut_move(install: &Path, old: &Shortcut, new_exists: bool) -> Option<ShortcutMove> {
    if !is_program(&old.target, install, LEGACY_PROGRAM) {
        return None;
    }
    if new_exists {
        return Some(ShortcutMove::RemoveOld);
    }
    let working_dir = if old.working_dir.as_os_str().is_empty() {
        install.to_path_buf()
    } else {
        old.working_dir.clone()
    };
    Some(ShortcutMove::Write(Shortcut {
        target: install.join(PROGRAM),
        arguments: old.arguments.clone(),
        working_dir,
        description: SHORTCUT_DESCRIPTION.into(),
    }))
}

/// Move CodeWiki's shortcut in `menu` to CodeLore's name; `None` when there
/// is nothing to move.
fn move_shortcut(install: &Path, menu: &Path) -> Option<Result<String, String>> {
    let old_path = menu.join(LEGACY_SHORTCUT);
    if !old_path.is_file() {
        return None;
    }
    let old = match win32::read_shortcut(&old_path) {
        Ok(old) => old,
        Err(e) => return Some(Err(e)),
    };
    let new_path = menu.join(SHORTCUT);
    let step = shortcut_move(install, &old, new_path.exists())?;
    let done = match step {
        ShortcutMove::Write(new) => win32::write_shortcut(&new_path, &new)
            .map(|()| format!("the Start Menu shortcut is now {SHORTCUT}")),
        ShortcutMove::RemoveOld => Ok(format!("{SHORTCUT} was there already")),
    };
    Some(done.and_then(|done| {
        std::fs::remove_file(&old_path)
            .map(|()| format!("{done}; removed {LEGACY_SHORTCUT}"))
            .map_err(|e| format!("could not remove {}: {e}", old_path.display()))
    }))
}

/// The values the Apps entry needs for the installation in `install`, of
/// those it does not hold: `name` and `icon` are what it holds. Nothing
/// unless the entry says it was installed elsewhere or says nothing
/// (`location`, Inno Setup's `InstallLocation`, which it always writes and
/// which ends in a backslash).
fn apps_values(
    install: &Path,
    location: Option<&str>,
    name: Option<&str>,
    icon: Option<&str>,
    publisher: Option<&str>,
) -> Vec<(&'static str, String)> {
    let installed_here = location.is_some_and(|location| {
        Path::new(location.trim_end_matches(['\\', '/']))
            .to_string_lossy()
            .eq_ignore_ascii_case(&install.to_string_lossy())
    });
    if !installed_here {
        return Vec::new();
    }
    let icon_wanted = install.join(PROGRAM).display().to_string();
    let mut values = Vec::new();
    if name != Some(APPS_NAME) {
        values.push(("DisplayName", APPS_NAME.to_string()));
    }
    if icon != Some(icon_wanted.as_str()) {
        values.push(("DisplayIcon", icon_wanted));
    }
    if publisher != Some(APPS_PUBLISHER) {
        values.push(("Publisher", APPS_PUBLISHER.to_string()));
    }
    values
}

/// Give the setup program's Apps entry `key` CodeLore's name, icon and publisher. The
/// key is opened, never made: an installation by `install.cmd` has none.
fn rename_apps_entry(install: &Path, key: &str) -> Option<Result<String, String>> {
    let entry = CURRENT_USER.options().read().write().open(key).ok()?;
    let read = |name: &str| entry.get_string(name).ok();
    let values = apps_values(
        install,
        read("InstallLocation").as_deref(),
        read("DisplayName").as_deref(),
        read("DisplayIcon").as_deref(),
        read("Publisher").as_deref(),
    );
    if values.is_empty() {
        return None;
    }
    for (name, value) in &values {
        if let Err(e) = entry.set_string(name, value) {
            return Some(Err(format!(
                "could not write {name} into Settings > Apps: {e}"
            )));
        }
    }
    Some(Ok("Settings > Apps shows CodeLore".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const INSTALL: &str = r"C:\Users\Me\AppData\Local\Programs\CodeWiki";
    const LEGACY_DATA: &str = r"C:\Users\Me\AppData\Local\CodeWiki";

    fn old_shortcut(target: &str, working_dir: &str) -> Shortcut {
        Shortcut {
            target: target.into(),
            arguments: String::new(),
            working_dir: working_dir.into(),
            description: "CodeWiki desktop app".into(),
        }
    }

    #[test]
    fn codewikis_shortcut_becomes_codelores_in_the_same_folder() {
        let install = Path::new(INSTALL);
        let old = old_shortcut(&format!(r"{INSTALL}\codewiki-app.exe"), INSTALL);
        assert_eq!(
            shortcut_move(install, &old, false),
            Some(ShortcutMove::Write(Shortcut {
                target: install.join("codelore-app.exe"),
                arguments: String::new(),
                working_dir: install.to_path_buf(),
                description: "CodeLore desktop app".into(),
            }))
        );
        // Case does not matter to Windows; CodeLore's there already does.
        let shouting = old_shortcut(&format!(r"{}\CODEWIKI-APP.EXE", INSTALL.to_lowercase()), "");
        assert_eq!(
            shortcut_move(install, &shouting, true),
            Some(ShortcutMove::RemoveOld)
        );
        // No folder named: the installation's.
        let Some(ShortcutMove::Write(new)) = shortcut_move(install, &shouting, false) else {
            panic!("expected a new shortcut");
        };
        assert_eq!(new.working_dir, install);
        // Another copy's shortcut is not this installation's.
        let other = old_shortcut(r"D:\Other\codewiki-app.exe", r"D:\Other");
        assert_eq!(shortcut_move(install, &other, false), None);
    }

    #[test]
    fn the_apps_entry_gets_codelores_name_icon_and_publisher_once() {
        let install = Path::new(INSTALL);
        let icon = format!(r"{INSTALL}\codelore-app.exe");
        let old_icon = format!(r"{INSTALL}\codewiki-app.exe");
        let location = format!(r"{INSTALL}\");
        let entry = |location: Option<&str>, publisher: Option<&str>| {
            apps_values(
                install,
                location,
                Some("CodeWiki"),
                Some(&old_icon),
                publisher,
            )
        };
        assert_eq!(
            entry(Some(&location), Some("CodeWiki")),
            [
                ("DisplayName", "CodeLore".to_string()),
                ("DisplayIcon", icon.clone()),
                ("Publisher", "CodeLore".to_string())
            ]
        );
        assert!(apps_values(install, None, Some("CodeWiki"), None, None).is_empty());
        assert!(
            apps_values(
                install,
                Some(&location),
                Some("CodeLore"),
                Some(&icon),
                Some("CodeLore")
            )
            .is_empty()
        );
        // Installed elsewhere: not this installation's entry, publisher included.
        assert!(entry(Some(r"D:\Other\"), Some("CodeWiki")).is_empty());
    }

    /// Places under a test key of their own and a temporary folder, never
    /// Windows' own.
    fn test_places(name: &str, menu: &Path) -> (String, Places) {
        let root = format!(r"Software\CodeLore-test-{name}-{}", std::process::id());
        let places = Places {
            run_key: format!(r"{root}\Run"),
            legacy_identity: format!(r"{root}\AppUserModelId\CodeWiki.App"),
            legacy_data_dir: PathBuf::from(LEGACY_DATA),
            apps_entry: format!(r"{root}\Uninstall\app_is1"),
            start_menu: Some(menu.to_path_buf()),
        };
        (root, places)
    }

    #[test]
    fn every_entry_is_moved_once_and_another_copys_are_left() {
        let menu = std::env::temp_dir().join(format!("codelore-legacy-{}", std::process::id()));
        std::fs::create_dir_all(&menu).unwrap();
        let (root, places) = test_places("legacy-entries", &menu);
        let install = Path::new(INSTALL);
        // What CodeWiki 0.10's install script and setup program made.
        CURRENT_USER
            .create(&places.run_key)
            .unwrap()
            .set_string(
                "CodeWiki",
                format!("\"{INSTALL}\\codewiki-app.exe\" --tray"),
            )
            .unwrap();
        CURRENT_USER
            .create(&places.legacy_identity)
            .unwrap()
            .set_expand_string("IconUri", format!(r"{LEGACY_DATA}\notification-icon.png"))
            .unwrap();
        let apps = CURRENT_USER.create(&places.apps_entry).unwrap();
        apps.set_string("DisplayName", "CodeWiki").unwrap();
        apps.set_string("Publisher", "CodeWiki").unwrap();
        apps.set_string("InstallLocation", format!(r"{INSTALL}\"))
            .unwrap();
        apps.set_string("DisplayVersion", "0.11.0").unwrap();
        drop(apps);
        let old = old_shortcut(&format!(r"{INSTALL}\codewiki-app.exe"), INSTALL);
        win32::write_shortcut(&menu.join(LEGACY_SHORTCUT), &old).unwrap();

        let first = migrate(install, &places);
        let second = migrate(install, &places);

        let run = CURRENT_USER.open(&places.run_key).unwrap();
        let run_values = (
            run.get_string("CodeLore").ok(),
            run.get_string("CodeWiki").ok(),
        );
        let identity_gone = CURRENT_USER.open(&places.legacy_identity).is_err();
        let apps = CURRENT_USER.open(&places.apps_entry).unwrap();
        let apps_values = (
            apps.get_string("DisplayName").ok(),
            apps.get_string("DisplayIcon").ok(),
            apps.get_string("Publisher").ok(),
            apps.get_string("DisplayVersion").ok(),
        );
        let new_shortcut = win32::read_shortcut(&menu.join(SHORTCUT));
        let old_left = menu.join(LEGACY_SHORTCUT).exists();

        // Another copy's shortcut stays.
        let other = old_shortcut(r"D:\Other\codewiki-app.exe", r"D:\Other");
        win32::write_shortcut(&menu.join(LEGACY_SHORTCUT), &other).unwrap();
        let third = migrate(install, &places);
        let other_left = menu.join(LEGACY_SHORTCUT).exists();

        drop((run, apps));
        let _ = CURRENT_USER.remove_tree(&root);
        let _ = std::fs::remove_dir_all(&menu);

        assert_eq!(first.len(), 4, "{first:?}");
        assert!(first.iter().all(Result::is_ok), "{first:?}");
        assert!(second.is_empty(), "{second:?}");
        assert_eq!(
            run_values,
            (
                Some(format!("\"{INSTALL}\\codelore-app.exe\" --tray")),
                None
            )
        );
        assert!(identity_gone);
        assert_eq!(
            apps_values,
            (
                Some("CodeLore".into()),
                Some(format!(r"{INSTALL}\codelore-app.exe")),
                Some("CodeLore".into()),
                Some("0.11.0".into())
            )
        );
        let new_shortcut = new_shortcut.unwrap();
        assert_eq!(new_shortcut.target, install.join("codelore-app.exe"));
        assert_eq!(new_shortcut.working_dir, install);
        assert!(!old_left);
        assert!(third.is_empty(), "{third:?}");
        assert!(other_left);
    }

    #[test]
    fn an_identity_of_another_copy_is_kept() {
        let menu = std::env::temp_dir().join("codelore-legacy-identity-unused");
        let cases: [(&str, Option<String>, bool); 4] = [
            (
                "identity-own",
                Some(format!(
                    r"{}\NOTIFICATION-ICON.PNG",
                    LEGACY_DATA.to_uppercase()
                )),
                true,
            ),
            (
                "identity-elsewhere",
                Some(r"D:\Other\CodeWiki\notification-icon.png".into()),
                false,
            ),
            (
                "identity-nested",
                Some(format!(r"{LEGACY_DATA}\sub\notification-icon.png")),
                false,
            ),
            ("identity-no-icon", None, false),
        ];
        for (name, icon, removed) in cases {
            let (root, places) = test_places(name, &menu);
            let key = CURRENT_USER.create(&places.legacy_identity).unwrap();
            key.set_string("DisplayName", "CodeWiki").unwrap();
            if let Some(icon) = &icon {
                key.set_expand_string("IconUri", icon).unwrap();
            }
            drop(key);
            let outcomes = migrate(Path::new(INSTALL), &places);
            let gone = CURRENT_USER.open(&places.legacy_identity).is_err();
            let _ = CURRENT_USER.remove_tree(&root);
            assert_eq!(gone, removed, "{name}: {icon:?}");
            assert_eq!(outcomes.len(), usize::from(removed), "{name}: {outcomes:?}");
        }
    }

    #[test]
    fn an_apps_entry_without_install_location_is_left() {
        let menu = std::env::temp_dir().join("codelore-legacy-apps-unused");
        let (root, places) = test_places("apps-no-location", &menu);
        let apps = CURRENT_USER.create(&places.apps_entry).unwrap();
        apps.set_string("DisplayName", "CodeWiki").unwrap();
        drop(apps);
        let outcomes = migrate(Path::new(INSTALL), &places);
        let name = CURRENT_USER
            .open(&places.apps_entry)
            .unwrap()
            .get_string("DisplayName")
            .ok();
        let _ = CURRENT_USER.remove_tree(&root);
        assert!(outcomes.is_empty(), "{outcomes:?}");
        assert_eq!(name.as_deref(), Some("CodeWiki"));
    }

    #[test]
    fn the_entries_move_only_while_codelores_app_is_in_place() {
        let install =
            std::env::temp_dir().join(format!("codelore-in-place-{}", std::process::id()));
        std::fs::create_dir_all(&install).unwrap();
        let empty = program_in_place(&install);
        // The undone swap left only CodeWiki's app.
        std::fs::write(install.join(LEGACY_PROGRAM), "").unwrap();
        let legacy_only = program_in_place(&install);
        std::fs::write(install.join(PROGRAM), "").unwrap();
        let both = program_in_place(&install);
        let _ = std::fs::remove_dir_all(&install);
        assert!(!empty);
        assert!(!legacy_only);
        assert!(both);
    }

    #[test]
    fn nothing_to_move_is_nothing_done() {
        let menu =
            std::env::temp_dir().join(format!("codelore-legacy-none-{}", std::process::id()));
        let (root, places) = test_places("legacy-none", &menu);
        let outcomes = migrate(Path::new(INSTALL), &places);
        let _ = CURRENT_USER.remove_tree(&root);
        assert!(outcomes.is_empty(), "{outcomes:?}");
        // Opened, never made.
        assert!(CURRENT_USER.open(&places.apps_entry).is_err());
    }
}
