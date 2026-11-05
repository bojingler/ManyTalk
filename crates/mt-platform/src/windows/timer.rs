//! A high-resolution waitable timer and an event, waited for together: [`HighResolutionTimer`],
//! the scheduler's timer thread's wait (ADR-026 B.4; the owner's decision D62, question 5, which
//! added its six `kernel32` functions to D52's list).
//!
//! Windows ends a timed wait of the standard library's `park_timeout` or `Condvar::wait_timeout`
//! on the system's timer tick, 15.6 ms by default, so a 1 ms sleep of the runtime lasted a tick
//! (ADR-024 B.8, the notes of slice N2.1). A waitable timer made with
//! `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION` ends on time without asking Windows for a finer tick —
//! what the standard library's `thread::sleep` uses —, and an auto-reset event beside it lets the
//! waiter be told of an earlier due time, or to stop, at once.

use std::ffi::c_void;
use std::io;
use std::ptr;
use std::time::Duration;

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    /// `HANDLE CreateWaitableTimerExW(LPSECURITY_ATTRIBUTES lpTimerAttributes, LPCWSTR
    /// lpTimerName, DWORD dwFlags, DWORD dwDesiredAccess)`: null on failure.
    fn CreateWaitableTimerExW(
        lp_timer_attributes: *const c_void,
        lp_timer_name: *const u16,
        dw_flags: u32,
        dw_desired_access: u32,
    ) -> *mut c_void;
    /// `HANDLE CreateEventW(LPSECURITY_ATTRIBUTES lpEventAttributes, BOOL bManualReset, BOOL
    /// bInitialState, LPCWSTR lpName)`: null on failure.
    fn CreateEventW(
        lp_event_attributes: *const c_void,
        b_manual_reset: i32,
        b_initial_state: i32,
        lp_name: *const u16,
    ) -> *mut c_void;
    /// `BOOL SetWaitableTimer(HANDLE hTimer, const LARGE_INTEGER *lpDueTime, LONG lPeriod,
    /// PTIMERAPCROUTINE pfnCompletionRoutine, LPVOID lpArgToCompletionRoutine, BOOL fResume)`; a
    /// `LARGE_INTEGER` is an `i64` in memory, and the routine, never given, a pointer.
    fn SetWaitableTimer(
        h_timer: *mut c_void,
        lp_due_time: *const i64,
        l_period: i32,
        pfn_completion_routine: *const c_void,
        lp_arg_to_completion_routine: *const c_void,
        f_resume: i32,
    ) -> i32;
    /// `BOOL SetEvent(HANDLE hEvent)`.
    fn SetEvent(h_event: *mut c_void) -> i32;
    /// `DWORD WaitForMultipleObjects(DWORD nCount, const HANDLE *lpHandles, BOOL bWaitAll, DWORD
    /// dwMilliseconds)`.
    fn WaitForMultipleObjects(
        n_count: u32,
        lp_handles: *const *mut c_void,
        b_wait_all: i32,
        dw_milliseconds: u32,
    ) -> u32;
    /// `BOOL CloseHandle(HANDLE hObject)`.
    fn CloseHandle(h_object: *mut c_void) -> i32;
}

/// `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION`: "Creates a high resolution timer. Use this value for
/// time-critical situations when short expiration delays on the order of a few milliseconds are
/// unacceptable. This value is supported in Windows 10, version 1803, and later" (Microsoft's
/// `CreateWaitableTimerExW`) — build 17134, older than every Windows 11 build. Without the flag
/// the timer is a synchronization timer: a completed wait resets it.
const CREATE_WAITABLE_TIMER_HIGH_RESOLUTION: u32 = 0x0000_0002;
/// `TIMER_MODIFY_STATE`, the right `SetWaitableTimer` needs.
const TIMER_MODIFY_STATE: u32 = 0x0000_0002;
/// `SYNCHRONIZE`, the right a wait needs.
const SYNCHRONIZE: u32 = 0x0010_0000;
/// `INFINITE`: a wait without a timeout.
const INFINITE: u32 = 0xFFFF_FFFF;
/// `WAIT_OBJECT_0`: the first handle of the array ended the wait.
const WAIT_OBJECT_0: u32 = 0;
/// `WAIT_FAILED`.
const WAIT_FAILED: u32 = 0xFFFF_FFFF;

