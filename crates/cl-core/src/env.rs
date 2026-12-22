//! Environment variables of CodeLore, read by their suffix.
//!
//! Every variable is `CODELORE_<SUFFIX>`. CodeLore was called CodeWiki, and
//! its users' environments still name `CODEWIKI_<SUFFIX>`, so a variable is
//! read under the new name first and under [`LEGACY_PREFIX`] after it. An
//! empty value counts as unset, under either name.

use std::ffi::OsString;

/// The prefix of CodeLore's environment variables.
pub const PREFIX: &str = "CODELORE_";

/// The prefix CodeLore's variables had when it was called CodeWiki. Read
/// after [`PREFIX`]; a later release removes it.
pub const LEGACY_PREFIX: &str = "CODEWIKI_";

/// Set to `1` by the programs under CodeWiki's names (crate `legacy-names`)
/// for the CodeLore program they start: something that knows only the old
/// names asked, such as a plugin installed before the rename.
pub const LEGACY_ENV: &str = "CODELORE_LEGACY";

/// Whether this process was started under one of CodeWiki's names
/// ([`LEGACY_ENV`] is `1`).
pub fn legacy_launch() -> bool {
    legacy_launch_with(|name| std::env::var(name).ok())
}

/// [`legacy_launch`], with the variable read through `lookup`.
pub fn legacy_launch_with(lookup: impl Fn(&str) -> Option<String>) -> bool {
    lookup(LEGACY_ENV).is_some_and(|value| value.trim() == "1")
}

/// The name of the coding-agent plugin that belongs to a launch: CodeLore's
/// (`codelore`) or, when `legacy` ([`legacy_launch`]), CodeWiki's, whose
/// skills, agents and tools bear its name (`using-codewiki`,
/// `codewiki:note-writer`).
pub fn plugin_name(legacy: bool) -> &'static str {
    if legacy { "codewiki" } else { "codelore" }
}

/// `CODELORE_<suffix>`, else `CODEWIKI_<suffix>`, from this process's
/// environment. A value that is not Unicode counts as unset.
pub fn var(suffix: &str) -> Option<String> {
    var_with(suffix, |name| std::env::var(name).ok())
}

/// [`var`], for a value that need not be Unicode (a path).
pub fn var_os(suffix: &str) -> Option<OsString> {
    var_os_with(suffix, |name| std::env::var_os(name))
}

/// [`var`], with each name read through `lookup`: a test passes its own
/// environment.
pub fn var_with(suffix: &str, lookup: impl Fn(&str) -> Option<String>) -> Option<String> {
    first_set(suffix, lookup, |value: &String| value.is_empty())
}

/// [`var_os`], with each name read through `lookup`.
pub fn var_os_with(suffix: &str, lookup: impl Fn(&str) -> Option<OsString>) -> Option<OsString> {
    first_set(suffix, lookup, |value: &OsString| value.is_empty())
}

/// The variable a table names in full, such as a setting's
/// (`cl_core::settings::Key::env`): a `CODELORE_` name is read as [`var_with`]
/// reads its suffix, with the legacy name after it; any other name
/// (`OPENAI_API_KEY`) is read as it is. Empty counts as unset.
pub fn named_with(name: &str, lookup: impl Fn(&str) -> Option<String>) -> Option<String> {
    match name.strip_prefix(PREFIX) {
        Some(suffix) => var_with(suffix, lookup),
        None => lookup(name).filter(|value| !value.is_empty()),
    }
}

/// The name of the variable that gives a value for the name `name` reads
/// ([`named_with`]): `name` itself, or its legacy name when only that one is
/// set. `None` when neither is. What a page that says where a setting comes
/// from names.
pub fn set_name_with(name: &str, lookup: impl Fn(&str) -> Option<String>) -> Option<String> {
    let set = |name: &str| lookup(name).is_some_and(|value| !value.is_empty());
    if set(name) {
        return Some(name.to_string());
    }
    legacy_name(name).filter(|legacy| set(legacy))
}

/// The legacy name of a `CODELORE_` variable: `CODEWIKI_` and the same
/// suffix. `None` for a name without [`PREFIX`].
pub fn legacy_name(name: &str) -> Option<String> {
    name.strip_prefix(PREFIX)
        .map(|suffix| format!("{LEGACY_PREFIX}{suffix}"))
}

