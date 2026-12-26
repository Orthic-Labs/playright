//! The main window's buttons, the tray and a second launch, while a service is open. RightKit's shell reaches the window as
//! a `WebviewWindow`, which Tauri gives out only while the window holds one page. With a service page beside the app's own the
//! shell's commands fail, a close is refused with nothing hidden, and nothing would bring the window back. The window itself
//! is still there (`get_window`), so those cases are answered here. With no service open the shell does all of it.
use rightkit_tauri_shell::lifecycle::{reveal_mode, RevealMode, RevealSource};
use rightkit_tauri_shell::{tray, windows, CloseDecision, ShellBuilder};
use serde::Deserialize;
use tauri::{AppHandle, Manager, Window};

use crate::note;
use crate::services_hub::{Services, MAIN};

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Button {
    Minimize,
    ToggleMaximize,
    Close,
}

/// One of the title bar's buttons. Close takes the same road as Alt+F4: a close request.
pub fn press(app: &AppHandle, button: Button) -> Result<(), String> {
    let window = app.get_window(MAIN).ok_or("the main window is missing")?;
    match button {
        Button::Minimize => window.minimize(),
        Button::ToggleMaximize => window.is_maximized().and_then(|maximized| {
            if maximized {
                window.unmaximize()
            } else {
                window.maximize()
            }
        }),
        Button::Close => window.close(),
    }
    .map_err(|e| e.to_string())
}

/// Where the pointer is in the window, in CSS pixels, on the Mac. A service page is a second view over this window's
/// own, and this one is not told that the pointer went into it, so the title bar asks while a tab is open under it.
#[cfg(target_os = "macos")]
pub fn pointer_at(app: &AppHandle) -> Option<(f64, f64)> {
    let window = app.get_window(MAIN)?;
    // The pointer is given at the main screen's scale, the window at its own.
    let screen = window.primary_monitor().ok()??.scale_factor();
    let pointer = window.cursor_position().ok()?.to_logical::<f64>(screen);
    // Under the overlay title bar the page fills the whole frame.
    let scale = window.scale_factor().ok()?;
    let frame = window.outer_position().ok()?.to_logical::<f64>(scale);
    Some((pointer.x - frame.x, pointer.y - frame.y))
}

/// Elsewhere the page hears the pointer leave.
#[cfg(not(target_os = "macos"))]
pub fn pointer_at(_app: &AppHandle) -> Option<(f64, f64)> {
    None
}

/// The main window while the shell cannot reach it.
fn shared(app: &AppHandle) -> Option<Window> {
    match app.get_webview_window(MAIN) {
        Some(_) => None,
        None => app.get_window(MAIN),
    }
}

/// The shell's hooks for a close request and a second launch.
pub fn hooks(shell: ShellBuilder) -> ShellBuilder {
    shell
        .on_close_requested(|app, label| match shared(app) {
            Some(window) if label == MAIN => {
                hide(app, &window);
                CloseDecision::Prevent
            }
            _ => CloseDecision::Allow,
        })
        .on_second_instance(|app, _, _| show(app, RevealSource::SecondInstance))
}

/// To the tray, as the shell does it. The service that was in front is paused, unless it is one that plays on (music).
fn hide(app: &AppHandle, window: &Window) {
    note("hide the window", window.hide());
    if app.try_state::<Services>().is_some() {
        Services::window_shown(app, false);
    }
}

/// Bring the window back, the open service as it was left.
pub fn show(app: &AppHandle, source: RevealSource) {
    let Some(window) = shared(app) else {
        windows::reveal_with(app, None, source);
        return;
    };
    if reveal_mode(app, source) != RevealMode::Foreground {
        return;
    }
    note("restore the window", window.unminimize());
    note("show the window", window.show());
    note("focus the window", window.set_focus());
    if app.try_state::<Services>().is_some() {
        Services::window_shown(app, true);
    }
}

/// "Show Stream" in the tray's menu. The shell answers it too, and does nothing while a service is open.
pub fn on_menu(app: &AppHandle, id: &str) {
    if id == tray::ID_SHOW && shared(app).is_some() {
        show(app, RevealSource::Tray);
    }
}

/// A click on the Dock icon while no window shows.
#[cfg(target_os = "macos")]
pub fn on_reopen(app: &AppHandle) {
    if shared(app).is_some() {
        show(app, RevealSource::Reopen);
    }
}

/// A left click on the tray icon: on Windows it shows the window, or hides the one in front. On the Mac it opens the menu.
pub fn on_tray_click(app: &AppHandle) {
    let Some(window) = shared(app).filter(|_| cfg!(windows)) else {
        return;
    };
    if window.is_visible().unwrap_or(false) && window.is_focused().unwrap_or(false) {
        hide(app, &window);
    } else {
        show(app, RevealSource::Tray);
    }
}
