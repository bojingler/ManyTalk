//! ManyTalk spike `toy-heap` — evidence for ADR-001 (two-word object header, identity hash fixed
//! at allocation, lazy object IDs through a keyed 48-bit Feistel bijection, `IdTable` rebuilt by a
//! moving collector) and ADR-005 (image save/restore through a copying relocation pass).
//!
//! Words are `u64`. A tagged word is `NIL` (0), a SmallInteger `(v << 1) | 1`, or an object
//! reference: the absolute "address" `base + 8 * word_index` of the object's H0 (low three bits
//! zero). Each semispace has its own base and an image is restored at yet another base, so every
//! collection and every restore relocates every reference — exactly what the invariants under
//! test (hash stability, ID stability/uniqueness, no order leakage) must survive.
#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

// ------------------------------------------------------------------ header layout (ADR-001)
/// H0 bit 0: GC mark (unused by a copying collector, kept to mirror the layout).
pub const GC_MARK: u64 = 1;
/// H0 bit 1: the object was copied; `H0 & !7` is the forwarding address overlaying H0.
pub const FORWARDED: u64 = 1 << 1;
/// H0 bit 2.
pub const PINNED: u64 = 1 << 2;
/// H0 bit 3: 0 identity branch, 1 value branch.
pub const BRANCH_VALUE: u64 = 1 << 3;
/// H0 bit 4: construction storage vs completed value.
pub const COMPLETED: u64 = 1 << 4;
/// H0 bit 5: an object ID exists in the side table.
pub const HAS_ID: u64 = 1 << 5;
/// Bits owned by the collector; cleared in every copy.
pub const GC_BITS: u64 = GC_MARK | FORWARDED;
/// H0 bits 8–15 (FORMAT): tagged words, scanned and relocated.
pub const FORMAT_POINTERS: u8 = 0;
/// FORMAT: raw 64-bit words, never scanned, never relocated.
pub const FORMAT_WORDS: u8 = 2;
const MASK24: u64 = 0xFF_FFFF;
const HEADER_WORDS: usize = 2;
/// The all-zero word. No object lives at address 0 because every base is non-zero.
pub const NIL: u64 = 0;
/// Distance between the two semispace bases (and between restore bases in tests).
pub const SPACE_STRIDE: u64 = 1 << 36;

/// H0 = FORMAT << 8 | CLASS_INDEX << 16 | SIZE << 40 (flag bits 0–7 zero).
pub fn make_h0(class: u32, format: u8, size: u32) -> u64 {
    assert!(class as u64 <= MASK24 && size as u64 <= MASK24, "24-bit fields");
    (format as u64) << 8 | (class as u64) << 16 | (size as u64) << 40
}
pub fn h0_format(h0: u64) -> u8 { (h0 >> 8) as u8 }
pub fn h0_class(h0: u64) -> u32 { ((h0 >> 16) & MASK24) as u32 }
pub fn h0_size(h0: u64) -> u32 { (h0 >> 40) as u32 }
/// H1 = IDENT_HASH (bits 0–31) | LEAF_SUBDIVISION tag (bits 32–63).
pub fn make_h1(ident_hash: u32, tag: u32) -> u64 { ident_hash as u64 | (tag as u64) << 32 }
pub fn h1_hash(h1: u64) -> u32 { h1 as u32 }
pub fn h1_tag(h1: u64) -> u32 { (h1 >> 32) as u32 }
pub fn small_int(v: i64) -> u64 { ((v << 1) | 1) as u64 }
pub fn is_small_int(w: u64) -> bool { w & 1 == 1 }
pub fn small_int_value(w: u64) -> i64 { (w as i64) >> 1 }
pub fn is_ref(w: u64) -> bool { w != NIL && w & 7 == 0 }

