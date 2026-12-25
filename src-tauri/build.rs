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
    // The app gets its manifest from tauri-build; a test program has to name the common controls itself, or it does not
    // start (0xC0000139).
    if cfg!(target_env = "msvc") {
        println!("cargo:rustc-link-arg-tests=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-tests=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"
        );
    }
    tauri_build::build()
}
