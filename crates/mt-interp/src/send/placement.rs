//! The measuring feature `placement` (ADR-025 H.4, "the cache's counts"; slice WS-P3.7; never
//! shipped): per worker the method cache's hits and misses, which every build counts, its
//! evictions — fills that replaced a valid entry of the current epoch: since slice WS-SC1
//! (ADR-026 B.5 as amended for 0.7.0, D153) a fill of a set whose two ways both hold the epoch's
//! entries, its least recently used given up — and its clears, the collections, the registry's
//! installation and the epoch's moves that emptied it. The cache is indexed by the
//! selector's identity hash since slice WS-SC1 (by its virtual address before, ADR-025's
//! Found 1), so the counts depend on the image's contents, the doit and when the collections fall
//! alone, no longer on the image's object placement, a shifted virtual layout or the frozen code
//! region's (`--gc-frozen-code on`): the same on every machine for one image and doit;
//! `manytalk` reports them as the command returns. The wrapper counts on the fill and the clear
//! only; a hit costs what it costs without it.
//!
//! **B.5's candidates** (ADR-026 B.5 and B.6 item 5; slice WS-P4.1). With the run option
//! `MT_CACHE_SIMS=on` (read once; off by default, so that the measuring build's other sets run as
//! they did) every lookup is also fed to tag-only simulations of the candidate caches — each a
//! geometry of [`GEOMETRIES`] (sets × ways), with two ways or more each replacement of
//! [`Replacement`], and each index of [`SimIndex`] — which see the real cache's lookups, its fills,
//! its clears at every collection and its epoch, and count their own hits, misses (fills) and
//! evictions (fills over a valid way of the current epoch), which `manytalk` reports beside the
//! cache's own. Every candidate meets the same run, so a run's two modes meet them alike (ADR-025's
//! open finding 6). A simulation keeps a key, never a method: a lookup it hits needs no fill; one it
//! misses is filled when the real cache fills — at once when the real cache hit, at its `put` when
//! the real cache missed, and not at all when the lookup found no method (`doesNotUnderstand:`, no
//! `put`). Since slice WS-M2 (ADR-039 C.2) the cache's sets are the session's, so the last
//! simulation is the cache's own geometry, `shipped-2048x2` for 2 048 sets, and follows its
//! resizes: it counts what the cache counts, hit for hit
//! (`the_shipped_geometry_counts_what_the_cache_counts`), as `ident-1024x2-lru` did from slice
//! WS-SC1 on and `addr-1024x1` before.
//!
//! The index functions, as WS-SC1 built them: the key's hash
//! `h = (class × 0x9E37_79B9_7F4A_7C15 + k) × 0xD6E8_FEB8_6659_FD93` (wrapping), `k` the
//! selector's address over 8 (the address index, 0.6.0's and before) or its identity hash
//! (`Header1::ident_hash`, a Symbol's semantic hash, ADR-001; the identity index, ADR-026 Found 4,
//! the cache's since slice WS-SC1: the key the real cache's caller computes,
//! `send::selector_key`), and the set `(h >> 40) mod sets` — for the identity index
//! `MethodCache::set_among` bit for bit. A way is empty when it was never filled since the last
//! clear or holds another epoch's entry (which can never hit again); a fill takes the first empty
//! way, else the way the replacement names: the least recently used (a stamp written on every hit
//! and fill) or the least recently filled (a stamp written on the fill alone, nothing on the hit
//! path).

use std::sync::OnceLock;

use super::{CACHE_WAYS, CacheEntry, MethodCache, Resolved};
use crate::Interpreter;
use mt_core::Oop;

/// The run option that turns the simulations on (`on`; anything else, or nothing, leaves them off).
pub const SIMS: &str = "MT_CACHE_SIMS";

