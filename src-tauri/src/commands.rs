//! The commands the main window may call (granted in capabilities/default.json, `main` only).
//! Typed ids and enums only: apart from the add-on address a person typed, no command takes a URL, a script, a file path or an mpv
//! command string from the page.

use rightkit_content_views::Rect;
use rightkit_media_services::{HubState, NavigationPolicy, Opened, ServiceInfo};
use serde::Deserialize;
use serde_json::{json, Value};
use tauri::{AppHandle, State};

use crate::addon_config::AddonConfig;
use crate::player::{ControlAction, MediaRef, Player, PlayerView};
use crate::services_hub::{Action, Services};

fn id_ok(id: &str) -> Result<(), String> {
    let ok = !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if ok {
        Ok(())
    } else {
        Err("invalid service id".into())
    }
}

#[derive(Deserialize, Clone, Copy)]
pub struct RectIn {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl RectIn {
    fn rect(self) -> Result<Rect, String> {
        let finite = [self.x, self.y, self.width, self.height]
            .iter()
            .all(|v| v.is_finite());
        if !finite || self.width <= 0.0 || self.height <= 0.0 {
            return Err("invalid rectangle".into());
        }
        Ok(Rect {
            x: self.x,
            y: self.y,
            width: self.width,
            height: self.height,
        })
    }
}

// Off the main thread, like every command that reads the service model: an operation holds the model while it waits for the
// main thread.
#[tauri::command(async)]
pub fn list_services(services: State<'_, Services>) -> Vec<ServiceInfo> {
    services.infos()
}

#[tauri::command(async)]
pub fn service_states(services: State<'_, Services>) -> HubState {
    services.snapshot()
}

#[tauri::command]
pub async fn open_service(
    app: AppHandle,
    services: State<'_, Services>,
    id: String,
) -> Result<Opened, String> {
    id_ok(&id)?;
    services.open(&app, &id, None).await
}

#[tauri::command]
pub async fn show_home(app: AppHandle, services: State<'_, Services>) -> Result<(), String> {
    services.show_home(&app).await
}

#[tauri::command]
pub async fn close_service(
    app: AppHandle,
    services: State<'_, Services>,
    id: String,
) -> Result<(), String> {
    id_ok(&id)?;
    services.close(&app, &id).await
}

#[tauri::command]
pub async fn service_action(
    services: State<'_, Services>,
    id: String,
    action: Action,
) -> Result<(), String> {
    id_ok(&id)?;
    services.action(&id, action).await
}

#[tauri::command]
pub async fn search_service(
    app: AppHandle,
    services: State<'_, Services>,
    id: String,
    query: String,
) -> Result<(), String> {
    id_ok(&id)?;
    services.search(&app, &id, &query).await
}

#[tauri::command]
pub async fn open_externally(
    app: AppHandle,
    services: State<'_, Services>,
    id: String,
) -> Result<(), String> {
    id_ok(&id)?;
    services.open_externally(&app, &id).await
}

#[tauri::command]
pub async fn reset_service_profile(
    app: AppHandle,
    services: State<'_, Services>,
    id: String,
) -> Result<(), String> {
    id_ok(&id)?;
    services.reset_profile(&app, &id).await
}

/// Show the configuration page of the add-on at `address` in the content area.
#[tauri::command(async)]
pub fn open_addon_config(
    config: State<'_, AddonConfig>,
    address: String,
    rect: RectIn,
) -> Result<(), String> {
    config.open(&address, rect.rect()?)
}

#[tauri::command(async)]
pub fn place_addon_config(config: State<'_, AddonConfig>, rect: RectIn) -> Result<(), String> {
    config.place(rect.rect()?)
}

#[tauri::command(async)]
pub fn close_addon_config(config: State<'_, AddonConfig>) -> Result<(), String> {
    config.close()
}

/// Where the content area is (window logical pixels). Immersive mode reports the whole window.
#[tauri::command]
pub fn set_content_rect(
    app: AppHandle,
    services: State<'_, Services>,
    rect: RectIn,
) -> Result<(), String> {
    services.set_rect(&app, rect.rect()?);
    Ok(())
}

/// An app overlay (menu, dialog, palette) opened or closed over the content area.
#[tauri::command]
pub fn set_overlay(app: AppHandle, services: State<'_, Services>, open: bool) {
    services.set_overlay(&app, open);
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayIn {
    pub candidate_id: String,
    #[serde(flatten)]
    pub media: MediaRef,
    #[serde(default)]
    pub resume_sec: Option<f64>,
}

#[tauri::command]
pub async fn player_play(player: State<'_, Player>, request: PlayIn) -> Result<Value, String> {
    if request.candidate_id.is_empty() || request.candidate_id.len() > 128 {
        return Err("invalid candidate".into());
    }
    let mut media = request.media;
    media.name = media.name.chars().take(300).collect();
    player
        .play_candidate(&request.candidate_id, media, request.resume_sec)
        .await
}

/// Ask the person for a local file in the native dialog; the page only ever sees an opaque id.
#[tauri::command]
pub async fn player_open_file(player: State<'_, Player>) -> Result<Value, String> {
    let picked = tauri::async_runtime::spawn_blocking(move || {
        rfd::FileDialog::new()
            .set_title("Open a video or audio file")
            .add_filter(
                "Media",
                &[
                    "mkv", "mp4", "m4v", "mov", "avi", "webm", "ts", "m2ts", "wmv", "flv", "mp3",
                    "flac", "m4a", "ogg", "opus", "wav",
                ],
            )
            .pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(path) = picked else {
        return Ok(json!({ "cancelled": true }));
    };
    let id = player.grant_file(path);
    let name = player.file_name(&id);
    let result = player.play_file(&id, None).await?;
    Ok(json!({ "fileId": id, "name": name, "result": result }))
}

#[tauri::command]
pub fn player_control(player: State<'_, Player>, control: ControlAction) -> Result<(), String> {
    player.control(control)
}

#[tauri::command]
pub async fn player_full_screen(player: State<'_, Player>, on: bool) -> Result<(), String> {
    player.full_screen(on)
}

#[tauri::command]
pub fn player_stop(player: State<'_, Player>) {
    player.stop();
}

#[tauri::command]
pub fn player_state(player: State<'_, Player>) -> PlayerView {
    player.view()
}

#[tauri::command]
pub fn player_set_rect(player: State<'_, Player>, rect: RectIn) -> Result<(), String> {
    player.set_video_rect(rect.rect()?);
    Ok(())
}

#[tauri::command]
pub fn stream_consent(player: State<'_, Player>, granted: bool) -> Result<bool, String> {
    player.set_consent(granted)?;
    Ok(player.consent())
}

#[tauri::command]
pub fn stream_consent_status(player: State<'_, Player>) -> bool {
    player.consent()
}

/// Open the page a service was refused in the default browser.
#[tauri::command]
pub fn open_blocked(app: AppHandle, services: State<'_, Services>) -> Result<(), String> {
    services.open_blocked(&app)
}

/// Current navigation policy for this run (`enforce` by default; `log` may be chosen per-run for service qualification).
#[tauri::command(async)]
pub fn navigation_policy(services: State<'_, Services>) -> NavigationPolicy {
    services.navigation_policy()
}

#[tauri::command(async)]
pub fn set_navigation_policy(services: State<'_, Services>, enforce: bool) -> NavigationPolicy {
    services.set_navigation_policy(enforce)
}

/// The pointer in the window, where the page cannot tell by itself (see `window.rs`).
#[tauri::command]
pub fn pointer_at(app: AppHandle) -> Option<(f64, f64)> {
    crate::window::pointer_at(&app)
}

/// The title bar's own buttons (see `window.rs`).
#[tauri::command]
pub async fn window_button(app: AppHandle, button: crate::window::Button) -> Result<(), String> {
    crate::window::press(&app, button)
}

/// Small and above other windows, or back to normal. Off the main thread, which carries out the window changes.
#[tauri::command]
pub async fn set_mini(
    app: AppHandle,
    mini: State<'_, crate::mini::Mini>,
    on: bool,
) -> Result<(), String> {
    mini.set(&app, on)
}

/// Whether the mini mode shortcut is Stream's, so that the UI only names one that works.
#[tauri::command]
pub fn mini_has_shortcut(mini: State<'_, crate::mini::Mini>) -> bool {
    mini.has_shortcut()
}
