//! Embedded content web views (plan G1): remote pages shown as children of an app window.
//!
//! This is the only module that touches Tauri's unstable multi-webview API, so an upstream
//! change is a one-file fix. What it guarantees for every view it creates:
//!
//! - **No IPC.** Views are labelled with a prefix no capability names; nothing here injects a
//!   bridge or reads anything back from a page except its URL and title.
//! - **A profile per slot.** On Windows a WebView2 user data folder per slot; on macOS 14+ a
//!   `WKWebsiteDataStore` per slot (derived 16-byte id). Destroying a view never signs anyone out.
//! - **Origin policy.** Every top-level navigation and every popup is checked by the caller's
//!   allow function. `Log` lets it through and reports it; `Enforce` blocks it. (macOS calls the
//!   hook for every frame, Windows for the main frame only.)
//! - **Popups** (`window.open`, used by sign-in and payment pages) open as separate windows that
//!   inherit the opener's configuration and profile, are capped per view, and close with it.
//! - **Downloads are denied.**
//! - **DevTools are off.**
//!
//! The caller serialises lifecycle calls. On Windows, creating a web view from a synchronous
//! Tauri command deadlocks, so callers create views from async commands.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use tauri::webview::{DownloadEvent, NewWindowResponse, WebviewBuilder};
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, Runtime, Webview, WebviewUrl,
    WebviewWindowBuilder, Window,
};
pub use url::Url;

/// Best-effort pause request. Unconfirmed: players that use Web Audio or auto-advance may
/// ignore it. Destroying the view is the only guarantee that audio has stopped.
pub const PAUSE_MEDIA: &str =
    "document.querySelectorAll('video,audio').forEach(function(m){try{m.pause()}catch(e){}});";

static POPUP_SEQ: AtomicU64 = AtomicU64::new(0);

/// What happens to a navigation the allow function refuses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OriginPolicy {
    /// Allow it and report it (`on_off_list`). For qualification, so a short list is not
    /// mistaken for a playback failure.
    Log,
    /// Block it and report it.
    Enforce,
}

/// Where a view keeps its cookies and storage.
#[derive(Clone, Debug)]
pub struct ProfileSlot {
    /// Windows: the WebView2 user data folder for this slot.
    pub data_dir: PathBuf,
    /// macOS 14+: the website data store identifier for this slot. Never change the derivation
    /// after first use, or the slot's sign-ins are lost.
    pub store_id: [u8; 16],
}

/// Called with the view key and the refused URL.
pub type OffListHook = Arc<dyn Fn(&str, &Url) + Send + Sync>;
/// Called with the view key and the new document title.
pub type TitleHook = Arc<dyn Fn(&str, String) + Send + Sync>;

/// Callbacks a view reports through. All are called on the UI thread; keep them short.
#[derive(Clone)]
pub struct ViewHooks {
    /// A navigation or popup the allow function refused (host recorded, URL not stored).
    pub on_off_list: OffListHook,
    /// The document title changed.
    pub on_title: TitleHook,
}

impl Default for ViewHooks {
    fn default() -> Self {
        Self {
            on_off_list: Arc::new(|_, _| {}),
            on_title: Arc::new(|_, _| {}),
        }
    }
}

/// One view to create.
pub struct ViewSpec {
    /// Caller's key for the view (a service id). The web view label is `prefix + key`.
    pub key: String,
    pub url: Url,
    pub profile: ProfileSlot,
    /// True when a URL may be loaded by this view.
    pub allow: Arc<dyn Fn(&Url) -> bool + Send + Sync>,
    pub policy: OriginPolicy,
    /// A truthful user agent override, when qualification showed the default is refused.
    pub user_agent: Option<String>,
    /// Title for popup windows.
    pub popup_title: String,
}

/// Rectangle in the parent window's logical coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    /// Clamp to the window's inner size, with a minimum usable size.
    pub fn clamped(self, window_w: f64, window_h: f64) -> Rect {
        let x = self.x.clamp(0.0, window_w.max(0.0));
        let y = self.y.clamp(0.0, window_h.max(0.0));
        Rect {
            x,
            y,
            width: self.width.clamp(1.0, (window_w - x).max(1.0)),
            height: self.height.clamp(1.0, (window_h - y).max(1.0)),
        }
    }
}

