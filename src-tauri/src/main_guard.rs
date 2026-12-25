//! RightKit's web view policy, scoped to the app's own page.
//!
//! `rightkit-tauri-shell` 0.7 applies its JS hardening and navigation policy to every web view
//! in the process. Embedded service pages are remote content with their own origin policy
//! (`rightkit-content-views`): the shell's hardening replaces `window.open` (sign-in popups) and
//! sends cross-origin links to the browser, which breaks them. So the app installs the shell
//! without those two modules and applies the same policy and the same script, from the shell, to
//! the `main` web view only. This goes away when the shell exempts embedded content views itself
//! (plan G1).

use std::collections::BTreeMap;
use std::sync::Mutex;

use rightkit_tauri_shell::nav::{NavDecision, NavPolicy};
use rightkit_tauri_shell::{Hardening, SystemOpener};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Url, Webview, Wry};

/// Views about to be made, each with the address it asked for before it was clean.
static HELD: Mutex<BTreeMap<String, Option<Url>>> = Mutex::new(BTreeMap::new());

/// Called right before a view on somebody else's site is made. Tauri puts its own and the plugins' scripts into every web
/// view and loads the first page at once, so that page is held until the scripts are out again. A popup needs no holding: it
/// is cleaned before it is handed to the page that opened it.
pub fn hold_first_page(label: String) {
    crate::locked(&HELD).insert(label, None);
}

/// The view is as clean as it gets: let the page it asked for load.
fn open_held(site: &Webview) {
    let first = crate::locked(&HELD).remove(site.label()).flatten();
    if let Some(url) = first {
        crate::note("open a site's page", site.navigate(url));
    }
}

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
        .on_webview_ready(|webview| {
            if webview.label() == crate::services_hub::MAIN {
                return;
            }
            let site = webview.clone();
            let cleaned = webview.with_webview(move |view| {
                let opened = site.clone();
                let started = win_surface::remove_page_scripts(&view, move |cleaned| {
                    crate::note("clean a site's page", cleaned);
                    open_held(&opened);
                });
                if started.is_err() {
                    crate::note("clean a site's page", started);
                    open_held(&site);
                }
            });
            crate::note("reach a site's page", cleaned);
        })
        .on_navigation(move |webview, url| {
            if webview.label() != crate::services_hub::MAIN {
                if let Some(first) = crate::locked(&HELD).get_mut(webview.label()) {
                    *first = Some(url.clone());
                    return false;
                }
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
