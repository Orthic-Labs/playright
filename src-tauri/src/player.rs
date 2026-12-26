//! Native playback composition: an engine-resolved stream candidate or a granted local file,
//! played by the mpv helper (`rightkit-mpv`, G4), with torrent-backed streams served by the
//! streaming sidecar (`rightkit-stream-server`, G6). The service hub grants the foreground first,
//! so a service view and mpv never make sound together.
//!
//! The UI never supplies a URL or a path: it names a candidate id (resolved by the engine) or a
//! file id (granted by the native open dialog, see `grant_file`).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rightkit_mpv::{find_mpv, Control, Mpv, MpvConfig, PlayerState, Source, Status};
use rightkit_stream_server::{ClientLimits, Lease, StreamServer};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

use crate::services_hub::{Services, MAIN};
use crate::{locked, note};

/// The stream server stops after ten minutes with nothing to serve. A quiet swarm can take minutes to answer: the server gives
/// up at 180 seconds, and this waits a little longer.
const STREAM_LIMITS: ClientLimits = ClientLimits {
    idle_stop: Duration::from_secs(10 * 60),
    open_timeout: Duration::from_secs(200),
};
pub const PLAYER_EVENT: &str = "player-state";
/// Progress is checkpointed at pause, seek, stop and at most this often while playing.
const CHECKPOINT: Duration = Duration::from_secs(15);
/// Error code the UI turns into the peer-to-peer consent step.
pub const P2P_CONSENT_REQUIRED: &str = "P2P_CONSENT_REQUIRED";
pub const MPV_MISSING: &str = "MPV_MISSING";

/// What is playing, for progress and the OS media tile.
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct MediaRef {
    #[serde(default)]
    pub media_id: Option<String>,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub video_id: Option<String>,
    pub name: String,
    /// The episode, in words, under the title.
    #[serde(default)]
    pub episode: Option<String>,
    #[serde(default)]
    pub poster: Option<String>,
}

#[derive(Deserialize, Clone, Copy, Debug)]
#[serde(rename_all = "kebab-case", tag = "action", content = "value")]
pub enum ControlAction {
    Pause,
    Resume,
    TogglePause,
    SeekAbsolute(f64),
    SeekRelative(f64),
    Volume(f64),
    Speed(f64),
    AudioTrack(i64),
    SubtitleTrack(Option<i64>),
}

impl From<ControlAction> for Control {
    fn from(a: ControlAction) -> Self {
        match a {
            ControlAction::Pause => Control::Pause,
            ControlAction::Resume => Control::Resume,
            ControlAction::TogglePause => Control::TogglePause,
            ControlAction::SeekAbsolute(s) => Control::SeekAbsolute(s.max(0.0)),
            ControlAction::SeekRelative(s) => Control::SeekRelative(s.clamp(-3600.0, 3600.0)),
            ControlAction::Volume(v) => Control::Volume(v.clamp(0.0, 130.0)),
            ControlAction::Speed(v) => Control::Speed(v.clamp(0.25, 4.0)),
            ControlAction::AudioTrack(id) => Control::AudioTrack(id),
            ControlAction::SubtitleTrack(id) => Control::SubtitleTrack(id),
        }
    }
}

/// The view of the player the UI renders.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PlayerView {
    pub active: bool,
    pub media: Option<MediaRef>,
    pub state: Option<PlayerState>,
    /// True when the stream goes through the peer-to-peer server.
    pub peer_to_peer: bool,
    /// The mpv window is separate from the hub window (macOS).
    pub separate_window: bool,
}

/// `on_state` locks `active`, and `Mpv::load` and the end of an `Mpv` both wait on it: neither may run under that lock.
struct Active {
    mpv: Arc<Mpv>,
    lease: Option<Lease>,
    media: MediaRef,
    last_checkpoint: Instant,
    last_paused: bool,
}

pub struct Player {
    app: AppHandle,
    active: Mutex<Option<Active>>,
    streams: Arc<StreamServer>,
    video_rect: Mutex<Option<rightkit_content_views::Rect>>,
    files: Mutex<HashMap<String, PathBuf>>,
    consent_file: PathBuf,
    consent: AtomicBool,
    file_seq: AtomicU64,
    /// The volume the last player was left at; the next one starts there.
    volume: Mutex<Option<f64>>,
    #[cfg(windows)]
    surface: Mutex<Option<crate::video_surface::Surface>>,
}

fn sidecar(name: &str) -> PathBuf {
    let exe = std::env::current_exe().ok();
    let dir = exe
        .as_ref()
        .and_then(|p| p.parent())
        .map(PathBuf::from)
        .unwrap_or_default();
    let file = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };
    dir.join(file)
}