/// The embedded views of one parent window.
pub struct ContentViews<R: Runtime> {
    app: AppHandle<R>,
    parent: String,
    prefix: String,
    max_popups: usize,
    hooks: ViewHooks,
    popups: Arc<Mutex<HashMap<String, Vec<String>>>>,
}

impl<R: Runtime> ContentViews<R> {
    /// `prefix` must not be matched by any capability (for example `svc-`).
    pub fn new(app: AppHandle<R>, parent: &str, prefix: &str, hooks: ViewHooks) -> Self {
        Self {
            app,
            parent: parent.to_owned(),
            prefix: prefix.to_owned(),
            max_popups: 3,
            hooks,
            popups: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn label(&self, key: &str) -> String {
        format!("{}{}", self.prefix, key)
    }

    /// The caller's key for a label this set created, if it is one.
    pub fn key_of<'a>(&self, label: &'a str) -> Option<&'a str> {
        label.strip_prefix(self.prefix.as_str())
    }

    fn parent(&self) -> Result<Window<R>, String> {
        self.app
            .get_window(&self.parent)
            .ok_or_else(|| format!("window {} is missing", self.parent))
    }

    fn view(&self, key: &str) -> Option<Webview<R>> {
        self.app.get_webview(&self.label(key))
    }

    pub fn exists(&self, key: &str) -> bool {
        self.view(key).is_some()
    }

