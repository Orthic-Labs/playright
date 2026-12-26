//! OS memory-pressure checks behind a small safe API (only `win-surface` holds FFI/unsafe).

/// Thresholds for Windows memory-pressure release: release an idle parked view when physical memory
/// use reaches 88% or available physical memory falls below 1.5 GiB.
#[cfg(any(windows, test))]
const WIN_LOW_MEM_LOAD_PCT: u32 = 88;
#[cfg(any(windows, test))]
const WIN_LOW_MEM_AVAIL_BYTES: u64 = 1536 * 1024 * 1024;

#[cfg(any(windows, test))]
fn windows_memory_is_low(load_pct: u32, avail_phys: u64) -> bool {
    load_pct >= WIN_LOW_MEM_LOAD_PCT || avail_phys < WIN_LOW_MEM_AVAIL_BYTES
}

/// macOS `kern.memorystatus_vm_pressure_level`: 1 = Normal, 2 = Warning, 4 = Critical.
#[cfg(any(target_os = "macos", test))]
const MAC_PRESSURE_WARN: i32 = 2;

#[cfg(any(target_os = "macos", test))]
fn mac_pressure_is_low(level: i32) -> bool {
    level >= MAC_PRESSURE_WARN
}

/// True when the OS reports low available memory or active memory pressure.
#[cfg(windows)]
pub fn is_memory_low() -> bool {
    #[repr(C)]
    struct MemoryStatusEx {
        length: u32,
        memory_load: u32,
        total_phys: u64,
        avail_phys: u64,
        total_page_file: u64,
        avail_page_file: u64,
        total_virtual: u64,
        avail_virtual: u64,
        avail_extended_virtual: u64,
    }
    extern "system" {
        fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> i32;
    }
    let mut status = MemoryStatusEx {
        length: core::mem::size_of::<MemoryStatusEx>() as u32,
        memory_load: 0,
        total_phys: 0,
        avail_phys: 0,
        total_page_file: 0,
        avail_page_file: 0,
        total_virtual: 0,
        avail_virtual: 0,
        avail_extended_virtual: 0,
    };
    // SAFETY: `status` is stack-allocated with its exact `dwLength` set as required by Win32 `GlobalMemoryStatusEx`.
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    ok != 0 && windows_memory_is_low(status.memory_load, status.avail_phys)
}

/// True when macOS reports warning or critical VM memory pressure.
#[cfg(target_os = "macos")]
pub fn is_memory_low() -> bool {
    use core::ffi::{c_char, c_int, c_void};
    extern "C" {
        fn sysctlbyname(
            name: *const c_char,
            oldp: *mut c_void,
            oldlenp: *mut usize,
            newp: *const c_void,
            newlen: usize,
        ) -> c_int;
    }
    let mut level: c_int = 0;
    let mut size = core::mem::size_of::<c_int>();
    let name = b"kern.memorystatus_vm_pressure_level\0";
    // SAFETY: `name` is NUL-terminated ASCII, `level` is a valid `c_int` buffer of length `size`, and `newp` is null (read-only).
    let rc = unsafe {
        sysctlbyname(
            name.as_ptr().cast::<c_char>(),
            (&mut level as *mut c_int).cast::<c_void>(),
            &mut size,
            core::ptr::null(),
            0,
        )
    };
    rc == 0 && mac_pressure_is_low(level)
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn is_memory_low() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    // rk-test: pure
    #[test]
    fn memory_pressure_thresholds_trigger_only_when_tight() {
        assert!(!windows_memory_is_low(50, 8 * 1024 * 1024 * 1024));
        assert!(windows_memory_is_low(88, 8 * 1024 * 1024 * 1024));
        assert!(windows_memory_is_low(40, 1024 * 1024 * 1024));
        assert!(!mac_pressure_is_low(1));
        assert!(mac_pressure_is_low(2));
        assert!(mac_pressure_is_low(4));
    }
}