/// The mpv the app ships: beside the executable on Windows, a helper app in the bundle on macOS.
fn bundled_mpv() -> PathBuf {
    let beside = sidecar("mpv");
    if cfg!(target_os = "macos") {
        beside.with_file_name("../Helpers/mpv.app/Contents/MacOS/mpv")
    } else {
        beside
    }
}

impl Player {
    pub fn new(app: &AppHandle, data_root: &std::path::Path) -> Self {
        let cache = data_root.join("stream-cache");
        let consent_file = data_root.join("shell").join("p2p-consent");
        let consent = consent_file.is_file();
        Self {
            app: app.clone(),
            active: Mutex::new(None),
            streams: Arc::new(StreamServer::new(
                sidecar("playright-stream-server"),
                cache,
                STREAM_LIMITS,
            )),
            video_rect: Mutex::new(None),
            files: Mutex::new(HashMap::new()),
            consent_file,
            consent: AtomicBool::new(consent),
            file_seq: AtomicU64::new(1),
            volume: Mutex::new(None),
            #[cfg(windows)]
            surface: Mutex::new(None),
        }
    }

    pub fn view(&self) -> PlayerView {
        let guard = locked(&self.active);
        match guard.as_ref() {
            Some(a) => PlayerView {
                active: true,
                media: Some(a.media.clone()),
                state: Some(a.mpv.state()),
                peer_to_peer: a.lease.is_some(),
                separate_window: !cfg!(windows),
            },
            None => PlayerView {
                active: false,
                media: None,
                state: None,
                peer_to_peer: false,
                separate_window: !cfg!(windows),
            },
        }
    }

    fn emit(&self) {
        note(
            "emit player state",
            self.app.emit_to(MAIN, PLAYER_EVENT, self.view()),
        );
    }

    pub fn set_consent(&self, granted: bool) -> Result<(), String> {
        self.consent.store(granted, Ordering::SeqCst);
        if granted {
            if let Some(dir) = self.consent_file.parent() {
                rightkit_fs::ensure_private_dir(dir).map_err(|e| e.to_string())?;
            }
            rightkit_fs::atomic_write_private(&self.consent_file, b"granted")
                .map_err(|e| e.to_string())
        } else {
            match std::fs::remove_file(&self.consent_file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                _ => Ok(()),
            }
        }
    }

    pub fn consent(&self) -> bool {
        self.consent.load(Ordering::SeqCst)
    }

    /// A local file the person picked in the native dialog, named by an opaque id from now on.
    pub fn grant_file(&self, path: PathBuf) -> String {
        let id = format!("file-{}", self.file_seq.fetch_add(1, Ordering::SeqCst));
        locked(&self.files).insert(id.clone(), path);
        id
    }

    pub fn file_name(&self, id: &str) -> Option<String> {
        locked(&self.files)
            .get(id)
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
    }

    /// Play an engine stream candidate. Once it plays, the engine remembers it for the title (stremio-core's
    /// `StreamsBucket`), so the title's next stream list, and its next episode's, offer it first.
    pub async fn play_candidate(
        &self,
        candidate_id: &str,
        media: MediaRef,
        resume: Option<f64>,
    ) -> Result<Value, String> {
        let played = media.media_id.clone().map(|meta_id| {
            json!({
                "candidateId": candidate_id,
                "type": media.kind.clone().unwrap_or_else(|| "movie".into()),
                "metaId": meta_id,
                "videoId": media.video_id,
            })
        });
        let mut opened = self.play_resolved(candidate_id, media, resume).await?;
        if let Some(body) = played {
            // Playback has started; a failure to remember the stream only costs the next list its first pick, so
            // it is reported in the answer rather than failing the play.
            if let Err(e) = crate::engine_request(&self.app, "streams.played", body).await {
                opened["rememberError"] = Value::String(e);
            }
        }
        Ok(opened)
    }

