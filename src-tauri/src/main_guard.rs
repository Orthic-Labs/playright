//! RightKit's web view policy, scoped to the app's own `main` page.
//!
//! Embedded service pages are owned by `rightkit-content-views` (which strips host scripts, tracks
//! loading and HTML5 fullscreen, and applies each service's origin policy). This small plugin
//! keeps `rightkit-tauri-shell`'s JS hardening and navigation policy scoped strictly to `main`.

use rightkit_tauri_shell::nav::{NavDecision, NavPolicy};
use rightkit_tauri_shell::{Hardening, SystemOpener};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::Wry;

pub fn plugin() -> TauriPlugin<Wry> {
    let nav = NavPolicy::default();
    let script = Hardening::default().script_for(&[]);
    let guarded = format!(
        "(function () {{\n\
         var l = '';\n\
         try {{ l = String(window.__TAURI_INTERNALS__.metadata.currentWebview.label); }} catch (e) {{ l = ''; }}\n\
         var local = location.protocol === 'tauri:' || location.hostname === 'tauri.localhost' || location.hostname === '127.0.0.1' || location.hostname === 'localhost';\n\
         if (l ? l !== 'main' : !local) return;\n\
         {script}\n\
         }})();"
    );
    Builder::new("playright-main-guard")
        .js_init_script(guarded)
        .on_navigation(move |webview, url| {
            if webview.label() != crate::services_hub::MAIN {
                // Service views and their popups apply their own origin policy in `rightkit-content-views`.
                return true;
            }
            match nav.decide(url) {
                NavDecision::Allow => true,
                NavDecision::External { url } => {
                    crate::note(
                        "open link",
                        rightkit_tauri_shell::opener::open_checked(&SystemOpener, &url),
                    );
                    false
                }
                NavDecision::Block => false,
            }
        })
        .build()
}
