//! Programs under CodeLore's old names.
//!
//! CodeLore was called CodeWiki. An installed CodeWiki 0.10 updates itself
//! with its own updater, which knows only the old names: it requires
//! `codewiki.exe`, `codewiki-mcp.exe` and `codewiki-app.exe` in a package,
//! runs `codewiki.exe --version` and wants the release's version back, and
//! after the swap starts `codewiki-app.exe`. Plugins installed for coding
//! agents before the rename start `codewiki` and `codewiki-mcp` from `PATH`.
//!
//! Each program of this crate stands in for one of those names. It starts the
//! CodeLore program of the same role, which sits beside it, with the same
//! arguments, working folder and environment, plus [`LEGACY_ENV`], which
//! tells CodeLore that something of the old name asked (the hooks then name
//! the old plugin's tools). The app is started without it ([`start`]): it
//! runs for weeks and starts the backend and other programs, none of which
//! an old plugin asked for. Only `codewiki --version` is answered without
//! starting anything, since an update checks it before CodeLore's own
//! programs are in place.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Set to `1` for every program started under an old name.
pub const LEGACY_ENV: &str = "CODELORE_LEGACY";

/// What `codewiki --version` prints: the program's name and the workspace's
/// version, as clap prints it. CodeWiki 0.10's updater takes the second word
/// of this line as the version and requires it to equal the release's tag.
pub fn version_line() -> String {
    format!("codewiki {}", env!("CARGO_PKG_VERSION"))
}

/// Whether `args` (without the program's own name) ask for the version alone.
pub fn asks_version(args: &[OsString]) -> bool {
    matches!(args, [one] if one == "--version" || one == "-V")
}

/// The program `target` (a name without `.exe`) in the folder of `exe`, if
/// it is there.
pub fn beside(exe: &Path, target: &str) -> Option<PathBuf> {
    let path = exe
        .parent()?
        .join(format!("{target}{}", std::env::consts::EXE_SUFFIX));
    path.is_file().then_some(path)
}

/// The command that starts `target` with `args`, in this process's working
/// folder and environment, plus [`LEGACY_ENV`].
pub fn command(target: &Path, args: &[OsString]) -> Command {
    let mut command = Command::new(target);
    command.args(args).env(LEGACY_ENV, "1");
    command
}

/// The program `target` beside this one. When it is missing, says so in one
/// line on stderr and gives the exit status 1.
fn find(target: &str) -> Result<PathBuf, i32> {
    let exe = std::env::current_exe().map_err(|e| {
        eprintln!("this program could not find its own file: {e}");
        1
    })?;
    beside(&exe, target).ok_or_else(|| {
        let folder = exe.parent().unwrap_or(&exe);
        eprintln!(
            "{target}{} is not in {}; install CodeLore again",
            std::env::consts::EXE_SUFFIX,
            folder.display()
        );
        1
    })
}

/// Run `target` with `args` on this program's stdin, stdout and stderr, wait
/// for it, and give its exit status. Nothing is written of this program's
/// own but the one line of a failure, on stderr: an MCP server's stdout
/// carries its protocol.
pub fn run(target: &Path, args: &[OsString]) -> i32 {
    match command(target, args).status() {
        // A program ended by a signal has no code; not on Windows.
        Ok(status) => status.code().unwrap_or(1),
        Err(e) => {
            eprintln!("could not start {}: {e}", target.display());
            1
        }
    }
}

/// [`run`] the program `target` that sits beside this one.
pub fn forward(target: &str, args: &[OsString]) -> i32 {
    match find(target) {
        Ok(path) => run(&path, args),
        Err(status) => status,
    }
}

/// The command that starts the desktop app `target` with `args`, in this
/// process's working folder and environment, without [`LEGACY_ENV`]: CodeWiki
/// 0.10's updater starts the app, and nothing of the old plugin is behind it.
/// The mark is removed, should this process have it.
pub fn app_command(target: &Path, args: &[OsString]) -> Command {
    let mut command = Command::new(target);
    command.args(args).env_remove(LEGACY_ENV);
    command
}