    async fn play_resolved(
        &self,
        candidate_id: &str,
        media: MediaRef,
        resume: Option<f64>,
    ) -> Result<Value, String> {
        let resolved = crate::engine_request(
            &self.app,
            "streams.resolve",
            json!({ "candidateId": candidate_id }),
        )
        .await?;
        let kind = resolved.get("kind").and_then(Value::as_str).unwrap_or("");
        match kind {
            "external" => {
                let url = resolved
                    .get("url")
                    .and_then(Value::as_str)
                    .ok_or("external stream has no url")?;
                let parsed = url::Url::parse(url).map_err(|e| e.to_string())?;
                crate::services_hub::open_in_browser(&self.app, &parsed)?;
                Ok(json!({ "opened": "external" }))
            }
            "direct" => {
                let url = resolved
                    .get("url")
                    .and_then(Value::as_str)
                    .ok_or("direct stream has no url")?;
                let parsed = url::Url::parse(url).map_err(|e| e.to_string())?;
                if !matches!(parsed.scheme(), "http" | "https") {
                    return Err("only http(s) streams play".into());
                }
                self.start(Source::Url(parsed.to_string()), None, media, resume)
                    .await?;
                Ok(json!({ "opened": "native" }))
            }
            "torrent" => {
                if !self.consent() {
                    return Err(P2P_CONSENT_REQUIRED.into());
                }
                let info_hash = resolved
                    .get("infoHash")
                    .and_then(Value::as_str)
                    .ok_or("torrent stream has no info hash")?
                    .to_owned();
                if info_hash.len() != 40 || !info_hash.chars().all(|c| c.is_ascii_hexdigit()) {
                    return Err("invalid info hash".into());
                }
                let file_idx = resolved
                    .get("fileIdx")
                    .and_then(Value::as_u64)
                    .map(|n| n as u32);
                let trackers: Vec<String> = resolved
                    .get("trackers")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|t| t.as_str().map(str::to_owned))
                            .take(30)
                            .collect()
                    })
                    .unwrap_or_default();
                let server = Arc::clone(&self.streams);
                let lease = tauri::async_runtime::spawn_blocking(move || {
                    server.lease(&info_hash, file_idx, &trackers)
                })
                .await
                .map_err(|e| e.to_string())?
                .map_err(|e| e.to_string())?;
                let url = lease.url.clone();
                self.start(Source::Url(url), Some(lease), media, resume)
                    .await?;
                Ok(json!({ "opened": "native", "peerToPeer": true }))
            }
            other => Err(format!("this stream cannot play here ({other})")),
        }
    }

    pub async fn play_file(&self, file_id: &str, resume: Option<f64>) -> Result<Value, String> {
        let path = locked(&self.files)
            .get(file_id)
            .cloned()
            .ok_or("unknown file")?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Local file".into());
        let media = MediaRef {
            media_id: Some(format!("local:{name}")),
            kind: Some("local".into()),
            video_id: None,
            name,
            episode: None,
            poster: None,
        };
        self.start(Source::File(path), None, media, resume).await?;
        Ok(json!({ "opened": "native" }))
    }

    async fn start(
        &self,
        source: Source,
        lease: Option<Lease>,
        media: MediaRef,
        resume: Option<f64>,
    ) -> Result<(), String> {
        let services = self.app.state::<Services>();
        if let Err(e) = services.grant_native(&self.app).await {
            if let Some(l) = lease {
                self.streams.revoke(&l);
            }
            return Err(e);
        }
        // One native player: a new title replaces the current one in the same helper.
        let (previous_lease, dead) = {
            let mut guard = locked(&self.active);
            match guard.as_mut() {
                Some(a) if a.mpv.is_alive() => {
                    a.media = media.clone();
                    a.last_checkpoint = Instant::now();
                    (std::mem::replace(&mut a.lease, lease.clone()), None)
                }
                _ => {
                    let mut dead = guard.take();
                    (dead.as_mut().and_then(|a| a.lease.take()), dead)
                }
            }
        };
        drop(dead);
        if let Some(l) = previous_lease {
            self.streams.revoke(&l);
        }
        let running = locked(&self.active).is_some();
        if !running {
            let path = rightkit_env::var_os("PATH");
            let program_files = rightkit_env::var_os("ProgramFiles");
            let started = find_mpv(&[bundled_mpv()], path.as_deref(), program_files.as_deref())
                .ok_or_else(|| MPV_MISSING.to_string())
                .and_then(|binary| {
                    let wid = self.surface_handle();
                    let app = self.app.clone();
                    Mpv::start(
                        MpvConfig {
                            binary,
                            wid,
                            title: media.name.clone(),
                            extra_safe_flags: Vec::new(),
                        },
                        move |state| on_state(&app, state),
                    )
                    .map_err(|e| e.to_string())
                });
            let mpv = started_or_revoked(&self.streams, lease.as_ref(), started)?;
            if let Some(volume) = *locked(&self.volume) {
                note("keep the volume", mpv.control(Control::Volume(volume)));
            }
            *locked(&self.active) = Some(Active {
                mpv: Arc::new(mpv),
                lease,
                media: media.clone(),
                last_checkpoint: Instant::now(),
                last_paused: false,
            });
        }
        let mpv = locked(&self.active).as_ref().map(|a| Arc::clone(&a.mpv));
        let loaded = mpv.map_or(Err(rightkit_mpv::MpvError::NotRunning), |mpv| {
            mpv.load(&source, resume.filter(|s| *s > 5.0))
        });
        if let Err(e) = loaded {
            self.stop_inner(false);
            return Err(e.to_string());
        }
        crate::media_session::set_track(&self.app, &media);
        crate::power::playing(&self.app, true);
        self.emit();
        Ok(())
    }

    #[cfg(windows)]
    fn surface_handle(&self) -> Option<i64> {
        let mut guard = locked(&self.surface);
        if guard.is_none() {
            *guard = match crate::video_surface::Surface::create(&self.app) {
                Ok(surface) => Some(surface),
                Err(e) => {
                    eprintln!("playright: video surface: {e}");
                    None
                }
            };
            if let (Some(s), Some(r)) = (guard.as_ref(), *locked(&self.video_rect)) {
                s.set_rect(&self.app, r);
            }
        }
        guard.as_ref().map(|s| s.handle())
    }

    #[cfg(not(windows))]
    fn surface_handle(&self) -> Option<i64> {
        None
    }

    /// The UI reports where the video goes (window logical pixels). Windows embeds mpv there.
    pub fn set_video_rect(&self, rect: rightkit_content_views::Rect) {
        *locked(&self.video_rect) = Some(rect);
        #[cfg(windows)]
        if let Some(s) = locked(&self.surface).as_ref() {
            s.set_rect(&self.app, rect);
        }
        #[cfg(not(windows))]
        let _ = rect;
    }

    pub fn control(&self, action: ControlAction) -> Result<(), String> {
        let guard = locked(&self.active);
        let a = guard.as_ref().ok_or("nothing is playing")?;
        a.mpv.control(action.into()).map_err(|e| e.to_string())
    }

    /// Keep the player's own window above others (macOS). An embedded picture follows its window.
    pub fn keep_above(&self, on: bool) -> Result<(), String> {
        if cfg!(windows) {
            return Ok(());
        }
        match locked(&self.active).as_ref() {
            Some(a) => a
                .mpv
                .control(Control::KeepAbove(on))
                .map_err(|e| e.to_string()),
            None => Ok(()),
        }
    }

    /// Full screen follows the picture: the window it is embedded in, or the player's own window (macOS).
    pub fn full_screen(&self, on: bool) -> Result<(), String> {
        if cfg!(windows) {
            let window = self
                .app
                .get_window(MAIN)
                .ok_or("the main window is missing")?;
            return window.set_fullscreen(on).map_err(|e| e.to_string());
        }
        match locked(&self.active).as_ref() {
            Some(a) => a
                .mpv
                .control(Control::FullScreen(on))
                .map_err(|e| e.to_string()),
            None => Ok(()),
        }
    }

    pub fn stop(&self) {
        self.stop_inner(true);
    }

    /// A service asks for the foreground: native playback ends first.
    pub fn stop_for_service(&self) -> Result<(), String> {
        self.stop_inner(false);
        Ok(())
    }

    fn stop_inner(&self, notify_hub: bool) {
        let taken = locked(&self.active).take();
        self.finish(taken, notify_hub);
    }

    /// End the player that failed or went away, once: several of its last states ask for it, and by the time a late one
    /// is heard another player may be running.
    fn stop_failed(&self) {
        let taken = {
            let mut guard = locked(&self.active);
            let failed = guard.as_ref().is_some_and(|a| {
                !a.mpv.is_alive() || matches!(a.mpv.state().status, Status::Error)
            });
            if failed {
                guard.take()
            } else {
                None
            }
        };
        if taken.is_some() {
            self.finish(taken, true);
        }
    }

    /// What a player shared goes first and the wait for its process last, so nothing here can touch the next player.
    fn finish(&self, taken: Option<Active>, notify_hub: bool) {
        #[cfg(windows)]
        let surface = locked(&self.surface).take();
        crate::media_session::clear(&self.app);
        crate::power::playing(&self.app, false);
        if notify_hub {
            Services::native_ended(&self.app);
        }
        if let Some(a) = taken {
            let state = a.mpv.state();
            *locked(&self.volume) = Some(state.volume);
            checkpoint(&self.app, &a.media, &state);
            if let Some(l) = &a.lease {
                self.streams.revoke(l);
            }
            drop(a);
        }
        #[cfg(windows)]
        if let Some(s) = surface {
            s.destroy(&self.app);
        }
        self.emit();
    }

    pub fn shutdown(&self) {
        self.stop_inner(false);
        self.streams.shutdown();
    }
}

