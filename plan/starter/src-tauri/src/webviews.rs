//! Service web views: create, show, park, destroy.
//!
//! This is the only module that touches Tauri's unstable multi-webview API,
//! so an upstream API change is a one-file fix.
//!
//! Hard limits, enforced on every transition (not settings to be tuned away):
//!   - 1 visible service
//!   - `maxWarm` paused, hidden services (default 1)
//!   - 1 hidden service left playing audio
//!   - 0 of anything else: every other service has no web view at all
//!
//! Rules this module keeps:
//! 1. Lifecycle operations are serialised through `Hub::ops`. Two clicks in
//!    quick succession cannot create the same web view twice, and eviction
//!    cannot race a reopen.
//! 2. `Hub::inner` (a std mutex) is never held while calling a window or
//!    web view method. Those calls hop to the main thread; main-thread
//!    handlers here also take `inner`, so holding it across such a call
//!    could deadlock.
//! 3. Commands that create web views are `async`. On Windows, creating a
//!    web view from a synchronous command deadlocks (documented on
//!    `Window::add_child`).
//! 4. The new view is shown before the old one is retired. If opening
//!    fails, nothing else has changed.
//! 5. State says "released" only after `close()` returned Ok. A failed
//!    close is recorded, shown in the UI and retried.
//! 6. A pause that cannot be issued, or a hide that fails, turns into a
//!    close. The pause itself is best-effort and unconfirmed; destroying
//!    the view is the only guarantee that audio has stopped.
//! 7. Service web views never receive IPC. They match no capability, and
//!    nothing here injects a bridge or reads anything back from a page.
//! 8. Nothing runs on a timer while nothing is warm. Eviction sleeps until
//!    the next deadline and is woken when deadlines change.

use crate::registry::{
    registry, Backend, Background, ExclusiveAudio, Kind, NavigationPolicy, Service, LABEL_PREFIX,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::webview::{NewWindowResponse, WebviewBuilder};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Url, Webview, WebviewUrl,
    WebviewWindowBuilder, Window, WindowEvent,
};
use tauri_plugin_opener::OpenerExt;
use tokio::sync::Notify;

const MAIN: &str = "main";
/// Must match `--rail-w` and `--top-h` in src/styles.css. HTML cannot draw on
/// top of a child web view, so the shell's chrome lives outside this rectangle.
const RAIL_W: f64 = 56.0;
const TOP_H: f64 = 48.0;
const MIN_SIDE: f64 = 200.0;
/// At most one hidden service may keep playing audio.
const MAX_BACKGROUND_AUDIO: usize = 1;
/// Sign-in popups a single service may have open at once.
const MAX_POPUPS: usize = 3;
/// How soon a failed close is tried again.
const CLOSE_RETRY: Duration = Duration::from_secs(10);
pub const STATE_EVENT: &str = "service-states";

/// Best-effort pause. Not confirmed: some players (Web Audio, auto-advance)
/// may ignore it. Test each service in M0 and use `close` where it fails.
const PAUSE_MEDIA: &str =
    "document.querySelectorAll('video,audio').forEach(function(m){try{m.pause()}catch(e){}});";

static POPUP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Default)]
pub struct Hub {
    ops: tauri::async_runtime::Mutex<()>,
    inner: Mutex<Inner>,
    /// Wakes the eviction task when a deadline is added or changed.
    wake: Notify,
}

#[derive(Default)]
struct Inner {
    /// Service currently shown in the content rectangle.
    active: Option<String>,
    /// Services whose web view exists as far as we know.
    alive: HashSet<String>,
    /// Paused, hidden services and when each is to be destroyed.
    warm: HashMap<String, Warm>,
    /// Hidden services left playing audio, and since when.
    background: HashMap<String, Instant>,
    /// Where to reopen a service. Already stripped by `Service::safe_url`.
    /// In memory only in this starter; M1 moves it to SQLite.
    last_url: HashMap<String, Url>,
    /// Hosts a service tried to reach that are not on its allow-list.
    off_list: HashMap<String, BTreeSet<String>>,
    /// Sign-in popup windows opened by each service.
    popups: HashMap<String, Vec<String>>,
    /// Last lifecycle failure per service, for the UI.
    errors: HashMap<String, String>,
}

#[derive(Clone, Copy)]
struct Warm {
    parked_at: Instant,
    deadline: Instant,
}

