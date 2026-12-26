//! Composition of the service hub: `rightkit-media-services` (G2, the lifecycle model) driving
//! `rightkit-content-views` (G1, the embedded views) inside the main window. The registry is this
//! app's configuration (`resources/services.json`), compiled in. Everything here is wiring: the
//! decisions are the model's.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use rightkit_content_views::{
    store_id, Color, ContentViews, OriginPolicy, ProfileSlot, Rect, ViewBackground, ViewHooks,
    ViewSpec, ViewsConfig,
};
use rightkit_media_services::{
    recordable, Backend, Background, Hub, HubState, NavigationPolicy, Opened, Registry, Service,
    ServiceHost, ServiceInfo,
};
use serde::Deserialize;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, Wry};
use tokio::sync::Notify;
use url::Url;

use crate::player::Player;
use crate::{locked, note};

pub const MAIN: &str = "main";
/// Labels of the service pages. No capability names it, so a page gets no command.
pub(crate) const VIEW_PREFIX: &str = "svc-";
/// Under a page until it paints: the colours of the app's own page area (`--color-bg`), by the scheme the page is told.
pub const BACKGROUND: ViewBackground = ViewBackground {
    light: Color(0xff, 0xff, 0xff, 0xff),
    dark: Color(0x0a, 0x09, 0x08, 0xff),
};
pub const STATE_EVENT: &str = "service-states";
/// A page outside the service's allow-list was refused.
const BLOCKED_EVENT: &str = "service-blocked";
/// A service page started or finished loading, for the unoccluded title-bar progress indicator.
const LOADING_EVENT: &str = "service-loading";
/// A service page's video entered or left HTML5 fullscreen; the host hides its title bar and enters OS fullscreen.
const FULLSCREEN_EVENT: &str = "service-fullscreen";
const SERVICES_JSON: &str = include_str!("../resources/services.json");
/// How often OS memory pressure is checked while at least one warm view exists (0 wakeups when none exist).
const MEMORY_POLL: std::time::Duration = std::time::Duration::from_secs(15);
/// macOS WKWebView has no script-freeze API, so cap warm views tighter there until unified-RAM footprint allows more.
#[cfg(not(windows))]
const MAC_MAX_WARM: usize = 3;

/// The registry this app ships. Invalid configuration is a startup failure, which is the right time.
pub fn registry() -> Result<Registry, String> {
    Registry::parse(SERVICES_JSON).map_err(|e| e.to_string())
}

pub struct Services {
    /// One lifecycle operation at a time: a click cannot race eviction.
    ops: tauri::async_runtime::Mutex<()>,
    /// Held across main-thread work (creating a view) by whoever holds `ops`, so the main thread never waits for it.
    hub: Mutex<Hub>,
    views: ContentViews<Wry>,
    /// Where the UI's content area is, in window logical pixels.
    rect: Mutex<Option<Rect>>,
    /// An app overlay (menu, dialog) is open over the content area: the service view is hidden.
    overlay: AtomicBool,
    /// Active service page currently has an HTML5 fullscreen element.
    fullscreen: AtomicBool,
    /// Per-run navigation policy override (`None` uses the registry default `enforce`; never persisted across restarts).
    nav_policy_override: Mutex<Option<NavigationPolicy>>,
    wake: Notify,
    wake_mem: Notify,
    profiles_dir: PathBuf,
    last_urls_file: PathBuf,
    /// Host names only, never a path or a query: sign-in addresses carry secrets.
    off_list_file: PathBuf,
    user_agent: Option<String>,
    /// The address refused last, kept in memory only, for "open it in the browser".
    blocked: Mutex<Option<Url>>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    Back,
    Forward,
    Reload,
    Home,
}

/// The adapter the model drives: surface work on the views, native stop through the player.
struct Host<'a> {
    views: &'a ContentViews<Wry>,
    rect: Rect,
    profiles_dir: &'a PathBuf,
    policy: NavigationPolicy,
    user_agent: Option<String>,
    player: Option<&'a Player>,
}

