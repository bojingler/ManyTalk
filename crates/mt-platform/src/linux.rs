//! Linux's foreign call behind its safe wrapper (ADR-032 D.3, D.8; the owner's decision D94,
//! question 13): `sched_setaffinity`, declared by hand in an `unsafe extern "C"` block from the C
//! library every Linux executable links already. The machine's memory and processors are read
//! from `/proc` and `/sys` as files (`crate::memory`, `crate::topology`), and `madvise` serves
//! both Unix systems (`crate::pages`).
//!
//! Compiled and run on Linux alone: the release machine has no Linux target installed, so this
//! module was first built, linted and tested on the owner's Linux machine (slice WS-R1P.4,
//! 2026-11-12: fifteen copy threads pinned in either order, each to its processor); the parsers it
//! leans on are portable and tested everywhere on fixtures.

use std::ffi::{c_int, c_void};

unsafe extern "C" {
    /// `int sched_setaffinity(pid_t pid, size_t cpusetsize, const cpu_set_t *mask)`: 0 on
    /// success, -1 with `errno` set; a `pid` of 0 is the calling thread.
    fn sched_setaffinity(pid: c_int, cpusetsize: usize, mask: *const c_void) -> c_int;
}

/// Pins the calling thread to processor `cpu` (`sched_setaffinity` of the calling thread; D.3):
/// whether Linux took it. A processor the process may not use, or one past the mask's 2¹⁶ bits,
/// is refused and leaves the thread as it was.
pub(crate) fn pin_current_thread(cpu: u32) -> bool {
    if cpu >= 1 << 16 {
        return false;
    }
    // A mask of whole words wide enough for `cpu`, at least `cpu_set_t`'s 1 024 bits.
    let words = (cpu as usize / 64 + 1).max(16);
    let mut mask = vec![0u64; words];
    mask[cpu as usize / 64] |= 1 << (cpu % 64);
    // SAFETY: `mask` is a live buffer of `words * 8` bytes this frame owns, a CPU set in the
    // kernel's layout (bit n % 64 of word n / 64 is CPU n); the call reads that many bytes
    // and keeps no pointer to them, and a pid of 0 changes the calling thread alone.
    let result = unsafe { sched_setaffinity(0, words * 8, mask.as_ptr().cast::<c_void>()) };
    result == 0
}
