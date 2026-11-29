//! The folders of the vault, one for each kind of note, and the rule that
//! limits how many notes of a kind the planner keeps. The planner, the
//! renderer and the file-level map share them.

/// The crate dependency flow and the startup flows.
pub const ZONE_ARCHITECTURE: &str = "00-Architecture";
/// A folder for each unit: its modules, types and folders.
pub const ZONE_CORE: &str = "01-Core";
/// The outside packages the code uses most.
pub const ZONE_INTEGRATIONS: &str = "03-Integrations";
/// Conventions to follow when adding code.
pub const ZONE_PATTERNS: &str = "04-Patterns";
/// How to build, test and run the project.
pub const ZONE_OPERATIONS: &str = "05-Operations";

/// Keep the first `limit` of `ranked`, and behind them every one that is
/// pinned: a limit drops the least important notes, never an explained one.
pub(crate) fn cut<T>(ranked: &mut Vec<T>, limit: usize, pinned: impl Fn(&T) -> bool) {
    let mut place = 0;
    ranked.retain(|item| {
        place += 1;
        place <= limit || pinned(item)
    });
}