/// What ended a [`HighResolutionTimer::wait`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Woken {
    /// The due time passed. A due time armed by an earlier `wait` and passed meanwhile may end a
    /// later one at once: a waiter reads its clock again after every wake.
    Due,
    /// [`HighResolutionTimer::signal`] was called, during the wait or since the last wait that
    /// answered `Signalled`: the event remembers one signal (auto-reset).
    Signalled,
}

/// A high-resolution waitable timer and an auto-reset event (ADR-026 B.4): [`wait`](Self::wait)
/// arms the timer for a relative due time and waits for whichever comes first, the due time or a
/// [`signal`](Self::signal) from another thread; the drop closes both handles. One thread waits
/// at a time — a second waiter would re-arm the timer for its own due time —, and any thread may
/// signal.
///
/// Where Windows refuses the high-resolution flag (before Windows 10 version 1803),
/// [`new`](Self::new) answers the error and nothing is made: the scheduler then keeps its waits as
/// they were, ended on the tick.
#[derive(Debug)]
pub struct HighResolutionTimer {
    /// The waitable timer: high resolution, a synchronization timer, unnamed, not inheritable.
    timer: *mut c_void,
    /// The event: auto-reset, initially not signalled, unnamed, not inheritable. Null only while
    /// [`new`](Self::new) has not made it yet, for the drop of a timer whose event failed.
    event: *mut c_void,
}

// SAFETY: the two fields are kernel handles of this process, owned by this value alone; a kernel
// object belongs to the process, not to the thread that made it, and every call below takes the
// handle by value and may be made from any thread, so the value may move between threads.
unsafe impl Send for HighResolutionTimer {}
// SAFETY: every method takes `&self` and may run on several threads at once: `SetEvent` and the
// waits are serialised by the system on the objects themselves, and two `wait`s at once would only
// re-arm the one timer for each other's due time — a semantic matter of the one-waiter contract
// above, never a memory access; the handles stay open until the drop, which a borrow of `&self`
// excludes.
unsafe impl Sync for HighResolutionTimer {}

impl HighResolutionTimer {
    /// Makes the timer (`CreateWaitableTimerExW` with `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION`)
    /// and the event (`CreateEventW`). A refusal of either — the flag unknown to a Windows before
    /// 10 version 1803, or the system out of handles — is the system's error.
    pub fn new() -> io::Result<HighResolutionTimer> {
        // SAFETY: null attributes and a null name ask for an unnamed timer with the default
        // security descriptor, its handle not inherited; the call reads no memory of ours. The
        // result is null, handled below, or a fresh handle that this value owns from here on and
        // the drop closes once.
        let timer = unsafe {
            CreateWaitableTimerExW(
                ptr::null(),
                ptr::null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_MODIFY_STATE | SYNCHRONIZE,
            )
        };
        if timer.is_null() {
            return Err(io::Error::last_os_error());
        }
        let mut made = HighResolutionTimer {
            timer,
            event: ptr::null_mut(),
        };
        // SAFETY: as for the timer: null attributes and name, an auto-reset event (`bManualReset`
        // FALSE) initially not signalled; the result is null — then `made` drops and closes the
        // timer alone — or a fresh handle owned by `made` from here on.
        let event = unsafe { CreateEventW(ptr::null(), 0, 0, ptr::null()) };
        if event.is_null() {
            return Err(io::Error::last_os_error());
        }
        made.event = event;
        Ok(made)
    }

    /// Waits for the first of two: `due` from now passing — the timer armed for it
    /// (`SetWaitableTimer`, relative, rounded up to the timer's 100 ns unit, once, no completion
    /// routine) — or a [`signal`](Self::signal), the one remembered since the last wait included.
    /// `None` waits for a signal alone. When both have happened, the signal is answered and the
    /// timer stays signalled for the next wait, which may then answer [`Woken::Due`] at once.
    pub fn wait(&self, due: Option<Duration>) -> io::Result<Woken> {
        let handles = [self.event, self.timer];
        let count = match due {
            None => 1,
            Some(due) => {
                // Negative: a time relative to now. At least one unit, so that a zero due time is
                // relative too (0 would be an absolute time, 1601, which has passed as well).
                let units = i64::try_from(due.as_nanos().div_ceil(100))
                    .unwrap_or(i64::MAX)
                    .max(1);
                let due_time = -units;
                // SAFETY: `self.timer` is this value's own handle, open until the drop, which the
                // borrow of `self` excludes; `due_time` lives on this frame for the call, which
                // reads it once; a period of 0 arms the timer once; no completion routine and no
                // argument are given, so the system keeps no pointer of ours; `fResume` FALSE
                // leaves the machine's power state alone.
                let armed = unsafe {
                    SetWaitableTimer(self.timer, &due_time, 0, ptr::null(), ptr::null(), 0)
                };
                if armed == 0 {
                    return Err(io::Error::last_os_error());
                }
                2
            }
        };
        // SAFETY: `handles` holds this value's two handles, open until the drop, which the borrow
        // of `self` excludes, and lives on this frame for the call; `count` (1 or 2) is at most
        // its length, so the system reads that many of them; the wait is for any one
        // (`bWaitAll` FALSE) without a timeout, and it changes nothing but the objects' states.
        let woken = unsafe { WaitForMultipleObjects(count, handles.as_ptr(), 0, INFINITE) };
        match woken {
            WAIT_OBJECT_0 => Ok(Woken::Signalled),
            w if w == WAIT_OBJECT_0 + 1 => Ok(Woken::Due),
            WAIT_FAILED => Err(io::Error::last_os_error()),
            other => Err(io::Error::other(format!(
                "WaitForMultipleObjects answered {other:#x}"
            ))),
        }
    }

