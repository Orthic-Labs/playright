//! Windows only: a native child window inside the main window that mpv renders into (`--wid`).
//! It sits above the shell page in the video rectangle the UI reports, like a service view does;
//! the transport controls are laid out outside that rectangle. Created and moved on the UI thread.

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Arc;

use rightkit_content_views::Rect;
use tauri::{AppHandle, Manager};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, SetWindowPos, HWND_TOP, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_VISIBLE,
};

pub struct Surface {
    hwnd: Arc<AtomicIsize>,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

impl Surface {
    pub fn create(app: &AppHandle) -> Result<Self, String> {
        let window = app
            .get_webview_window(crate::services_hub::MAIN)
            .ok_or("main window is missing")?;
        let parent = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
        let slot = Arc::new(AtomicIsize::new(0));
        let out = slot.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        app.run_on_main_thread(move || {
            let class = wide("STATIC");
            // SAFETY: plain Win32 child-window creation on the UI thread with a valid parent.
            let hwnd = unsafe {
                CreateWindowExW(
                    0,
                    class.as_ptr(),
                    std::ptr::null(),
                    WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN,
                    0,
                    0,
                    1,
                    1,
                    parent as HWND,
                    std::ptr::null_mut(),
                    GetModuleHandleW(std::ptr::null()),
                    std::ptr::null(),
                )
            };
            out.store(hwnd as isize, Ordering::SeqCst);
            let _ = tx.send(());
        })
        .map_err(|e| e.to_string())?;
        rx.recv_timeout(std::time::Duration::from_secs(5))
            .map_err(|_| "video surface was not created")?;
        if slot.load(Ordering::SeqCst) == 0 {
            return Err("video surface could not be created".into());
        }
        Ok(Self { hwnd: slot })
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
        let _ = app.run_on_main_thread(move || {
            let h = hwnd.load(Ordering::SeqCst);
            if h == 0 {
                return;
            }
            // SAFETY: the handle is our own child window; SetWindowPos on the UI thread.
            unsafe {
                SetWindowPos(
                    h as HWND,
                    HWND_TOP,
                    (rect.x * scale).round() as i32,
                    (rect.y * scale).round() as i32,
                    (rect.width * scale).round().max(1.0) as i32,
                    (rect.height * scale).round().max(1.0) as i32,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
        });
    }

    pub fn destroy(self, app: &AppHandle) {
        let hwnd = self.hwnd.clone();
        let _ = app.run_on_main_thread(move || {
            let h = hwnd.swap(0, Ordering::SeqCst);
            if h != 0 {
                // SAFETY: our own child window, destroyed once on the UI thread.
                unsafe {
                    DestroyWindow(h as HWND);
                }
            }
        });
    }
}