/// B.5's geometries, sets × ways: 0.6.0's 1 024 × 1, the three others within A.2's 64 KiB a worker
/// (32 bytes an entry, `size_of::<CacheEntry>()`), 1 024 × 2 among them, which shipped from slice
/// WS-SC1 to slice WS-M2, and 2 048 × 2 and 1 024 × 4, counted as what more entries would leave.
pub const GEOMETRIES: [(usize, usize); 6] = [
    (1024, 1),
    (512, 2),
    (1024, 2),
    (2048, 1),
    (2048, 2),
    (1024, 4),
];

/// A simulation's index (ADR-026 B.5): the selector's address, as the cache indexed until slice
/// WS-SC1, or its identity hash, which no object placement moves, the cache's since.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SimIndex {
    /// `selector.raw() >> 3`: 0.6.0's.
    Address,
    /// The selector's identity hash (`H1`), its semantic hash: the shipped cache's since WS-SC1.
    Identity,
}

/// A simulation's replacement, with two ways or more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Replacement {
    /// One way: the set's only way.
    Direct,
    /// The least recently used way: a stamp written on every hit and fill.
    Lru,
    /// The least recently filled way: a stamp written on the fill alone.
    Lrf,
}

/// One candidate cache: its geometry, index and replacement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SimSpec {
    /// The sets, a power of two.
    pub sets: usize,
    /// The ways of a set.
    pub ways: usize,
    /// The index.
    pub index: SimIndex,
    /// The replacement.
    pub replacement: Replacement,
}

impl SimSpec {
    /// Its name in the report: `addr-1024x1`, `ident-512x2-lru`, `addr-1024x4-lrf`.
    pub fn name(&self) -> String {
        let index = match self.index {
            SimIndex::Address => "addr",
            SimIndex::Identity => "ident",
        };
        let replacement = match self.replacement {
            Replacement::Direct => "",
            Replacement::Lru => "-lru",
            Replacement::Lrf => "-lrf",
        };
        format!("{index}-{}x{}{replacement}", self.sets, self.ways)
    }

    /// Its entries' bytes, at the cache's entry size.
    pub fn bytes(&self) -> usize {
        self.sets * self.ways * std::mem::size_of::<CacheEntry>()
    }

    /// The set of `(class, selector)` under this index, `ident` the selector's identity hash:
    /// `(h >> 40) mod sets` of the hash the module documentation names.
    pub fn set_of(&self, class: u32, selector: Oop, ident: u32) -> usize {
        let key = match self.index {
            SimIndex::Address => selector.raw() >> 3,
            SimIndex::Identity => u64::from(ident),
        };
        let h = u64::from(class)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(key)
            .wrapping_mul(0xD6E8_FEB8_6659_FD93);
        (h >> 40) as usize & (self.sets - 1)
    }
}

/// Every candidate, in the report's order: each index, each geometry, each replacement.
pub fn sim_specs() -> Vec<SimSpec> {
    let mut specs = Vec::new();
    for index in [SimIndex::Address, SimIndex::Identity] {
        for (sets, ways) in GEOMETRIES {
            let replacements: &[Replacement] = if ways == 1 {
                &[Replacement::Direct]
            } else {
                &[Replacement::Lru, Replacement::Lrf]
            };
            for &replacement in replacements {
                specs.push(SimSpec {
                    sets,
                    ways,
                    index,
                    replacement,
                });
            }
        }
    }
    specs
}

/// A simulation's counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SimCounts {
    /// Lookups it answered.
    pub hits: u64,
    /// Its fills.
    pub misses: u64,
    /// Fills over a valid way of the current epoch.
    pub evictions: u64,
}

/// One way of a simulation: a key and its epoch, no method; `selector` 0 when empty.
#[derive(Clone, Copy, Debug, Default)]
struct Way {
    selector: u64,
    epoch: u64,
    stamp: u64,
    class: u32,
}

/// A miss waiting for its fill: the set, the key and the selector's identity hash.
#[derive(Clone, Copy, Debug)]
struct Pending {
    set: usize,
    class: u32,
    selector: u64,
    ident: u32,
    epoch: u64,
}

