//! A clock that keeps counting while the machine sleeps (ADR-T01 F row H13, on the branch
//! TESSERA; its decisions T43 and T46; ADR-007's note of slice tessera-hood-clock): the reading
//! a lease holder's timer takes, so that the time its machine spent suspended counts against the
//! lease (TESSERA's Appendix A: "on a timer that keeps counting while its machine is suspended";
//! §6.4.3).
//!
//! Rust's `Instant` does not count it on macOS (`clock_gettime(CLOCK_UPTIME_RAW)`) nor on Linux
//! (`CLOCK_MONOTONIC`), and its zero point is no fixed instant; so [`continuous_micros`] asks the
//! system itself, through one foreign function per platform, declared by hand as the crate's rule
//! asks:
//!
//! - macOS: `clock_gettime` with `CLOCK_MONOTONIC` (6), from `libSystem`; Apple's manual: it
//!   "will continue to increment while the system is asleep". It is the wall clock less the boot
//!   time (`kern.boottime`), which the kernel moves with every setting of the wall clock, so it
//!   counts from the boot in microseconds (its nanoseconds are whole microseconds) and does not
//!   jump; it runs at the wall clock's rate, which the time service slews by at most 500 ppm.
//! - Linux: the same function with `CLOCK_BOOTTIME` (7), from the C library: `CLOCK_MONOTONIC`
//!   with the time suspended added, zero at the boot. Declared for 64-bit Linux alone, whose
//!   `timespec` is two 64-bit fields; 32-bit Linux answers `None`.
//! - Windows: `QueryInterruptTime` of the api set `api-ms-win-core-realtime-l1-1-1` (linked
//!   `raw-dylib`, as the crate's other functions), not `kernel32`: Microsoft's page names
//!   `Kernel32.dll`, but Windows 11's `kernel32.dll` does not export it (the integrator's check of
//!   2026-12-03: only `QueryUnbiasedInterruptTime` is there; `KernelBase.dll` and the api sets
//!   `-l1-1-1` and `-l1-1-2` export it), and a `raw-dylib` import that is missing stops the whole
//!   executable from loading. The interrupt-time count in 100 ns units, zero at the boot and
//!   "biased" by the time spent in sleep or hibernation, which `QueryUnbiasedInterruptTime` leaves
//!   out. It moves at each clock tick (0.5 to 15.625 ms, the system's timer resolution) and cannot
//!   fail.
//!
//! Elsewhere, and where the call fails, the answer is `None`: the primitive fails, and the lease
//! holder then grants no lease (T46: unavailable, never a lease on a clock that stopped). Each
//! call stands in one `unsafe` block with its `// SAFETY:` comment, two in this module, one per
//! arm. Sleep itself is not tested here (no test can suspend the machine); ADR-T01's notes of the
//! slice give the manual check.

/// Microseconds since the machine's boot on a monotonic clock that keeps counting while the
/// machine sleeps or hibernates (ADR-T01 F row H13; T43, T46): never decreasing within a boot,
/// the same for every process of the machine, so that readings taken by a process and by its
/// successor after a restart compare. `None` where the platform has no such clock or the call
/// fails (see the module's documentation for each platform's function and resolution).
pub fn continuous_micros() -> Option<u64> {
    imp::continuous_micros()
}

/// Whole microseconds of a `timespec`'s two fields; `None` for a negative field, nanoseconds of
/// a second or more, or a sum beyond `u64`.
#[cfg(any(
    test,
    target_os = "macos",
    all(target_os = "linux", target_pointer_width = "64")
))]
fn micros_of_timespec(seconds: i64, nanos: i64) -> Option<u64> {
    let seconds = u64::try_from(seconds).ok()?;
    let nanos = u64::try_from(nanos).ok().filter(|&n| n < 1_000_000_000)?;
    seconds.checked_mul(1_000_000)?.checked_add(nanos / 1_000)
}

/// Whole microseconds of an interrupt-time count of 100 ns units (Windows).
#[cfg(any(test, windows))]
fn micros_of_interrupt_time(units: u64) -> u64 {
    units / 10
}

#[cfg(any(
    target_os = "macos",
    all(target_os = "linux", target_pointer_width = "64")
))]
mod imp {
    use std::ffi::c_int;

