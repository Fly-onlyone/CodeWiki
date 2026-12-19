//! Embeds the app's icon in the Windows program.

fn main() {
    println!("cargo:rerun-if-changed=resources/codelore.rc");
    println!("cargo:rerun-if-changed=resources/codelore.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile(
            "resources/codelore.rc",
            embed_resource::ParamsIncludeDirs(["resources"]),
        )
        .manifest_optional()
        .expect("the icon resource compiles");
    }
}