/// One tag-only simulation of a candidate cache.
struct Sim {
    spec: SimSpec,
    ways: Vec<Way>,
    clock: u64,
    pending: Option<Pending>,
    counts: SimCounts,
}

impl Sim {
    fn new(spec: SimSpec) -> Sim {
        Sim {
            spec,
            ways: vec![Way::default(); spec.sets * spec.ways],
            clock: 0,
            pending: None,
            counts: SimCounts::default(),
        }
    }

    /// A lookup: a hit, or a miss remembered for its fill.
    fn probe(&mut self, class: u32, selector: Oop, ident: u32, epoch: u64) -> bool {
        let set = self.spec.set_of(class, selector, ident);
        let base = set * self.spec.ways;
        self.clock += 1;
        for way in &mut self.ways[base..base + self.spec.ways] {
            if way.selector == selector.raw() && way.class == class && way.epoch == epoch {
                self.counts.hits += 1;
                if self.spec.replacement == Replacement::Lru {
                    way.stamp = self.clock;
                }
                self.pending = None;
                return true;
            }
        }
        self.pending = Some(Pending {
            set,
            class,
            selector: selector.raw(),
            ident,
            epoch,
        });
        false
    }

    /// Fills the pending miss of `(class, selector)` under `epoch`, if there is one: the first
    /// empty way of its set, else the replacement's.
    fn fill(&mut self, class: u32, selector: Oop, epoch: u64) {
        let Some(p) = self.pending.take() else {
            return;
        };
        if (p.class, p.selector, p.epoch) != (class, selector.raw(), epoch) {
            return;
        }
        let base = p.set * self.spec.ways;
        let set = &mut self.ways[base..base + self.spec.ways];
        let victim = set
            .iter()
            .position(|w| w.selector == 0 || w.epoch != epoch)
            .unwrap_or_else(|| {
                (0..set.len())
                    .min_by_key(|&k| set[k].stamp)
                    .expect("a set has a way")
            });
        let old = set[victim];
        if old.selector != 0 && old.epoch == epoch {
            self.counts.evictions += 1;
        }
        self.counts.misses += 1;
        self.clock += 1;
        set[victim] = Way {
            selector: selector.raw(),
            epoch,
            stamp: self.clock,
            class,
        };
    }

    fn clear(&mut self) {
        self.ways.fill(Way::default());
        self.pending = None;
    }

    /// Makes the simulation, empty as the cache is, one of `sets` sets, its counts and the pending
    /// miss kept.
    fn resize(&mut self, sets: usize) {
        self.spec.sets = sets;
        self.ways = vec![Way::default(); sets * self.spec.ways];
        if let Some(p) = &mut self.pending {
            p.set = self
                .spec
                .set_of(p.class, Oop::from_raw(p.selector), p.ident);
        }
    }
}

/// The simulation of a cache of `sets` sets as it ships: the identity index, two ways, LRU.
fn shipped_spec(sets: usize) -> SimSpec {
    SimSpec {
        sets,
        ways: CACHE_WAYS,
        index: SimIndex::Identity,
        replacement: Replacement::Lru,
    }
}

/// The simulations of one cache: the candidates, then the cache's own geometry.
struct Sims {
    sims: Vec<Sim>,
    unhashed: u64,
}

impl Sims {
    /// The simulations of a cache of `sets` sets.
    fn new(sets: usize) -> Sims {
        let specs = sim_specs().into_iter().chain([shipped_spec(sets)]);
        Sims {
            sims: specs.map(Sim::new).collect(),
            unhashed: 0,
        }
    }

    /// The simulation of the cache's own geometry.
    fn shipped(&mut self) -> &mut Sim {
        self.sims.last_mut().expect("the shipped geometry")
    }

    /// Each simulation's name and counts.
    fn counts(&self) -> Vec<(String, SimCounts)> {
        let mut counts: Vec<_> = self
            .sims
            .iter()
            .map(|s| (s.spec.name(), s.counts))
            .collect();
        if let (Some((name, _)), Some(sim)) = (counts.last_mut(), self.sims.last()) {
            *name = format!("shipped-{}x{}", sim.spec.sets, sim.spec.ways);
        }
        counts
    }

