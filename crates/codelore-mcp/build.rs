//! Embeds the icon and the version information in the Windows program.

#[path = "../codelore-app/resources/windows_resource.rs"]
mod windows_resource;

fn main() {
    let icon = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../codelore-app/resources/codelore.ico");
    windows_resource::embed(&icon, "CodeLore MCP server", "codelore-mcp.exe");
}