// ------------------------------------------------------------------ mixing, PRNG, hashing
/// splitmix64 finalizer: full-avalanche 64-bit mixer shared by the PRNG, the Feistel round
/// function and the IdTable hasher.
pub fn mix64(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}
/// Deterministic PRNG for fuzzing and benchmarks (splitmix64).
pub struct Rng(pub u64);
impl Rng {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix64(self.0)
    }
    pub fn below(&mut self, n: u64) -> u64 { self.next_u64() % n }
    pub fn chance(&mut self, percent: u64) -> bool { self.below(100) < percent }
}
/// Hasher for `IdTable` keys (one `mix64` per key). ADR-007: no third-party hashing crates.
#[derive(Default)]
pub struct MixHasher(u64);
impl Hasher for MixHasher {
    fn write(&mut self, bytes: &[u8]) { bytes.iter().for_each(|&b| self.write_u64(b as u64)) }
    fn write_u64(&mut self, i: u64) { self.0 = mix64(self.0 ^ i) }
    fn finish(&self) -> u64 { self.0 }
}
pub type ObjRef = u64;
/// Side table `Oop → ID`. Keys are rewritten by the collector; entries of dead objects vanish.
#[cfg(not(feature = "siphash"))]
pub type IdTable = HashMap<ObjRef, u64, BuildHasherDefault<MixHasher>>;
#[cfg(feature = "siphash")]
pub type IdTable = HashMap<ObjRef, u64>;
#[cfg(not(feature = "siphash"))]
pub const ID_HASHER: &str = "MixHasher (splitmix64 finalizer)";
#[cfg(feature = "siphash")]
pub const ID_HASHER: &str = "std RandomState (SipHash-1-3)";

// ------------------------------------------------------------------ workers and ID generator
/// Per-worker allocation state: the xorshift identity-hash stream and the current ID block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Worker { pub hash_state: u64, pub block_next: u64, pub block_end: u64 }
impl Worker {
    pub fn new(seed: u64) -> Worker { Worker { hash_state: mix64(seed) | 1, block_next: 0, block_end: 0 } }
    /// xorshift64* step; depends on the stream state only, never on an address.
    pub fn next_hash(&mut self) -> u32 {
        let mut x = self.hash_state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.hash_state = x;
        (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u32
    }
}
/// Counter values live in `0..ID_LIMIT`; reaching the limit is an error, never a wrap.
pub const ID_LIMIT: u64 = 1 << 48;
/// Counter values are handed to workers in blocks of this size; remainders are never reused.
pub const ID_BLOCK: u64 = 1024;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdExhausted;
/// Global ID generator: 48-bit high-water mark and the per-image bijection key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdGen { pub next: u64, pub key: u64 }
impl IdGen {
    /// Hands out `[start, end)`; the last block may be short, after it every request fails.
    pub fn take_block(&mut self) -> Result<(u64, u64), IdExhausted> {
        if self.next >= ID_LIMIT { return Err(IdExhausted); }
        let block = (self.next, (self.next + ID_BLOCK).min(ID_LIMIT));
        self.next = block.1;
        Ok(block)
    }
}
/// Round keys k_i (i = 0..4) = low 24 bits of mix64(key ^ (i + 1) · 0x9E3779B97F4A7C15).
fn round_keys(key: u64) -> [u64; 4] {
    std::array::from_fn(|i| mix64(key ^ (i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)) & MASK24)
}
/// Round function F(r, k) = low 24 bits of mix64(r ^ k). Any F gives a bijection; this one
/// avalanches, so consecutive counter values land far apart (no allocation order recoverable).
fn feistel_f(r: u64, k: u64) -> u64 { mix64(r ^ k) & MASK24 }
/// Four-round balanced Feistel network over the two 24-bit halves of a 48-bit value:
/// (L, R) ← (R, L ^ F(R, k_i)). A keyed bijection on `0..2^48`; the result's top 16 bits are 0.
pub fn feistel48(key: u64, x: u64) -> u64 {
    debug_assert!(x < ID_LIMIT);
    let (mut l, mut r) = (x >> 24, x & MASK24);
    for k in round_keys(key) { (l, r) = (r, l ^ feistel_f(r, k)); }
    l << 24 | r
}
/// Inverse of [`feistel48`] (not needed by the VM; used to prove the bijection in tests).
pub fn feistel48_inverse(key: u64, y: u64) -> u64 {
    let (mut l, mut r) = (y >> 24, y & MASK24);
    for k in round_keys(key).iter().rev() { (l, r) = (r ^ feistel_f(l, *k), l); }
    l << 24 | r
}

// ------------------------------------------------------------------ heap
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GcStats { pub collections: u64, pub objects_copied: u64, pub words_copied: u64 }
#[derive(Debug, PartialEq, Eq)]
pub enum ImageError { Truncated, BadMagic, BadVersion, Corrupt(&'static str) }
pub const IMAGE_MAGIC: u64 = u64::from_le_bytes(*b"MTTOYIMG");
pub const IMAGE_VERSION: u64 = 1;

/// A semispace heap. `space` is the active space at `base`; `spare` is the other semispace.
pub struct Heap {
    space: Vec<u64>, base: u64, top: usize,
    spare: Vec<u64>, spare_base: u64,
    pub roots: Vec<ObjRef>,
    pub ids: IdTable,
    spare_ids: IdTable, // double-buffered like the semispaces: no allocation per collection
    pub idgen: IdGen,
    pub workers: Vec<Worker>,
    pub stats: GcStats,
}

/// Cheney copier over a from-space and a to-space (distinct `Heap` fields, hence distinct borrows).
struct Copier<'a> {
    from: &'a mut [u64], from_base: u64,
    to: &'a mut [u64], to_base: u64, top: usize, objects: u64,
    old_ids: &'a IdTable, new_ids: IdTable,
}
impl Copier<'_> {
    /// Returns the to-space word for `w`, copying the object on first visit.
    fn fwd(&mut self, w: u64) -> u64 {
        if !is_ref(w) { return w; }
        let i = ((w - self.from_base) >> 3) as usize;
        let h0 = self.from[i];
        if h0 & FORWARDED != 0 { return h0 & !7; }
        let n = HEADER_WORDS + h0_size(h0) as usize;
        let (dst, nref) = (self.top, self.to_base + (self.top as u64) * 8);
        self.to[dst..dst + n].copy_from_slice(&self.from[i..i + n]);
        self.to[dst] = h0 & !GC_BITS; // H1 (identity hash, tag) is copied verbatim
        self.from[i] = nref | FORWARDED;
        self.top += n;
        self.objects += 1;
        if h0 & HAS_ID != 0 { self.new_ids.insert(nref, self.old_ids[&w]); } // IdTable rebuild
        nref
    }
}

impl Heap {
    pub fn new(capacity_words: usize, base: u64, key: u64, workers: usize) -> Heap {
        assert!(base != 0 && base.is_multiple_of(8), "base must be a non-zero multiple of 8");
        Heap {
            space: vec![0; capacity_words], base, top: 0,
            spare: vec![0; capacity_words], spare_base: base + SPACE_STRIDE,
            roots: Vec::new(), ids: IdTable::default(), spare_ids: IdTable::default(), idgen: IdGen { next: 0, key },
            workers: (0..workers as u64).map(|i| Worker::new(mix64(key) ^ i)).collect(),
            stats: GcStats::default(),
        }
    }
    pub fn base(&self) -> u64 { self.base }
    pub fn used_words(&self) -> usize { self.top }
    pub fn words(&self) -> &[u64] { &self.space[..self.top] }
    fn idx(&self, r: ObjRef) -> usize {
        debug_assert!(is_ref(r) && r >= self.base, "not a reference into this space: {r:#x}");
        ((r - self.base) >> 3) as usize
    }
    pub fn h0(&self, r: ObjRef) -> u64 { self.space[self.idx(r)] }
    pub fn h1(&self, r: ObjRef) -> u64 { self.space[self.idx(r) + 1] }
    pub fn ident_hash(&self, r: ObjRef) -> u32 { h1_hash(self.h1(r)) }
    pub fn slot(&self, r: ObjRef, i: usize) -> u64 { self.space[self.idx(r) + HEADER_WORDS + i] }
    pub fn set_slot(&mut self, r: ObjRef, i: usize, w: u64) {
        let k = self.idx(r) + HEADER_WORDS + i;
        self.space[k] = w;
    }