    /// The selector's identity hash from the real cache's key (`key`, `send::selector_key`:
    /// since slice WS-SC1 the caller reads the hash for the real cache, so the simulations attach
    /// no heap); a selector that is no reference keys by its address over 8, counted as unhashed.
    fn ident(&mut self, selector: Oop, key: u64) -> u32 {
        if selector.is_reference() {
            key as u32
        } else {
            self.unhashed += 1;
            (selector.raw() >> 3) as u32
        }
    }

    /// A lookup the real cache answered (`hit`) or not, its identity hash `ident`.
    fn lookup(&mut self, class: u32, selector: Oop, ident: u32, epoch: u64, hit: bool) {
        for sim in &mut self.sims {
            if !sim.probe(class, selector, ident, epoch) && hit {
                sim.fill(class, selector, epoch);
            }
        }
    }

    /// The real cache's fill: every simulation that missed this key fills it.
    fn filled(&mut self, class: u32, selector: Oop, epoch: u64) {
        for sim in &mut self.sims {
            sim.fill(class, selector, epoch);
        }
    }

    fn clear(&mut self) {
        for sim in &mut self.sims {
            sim.clear();
        }
    }
}

/// Whether [`SIMS`] turned the simulations on, read once.
fn sims_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var(SIMS).is_ok_and(|v| v == "on"))
}

/// [`MethodCache`] with its evictions and clears counted and, under [`SIMS`], its lookups fed to
/// B.5's simulations; everything else is the cache's (`Deref`), its hits and misses among it.
pub struct CountingCache {
    cache: MethodCache,
    /// Fills that replaced a valid entry of the current epoch.
    pub evictions: u64,
    /// Times the cache was emptied.
    pub clears: u64,
    sims: Option<Box<Sims>>,
}

impl CountingCache {
    /// [`MethodCache::for_methods`], with the simulations when [`SIMS`] turned them on.
    pub fn for_methods(methods: usize) -> CountingCache {
        Self::over(MethodCache::for_methods(methods), sims_on())
    }

    /// [`MethodCache::fixed`], with the simulations when [`SIMS`] turned them on.
    pub fn fixed(sets: usize) -> CountingCache {
        Self::over(MethodCache::fixed(sets), sims_on())
    }

    /// [`MethodCache::sibling`], with the simulations where this one has them.
    pub(crate) fn sibling(&self) -> CountingCache {
        Self::over(self.cache.sibling(), self.sims.is_some())
    }

    /// The empty `cache`, with the simulations or without.
    fn over(cache: MethodCache, sims: bool) -> CountingCache {
        let sims = sims.then(|| Box::new(Sims::new(cache.sets())));
        CountingCache {
            cache,
            evictions: 0,
            clears: 0,
            sims,
        }
    }

    /// [`MethodCache`]'s lookup, `key` the selector's key (`send::selector_key`), fed to the
    /// simulations.
    pub(crate) fn get(
        &mut self,
        class: u32,
        selector: Oop,
        key: u64,
        epoch: u64,
    ) -> Option<(&CacheEntry, usize)> {
        let found = self.cache.get(class, selector, key, epoch);
        if let Some(sims) = self.sims.as_deref_mut() {
            let ident = sims.ident(selector, key);
            sims.lookup(class, selector, ident, epoch, found.is_some());
        }
        found
    }