// ---------------------------------------------------------------------------
// Types sent to the shell UI
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceInfo {
    id: String,
    name: String,
    short: String,
    kind: Kind,
    backend: Backend,
    background: Background,
    has_search: bool,
    notes: Option<String>,
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    /// No web view exists. Costs nothing.
    Absent,
    /// Visible in the content rectangle.
    Active,
    /// Hidden, pause requested; destroyed when `closes_in_seconds` runs out.
    Warm,
    /// Hidden and left playing (keep-playing services).
    Background,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ServiceState {
    id: String,
    status: Status,
    closes_in_seconds: Option<u64>,
    off_list_hosts: Vec<String>,
    error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Opened {
    Embedded,
    External,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    Back,
    Forward,
    Reload,
    Home,
}

// ---------------------------------------------------------------------------
// Commands (granted to the `main` web view only; see capabilities/main.json)
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn list_services() -> Vec<ServiceInfo> {
    registry()
        .services
        .iter()
        .map(|s| ServiceInfo {
            id: s.id.clone(),
            name: s.name.clone(),
            short: s
                .short
                .clone()
                .unwrap_or_else(|| s.name.chars().take(1).collect()),
            kind: s.kind,
            backend: s.backend,
            background: s.background,
            has_search: s.search.is_some(),
            notes: s.notes.clone(),
        })
        .collect()
}

#[tauri::command]
pub fn service_states(app: AppHandle) -> Vec<ServiceState> {
    snapshot(&app)
}

#[tauri::command]
pub async fn open_service(app: AppHandle, id: String) -> Result<Opened, String> {
    let svc = service(&id)?;
    if svc.backend == Backend::External {
        app.opener()
            .open_url(svc.home.as_str(), None::<&str>)
            .map_err(err)?;
        return Ok(Opened::External);
    }
    let hub = app.state::<Hub>();
    let _op = hub.ops.lock().await;
    activate(&app, svc, None)?;
    Ok(Opened::Embedded)
}

/// Back to the shell's own Home screen. Background audio keeps playing.
#[tauri::command]
pub async fn show_home(app: AppHandle) -> Result<(), String> {
    let hub = app.state::<Hub>();
    let _op = hub.ops.lock().await;
    retire_others(&app, None);
    hub.inner.lock().unwrap().active = None;
    settle(&app);
    Ok(())
}

/// Destroy a service's web view now. Its profile (cookies, sign-in) stays on disk.
#[tauri::command]
pub async fn close_service(app: AppHandle, id: String) -> Result<(), String> {
    let svc = service(&id)?;
    let hub = app.state::<Hub>();
    let _op = hub.ops.lock().await;
    let result = destroy(&app, svc);
    settle(&app);
    result
}

#[tauri::command]
pub async fn service_action(app: AppHandle, id: String, action: Action) -> Result<(), String> {
    let svc = service(&id)?;
    let hub = app.state::<Hub>();
    let _op = hub.ops.lock().await;
    let wv = app
        .get_webview(&svc.label())
        .ok_or_else(|| format!("{id} is not open"))?;
    match action {
        Action::Back => wv.eval("history.back()").map_err(err),
        Action::Forward => wv.eval("history.forward()").map_err(err),
        Action::Reload => wv.reload().map_err(err),
        Action::Home => wv.navigate(svc.home_url()).map_err(err),
    }
}

/// Open the service's own search page for `query`, creating the web view if needed.
#[tauri::command]
pub async fn search_service(app: AppHandle, id: String, query: String) -> Result<(), String> {
    let svc = service(&id)?;
    if svc.backend == Backend::External {
        return Err(format!("{id} opens in the browser; search it there"));
    }
    let query = query.trim();
    if query.is_empty() || query.len() > 200 {
        return Err("search text must be 1 to 200 characters".into());
    }
    let target = svc
        .search_url(query)
        .ok_or_else(|| format!("{id} has no search template"))?;

    let hub = app.state::<Hub>();
    let _op = hub.ops.lock().await;
    activate(&app, svc, Some(target))
}

/// The labelled fallback: hand the service (at its current page when known)
/// to the user's default browser. The embedded view is destroyed so the same
/// title is not left playing in two places. The hub cannot see or control
/// what happens in the browser.
#[tauri::command]
pub async fn open_externally(app: AppHandle, id: String) -> Result<(), String> {
    let svc = service(&id)?;
    let hub = app.state::<Hub>();
    let _op = hub.ops.lock().await;

    let current = app
        .get_webview(&svc.label())
        .and_then(|wv| wv.url().ok())
        .and_then(|u| svc.safe_url(&u));
    let target = current.unwrap_or_else(|| svc.home_url());
    app.opener()
        .open_url(target.as_str(), None::<&str>)
        .map_err(err)?;

    let result = destroy(&app, svc);
    settle(&app);
    result
}

// ---------------------------------------------------------------------------
// Setup: keep the active view sized to the window; evict on deadlines
// ---------------------------------------------------------------------------

pub fn install(app: &AppHandle) {
    if let Some(window) = app.get_window(MAIN) {
        let handle = app.clone();
        window.on_window_event(move |event| {
            if matches!(
                event,
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }
            ) {
                relayout(&handle);
            }
        });
    }

    // Sleeps until the earliest warm deadline. With nothing warm it waits on
    // the notifier and uses no CPU at all.
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let hub = handle.state::<Hub>();
        loop {
            let next = hub
                .inner
                .lock()
                .unwrap()
                .warm
                .values()
                .map(|w| w.deadline)
                .min();
            match next {
                None => hub.wake.notified().await,
                Some(at) => {
                    let woken = tokio::time::timeout_at(at.into(), hub.wake.notified()).await;
                    if woken.is_err() {
                        evict_due(&handle).await;
                    }
                }
            }
        }
    });
}

