//! The termination signals of `manytalk mcp` (ADR-035 C.3; the administrator's decision D127):
//! `signal`, declared by hand in an `unsafe extern "C"` block from the C library every Unix
//! executable links already — macOS's `libSystem`, Linux's `libc` —, so that `SIGINT` and
//! `SIGTERM` set a flag instead of ending the process, and the stdio host stops cleanly within
//! Claude Code's window (`SIGINT`, then `SIGTERM` 100 ms later, then `SIGKILL` 400 ms after that).
//! Since the administrator's decision D134 (slice WS-MC3b) `manytalk serve` catches them too, to
//! remove the token files it wrote before it ends as the signal would have ended it. Since the
//! administrator's decision D139 (slice WS-K38) the same handler takes a third signal, `SIGHUP` —
//! the terminal closed under the process —, through the same `signal` (no foreign function is
//! added; ADR-007's note of 2026-11-24).
//!
//! [`on_termination`] installs one handler for the three signals. The handler does two things: it
//! stores the signal's number, which [`last_termination_signal`] answers, and `true` into the flag
//! the caller handed over — two atomic stores, which are async-signal-safe (POSIX's list of what a
//! handler may do holds no allocation, lock or I/O; a lock-free atomic store takes none). `signal`
//! on macOS and on glibc and musl has BSD semantics: the handler stays installed after it ran, and
//! a system call it interrupts is restarted, so a thread blocked in a read of standard input goes
//! on reading and a second signal sets the flag again. [`on_termination`] leaves an ignored
//! `SIGHUP` ignored — a process `nohup` started has it so (D139) —, and
//! [`on_termination_unless_ignored`] every signal the process ignores, as a background job of a
//! non-interactive shell has `SIGINT`. [`end_by`] puts a signal's default
//! disposition back — `signal` again, with `SIG_DFL` — and sends the signal to the process by
//! `/bin/kill`, a process and no foreign call, so that the process ends as an uncaught signal ends
//! it and its parent reads the same status. Windows has no such signal from Claude Code — it
//! closes standard input, then ends the process tree 300 ms later —; a console's Ctrl-C,
//! Ctrl-Break and closed window are its counterparts there (the administrator's decision D139,
//! built by slice WS-MC4 as ADR-035's notes of slice WS-K38 designed it): [`on_termination`]
//! registers a handler with `SetConsoleCtrlHandler` that makes the same two stores — Ctrl-C and
//! Ctrl-Break meaning [`TerminationSignal::Interrupt`], the window closed
//! [`TerminationSignal::Hangup`] — and answers them handled, so that the console's default
//! handler, `ExitProcess` with `0xC000013A`, does not run; [`end_by`] exits with that status.

use std::sync::atomic::AtomicBool;

/// A termination signal [`on_termination`] catches (D127): `SIGINT` or `SIGTERM`, and since slice
/// WS-K38 `SIGHUP`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminationSignal {
    /// `SIGHUP`, 1: the terminal closed (slice WS-K38).
    Hangup,
    /// `SIGINT`, 2: a terminal's Ctrl-C.
    Interrupt,
    /// `SIGTERM`, 15: `kill`'s default.
    Terminate,
}

impl TerminationSignal {
    /// The three, in the order of their numbers.
    pub const ALL: [TerminationSignal; 3] = [
        TerminationSignal::Hangup,
        TerminationSignal::Interrupt,
        TerminationSignal::Terminate,
    ];

    /// The signal's number, the same on macOS and on Linux (`signal.h`).
    pub fn number(self) -> i32 {
        match self {
            TerminationSignal::Hangup => 1,
            TerminationSignal::Interrupt => 2,
            TerminationSignal::Terminate => 15,
        }
    }