impl ServiceHost for Host<'_> {
    fn create(&mut self, svc: &Service, url: &Url) -> Result<(), String> {
        let allow_svc = svc.clone();
        // Start cold views on `about:blank` while `main_guard` strips Tauri's injected scripts, then navigate once to
        // `url`. Avoids starting and aborting a remote HTTPS handshake on every cold open.
        let blank = Url::parse("about:blank").map_err(|e| e.to_string())?;
        let spec = ViewSpec {
            key: svc.id.clone(),
            url: blank,
            profile: profile_slot(self.profiles_dir, svc),
            allow: Arc::new(move |u: &Url| allow_svc.allows(u)),
            policy: match self.policy {
                NavigationPolicy::Log => OriginPolicy::Log,
                NavigationPolicy::Enforce => OriginPolicy::Enforce,
            },
            user_agent: self.user_agent.clone(),
            popup_title: format!("{} sign-in", svc.name),
            background: Some(BACKGROUND),
        };
        crate::main_guard::hold_first_page_for(self.views.label(&svc.id), url.clone());
        self.views.create(spec, self.rect)
    }
    fn exists(&self, svc: &Service) -> bool {
        self.views.exists(&svc.id)
    }
    fn show(&mut self, svc: &Service, url: Option<&Url>) -> Result<(), String> {
        self.views.show(&svc.id, self.rect, url)
    }
    fn hide(&mut self, svc: &Service) -> Result<(), String> {
        self.views.hide(&svc.id)
    }
    fn request_pause(&mut self, svc: &Service) -> Result<(), String> {
        self.views.request_pause(&svc.id)
    }
    fn suspend(&mut self, svc: &Service) -> Result<(), String> {
        self.views.suspend(&svc.id)
    }
    fn busy(&self, svc: &Service) -> bool {
        self.views.popup_open(&svc.id)
    }
    fn close(&mut self, svc: &Service) -> Result<(), String> {
        self.views.close(&svc.id)
    }
    fn current_url(&self, svc: &Service) -> Option<Url> {
        self.views.current_url(&svc.id)
    }
    fn stop_native(&mut self) -> Result<(), String> {
        match self.player {
            Some(p) => p.stop_for_service(),
            None => Ok(()),
        }
    }
}

/// What a service page is told the browser is. Windows' web view already sends Edge's own name and version.
fn user_agent(hub: &Hub) -> Option<String> {
    let template = hub.registry().defaults.user_agent_mac.as_deref()?;
    with_safari(template, &safari_version()?)
}

/// The template with Safari's version in it, when that is a version and nothing else.
fn with_safari(template: &str, version: &str) -> Option<String> {
    let plain = version.starts_with(|c: char| c.is_ascii_digit())
        && version.chars().all(|c| c.is_ascii_digit() || c == '.');
    plain.then(|| template.replace("{safari}", version))
}

/// The installed Safari's version, which is the web view's own engine.
#[cfg(target_os = "macos")]
fn safari_version() -> Option<String> {
    let info = plist::Value::from_file("/Applications/Safari.app/Contents/Info.plist");
    info.ok()?
        .as_dictionary()?
        .get("CFBundleShortVersionString")?
        .as_string()
        .map(str::to_owned)
}

#[cfg(not(target_os = "macos"))]
fn safari_version() -> Option<String> {
    None
}

/// The name a profile is stored under. The shared Google profile began as YouTube's own, and another name would be an
/// empty profile: everyone would be signed out.
fn stored_as(profile_key: &str) -> &str {
    match profile_key {
        "google" => "youtube",
        other => other,
    }
}

fn profile_slot(dir: &Path, svc: &Service) -> ProfileSlot {
    let key = stored_as(svc.profile_key());
    ProfileSlot {
        data_dir: dir.join(key),
        store_id: store_id(key),
    }
}