    /// macOS's `CLOCK_MONOTONIC` (`_time.h`'s `clockid_t`): counts while the machine sleeps.
    #[cfg(target_os = "macos")]
    const CLOCK: c_int = 6;
    /// Linux's `CLOCK_BOOTTIME` (`linux/time.h`): `CLOCK_MONOTONIC` and the time suspended.
    #[cfg(target_os = "linux")]
    const CLOCK: c_int = 7;

    /// `struct timespec { time_t tv_sec; long tv_nsec; }` on macOS and on 64-bit Linux, where
    /// `time_t` and `long` are both 64 bits (glibc's and musl's alike).
    #[repr(C)]
    struct Timespec {
        tv_sec: i64,
        tv_nsec: i64,
    }

    unsafe extern "C" {
        /// `int clock_gettime(clockid_t clock_id, struct timespec *tp)`: 0, the time stored in
        /// `*tp`; or -1 with `errno` set, `*tp` untouched. `clockid_t` is an `int` on Linux and
        /// an enumeration of `int` size on macOS.
        fn clock_gettime(clock_id: c_int, tp: *mut Timespec) -> c_int;
    }

    pub(super) fn continuous_micros() -> Option<u64> {
        let mut now = Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: `clock_gettime` takes a clock's number and a pointer to `now`, a `timespec` of
        // the system's layout (two 64-bit fields here) that this frame owns and lends exclusively
        // for the call; it writes that one struct at most and keeps no pointer after it returns.
        // An unknown clock is answered -1, never undefined behaviour.
        let status = unsafe { clock_gettime(CLOCK, &raw mut now) };
        if status != 0 {
            return None;
        }
        super::micros_of_timespec(now.tv_sec, now.tv_nsec)
    }
}

#[cfg(windows)]
mod imp {
    // The api set where the function first appeared, not `kernel32`, whose Windows 11 build does
    // not export it whatever Microsoft's page says (see the module's documentation).
    #[link(name = "api-ms-win-core-realtime-l1-1-1", kind = "raw-dylib")]
    unsafe extern "system" {
        /// `VOID QueryInterruptTime(PULONGLONG lpInterruptTime)`: the interrupt-time count in
        /// 100 ns units since the boot, sleep and hibernation included (Windows 10 and later;
        /// `realtimeapiset.h`, the api set `api-ms-win-core-realtime-l1-1-1`).
        fn QueryInterruptTime(lp_interrupt_time: *mut u64);
    }

    pub(super) fn continuous_micros() -> Option<u64> {
        let mut units = 0u64;
        // SAFETY: `QueryInterruptTime` writes one `ULONGLONG` through the pointer, here to
        // `units`, which this frame owns and lends exclusively for the call; it keeps no pointer
        // after it returns and cannot fail.
        unsafe { QueryInterruptTime(&raw mut units) };
        Some(super::micros_of_interrupt_time(units))
    }
}

#[cfg(not(any(
    target_os = "macos",
    all(target_os = "linux", target_pointer_width = "64"),
    windows
)))]
mod imp {
    pub(super) fn continuous_micros() -> Option<u64> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timespec_is_whole_microseconds() {
        assert_eq!(micros_of_timespec(0, 0), Some(0));
        assert_eq!(
            micros_of_timespec(139_758, 483_952_000),
            Some(139_758_483_952)
        );
        // Nanoseconds below a microsecond are dropped, never rounded up.
        assert_eq!(micros_of_timespec(1, 999_999_999), Some(1_999_999));
        assert_eq!(micros_of_timespec(-1, 0), None);
        assert_eq!(micros_of_timespec(1, -1), None);
        assert_eq!(micros_of_timespec(1, 1_000_000_000), None);
        assert_eq!(micros_of_timespec(i64::MAX, 0), None);
    }

    #[test]
    fn an_interrupt_time_is_whole_microseconds() {
        assert_eq!(micros_of_interrupt_time(0), 0);
        assert_eq!(micros_of_interrupt_time(19), 1);
        assert_eq!(micros_of_interrupt_time(10_000_000), 1_000_000);
        assert_eq!(micros_of_interrupt_time(u64::MAX), u64::MAX / 10);
    }
}