    /// Allocates an object; IDENT_HASH comes from the worker's stream, never from the address.
    pub fn alloc(&mut self, worker: usize, class: u32, format: u8, size: u32) -> ObjRef {
        let n = HEADER_WORDS + size as usize;
        if self.top + n > self.space.len() {
            self.space.resize((self.space.len() * 2).max(self.top + n), 0);
        }
        debug_assert!((self.space.len() as u64) * 8 < SPACE_STRIDE);
        let w = self.top;
        self.top += n;
        self.space[w] = make_h0(class, format, size);
        self.space[w + 1] = make_h1(self.workers[worker].next_hash(), 0);
        self.space[w + HEADER_WORDS..w + n].fill(NIL);
        self.base + (w as u64) * 8
    }

    /// Lazy object ID: assigned on first request from the worker's counter block, through the
    /// keyed Feistel bijection, recorded in `IdTable` and flagged with HAS_ID.
    pub fn object_id(&mut self, worker: usize, r: ObjRef) -> Result<u64, IdExhausted> {
        let i = self.idx(r);
        if self.space[i] & HAS_ID != 0 { return Ok(self.ids[&r]); }
        let w = &mut self.workers[worker];
        if w.block_next == w.block_end { (w.block_next, w.block_end) = self.idgen.take_block()?; }
        let counter = w.block_next;
        w.block_next += 1;
        let id = feistel48(self.idgen.key, counter);
        self.space[i] |= HAS_ID;
        self.ids.insert(r, id);
        Ok(id)
    }
    /// The ID if one was assigned; never assigns.
    pub fn peek_id(&self, r: ObjRef) -> Option<u64> { self.ids.get(&r).copied() }