fn relayout(app: &AppHandle) {
    let active = app.state::<Hub>().inner.lock().unwrap().active.clone();
    let Some(id) = active else { return };
    let (Some(window), Some(wv)) = (
        app.get_window(MAIN),
        app.get_webview(&format!("{LABEL_PREFIX}{id}")),
    ) else {
        return;
    };
    if let Ok((pos, size)) = content_rect(&window) {
        let _ = wv.set_position(pos);
        let _ = wv.set_size(size);
    }
}

async fn evict_due(app: &AppHandle) {
    let hub = app.state::<Hub>();
    let _op = hub.ops.lock().await;
    let reg = registry();
    let now = Instant::now();

    let due: Vec<String> = {
        let inner = hub.inner.lock().unwrap();
        inner
            .warm
            .iter()
            .filter(|(_, w)| w.deadline <= now)
            .map(|(id, _)| id.clone())
            .collect()
    };
    for id in &due {
        match reg.get(id) {
            // A failed close re-arms its own retry deadline inside `destroy`.
            Some(svc) => {
                let _ = destroy(app, svc);
            }
            None => {
                hub.inner.lock().unwrap().warm.remove(id);
            }
        }
    }
    if !due.is_empty() {
        emit_states(app);
    }
}

// ---------------------------------------------------------------------------
// Lifecycle. Callers hold `Hub::ops`.
// ---------------------------------------------------------------------------

/// Show `svc` (creating it if needed), then retire everything else and
/// enforce the caps. If showing fails, no other service has been touched.
fn activate(app: &AppHandle, svc: &'static Service, target: Option<Url>) -> Result<(), String> {
    let hub = app.state::<Hub>();
    let window = main_window(app)?;
    let (pos, size) = content_rect(&window)?;

    if let Err(e) = show_or_create(app, &window, svc, target, pos, size) {
        hub.inner
            .lock()
            .unwrap()
            .errors
            .insert(svc.id.clone(), format!("could not open: {e}"));
        emit_states(app);
        return Err(e);
    }

    {
        let mut inner = hub.inner.lock().unwrap();
        inner.active = Some(svc.id.clone());
        inner.alive.insert(svc.id.clone());
        inner.warm.remove(&svc.id);
        inner.background.remove(&svc.id);
        inner.errors.remove(&svc.id);
    }
    retire_others(app, Some(svc));
    settle(app);
    Ok(())
}

