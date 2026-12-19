//! MCP stdio bridge between coding agents and the CodeLore backend.
//!
//! Standard output carries the MCP protocol, so nothing else may be printed
//! there; diagnostics go to standard error.

mod bridge;
mod claims;
mod format;
mod guard;
mod params;
mod server;
mod tools;

#[cfg(test)]
mod tests;

use rmcp::transport::stdio;
use rmcp::{ServiceExt, service::ServerInitializeError};

use bridge::Bridge;

#[tokio::main]
async fn main() -> std::process::ExitCode {
    // Before anything opens a file in the data folders: a user of CodeWiki
    // has them under the old names, which are renamed once here.
    cw_core::paths::move_legacy_folders();
    // Standard output carries the protocol; the log goes to `mcp.log` and to
    // standard error, which the agent's host keeps.
    let _telemetry = cw_telemetry::init("mcp", log::LevelFilter::Info);
    let service = match Bridge::default().serve(stdio()).await {
        Ok(service) => service,
        Err(e) => {
            // A host that closes the bridge before its first message, because
            // it only looked whether the program starts or ended itself, is
            // no fault of the bridge: an Error record would be a report that
            // says nothing a developer can act on.
            if matches!(e, ServerInitializeError::ConnectionClosed(_)) {
                log::warn!("codelore-mcp: the client left before its first message: {e}");
            } else {
                log::error!("codelore-mcp: failed to start: {e}");
            }
            return std::process::ExitCode::FAILURE;
        }
    };
    if let Err(e) = service.waiting().await {
        log::error!("codelore-mcp: stopped with an error: {e}");
        return std::process::ExitCode::FAILURE;
    }
    log::info!("codelore-mcp: the agent closed the connection");
    std::process::ExitCode::SUCCESS
}