    /// Semispace collection (Cheney). Roots are rewritten; `IdTable` is rebuilt for every copied
    /// object with HAS_ID, so dead objects drop out of it (weak keys) and their IDs are gone for
    /// good — the counter never hands out a value twice.
    pub fn collect(&mut self) {
        std::mem::swap(&mut self.space, &mut self.spare);
        std::mem::swap(&mut self.base, &mut self.spare_base);
        if self.space.len() < self.spare.len() { self.space.resize(self.spare.len(), 0); }
        let old_ids = std::mem::take(&mut self.ids);
        let mut new_ids = std::mem::take(&mut self.spare_ids);
        new_ids.clear();
        new_ids.reserve(old_ids.len());
        let mut c = Copier {
            from: &mut self.spare[..self.top], from_base: self.spare_base,
            to: &mut self.space, to_base: self.base, top: 0, objects: 0,
            old_ids: &old_ids, new_ids,
        };
        for r in &mut self.roots { *r = c.fwd(*r); }
        let mut scan = 0;
        while scan < c.top {
            let h0 = c.to[scan];
            let n = HEADER_WORDS + h0_size(h0) as usize;
            if h0_format(h0) == FORMAT_POINTERS {
                for i in scan + HEADER_WORDS..scan + n {
                    let f = c.fwd(c.to[i]);
                    c.to[i] = f;
                }
            }
            scan += n;
        }
        self.top = c.top;
        self.stats.collections += 1;
        self.stats.objects_copied += c.objects;
        self.stats.words_copied += c.top as u64;
        self.ids = c.new_ids;
        self.spare_ids = old_ids; // cleared and reused at the next collection
    }

    /// Image (ADR-005 essentials, little-endian u64 words): magic, version|flags, base, used
    /// words, ID high-water mark, Feistel key, worker hash-stream states (block remainders are
    /// abandoned, not recorded), roots, `IdTable`, then the heap words verbatim.
    pub fn save(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity((self.top + self.roots.len() + 2 * self.ids.len() + 16) * 8);
        let mut put = |v: u64| out.extend_from_slice(&v.to_le_bytes());
        put(IMAGE_MAGIC);
        put(IMAGE_VERSION);
        put(self.base);
        put(self.top as u64);
        put(self.idgen.next);
        put(self.idgen.key);
        put(self.workers.len() as u64);
        for w in &self.workers { put(w.hash_state); }
        put(self.roots.len() as u64);
        for r in &self.roots { put(*r); }
        put(self.ids.len() as u64);
        for (r, id) in &self.ids { put(*r); put(*id); }
        for w in &self.space[..self.top] { put(*w); }
        out
    }

