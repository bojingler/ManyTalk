//! macOS's foreign calls behind safe wrappers (ADR-032 D.8; the owner's decision D94, question
//! 13): `sysctlbyname`, declared by hand in an `unsafe extern "C"` block and linked from
//! `libSystem`, which every macOS executable links already.
//!
//! - [`sysctl_u64`]: a numeric `sysctl` value by name — `hw.memsize` for the heap's default
//!   ceiling (E.8), `hw.perflevelN.physicalcpu` for the performance cores the count-up takes
//!   first (D.4). Its `std`-only fallback, [`sysctl_process_u64`], runs `/usr/sbin/sysctl -n` as a
//!   process (D.8's row: a few ms, not measured).

use std::ffi::{CStr, c_char, c_int, c_void};
use std::process::Command;

unsafe extern "C" {
    /// `int sysctlbyname(const char *name, void *oldp, size_t *oldlenp, void *newp, size_t
    /// newlen)`: 0 on success, -1 with `errno` set otherwise.
    fn sysctlbyname(
        name: *const c_char,
        oldp: *mut c_void,
        oldlenp: *mut usize,
        newp: *mut c_void,
        newlen: usize,
    ) -> c_int;
}

/// The numeric `sysctl` value `name` (`sysctlbyname`): an integer of 4 or 8 bytes, unsigned;
/// `None` when the name is unknown, the call fails or the value has another size.
pub(crate) fn sysctl_u64(name: &CStr) -> Option<u64> {
    let mut value = [0u8; 8];
    let mut len = value.len();
    // SAFETY: `name` is a NUL-terminated string borrowed for the call; `oldp` and `oldlenp`
    // describe `value`, a live 8-byte buffer this frame owns, so the system writes at most `len`
    // (8) bytes there and stores the value's length in `len`; `newp` is null with `newlen` 0, so
    // nothing is set. The call keeps no pointer after it returns.
    let result = unsafe {
        sysctlbyname(
            name.as_ptr(),
            value.as_mut_ptr().cast::<c_void>(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if result != 0 {
        return None;
    }
    match len {
        4 => Some(u64::from(u32::from_ne_bytes(value[..4].try_into().ok()?))),
        8 => Some(u64::from_ne_bytes(value)),
        _ => None,
    }
}

/// The numeric `sysctl` value `name` read from `/usr/sbin/sysctl -n name` run as a process: the
/// `std`-only fallback of [`sysctl_u64`] (ADR-032 D.8). `None` when the process cannot run, fails,
/// or prints no number.
pub(crate) fn sysctl_process_u64(name: &str) -> Option<u64> {
    let output = Command::new("/usr/sbin/sysctl")
        .args(["-n", name])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    std::str::from_utf8(&output.stdout)
        .ok()?
        .trim()
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_numeric_value_by_name() {
        let cpus = sysctl_u64(c"hw.physicalcpu").expect("hw.physicalcpu");
        assert!(cpus >= 1);
        assert_eq!(sysctl_process_u64("hw.physicalcpu"), Some(cpus));
        assert_eq!(sysctl_u64(c"hw.no.such.name"), None);
        assert_eq!(sysctl_process_u64("hw.no.such.name"), None);
    }
}
