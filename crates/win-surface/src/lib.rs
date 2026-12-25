//! The app's only unsafe code (rightkit-lint.json `ffi`): [`remove_page_scripts`], for the web views of other people's sites.
//! The window mpv draws into is `rightkit_mpv::surface`.

#[cfg(any(windows, target_os = "macos"))]
mod page_scripts;

#[cfg(any(windows, target_os = "macos"))]
pub use page_scripts::remove_page_scripts;
