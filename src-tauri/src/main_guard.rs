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
use std::time::Duration;

use rightkit_tauri_shell::nav::{NavDecision, NavPolicy};
use rightkit_tauri_shell::{Hardening, SystemOpener};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::webview::PageLoadEvent;
use tauri::{Manager, Url, Webview, Wry};

/// The one script a site's page keeps, taken out with the others and put back. It is `rightkit-content-views`' own (0.1.0,
/// private there): under a page that declares no background and no dark scheme it puts the white a browser gives it, which
/// would otherwise be the view's dark colour behind dark text. It leaves nothing on `window`.
const PLAIN_PAGE_WHITE: &str = "(function(){var ours=false;\
function bare(e){var s=getComputedStyle(e);return s.backgroundColor==='rgba(0, 0, 0, 0)'&&s.backgroundImage==='none'}\
function apply(){var d=document.documentElement,b=document.body;if(!d)return;\
if(ours&&d.style.backgroundColor==='rgb(255, 255, 255)'){d.style.backgroundColor=''}ours=false;\
if(bare(d)&&(!b||bare(b))&&!/dark/.test(getComputedStyle(d).colorScheme)&&\
!document.querySelector('meta[name=color-scheme][content*=dark]')){d.style.backgroundColor='#fff';ours=true}}\
document.addEventListener('DOMContentLoaded',apply);window.addEventListener('load',apply);})();";

/// Maximum time a newly created service view stays hidden waiting for `PageLoadEvent::Finished` before revealing
/// progressively while the title-bar loader stays active.
const PROGRESSIVE_REVEAL_MS: u64 = 1800;

/// Views about to be made, each with the address it asked for before it was clean.
static HELD: Mutex<BTreeMap<String, Option<Url>>> = Mutex::new(BTreeMap::new());

/// Called right before a view on somebody else's site is made when the initial URL is passed to the builder directly.
/// Tauri puts its own and the plugins' scripts into every web view and loads the first page at once, so that page is held
/// until the scripts are out again.
pub fn hold_first_page(label: String) {
    crate::locked(&HELD).insert(label, None);
}

/// Called right before a service view is created at `about:blank` so no remote HTTPS connection is started and aborted
/// while Tauri's scripts are stripped. Once clean, `open_held` navigates straight to `target`.
pub fn hold_first_page_for(label: String, target: Url) {
    crate::locked(&HELD).insert(label, Some(target));
}

/// The view is as clean as it gets: let the page it asked for load.
fn open_held(site: &Webview) {
    let first = crate::locked(&HELD).remove(site.label()).flatten();
    if let Some(url) = first {
        crate::note("open a site's page", site.navigate(url));
        if let Some(id) = site.label().strip_prefix(crate::services_hub::VIEW_PREFIX) {
            let app = site.app_handle().clone();
            let key = id.to_owned();
            tauri::async_runtime::spawn(async move {
                let deadline =
                    tokio::time::Instant::now() + Duration::from_millis(PROGRESSIVE_REVEAL_MS);
                tokio::time::sleep_until(deadline).await;
                crate::services_hub::Services::reveal_if_active(&app, &key);
            });
        }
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
            let service_id = webview
                .label()
                .strip_prefix(crate::services_hub::VIEW_PREFIX)
                .map(str::to_owned);
            if let Some(ref id) = service_id {
                // Keep a cold service view hidden until its first page loads so the shell's "Opening..." view and
                // progress bar are never covered by an opaque blank child HWND on Windows or a gray pre-paint shell.
                if webview
                    .app_handle()
                    .try_state::<crate::services_hub::Services>()
                    .is_some()
                    && crate::locked(&HELD).contains_key(webview.label())
                {
                    crate::note("hide cold service view", webview.hide());
                    crate::services_hub::Services::emit_loading(webview.app_handle(), id, true);
                }
            }
            let site = webview.clone();
            let fs_app = webview.app_handle().clone();
            let fs_id = service_id;
            let cleaned = webview.with_webview(move |view| {
                if let Some(id) = fs_id {
                    let app = fs_app.clone();
                    crate::note(
                        "watch service fullscreen",
                        win_surface::watch_fullscreen(&view, move |full| {
                            crate::services_hub::Services::set_service_fullscreen(&app, &id, full);
                        }),
                    );
                }
                let opened = site.clone();
                let started =
                    win_surface::remove_page_scripts(&view, PLAIN_PAGE_WHITE, move |cleaned| {
                        crate::note("clean a site's page", cleaned);
                        // Spawn off `with_webview` so `site.navigate` never re-enters the main-thread webview lock
                        // on macOS where `remove_page_scripts` invokes `done` synchronously.
                        tauri::async_runtime::spawn(async move {
                            open_held(&opened);
                        });
                    });
                if started.is_err() {
                    crate::note("clean a site's page", started);
                    let fallback = site.clone();
                    tauri::async_runtime::spawn(async move {
                        open_held(&fallback);
                    });
                }
            });
            crate::note("reach a site's page", cleaned);
        })
        .on_page_load(|webview, payload| {
            let Some(id) = webview
                .label()
                .strip_prefix(crate::services_hub::VIEW_PREFIX)
            else {
                return;
            };
            if payload.url().scheme() == "about" {
                return;
            }
            match payload.event() {
                PageLoadEvent::Started => {
                    crate::services_hub::Services::emit_loading(webview.app_handle(), id, true);
                }
                PageLoadEvent::Finished => {
                    crate::services_hub::Services::emit_loading(webview.app_handle(), id, false);
                    crate::services_hub::Services::reveal_if_active(webview.app_handle(), id);
                }
            }
        })
        .on_navigation(move |webview, url| {
            if webview.label() != crate::services_hub::MAIN {
                if url.scheme() == "about" {
                    return true;
                }
                if let Some(first) = crate::locked(&HELD).get_mut(webview.label()) {
                    if first.is_none() {
                        *first = Some(url.clone());
                    }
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