    /// The signal's name without its `SIG` prefix, as `kill -<name>` takes it.
    pub fn name(self) -> &'static str {
        match self {
            TerminationSignal::Hangup => "HUP",
            TerminationSignal::Interrupt => "INT",
            TerminationSignal::Terminate => "TERM",
        }
    }

    /// The signal of a number, `None` for any other.
    pub fn of_number(number: i32) -> Option<TerminationSignal> {
        TerminationSignal::ALL
            .into_iter()
            .find(|signal| signal.number() == number)
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod imp {
    use std::ffi::c_int;
    use std::ptr;
    use std::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, Ordering};

    /// `SIGHUP`, `SIGINT` and `SIGTERM`, 1, 2 and 15 on macOS and on Linux alike (`signal.h`),
    /// the signals the handler is installed for.
    const SIGNALS: [c_int; 3] = [1, 2, 15];
    /// `SIG_ERR`: `(void (*)(int)) -1`.
    const SIG_ERR: usize = usize::MAX;
    /// `SIG_DFL`: `(void (*)(int)) 0`, the default disposition (D134).
    const SIG_DFL: usize = 0;
    /// `SIG_IGN`: `(void (*)(int)) 1`, the signal ignored (D134).
    const SIG_IGN: usize = 1;

    unsafe extern "C" {
        /// `void (*signal(int sig, void (*func)(int)))(int)`: the previous disposition, or
        /// `SIG_ERR` with `errno` set. The handler is passed and answered as an address.
        fn signal(sig: c_int, func: usize) -> usize;
    }

    /// The flag the handler sets: a pointer to a `'static` [`AtomicBool`], null before
    /// [`install`] stored one.
    static FLAG: AtomicPtr<AtomicBool> = AtomicPtr::new(ptr::null_mut());

    /// The number of the signal the handler ran for last, 0 before it ran (D134).
    static LAST: AtomicI32 = AtomicI32::new(0);

    /// The handler of the three signals: one atomic store of the signal's number, one atomic load
    /// and, when a flag is installed, one atomic store — async-signal-safe, since none allocates,
    /// locks nor calls the C library. The number is stored first, so that a reader who sees the
    /// flag set sees the number too.
    extern "C" fn on_signal(sig: c_int) {
        LAST.store(sig, Ordering::Release);
        let flag = FLAG.load(Ordering::Acquire);
        if !flag.is_null() {
            // SAFETY: `FLAG` holds null or the address of a `'static AtomicBool` (`install`), which
            // lives for the rest of the process; an `AtomicBool` is shared through `&` alone.
            unsafe { (*flag).store(true, Ordering::Release) };
        }
    }

    /// `SIGHUP`'s number, the one signal [`install`] leaves ignored when the process ignores it
    /// (the administrator's decision D139: `nohup` keeps it ignored).
    const SIGHUP: c_int = 1;

    /// Catches `sig` with [`on_signal`]: whether it was caught, or, with `keep_ignored`, left
    /// ignored because the process ignores it (D134) — the textbook order, `SIG_IGN` first, whose
    /// answer tells the previous disposition, then the handler unless that was `SIG_IGN`.
    fn catch(sig: c_int, keep_ignored: bool) -> bool {
        let handler = on_signal as extern "C" fn(c_int) as usize;
        if keep_ignored {
            // SAFETY: `signal` takes a signal number and `SIG_IGN`, a disposition and no address
            // of this process; it reads no memory of this process and answers the previous
            // disposition or `SIG_ERR`.
            let previous = unsafe { signal(sig, SIG_IGN) };
            if previous == SIG_ERR {
                return false;
            }
            if previous == SIG_IGN {
                return true;
            }
        }
        // SAFETY: `signal` takes a signal number and the address of an `extern "C" fn(c_int)` that
        // lives for the process — `on_signal`, which only loads `FLAG` and stores into the
        // `'static` flag, both async-signal-safe —; it reads no memory of this process and answers
        // the previous disposition or `SIG_ERR`.
        unsafe { signal(sig, handler) != SIG_ERR }
    }

    /// `SIGINT` and `SIGTERM` caught whatever their disposition was (D127: `manytalk mcp`'s clean
    /// stop), `SIGHUP` unless the process ignores it (D139). Answers whether every signal not
    /// left ignored was caught.
    pub(super) fn install(flag: &'static AtomicBool) -> bool {
        FLAG.store(ptr::from_ref(flag).cast_mut(), Ordering::Release);
        SIGNALS.into_iter().all(|sig| catch(sig, sig == SIGHUP))
    }

    /// As [`install`], but every signal the process ignores stays ignored (D134). Answers whether
    /// every signal not ignored was caught.
    pub(super) fn install_unless_ignored(flag: &'static AtomicBool) -> bool {
        FLAG.store(ptr::from_ref(flag).cast_mut(), Ordering::Release);
        SIGNALS.into_iter().all(|sig| catch(sig, true))
    }

    /// The number of the signal the handler ran for last, 0 before it ran.
    pub(super) fn last() -> c_int {
        LAST.load(Ordering::Acquire)
    }

    /// Puts `sig`'s default disposition back (D134): whether `signal` took it.
    pub(super) fn restore_default(sig: c_int) -> bool {
        // SAFETY: `signal` takes a signal number and `SIG_DFL`, a disposition and no address of
        // this process: it reads no memory of this process and answers the previous disposition
        // or `SIG_ERR`.
        unsafe { signal(sig, SIG_DFL) != SIG_ERR }
    }
}

