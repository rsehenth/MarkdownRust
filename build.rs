//! Puts the icons and the version into the executable.
fn main() {
    for file in ["icon.ico", "document.ico", "app.rc"] {
        println!("cargo:rerun-if-changed=assets/{file}");
    }
    let resource = std::fs::read_to_string("assets/app.rc").unwrap();
    assert!(
        resource.contains(concat!('"', env!("CARGO_PKG_VERSION"), '"')),
        "assets/app.rc has another version than Cargo.toml"
    );
    embed_resource::compile("assets/app.rc", embed_resource::NONE)
        .manifest_required()
        .unwrap();
}