impl Services {
    pub fn new(app: &AppHandle, data_root: &std::path::Path) -> Result<Self, String> {
        let profiles_dir = data_root.join("profiles");
        rightkit_fs::ensure_private_dir(&profiles_dir).map_err(|e| e.to_string())?;
        let last_urls_file = data_root.join("shell").join("last-places.json");
        let off_list_file = data_root.join("shell").join("off-list-hosts.json");
        let registry = registry()?;
        let mut hub = Hub::new(registry);
        #[cfg(not(windows))]
        hub.set_limits(None, Some(MAC_MAX_WARM));
        if let Ok(text) = std::fs::read_to_string(&off_list_file) {
            if let Ok(seen) = serde_json::from_str(&text) {
                hub.restore_off_list(seen);
            }
        }
        if let Ok(text) = std::fs::read_to_string(&last_urls_file) {
            if let Ok(map) =
                serde_json::from_str::<std::collections::BTreeMap<String, String>>(&text)
            {
                hub.restore_last_urls(
                    map.into_iter()
                        .filter_map(|(k, v)| Url::parse(&v).ok().map(|u| (k, u))),
                );
            }
        }
        let off_app = app.clone();
        let title_app = app.clone();
        let gone_app = app.clone();
        let hooks = ViewHooks {
            // Both hooks run on the main thread, so the model is only touched from a task (see `hub`).
            on_off_list: Arc::new(move |key, url, closed| {
                let (app, key, url) = (off_app.clone(), key.to_owned(), url.clone());
                tauri::async_runtime::spawn(async move {
                    let services = app.state::<Services>();
                    let (fresh, refused) = {
                        let mut hub = locked(&services.hub);
                        let policy = services.effective_policy(&hub);
                        (
                            hub.note_off_list(&key, &url),
                            policy == NavigationPolicy::Enforce,
                        )
                    };
                    if let (true, Some(host)) = (refused, url.host_str()) {
                        let blocked = json!({
                            "id": key, "host": host, "canOpen": url.scheme() == "https",
                        });
                        *locked(&services.blocked) = Some(url.clone());
                        note(
                            "tell the page was refused",
                            app.emit_to(MAIN, BLOCKED_EVENT, blocked),
                        );
                    }
                    if closed {
                        locked(&services.hub).view_gone(&key);
                    }
                    if fresh {
                        services.persist_off_list();
                    }
                    if fresh || closed {
                        services.emit(&app);
                    }
                });
            }),
            on_title: Arc::new(move |key, title| {
                record_opened(&title_app, key, title);
            }),
            on_still_running: Arc::new(|key| {
                eprintln!("playright: {key} would not freeze: it stays paused and hidden");
            }),
            on_gone: Arc::new(move |key| {
                let services = gone_app.state::<Services>();
                locked(&services.hub).view_gone(key);
                services.emit(&gone_app);
            }),
        };
        let user_agent = user_agent(&hub);
        Ok(Self {
            user_agent,
            blocked: Mutex::new(None),
            ops: tauri::async_runtime::Mutex::new(()),
            hub: Mutex::new(hub),
            views: ContentViews::new(
                app.clone(),
                ViewsConfig {
                    parent: MAIN.into(),
                    prefix: VIEW_PREFIX.into(),
                    popup_prefix: "popup-".into(),
                    max_popups: 3,
                },
                hooks,
            ),
            rect: Mutex::new(None),
            overlay: AtomicBool::new(false),
            fullscreen: AtomicBool::new(false),
            nav_policy_override: Mutex::new(None),
            wake: Notify::new(),
            wake_mem: Notify::new(),
            profiles_dir,
            last_urls_file,
            off_list_file,
        })
    }

    pub fn user_agent(&self) -> Option<String> {
        self.user_agent.clone()
    }

    pub fn infos(&self) -> Vec<ServiceInfo> {
        locked(&self.hub).infos()
    }

    pub fn snapshot(&self) -> HubState {
        locked(&self.hub).snapshot(Instant::now())
    }

    pub fn emit(&self, app: &AppHandle) {
        note(
            "emit service states",
            app.emit_to(MAIN, STATE_EVENT, self.snapshot()),
        );
    }

    pub fn service(&self, id: &str) -> Result<Service, String> {
        locked(&self.hub)
            .registry()
            .get(id)
            .cloned()
            .ok_or_else(|| format!("unknown service: {id}"))
    }

    fn rect(&self) -> Result<Rect, String> {
        let (w, h) = self.views.parent_size()?;
        let rect = locked(&self.rect).unwrap_or(Rect {
            x: 72.0,
            y: 48.0,
            width: w - 72.0,
            height: h - 48.0,
        });
        Ok(rect.clamped(w, h))
    }

    fn effective_policy(&self, hub: &Hub) -> NavigationPolicy {
        locked(&self.nav_policy_override).unwrap_or(hub.registry().defaults.navigation_policy)
    }

    pub fn navigation_policy(&self) -> NavigationPolicy {
        let hub = locked(&self.hub);
        self.effective_policy(&hub)
    }

    /// Per-run override for qualifying a new service (`log` records off-list hosts without blocking). Never persisted.
    pub fn set_navigation_policy(&self, enforce: bool) -> NavigationPolicy {
        let next = if enforce {
            NavigationPolicy::Enforce
        } else {
            NavigationPolicy::Log
        };
        *locked(&self.nav_policy_override) = Some(next);
        next
    }

