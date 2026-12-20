//! Embeds CodeLore's icon and version information in each old-name program, so
//! that a taskbar pin or a shortcut that CodeWiki 0.10 left, which starts one of
//! them, shows CodeLore's icon.

#[path = "../codelore-app/resources/windows_resource.rs"]
mod windows_resource;

fn main() {
    let icon = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../codelore-app/resources/codelore.ico");
    windows_resource::embed(&icon, "CodeLore command line (old name)", "codewiki");
    windows_resource::embed(&icon, "CodeLore MCP server (old name)", "codewiki-mcp");
    windows_resource::embed(&icon, "CodeLore (old name)", "codewiki-app");
}