/// Apply each other service's background policy. `opening` is the service
/// now on screen, or `None` when returning to the shell's Home.
fn retire_others(app: &AppHandle, opening: Option<&Service>) {
    let reg = registry();
    let hub = app.state::<Hub>();

    for (label, wv) in app.webviews() {
        let Some(id) = label.strip_prefix(LABEL_PREFIX) else {
            continue;
        };
        if opening.is_some_and(|s| s.id == id) {
            continue;
        }
        let Some(svc) = reg.get(id) else {
            let _ = wv.close();
            continue;
        };
        // Already parked: leave its deadline alone.
        if hub.inner.lock().unwrap().warm.contains_key(id) {
            continue;
        }
        match svc.background {
            Background::Close => {
                let _ = destroy(app, svc);
            }
            Background::PauseThenClose => park(app, svc, &wv),
            Background::KeepPlaying => {
                let exclusive = if opening.is_some() {
                    reg.defaults.exclusive_audio
                } else {
                    ExclusiveAudio::Off // going Home never interrupts music
                };
                match exclusive {
                    ExclusiveAudio::Pause => park(app, svc, &wv),
                    ExclusiveAudio::Close => {
                        let _ = destroy(app, svc);
                    }
                    ExclusiveAudio::Off => keep_in_background(app, svc, &wv),
                }
            }
        }
    }
}

/// Pause, hide and put on the eviction clock. If the pause cannot even be
/// issued, or the view will not hide, destroy it instead.
fn park(app: &AppHandle, svc: &Service, wv: &Webview) {
    remember_url(app, svc, wv);
    if wv.eval(PAUSE_MEDIA).is_err() || wv.hide().is_err() {
        let _ = destroy(app, svc);
        return;
    }
    let now = Instant::now();
    let hub = app.state::<Hub>();
    let mut inner = hub.inner.lock().unwrap();
    inner.background.remove(&svc.id);
    if inner.active.as_deref() == Some(svc.id.as_str()) {
        inner.active = None;
    }
    inner.warm.insert(
        svc.id.clone(),
        Warm {
            parked_at: now,
            deadline: now + svc.warm(&registry().defaults),
        },
    );
}

fn keep_in_background(app: &AppHandle, svc: &Service, wv: &Webview) {
    if wv.hide().is_err() {
        let _ = destroy(app, svc);
        return;
    }
    let hub = app.state::<Hub>();
    let mut inner = hub.inner.lock().unwrap();
    if inner.active.as_deref() == Some(svc.id.as_str()) {
        inner.active = None;
    }
    inner
        .background
        .entry(svc.id.clone())
        .or_insert_with(Instant::now);
}

/// Enforce the hard caps: newest parked views survive, older ones go.
fn enforce_caps(app: &AppHandle) {
    let reg = registry();
    let hub = app.state::<Hub>();

    let (extra_warm, extra_background) = {
        let inner = hub.inner.lock().unwrap();
        let mut warm: Vec<(Instant, String)> = inner
            .warm
            .iter()
            .map(|(id, w)| (w.parked_at, id.clone()))
            .collect();
        warm.sort();
        let cut = warm.len().saturating_sub(reg.defaults.max_warm);
        let mut background: Vec<(Instant, String)> = inner
            .background
            .iter()
            .map(|(id, since)| (*since, id.clone()))
            .collect();
        background.sort();
        let cut_bg = background.len().saturating_sub(MAX_BACKGROUND_AUDIO);
        (
            warm.into_iter()
                .take(cut)
                .map(|(_, id)| id)
                .collect::<Vec<_>>(),
            background
                .into_iter()
                .take(cut_bg)
                .map(|(_, id)| id)
                .collect::<Vec<_>>(),
        )
    };
    for id in extra_warm.iter().chain(extra_background.iter()) {
        if let Some(svc) = reg.get(id) {
            let _ = destroy(app, svc);
        }
    }
}

/// After any transition: enforce caps, re-arm eviction, tell the UI.
fn settle(app: &AppHandle) {
    enforce_caps(app);
    app.state::<Hub>().wake.notify_one();
    emit_states(app);
}

fn show_or_create(
    app: &AppHandle,
    window: &Window,
    svc: &'static Service,
    target: Option<Url>,
    pos: LogicalPosition<f64>,
    size: LogicalSize<f64>,
) -> Result<(), String> {
    if let Some(wv) = app.get_webview(&svc.label()) {
        wv.set_position(pos).map_err(err)?;
        wv.set_size(size).map_err(err)?;
        if let Some(url) = target {
            wv.navigate(url).map_err(err)?;
        }
        wv.show().map_err(err)?;
        wv.set_focus().map_err(err)?;
        return Ok(());
    }

    let start = target
        .or_else(|| {
            let hub = app.state::<Hub>();
            let inner = hub.inner.lock().unwrap();
            inner.last_url.get(&svc.id).cloned()
        })
        .unwrap_or_else(|| svc.home_url());

    window
        .add_child(service_webview(app, svc, start), pos, size)
        .map_err(err)?;
    Ok(())
}

