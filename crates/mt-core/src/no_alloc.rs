//! The settlement guard of §27.6.8 and ADR-011 G requirement 5: while a [`NoAllocZone`] is
//! entered on the current thread, any allocation is a runtime bug. The flag lives here, safe
//! and dependency-free, so that `mt-ledger` can arm it and `mt-heap`'s debug global allocator
//! (the one crate below the ledger allowed `unsafe`, ADR-007) can check it.
//!
//! The check is per thread: settlement runs on the worker that settles, and the blocking
//! service pool of `mt-net` keeps allocating on its own threads.

use std::cell::Cell;

thread_local! {
    static SETTLING: Cell<u32> = const { Cell::new(0) };
    static BOUND: Cell<usize> = const { Cell::new(usize::MAX) };
    static REFUSES: Cell<bool> = const { Cell::new(false) };
    static UNMAPPED: Cell<bool> = const { Cell::new(false) };
    static LIVE: Cell<isize> = const { Cell::new(0) };
    static PEAK: Cell<isize> = const { Cell::new(0) };
    static LONGEST: Cell<usize> = const { Cell::new(0) };
}

/// Whether the current thread is inside a settlement zone.
pub fn is_active() -> bool {
    SETTLING.with(|s| s.get() > 0)
}

/// The largest allocation in bytes that the current thread may ask for: `usize::MAX`, but inside a
/// [`BoundedZone`].
pub fn bound() -> usize {
    BOUND.with(Cell::get)
}

/// Whether an allocation beyond the [`bound`] is refused, as a system without room refuses it, and not a panic
/// ([`BoundedZone::refusing`]).
pub fn refuses() -> bool {
    REFUSES.with(Cell::get)
}

/// Whether a test on the current thread has the system refuse a stack's mapping of `bytes` bytes
/// ([`BoundedZone::refusing`], [`UnmappedZone`]). Never in a build without assertions.
pub fn refuses_mapping(bytes: usize) -> bool {
    cfg!(debug_assertions) && (UNMAPPED.with(Cell::get) || refuses() && bytes > bound())
}

/// Counts an allocation of `taken` bytes of the current thread, and then the release of `freed`, for [`Tally`]. A
/// block that grows counts as both, as if it moved.
pub fn count(taken: usize, freed: usize) {
    let live = LIVE.with(Cell::get) + taken as isize;
    PEAK.with(|p| p.set(p.get().max(live)));
    LONGEST.with(|l| l.set(l.get().max(taken)));
    LIVE.with(|l| l.set(live - freed as isize));
}

/// What the current thread takes from a debug build's allocator from [`Tally::start`] on. For tests, one at
/// a time on each thread. A mapping of the system's, such as a large [`Stack`](crate::Stack)'s storage, is
/// none of that, and storage that moves from the allocator to a mapping counts as freed.
#[derive(Debug)]
pub struct Tally(isize);

impl Tally {
    /// Starts to count.
    pub fn start() -> Tally {
        let live = LIVE.with(Cell::get);
        PEAK.with(|p| p.set(live));
        LONGEST.with(|l| l.set(0));
        Tally(live)
    }

    /// The most bytes held at once so far, beyond those held at the start.
    pub fn peak(&self) -> usize {
        usize::try_from(PEAK.with(Cell::get) - self.0).unwrap_or(0)
    }

    /// The bytes of the longest single allocation so far.
    pub fn longest(&self) -> usize {
        LONGEST.with(Cell::get)
    }
}

/// Leaves every zone of the current thread at once: the allocator calls this before panicking
/// so that the panic machinery's own allocations do not recurse into the guard.
pub fn disarm() {
    SETTLING.with(|s| s.set(0));
    BOUND.with(|b| b.set(usize::MAX));
}

/// An RAII guard for tests: a single allocation of more bytes than its bound is a debug panic on this
/// thread until it is dropped. So a test shows that nothing long is asked for, and takes no memory where
/// that is not so. A mapping of the system's is no allocation ([`Tally`]), but a [`Stack`](crate::Stack)
/// that would take one is refused it as well ([`BoundedZone::refusing`]).
#[derive(Debug)]
pub struct BoundedZone(usize, bool);

impl BoundedZone {
    /// Enters a zone whose bound is `bytes`.
    pub fn enter(bytes: usize) -> BoundedZone {
        BoundedZone(
            BOUND.with(|b| b.replace(bytes)),
            REFUSES.with(|r| r.replace(false)),
        )
    }

    /// Enters a zone in which the system seems to have no more than `bytes` in one piece: whoever asks with
    /// `try_reserve` is refused, and any other allocation ends the program, as it would there.
    pub fn refusing(bytes: usize) -> BoundedZone {
        BoundedZone(
            BOUND.with(|b| b.replace(bytes)),
            REFUSES.with(|r| r.replace(true)),
        )
    }
}

impl Drop for BoundedZone {
    fn drop(&mut self) {
        // After `disarm` there is no bound to put back.
        BOUND.with(|b| {
            if b.get() != usize::MAX {
                b.set(self.0);
            }
        });
        REFUSES.with(|r| r.set(self.1));
    }
}

/// An RAII guard for tests: the system gives a [`Stack`](crate::Stack) of this thread no mapping until it is
/// dropped, as Linux does at its limit on their number. The allocator gives what it has.
#[derive(Debug)]
pub struct UnmappedZone(bool);

impl UnmappedZone {
    /// Enters a zone.
    pub fn enter() -> UnmappedZone {
        UnmappedZone(UNMAPPED.with(|u| u.replace(true)))
    }
}

impl Drop for UnmappedZone {
    fn drop(&mut self) {
        UNMAPPED.with(|u| u.set(self.0));
    }
}

/// An RAII guard: allocation on this thread is a debug panic until it is dropped (zones nest).
#[derive(Debug)]
pub struct NoAllocZone(());

impl NoAllocZone {
    /// Enters a zone.
    pub fn enter() -> NoAllocZone {
        SETTLING.with(|s| s.set(s.get() + 1));
        NoAllocZone(())
    }
}

impl Drop for NoAllocZone {
    fn drop(&mut self) {
        SETTLING.with(|s| s.set(s.get().saturating_sub(1)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zones_nest_per_thread() {
        assert!(!is_active());
        let outer = NoAllocZone::enter();
        assert!(is_active());
        {
            let _inner = NoAllocZone::enter();
            assert!(is_active());
        }
        assert!(is_active(), "the outer zone is still entered");
        let handle = std::thread::spawn(is_active);
        assert!(!handle.join().unwrap(), "another thread is unaffected");
        drop(outer);
        assert!(!is_active());
        let _zone = NoAllocZone::enter();
        disarm();
        assert!(!is_active());
    }
}
