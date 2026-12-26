//! The app's only unsafe code (rightkit-lint.json `ffi`):
//! - [`remove_page_scripts`] for stripping Tauri's injected scripts from embedded service pages;
//! - [`watch_fullscreen`] for syncing a service page's HTML5 fullscreen element with the host window;
//! - [`is_memory_low`] for releasing parked views under OS memory pressure.
//!
//! The window mpv draws into is `rightkit_mpv::surface`.

mod memory;
#[cfg(any(windows, target_os = "macos"))]
mod page_scripts;

pub use memory::is_memory_low;
#[cfg(any(windows, target_os = "macos"))]
pub use page_scripts::{remove_page_scripts, watch_fullscreen};
