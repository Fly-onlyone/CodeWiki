//! The bridge keeps a busy backend and connects again only when its backend
//! is gone.

use super::*;
use cw_client::Backend;

/// A backend whose port is open and that answers nothing, as a starved one
/// does: it keeps every connection.
fn silent_backend() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let mut kept = Vec::new();
        for stream in listener.incoming() {
            let Ok(stream) = stream else { return };
            kept.push(stream);
        }
    });
    url
}

/// `backend.json` in `dir`, naming `url` and no process.
fn publish(dir: &Path, url: &str) {
    let file = json!({ "url": url, "token": "t", "pid": null });
    std::fs::write(dir.join("backend.json"), file.to_string()).unwrap();
}

#[test]
fn a_busy_backend_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    // Its process runs (it holds the lock of its data folder) and its port
    // is open, but it answers nothing in time.
    let _held = cw_core::backend_lock::acquire(dir.path()).unwrap();
    let url = silent_backend();
    publish(dir.path(), &url);
    let slot = Mutex::new(Backend::published_in(dir.path()));
    let kept = connected_with(&slot, || Err("connected again".to_string())).unwrap();
    assert_eq!(kept.url(), url);
    assert!(slot.lock().unwrap().is_some());
}

#[test]
fn a_gone_backend_is_replaced_by_the_one_connect_finds() {
    let dir = tempfile::tempdir().unwrap();
    // Nothing listens at its address, and no process holds the lock.
    let gone = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", gone.local_addr().unwrap());
    drop(gone);
    publish(dir.path(), &url);
    let slot = Mutex::new(Backend::published_in(dir.path()));
    let next = silent_backend();
    publish(dir.path(), &next);
    let found = connected_with(&slot, || {
        Backend::published_in(dir.path()).ok_or_else(|| "none".to_string())
    })
    .unwrap();
    assert_eq!(found.url(), next);
    assert_eq!(slot.lock().unwrap().as_ref().unwrap().url(), next);
}
