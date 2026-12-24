//! Windows only: a native child window inside the main window that mpv renders into (`--wid`).
//! It sits above the shell page in the video rectangle the UI reports, like a service view does;
//! the transport controls are laid out outside that rectangle. Created and moved on the UI thread.

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Arc;

use rightkit_content_views::Rect;
use tauri::{AppHandle, Manager};

pub struct Surface {
    hwnd: Arc<AtomicIsize>,
}

impl Surface {
    pub fn create(app: &AppHandle) -> Result<Self, String> {
        let window = app
            .get_webview_window(crate::services_hub::MAIN)
            .ok_or("main window is missing")?;
        let parent = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
        let (tx, rx) = std::sync::mpsc::channel();
        app.run_on_main_thread(move || {
            let made = rightkit_mpv::surface::create_child(parent).map_err(|e| e.to_string());
            if let Err(unsent) = tx.send(made) {
                // The caller stopped waiting, so nobody owns this window: destroy it here instead of leaking it.
                if let Ok(handle) = unsent.0 {
                    crate::note(
                        "destroy orphaned video surface",
                        rightkit_mpv::surface::destroy(handle),
                    );
                }
            }
        })
        .map_err(|e| e.to_string())?;
        let hwnd = rx
            .recv_timeout(std::time::Duration::from_secs(5))
            .map_err(|_| "video surface was not created".to_string())??;
        Ok(Self {
            hwnd: Arc::new(AtomicIsize::new(hwnd)),
        })
    }

    pub fn handle(&self) -> i64 {
        self.hwnd.load(Ordering::SeqCst) as i64
    }

    pub fn set_rect(&self, app: &AppHandle, rect: Rect) {
        let Some(window) = app.get_webview_window(crate::services_hub::MAIN) else {
            return;
        };
        let scale = window.scale_factor().unwrap_or(1.0);
        let hwnd = self.hwnd.clone();
        crate::note(
            "move video surface",
            app.run_on_main_thread(move || {
                let h = hwnd.load(Ordering::SeqCst);
                if h == 0 {
                    return;
                }
                crate::note(
                    "place video surface",
                    rightkit_mpv::surface::place(
                        h,
                        (rect.x * scale).round() as i32,
                        (rect.y * scale).round() as i32,
                        (rect.width * scale).round().max(1.0) as i32,
                        (rect.height * scale).round().max(1.0) as i32,
                    ),
                );
            }),
        );
    }

    pub fn destroy(self, app: &AppHandle) {
        let hwnd = self.hwnd.clone();
        crate::note(
            "destroy video surface",
            app.run_on_main_thread(move || {
                let h = hwnd.swap(0, Ordering::SeqCst);
                if h != 0 {
                    crate::note("destroy video surface", rightkit_mpv::surface::destroy(h));
                }
            }),
        );
    }
}
