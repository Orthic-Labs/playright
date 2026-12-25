//! The background update check: RightKit's loop with Stream's values. It only tells the window what it found; download and
//! install wait for the person. It is off until the window says that setup is done and the switch in Settings is on.
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rightkit_tauri_shell::background_update::{status, BackgroundUpdateStatus, Host, Schedule};
use rightkit_tauri_shell::background_update_session::start_outside_owner_session;
use tauri::{AppHandle, Emitter, Wry};

use crate::note;
use crate::services_hub::MAIN;

const EVENT: &str = "update-status";
static WANTED: AtomicBool = AtomicBool::new(false);

/// Start the loop once, from setup. A session that QA drives never polls.
pub fn start(app: &AppHandle) {
    start_outside_owner_session(
        app.clone(),
        Host::<Wry> {
            schedule: Schedule {
                initial_delay: Duration::from_secs(30),
                regular_delay: Duration::from_secs(6 * 60 * 60),
                not_ready_delay: Duration::from_secs(60),
            },
            allowed_tiers: &["patch", "update"],
            ready: || WANTED.load(Ordering::Relaxed),
            request_headers: || Box::pin(async { Vec::new() }),
            // Stream is free: every update is for everyone.
            tier_eligible: |_| true,
            publish: |app, found| note("tell of an update", app.emit_to(MAIN, EVENT, found)),
            sink: |_, _| {},
        },
        rightkit_control::owner_session().is_some(),
    );
}

/// What the last background check found.
#[tauri::command]
pub fn update_status() -> BackgroundUpdateStatus {
    status()
}

/// Turn the background check on or off.
#[tauri::command]
pub fn set_update_checks(on: bool) {
    WANTED.store(on, Ordering::Relaxed);
}
