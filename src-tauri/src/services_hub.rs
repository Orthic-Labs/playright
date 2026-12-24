//! Composition of the service hub: `rightkit-media-services` (G2, the lifecycle model) driving
//! `rightkit-content-views` (G1, the embedded views) inside the main window. The registry is this
//! app's configuration (`resources/services.json`), compiled in. Everything here is wiring: the
//! decisions are the model's.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use rightkit_content_views::{
    store_id, ContentViews, OriginPolicy, ProfileSlot, Rect, ViewHooks, ViewSpec, ViewsConfig,
};
use rightkit_media_services::{
    recordable, Backend, Hub, HubState, NavigationPolicy, Opened, Registry, Service, ServiceHost,
    ServiceInfo,
};
use serde::Deserialize;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, Wry};
use tokio::sync::Notify;
use url::Url;

use crate::player::Player;
use crate::{locked, note};

pub const MAIN: &str = "main";
pub const STATE_EVENT: &str = "service-states";
/// Service view labels. No capability may match them: the `main` capability must never cover a service page.
const LABEL_PREFIX: &str = "svc-";
const SERVICES_JSON: &str = include_str!("../resources/services.json");

/// The registry this app ships. Invalid configuration is a startup failure, which is the right time.
pub fn registry() -> Result<Registry, String> {
    Registry::parse(SERVICES_JSON).map_err(|e| e.to_string())
}

pub struct Services {
    /// One lifecycle operation at a time: a click cannot race eviction.
    ops: tauri::async_runtime::Mutex<()>,
    hub: Mutex<Hub>,
    views: ContentViews<Wry>,
    /// Where the UI's content area is, in window logical pixels.
    rect: Mutex<Option<Rect>>,
    /// An app overlay (menu, dialog) is open over the content area: the service view is hidden.
    overlay: AtomicBool,
    wake: Notify,
    profiles_dir: PathBuf,
    last_urls_file: PathBuf,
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
    player: Option<&'a Player>,
}

