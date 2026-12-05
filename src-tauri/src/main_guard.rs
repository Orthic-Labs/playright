//! RightKit's web view policy, scoped to the app's own page.
//!
//! `rightkit-tauri-shell` 0.7 applies its JS hardening and navigation policy to every web view
//! in the process. Embedded service pages are remote content with their own origin policy
//! (`rightkit-content-views`): the shell's hardening replaces `window.open` (sign-in popups) and
//! sends cross-origin links to the browser, which breaks them. So the app installs the shell
//! without those two modules and applies the same policy and the same script, from the shell, to
//! the `main` web view only. This goes away when the shell exempts embedded content views itself
//! (plan G1).

use rightkit_tauri_shell::nav::{NavDecision, NavPolicy};
use rightkit_tauri_shell::{Hardening, SystemOpener};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::Wry;

pub fn plugin() -> TauriPlugin<Wry> {
    let nav = NavPolicy::default();
    let script = Hardening::default().script_for(&[]);
    // The app page is served locally (tauri://localhost, http://tauri.localhost, or the dev
    // server); service pages are https on their own origins.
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
                // Service views and their popups apply their own origin policy.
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
