//! `codewiki`, CodeWiki's command line under its old name: runs `codelore`
//! beside it. `codewiki --version` is answered here, for CodeWiki 0.10's
//! updater, which checks it before `codelore` is in place.

fn main() {
    let args = legacy_names::args();
    if legacy_names::asks_version(&args) {
        println!("{}", legacy_names::version_line());
        return;
    }
    std::process::exit(legacy_names::forward("codelore", &args));
}
