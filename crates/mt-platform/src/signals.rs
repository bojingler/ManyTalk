//! The termination signals of `manytalk mcp` (ADR-035 C.3; the administrator's decision D127):
//! `signal`, declared by hand in an `unsafe extern "C"` block from the C library every Unix
//! executable links already — macOS's `libSystem`, Linux's `libc` —, so that `SIGINT` and
//! `SIGTERM` set a flag instead of ending the process, and the stdio host stops cleanly within
//! Claude Code's window (`SIGINT`, then `SIGTERM` 100 ms later, then `SIGKILL` 400 ms after that).
//!
//! [`on_termination`] installs one handler for both signals. The handler does one thing: it
//! stores `true` into the flag the caller handed over, an atomic store, which is
//! async-signal-safe (POSIX's list of what a handler may do holds no allocation, lock or I/O; a
//! lock-free atomic store takes none). `signal` on macOS and on glibc and musl has BSD semantics:
//! the handler stays installed after it ran, and a system call it interrupts is restarted, so a
//! thread blocked in a read of standard input goes on reading and a second signal sets the flag
//! again. Windows has no such signal from Claude Code — it closes standard input, then ends the
//! process tree 300 ms later — and nothing is added there: [`on_termination`] answers `false`.

use std::sync::atomic::AtomicBool;

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod imp {
    use std::ffi::c_int;
    use std::ptr;
    use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

    /// `SIGINT` and `SIGTERM`, 2 and 15 on macOS and on Linux alike (`signal.h`).
    const SIGINT: c_int = 2;
    const SIGTERM: c_int = 15;
    /// `SIG_ERR`: `(void (*)(int)) -1`.
    const SIG_ERR: usize = usize::MAX;

    unsafe extern "C" {
        /// `void (*signal(int sig, void (*func)(int)))(int)`: the previous disposition, or
        /// `SIG_ERR` with `errno` set. The handler is passed and answered as an address.
        fn signal(sig: c_int, func: usize) -> usize;
    }

    /// The flag the handler sets: a pointer to a `'static` [`AtomicBool`], null before
    /// [`install`] stored one.
    static FLAG: AtomicPtr<AtomicBool> = AtomicPtr::new(ptr::null_mut());

    /// The handler of both signals: one atomic load and, when a flag is installed, one atomic
    /// store — async-signal-safe, since neither allocates, locks nor calls the C library.
    extern "C" fn on_signal(_sig: c_int) {
        let flag = FLAG.load(Ordering::Acquire);
        if !flag.is_null() {
            // SAFETY: `FLAG` holds null or the address of a `'static AtomicBool` (`install`), which
            // lives for the rest of the process; an `AtomicBool` is shared through `&` alone.
            unsafe { (*flag).store(true, Ordering::Release) };
        }
    }

    pub(super) fn install(flag: &'static AtomicBool) -> bool {
        FLAG.store(ptr::from_ref(flag).cast_mut(), Ordering::Release);
        let handler = on_signal as extern "C" fn(c_int) as usize;
        [SIGINT, SIGTERM].into_iter().all(|sig| {
            // SAFETY: `signal` takes a signal number and the address of an `extern "C" fn(c_int)`
            // that lives for the process — `on_signal`, which only loads `FLAG` and stores into
            // the `'static` flag, both async-signal-safe —; it reads no memory of this process
            // and answers the previous disposition or `SIG_ERR`.
            unsafe { signal(sig, handler) != SIG_ERR }
        })
    }
}

/// Makes `SIGINT` and `SIGTERM` set `flag` instead of ending the process (ADR-035 C.3; D127):
/// whether both handlers were installed. The flag is the caller's to read; a later call replaces
/// the flag both signals set. On Windows nothing is installed and the answer is `false`: Claude
/// Code stops a stdio server there by closing its standard input.
pub fn on_termination(flag: &'static AtomicBool) -> bool {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        imp::install(flag)
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = flag;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SIGTERM` sent to this process by `/bin/kill`, run as a process (no foreign call of the
    /// test's own), sets the flag and ends nothing: the handler stays installed for `SIGINT`
    /// after it.
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn a_termination_signal_sets_the_flag_and_ends_nothing() {
        use std::sync::atomic::Ordering;
        static FLAG: AtomicBool = AtomicBool::new(false);
        assert!(on_termination(&FLAG));
        for signal in ["-TERM", "-INT"] {
            FLAG.store(false, Ordering::Release);
            let status = std::process::Command::new("/bin/kill")
                .arg(signal)
                .arg(std::process::id().to_string())
                .status()
                .expect("/bin/kill runs");
            assert!(status.success(), "{signal}");
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while !FLAG.load(Ordering::Acquire) {
                assert!(std::time::Instant::now() < deadline, "{signal} set no flag");
                std::thread::yield_now();
            }
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    #[test]
    fn nothing_is_installed_elsewhere() {
        static FLAG: AtomicBool = AtomicBool::new(false);
        assert!(!on_termination(&FLAG));
    }
}