fn service_webview(
    app: &AppHandle,
    svc: &'static Service,
    start: Url,
) -> WebviewBuilder<tauri::Wry> {
    let policy = registry().defaults.navigation_policy;
    let nav_app = app.clone();
    let popup_app = app.clone();

    #[allow(unused_mut)]
    let mut builder = WebviewBuilder::new(svc.label(), WebviewUrl::External(start))
        // Per-service cookies and storage. One API on both platforms since
        // Tauri 2.13: a WKWebsiteDataStore on macOS 14+, a named WebView2
        // profile on Windows.
        .profile_identifier(svc.profile_id())
        .on_navigation(move |url| {
            if svc.allows(url) || is_inert(url) {
                return true;
            }
            note_off_list(&nav_app, svc, url);
            // `log` lets it through so M0 results are not distorted by a
            // short allow-list. `enforce` blocks it. Note: on macOS this
            // handler also fires for iframes (wry 0.58), so `enforce` there
            // blocks third-party frames too. On Windows it is main-frame only.
            policy == NavigationPolicy::Log
        })
        // window.open(): sign-in and payment popups. Opened as a separate
        // window that inherits the opener's configuration (and so its
        // profile). It matches no capability, so it has no IPC. It is
        // tracked and closed together with its service.
        .on_new_window(move |url, features| open_popup(&popup_app, svc, policy, url, features));

    // Only if M0 shows the default WKWebView agent is rejected, and only a
    // truthful Safari/WebKit string. Never claim to be another engine.
    #[cfg(target_os = "macos")]
    if let Some(ua) = svc.user_agent_mac.as_deref() {
        builder = builder.user_agent(ua);
    }

    builder
}

fn open_popup(
    app: &AppHandle,
    svc: &'static Service,
    policy: NavigationPolicy,
    url: Url,
    features: tauri::webview::NewWindowFeatures,
) -> NewWindowResponse<tauri::Wry> {
    if !(svc.allows(&url) || is_inert(&url)) {
        note_off_list(app, svc, &url);
        if policy == NavigationPolicy::Enforce {
            return NewWindowResponse::Deny;
        }
    }

    // Forget popups the user already closed, then apply the limit.
    let known: Vec<String> = app
        .state::<Hub>()
        .inner
        .lock()
        .unwrap()
        .popups
        .get(&svc.id)
        .cloned()
        .unwrap_or_default();
    let open: Vec<String> = known
        .into_iter()
        .filter(|label| app.get_webview_window(label).is_some())
        .collect();
    if open.len() >= MAX_POPUPS {
        eprintln!("[{}] popup refused: {MAX_POPUPS} already open", svc.id);
        return NewWindowResponse::Deny;
    }

    let label = format!("popup-{}", POPUP_SEQ.fetch_add(1, Ordering::Relaxed));
    let built = WebviewWindowBuilder::new(
        app,
        label.clone(),
        WebviewUrl::External("about:blank".parse().expect("static url")),
    )
    .window_features(features)
    .title(format!("{} sign-in", svc.name))
    .build();

    match built {
        Ok(window) => {
            let mut open = open;
            open.push(label);
            app.state::<Hub>()
                .inner
                .lock()
                .unwrap()
                .popups
                .insert(svc.id.clone(), open);
            NewWindowResponse::Create { window }
        }
        Err(e) => {
            eprintln!("[{}] could not open popup: {e}", svc.id);
            NewWindowResponse::Deny
        }
    }
}