    /// Emit whether a service page is currently loading, for the unoccluded title-bar progress bar.
    pub fn emit_loading(app: &AppHandle, id: &str, loading: bool) {
        note(
            "emit service loading",
            app.emit_to(MAIN, LOADING_EVENT, json!({ "id": id, "loading": loading })),
        );
    }

    /// Reveal a cold service view once its page finishes loading (or after the progressive reveal deadline), if it is
    /// still the active service and no overlay covers the content area.
    pub fn reveal_if_active(app: &AppHandle, id: &str) {
        let app = app.clone();
        let id = id.to_owned();
        tauri::async_runtime::spawn(async move {
            let Some(services) = app.try_state::<Services>() else {
                return;
            };
            let _op = services.ops.lock().await;
            if services.overlay.load(Ordering::SeqCst) {
                return;
            }
            if locked(&services.hub).active() != Some(id.as_str()) {
                return;
            }
            let label = services.views.label(&id);
            let Some(wv) = app.get_webview(&label) else {
                return;
            };
            if let Ok(rect) = services.rect() {
                note(
                    "place revealed service view",
                    services.views.set_rect(&id, rect),
                );
            }
            note("show revealed service view", wv.show());
            note("focus revealed service view", wv.set_focus());
        });
    }

    /// Sync an embedded service page's HTML5 fullscreen element with the host window and title bar.
    pub fn set_service_fullscreen(app: &AppHandle, id: &str, full: bool) {
        let app = app.clone();
        let id = id.to_owned();
        tauri::async_runtime::spawn(async move {
            let Some(services) = app.try_state::<Services>() else {
                return;
            };
            if full && locked(&services.hub).active() != Some(id.as_str()) {
                return;
            }
            services.apply_fullscreen(&app, full);
        });
    }

    fn apply_fullscreen(&self, app: &AppHandle, full: bool) {
        if self.fullscreen.swap(full, Ordering::SeqCst) == full && !full {
            return;
        }
        if let Some(window) = app.get_window(MAIN) {
            if full || window.is_fullscreen().unwrap_or(false) {
                note("toggle service fullscreen", window.set_fullscreen(full));
            }
        }
        note(
            "emit service fullscreen",
            app.emit_to(MAIN, FULLSCREEN_EVENT, full),
        );
    }

    /// Run one model operation with the adapter. Callers hold `ops`.
    fn with_host<T>(
        &self,
        app: &AppHandle,
        f: impl FnOnce(&mut Hub, &mut dyn ServiceHost) -> T,
    ) -> Result<T, String> {
        let rect = self.rect()?;
        let player = app.try_state::<Player>();
        let mut hub = locked(&self.hub);
        let policy = self.effective_policy(&hub);
        let mut host = Host {
            views: &self.views,
            rect,
            profiles_dir: &self.profiles_dir,
            policy,
            user_agent: self.user_agent.clone(),
            player: player.as_deref(),
        };
        Ok(f(&mut hub, &mut host))
    }

    fn settle(&self, app: &AppHandle) {
        self.wake.notify_one();
        self.wake_mem.notify_one();
        self.persist_places();
        self.emit(app);
    }

    /// Written under the lock, so the newest list is the one that stays.
    fn persist_off_list(&self) {
        let hub = locked(&self.hub);
        if let Ok(bytes) = serde_json::to_vec(hub.off_list()) {
            if let Some(dir) = self.off_list_file.parent() {
                note("create shell folder", rightkit_fs::ensure_private_dir(dir));
            }
            note(
                "save off-list hosts",
                rightkit_fs::atomic_write_private(&self.off_list_file, &bytes),
            );
        }
    }

    fn persist_places(&self) {
        let map: std::collections::BTreeMap<String, String> = locked(&self.hub)
            .last_urls()
            .into_iter()
            .map(|(k, v)| (k, v.to_string()))
            .collect();
        if let Ok(bytes) = serde_json::to_vec(&map) {
            if let Some(dir) = self.last_urls_file.parent() {
                note("create places folder", rightkit_fs::ensure_private_dir(dir));
            }
            note(
                "save last places",
                rightkit_fs::atomic_write_private(&self.last_urls_file, &bytes),
            );
        }
    }