/// mpv state arrived (helper thread). Drives the UI, progress checkpoints, the media tile and the
/// end of playback.
fn on_state(app: &AppHandle, state: PlayerState) {
    let Some(player) = app.try_state::<Player>() else {
        return;
    };
    let mut ended = false;
    {
        let mut guard = locked(&player.active);
        if let Some(a) = guard.as_mut() {
            let paused = matches!(state.status, Status::Paused);
            let due = a.last_checkpoint.elapsed() >= CHECKPOINT;
            if due || paused != a.last_paused {
                a.last_checkpoint = Instant::now();
                a.last_paused = paused;
                checkpoint(app, &a.media, &state);
            }
            crate::media_session::set_state(app, &state);
            ended = matches!(state.status, Status::Ended | Status::Error) || !a.mpv.is_alive();
        }
    }
    note(
        "emit player state",
        app.emit_to(MAIN, PLAYER_EVENT, player.view()),
    );
    if ended {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            if let Some(p) = app.try_state::<Player>() {
                p.stop_failed();
            }
        });
    }
}

/// The started player. When it did not start, nothing will ever read the stream opened for it, so
/// the stream server must not keep it.
fn started_or_revoked<T>(
    streams: &StreamServer,
    lease: Option<&Lease>,
    started: Result<T, String>,
) -> Result<T, String> {
    if let (Err(_), Some(l)) = (&started, lease) {
        streams.revoke(l);
    }
    started
}