    /// Sets the event (`SetEvent`): the current or the next [`wait`](Self::wait) answers
    /// [`Woken::Signalled`]; signals before that wait count as one.
    pub fn signal(&self) -> io::Result<()> {
        // SAFETY: `self.event` is this value's own handle, open until the drop, which the borrow
        // of `self` excludes; `SetEvent` changes the event's state and reads no memory of ours.
        let set = unsafe { SetEvent(self.event) };
        if set == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
}

impl Drop for HighResolutionTimer {
    fn drop(&mut self) {
        for handle in [self.timer, self.event] {
            if handle.is_null() {
                continue;
            }
            // SAFETY: `handle` is one of the two this value made and owns, each closed here once;
            // after the drop nothing can reach them, since every use was a borrow of this value,
            // and no wait can be under way on another thread while the value is being dropped.
            unsafe {
                CloseHandle(handle);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::time::Instant;

    /// ADR-026 B.4: due times end the waits about on time — far below the 15.6 ms tick that a
    /// `park_timeout` of 2 ms waits for —, not early.
    #[test]
    fn a_due_time_ends_the_wait_on_time() {
        let timer = HighResolutionTimer::new().expect("a high-resolution timer");
        let started = Instant::now();
        for _ in 0..10 {
            let wait = Instant::now();
            assert_eq!(
                timer.wait(Some(Duration::from_millis(2))).unwrap(),
                Woken::Due
            );
            assert!(
                wait.elapsed() >= Duration::from_micros(1_500),
                "early: {:?}",
                wait.elapsed()
            );
        }
        let elapsed = started.elapsed();
        assert!(
            elapsed < Duration::from_millis(100),
            "ten waits of 2 ms took {elapsed:?}: the timer is not high-resolution"
        );
        let zero = Instant::now();
        assert_eq!(timer.wait(Some(Duration::ZERO)).unwrap(), Woken::Due);
        assert!(
            zero.elapsed() < Duration::from_millis(100),
            "a zero due time"
        );
    }

    /// The signal ends a wait at once, from another thread, and before a wait it is remembered,
    /// once (an auto-reset event).
    #[test]
    fn a_signal_ends_a_wait_and_is_remembered_once() {
        let timer = Arc::new(HighResolutionTimer::new().expect("a high-resolution timer"));
        timer.signal().unwrap();
        timer.signal().unwrap();
        let started = Instant::now();
        assert_eq!(
            timer.wait(Some(Duration::from_secs(30))).unwrap(),
            Woken::Signalled,
            "a signal before the wait"
        );
        assert!(started.elapsed() < Duration::from_secs(5));
        assert_eq!(
            timer.wait(Some(Duration::from_millis(5))).unwrap(),
            Woken::Due,
            "two signals before a wait count as one"
        );
        let waiter = {
            let timer = Arc::clone(&timer);
            std::thread::spawn(move || {
                let started = Instant::now();
                (timer.wait(None).unwrap(), started.elapsed())
            })
        };
        let signalled = Instant::now();
        while !waiter.is_finished() && signalled.elapsed() < Duration::from_secs(30) {
            timer.signal().unwrap();
            std::thread::yield_now();
        }
        let (woken, _) = waiter.join().unwrap();
        assert_eq!(woken, Woken::Signalled, "a wait for a signal alone");
    }
}
