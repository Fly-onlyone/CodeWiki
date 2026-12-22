//! Starting the app when the user signs in to Windows.
//!
//! Windows runs what the values under the user's `Run` key say. The app's
//! value is its program with `--tray`, so that it starts in the tray, with no
//! window on screen. That value is the whole setting: there is no file
//! beside it that could disagree, and whoever removes it by hand (or with
//! `uninstall.ps1`) has turned the setting off.
//!
//! Only an installed copy offers this. A build from the sources would leave
//! behind a value that names a program in `target\`, which the next build
//! replaces or a cleanup deletes.
//!
//! CodeWiki, as CodeLore was called, wrote its value as `CodeWiki`, naming
//! `codewiki-app.exe`. An installation updated from it still has that value
//! until the app moves it ([`migrate`]), and the program under the old name
//! starts this one, so the old value counts as on too.
//!
//! Windows has a second switch, "Startup apps" in its settings and in the
//! Task Manager, which keeps a program from starting without touching this
//! value. The app does not read it: off there, the setting here still says
//! on.

use std::path::Path;

use windows_registry::CURRENT_USER;

/// The key whose values Windows runs at sign-in, under the user's hive.
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// The name of the app's value.
const VALUE: &str = "CodeLore";
/// The program's file name in an installation.
const PROGRAM: &str = "codelore-app.exe";
/// The value and the program of CodeWiki, as CodeLore was called.
const LEGACY_VALUE: &str = "CodeWiki";
const LEGACY_PROGRAM: &str = "codewiki-app.exe";

/// What Windows is to run for the installation in `install`: the program,
/// quoted because the folder may hold a space, started for the tray.
pub fn command(install: &Path) -> String {
    command_of(install, PROGRAM)
}

/// What CodeWiki wrote for the installation in `install`.
fn legacy_command(install: &Path) -> String {
    command_of(install, LEGACY_PROGRAM)
}

fn command_of(install: &Path, program: &str) -> String {
    format!("\"{}\" --tray", install.join(program).display())
}

/// Whether `value`, as read from the `Run` key, starts the installation in
/// `install`. Windows reads paths without regard to case. A value that
/// starts another copy is not this installation's setting.
pub fn matches(value: Option<&str>, install: &Path) -> bool {
    same(value, &command(install))
}

/// [`matches`] for the value CodeWiki wrote: its program under the old name.
pub fn matches_legacy(value: Option<&str>, install: &Path) -> bool {
    same(value, &legacy_command(install))
}

fn same(value: Option<&str>, command: &str) -> bool {
    value.is_some_and(|value| value.trim().eq_ignore_ascii_case(command))
}

/// Whether Windows starts this installation at sign-in, by its value or by
/// CodeWiki's. `None` for a copy that is not installed, which cannot be
/// started this way.
pub fn enabled() -> Option<bool> {
    let install = cl_update::installed_dir()?;
    Some(enabled_in(RUN_KEY, &install))
}

fn enabled_in(key: &str, install: &Path) -> bool {
    matches(read(key, VALUE).as_deref(), install)
        || matches_legacy(read(key, LEGACY_VALUE).as_deref(), install)
}

/// Turn the start at sign-in on or off for this installation. Either way
/// CodeWiki's value goes: on, the app's own takes its place.
pub fn set(on: bool) -> Result<(), String> {
    let install = cl_update::installed_dir()
        .ok_or("Only an installed copy of CodeLore can start with Windows.")?;
    set_in(RUN_KEY, &install, on)
}

fn set_in(key: &str, install: &Path, on: bool) -> Result<(), String> {
    if on {
        write(key, VALUE, &command(install))?;
    } else {
        remove(key, VALUE)?;
    }
    remove(key, LEGACY_VALUE)
}

/// Move CodeWiki's value for the installation in `install` to the app's own
/// under `key`, so that the start at sign-in stays on exactly when it was.
/// The app's value is written before the old one goes: a failure leaves the
/// old one, and the next start tries again. A CodeWiki value that starts
/// another copy is left alone. Returns whether a value was moved.
pub fn migrate(key: &str, install: &Path) -> Result<bool, String> {
    if !matches_legacy(read(key, LEGACY_VALUE).as_deref(), install) {
        return Ok(false);
    }
    write(key, VALUE, &command(install))?;
    remove(key, LEGACY_VALUE)?;
    Ok(true)
}

fn read(key: &str, value: &str) -> Option<String> {
    CURRENT_USER.open(key).ok()?.get_string(value).ok()
}

fn write(key: &str, value: &str, command: &str) -> Result<(), String> {
    CURRENT_USER
        .create(key)
        .and_then(|key| key.set_string(value, command))
        .map_err(|e| format!("Windows did not take the startup setting: {e}"))
}

