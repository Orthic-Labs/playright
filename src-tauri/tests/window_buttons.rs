//! The main window's buttons, the tray and coming back, with a second page in the window as when a service is open.
//! No test harness, because macOS wants the event loop on the main thread. It shows a window, so it does nothing until it is
//! asked with `--run`, on a desktop where a window disturbs nobody. `--bare` leaves the app's hooks out: the shell alone.
use std::time::{Duration, Instant};

use playright::window::{hooks, press, show, Button};
use rightkit_tauri_shell::lifecycle::RevealSource;
use rightkit_tauri_shell::{Shell, ShellPlugin};
use tauri::webview::WebviewBuilder;
use tauri::{LogicalPosition, LogicalSize, Manager, WebviewUrl, Window};

/// Whether the window comes to say so. Its state follows the request a moment later.
fn becomes(window: &Window, state: fn(&Window) -> tauri::Result<bool>, wanted: bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    let (_open, never) = std::sync::mpsc::channel::<()>();
    while Instant::now() < deadline {
        if state(window).is_ok_and(|now| now == wanted) {
            return true;
        }
        if never.recv_timeout(Duration::from_millis(50)).is_ok() {
            break;
        }
    }
    false
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let asked = |what: &str| std::env::args().any(|arg| arg == what);
    if !asked("--run") {
        println!("not run: it shows a window; pass --run");
        return Ok(());
    }
    let scratch = std::env::temp_dir().join(format!("stream-window-{}", std::process::id()));
    let shell = Shell::builder("stream-window-test")
        .app_name("Stream window test")
        .close_to_tray(true)
        .state_dir(scratch.join("shell"));
    let shell = if asked("--bare") { shell } else { hooks(shell) };
    tauri::Builder::default()
        .plugin(ShellPlugin::builder().shell(shell.build()).build())
        .setup(|app| {
            let window = tauri::window::WindowBuilder::new(app, "main")
                .inner_size(800.0, 600.0)
                .build()?;
            for (label, top) in [("main", 0.0), ("svc-a", 300.0)] {
                let blank = WebviewUrl::External("about:blank".parse()?);
                window.add_child(
                    WebviewBuilder::new(label, blank),
                    LogicalPosition::new(0.0, top),
                    LogicalSize::new(800.0, 300.0),
                )?;
            }
            let app = app.handle().clone();
            std::thread::spawn(move || {
                let click = |button| press(&app, button).is_ok();
                let checks = [
                    (
                        "the window shows",
                        becomes(&window, Window::is_visible, true),
                    ),
                    (
                        "maximize",
                        click(Button::ToggleMaximize)
                            && becomes(&window, Window::is_maximized, true),
                    ),
                    (
                        "and back",
                        click(Button::ToggleMaximize)
                            && becomes(&window, Window::is_maximized, false),
                    ),
                    (
                        "minimize",
                        click(Button::Minimize) && becomes(&window, Window::is_minimized, true),
                    ),
                    ("a second launch restores it", {
                        show(&app, RevealSource::SecondInstance);
                        becomes(&window, Window::is_minimized, false)
                    }),
                    (
                        "close hides it",
                        click(Button::Close) && becomes(&window, Window::is_visible, false),
                    ),
                    (
                        "and keeps it",
                        app.get_window("main").is_some() && window.webviews().len() == 2,
                    ),
                    ("the tray brings it back", {
                        show(&app, RevealSource::Tray);
                        becomes(&window, Window::is_visible, true)
                    }),
                ];
                let mut failed = 0;
                for (what, held) in checks {
                    println!("{} {what}", if held { "pass" } else { "FAIL" });
                    failed += i32::from(!held);
                }
                app.exit(failed);
            });
            Ok(())
        })
        .build(tauri::test::mock_context(tauri::test::noop_assets()))?
        .run(|_, _| {});
    Ok(())
}