/// Keep every variable of CodeLore's that this process has, under either
/// prefix ([`LEGACY_ENV`] too), from the program `command` starts. A test
/// that starts a CodeLore program calls it first, then sets what it chooses:
/// the program reads both names, so removing only `CODELORE_` ones would let
/// a `CODEWIKI_` one of the machine through.
pub fn remove_own(command: &mut std::process::Command) -> &mut std::process::Command {
    remove_own_of(command, std::env::vars_os().map(|(name, _)| name))
}

/// [`remove_own`], and the folder roots of the program `command` starts set
/// inside `roots` ([`isolate_roots`]). A test that starts one of the
/// workspace's programs calls it: every program renames CodeWiki's folders to
/// CodeLore's when it starts (`paths::move_legacy_folders`), and without
/// roots of its own a test run would move the folders of the machine it runs
/// on.
pub fn remove_own_in<'a>(
    command: &'a mut std::process::Command,
    roots: &std::path::Path,
) -> &'a mut std::process::Command {
    isolate_roots(remove_own(command), roots)
}

/// Point the places the program `command` starts keeps its folders in
/// (`%APPDATA%`, `%LOCALAPPDATA%`, and `XDG_DATA_HOME` beyond Windows) into
/// `roots`. `HOME` and `USERPROFILE` stay as they are: the programs run
/// `git`, which reads them. No folder is made.
pub fn isolate_roots<'a>(
    command: &'a mut std::process::Command,
    roots: &std::path::Path,
) -> &'a mut std::process::Command {
    command
        .env("APPDATA", roots.join("roaming"))
        .env("LOCALAPPDATA", roots.join("local"));
    if cfg!(not(windows)) {
        command.env("XDG_DATA_HOME", roots.join("share"));
    }
    command
}

/// [`remove_own`], for a process whose variables are named `names`.
fn remove_own_of(
    command: &mut std::process::Command,
    names: impl IntoIterator<Item = OsString>,
) -> &mut std::process::Command {
    for name in names {
        let own = name.to_str().is_some_and(|name| {
            [PREFIX, LEGACY_PREFIX]
                .iter()
                .any(|prefix| name.to_ascii_uppercase().starts_with(prefix))
        });
        if own {
            command.env_remove(name);
        }
    }
    command
}

