//! Tauri registers its page scripts (`isTauri`, `__TAURI_INTERNALS__`, the plugins' and `ipc`) in every web view, and has no
//! switch to leave them out of one that shows somebody else's site. This takes them out again.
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
        // WebView2 numbers the scripts of a web view from 1 and tells the number only to whoever adds one. So every number
        // an app can have reached is removed, one that was never given out included.
        let removed = (1..=SCRIPTS)
            .filter(|number| {
                page.RemoveScriptToExecuteOnDocumentCreated(&HSTRING::from(number.to_string()))
                    .is_ok()
            })
            .count();
        // The number of the one added now tells whether that covered them all.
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