    /// Create the view inside `rect` and show it focused.
    pub fn create(&self, spec: ViewSpec, rect: Rect) -> Result<(), String> {
        let window = self.parent()?;
        let label = self.label(&spec.key);
        let builder = self.builder(spec, label);
        window
            .add_child(
                builder,
                LogicalPosition::new(rect.x, rect.y),
                LogicalSize::new(rect.width, rect.height),
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn builder(&self, spec: ViewSpec, label: String) -> WebviewBuilder<R> {
        let key = spec.key.clone();
        let allow_nav = spec.allow.clone();
        let allow_popup = spec.allow.clone();
        let policy = spec.policy;
        let hooks_nav = self.hooks.clone();
        let hooks_popup = self.hooks.clone();
        let hooks_title = self.hooks.clone();
        let key_nav = key.clone();
        let key_popup = key.clone();
        let key_title = key.clone();
        let app = self.app.clone();
        let popups = self.popups.clone();
        let max_popups = self.max_popups;
        let popup_title = spec.popup_title.clone();
        let popup_agent = spec.user_agent.clone();

        let mut builder = WebviewBuilder::new(label, WebviewUrl::External(spec.url))
            .devtools(false)
            .focused(true)
            .on_navigation(move |url| {
                if inert(url) || allow_nav(url) {
                    return true;
                }
                (hooks_nav.on_off_list)(&key_nav, url);
                policy == OriginPolicy::Log
            })
            .on_new_window(move |url, features| {
                if !(inert(&url) || allow_popup(&url)) {
                    (hooks_popup.on_off_list)(&key_popup, &url);
                    if policy == OriginPolicy::Enforce {
                        return NewWindowResponse::Deny;
                    }
                }
                let mut table = popups.lock().unwrap_or_else(|p| p.into_inner());
                let open: Vec<String> = table
                    .get(&key_popup)
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|l| app.get_webview_window(l).is_some())
                    .collect();
                if open.len() >= max_popups {
                    table.insert(key_popup.clone(), open);
                    return NewWindowResponse::Deny;
                }
                let Ok(blank) = Url::parse("about:blank") else {
                    return NewWindowResponse::Deny;
                };
                let label = format!("popup-{}", POPUP_SEQ.fetch_add(1, Ordering::Relaxed));
                let mut popup =
                    WebviewWindowBuilder::new(&app, label.clone(), WebviewUrl::External(blank))
                        .window_features(features)
                        .title(popup_title.clone())
                        .devtools(false);
                if let Some(ua) = popup_agent.as_deref() {
                    popup = popup.user_agent(ua);
                }
                match popup.build() {
                    Ok(window) => {
                        let mut open = open;
                        open.push(label);
                        table.insert(key_popup.clone(), open);
                        NewWindowResponse::Create { window }
                    }
                    Err(_) => NewWindowResponse::Deny,
                }
            })
            .on_document_title_changed(move |_wv, title| {
                (hooks_title.on_title)(&key_title, title);
            })
            .on_download(|_wv, event| !matches!(event, DownloadEvent::Requested { .. }));

        #[cfg(windows)]
        {
            builder = builder.data_directory(spec.profile.data_dir.clone());
        }
        #[cfg(target_os = "macos")]
        {
            builder = builder.data_store_identifier(spec.profile.store_id);
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            builder = builder.data_directory(spec.profile.data_dir.clone());
        }
        if let Some(ua) = spec.user_agent.as_deref() {
            builder = builder.user_agent(ua);
        }
        builder
    }

    /// Show an existing view in `rect`, navigating first when `url` is given.
    pub fn show(&self, key: &str, rect: Rect, url: Option<&Url>) -> Result<(), String> {
        let wv = self.view(key).ok_or_else(|| format!("{key} is not open"))?;
        wv.set_position(LogicalPosition::new(rect.x, rect.y))
            .map_err(|e| e.to_string())?;
        wv.set_size(LogicalSize::new(rect.width, rect.height))
            .map_err(|e| e.to_string())?;
        if let Some(u) = url {
            wv.navigate(u.clone()).map_err(|e| e.to_string())?;
        }
        wv.show().map_err(|e| e.to_string())?;
        wv.set_focus().map_err(|e| e.to_string())
    }

    pub fn set_rect(&self, key: &str, rect: Rect) -> Result<(), String> {
        let wv = self.view(key).ok_or_else(|| format!("{key} is not open"))?;
        wv.set_position(LogicalPosition::new(rect.x, rect.y))
            .map_err(|e| e.to_string())?;
        wv.set_size(LogicalSize::new(rect.width, rect.height))
            .map_err(|e| e.to_string())
    }

    pub fn hide(&self, key: &str) -> Result<(), String> {
        let wv = self.view(key).ok_or_else(|| format!("{key} is not open"))?;
        wv.hide().map_err(|e| e.to_string())
    }

    /// The fixed pause request. Nothing is read back.
    pub fn request_pause(&self, key: &str) -> Result<(), String> {
        let wv = self.view(key).ok_or_else(|| format!("{key} is not open"))?;
        wv.eval(PAUSE_MEDIA).map_err(|e| e.to_string())
    }

    pub fn back(&self, key: &str) -> Result<(), String> {
        self.eval_fixed(key, "history.back()")
    }

    pub fn forward(&self, key: &str) -> Result<(), String> {
        self.eval_fixed(key, "history.forward()")
    }

    fn eval_fixed(&self, key: &str, js: &'static str) -> Result<(), String> {
        let wv = self.view(key).ok_or_else(|| format!("{key} is not open"))?;
        wv.eval(js).map_err(|e| e.to_string())
    }

    pub fn reload(&self, key: &str) -> Result<(), String> {
        let wv = self.view(key).ok_or_else(|| format!("{key} is not open"))?;
        wv.reload().map_err(|e| e.to_string())
    }

    pub fn navigate(&self, key: &str, url: &Url) -> Result<(), String> {
        let wv = self.view(key).ok_or_else(|| format!("{key} is not open"))?;
        wv.navigate(url.clone()).map_err(|e| e.to_string())
    }

    /// The page's current URL (reflects single-page-app route changes).
    pub fn current_url(&self, key: &str) -> Option<Url> {
        self.view(key).and_then(|wv| wv.url().ok())
    }

    /// Destroy the view and its popups. Ok means it is gone.
    pub fn close(&self, key: &str) -> Result<(), String> {
        let popups = self
            .popups
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(key)
            .unwrap_or_default();
        // Every popup is asked to close; the first failure is reported after the view itself.
        let mut popup_error = None;
        for label in popups {
            if let Some(w) = self.app.get_webview_window(&label) {
                if let Err(e) = w.close() {
                    popup_error.get_or_insert_with(|| format!("popup {label}: {e}"));
                }
            }
        }
        if let Some(wv) = self.view(key) {
            wv.close().map_err(|e| e.to_string())?;
        }
        popup_error.map_or(Ok(()), Err)
    }

    /// Clear a slot's stored data (cookies, storage, cache): the slot is opened hidden at
    /// `about:blank`, cleared through the engine, and closed. The view must be closed first.
    pub fn clear_profile(&self, key: &str, profile: ProfileSlot) -> Result<(), String> {
        if self.exists(key) {
            return Err(format!("{key} is still open"));
        }
        let spec = ViewSpec {
            key: key.to_owned(),
            url: Url::parse("about:blank").map_err(|e| e.to_string())?,
            profile,
            allow: Arc::new(|_| false),
            policy: OriginPolicy::Enforce,
            user_agent: None,
            popup_title: String::new(),
        };
        self.create(
            spec,
            Rect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
        )?;
        let label = self.label(key);
        let cleared = self
            .app
            .get_webview(&label)
            .ok_or_else(|| "profile view did not open".to_string())
            .and_then(|wv| {
                wv.hide().map_err(|e| e.to_string())?;
                wv.clear_all_browsing_data().map_err(|e| e.to_string())
            });
        let closed = self.close(key);
        cleared.and(closed)
    }

    /// Every view this set currently has, by key.
    pub fn keys(&self) -> Vec<String> {
        self.app
            .webviews()
            .keys()
            .filter_map(|l| self.key_of(l).map(str::to_owned))
            .collect()
    }

    /// The parent's inner size in logical pixels.
    pub fn parent_size(&self) -> Result<(f64, f64), String> {
        let w = self.parent()?;
        let scale = w.scale_factor().map_err(|e| e.to_string())?;
        let size = w
            .inner_size()
            .map_err(|e| e.to_string())?
            .to_logical::<f64>(scale);
        Ok((size.width, size.height))
    }
}

/// Schemes that carry no network destination of their own.
fn inert(url: &Url) -> bool {
    matches!(url.scheme(), "about" | "blob" | "data")
}

/// Derive a stable 16-byte store id from a profile key (FNV-1a, two seeds).
/// DO NOT change after people have signed in: a different id is an empty profile.
pub fn store_id(profile_key: &str) -> [u8; 16] {
    fn fnv1a64(bytes: &[u8], seed: u64) -> u64 {
        let mut hash = seed;
        for b in bytes {
            hash ^= u64::from(*b);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash
    }
    let a = fnv1a64(profile_key.as_bytes(), 0xcbf2_9ce4_8422_2325);
    let b = fnv1a64(profile_key.as_bytes(), 0x8422_2325_cbf2_9ce4);
    let mut out = [0u8; 16];
    out[..8].copy_from_slice(&a.to_be_bytes());
    out[8..].copy_from_slice(&b.to_be_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // rk-test: pure
    #[test]
    fn store_id_is_pinned() {
        // Pinned: if this fails, the derivation changed and every sign-in would be lost.
        assert_eq!(
            store_id("netflix"),
            [
                0xbc, 0x15, 0x88, 0x2f, 0xc1, 0x1f, 0x0e, 0xab, 0x1b, 0x92, 0x9e, 0x10, 0x7a, 0x9e,
                0xbe, 0x34,
            ]
        );
        assert_ne!(store_id("netflix"), store_id("prime"));
    }

    // rk-test: pure
    #[test]
    fn rect_clamps_into_window() {
        let r = Rect {
            x: -5.0,
            y: 50.0,
            width: 5000.0,
            height: 10.0,
        }
        .clamped(1000.0, 700.0);
        assert_eq!(
            r,
            Rect {
                x: 0.0,
                y: 50.0,
                width: 1000.0,
                height: 10.0
            }
        );
    }

    // rk-test: pure
    #[test]
    fn inert_schemes() {
        assert!(inert(&Url::parse("about:blank").unwrap()));
        assert!(!inert(&Url::parse("https://a.example/").unwrap()));
    }
}
