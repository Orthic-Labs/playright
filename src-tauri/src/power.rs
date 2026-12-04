//! Sleep and keep-awake around native playback (`rightkit-power`): the display stays on while
//! mpv plays, and playback pauses before the system sleeps. Service pages handle their own.

use std::sync::Mutex;

use rightkit_power::{Power, PowerAssertion, PowerKind};
use tauri::{AppHandle, Manager};

use crate::{locked, note};

pub struct PowerState {
    power: Power,
    awake: Mutex<Option<PowerAssertion>>,
}

pub fn install(app: &AppHandle) {
    let power = Power::spawn(|| {});
    let hook_app = app.clone();
    power.on_suspending(move || {
        if let Some(p) = hook_app.try_state::<crate::player::Player>() {
            note(
                "pause before sleep",
                p.control(crate::player::ControlAction::Pause),
            );
        }
    });
    app.manage(PowerState {
        power,
        awake: Mutex::new(None),
    });
}

/// Hold the display awake while native playback runs; release it otherwise.
pub fn playing(app: &AppHandle, on: bool) {
    let Some(state) = app.try_state::<PowerState>() else {
        return;
    };
    let mut awake = locked(&state.awake);
    if on && awake.is_none() {
        *awake = match state
            .power
            .keep_awake("Playing video", PowerKind::SystemAndDisplay)
        {
            Ok(assertion) => Some(assertion),
            Err(e) => {
                eprintln!("playright: keep display awake: {e}");
                None
            }
        };
    } else if !on {
        awake.take();
    }
}
