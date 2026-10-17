//! The debug global allocator of ADR-003 ("a debug `#[global_allocator]` wrapper asserts that
//! no allocation happens inside settlement paths") and ADR-011 G requirement 5: while
//! `mt_core::no_alloc::NoAllocZone` is entered on the current thread, a Rust allocation
//! panics. Compiled into debug builds only; release builds use the system allocator directly.
//! This crate is one of the two allowed `unsafe` (ADR-007), which `GlobalAlloc` needs.

#[cfg(debug_assertions)]
mod enabled {
    use std::alloc::{GlobalAlloc, Layout, System};

    /// The system allocator behind the settlement check.
    pub struct SettlementGuardedAlloc;

    fn check(layout: Layout) {
        if mt_core::no_alloc::is_active() {
            // Leave the zone first: the panic machinery allocates.
            mt_core::no_alloc::disarm();
            panic!(
                "settlement must never allocate (§27.6.8): a {}-byte allocation inside a NoAllocZone",
                layout.size()
            );
        }
    }

    // SAFETY: every method forwards to `System` with the same layout after a check that does
    // not allocate; the contract of `GlobalAlloc` is `System`'s.
    unsafe impl GlobalAlloc for SettlementGuardedAlloc {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            check(layout);
            // SAFETY: forwarded unchanged.
            unsafe { System.alloc(layout) }
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            // SAFETY: `ptr` was allocated by `System` with `layout` through this allocator.
            unsafe { System.dealloc(ptr, layout) }
        }

        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            check(layout);
            // SAFETY: forwarded unchanged.
            unsafe { System.alloc_zeroed(layout) }
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            check(layout);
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
}
