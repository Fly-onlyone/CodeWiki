//! `codewiki-app`, the desktop app under its old name, which CodeWiki 0.10's
//! updater starts after an update: starts `codelore-app` beside it and ends.
//! A Windows program, so that it opens no terminal window.

#![windows_subsystem = "windows"]

fn main() {
    std::process::exit(legacy_names::start("codelore-app", &legacy_names::args()));
}
