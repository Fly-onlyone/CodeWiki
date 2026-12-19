//! One handler for each subcommand that works on a repository, and the
//! dispatch to them.

mod analysis;
mod check;
mod decisions;
mod index;
mod proposals;
mod testing;
mod update;
mod vault;
mod workspace;

use cw_core::{Result, VAULT_DIR};

use crate::{Cli, Command, serve};

/// Print a result encoded with `serde_json::to_string_pretty`.
fn print_json(encoded: serde_json::Result<String>) -> Result<()> {
    let text = encoded.map_err(|e| cw_core::Error::external("encoding the result", e))?;
    println!("{text}");
    Ok(())
}

/// Run the subcommand of `cli`.
pub(crate) fn run(cli: Cli) -> Result<()> {
    if let Command::Serve { host, port } = cli.command {
        return serve::run(host, port);
    }
    if let Command::MigrateVault { path } = &cli.command {
        return vault::migrate_vault(path.as_deref().unwrap_or(&cli.repo));
    }
    let root = cli
        .repo
        .canonicalize()
        .map_err(|e| cw_core::Error::io(&cli.repo, e))?;
    let root = root.as_path();
    let vault = root.join(VAULT_DIR);
    let vault = vault.as_path();
    let json = cli.json;
    // The settings the backend keeps apply here too, under the environment:
    // an embedder chosen in the app is the one this program uses.
    let settings = cw_core::settings::Resolved::load(&cw_core::paths::data_dir());
    cw_wiki::semantic::configure(&settings);
    match cli.command {
        Command::Init | Command::Update => update::run(root, json),
        Command::Reindex => index::reindex(root),
        Command::Status => index::status(root, vault),
        Command::Search { query, kind, limit } => index::search(root, json, query, kind, limit),
        Command::Symbol { name } => index::symbol(root, name),
        Command::Decisions { new } => decisions::decisions(root, new),
        Command::Why { target } => decisions::why(root, target),
        Command::AgentDocs => decisions::agent_docs(root),
        Command::Check {
            format,
            fail_on,
            output,
        } => check::check(root, format, fail_on, output),
        Command::DeadCode => analysis::dead_code(root),
        Command::DocDrift => analysis::doc_drift(root),
        Command::Health => analysis::health(root),
        Command::Hotspots => analysis::hotspots(root),
        Command::Risk { file } => analysis::risk(root, file),
        Command::Tests => testing::tests(root, vault, json),
        Command::ImpactedTests { files } => testing::impacted_tests(root, vault, json, files),
        Command::Coverage { report, limit } => testing::coverage(root, json, report, limit),
        Command::Security { level } => analysis::security(root, json, level),
        Command::Refactor { limit } => analysis::refactor(root, json, limit),
        Command::Contracts { workspace: true } => workspace::all_contracts(json),
        Command::Contracts { workspace: false } => workspace::contracts(root, json),
        Command::Workspace => workspace::workspace(json),
        Command::Hook { .. } => unreachable!("handled before the repository is resolved"),
        Command::Proposals => proposals::proposals(vault),
        Command::Approve { id, keep } => proposals::approve(root, id, keep),
        Command::Reject { id } => proposals::reject(root, id),
        Command::Serve { .. }
        | Command::MigrateVault { .. }
        | Command::SentryTest { .. }
        | Command::Agents { .. } => {
            unreachable!("handled before the repository is resolved")
        }
    }
}
