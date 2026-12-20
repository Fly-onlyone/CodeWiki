//! Embeds the icon and the version information in the Windows program.

#[path = "resources/windows_resource.rs"]
mod windows_resource;

fn main() {
    let icon = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/codelore.ico");
    windows_resource::embed(&icon, "CodeLore", "codelore-app.exe");
}