    pub async fn open(
        &self,
        app: &AppHandle,
        id: &str,
        target: Option<Url>,
    ) -> Result<Opened, String> {
        let svc = self.service(id)?;
        if svc.backend == Backend::External {
            open_in_browser(app, &svc.home_url()?)?;
            return Ok(Opened::External);
        }
        let _op = self.ops.lock().await;
        if locked(&self.hub).active() != Some(id) {
            self.apply_fullscreen(app, false);
        }
        self.overlay.store(false, Ordering::SeqCst);
        let now = Instant::now();
        let result = self.with_host(app, |hub, host| hub.open(host, id, target, now))?;
        self.settle(app);
        result
    }

    pub async fn show_home(&self, app: &AppHandle) -> Result<(), String> {
        let _op = self.ops.lock().await;
        self.apply_fullscreen(app, false);
        let now = Instant::now();
        self.with_host(app, |hub, host| hub.show_home(host, now))?;
        self.settle(app);
        Ok(())
    }

    pub async fn close(&self, app: &AppHandle, id: &str) -> Result<(), String> {
        let _op = self.ops.lock().await;
        if locked(&self.hub).active() == Some(id) {
            self.apply_fullscreen(app, false);
        }
        let now = Instant::now();
        let result = self.with_host(app, |hub, host| hub.close(host, id, now))?;
        self.settle(app);
        result
    }

    /// Native playback asks for the foreground: every service view is closed first.
    pub async fn grant_native(&self, app: &AppHandle) -> Result<(), String> {
        let _op = self.ops.lock().await;
        self.apply_fullscreen(app, false);
        let now = Instant::now();
        let rect = self.rect()?;
        let result = {
            let mut hub = locked(&self.hub);
            let policy = self.effective_policy(&hub);
            let mut host = Host {
                views: &self.views,
                rect,
                profiles_dir: &self.profiles_dir,
                policy,
                user_agent: self.user_agent.clone(),
                player: None,
            };
            hub.grant_native(&mut host, now)
        };
        self.settle(app);
        result
    }

