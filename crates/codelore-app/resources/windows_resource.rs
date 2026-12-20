//! The Windows resources of a CodeLore program: its icon and its version
//! information, which the file's properties and Start search read. The app's
//! build script declares this file as a module, and the build scripts of
//! `codelore`, `codelore-mcp` and `legacy-names` do the same by path, so all
//! six programs, the old-name shims too, carry one icon and one set of names.
//! A taskbar pin or a shortcut that CodeWiki 0.10 left points at a shim.

use std::path::{Path, PathBuf};

/// Embed the icon at `icon` as the icon with ID 1 (GPUI gives each window the
/// icon with that ID, `load_icon` in gpui-pre-windows, so it sets the icon of
/// the program file, the window, the taskbar and the Start Menu shortcut) and
/// a version block that names the program `<bin>.exe` and describes it as
/// `description`, into the crate's binary `bin` alone: one crate may build
/// several programs. The version is the crate's. Only on a Windows target.
pub fn embed(icon: &Path, description: &str, bin: &str) {
    println!("cargo:rerun-if-changed={}", icon.display());
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../codelore-app/resources/windows_resource.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    let script = out.join(format!("{bin}.rc"));
    std::fs::write(
        &script,
        resource_script(icon, description, &format!("{bin}.exe")),
    )
    .expect("the resource script is written");
    embed_resource::compile_for(&script, [bin], embed_resource::NONE)
        .manifest_optional()
        .expect("the Windows resources compile");
}

/// The resource script: the icon and the version block. It uses no header of
/// the Windows SDK, so the numbers are those of `winver.h`:
/// `VOS_NT_WINDOWS32` and `VFT_APP`.
fn resource_script(icon: &Path, description: &str, original_filename: &str) -> String {
    let number = |name: &str| {
        std::env::var(name)
            .ok()
            .and_then(|value| value.parse::<u16>().ok())
            .unwrap_or(0)
    };
    let (major, minor, patch) = (
        number("CARGO_PKG_VERSION_MAJOR"),
        number("CARGO_PKG_VERSION_MINOR"),
        number("CARGO_PKG_VERSION_PATCH"),
    );
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    // The compiler reads `\` in a string as an escape; `/` is a path as well.
    let icon = icon.to_string_lossy().replace('\\', "/");
    format!(
        "1 ICON \"{icon}\"\n\
         1 VERSIONINFO\n\
         FILEVERSION {major},{minor},{patch},0\n\
         PRODUCTVERSION {major},{minor},{patch},0\n\
         FILEOS 0x40004L\n\
         FILETYPE 0x1L\n\
         BEGIN\n\
         BLOCK \"StringFileInfo\"\n\
         BEGIN\n\
         BLOCK \"040904B0\"\n\
         BEGIN\n\
         VALUE \"CompanyName\", \"CodeLore\\0\"\n\
         VALUE \"FileDescription\", \"{description}\\0\"\n\
         VALUE \"FileVersion\", \"{version}\\0\"\n\
         VALUE \"InternalName\", \"{original_filename}\\0\"\n\
         VALUE \"OriginalFilename\", \"{original_filename}\\0\"\n\
         VALUE \"ProductName\", \"CodeLore\\0\"\n\
         VALUE \"ProductVersion\", \"{version}\\0\"\n\
         END\n\
         END\n\
         BLOCK \"VarFileInfo\"\n\
         BEGIN\n\
         VALUE \"Translation\", 0x0409, 0x04B0\n\
         END\n\
         END\n"
    )
}
