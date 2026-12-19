//! `codelore serve` holds the lock of its data directory: a second one for
//! the same directory exits at once with its own status, and one started
//! after the holder ended, a crashed one too, goes on.
//!
//! No backend is left running: the holder is this test program started
//! again ([`hold_the_lock`]), and the `serve` that gets past the lock is
//! given a port the test holds, so it stops at the bind.

use std::net::TcpListener;
use std::path::Path;
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

/// The folders the programs of a test keep their data in, in place of the
/// machine's: a program renames CodeWiki's folders when it starts.
const ROOTS: &str = concat!(
    env!("CARGO_TARGET_TMPDIR"),
    "/roots/",
    env!("CARGO_CRATE_NAME")
);

const HOLD_DIR: &str = "CODELORE_TEST_HOLD_LOCK_DIR";
const READY: &str = "holder-ready";

/// Run `codelore serve` on `data`, listening on `port`, and wait for it to
/// end.
fn serve(data: &Path, port: u16) -> Output {
    // None of the machine's variables of CodeLore's, under either name.
    let mut serve = cw_core::env::remove_own_in(
        &mut Command::new(env!("CARGO_BIN_EXE_codelore")),
        Path::new(ROOTS),
    )
    .args(["serve", "--port", &port.to_string()])
    .env("CODELORE_DATA_DIR", data)
    .env("CODELORE_LOG_DIR", data.join("logs"))
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()
    .unwrap();
    let started = Instant::now();
    while serve.try_wait().unwrap().is_none() {
        if started.elapsed() > Duration::from_secs(60) {
            let _ = serve.kill();
            panic!("codelore serve kept running");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    serve.wait_with_output().unwrap()
}

/// This test program, started again to hold the lock of `data` until it is
/// killed.
fn holder(data: &Path) -> Child {
    let child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "hold_the_lock", "--ignored", "--nocapture"])
        .env(HOLD_DIR, data)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let started = Instant::now();
    while !data.join(READY).exists() {
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "the holder never took the lock"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    child
}

/// Not a test: the process [`holder`] starts. It takes the lock of the
/// folder it is given and keeps it until it is killed.
#[test]
#[ignore = "a helper that the serve tests start"]
fn hold_the_lock() {
    let Some(data) = std::env::var_os(HOLD_DIR) else {
        return;
    };
    let data = Path::new(&data);
    let _lock = cw_core::backend_lock::acquire(data).unwrap();
    std::fs::write(data.join(READY), "").unwrap();
    std::thread::sleep(Duration::from_secs(120));
}

#[test]
fn a_second_serve_is_refused_while_the_first_holds_the_lock() {
    let data = tempfile::tempdir().unwrap();
    // A port held here: a `serve` that gets past the lock stops at the bind.
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port();

    let mut first = holder(data.path());
    let refused = serve(data.path(), port);
    let told = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(
        refused.status.code(),
        Some(i32::from(cw_core::backend_lock::HELD_EXIT)),
        "{told}"
    );
    assert!(told.contains("another CodeLore backend"), "{told}");
    // It published nothing: the holder's clients keep their backend.
    assert!(!data.path().join("backend.json").exists());

    // The holder crashes: its lock goes with it, and the next `serve` takes
    // it and goes on to the bind.
    first.kill().unwrap();
    first.wait().unwrap();
    let next = serve(data.path(), port);
    let told = String::from_utf8_lossy(&next.stderr);
    assert_eq!(next.status.code(), Some(1), "{told}");
    assert!(told.contains("binding"), "{told}");
    drop(taken);
}
