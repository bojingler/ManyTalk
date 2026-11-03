//! The measuring feature `placement` (ADR-025 H.4, "the cache's counts"; slice WS-P3.7; never
//! shipped): per worker the method cache's hits and misses, which every build counts, its
//! evictions — fills that replaced a valid entry of the current epoch, a collision of two
//! `(class, selector)` pairs in one of the 1 024 direct-mapped slots — and its clears, the
//! collections, the registry's installation and the epoch's moves that emptied it. The cache is
//! indexed by the selector's virtual address (Found 1), so the counts depend on the image's object
//! placement, the doit and the collections' copies alone, the same on every machine for one image,
//! doit and virtual layout; `manytalk` reports them as the command returns. The wrapper counts on
//! the fill and the clear only; a hit costs what it costs without it.

use super::{CacheEntry, MethodCache, Resolved};
use crate::Interpreter;
use mt_core::Oop;

/// [`MethodCache`] with its evictions and clears counted; everything else is the cache's
/// (`Deref`), its hits and misses among it.
pub struct CountingCache {
    cache: MethodCache,
    /// Fills that replaced a valid entry of the current epoch.
    pub evictions: u64,
    /// Times the cache was emptied.
    pub clears: u64,
}

impl Default for CountingCache {
    fn default() -> Self {
        Self::new()
    }
}

impl CountingCache {
    /// An empty cache.
    pub fn new() -> CountingCache {
        CountingCache {
            cache: MethodCache::new(),
            evictions: 0,
            clears: 0,
        }
    }

    /// [`MethodCache`]'s fill, counting an eviction when the slot held a valid entry of the
    /// current epoch.
    pub(crate) fn put(
        &mut self,
        class: u32,
        selector: Oop,
        method: Oop,
        resolved: Resolved,
        epoch: u64,
    ) {
        let index = MethodCache::index(class, selector);
        if let Some(Some(CacheEntry { epoch: e, .. })) = self.cache.entries.get(index)
            && *e == epoch
        {
            self.evictions += 1;
        }
        self.cache.put(class, selector, method, resolved, epoch);
    }

    /// Empties the cache, counting the clear.
    pub fn clear(&mut self) {
        self.clears += 1;
        self.cache.clear();
    }

    /// The address of the cache's first entry (its entries are one allocation).
    pub fn entries_address(&self) -> usize {
        self.cache.entries.as_ptr() as usize
    }
}

impl std::ops::Deref for CountingCache {
    type Target = MethodCache;

    #[inline]
    fn deref(&self) -> &MethodCache {
        &self.cache
    }
}

impl std::ops::DerefMut for CountingCache {
    #[inline]
    fn deref_mut(&mut self) -> &mut MethodCache {
        &mut self.cache
    }
}

/// One interpreter's method-cache counts since its creation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CacheCounts {
    /// Lookups the cache answered.
    pub hits: u64,
    /// Fills after a lookup it could not answer.
    pub misses: u64,
    /// Fills that replaced a valid entry of the current epoch.
    pub evictions: u64,
    /// Times the cache was emptied.
    pub clears: u64,
    /// The address of its first entry.
    pub entries: usize,
}

impl Interpreter {
    /// The method cache's counts since this interpreter was made (the measuring build).
    pub fn placement_cache_counts(&self) -> CacheCounts {
        CacheCounts {
            hits: self.cache.hits,
            misses: self.cache.misses,
            evictions: self.cache.evictions,
            clears: self.cache.clears,
            entries: self.cache.entries_address(),
        }
    }
}

/// The addresses of two hot functions, `mt_interp::exec::step::<Plain>` (the per-bytecode
/// dispatch) and `Interpreter::send_at::<Plain>` (the send): a page-sized slide of the binary
/// keeps a function's offset within its page, which tells how a build placed them.
pub fn hot_functions() -> [(&'static str, usize); 2] {
    [
        (
            "step",
            crate::exec::step::<mt_authority::Plain> as fn(_, _, _) -> _ as usize,
        ),
        (
            "send_at",
            Interpreter::send_at::<mt_authority::Plain> as fn(_, _, _, _, _, _, _) -> _ as usize,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fill_over_a_valid_entry_of_the_epoch_is_an_eviction() {
        // ADR-025 H.4: a collision of two (class, selector) pairs in one slot under one epoch
        // is an eviction; a fill of an empty slot or over another epoch's entry is not; a
        // clear is counted; hits and misses are the cache's own.
        let selector = |k: u64| Oop::from_address(0x0000_1000_0000_0000 + 8 * k);
        let slot = MethodCache::index(7, selector(1));
        let other = (2u64..1 << 20)
            .find(|&k| MethodCache::index(7, selector(k)) == slot)
            .expect("a colliding selector");
        let method = selector(99);
        let mut cache = CountingCache::new();
        cache.put(7, selector(1), method, Resolved::Body, 3);
        assert_eq!(cache.evictions, 0, "an empty slot");
        assert!(cache.get(7, selector(1), 3).is_some());
        cache.put(7, selector(other), method, Resolved::Body, 3);
        assert_eq!(cache.evictions, 1, "the slot held the epoch's entry");
        cache.put(7, selector(1), method, Resolved::Body, 4);
        assert_eq!(cache.evictions, 1, "another epoch's entry is stale");
        cache.clear();
        cache.put(7, selector(other), method, Resolved::Body, 4);
        assert_eq!((cache.evictions, cache.clears), (1, 1));
        assert_eq!((cache.hits, cache.misses), (1, 4));
    }
}