/// Makes `SIGINT` and `SIGTERM` (ADR-035 C.3; D127) and `SIGHUP` (the administrator's decision
/// D139; slice WS-K38) set `flag` instead of ending the process: whether every handler was
/// installed. The flag is the caller's to read; a later call replaces the flag the signals set.
/// `SIGINT` and `SIGTERM` are caught even when the process ignores them (`manytalk mcp`'s clean
/// stop, WS-MC1b); an ignored `SIGHUP` stays ignored, so that `nohup` keeps it ignored (D139). On
/// Windows (D139; slice WS-MC4) a console's Ctrl-C and Ctrl-Break set the flag as `SIGINT` does
/// and its closed window as `SIGHUP` does (`SetConsoleCtrlHandler`); Claude Code stops a stdio
/// server there by closing its standard input, which needs none of it. Elsewhere nothing is
/// installed and the answer is `false`.
pub fn on_termination(flag: &'static AtomicBool) -> bool {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        imp::install(flag)
    }
    #[cfg(windows)]
    {
        crate::windows::console::install(flag)
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    {
        let _ = flag;
        false
    }
}

/// As [`on_termination`], but a signal this process ignores — a background job of a
/// non-interactive shell starts with `SIGINT` ignored, a process `nohup` started with `SIGHUP` —
/// stays ignored, so that the caller changes nothing the signal did before (the administrator's
/// decision D134: `manytalk serve`): whether every signal not ignored was caught. On Windows as
/// [`on_termination`]: a process whose parent ignores Ctrl-C inherits that and gets no call for
/// it, so it keeps ignoring it as before, and Ctrl-Break, which no process ignores, and a closed
/// window still reach the handler (slice WS-MC4).
pub fn on_termination_unless_ignored(flag: &'static AtomicBool) -> bool {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        imp::install_unless_ignored(flag)
    }
    #[cfg(windows)]
    {
        crate::windows::console::install(flag)
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    {
        let _ = flag;
        false
    }
}

/// The termination signal the handler of [`on_termination`] ran for last (D134), `None` before it
/// ran: on Windows a console's Ctrl-C or Ctrl-Break as [`TerminationSignal::Interrupt`], its
/// closed window as [`TerminationSignal::Hangup`] (slice WS-MC4).
pub fn last_termination_signal() -> Option<TerminationSignal> {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        TerminationSignal::of_number(imp::last())
    }
    #[cfg(windows)]
    {
        TerminationSignal::of_number(crate::windows::console::last())
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    {
        None
    }
}

/// The status a console's default handler ends a process with on Windows, `STATUS_CONTROL_C_EXIT`
/// (`0xC000013A`): what [`end_by`] exits with there, so that a parent reads what it read before
/// the handler was installed (D134's "as it did before"; slice WS-MC4).
pub const CONTROL_C_EXIT: u32 = 0xC000_013A;

