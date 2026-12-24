//! Media keys and the OS Now Playing tile for native playback (`rightkit-now-playing`). Service
//! pages publish their own media sessions through the web engine; nothing is registered for them.
//! Registration happens when native playback starts and is dropped when it ends, so the keys
//! belong to one owner at a time.

use std::sync::Mutex;
use std::time::Duration;

use rightkit_mpv::{PlayerState, Status};
use rightkit_now_playing::{Artwork, Command, Config, NowPlaying, State, Track};
use tauri::{AppHandle, Manager};

use crate::player::{ControlAction, MediaRef, Player};
use crate::{locked, note};

#[derive(Default)]
pub struct MediaSession(Mutex<Option<NowPlaying>>);

fn register(app: &AppHandle) -> Option<NowPlaying> {
    let config = Config::native("playright", "PlayRight");
    #[cfg(windows)]
    let config = {
        let window = app.get_webview_window(crate::services_hub::MAIN)?;
        let hwnd = window.hwnd().ok()?;
        config.with_window_handle(hwnd.0 as usize)
    };
    let handler_app = app.clone();
    NowPlaying::register(config, move |command| {
        let action = match command {
            Command::Play => Some(ControlAction::Resume),
            Command::Pause => Some(ControlAction::Pause),
            Command::Toggle => Some(ControlAction::TogglePause),
            Command::SeekBy(rightkit_now_playing::Direction::Forward, d) => {
                Some(ControlAction::SeekRelative(d.as_secs_f64()))
            }
            Command::SeekBy(rightkit_now_playing::Direction::Backward, d) => {
                Some(ControlAction::SeekRelative(-d.as_secs_f64()))
            }
            Command::Seek(rightkit_now_playing::Direction::Forward) => {
                Some(ControlAction::SeekRelative(10.0))
            }
            Command::Seek(rightkit_now_playing::Direction::Backward) => {
                Some(ControlAction::SeekRelative(-10.0))
            }
            Command::SetPosition(at) => Some(ControlAction::SeekAbsolute(at.as_secs_f64())),
            Command::Stop => {
                let app = handler_app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Some(p) = app.try_state::<Player>() {
                        p.stop_in_turn().await;
                    }
                });
                None
            }
            _ => None,
        };
        if let (Some(action), Some(p)) = (action, handler_app.try_state::<Player>()) {
            note("media key", p.control(action));
        }
    })
    .ok()
}

pub fn set_track(app: &AppHandle, media: &MediaRef) {
    let Some(session) = app.try_state::<MediaSession>() else {
        return;
    };
    let mut guard = locked(&session.0);
    if guard.is_none() {
        *guard = register(app);
    }
    if let Some(np) = guard.as_mut() {
        note(
            "media tile track",
            np.set_track(&Track {
                title: Some(media.name.clone()),
                artwork: media
                    .poster
                    .as_ref()
                    .filter(|p| p.starts_with("https://"))
                    .map(|p| Artwork::Url(p.clone())),
                ..Track::default()
            }),
        );
    }
}

pub fn set_state(app: &AppHandle, state: &PlayerState) {
    let Some(session) = app.try_state::<MediaSession>() else {
        return;
    };
    let mut guard = locked(&session.0);
    if let Some(np) = guard.as_mut() {
        let position = Some(Duration::from_secs_f64(state.position.max(0.0)));
        let s = match state.status {
            Status::Playing => State::Playing { position },
            Status::Paused => State::Paused { position },
            _ => State::Stopped,
        };
        note("media tile state", np.set_state(s));
    }
}

pub fn clear(app: &AppHandle) {
    if let Some(session) = app.try_state::<MediaSession>() {
        locked(&session.0).take();
    }
}