fn remove(key: &str, value: &str) -> Result<(), String> {
    if read(key, value).is_none() {
        return Ok(());
    }
    CURRENT_USER
        .create(key)
        .and_then(|key| key.remove_value(value))
        .map_err(|e| format!("Windows did not drop the startup setting: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_starts_the_installed_program_for_the_tray() {
        let install = Path::new(r"C:\Users\Software Tester\AppData\Local\Programs\CodeLore");
        assert_eq!(
            command(install),
            r#""C:\Users\Software Tester\AppData\Local\Programs\CodeLore\codelore-app.exe" --tray"#
        );
    }

    #[test]
    fn only_a_value_that_starts_this_installation_counts() {
        let install = Path::new(r"C:\Programs\CodeLore");
        assert!(matches(Some(&command(install)), install));
        // Windows reads paths without regard to case, and a value typed by
        // hand may carry a space at its end.
        assert!(matches(
            Some(r#""c:\programs\codelore\CODELORE-APP.EXE" --tray "#),
            install
        ));
        // Another copy, or the program without the flag, is not it.
        assert!(!matches(
            Some(r#""D:\Other\CodeLore\codelore-app.exe" --tray"#),
            install
        ));
        assert!(!matches(
            Some(r#""C:\Programs\CodeLore\codelore-app.exe""#),
            install
        ));
        assert!(!matches(Some(""), install));
        assert!(!matches(None, install));
        // CodeWiki's program is not the app's value, but CodeWiki's own.
        assert!(!matches(
            Some(r#""C:\Programs\CodeLore\codewiki-app.exe" --tray"#),
            install
        ));
    }

    #[test]
    fn codewikis_value_counts_when_it_starts_this_installation() {
        let install = Path::new(r"C:\Users\Me\AppData\Local\Programs\CodeWiki");
        assert!(matches_legacy(
            Some(r#""C:\Users\Me\AppData\Local\Programs\CodeWiki\codewiki-app.exe" --tray"#),
            install
        ));
        assert!(matches_legacy(
            Some(r#""c:\users\me\appdata\local\programs\codewiki\CODEWIKI-APP.EXE" --tray "#),
            install
        ));
        assert!(!matches_legacy(
            Some(r#""D:\Other\CodeWiki\codewiki-app.exe" --tray"#),
            install
        ));
        assert!(!matches_legacy(Some(&command(install)), install));
        assert!(!matches_legacy(None, install));
    }

    /// A key of the test's own, never the one Windows runs. Each test has
    /// one at the top, so that no test removes another's.
    fn test_key(name: &str) -> String {
        format!(r"Software\CodeLore-test-{name}-{}", std::process::id())
    }

    fn clean_up(key: &str) {
        let _ = CURRENT_USER.remove_tree(key);
    }

    #[test]
    fn the_setting_is_one_value_written_read_and_removed() {
        let key = test_key("autostart");
        assert_eq!(read(&key, VALUE), None);
        // Removing what is not there is no error.
        assert_eq!(remove(&key, VALUE), Ok(()));

        let command = command(Path::new(r"C:\Programs\CodeLore"));
        assert_eq!(write(&key, VALUE, &command), Ok(()));
        assert_eq!(read(&key, VALUE).as_deref(), Some(command.as_str()));

        assert_eq!(remove(&key, VALUE), Ok(()));
        assert_eq!(read(&key, VALUE), None);
        clean_up(&key);
    }

    #[test]
    fn codewikis_value_is_moved_once_and_keeps_the_setting() {
        let key = test_key("autostart-migrate");
        let install = Path::new(r"C:\Programs\CodeWiki");
        // Off in CodeWiki: off in CodeLore.
        assert_eq!(migrate(&key, install), Ok(false));
        assert!(!enabled_in(&key, install));
        assert_eq!(read(&key, VALUE), None);

        // On in CodeWiki: on before the move, and after it.
        write(&key, LEGACY_VALUE, &legacy_command(install)).unwrap();
        assert!(enabled_in(&key, install));
        assert_eq!(migrate(&key, install), Ok(true));
        assert!(enabled_in(&key, install));
        assert_eq!(read(&key, VALUE), Some(command(install)));
        assert_eq!(read(&key, LEGACY_VALUE), None);
        // Once only.
        assert_eq!(migrate(&key, install), Ok(false));

        // Another copy's CodeWiki value is not this installation's.
        let other = r#""D:\Other\codewiki-app.exe" --tray"#;
        write(&key, LEGACY_VALUE, other).unwrap();
        assert_eq!(migrate(&key, install), Ok(false));
        assert_eq!(read(&key, LEGACY_VALUE).as_deref(), Some(other));
        clean_up(&key);
    }

    #[test]
    fn turning_the_setting_off_or_on_drops_codewikis_value() {
        let key = test_key("autostart-set");
        let install = Path::new(r"C:\Programs\CodeWiki");
        write(&key, LEGACY_VALUE, &legacy_command(install)).unwrap();
        assert_eq!(set_in(&key, install, false), Ok(()));
        assert!(!enabled_in(&key, install));
        assert_eq!(read(&key, LEGACY_VALUE), None);

        write(&key, LEGACY_VALUE, &legacy_command(install)).unwrap();
        assert_eq!(set_in(&key, install, true), Ok(()));
        assert_eq!(read(&key, VALUE), Some(command(install)));
        assert_eq!(read(&key, LEGACY_VALUE), None);
        clean_up(&key);
    }
}