impl ServiceHost for Host<'_> {
    fn create(&mut self, svc: &Service, url: &Url) -> Result<(), String> {
        let allow_svc = svc.clone();
        let spec = ViewSpec {
            key: svc.id.clone(),
            url: url.clone(),
            profile: profile_slot(self.profiles_dir, svc),
            allow: Arc::new(move |u: &Url| allow_svc.allows(u)),
            policy: match self.policy {
                NavigationPolicy::Log => OriginPolicy::Log,
                NavigationPolicy::Enforce => OriginPolicy::Enforce,
            },
            user_agent: if cfg!(target_os = "macos") {
                svc.user_agent_mac.clone()
            } else {
                None
            },
            popup_title: format!("{} sign-in", svc.name),
        };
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

fn profile_slot(dir: &PathBuf, svc: &Service) -> ProfileSlot {
    let key = svc.profile_key();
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
        let mut hub = Hub::new(registry()?);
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
        let hooks = ViewHooks {
            on_off_list: Arc::new(move |key, url| {
                let services = off_app.state::<Services>();
                let fresh = locked(&services.hub).note_off_list(key, url);
                if fresh {
                    services.emit(&off_app);
                }
            }),
            // Called on the UI thread, which must not wait for `hub`: a lifecycle call holds it while it waits for
            // that thread.
            on_title: Arc::new(move |key, title| {
                let (app, key) = (title_app.clone(), key.to_owned());
                tauri::async_runtime::spawn(async move { record_opened(&app, &key, title) });
            }),
        };
        Ok(Self {
            ops: tauri::async_runtime::Mutex::new(()),
            hub: Mutex::new(hub),
            views: ContentViews::new(
                app.clone(),
                ViewsConfig {
                    parent: MAIN.to_owned(),
                    prefix: LABEL_PREFIX.to_owned(),
                    popup_prefix: "popup-".to_owned(),
                    max_popups: 3,
                },
                hooks,
            ),
            rect: Mutex::new(None),
            overlay: AtomicBool::new(false),
            wake: Notify::new(),
            profiles_dir,
            last_urls_file,
        })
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

    /// Run one model operation with the adapter. Callers hold `ops`.
    fn with_host<T>(
        &self,
        app: &AppHandle,
        f: impl FnOnce(&mut Hub, &mut dyn ServiceHost) -> T,
    ) -> Result<T, String> {
        let rect = self.rect()?;
        let player = app.try_state::<Player>();
        let mut hub = locked(&self.hub);
        let policy = hub.registry().defaults.navigation_policy;
        let mut host = Host {
            views: &self.views,
            rect,
            profiles_dir: &self.profiles_dir,
            policy,
            player: player.as_deref(),
        };
        Ok(f(&mut hub, &mut host))
    }

    fn settle(&self, app: &AppHandle) {
        self.wake.notify_one();
        self.persist_places();
        self.emit(app);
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
        self.overlay.store(false, Ordering::SeqCst);
        let now = Instant::now();
        let result = self.with_host(app, |hub, host| hub.open(host, id, target, now))?;
        self.settle(app);
        result
    }

    pub async fn show_home(&self, app: &AppHandle) -> Result<(), String> {
        let _op = self.ops.lock().await;
        let now = Instant::now();
        self.with_host(app, |hub, host| hub.show_home(host, now))?;
        self.settle(app);
        Ok(())
    }

    pub async fn close(&self, app: &AppHandle, id: &str) -> Result<(), String> {
        let _op = self.ops.lock().await;
        let now = Instant::now();
        let result = self.with_host(app, |hub, host| hub.close(host, id, now))?;
        self.settle(app);
        result
    }

    /// Native playback asks for the foreground: every service view is closed first.
    pub async fn grant_native(&self, app: &AppHandle) -> Result<(), String> {
        let _op = self.ops.lock().await;
        let now = Instant::now();
        let rect = self.rect()?;
        let result = {
            let mut hub = locked(&self.hub);
            let policy = hub.registry().defaults.navigation_policy;
            let mut host = Host {
                views: &self.views,
                rect,
                profiles_dir: &self.profiles_dir,
                policy,
                player: None,
            };
            hub.grant_native(&mut host, now)
        };
        self.settle(app);
        result
    }

    pub fn native_ended(&self, app: &AppHandle) {
        locked(&self.hub).native_ended();
        self.emit(app);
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

    /// Sign out of one service: its view is released and its profile's data cleared.
    pub async fn reset_profile(&self, app: &AppHandle, id: &str) -> Result<(), String> {
        let svc = self.service(id)?;
        self.close(app, id).await?;
        let _op = self.ops.lock().await;
        let result = self
            .views
            .clear_profile(&svc.id, profile_slot(&self.profiles_dir, &svc));
        self.settle(app);
        result
    }

    /// The UI reports where its content area is. The visible service follows it.
    pub fn set_rect(&self, rect: Rect) -> Result<(), String> {
        *locked(&self.rect) = Some(rect);
        let rect = self.rect()?;
        let active = locked(&self.hub).active().map(str::to_owned);
        if let Some(id) = active {
            if !self.overlay.load(Ordering::SeqCst) {
                self.views.set_rect(&id, rect)?;
            }
        }
        Ok(())
    }

    /// An app overlay opened or closed over the content area. HTML cannot draw above a native
    /// child view, so the visible service is hidden while an overlay is open.
    pub fn set_overlay(&self, open: bool) -> Result<(), String> {
        let was = self.overlay.swap(open, Ordering::SeqCst);
        if was == open {
            return Ok(());
        }
        let active = locked(&self.hub).active().map(str::to_owned);
        if let Some(id) = active {
            if open {
                self.views.hide(&id)?;
            } else {
                self.views.show(&id, self.rect()?, None)?;
            }
        }
        Ok(())
    }

    /// Release every view (quit).
    pub fn close_all_now(&self, app: &AppHandle) {
        // Called on the UI thread: an open or close in progress holds `hub` while it waits for that thread,
        // so its views are left to the exit.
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
}

/// A title page was shown: record it as "opened" (never "watched"), stripped, in the engine.
fn record_opened(app: &AppHandle, key: &str, title: String) {
    let services = app.state::<Services>();
    let Ok(svc) = services.service(key) else {
        return;
    };
    let Some(url) = services.views.current_url(key) else {
        return;
    };
    let Some(url) = recordable(&svc, &url) else {
        return;
    };
    let title: String = title.chars().take(200).collect();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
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