    /// Restores an image into a fresh heap at `base` by running the copying collector from the
    /// image's base to the new one: references relocated, `IdTable` rebuilt, garbage dropped.
    pub fn load(bytes: &[u8], base: u64) -> Result<Heap, ImageError> {
        assert!(base != 0 && base.is_multiple_of(8), "base must be a non-zero multiple of 8");
        let mut pos = 0;
        let mut get = || -> Result<u64, ImageError> {
            let b = bytes.get(pos..pos + 8).ok_or(ImageError::Truncated)?;
            pos += 8;
            Ok(u64::from_le_bytes(b.try_into().expect("8 bytes")))
        };
        if get()? != IMAGE_MAGIC { return Err(ImageError::BadMagic); }
        if get()? as u32 as u64 != IMAGE_VERSION { return Err(ImageError::BadVersion); }
        let (old_base, used) = (get()?, get()? as usize);
        let idgen = IdGen { next: get()?, key: get()? };
        let mut workers = Vec::new();
        for _ in 0..get()? { workers.push(Worker { hash_state: get()?, block_next: 0, block_end: 0 }); }
        let mut roots = Vec::new();
        for _ in 0..get()? { roots.push(get()?); }
        let n = get()?;
        let mut ids = IdTable::with_capacity_and_hasher(n as usize, Default::default());
        for _ in 0..n {
            let (r, id) = (get()?, get()?);
            if ids.insert(r, id).is_some() { return Err(ImageError::Corrupt("duplicate IdTable key")); }
        }
        let mut space = Vec::with_capacity(used);
        for _ in 0..used { space.push(get()?); }
        if pos != bytes.len() { return Err(ImageError::Corrupt("trailing bytes")); }
        let inside = |r: u64| r >= old_base && ((r - old_base) >> 3) as usize + HEADER_WORDS <= used;
        if !roots.iter().all(|&r| !is_ref(r) || inside(r)) || !ids.keys().all(|&r| is_ref(r) && inside(r)) {
            return Err(ImageError::Corrupt("reference outside the heap"));
        }
        let mut heap = Heap {
            space, base: old_base, top: used, spare: Vec::new(), spare_base: base,
            roots, ids, spare_ids: IdTable::default(), idgen, workers, stats: GcStats::default(),
        };
        heap.collect(); // relocation pass: old base → new base
        heap.spare_base = base + SPACE_STRIDE;
        heap.stats = GcStats::default();
        Ok(heap)
    }
}

// ------------------------------------------------------------------ fuzzing support
/// Shadow of one object. `words` are tagged words with model references encoded as
/// `(index + 1) << 3`, so the same decode as for heap words applies.
#[derive(Clone, Debug)]
pub struct MObj { pub h0: u64, pub hash: u32, pub id: Option<u64>, pub words: Vec<u64> }
/// Random graph driver: `heap.roots[k]` always mirrors `model[root_models[k]]`.
pub struct Fuzz {
    pub rng: Rng,
    pub model: Vec<MObj>,
    pub root_models: Vec<usize>,
    /// Every ID ever issued during the run (survives the death of its object).
    pub issued: HashSet<u64>,
}
impl Fuzz {
    pub fn new(seed: u64) -> Fuzz {
        Fuzz { rng: Rng(seed), model: Vec::new(), root_models: Vec::new(), issued: HashSet::new() }
    }
    fn mref(m: usize) -> u64 { (m as u64 + 1) << 3 }
    /// Allocates `n` objects (10 % raw-word objects) whose slots mix nil, SmallIntegers and
    /// references to current roots; `garbage_percent` of them are left unrooted.
    pub fn grow(&mut self, heap: &mut Heap, worker: usize, n: usize, garbage_percent: u64) {
        for _ in 0..n {
            let raw = self.rng.chance(10);
            let (format, size) = if raw { (FORMAT_WORDS, 1 + self.rng.below(4) as u32) } else { (FORMAT_POINTERS, self.rng.below(7) as u32) };
            let class = self.rng.below(1000) as u32;
            let r = heap.alloc(worker, class, format, size);
            let mut words = Vec::with_capacity(size as usize);
            for i in 0..size as usize {
                let (hw, mw) = match (raw, self.rng.below(10)) {
                    (true, _) => { let v = self.rng.next_u64(); (v, v) }
                    (_, 0..=3) => (NIL, NIL),
                    (_, 4..=6) => { let v = small_int((self.rng.next_u64() >> 24) as i64 - (1 << 39)); (v, v) }
                    _ if heap.roots.is_empty() => (NIL, NIL),
                    _ => { let k = self.rng.below(heap.roots.len() as u64) as usize; (heap.roots[k], Self::mref(self.root_models[k])) }
                };
                heap.set_slot(r, i, hw);
                words.push(mw);
            }
            self.model.push(MObj { h0: make_h0(class, format, size), hash: heap.ident_hash(r), id: None, words });
            if !self.rng.chance(garbage_percent) {
                heap.roots.push(r);
                self.root_models.push(self.model.len() - 1);
            }
        }
    }
    /// `n` random slot stores into rooted pointer objects (creates cycles and back edges).
    pub fn mutate(&mut self, heap: &mut Heap, n: usize) {
        for _ in 0..n {
            if heap.roots.is_empty() { return; }
            let k = self.rng.below(heap.roots.len() as u64) as usize;
            let (r, m) = (heap.roots[k], self.root_models[k]);
            if h0_format(self.model[m].h0) != FORMAT_POINTERS || self.model[m].words.is_empty() { continue; }
            let i = self.rng.below(self.model[m].words.len() as u64) as usize;
            let (hw, mw) = if self.rng.chance(70) {
                let t = self.rng.below(heap.roots.len() as u64) as usize;
                (heap.roots[t], Self::mref(self.root_models[t]))
            } else {
                let v = small_int(self.rng.below(1 << 40) as i64 - (1 << 39));
                (v, v)
            };
            heap.set_slot(r, i, hw);
            self.model[m].words[i] = mw;
        }
    }
    /// Unroots about `percent` of the roots (objects may stay alive through other objects).
    pub fn drop_roots(&mut self, heap: &mut Heap, percent: u64) {
        let mut k = 0;
        while k < heap.roots.len() {
            if self.rng.chance(percent) {
                heap.roots.swap_remove(k);
                self.root_models.swap_remove(k);
            } else {
                k += 1;
            }
        }
    }
    /// Requests IDs for about `percent` of the roots; a repeated request must return the same ID
    /// and a first request must return an ID never issued before in this run.
    pub fn take_ids(&mut self, heap: &mut Heap, worker: usize, percent: u64) -> Result<(), IdExhausted> {
        for k in 0..heap.roots.len() {
            if !self.rng.chance(percent) { continue; }
            let id = heap.object_id(worker, heap.roots[k])?;
            assert_eq!(id >> 48, 0, "top 16 bits of an ID must be zero");
            let m = &mut self.model[self.root_models[k]];
            match m.id {
                Some(old) => assert_eq!(old, id, "ID changed"),
                None => {
                    assert!(self.issued.insert(id), "ID {id:#x} issued twice");
                    m.id = Some(id);
                }
            }
        }
        Ok(())
    }
    /// Deep comparison of everything reachable from the roots against the model: header fields,
    /// identity hash, ID, slot contents and graph shape (a bijection between live heap objects
    /// and reachable model objects). Returns the number of reachable objects that carry an ID.
    pub fn check(&self, heap: &Heap) -> Result<usize, String> {
        let mut seen: HashMap<u64, usize, BuildHasherDefault<MixHasher>> = HashMap::default();
        let mut seen_m = vec![u64::MAX; self.model.len()];
        let mut stack: Vec<(u64, usize)> = heap.roots.iter().copied().zip(self.root_models.iter().copied()).collect();
        let mut with_id = 0;
        while let Some((r, m)) = stack.pop() {
            if let Some(&pm) = seen.get(&r) {
                if pm != m { return Err(format!("{r:#x} stands for model objects {pm} and {m}")); }
                continue;
            }
            if seen_m[m] != u64::MAX { return Err(format!("model object {m} has two heap objects")); }
            seen.insert(r, m);
            seen_m[m] = r;
            let (mo, h0) = (&self.model[m], heap.h0(r));
            if h0 & !(HAS_ID | GC_BITS) != mo.h0 { return Err(format!("header of {m}: {h0:#x} vs {:#x}", mo.h0)); }
            if (h0 & HAS_ID != 0) != mo.id.is_some() { return Err(format!("HAS_ID of {m} inconsistent")); }
            if heap.ident_hash(r) != mo.hash { return Err(format!("hash of {m} changed")); }
            if heap.peek_id(r) != mo.id { return Err(format!("ID of {m}: {:?} vs {:?}", heap.peek_id(r), mo.id)); }
            with_id += mo.id.is_some() as usize;
            for (i, &mw) in mo.words.iter().enumerate() {
                let hw = heap.slot(r, i);
                if h0_format(h0) != FORMAT_POINTERS || !is_ref(mw) {
                    if hw != mw { return Err(format!("slot {i} of {m}: {hw:#x} vs {mw:#x}")); }
                } else if !is_ref(hw) {
                    return Err(format!("slot {i} of {m} lost its reference"));
                } else {
                    stack.push((hw, (mw >> 3) as usize - 1));
                }
            }
        }
        Ok(with_id)
    }
}

/// Spearman rank correlation of two equally long samples without ties.
pub fn spearman(xs: &[u64], ys: &[u64]) -> f64 {
    let n = xs.len();
    let ranks = |v: &[u64]| {
        let mut idx: Vec<usize> = (0..n).collect();
        idx.sort_by_key(|&i| v[i]);
        let mut r = vec![0f64; n];
        for (rank, &i) in idx.iter().enumerate() { r[i] = rank as f64; }
        r
    };
    let d2: f64 = ranks(xs).iter().zip(ranks(ys)).map(|(a, b)| (a - b) * (a - b)).sum();
    1.0 - 6.0 * d2 / (n as f64 * (n as f64 * n as f64 - 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    const BASE_A: u64 = 0x0000_1000_0000_0000;
    const BASE_B: u64 = 0x0000_7F00_0000_0000;

    #[test]
    fn header_fields_and_tags_round_trip() {
        let h0 = make_h0(0xABCDEF, FORMAT_WORDS, 0x123456);
        assert_eq!((h0_class(h0), h0_format(h0), h0_size(h0), h0 & 0xFF), (0xABCDEF, FORMAT_WORDS, 0x123456, 0));
        let h1 = make_h1(0xDEAD_BEEF, 7);
        assert_eq!((h1_hash(h1), h1_tag(h1)), (0xDEAD_BEEF, 7));
        assert_eq!(small_int_value(small_int(-5)), -5);
        assert!(is_small_int(small_int(3)) && !is_ref(small_int(3)) && !is_ref(NIL) && is_ref(BASE_A));
    }

    #[test]
    fn feistel_is_a_bijection_on_2p20_consecutive_inputs() {
        let key = 0x0123_4567_89AB_CDEF;
        let mut seen = HashSet::with_capacity(1 << 20);
        for x in (0..1u64 << 20).chain(ID_LIMIT - 1000..ID_LIMIT) {
            let y = feistel48(key, x);
            assert!(y < ID_LIMIT, "top 16 bits must be zero");
            assert!(seen.insert(y), "collision at {x}");
            assert_eq!(feistel48_inverse(key, y), x);
        }
        assert_ne!(feistel48(key, 1), feistel48(key ^ 1, 1), "the key matters");
    }

    #[test]
    fn ids_carry_no_allocation_order() {
        let mut heap = Heap::new(1 << 20, BASE_A, 0xC0FFEE, 1);
        let (mut order, mut ids) = (Vec::new(), Vec::new());
        for i in 0..100_000u64 {
            let r = heap.alloc(0, 1, FORMAT_POINTERS, 1);
            let id = heap.object_id(0, r).unwrap();
            assert_eq!(id >> 48, 0);
            order.push(i);
            ids.push(id);
        }
        assert_eq!(ids.iter().collect::<HashSet<_>>().len(), ids.len(), "IDs unique");
        let rho = spearman(&order, &ids);
        eprintln!("Spearman rho(allocation order, ID) over 100 k objects = {rho:+.5}");
        assert!(rho.abs() < 0.05, "Spearman rho = {rho}");
    }

    #[test]
    fn exhaustion_is_an_error_not_a_wrap() {
        let mut heap = Heap::new(1 << 16, BASE_A, 42, 2);
        heap.idgen.next = ID_LIMIT - 1500; // one full block, then a short one of 476
        let mut issued = HashSet::new();
        for _ in 0..1500 {
            let r = heap.alloc(0, 1, FORMAT_POINTERS, 0);
            let id = heap.object_id(0, r).unwrap();
            assert_eq!(id >> 48, 0);
            assert!(issued.insert(id));
            heap.roots.push(r);
        }
        let r = heap.alloc(1, 1, FORMAT_POINTERS, 0);
        assert_eq!(heap.object_id(0, r), Err(IdExhausted));
        assert_eq!(heap.object_id(1, r), Err(IdExhausted), "every worker is exhausted");
        assert_eq!((heap.idgen.next, heap.h0(r) & HAS_ID), (ID_LIMIT, 0), "no wrap, no trace");
        let existing = heap.roots[7];
        assert_eq!(heap.object_id(0, existing), Ok(heap.peek_id(existing).unwrap()), "old IDs still answer");
    }

    #[test]
    fn hash_stream_is_address_independent_and_per_worker() {
        let (mut a, mut b) = (Heap::new(1024, BASE_A, 7, 2), Heap::new(1024, BASE_B, 7, 2));
        for i in 0..1000 {
            let (ra, rb) = (a.alloc(0, 1, FORMAT_POINTERS, i % 3), b.alloc(0, 1, FORMAT_POINTERS, (i + 1) % 5));
            assert_ne!(ra, rb, "different addresses");
            assert_eq!(a.ident_hash(ra), b.ident_hash(rb), "same stream position, same hash");
            let rw = a.alloc(1, 1, FORMAT_POINTERS, 0);
            assert_ne!(a.ident_hash(rw), a.ident_hash(ra), "workers have independent streams");
        }
    }

    #[test]
    fn ids_are_never_reissued_after_death_and_dead_entries_leave_the_table() {
        let mut heap = Heap::new(1 << 16, BASE_A, 99, 1);
        let mut issued = HashSet::new();
        for round in 0..20 {
            for _ in 0..500 {
                let r = heap.alloc(0, 1, FORMAT_POINTERS, 2);
                heap.roots.push(r);
                assert!(issued.insert(heap.object_id(0, r).unwrap()), "re-issued ID");
            }
            assert_eq!(heap.ids.len(), 500 * (round % 2 + 1));
            if round % 2 == 1 { heap.roots.clear(); } // everything dies
            heap.collect();
            assert_eq!(heap.ids.len(), heap.roots.len(), "IdTable holds exactly the live ID'd objects");
        }
        assert_eq!(issued.len(), 10_000);
    }

    /// Alternating growth, mutation, ID requests, root drops, collections and save/restore at a
    /// new base; the model is deep-compared after every step.
    fn fuzz(seed: u64, total: usize, rounds: usize) {
        let mut heap = Heap::new(1 << 16, BASE_A, mix64(seed), 2);
        let mut fz = Fuzz::new(seed);
        for round in 0..rounds {
            let worker = round % 2;
            fz.grow(&mut heap, worker, total / rounds, 25);
            fz.mutate(&mut heap, total / rounds / 2);
            fz.take_ids(&mut heap, worker, [0, 1, 10, 100][round % 4]).unwrap();
            fz.check(&heap).unwrap();
            fz.drop_roots(&mut heap, 30);
            fz.check(&heap).unwrap();
            heap.collect();
            let with_id = fz.check(&heap).unwrap();
            assert_eq!(heap.ids.len(), with_id, "IdTable keeps entries for dead objects");
            heap.collect();
            assert_eq!(fz.check(&heap).unwrap(), with_id);
            if round % 2 == 1 {
                let image = heap.save();
                let restored = Heap::load(&image, BASE_B + round as u64 * 2 * SPACE_STRIDE).unwrap();
                assert_ne!(restored.base(), heap.base());
                assert_eq!(fz.check(&restored).unwrap(), with_id);
                assert_eq!((restored.ids.len(), restored.idgen, &restored.workers[0].hash_state), (with_id, heap.idgen, &heap.workers[0].hash_state));
                heap = restored;
            }
        }
        assert!(fz.issued.iter().all(|id| id >> 48 == 0));
        assert!(fz.issued.len() > total / 20, "the fuzz did exercise IDs");
        eprintln!("fuzz seed {seed}: {} objects allocated, {} IDs issued, {} live roots, {rounds} rounds (2 GCs + 1/2 restore each)", fz.model.len(), fz.issued.len(), heap.roots.len());
    }
    #[test]
    fn fuzz_10k_graphs() { for seed in 1..=6 { fuzz(seed, 10_000, 8); } }
    #[test]
    fn fuzz_100k_graph() { fuzz(77, 100_000, 10); }
    #[test]
    fn fuzz_1m_graph() { fuzz(99, 1_000_000, 10); }

    #[test]
    fn restore_at_a_different_base_is_word_for_word_identical_up_to_relocation() {
        let mut heap = Heap::new(1 << 16, BASE_A, 0x5EED, 2);
        let mut fz = Fuzz::new(5);
        fz.grow(&mut heap, 0, 20_000, 20);
        fz.mutate(&mut heap, 5_000);
        fz.take_ids(&mut heap, 1, 50).unwrap();
        heap.collect();
        let with_id = fz.check(&heap).unwrap();
        let image = heap.save();
        let restored = Heap::load(&image, BASE_B).unwrap();
        assert_eq!(fz.check(&restored).unwrap(), with_id);
        assert_eq!(restored.used_words(), heap.used_words());
        for (a, b) in heap.words().iter().zip(restored.words()) {
            assert!(a == b || (is_ref(*a) && is_ref(*b) && a - heap.base() == b - restored.base()), "{a:#x} vs {b:#x}");
        }
        assert_eq!((restored.idgen, &restored.workers), (heap.idgen, &heap.workers.iter().map(|w| Worker { block_next: 0, block_end: 0, ..*w }).collect()));
        // Worker 1 used part of a block; the remainder is abandoned: the next counter value in
        // the restored heap is at or beyond the saved high-water mark, never a reused one.
        let mut restored = restored;
        let r = restored.alloc(0, 1, FORMAT_POINTERS, 0);
        let id = restored.object_id(0, r).unwrap();
        assert!(feistel48_inverse(restored.idgen.key, id) >= heap.idgen.next);
        assert!(!fz.issued.contains(&id));
        // Corrupt images are rejected rather than loaded.
        let longer = [&image[..], &[0; 8]].concat();
        assert_eq!(Heap::load(&longer, BASE_B).err(), Some(ImageError::Corrupt("trailing bytes")));
        assert_eq!(Heap::load(&image[..image.len() - 8], BASE_B).err(), Some(ImageError::Truncated));
        assert_eq!(Heap::load(&image[8..], BASE_B).err(), Some(ImageError::BadMagic));
    }
}