/// Start the desktop app `target` beside this one with `args` and leave it
/// running ([`app_command`]): status 0 once it started. It runs at normal
/// priority, named, whatever this program's priority.
pub fn start(target: &str, args: &[OsString]) -> i32 {
    let path = match find(target) {
        Ok(path) => path,
        Err(status) => return status,
    };
    let mut command = app_command(&path, args);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const NORMAL_PRIORITY_CLASS: u32 = 0x0000_0020;
        command.creation_flags(NORMAL_PRIORITY_CLASS);
    }
    match command.spawn() {
        Ok(_) => 0,
        Err(e) => {
            eprintln!("could not start {}: {e}", path.display());
            1
        }
    }
}

/// The arguments this program was given, without its own name.
pub fn args() -> Vec<OsString> {
    std::env::args_os().skip(1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    #[test]
    fn only_a_lone_version_flag_asks_for_the_version() {
        assert!(asks_version(&os(&["--version"])));
        assert!(asks_version(&os(&["-V"])));
        assert!(!asks_version(&os(&[])));
        assert!(!asks_version(&os(&["serve", "--version"])));
        assert!(!asks_version(&os(&["--version", "x"])));
        assert!(!asks_version(&os(&["-v"])));
    }

    #[test]
    fn the_version_line_is_the_name_and_the_workspace_version() {
        assert_eq!(
            version_line(),
            format!("codewiki {}", env!("CARGO_PKG_VERSION"))
        );
    }

    #[test]
    fn the_target_is_the_program_of_that_name_in_the_same_folder() {
        let dir = tempfile::tempdir().unwrap();
        let shim = dir.path().join("codewiki.exe");
        let exe = std::env::consts::EXE_SUFFIX;
        assert_eq!(beside(&shim, "codelore"), None);
        std::fs::write(dir.path().join(format!("codelore{exe}")), "").unwrap();
        assert_eq!(
            beside(&shim, "codelore"),
            Some(dir.path().join(format!("codelore{exe}")))
        );
        // A folder of that name is no program.
        std::fs::create_dir(dir.path().join(format!("codelore-mcp{exe}"))).unwrap();
        assert_eq!(beside(&shim, "codelore-mcp"), None);
    }

    #[test]
    fn the_command_keeps_the_arguments_folder_and_environment_and_adds_the_mark() {
        let args = os(&["serve", "--port", "7777", "a b", "\"quoted\""]);
        let command = command(Path::new(r"C:\Programs\CodeLore\codelore.exe"), &args);
        assert_eq!(command.get_args().collect::<Vec<_>>(), args);
        // Not set: the child works where this program was started.
        assert_eq!(command.get_current_dir(), None);
        // Only the mark is added; the rest of the environment is inherited.
        let envs: Vec<_> = command.get_envs().collect();
        assert_eq!(
            envs,
            [(
                std::ffi::OsStr::new(LEGACY_ENV),
                Some(std::ffi::OsStr::new("1"))
            )]
        );
    }

    #[test]
    fn the_app_is_started_without_the_mark() {
        let args = os(&["--tray"]);
        let command = app_command(Path::new(r"C:\Programs\CodeLore\codelore-app.exe"), &args);
        assert_eq!(command.get_args().collect::<Vec<_>>(), args);
        let envs: Vec<_> = command.get_envs().collect();
        assert_eq!(envs, [(std::ffi::OsStr::new(LEGACY_ENV), None)]);
    }

    #[cfg(windows)]
    #[test]
    fn run_gives_the_exit_status_of_the_program() {
        let cmd = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\cmd.exe");
        assert_eq!(run(&cmd, &os(&["/d", "/c", "exit", "7"])), 7);
        assert_eq!(run(&cmd, &os(&["/d", "/c", "exit", "0"])), 0);
        // The mark reaches the program: `exit 17`.
        assert_eq!(
            run(&cmd, &os(&["/d", "/c", "exit", "%CODELORE_LEGACY%7"])),
            17
        );
        assert_eq!(run(Path::new(r"Z:\no\such\program.exe"), &[]), 1);
    }
}