    /// [`MethodCache`]'s fill, answering its slot and counting an eviction when the set's ways
    /// all held valid entries of the current epoch (ADR-026 B.5: a fill takes an empty way first);
    /// the simulations that missed the key fill it too.
    pub(crate) fn put(
        &mut self,
        class: u32,
        selector: Oop,
        key: u64,
        method: Oop,
        resolved: Resolved,
        epoch: u64,
    ) -> usize {
        let stamp = self.cache.stamp(epoch);
        let sets = self.cache.sets();
        let set = &self.cache.sets[MethodCache::set_among(sets, class, key)];
        if set.0.iter().all(|e| e.stamp == stamp) {
            self.evictions += 1;
        }
        let slot = self
            .cache
            .put(class, selector, key, method, resolved, epoch);
        if let Some(sims) = self.sims.as_deref_mut() {
            if self.cache.sets() != sets {
                sims.shipped().resize(self.cache.sets());
            }
            sims.filled(class, selector, epoch);
        }
        slot
    }

    /// Empties the cache, counting the clear, and the simulations with it.
    pub fn clear(&mut self) {
        self.cache.clear();
        self.cleared();
    }

    /// [`MethodCache::clear_at_collection`], counted as [`clear`](Self::clear) is.
    pub(crate) fn clear_at_collection(&mut self, methods: usize) {
        self.cache.clear_at_collection(methods);
        self.cleared();
    }

    fn cleared(&mut self) {
        self.clears += 1;
        if let Some(sims) = self.sims.as_deref_mut() {
            sims.clear();
        }
    }

    /// The address of the cache's first entry (its sets are one allocation).
    pub fn entries_address(&self) -> usize {
        self.cache.sets.as_ptr() as usize
    }

    /// The simulations' counts by name, and the lookups whose identity hash was not read; `None`
    /// without the simulations.
    pub fn sims(&self) -> Option<SimReport> {
        let sims = self.sims.as_deref()?;
        Some(SimReport {
            counts: sims.counts(),
            unhashed: sims.unhashed,
        })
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
    /// Its sets in force (ADR-039 C.2; slice WS-M2).
    pub sets: usize,
}

/// The simulations' counts of one interpreter ([`CountingCache::sims`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SimReport {
    /// Each simulation's name ([`SimSpec::name`]) and counts, in [`sim_specs`]' order, then the
    /// cache's own geometry (`shipped-2048x2`).
    pub counts: Vec<(String, SimCounts)>,
    /// Lookups whose selector's identity hash was not read (no heap attached, or no reference).
    pub unhashed: u64,
}

