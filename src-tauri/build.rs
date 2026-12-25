fn main() {
    // A plain `cargo check` or `cargo test` (Tauri dev mode) must not require the staged sidecar binary. This only writes
    // TAURI_CONFIG; it reads no override.
    if tauri_build::is_dev() {
        let config = r#"{"bundle":{"externalBin":null}}"#;
        std::env::set_var("TAURI_CONFIG", config);
        println!("cargo:rustc-env=TAURI_CONFIG={config}");
    }
    // tauri-build puts the icon in the Windows executable but does not watch it.
    println!("cargo:rerun-if-changed=icons");
    tauri_build::build()
}