/// Ends the process as `signal` ends a process that does not catch it (the administrator's
/// decision D134: `manytalk serve`, once it has removed its token files, ends with the status it
/// ended with before it caught the signal): on macOS and Linux the signal's default disposition
/// put back (`signal` with `SIG_DFL`) and the signal sent to this process by `/bin/kill`, run as a
/// process — no foreign call but `signal` —, after which the process ends at once, its parent
/// reading "ended by the signal".
///
/// **The fallback** (the review of slice WS-MC3b, n1): when the disposition cannot be put back, or
/// `/bin/kill` cannot be started or answers a failure — a minimal container without it —, the
/// process exits at once; when the signal was sent and the process still runs two seconds later,
/// it exits then; and on every other system it exits at once. Each time with 128 and the signal's
/// number, 129, 130 or 143: what a shell reports for a process the signal ended, but its parent's
/// `waitpid` then reads an exit code, not the signal — the one case where the status differs
/// from the one before D134. On Windows (slice WS-MC4) the process exits at once with
/// [`CONTROL_C_EXIT`], the status the console's default handler gave it before.
pub fn end_by(signal: TerminationSignal) -> ! {
    #[cfg(windows)]
    {
        let _ = signal;
        std::process::exit(CONTROL_C_EXIT as i32)
    }
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    if imp::restore_default(signal.number()) {
        use std::process::{Command, Stdio};
        let sent = Command::new("/bin/kill")
            .arg(format!("-{}", signal.name()))
            .arg(std::process::id().to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        if sent {
            // The signal is pending or delivered: the process ends when it is, at the latest as
            // this thread's next sleep is interrupted by it. Not sent: the fallback, at once.
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            while std::time::Instant::now() < deadline {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
    }
    #[cfg(not(windows))]
    std::process::exit(128 + signal.number())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SIGTERM` sent to this process by `/bin/kill`, run as a process (no foreign call of the
    /// test's own), sets the flag and ends nothing: the handler stays installed for `SIGINT`
    /// after it, and for `SIGHUP` (slice WS-K38) — unless this process ignores `SIGHUP` (a test
    /// run under `nohup`), which `on_termination` then leaves ignored (D139).
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    fn a_termination_signal_sets_the_flag_and_ends_nothing() {
        use std::sync::atomic::Ordering;
        static FLAG: AtomicBool = AtomicBool::new(false);
        // Asked before the handler is installed: a child inherits an ignored signal.
        let hangup_ignored = ignored_here("-HUP");
        assert!(on_termination(&FLAG));
        for signal in ["-TERM", "-INT", "-HUP"] {
            if signal == "-HUP" && hangup_ignored {
                println!("SIGHUP is ignored here, and stays ignored");
                continue;
            }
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
            // D134: the handler stored the signal's number before the flag.
            let expected = match signal {
                "-TERM" => TerminationSignal::Terminate,
                "-INT" => TerminationSignal::Interrupt,
                _ => TerminationSignal::Hangup,
            };
            assert_eq!(last_termination_signal(), Some(expected), "{signal}");
        }
    }

    /// Whether this process ignores `signal`: a `/bin/sleep` it starts, which inherits an ignored
    /// signal, outlives it by two seconds.
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    fn ignored_here(signal: &str) -> bool {
        let mut sleeper = std::process::Command::new("/bin/sleep")
            .arg("60")
            .spawn()
            .expect("/bin/sleep runs");
        let sent = std::process::Command::new("/bin/kill")
            .arg(signal)
            .arg(sleeper.id().to_string())
            .status()
            .expect("/bin/kill runs");
        assert!(sent.success(), "{signal}");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while std::time::Instant::now() < deadline {
            if sleeper.try_wait().unwrap().is_some() {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let _ = sleeper.kill();
        let _ = sleeper.wait();
        true
    }

    /// Slice WS-MC4 (D139): the console handler, called directly as the system calls it on a
    /// thread of its own, sets the flag and answers handled for Ctrl-C and Ctrl-Break — meaning
    /// `SIGINT` —, and for a closed window — `SIGHUP` — after its wait; it leaves logging off and
    /// shutting down unhandled, the flag as it was. Registered, it is registered once.
    #[cfg(windows)]
    #[test]
    fn the_console_handler_sets_the_flag_and_answers_handled() {
        use crate::windows::console::{CLOSE_WAIT, on_console_event};
        use std::sync::atomic::Ordering;
        static FLAG: AtomicBool = AtomicBool::new(false);
        assert!(
            on_termination(&FLAG),
            "SetConsoleCtrlHandler registered the handler"
        );
        assert!(on_termination_unless_ignored(&FLAG));
        for event in [0, 1] {
            FLAG.store(false, Ordering::Release);
            assert_eq!(on_console_event(event), 1, "event {event} handled");
            assert!(FLAG.load(Ordering::Acquire), "event {event} set the flag");
            assert_eq!(
                last_termination_signal(),
                Some(TerminationSignal::Interrupt)
            );
        }
        for event in [5, 6, 3, 99] {
            FLAG.store(false, Ordering::Release);
            assert_eq!(on_console_event(event), 0, "event {event} not handled");
            assert!(!FLAG.load(Ordering::Acquire), "event {event} set no flag");
        }
        let started = std::time::Instant::now();
        assert_eq!(on_console_event(2), 1);
        assert!(started.elapsed() >= CLOSE_WAIT);
        assert!(FLAG.load(Ordering::Acquire));
        assert_eq!(last_termination_signal(), Some(TerminationSignal::Hangup));
        assert_eq!(CONTROL_C_EXIT as i32, -1_073_741_510);
    }

    #[test]
    fn the_signals_are_named_and_numbered_as_kill_takes_them() {
        // D134: `end_by` sends `kill -<name>`, and the fallback's status is 128 + the number.
        for (signal, number, name) in [
            (TerminationSignal::Hangup, 1, "HUP"),
            (TerminationSignal::Interrupt, 2, "INT"),
            (TerminationSignal::Terminate, 15, "TERM"),
        ] {
            assert_eq!(signal.number(), number);
            assert_eq!(signal.name(), name);
            assert_eq!(TerminationSignal::of_number(number), Some(signal));
        }
        assert_eq!(
            TerminationSignal::ALL.map(TerminationSignal::number),
            [1, 2, 15]
        );
        assert_eq!(TerminationSignal::of_number(0), None);
        assert_eq!(TerminationSignal::of_number(9), None);
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    #[test]
    fn nothing_is_installed_elsewhere() {
        static FLAG: AtomicBool = AtomicBool::new(false);
        assert!(!on_termination(&FLAG));
        assert_eq!(last_termination_signal(), None);
    }
}
