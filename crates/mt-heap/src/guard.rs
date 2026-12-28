//! The debug global allocator of ADR-003 ("a debug `#[global_allocator]` wrapper asserts that
//! no allocation happens inside settlement paths") and ADR-011 G requirement 5: while
//! `mt_core::no_alloc::NoAllocZone` is entered on the current thread, a Rust allocation
//! panics, and so does one beyond the bound of a test's `BoundedZone`. Compiled into debug builds only; release builds use the system allocator directly.
//! This crate is one of the two allowed `unsafe` (ADR-007), which `GlobalAlloc` needs.

#[cfg(debug_assertions)]
mod enabled {
    use std::alloc::{GlobalAlloc, Layout, System};

    /// The system allocator behind the settlement check.
    pub struct SettlementGuardedAlloc;

    /// Whether the allocation goes on to the system; a zone's panic if it may not be asked for.
    fn check(size: usize) -> bool {
        if mt_core::no_alloc::is_active() {
            // Leave the zone first: the panic machinery allocates.
            mt_core::no_alloc::disarm();
            panic!(
                "settlement must never allocate (§27.6.8): a {size}-byte allocation inside a NoAllocZone"
            );
        }
        let bound = mt_core::no_alloc::bound();
        if size <= bound {
            return true;
        }
        if mt_core::no_alloc::refuses() {
            return false;
        }
        mt_core::no_alloc::disarm();
        panic!("a {size}-byte allocation inside a BoundedZone of {bound} bytes");
    }

    // SAFETY: every method forwards to `System` with the same layout after a check that does
    // not allocate, or answers null, which says that there is no memory; the contract of `GlobalAlloc` is
    // `System`'s.
    unsafe impl GlobalAlloc for SettlementGuardedAlloc {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            if !check(layout.size()) {
                return std::ptr::null_mut();
            }
            mt_core::no_alloc::count(layout.size(), 0);
            // SAFETY: forwarded unchanged.
            unsafe { System.alloc(layout) }
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            mt_core::no_alloc::count(0, layout.size());
            // SAFETY: `ptr` was allocated by `System` with `layout` through this allocator.
            unsafe { System.dealloc(ptr, layout) }
        }

        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            if !check(layout.size()) {
                return std::ptr::null_mut();
            }
            mt_core::no_alloc::count(layout.size(), 0);
            // SAFETY: forwarded unchanged.
            unsafe { System.alloc_zeroed(layout) }
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            if !check(new_size) {
                return std::ptr::null_mut();
            }
            mt_core::no_alloc::count(new_size, layout.size());
            // SAFETY: `ptr` was allocated by `System` with `layout`; `new_size` is the caller's.
            unsafe { System.realloc(ptr, layout, new_size) }
        }
    }

    #[global_allocator]
    static GUARD: SettlementGuardedAlloc = SettlementGuardedAlloc;
}

/// Whether this build checks allocations against the settlement zone.
pub const fn settlement_guard_enabled() -> bool {
    cfg!(debug_assertions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mt_core::no_alloc::NoAllocZone;

    #[test]
    fn allocation_outside_a_zone_is_fine() {
        let _zone = NoAllocZone::enter();
        drop(_zone);
        let v: Vec<u8> = vec![1, 2, 3];
        assert_eq!(v.len(), 3);
        assert_eq!(settlement_guard_enabled(), cfg!(debug_assertions));
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "settlement must never allocate")]
    fn allocation_inside_a_zone_panics_in_debug_builds() {
        let _zone = NoAllocZone::enter();
        let v: Vec<u64> = Vec::with_capacity(64);
        drop(v);
    }

    #[cfg(debug_assertions)]
    #[test]
    fn a_long_allocation_inside_a_bounded_zone_panics_in_debug_builds() {
        let long = |bytes: usize| {
            std::panic::catch_unwind(|| {
                let _zone = mt_core::no_alloc::BoundedZone::enter(1 << 16);
                drop(vec![0u8; bytes]);
            })
        };
        assert!(long(1 << 16).is_ok());
        assert!(long((1 << 16) + 1).is_err());
        let grown = std::panic::catch_unwind(|| {
            let mut v = vec![0u8; 1 << 10];
            let _zone = mt_core::no_alloc::BoundedZone::enter(1 << 16);
            v.reserve_exact(1 << 20);
        });
        assert!(grown.is_err());
        let zone = mt_core::no_alloc::BoundedZone::refusing(1 << 16);
        assert!(Vec::<u8>::new().try_reserve_exact(1 << 20).is_err());
        assert!(Vec::<u8>::new().try_reserve_exact(1 << 10).is_ok());
        drop(zone);
        drop(vec![0u8; 1 << 20]);
    }

    #[cfg(debug_assertions)]
    #[test]
    fn a_tally_counts_what_is_held_at_once() {
        let held = vec![0u8; 1 << 12];
        let tally = mt_core::no_alloc::Tally::start();
        drop(held);
        drop(vec![0u8; 1 << 10]);
        assert_eq!((tally.peak(), tally.longest()), (0, 1 << 10));
        let mut grown = Vec::<u8>::with_capacity(1 << 13);
        grown.reserve_exact(1 << 14);
        assert_eq!(tally.longest(), 1 << 14);
        assert_eq!(tally.peak(), (1 << 13) + (1 << 14) - (1 << 12));
    }
}
