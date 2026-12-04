//! Unified media hub: M0 compatibility harness and M1 shell.
//!
//! Module map:
//! - `registry`  loads and validates `resources/services.json`
//! - `webviews`  the only module that touches the unstable multi-webview API

mod registry;
mod webviews;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Fail at startup, not at first click, if the registry is malformed.
    let _ = registry::registry();

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(webviews::Hub::default())
        .setup(|app| {
            webviews::install(app.handle());
            Ok(())
        })
        // Keep in sync with build.rs and capabilities/main.json.
        .invoke_handler(tauri::generate_handler![
            webviews::list_services,
            webviews::service_states,
            webviews::open_service,
            webviews::show_home,
            webviews::close_service,
            webviews::service_action,
            webviews::search_service,
            webviews::open_externally,
        ])
        .run(tauri::generate_context!())
        .expect("error while running the application");
}