impl SimReport {
    /// The report's field value: `NAME:HITS/MISSES/EVICTIONS,…`.
    pub fn rendered(&self) -> String {
        self.counts
            .iter()
            .map(|(name, c)| format!("{name}:{}/{}/{}", c.hits, c.misses, c.evictions))
            .collect::<Vec<_>>()
            .join(",")
    }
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
            sets: self.cache.sets(),
        }
    }

    /// The simulations' counts since this interpreter was made, under [`SIMS`].
    pub fn placement_cache_sims(&self) -> Option<SimReport> {
        self.cache.sims()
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

    /// A cache of 1 024 sets, which stays so.
    fn cache_of_1024(sims: bool) -> CountingCache {
        CountingCache::over(MethodCache::fixed(1024), sims)
    }

    fn selector(k: u64) -> Oop {
        Oop::from_address(0x0000_1000_0000_0000 + 8 * k)
    }

    fn counts_of(cache: &CountingCache, name: &str) -> SimCounts {
        cache
            .sims()
            .expect("the simulations")
            .counts
            .into_iter()
            .find(|(n, _)| n == name)
            .unwrap_or_else(|| panic!("no simulation {name}"))
            .1
    }

    /// A lookup as `lookup_cached` makes it, `ident` the selector's identity hash (its key): the
    /// cache's answer, else a fill when `found` (the method exists; a missing one is
    /// `doesNotUnderstand:`, no fill).
    fn lookup(
        cache: &mut CountingCache,
        class: u32,
        sel: u64,
        ident: u32,
        epoch: u64,
        found: bool,
    ) {
        let key = u64::from(ident);
        if cache.get(class, selector(sel), key, epoch).is_none() && found {
            cache.put(
                class,
                selector(sel),
                key,
                selector(99),
                Resolved::Body,
                epoch,
            );
        }
    }

    #[test]
    fn a_fill_of_a_set_full_of_the_epochs_entries_is_an_eviction() {
        // ADR-025 H.4 under ADR-026 B.5's geometry (slice WS-SC1): three (class, selector) pairs
        // of one set under one epoch — the first two fill its two ways, the third evicts the least
        // recently used; a fill of an empty way or over another epoch's entries is none; a clear
        // is counted; hits and misses are the cache's own.
        let set = MethodCache::set_among(1024, 7, 1);
        let keys: Vec<u64> = (1u64..)
            .filter(|&k| MethodCache::set_among(1024, 7, k) == set)
            .take(3)
            .collect();
        let method = selector(99);
        let mut cache = cache_of_1024(false);
        let first = cache.put(7, selector(keys[0]), keys[0], method, Resolved::Body, 3);
        let second = cache.put(7, selector(keys[1]), keys[1], method, Resolved::Body, 3);
        assert_eq!(cache.evictions, 0, "two empty ways");
        assert_eq!((first, second), (CACHE_WAYS * set, CACHE_WAYS * set + 1));
        assert!(cache.get(7, selector(keys[0]), keys[0], 3).is_some());
        let third = cache.put(7, selector(keys[2]), keys[2], method, Resolved::Body, 3);
        assert_eq!(cache.evictions, 1, "both ways held the epoch's entries");
        assert_eq!(third, second, "the least recently used");
        cache.put(7, selector(keys[1]), keys[1], method, Resolved::Body, 4);
        assert_eq!(cache.evictions, 1, "another epoch's entries are stale");
        cache.clear();
        cache.put(7, selector(keys[2]), keys[2], method, Resolved::Body, 4);
        assert_eq!((cache.evictions, cache.clears), (1, 1));
        assert_eq!((cache.hits, cache.misses), (1, 5));
        assert!(cache.sims().is_none(), "no simulation unless asked for");
    }

    #[test]
    fn an_entry_is_32_bytes() {
        // ADR-026 Found 5: 32 bytes in `send.rs`'s rustdoc, "about 48 B" in ADR-025's amendment.
        assert_eq!(std::mem::size_of::<CacheEntry>(), 32);
        let bytes: Vec<(String, usize)> = sim_specs()
            .iter()
            .filter(|s| s.index == SimIndex::Address)
            .map(|s| (s.name(), s.bytes()))
            .collect();
        assert_eq!(bytes[0], ("addr-1024x1".to_string(), 32 << 10));
        assert!(
            bytes
                .iter()
                .filter(|(_, b)| *b <= 64 << 10)
                .map(|(n, _)| n.as_str())
                .eq([
                    "addr-1024x1",
                    "addr-512x2-lru",
                    "addr-512x2-lrf",
                    "addr-1024x2-lru",
                    "addr-1024x2-lrf",
                    "addr-2048x1"
                ]),
            "B.5's candidates within A.2's 64 KiB: {bytes:?}"
        );
    }

    #[test]
    fn the_shipped_geometry_counts_what_the_cache_counts() {
        // ADR-026 B.5 (slice WS-SC1), ADR-039 C.2 (slice WS-M2): the last simulation, of the
        // cache's own sets × 2 under the identity index with LRU, is the cache — every lookup,
        // fill, eviction and clear, over lookups that collide, refill, miss a method (no fill),
        // cross an epoch and collections' clears, at the switch's smallest size, at 1 024 sets, and
        // through a cache's resizes to 4 096 and 8 192 sets as the image's methods grow; 0.6.0's
        // 1 024 × 1 under the address index counts otherwise, the simulation of 1 024 × 2 the same
        // at 1 024 sets alone.
        for (cache, grows, last) in [
            (MethodCache::fixed(64), 0, "shipped-64x2"),
            (MethodCache::fixed(1024), 0, "shipped-1024x2"),
            (MethodCache::for_methods(5000), 12_000, "shipped-8192x2"),
        ] {
            let mut cache = CountingCache::over(cache, true);
            let mut x = 0x2545_F491_4F6C_DD1Du64;
            for step in 0..200_000u64 {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                // Half of the lookups among a hundred keys, which 64 sets hold.
                let (classes, selectors) = if x >> 63 == 0 { (5, 20) } else { (37, 5000) };
                let class = (x % classes) as u32;
                let sel = (x >> 8) % selectors;
                let epoch = 1 + step / 50_000;
                // A key's method exists or not, as under one epoch's code.
                let found = !(sel + u64::from(class)).is_multiple_of(101);
                let ident = (sel * 2_654_435_761) as u32;
                lookup(&mut cache, class, sel, ident, epoch, found);
                if step % 30_011 == 30_010 {
                    // 17 000, 29 000, 41 000 … 77 000 methods: 4 096 sets, then 8 192.
                    let methods = 5000 + grows * (step / 30_011 + 1);
                    cache.clear_at_collection(methods as usize);
                }
            }
            let real = SimCounts {
                hits: cache.hits,
                misses: cache.misses,
                evictions: cache.evictions,
            };
            assert!(real.evictions > 1000 && real.hits > 1000, "{real:?}");
            assert_eq!(counts_of(&cache, last), real);
            let of_1024 = counts_of(&cache, "ident-1024x2-lru");
            assert_eq!(of_1024 == real, last == "shipped-1024x2", "{last}");
            assert_ne!(counts_of(&cache, "addr-1024x1"), real);
            assert_ne!(counts_of(&cache, "ident-1024x2-lrf"), real);
            // The ways never lose a lookup: every simulation sees as many hits and fills as
            // lookups that found a method.
            let report = cache.sims().unwrap();
            assert_eq!(report.counts.len(), 21);
            let found = real.hits + real.misses;
            for (name, c) in &report.counts {
                assert_eq!(c.hits + c.misses, found, "{name}");
            }
        }
    }

    #[test]
    fn two_keys_of_one_set_stay_under_two_ways_and_evict_each_other_under_one() {
        let spec = |sets, ways| SimSpec {
            sets,
            ways,
            index: SimIndex::Address,
            replacement: Replacement::Lru,
        };
        let one = spec(1024, 1);
        let a = 1u64;
        let b = (2u64..1 << 20)
            .find(|&k| one.set_of(7, selector(k), 0) == one.set_of(7, selector(a), 0))
            .expect("a colliding selector");
        assert_eq!(
            spec(512, 2).set_of(7, selector(b), 0),
            spec(512, 2).set_of(7, selector(a), 0),
            "a collision of 1 024 sets is one of 512"
        );
        let mut cache = cache_of_1024(true);
        for _ in 0..10 {
            lookup(&mut cache, 7, a, 0, 1, true);
            lookup(&mut cache, 7, b, 0, 1, true);
        }
        assert_eq!(
            counts_of(&cache, "addr-1024x1"),
            SimCounts {
                hits: 0,
                misses: 20,
                evictions: 19
            }
        );
        for name in ["addr-512x2-lru", "addr-512x2-lrf", "addr-1024x2-lru"] {
            assert_eq!(
                counts_of(&cache, name),
                SimCounts {
                    hits: 18,
                    misses: 2,
                    evictions: 0
                },
                "{name}"
            );
        }
    }

    #[test]
    fn the_least_recently_used_way_and_the_least_recently_filled_differ() {
        // Three keys of one set of two ways: A, B, A (a hit), C — the least recently used way is
        // B's, the least recently filled A's —, then A: a hit under LRU, a miss under LRF.
        let spec = SimSpec {
            sets: 512,
            ways: 2,
            index: SimIndex::Address,
            replacement: Replacement::Lru,
        };
        let set = spec.set_of(7, selector(1), 0);
        let mut keys = (2u64..1 << 22).filter(|&k| spec.set_of(7, selector(k), 0) == set);
        let (a, b, c) = (1, keys.next().unwrap(), keys.next().unwrap());
        let mut cache = cache_of_1024(true);
        for k in [a, b, a, c, a] {
            lookup(&mut cache, 7, k, 0, 1, true);
        }
        assert_eq!(
            counts_of(&cache, "addr-512x2-lru"),
            SimCounts {
                hits: 2,
                misses: 3,
                evictions: 1
            }
        );
        assert_eq!(
            counts_of(&cache, "addr-512x2-lrf"),
            SimCounts {
                hits: 1,
                misses: 4,
                evictions: 2
            }
        );
    }

    #[test]
    fn the_epoch_empties_a_way_and_a_missing_method_fills_nothing() {
        let mut cache = cache_of_1024(true);
        lookup(&mut cache, 7, 1, 0, 1, true);
        lookup(&mut cache, 7, 1, 0, 2, true);
        lookup(&mut cache, 7, 2, 0, 2, false);
        lookup(&mut cache, 7, 2, 0, 2, false);
        cache.clear();
        lookup(&mut cache, 7, 1, 0, 2, true);
        for (name, c) in cache.sims().unwrap().counts {
            assert_eq!(
                c,
                SimCounts {
                    hits: 0,
                    misses: 3,
                    evictions: 0
                },
                "{name}: another epoch's way is empty, a missing method no fill, a clear empties"
            );
        }
    }

    #[test]
    fn the_identity_index_follows_the_hash_not_the_address() {
        // Two selectors at addresses that collide under the address index but whose identity
        // hashes differ sit in two sets under the identity index; one hash at two addresses is
        // one set there.
        let one = SimSpec {
            sets: 1024,
            ways: 1,
            index: SimIndex::Address,
            replacement: Replacement::Direct,
        };
        let ident = SimSpec {
            index: SimIndex::Identity,
            ..one
        };
        let b = (2u64..1 << 20)
            .find(|&k| one.set_of(7, selector(k), 0) == one.set_of(7, selector(1), 0))
            .expect("a colliding selector");
        let (ha, hb) = (0x1234_5678, 0x0BAD_F00D);
        assert_ne!(
            ident.set_of(7, selector(1), ha),
            ident.set_of(7, selector(b), hb)
        );
        assert_eq!(
            ident.set_of(7, selector(1), ha),
            ident.set_of(7, selector(b), ha)
        );
        let mut cache = cache_of_1024(true);
        for _ in 0..10 {
            lookup(&mut cache, 7, 1, ha, 1, true);
            lookup(&mut cache, 7, b, hb, 1, true);
        }
        assert_eq!(counts_of(&cache, "addr-1024x1").evictions, 19);
        assert_eq!(counts_of(&cache, "ident-1024x1").evictions, 0);
        assert_eq!(cache.sims().unwrap().unhashed, 0);
        // A selector that is no reference has no hash: unhashed, keyed by its bits over 8.
        let mut bare = cache_of_1024(true);
        let immediate = Oop::small_integer(5).unwrap();
        assert!(bare.get(7, immediate, immediate.raw() >> 3, 1).is_none());
        assert_eq!(bare.sims().unwrap().unhashed, 1);
    }

    #[test]
    fn the_report_names_every_candidate() {
        let names: Vec<String> = sim_specs().iter().map(SimSpec::name).collect();
        assert_eq!(names.len(), 20);
        assert_eq!(names[0], "addr-1024x1");
        assert_eq!(names[10], "ident-1024x1");
        assert!(names.contains(&"ident-1024x4-lrf".to_string()));
        let mut cache = cache_of_1024(true);
        lookup(&mut cache, 7, 1, 5, 1, true);
        lookup(&mut cache, 7, 1, 5, 1, true);
        let rendered = cache.sims().unwrap().rendered();
        assert!(
            rendered.starts_with("addr-1024x1:1/1/0,addr-512x2-lru:1/1/0,"),
            "{rendered}"
        );
        assert_eq!(rendered.split(',').count(), 21);
        assert!(rendered.ends_with(",shipped-1024x2:1/1/0"), "{rendered}");
    }
}
