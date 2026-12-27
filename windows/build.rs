fn main() {
    for file in ["app.rc", "app.manifest", "icon.ico"] {
        println!("cargo:rerun-if-changed={file}");
    }
    // Linux hosts only type-check the Windows sources. Release builds use the Windows SDK.
    #[cfg(windows)]
    embed_resource::compile("app.rc", embed_resource::NONE)
        .manifest_required()
        .expect("Windows resource compilation failed");
}
