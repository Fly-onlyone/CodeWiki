//! The programs under the old names as an update and an agent start them.
//! Where one needs a CodeLore program beside it, a copy of `cmd.exe` takes
//! that name: it ends at once with the status it is told to.

#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const SHIM: &str = env!("CARGO_BIN_EXE_codewiki");
const MCP_SHIM: &str = env!("CARGO_BIN_EXE_codewiki-mcp");
const APP_SHIM: &str = env!("CARGO_BIN_EXE_codewiki-app");

/// A folder with a copy of `shim` under `name`, and, when `target` is given,
/// a copy of `cmd.exe` under that name beside it.
fn folder(shim: &str, name: &str, target: Option<&str>) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let copy = dir.path().join(name);
    std::fs::copy(shim, &copy).unwrap();
    if let Some(target) = target {
        let cmd = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\cmd.exe");
        std::fs::copy(cmd, dir.path().join(target)).unwrap();
    }
    (dir, copy)
}

fn run(program: &Path, args: &[&str]) -> Output {
    Command::new(program)
        .args(args)
        .env_remove("CODELORE_LEGACY")
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn the_version_is_the_line_the_old_updater_reads_and_nothing_runs() {
    // Alone in a folder: no `codelore.exe` to start.
    let (_dir, shim) = folder(SHIM, "codewiki.exe", None);
    for flag in ["--version", "-V"] {
        let output = run(&shim, &[flag]);
        assert!(output.status.success(), "{flag}");
        assert_eq!(
            text(&output.stdout),
            format!("codewiki {}\n", env!("CARGO_PKG_VERSION"))
        );
        assert_eq!(text(&output.stderr), "");
    }
    // The updater's own parse: the second word, as a version, equal to the
    // workspace's, which a release's tag equals.
    assert_eq!(
        cw_update::program_version(&shim).unwrap(),
        semver::Version::parse(env!("CARGO_PKG_VERSION")).unwrap()
    );
}

#[test]
fn a_missing_program_is_one_line_on_stderr_and_status_1() {
    for (shim, name, target) in [
        (SHIM, "codewiki.exe", "codelore.exe"),
        (MCP_SHIM, "codewiki-mcp.exe", "codelore-mcp.exe"),
        (APP_SHIM, "codewiki-app.exe", "codelore-app.exe"),
    ] {
        let (_dir, copy) = folder(shim, name, None);
        let output = run(&copy, &["serve"]);
        assert_eq!(output.status.code(), Some(1), "{name}");
        assert_eq!(text(&output.stdout), "", "{name}");
        let stderr = text(&output.stderr);
        // The app has no console: what it writes is lost, and that is fine.
        if name != "codewiki-app.exe" {
            assert_eq!(stderr.lines().count(), 1, "{name}: {stderr}");
            assert!(stderr.starts_with(target), "{name}: {stderr}");
        }
    }
}

#[test]
fn the_arguments_go_through_and_the_exit_status_comes_back() {
    let (_dir, shim) = folder(SHIM, "codewiki.exe", Some("codelore.exe"));
    assert_eq!(
        run(&shim, &["/d", "/c", "exit", "7"]).status.code(),
        Some(7)
    );
    assert_eq!(
        run(&shim, &["/d", "/c", "exit", "0"]).status.code(),
        Some(0)
    );
    // `CODELORE_LEGACY` is 1 in the program's environment: `exit 17`.
    assert_eq!(
        run(&shim, &["/d", "/c", "exit", "%CODELORE_LEGACY%7"])
            .status
            .code(),
        Some(17)
    );
}

#[test]
fn the_program_works_in_the_folder_the_shim_was_started_in() {
    let (dir, shim) = folder(SHIM, "codewiki.exe", Some("codelore.exe"));
    let work = dir.path().join("work");
    std::fs::create_dir(&work).unwrap();
    let output = Command::new(&shim)
        .args(["/d", "/c", "cd"])
        .current_dir(&work)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success());
    let printed = PathBuf::from(text(&output.stdout).trim());
    assert_eq!(
        std::fs::canonicalize(printed).unwrap(),
        std::fs::canonicalize(&work).unwrap()
    );
}

#[test]
fn the_mcp_bridge_passes_stdio_through_untouched() {
    use std::io::Write;
    let (_dir, shim) = folder(MCP_SHIM, "codewiki-mcp.exe", Some("codelore-mcp.exe"));
    // `sort` reads stdin to its end and writes it back sorted.
    let mut child = Command::new(&shim)
        .args(["/d", "/c", "sort"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"{\"id\":2}\r\n{\"id\":1}\r\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert_eq!(text(&output.stdout), "{\"id\":1}\r\n{\"id\":2}\r\n");
    assert_eq!(text(&output.stderr), "");
}
