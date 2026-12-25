//! The Windows child-window FFI the shell embeds mpv into (`--wid`), and [`remove_page_scripts`] for
//! the web views of other people's sites on both systems. This is the app's only unsafe code
//! (rightkit-lint.json `ffi`); the shell sees a small safe API over plain `isize` window handles.
//!
//! Thread rule: a window belongs to the thread that created it. [`create_child`], [`place`] and
//! [`destroy`] must run on the thread that owns the parent window (the UI thread). The functions check this and
//! return an error instead of acting from the wrong thread, and they refuse a handle that is no longer a window.

#[cfg(any(windows, target_os = "macos"))]
mod page_scripts;

#[cfg(windows)]
pub use imp::{create_child, destroy, place};
#[cfg(any(windows, target_os = "macos"))]
pub use page_scripts::remove_page_scripts;

#[cfg(windows)]
mod imp {
    use std::io;

    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GetWindowThreadProcessId, IsWindow, SetWindowPos, HWND_TOP,
        SWP_NOACTIVATE, SWP_SHOWWINDOW, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_VISIBLE,
    };

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Reject a zero or stale handle and a handle owned by another thread.
    fn check_owned(handle: isize) -> io::Result<HWND> {
        if handle == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "null window handle",
            ));
        }
        let hwnd = handle as HWND;
        // SAFETY: IsWindow accepts any handle value and only reports whether it names a live window.
        if unsafe { IsWindow(hwnd) } == 0 {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "window no longer exists",
            ));
        }
        // SAFETY: hwnd was just checked to be a live window; a null process-id out pointer is allowed.
        let owner = unsafe { GetWindowThreadProcessId(hwnd, std::ptr::null_mut()) };
        // SAFETY: GetCurrentThreadId has no preconditions.
        let current = unsafe { GetCurrentThreadId() };
        if owner != current {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "window belongs to another thread",
            ));
        }
        Ok(hwnd)
    }

    /// Create a visible 1x1 child window inside `parent` for mpv to render into; returns its handle (never 0).
    /// Call on the thread that owns `parent`.
    pub fn create_child(parent: isize) -> io::Result<isize> {
        let parent = check_owned(parent)?;
        let class = wide("STATIC");
        // SAFETY: a null module name asks for the calling process's own module handle.
        let module = unsafe { GetModuleHandleW(std::ptr::null()) };
        // SAFETY: `class` is a NUL-terminated UTF-16 string that outlives the call; `parent` is a live window owned
        // by this thread (checked above); the remaining pointers are documented as optional and null.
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
                parent,
                std::ptr::null_mut(),
                module,
                std::ptr::null(),
            )
        };
        if hwnd.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(hwnd as isize)
    }

    /// Move and size a window made by [`create_child`] (parent client pixels) and show it above its siblings.
    /// Call on the owning thread.
    pub fn place(handle: isize, x: i32, y: i32, width: i32, height: i32) -> io::Result<()> {
        let hwnd = check_owned(handle)?;
        // SAFETY: `hwnd` is a live window owned by this thread (checked above); HWND_TOP is a valid insert-after value.
        let ok = unsafe {
            SetWindowPos(
                hwnd,
                HWND_TOP,
                x,
                y,
                width.max(1),
                height.max(1),
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// Destroy a window made by [`create_child`]. Call once, on the owning thread; the handle is invalid afterwards.
    pub fn destroy(handle: isize) -> io::Result<()> {
        let hwnd = check_owned(handle)?;
        // SAFETY: `hwnd` is a live window owned by this thread (checked above), so DestroyWindow is allowed to run.
        let ok = unsafe { DestroyWindow(hwnd) };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}
