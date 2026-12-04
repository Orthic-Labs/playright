fn main() {
    // Declaring the app's commands here switches Tauri from "every local webview
    // may call every app command" to "only webviews granted a permission in
    // capabilities/ may call it". Keep this list in sync with lib.rs.
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "list_services",
            "service_states",
            "open_service",
            "show_home",
            "close_service",
            "service_action",
            "search_service",
            "open_externally",
        ]),
    ))
    .expect("failed to run tauri-build");
}
