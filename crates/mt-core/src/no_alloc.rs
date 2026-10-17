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
}

/// Whether the current thread is inside a settlement zone.
pub fn is_active() -> bool {
    SETTLING.with(|s| s.get() > 0)
}

/// Leaves every zone of the current thread at once: the allocator calls this before panicking
/// so that the panic machinery's own allocations do not recurse into the guard.
pub fn disarm() {
    SETTLING.with(|s| s.set(0));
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