fn first_set<T>(
    suffix: &str,
    lookup: impl Fn(&str) -> Option<T>,
    empty: impl Fn(&T) -> bool,
) -> Option<T> {
    [PREFIX, LEGACY_PREFIX]
        .into_iter()
        .find_map(|prefix| lookup(&format!("{prefix}{suffix}")).filter(|value| !empty(value)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_of<'a>(vars: &'a [(&str, &str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        }
    }

    #[test]
    fn the_new_name_wins_over_the_legacy_one() {
        let both = [("CODELORE_URL", "new"), ("CODEWIKI_URL", "old")];
        assert_eq!(var_with("URL", env_of(&both)).as_deref(), Some("new"));
    }

    #[test]
    fn the_legacy_name_works_alone() {
        let old = [("CODEWIKI_URL", "old")];
        assert_eq!(var_with("URL", env_of(&old)).as_deref(), Some("old"));
        assert_eq!(var_with("TOKEN", env_of(&old)), None);
    }

    #[test]
    fn an_empty_value_counts_as_unset_under_either_name() {
        let empty_new = [("CODELORE_URL", ""), ("CODEWIKI_URL", "old")];
        assert_eq!(var_with("URL", env_of(&empty_new)).as_deref(), Some("old"));
        let both_empty = [("CODELORE_URL", ""), ("CODEWIKI_URL", "")];
        assert_eq!(var_with("URL", env_of(&both_empty)), None);

        let os = |vars: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                vars.iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| OsString::from(value))
            }
        };
        assert_eq!(
            var_os_with(
                "DATA_DIR",
                os(&[("CODELORE_DATA_DIR", ""), ("CODEWIKI_DATA_DIR", "D:\\old")])
            ),
            Some(OsString::from("D:\\old"))
        );
        assert_eq!(
            var_os_with(
                "DATA_DIR",
                os(&[
                    ("CODELORE_DATA_DIR", "D:\\new"),
                    ("CODEWIKI_DATA_DIR", "D:\\old")
                ])
            ),
            Some(OsString::from("D:\\new"))
        );
        assert_eq!(
            var_os_with("DATA_DIR", os(&[("CODELORE_DATA_DIR", "")])),
            None
        );
    }

    #[test]
    fn a_name_in_full_falls_back_only_when_it_is_codelores() {
        let vars = [("CODEWIKI_EMBED", "ollama"), ("OPENAI_API_KEY", "k")];
        assert_eq!(
            named_with("CODELORE_EMBED", env_of(&vars)).as_deref(),
            Some("ollama")
        );
        assert_eq!(
            named_with("OPENAI_API_KEY", env_of(&vars)).as_deref(),
            Some("k")
        );
        assert_eq!(named_with("OPENAI_BASE_URL", env_of(&vars)), None);
        assert_eq!(
            named_with("OPENAI_API_KEY", env_of(&[("OPENAI_API_KEY", "")])),
            None
        );
    }

    #[test]
    fn only_a_1_marks_a_legacy_launch() {
        assert!(legacy_launch_with(env_of(&[("CODELORE_LEGACY", "1")])));
        for value in ["", "0", "yes"] {
            assert!(!legacy_launch_with(env_of(&[("CODELORE_LEGACY", value)])));
        }
        assert!(!legacy_launch_with(env_of(&[])));
        // Not a variable with a legacy name of its own.
        assert!(!legacy_launch_with(env_of(&[("CODEWIKI_LEGACY", "1")])));
    }

    #[test]
    fn the_name_that_set_a_value_is_the_one_that_holds_it() {
        let new = [("CODELORE_EMBED", "a"), ("CODEWIKI_EMBED", "b")];
        assert_eq!(
            set_name_with("CODELORE_EMBED", env_of(&new)).as_deref(),
            Some("CODELORE_EMBED")
        );
        let old = [("CODELORE_EMBED", ""), ("CODEWIKI_EMBED", "b")];
        assert_eq!(
            set_name_with("CODELORE_EMBED", env_of(&old)).as_deref(),
            Some("CODEWIKI_EMBED")
        );
        assert_eq!(set_name_with("CODELORE_EMBED", env_of(&[])), None);
        let key = [("OPENAI_API_KEY", "k")];
        assert_eq!(
            set_name_with("OPENAI_API_KEY", env_of(&key)).as_deref(),
            Some("OPENAI_API_KEY")
        );
        assert_eq!(set_name_with("OPENAI_API_KEY", env_of(&[])), None);
    }

    #[test]
    fn a_started_program_gets_none_of_the_variables_under_either_name() {
        let mut command = std::process::Command::new("codelore");
        let names = [
            "CODELORE_URL",
            "CODEWIKI_TOKEN",
            "codewiki_embed",
            "PATH",
            "CODELORE_LEGACY",
        ];
        remove_own_of(&mut command, names.map(OsString::from));
        let mut removed: Vec<_> = command
            .get_envs()
            .map(|(name, value)| (name.to_string_lossy().into_owned(), value))
            .collect();
        removed.sort();
        assert_eq!(
            removed,
            [
                ("CODELORE_LEGACY".to_string(), None),
                ("CODELORE_URL".to_string(), None),
                ("CODEWIKI_TOKEN".to_string(), None),
                ("codewiki_embed".to_string(), None),
            ]
        );
    }

    #[test]
    fn a_started_program_gets_folder_roots_inside_the_given_folder() {
        let roots = std::path::Path::new("scratch");
        let mut command = std::process::Command::new("codelore");
        remove_own_in(&mut command, roots);
        let set: std::collections::BTreeMap<_, _> = command
            .get_envs()
            .filter_map(|(name, value)| Some((name.to_str()?.to_string(), value?.to_owned())))
            .collect();
        assert_eq!(set["APPDATA"], roots.join("roaming"));
        assert_eq!(set["LOCALAPPDATA"], roots.join("local"));
        assert_eq!(set.contains_key("XDG_DATA_HOME"), cfg!(not(windows)));
        // The programs run git, which reads these.
        assert!(!set.contains_key("HOME") && !set.contains_key("USERPROFILE"));
    }

    #[test]
    fn the_plugin_of_a_launch_is_named_after_the_program_that_started_it() {
        assert_eq!(plugin_name(false), "codelore");
        assert_eq!(plugin_name(true), "codewiki");
    }

    #[test]
    fn the_legacy_name_has_the_same_suffix() {
        assert_eq!(
            legacy_name("CODELORE_EMBED_MODEL").as_deref(),
            Some("CODEWIKI_EMBED_MODEL")
        );
        assert_eq!(legacy_name("OPENAI_API_KEY"), None);
    }

    #[test]
    fn the_constants_of_cl_core_carry_the_prefix() {
        for (suffix, name) in [
            ("DATA_DIR", crate::paths::DATA_DIR_ENV),
            ("LOG_DIR", crate::logs::LOG_DIR_ENV),
            ("LOG", crate::logs::LEVEL_ENV),
        ] {
            assert_eq!(format!("{PREFIX}{suffix}"), name);
        }
    }
}