    /// Playback stops from the main thread too (a command, the tray), so the model hears of it in a task.
    pub fn native_ended(app: &AppHandle) {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let services = app.state::<Services>();
            locked(&services.hub).native_ended();
            services.emit(&app);
        });
    }

    pub async fn action(&self, id: &str, action: Action) -> Result<(), String> {
        let svc = self.service(id)?;
        let _op = self.ops.lock().await;
        match action {
            Action::Back => self.views.back(id),
            Action::Forward => self.views.forward(id),
            Action::Reload => self.views.reload(id),
            Action::Home => self.views.navigate(id, &svc.home_url()?),
        }
    }

    pub async fn search(&self, app: &AppHandle, id: &str, query: &str) -> Result<(), String> {
        let svc = self.service(id)?;
        let query = query.trim();
        if query.is_empty() || query.chars().count() > 200 {
            return Err("search text must be 1 to 200 characters".into());
        }
        let target = svc
            .search_url(query)
            .ok_or_else(|| format!("{id} has no search page"))?;
        if svc.backend == Backend::External {
            open_in_browser(app, &target)?;
            return Ok(());
        }
        self.open(app, id, Some(target)).await.map(|_| ())
    }

    /// Hand the service, at its current page when known, to the default browser, and release
    /// the embedded view so the same title is not left playing twice.
    pub async fn open_externally(&self, app: &AppHandle, id: &str) -> Result<(), String> {
        let svc = self.service(id)?;
        let current = self
            .views
            .current_url(id)
            .and_then(|u| svc.safe_url(&u))
            .or_else(|| locked(&self.hub).remembered(id).cloned());
        let target = match current {
            Some(url) => url,
            None => svc.home_url()?,
        };
        open_in_browser(app, &target)?;
        self.close(app, id).await
    }

    /// Open the page that was refused last in the default browser, when the person asks for it.
    pub fn open_blocked(&self, app: &AppHandle) -> Result<(), String> {
        let url = locked(&self.blocked)
            .take()
            .ok_or("there is no refused page to open")?;
        open_in_browser(app, &url)
    }

    /// Sign out of one service: its view is released and its profile's data cleared. A service that shares the profile
    /// is signed out with it, so its view is released first too.
    pub async fn reset_profile(&self, app: &AppHandle, id: &str) -> Result<(), String> {
        let svc = self.service(id)?;
        let sharing: Vec<String> = locked(&self.hub)
            .registry()
            .services
            .iter()
            .filter(|other| other.profile_key() == svc.profile_key())
            .map(|other| other.id.clone())
            .collect();
        for shared in &sharing {
            self.close(app, shared).await?;
        }
        let _op = self.ops.lock().await;
        let result = self
            .views
            .clear_profile(&svc.id, profile_slot(&self.profiles_dir, &svc));
        self.settle(app);
        result
    }

    /// The UI reports where its content area is. The visible service follows it.
    pub fn set_rect(&self, app: &AppHandle, rect: Rect) {
        *locked(&self.rect) = Some(rect);
        Self::place_active(app, false);
    }

    /// Put the visible service where the content area is now, or hide it under an overlay. The UI reports on the main
    /// thread, and an operation holds the model while it waits for that thread to create a view, so this waits its turn
    /// in a task. It reads the latest report when it runs, so reports cannot land out of order.
    /// `reveal` also shows and focuses it (an overlay closed); a moved content area must not take the focus.
    fn place_active(app: &AppHandle, reveal: bool) {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let services = app.state::<Services>();
            let _op = services.ops.lock().await;
            let active = locked(&services.hub).active().map(str::to_owned);
            let Some(id) = active else { return };
            let placed = if services.overlay.load(Ordering::SeqCst) {
                services.views.hide(&id)
            } else {
                services.rect().and_then(|rect| {
                    if reveal {
                        services.views.show(&id, rect, None)
                    } else {
                        services.views.set_rect(&id, rect)
                    }
                })
            };
            note("place the service view", placed);
        });
    }

    /// The window went to the tray, or came back. The service in front is hidden and frozen meanwhile, one that plays on in
    /// the background is left alone. An overlay that is open keeps the page hidden.
    pub fn window_shown(app: &AppHandle, shown: bool) {
        if shown {
            Self::place_active(app, true);
            return;
        }
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let services = app.state::<Services>();
            let _op = services.ops.lock().await;
            let active = locked(&services.hub).active().map(str::to_owned);
            let Some(svc) = active.and_then(|id| services.service(&id).ok()) else {
                return;
            };
            if svc.background != Background::KeepPlaying {
                note("freeze the service", services.views.suspend(&svc.id));
            }
        });
    }

    /// An app overlay opened or closed over the content area. HTML cannot draw above a native
    /// child view, so the visible service is hidden while an overlay is open.
    pub fn set_overlay(&self, app: &AppHandle, open: bool) {
        if self.overlay.swap(open, Ordering::SeqCst) != open {
            Self::place_active(app, true);
        }
    }

    /// The Mac tells only the app that a page's process ended.
    pub fn process_gone(app: &AppHandle, label: &str) {
        if let Some(services) = app.try_state::<Services>() {
            services.views.process_gone(label);
        }
    }

    /// Release every view (quit). Runs on the main thread: with an operation in flight it leaves the views to the process
    /// exit, because waiting for that operation would never end.
    pub fn close_all_now(&self, app: &AppHandle) {
        let Ok(_op) = self.ops.try_lock() else {
            return;
        };
        let now = Instant::now();
        note(
            "close services",
            self.with_host(app, |hub, host| hub.close_all(host, now)),
        );
        self.persist_places();
    }

    /// Eviction loop: sleeps until the earliest warm deadline; with nothing warm it waits on the
    /// notifier and uses no CPU at all.
    pub fn start_eviction(app: AppHandle) {
        tauri::async_runtime::spawn(async move {
            loop {
                let services = app.state::<Services>();
                let next = locked(&services.hub).next_deadline();
                match next {
                    None => services.wake.notified().await,
                    Some(at) => {
                        let woke =
                            tokio::time::timeout_at(at.into(), services.wake.notified()).await;
                        if woke.is_err() {
                            let _op = services.ops.lock().await;
                            let now = Instant::now();
                            let changed = services
                                .with_host(&app, |hub, host| hub.evict_due(host, now))
                                .unwrap_or(false);
                            if changed {
                                services.persist_places();
                                services.emit(&app);
                            }
                        }
                    }
                }
            }
        });
    }

    /// Memory-pressure loop: sleeps with zero wakeups while no warm service views exist; when warm views are
    /// parked and the OS reports low memory, releases the oldest non-busy parked view first.
    pub fn start_memory_watch(app: AppHandle) {
        tauri::async_runtime::spawn(async move {
            loop {
                let services = app.state::<Services>();
                let has_warm = locked(&services.hub)
                    .snapshot(Instant::now())
                    .services
                    .iter()
                    .any(|s| s.status == rightkit_media_services::Status::Warm);
                if !has_warm {
                    services.wake_mem.notified().await;
                    continue;
                }
                let woke = tokio::time::timeout(MEMORY_POLL, services.wake_mem.notified()).await;
                if woke.is_ok() {
                    continue;
                }
                if !win_surface::is_memory_low() {
                    continue;
                }
                let _op = services.ops.lock().await;
                let now = Instant::now();
                let released = services
                    .with_host(&app, |hub, host| hub.release_oldest(host, now))
                    .unwrap_or(false);
                if released {
                    services.persist_places();
                    services.emit(&app);
                }
            }
        });
    }
}

