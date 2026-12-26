//! Tauri registers its page scripts (`isTauri`, `__TAURI_INTERNALS__`, the plugins' and `ipc`) in every web view, and has no
//! switch to leave them out of one that shows somebody else's site. This takes them out again, and watches HTML5 fullscreen
//! transitions inside service pages so the host window hides its chrome edge-to-edge.
use tauri::webview::PlatformWebview;

/// More scripts than an app registers in one web view.
#[cfg(windows)]
const SCRIPTS: u32 = 64;

/// Take every script the app registered out of this web view, put `keep` in their place, and close its message channel to the app. It counts from the
/// next document on, so it is called as soon as the view exists. `done` hears once that has happened, or why it has not.
///
/// It never waits: a popup is made inside a callback of Tauri's, and pumping messages there locks up.
#[cfg(windows)]
pub fn remove_page_scripts(
    view: &PlatformWebview,
    keep: &str,
    done: impl FnOnce(Result<(), String>) + 'static,
) -> Result<(), String> {
    use webview2_com::AddScriptToExecuteOnDocumentCreatedCompletedHandler as Added;
    use windows_core::HSTRING;

    let controller = view.controller();
    // SAFETY: COM calls on this web view's own interfaces; `with_webview` runs its closure on the thread that owns them.
    unsafe {
        let page = controller.CoreWebView2().map_err(|e| e.to_string())?;
        page.Settings()
            .and_then(|settings| settings.SetIsWebMessageEnabled(false))
            .map_err(|e| e.to_string())?;
        // Remove synchronously before `on_webview_ready` returns so popups (which are not held) are clean before
        // WebView2 hands them to `window.open`.
        let removed = (1..=SCRIPTS)
            .filter(|number| {
                page.RemoveScriptToExecuteOnDocumentCreated(&HSTRING::from(number.to_string()))
                    .is_ok()
            })
            .count();
        let checked = Added::create(Box::new(move |added, name: String| {
            done(match (added, name.parse::<u32>()) {
                (Err(error), _) => Err(error.to_string()),
                (Ok(()), Ok(last)) if last <= SCRIPTS && removed > 0 => Ok(()),
                (Ok(()), _) => Err(format!("{removed} scripts removed, the next is {name}")),
            });
            Ok(())
        }));
        page.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(keep), &checked)
            .map_err(|e| e.to_string())
    }
}

/// Watch HTML5 fullscreen element changes (`video.requestFullscreen()`) inside a service web view.
/// WebView2 fills only the child HWND unless the host window enters OS fullscreen and hides its title bar.
#[cfg(windows)]
pub fn watch_fullscreen(
    view: &PlatformWebview,
    on_change: impl Fn(bool) + Send + 'static,
) -> Result<(), String> {
    use webview2_com::ContainsFullScreenElementChangedEventHandler;
    use windows_core::BOOL;

    let controller = view.controller();
    // SAFETY: COM calls on this web view's own interfaces; `with_webview` runs its closure on the UI thread.
    unsafe {
        let page = controller.CoreWebView2().map_err(|e| e.to_string())?;
        let handler =
            ContainsFullScreenElementChangedEventHandler::create(Box::new(move |core, _args| {
                if let Some(core) = core {
                    let mut full = BOOL(0);
                    // SAFETY: `core` is the live `ICoreWebView2` handed to its own event handler on the UI thread.
                    if core.ContainsFullScreenElement(&mut full).is_ok() {
                        on_change(full.as_bool());
                    }
                }
                Ok(())
            }));
        let mut token = 0i64;
        page.add_ContainsFullScreenElementChanged(&handler, &mut token)
            .map_err(|e| e.to_string())
    }
}

/// Take every script the app registered out of this web view, put `keep` in their place, and close its message channel to the app. It counts from the
/// next document on, so it is called as soon as the view exists. `done` hears once that has happened.
#[cfg(target_os = "macos")]
pub fn remove_page_scripts(
    view: &PlatformWebview,
    keep: &str,
    done: impl FnOnce(Result<(), String>) + 'static,
) -> Result<(), String> {
    use objc2::{MainThreadMarker, MainThreadOnly};
    use objc2_foundation::{ns_string, NSString};
    use objc2_web_kit::{WKUserContentController, WKUserScript, WKUserScriptInjectionTime};

    let main = MainThreadMarker::new().ok_or("not on the main thread")?;

    // SAFETY: Tauri hands out the live content controller of this web view, and `with_webview` runs its closure on the main
    // thread while the view exists. "ipc" is the name wry registers.
    unsafe {
        let scripts = view
            .controller()
            .cast::<WKUserContentController>()
            .as_ref()
            .ok_or("the web view has no content controller")?;
        scripts.removeAllUserScripts();
        scripts.addUserScript(
            &WKUserScript::initWithSource_injectionTime_forMainFrameOnly(
                WKUserScript::alloc(main),
                &NSString::from_str(keep),
                WKUserScriptInjectionTime::AtDocumentStart,
                true,
            ),
        );
        scripts.removeScriptMessageHandlerForName(ns_string!("ipc"));
    }
    done(Ok(()));
    Ok(())
}

/// On macOS, `WKWebView` with `setElementFullscreenEnabled(true)` moves fullscreen video into WebKit's own
/// borderless fullscreen window automatically; no host-window toggle is needed.
#[cfg(target_os = "macos")]
pub fn watch_fullscreen(
    _view: &PlatformWebview,
    _on_change: impl Fn(bool) + Send + 'static,
) -> Result<(), String> {
    Ok(())
}