/// Destroy a service's web view and its popups.
///
/// State is only updated to "released" when `close()` returned Ok. If it
/// fails, the view is hidden as a fallback, the failure is recorded for the
/// UI, and a retry is scheduled.
fn destroy(app: &AppHandle, svc: &Service) -> Result<(), String> {
    let hub = app.state::<Hub>();

    let popups = hub
        .inner
        .lock()
        .unwrap()
        .popups
        .remove(&svc.id)
        .unwrap_or_default();
    for label in popups {
        if let Some(win) = app.get_webview_window(&label) {
            let _ = win.close();
        }
    }

    if let Some(wv) = app.get_webview(&svc.label()) {
        remember_url(app, svc, &wv);
        if let Err(e) = wv.close() {
            let _ = wv.eval(PAUSE_MEDIA);
            let _ = wv.hide();
            let message = format!("close failed, will retry: {e}");
            eprintln!("[{}] {message}", svc.id);
            let now = Instant::now();
            let mut inner = hub.inner.lock().unwrap();
            if inner.active.as_deref() == Some(svc.id.as_str()) {
                inner.active = None;
            }
            inner.background.remove(&svc.id);
            let parked_at = inner.warm.get(&svc.id).map_or(now, |w| w.parked_at);
            inner.warm.insert(
                svc.id.clone(),
                Warm {
                    parked_at,
                    deadline: now + CLOSE_RETRY,
                },
            );
            inner.errors.insert(svc.id.clone(), message.clone());
            drop(inner);
            hub.wake.notify_one();
            return Err(message);
        }
    }

    let mut inner = hub.inner.lock().unwrap();
    inner.alive.remove(&svc.id);
    inner.warm.remove(&svc.id);
    inner.background.remove(&svc.id);
    inner.errors.remove(&svc.id);
    if inner.active.as_deref() == Some(svc.id.as_str()) {
        inner.active = None;
    }
    Ok(())
}

/// Read the page's current URL from the web view and keep its stripped
/// form. Unlike `on_navigation`, this also reflects single-page-app route
/// changes (history.pushState), which is how most of these services move
/// between pages.
fn remember_url(app: &AppHandle, svc: &Service, wv: &Webview) {
    let Ok(url) = wv.url() else { return };
    let Some(safe) = svc.safe_url(&url) else {
        return;
    };
    app.state::<Hub>()
        .inner
        .lock()
        .unwrap()
        .last_url
        .insert(svc.id.clone(), safe);
}

fn note_off_list(app: &AppHandle, svc: &Service, url: &Url) {
    let Some(host) = url.host_str() else { return };
    let fresh = app
        .state::<Hub>()
        .inner
        .lock()
        .unwrap()
        .off_list
        .entry(svc.id.clone())
        .or_default()
        .insert(host.to_string());
    if fresh {
        eprintln!("[{}] off-list host: {host}", svc.id);
        emit_states(app);
    }
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

fn service(id: &str) -> Result<&'static Service, String> {
    registry()
        .get(id)
        .ok_or_else(|| format!("unknown service: {id}"))
}

fn main_window(app: &AppHandle) -> Result<Window, String> {
    app.get_window(MAIN)
        .ok_or_else(|| "main window is missing".to_string())
}

fn content_rect(window: &Window) -> Result<(LogicalPosition<f64>, LogicalSize<f64>), String> {
    let scale = window.scale_factor().map_err(err)?;
    let size = window.inner_size().map_err(err)?.to_logical::<f64>(scale);
    Ok((
        LogicalPosition::new(RAIL_W, TOP_H),
        LogicalSize::new(
            (size.width - RAIL_W).max(MIN_SIDE),
            (size.height - TOP_H).max(MIN_SIDE),
        ),
    ))
}

/// Schemes that carry no network destination of their own.
fn is_inert(url: &Url) -> bool {
    matches!(url.scheme(), "about" | "blob")
}

fn snapshot(app: &AppHandle) -> Vec<ServiceState> {
    let reg = registry();
    let hub = app.state::<Hub>();
    let inner = hub.inner.lock().unwrap();
    let now = Instant::now();
    reg.services
        .iter()
        .map(|svc| {
            let warm = inner.warm.get(&svc.id);
            let status = if !inner.alive.contains(&svc.id) {
                Status::Absent
            } else if inner.active.as_deref() == Some(svc.id.as_str()) {
                Status::Active
            } else if warm.is_some() {
                Status::Warm
            } else {
                Status::Background
            };
            ServiceState {
                id: svc.id.clone(),
                status,
                closes_in_seconds: match (status, warm) {
                    (Status::Warm, Some(w)) => {
                        Some(w.deadline.saturating_duration_since(now).as_secs())
                    }
                    _ => None,
                },
                off_list_hosts: inner
                    .off_list
                    .get(&svc.id)
                    .map(|hosts| hosts.iter().cloned().collect())
                    .unwrap_or_default(),
                error: inner.errors.get(&svc.id).cloned(),
            }
        })
        .collect()
}

fn emit_states(app: &AppHandle) {
    let _ = app.emit_to(MAIN, STATE_EVENT, snapshot(app));
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
