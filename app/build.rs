fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=icons/icon.ico");
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        winresource::WindowsResource::new()
            .set_icon("icons/icon.ico")
            .set_manifest_file("app.manifest")
            .set("ProductName", "Ask Claude (unofficial)")
            .set("FileDescription", "Ask Claude (unofficial)")
            .compile().expect("the icon and manifest go into the program");
    }
}
