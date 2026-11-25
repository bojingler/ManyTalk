//! A console's Ctrl-C, Ctrl-Break and closed window (the administrator's decision D139; ADR-035's
//! notes of slice WS-K38, point 3, as built by slice WS-MC4): `SetConsoleCtrlHandler` of
//! `kernel32`, declared by hand and linked `raw-dylib` as the module's other functions are, called
//! once with a handler that lives for the process. The handler is POSIX's signal handler's
//! counterpart: it stores the event's meaning — Ctrl-C and Ctrl-Break as `SIGINT`'s, the window
//! closed as `SIGHUP`'s — and then the caller's flag, two atomic stores, and answers TRUE for the
//! three events it takes, so that the console's default handler, which calls `ExitProcess`
//! (`0xC000013A`), does not run and the host stops on its own. The system runs a handler on a
//! thread it creates for each event; for a closed window it ends the process once the handler
//! returns, or after its own timeout (`SPI_GETHUNGAPPTIMEOUT`, 5 s by default), so the handler
//! waits there until the host's own exit ends the process, or [`CLOSE_WAIT`] passed. Logging off
//! and shutting down reach services alone and are answered FALSE. The handler never panics (an
//! unwinding out of an `extern "system"` function aborts), takes no lock and writes nothing to the
//! console.

use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, Ordering};
use std::time::Duration;

/// `CTRL_C_EVENT`.
pub(crate) const CTRL_C_EVENT: u32 = 0;
/// `CTRL_BREAK_EVENT`.
pub(crate) const CTRL_BREAK_EVENT: u32 = 1;
/// `CTRL_CLOSE_EVENT`: the console window closed (or its last process detached).
pub(crate) const CTRL_CLOSE_EVENT: u32 = 2;

/// How long the handler of a closed window waits for the host's own exit before it answers:
/// inside the system's 5 s.
pub(crate) const CLOSE_WAIT: Duration = Duration::from_secs(4);

/// `PHANDLER_ROUTINE`: `BOOL WINAPI HandlerRoutine(DWORD dwCtrlType)`.
type HandlerRoutine = unsafe extern "system" fn(u32) -> i32;

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    /// `BOOL SetConsoleCtrlHandler(PHANDLER_ROUTINE HandlerRoutine, BOOL Add)`.
    fn SetConsoleCtrlHandler(handler_routine: Option<HandlerRoutine>, add: i32) -> i32;
}

/// The flag the handler sets: a pointer to a `'static` [`AtomicBool`], null before [`install`]
/// stored one.
static FLAG: AtomicPtr<AtomicBool> = AtomicPtr::new(ptr::null_mut());

/// The meaning of the event the handler ran for last, as a signal's number — 2 (`SIGINT`) for
/// Ctrl-C and Ctrl-Break, 1 (`SIGHUP`) for a closed window —, 0 before it ran.
static LAST: AtomicI32 = AtomicI32::new(0);

/// Whether [`install`] registered the handler already: the system calls every handler registered,
/// the last first, so it is registered once whatever the calls.
static INSTALLED: AtomicBool = AtomicBool::new(false);

/// The handler (the module documentation): the event's meaning stored, then the flag; Ctrl-C and
/// Ctrl-Break answered handled at once, a closed window after [`CLOSE_WAIT`] at most, anything
/// else not handled.
pub(crate) extern "system" fn on_console_event(event: u32) -> i32 {
    let meaning = match event {
        CTRL_C_EVENT | CTRL_BREAK_EVENT => 2,
        CTRL_CLOSE_EVENT => 1,
        _ => return 0,
    };
    LAST.store(meaning, Ordering::Release);
    let flag = FLAG.load(Ordering::Acquire);
    if !flag.is_null() {
        // SAFETY: `FLAG` holds null or the address of a `'static AtomicBool` (`install`), which
        // lives for the rest of the process; an `AtomicBool` is shared through `&` alone.
        unsafe { (*flag).store(true, Ordering::Release) };
    }
    if event == CTRL_CLOSE_EVENT {
        // The system ends the process once this returns: the host's stop has this long, and its
        // own exit ends this thread with the process.
        std::thread::sleep(CLOSE_WAIT);
    }
    1
}

/// Has the console's Ctrl-C, Ctrl-Break and closed window set `flag` (the handler registered
/// once; a later call replaces the flag): whether the handler is registered. A process whose
/// parent ignores Ctrl-C — an attribute a child inherits — gets no call for it, and keeps
/// ignoring it; Ctrl-Break is never ignored.
pub(crate) fn install(flag: &'static AtomicBool) -> bool {
    FLAG.store(ptr::from_ref(flag).cast_mut(), Ordering::Release);
    if INSTALLED.load(Ordering::Acquire) {
        return true;
    }
    let handler: HandlerRoutine = on_console_event;
    // SAFETY: `SetConsoleCtrlHandler` takes the address of an `extern "system" fn(u32) -> i32`
    // that lives for the process — `on_console_event`, which only stores into two statics and the
    // `'static` flag, and sleeps — and TRUE to add it; it reads no memory of this process but the
    // function it is given, and answers nonzero on success.
    let added = unsafe { SetConsoleCtrlHandler(Some(handler), 1) } != 0;
    if added {
        INSTALLED.store(true, Ordering::Release);
    }
    added
}

/// The meaning the handler stored last, as a signal's number, 0 before it ran.
pub(crate) fn last() -> i32 {
    LAST.load(Ordering::Acquire)
}