/// Save progress for continue-watching (and the Stremio library through the engine).
fn checkpoint(app: &AppHandle, media: &MediaRef, state: &PlayerState) {
    let Some(media_id) = media.media_id.clone() else {
        return;
    };
    if state.duration <= 0.0 || state.position <= 0.0 {
        return;
    }
    let body = json!({
        "mediaId": media_id,
        "type": media.kind.clone().unwrap_or_else(|| "movie".into()),
        "videoId": media.video_id,
        "name": media.name,
        "poster": media.poster,
        "positionSec": state.position,
        "durationSec": state.duration,
    });
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        note(
            "save progress",
            crate::engine_request(&app, "progress.save", body).await,
        );
    });
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// The real stream server over a stand-in sidecar that opens one stream and records a revoke.
    #[test]
    fn a_player_that_does_not_start_gives_its_stream_back() {
        let dir = std::env::temp_dir().join(format!("playright-lease-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sidecar = dir.join("sidecar");
        let id = "a".repeat(64);
        std::fs::write(
            &sidecar,
            format!(
                r#"#!/bin/sh
echo '{{"ready":true,"port":4123}}'
while read -r line; do
  n=$(printf '%s' "$line" | sed -E 's/.*"id":([0-9]+).*/\1/')
  case "$line" in
    *'"cmd":"revoke"'*) printf '%s\n' "$line" >> '{revoked}'; echo "{{\"id\":$n,\"ok\":{{}}}}" ;;
    *'"cmd":"open"'*) echo "{{\"id\":$n,\"ok\":{{\"lease\":\"{id}\",\"fileName\":\"a.mkv\",\"length\":1}}}}" ;;
    *'"cmd":"shutdown"'*) exit 0 ;;
  esac
done
"#,
                revoked = dir.join("revoked").display(),
            ),
        )
        .unwrap();
        std::fs::set_permissions(&sidecar, std::fs::Permissions::from_mode(0o700)).unwrap();

        let streams = StreamServer::new(sidecar, dir.join("cache"), STREAM_LIMITS);
        let lease = streams.lease(&"b".repeat(40), None, &[]).unwrap();

        assert_eq!(started_or_revoked(&streams, Some(&lease), Ok(7)), Ok(7));
        assert!(
            !dir.join("revoked").exists(),
            "a running player keeps its stream"
        );

        let failed: Result<(), String> = Err(MPV_MISSING.into());
        assert_eq!(
            started_or_revoked(&streams, Some(&lease), failed),
            Err(MPV_MISSING.to_string())
        );
        let sent = std::fs::read_to_string(dir.join("revoked")).unwrap_or_default();
        assert!(
            sent.contains(&id),
            "the sidecar was told to drop the stream"
        );

        drop(streams);
        let left = rightkit_fs::remove_tree(&dir, &rightkit_fs::RemoveOptions::new()).unwrap();
        assert_eq!(left.retained, 0);
    }
}