/// A title page was shown: record it as "opened" (never "watched"), stripped, in the engine.
fn record_opened(app: &AppHandle, key: &str, title: String) {
    let Some(url) = app.state::<Services>().views.current_url(key) else {
        return;
    };
    let title: String = title.chars().take(200).collect();
    let (app, key) = (app.clone(), key.to_owned());
    tauri::async_runtime::spawn(async move {
        let Ok(svc) = app.state::<Services>().service(&key) else {
            return;
        };
        let Some(url) = recordable(&svc, &url) else {
            return;
        };
        note(
            "record history",
            crate::engine_request(
                &app,
                "history.record",
                json!({ "serviceId": svc.id, "url": url.as_str(), "title": title }),
            )
            .await,
        );
    });
}

/// Hand a URL to the system browser through the shell's allow-listed opener.
pub fn open_in_browser(app: &AppHandle, url: &Url) -> Result<(), String> {
    if url.scheme() != "https" {
        return Err("only https links open in the browser".into());
    }
    crate::open_external(app, url.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    // rk-test: pure
    #[test]
    fn the_mac_is_told_the_installed_safari() {
        let registry = registry().unwrap();
        let template = registry.defaults.user_agent_mac.as_deref().unwrap();
        assert_eq!(
            with_safari(template, "27.0.1").unwrap(),
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.0.1 Safari/605.1.15"
        );
        for odd in ["", "27 beta", "x"] {
            assert_eq!(with_safari(template, odd), None);
        }
    }

    // rk-test: pure
    #[test]
    fn google_services_share_the_profile_people_are_signed_in_to() {
        let registry = registry().unwrap();
        for id in ["youtube", "youtube-music", "soundcloud"] {
            let slot = profile_slot(Path::new("p"), registry.get(id).unwrap());
            assert_eq!(slot.data_dir, Path::new("p").join("youtube"), "{id}");
            assert_eq!(slot.store_id, store_id("youtube"), "{id}");
        }
        let prime = profile_slot(Path::new("p"), registry.get("prime").unwrap());
        assert_eq!(prime.data_dir, Path::new("p").join("prime"));
    }

    // rk-test: pure
    #[test]
    fn strict_lists_keep_the_hosts_sign_in_needs() {
        let registry = registry().unwrap();
        for (service, needed) in [
            ("soundcloud", "https://geo.captcha-delivery.com/captcha/"),
            ("youtube", "https://accounts.google.co.in/accounts/SetSID"),
            ("netflix", "https://www.google.com/recaptcha/api2/anchor"),
        ] {
            let url = Url::parse(needed).unwrap();
            assert!(registry.get(service).unwrap().allows(&url), "{service}");
        }
        let ad = Url::parse("https://pixel.tapad.com/").unwrap();
        assert!(!registry.get("netflix").unwrap().allows(&ad));
    }

    // rk-test: pure
    #[test]
    fn audio_services_keep_playing_on_home_and_warm_cap_is_six() {
        let registry = registry().unwrap();
        assert_eq!(registry.defaults.max_warm, Some(6));
        for id in ["youtube-music", "soundcloud"] {
            assert_eq!(
                registry.get(id).unwrap().background,
                Background::KeepPlaying,
                "{id}"
            );
        }
        for id in ["netflix", "prime", "hotstar", "appletv", "youtube"] {
            assert_eq!(
                registry.get(id).unwrap().background,
                Background::PauseThenClose,
                "{id}"
            );
        }
    }
}
