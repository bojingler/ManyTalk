//! (6) Striped orecs: WS-T2.0, the measurement ADR-019 D.1 runs before slice M5.0 fixes runtime
//! layout version 7.
//!
//! D.1 gives every shared location except a `SharedStorage` cell (slots of region-0 objects and of
//! shared regions' objects, the `VALUE` of a `var` binding, class-side `var` slots) its orec from a
//! table outside the heap: 2^k 64-bit orecs, the orec of `(object, slot)` at
//! `mix(identity hash, slot) mod 2^k`. This module builds that beside the M0 cell:
//!
//! - [`StripeTable`]: 2^k `AtomicU64` orecs in the `VersionedCell` encoding (tag bits 63:62,
//!   62-bit payload), allocated at run time with a 128-byte aligned start. Every orec is written
//!   once at allocation, so no page of a table that is only read can stay a shared zero page.
//! - [`Obj`]: a shared object as the heap lays it out (ADR-001): header words H0 and H1 (the
//!   32-bit identity hash in H1 bits 0-31, fixed at creation, address-independent), then `N`
//!   consecutive 8-byte slots. [`Stripes`] is a set of objects plus a table; a location is a slot.
//! - [`mix`]: `mix(h, s) = ((h · φ mod 2^64) >> 32) + s`. The first term is Knuth's multiplicative
//!   hash of the identity hash (φ = 0x9E3779B97F4A7C15; product bits 32-63, each of which
//!   depends on every bit of the hash); the slot is added, so an object's consecutive slots take
//!   consecutive orecs, as consecutive words do in an address-hashed orec table (the 8 orecs of
//!   an 8-slot object span 64 bytes, one or two lines), while one slot index of different objects
//!   (every binding's `VALUE`) spreads over the whole table. Cost: one multiply, a shift, an add
//!   and the mask. The design is [`Knuth`]; two probes replace it through the [`Mix`] parameter:
//!   [`Scatter`] (`+ s · 0x9E3779B9`: an object's slots on unrelated lines) and [`Direct`]
//!   (`h + s`: no multiply, the identity hash being already the high half of a xorshift64*
//!   product).
//! - D.2's ordinary accesses ([`ord_read`], [`ord_write`]) and D.3-D.5's transactions ([`STx`])
//!   over a [`Space`], so the same TM runs over stripes and over inline cells ([`Inline`]).
//!
//! Memory ordering. The M0 argument (`VersionedCell`) holds unchanged for every (orec, value)
//! pair: the first orec load is SeqCst (`ldar`, which an earlier `stlr` cannot pass, unlike
//! `ldapr`), the value load is Acquire, the recheck is Relaxed but cannot be hoisted above the
//! Acquire load; the writer stores the value with a release (`stlr`; D.2 writes it SeqCst, the same
//! instruction), so a reader that sees the new value has the lock CAS in happens-before and its
//! recheck observes `TxLocked`. Nothing in that argument needs the orec and the value on one line,
//! or one orec per value. Stripes change four things:
//!
//! 1. Every accessor of a location must find the same orec. The identity hash is fixed when the
//!    object is created and address-independent (ADR-001), and the table size is fixed for the
//!    session, so a Relaxed load of H1 suffices: the hash was published with the object (ADR-015
//!    H6), and the orec load depends on it by address.
//! 2. One orec covers several locations. A holder for one location makes readers and writers of
//!    the others wait, and a version advanced for one fails the validation of the others. Both are
//!    conservative (false waits, false aborts; §16.7.1 "may conservatively invalidate"), never
//!    unsound.
//! 3. A commit's write set can map two locations to one stripe: it locks each distinct stripe once
//!    (a second CAS would wait for itself), and a read-set entry on a stripe it locked validates
//!    against the version it remembered when locking.
//! 4. Versions are per stripe. Every release is above the stripe's previous version
//!    (`max(GVC, v) + 1` for an ordinary write, `max(wv, v + 1)` for a commit), so versions still
//!    increase strictly and `orec == recorded version` still detects every intervening write.

use super::*;
use std::alloc::{Layout, alloc, dealloc, handle_alloc_error};
use std::ptr::NonNull;

// ───────────────────────────────────── the stripe table ─────────────────────────────────────
/// φ · 2^64 (odd): Knuth's multiplicative-hashing constant.
const PHI: u64 = 0x9E37_79B9_7F4A_7C15;
/// The slot stride of the scatter probe: odd, so an object's slots still take distinct orecs, but
/// on unrelated lines.
const SCATTER: usize = 0x9E37_79B9;

/// An object's first orec: Knuth's multiplicative hash of the identity hash, product bits 32-63.
#[inline(always)]
pub fn stripe_base(hash: u32) -> usize {
    ((hash as u64).wrapping_mul(PHI) >> 32) as usize
}
/// `mix(identity hash, slot)`; the orec index is `mix(h, s) & (2^k - 1)`.
pub trait Mix: Sync + 'static {
    fn mix(hash: u32, slot: usize) -> usize;
}
/// The design: `mix(h, s) = stripe_base(h) + s`.
pub struct Knuth;
/// Probe: `stripe_base(h) + s · 0x9E3779B9`, an object's slots on unrelated lines.
pub struct Scatter;
/// Probe: `h + s`, without the multiply.
pub struct Direct;
impl Mix for Knuth {
    #[inline(always)]
    fn mix(hash: u32, slot: usize) -> usize {
        stripe_base(hash) + slot
    }
}
impl Mix for Scatter {
    #[inline(always)]
    fn mix(hash: u32, slot: usize) -> usize {
        stripe_base(hash) + slot * SCATTER
    }
}
impl Mix for Direct {
    #[inline(always)]
    fn mix(hash: u32, slot: usize) -> usize {
        hash as usize + slot
    }
}

/// 2^k orecs outside the heap, one per session in the VM (ADR-019 D.1). The start is 128-byte
/// aligned, so orec `i` lies on line `i >> 4` of the table.
pub struct StripeTable {
    base: NonNull<AtomicU64>,
    mask: usize,
    k: u32,
}
// SAFETY: the table owns its allocation and hands out only `&AtomicU64`, which is `Sync`.
unsafe impl Send for StripeTable {}
unsafe impl Sync for StripeTable {}

impl StripeTable {
    pub fn new(k: u32) -> Self {
        assert!((4..=28).contains(&k), "2^{k} stripes");
        let layout = Self::layout(k);
        // SAFETY: the layout has a non-zero size.
        let p = unsafe { alloc(layout) }.cast::<AtomicU64>();
        let base = NonNull::new(p).unwrap_or_else(|| handle_alloc_error(layout));
        for i in 0..1usize << k {
            // SAFETY: `i` < 2^k lies inside the allocation; each orec is initialised (written,
            // which also gives every page of the table a frame of its own) before any read.
            unsafe { base.as_ptr().add(i).write(AtomicU64::new(UNLOCKED)) }
        }
        Self { base, mask: (1 << k) - 1, k }
    }
    fn layout(k: u32) -> Layout {
        Layout::from_size_align(8 << k, 128).expect("stripe table layout")
    }
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.mask + 1
    }
    /// The orec at `i mod 2^k`.
    #[inline(always)]
    pub fn orec(&self, i: usize) -> &AtomicU64 {
        self.view().orec(i)
    }
    /// The table as two words (base, mask) that a hot loop keeps in registers, as M0's harness
    /// keeps a slice; going through `&StripeTable` would reload both after every `black_box`.
    #[inline(always)]
    pub fn view(&self) -> Orecs<'_> {
        Orecs { base: self.base, mask: self.mask, _table: std::marker::PhantomData }
    }
}
/// A borrowed [`StripeTable`] by value.
#[derive(Clone, Copy)]
pub struct Orecs<'a> {
    base: NonNull<AtomicU64>,
    mask: usize,
    _table: std::marker::PhantomData<&'a StripeTable>,
}
// SAFETY: a shared view of the table's `AtomicU64`s, like `&StripeTable`.
unsafe impl Send for Orecs<'_> {}
unsafe impl Sync for Orecs<'_> {}
impl<'a> Orecs<'a> {
    #[inline(always)]
    pub fn orec(self, i: usize) -> &'a AtomicU64 {
        // SAFETY: `i & mask` < 2^k, and the table outlives `'a`.
        unsafe { &*self.base.as_ptr().add(i & self.mask) }
    }
}
impl Drop for StripeTable {
    fn drop(&mut self) {
        // SAFETY: allocated in `new` with this layout; `AtomicU64` needs no drop.
        unsafe { dealloc(self.base.as_ptr().cast(), Self::layout(self.k)) }
    }
}

// ───────────────────────────────────── shared objects ─────────────────────────────────────
/// A shared object as the heap lays it out (ADR-001): H0 (format and size; unused here), H1 (the
/// identity hash in bits 0-31, a tag byte above), then `N` slots, every word a single-word atomic.
#[repr(C)]
pub struct Obj<const N: usize> {
    h0: AtomicU64,
    h1: AtomicU64,
    slots: [AtomicU64; N],
}
impl<const N: usize> Obj<N> {
    fn new(hash: u32) -> Self {
        const SHARED_TAG: u64 = 1; // illustrative: nothing here decodes the tag
        let slots = std::array::from_fn(|_| AtomicU64::new(0));
        Self { h0: AtomicU64::new(N as u64), h1: AtomicU64::new(hash as u64 | SHARED_TAG << 32), slots }
    }
    #[inline(always)]
    fn hash(&self) -> u32 {
        self.h1.load(Relaxed) as u32
    }
}

/// ADR-001's identity hashes: `mt-heap`'s xorshift64* step (`next_hash`), product bits 32-63.
pub struct HashStream(u64);
impl HashStream {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(PHI) | 1)
    }
    pub fn next_hash(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u32
    }
}

/// Objects of `N` slots whose slots `F..N` are the locations (`F = 1` for a binding
/// `{KEY, VALUE}`, whose `VALUE` is its only mutable location), plus their stripe table and clock.
/// Location `l` is slot `F + l % (N - F)` of object `l / (N - F)`.
pub struct Stripes<const N: usize, const F: usize = 0, M: Mix = Knuth> {
    objs: Vec<Obj<N>>,
    table: StripeTable,
    clock: Padded<AtomicU64>,
    _mix: std::marker::PhantomData<M>,
}

impl<const N: usize, const F: usize, M: Mix> Stripes<N, F, M> {
    const PER: usize = N - F;
    /// `locations` locations in objects whose identity hashes come from one fixed stream, so every
    /// table size sees the same objects.
    pub fn new(locations: usize, k: u32) -> Self {
        let mut h = HashStream::new(0x1DE7_174A);
        Self::with_hashes((0..locations.div_ceil(Self::PER)).map(|_| h.next_hash()), k)
    }
    pub fn with_hashes(hashes: impl IntoIterator<Item = u32>, k: u32) -> Self {
        let objs = hashes.into_iter().map(Obj::new).collect();
        Self { objs, table: StripeTable::new(k), clock: Padded(AtomicU64::new(0)), _mix: std::marker::PhantomData }
    }
    #[inline(always)]
    fn split(loc: usize) -> (usize, usize) {
        (loc / Self::PER, F + loc % Self::PER)
    }
    #[inline(always)]
    fn locations(&self) -> usize {
        self.objs.len() * Self::PER
    }
    /// D.2's ordinary read of slot `slot` of `o`: `(value, orec word)`.
    #[inline(always)]
    fn read_obj(orecs: Orecs<'_>, o: &Obj<N>, slot: usize) -> (u64, u64) {
        ord_read(orecs.orec(M::mix(o.hash(), slot)), &o.slots[slot])
    }
    /// D.2's ordinary write of slot `slot` of `o`.
    #[inline(always)]
    fn write_obj(orecs: Orecs<'_>, o: &Obj<N>, slot: usize, v: u64, clock: &AtomicU64) {
        ord_write(orecs.orec(M::mix(o.hash(), slot)), &o.slots[slot], v, clock)
    }
    /// The objects, the table and the clock as values a hot loop keeps in registers.
    #[inline(always)]
    fn parts(&self) -> (&[Obj<N>], Orecs<'_>, &AtomicU64) {
        (&self.objs, self.table.view(), &self.clock.0)
    }
}

// ───────────────────────────────── D.2: ordinary accesses ─────────────────────────────────
/// M0's wait policy (`backoff`: 64 x `spin_loop`, then `yield_now`), out of line: the wait is the
/// cold path, so the hot loop around it keeps its values in registers instead of spilling them
/// around the call (the striped loop has more live values than M0's).
#[cold]
#[inline(never)]
fn wait(mut n: u32) -> u32 {
    backoff(&mut n);
    n
}

/// Ordinary read (D.2): orec (SeqCst) -> wait while TxLocked (or Granted, which a stripe never
/// carries) -> value (Acquire) -> recheck the orec (Relaxed), repeat on a change.
/// Returns `(value, orec word)`.
#[inline(always)]
pub fn ord_read(orec: &AtomicU64, cell: &AtomicU64) -> (u64, u64) {
    let mut n = 0;
    loop {
        let o1 = orec.load(SeqCst);
        if tag(o1) != UNLOCKED {
            n = wait(n);
            continue;
        }
        let v = cell.load(Acquire);
        if orec.load(Relaxed) == o1 {
            return (v, o1);
        }
    }
}
/// Spin until `Unlocked(v)`, then CAS in `word`; returns the replaced `Unlocked` word (M0's
/// `VersionedCell::acquire` over any orec).
#[inline(always)]
fn lock_orec(orec: &AtomicU64, word: u64) -> u64 {
    let mut n = 0;
    loop {
        let o = orec.load(Relaxed);
        if tag(o) == UNLOCKED && orec.compare_exchange_weak(o, word, SeqCst, Relaxed).is_ok() {
            return o;
        }
        n = wait(n);
    }
}
/// Ordinary write (D.2): CAS `Unlocked(v)` -> `TxLocked(0)`, store the value (SeqCst), release
/// `Unlocked(max(GVC, v) + 1)` without ticking the clock.
#[inline(always)]
pub fn ord_write(orec: &AtomicU64, cell: &AtomicU64, v: u64, clock: &AtomicU64) {
    let old = lock_orec(orec, tx_locked(0));
    cell.store(v, SeqCst);
    orec.store(clock.load(SeqCst).max(old) + 1, SeqCst);
}

// ─────────────────────────────── D.3-D.5: the transactional path ───────────────────────────────
/// Where a location's value and orec live, so that one TM runs over stripes and over inline cells.
/// A stripe index of an inline space is the cell index.
pub trait Space: Sync {
    fn locations(&self) -> usize;
    fn stripe(&self, loc: usize) -> usize;
    fn orec_at(&self, stripe: usize) -> &AtomicU64;
    fn value(&self, loc: usize) -> &AtomicU64;
    fn clock(&self) -> &AtomicU64;
}
impl<const N: usize, const F: usize, M: Mix> Space for Stripes<N, F, M> {
    #[inline(always)]
    fn locations(&self) -> usize {
        Stripes::locations(self)
    }
    #[inline(always)]
    fn stripe(&self, loc: usize) -> usize {
        let (o, s) = Self::split(loc);
        M::mix(self.objs[o].hash(), s) & self.table.mask
    }
    #[inline(always)]
    fn orec_at(&self, stripe: usize) -> &AtomicU64 {
        self.table.orec(stripe)
    }
    #[inline(always)]
    fn value(&self, loc: usize) -> &AtomicU64 {
        let (o, s) = Self::split(loc);
        &self.objs[o].slots[s]
    }
    #[inline(always)]
    fn clock(&self) -> &AtomicU64 {
        &self.clock.0
    }
}
/// M0's inline-orec cells as a [`Space`], for the D.3-D.5 TM without stripes.
pub struct Inline {
    cells: Vec<VersionedCell>,
    clock: Padded<AtomicU64>,
}
impl Inline {
    pub fn new(n: usize) -> Self {
        Self { cells: (0..n).map(|_| VersionedCell::new(0)).collect(), clock: Padded(AtomicU64::new(0)) }
    }
}
impl Space for Inline {
    #[inline(always)]
    fn locations(&self) -> usize {
        self.cells.len()
    }
    #[inline(always)]
    fn stripe(&self, loc: usize) -> usize {
        loc
    }
    #[inline(always)]
    fn orec_at(&self, stripe: usize) -> &AtomicU64 {
        &self.cells[stripe].orec
    }
    #[inline(always)]
    fn value(&self, loc: usize) -> &AtomicU64 {
        &self.cells[loc].value
    }
    #[inline(always)]
    fn clock(&self) -> &AtomicU64 {
        &self.clock.0
    }
}
#[inline(always)]
pub fn space_read<S: Space>(sp: &S, loc: usize) -> (u64, u64) {
    ord_read(sp.orec_at(sp.stripe(loc)), sp.value(loc))
}
#[inline(always)]
pub fn space_write<S: Space>(sp: &S, loc: usize, v: u64) {
    ord_write(sp.orec_at(sp.stripe(loc)), sp.value(loc), v, sp.clock())
}

/// One transaction's attempts (ADR-019 D.3-D.5, B.9): read set `(stripe, version)`, redo buffer
/// `(location, value)`, the distinct stripes a commit locked `(stripe, version before the lock)`.
pub struct STx<'a, S: Space> {
    sp: &'a S,
    /// The age (A.1, B.9), written into the orecs a commit locks as `TxLocked(age)`: older (smaller)
    /// wins. Here `(clock at the transaction's first attempt + 1) << 5 | thread`, unique among live
    /// transactions and ordered by start, without the VM's session counter (a second contended
    /// RMW per transaction would distort the commit rates).
    pub age: u64,
    rv: u64,
    reads: Vec<(usize, u64)>,
    redo: Vec<(usize, u64)>,
    locked: Vec<(usize, u64)>,
    pub commits: u64,
    pub aborts: u64,
    pub extensions: u64,
    /// For the ground truth of an abort: the held orec the attempt met `(stripe, word)`, if that
    /// was the cause, and the location it was reading `(location, value)`, if any.
    pub held: Option<(usize, u64)>,
    pub current: Option<(usize, u64)>,
}

impl<'a, S: Space> STx<'a, S> {
    pub fn new(sp: &'a S) -> Self {
        Self {
            sp,
            age: 0,
            rv: 0,
            reads: Vec::with_capacity(16),
            redo: Vec::with_capacity(8),
            locked: Vec::with_capacity(8),
            commits: 0,
            aborts: 0,
            extensions: 0,
            held: None,
            current: None,
        }
    }
    /// A new transaction takes its age; its retries keep it (B.6).
    pub fn new_transaction(&mut self, thread: usize) {
        self.age = ((self.sp.clock().load(SeqCst) + 1) << 5) | (thread as u64 & 31);
    }
    /// A new attempt: `rv := GVC`, the base cut (§16.7.2).
    pub fn begin(&mut self) {
        self.rv = self.sp.clock().load(SeqCst);
        self.reads.clear();
        self.redo.clear();
        (self.held, self.current) = (None, None);
    }
    fn abort<T>(&mut self) -> Result<T, Abort> {
        self.aborts += 1;
        Err(Abort)
    }
    /// Remember a held orec met at `stripe` (the classification waits for its release).
    fn note(&mut self, stripe: usize, o: u64) {
        if tag(o) == TXLOCKED {
            self.held = Some((stripe, o));
        }
    }
    /// D.3: own redo entry first; else D.2's read of the location (waiting while held); a version
    /// `<= rv` is recorded; a newer one extends: sample `s := max(GVC.fetch_max(v), v)` first, then
    /// revalidate the read set, then recheck the location, and only then `rv := s`.
    /// `read` and `commit` stay out of line for every space, as M0's `Tx::read` and `Tx::commit`
    /// compile, so the inline, stripe and M0 rows of table (6d) pay the same calls.
    #[inline(never)]
    pub fn read(&mut self, loc: usize) -> Result<u64, Abort> {
        if let Some(e) = self.redo.iter().find(|e| e.0 == loc) {
            return Ok(e.1);
        }
        let si = self.sp.stripe(loc);
        let (v, o1) = ord_read(self.sp.orec_at(si), self.sp.value(loc));
        if o1 > self.rv {
            self.extensions += 1;
            let s = self.sp.clock().fetch_max(o1, SeqCst).max(o1);
            if !(self.revalidate() && self.recheck(si, o1)) {
                self.current = Some((loc, v));
                return self.abort();
            }
            self.rv = s;
        }
        self.reads.push((si, o1));
        Ok(v)
    }
    /// Every read-set entry still `Unlocked` at its recorded version.
    fn revalidate(&mut self) -> bool {
        for i in 0..self.reads.len() {
            let (si, ver) = self.reads[i];
            let o = self.sp.orec_at(si).load(SeqCst);
            if o != ver {
                self.note(si, o);
                return false;
            }
        }
        true
    }
    fn recheck(&mut self, si: usize, o1: u64) -> bool {
        let o = self.sp.orec_at(si).load(SeqCst);
        if o != o1 {
            self.note(si, o);
        }
        o == o1
    }
    /// D.4: the redo buffer maps the location to the value; no orec is touched before commit.
    pub fn write(&mut self, loc: usize, v: u64) {
        match self.redo.iter_mut().find(|e| e.0 == loc) {
            Some(e) => e.1 = v,
            None => self.redo.push((loc, v)),
        }
    }
    /// D.5. An empty redo buffer commits at the last `rv` sample: no lock, no tick, no validation.
    /// Otherwise: (1) lock each distinct stripe of the write set `Unlocked(v)` -> `TxLocked(age)`,
    /// remembering `v`; a stripe another commit holds is settled by age (B.9: the older spins, the
    /// younger releases and retries; an ordinary writer's `TxLocked(0)` is waited out); (2)
    /// `wv := GVC.fetch_add(1) + 1`; (3) validate every read-set entry: still `Unlocked(v)`, or
    /// locked by this commit with the remembered `v` (no `wv == rv + 1` shortcut); (4) write back;
    /// (5) release each stripe as `Unlocked(max(wv, v + 1))`. A failure in (1)-(3) restores what
    /// it locked as `Unlocked(v)`.
    #[inline(never)]
    pub fn commit(&mut self) -> Result<(), Abort> {
        if self.redo.is_empty() {
            self.commits += 1;
            return Ok(());
        }
        let me = tx_locked(self.age);
        self.locked.clear();
        for i in 0..self.redo.len() {
            let si = self.sp.stripe(self.redo[i].0);
            if self.locked.iter().any(|e| e.0 == si) {
                continue; // two written locations share this stripe
            }
            let orec = self.sp.orec_at(si);
            let mut n = 0;
            loop {
                let o = orec.load(SeqCst);
                if tag(o) == UNLOCKED {
                    if orec.compare_exchange(o, me, SeqCst, Relaxed).is_ok() {
                        self.locked.push((si, o));
                        break;
                    }
                    continue;
                }
                let holder = o & PAYLOAD;
                if tag(o) == TXLOCKED && (holder == 0 || self.age < holder) {
                    backoff(&mut n);
                    continue;
                }
                self.note(si, o);
                return self.fail();
            }
        }
        let wv = self.sp.clock().fetch_add(1, SeqCst) + 1;
        for i in 0..self.reads.len() {
            let (si, ver) = self.reads[i];
            let o = self.sp.orec_at(si).load(SeqCst);
            if o == ver || (o == me && self.locked.iter().any(|&(x, pre)| x == si && pre == ver)) {
                continue;
            }
            if o != me {
                self.note(si, o);
            }
            return self.fail();
        }
        for &(loc, v) in &self.redo {
            self.sp.value(loc).store(v, SeqCst);
        }
        for &(si, pre) in &self.locked {
            self.sp.orec_at(si).store(wv.max(pre + 1), SeqCst);
        }
        self.commits += 1;
        Ok(())
    }
    fn fail(&mut self) -> Result<(), Abort> {
        for &(si, pre) in &self.locked {
            self.sp.orec_at(si).store(pre, SeqCst);
        }
        self.abort()
    }
}

/// The ground truth of an abort of table (3)'s transaction: was it *true* (another transaction
/// wrote a location this attempt read or wrote) or *false* (the stripe was held or advanced for a
/// different location)? Every committed write of the workload increments its location, so a
/// location's value counts its writes: the abort is true iff a location the attempt read (or was
/// reading) no longer holds the value the attempt read. When the cause was a held orec, the check
/// first waits for that hold to end, so a commit that held the stripe for one of these locations
/// has written it back. A commit that held the stripe for one of them and then failed wrote
/// nothing and counts as false: the classification can only overstate false aborts, and the
/// inline-orec rows, where every abort is true by construction, measure that overstatement.
fn truly<S: Space>(sp: &S, tx: &STx<'_, S>, locs: &[usize], vals: &[u64]) -> bool {
    if let Some((si, w)) = tx.held {
        let mut n = 0;
        while sp.orec_at(si).load(SeqCst) == w {
            backoff(&mut n);
        }
    }
    let read = locs.iter().zip(vals).map(|(&l, &v)| (l, v));
    read.chain(tx.current).any(|(l, v)| sp.value(l).load(SeqCst) != v)
}

/// Table (3)'s transaction: 8 random reads, then increments of the first 4, commit. `k` ends as
/// the number of completed reads.
fn stx_attempt<S: Space>(
    tx: &mut STx<'_, S>,
    r: &mut u64,
    n: usize,
    locs: &mut [usize; 8],
    vals: &mut [u64; 8],
    k: &mut usize,
) -> Result<(), Abort> {
    for j in 0..8 {
        *k = j;
        locs[j] = idx(next(r), n);
        vals[j] = tx.read(locs[j])?;
    }
    *k = 8;
    for j in 0..4 {
        tx.write(locs[j], vals[j].wrapping_add(1));
    }
    tx.commit()
}

/// `txns` commits of table (3)'s transaction on thread `t`; an abort retries at once with fresh
/// random locations (table (3)'s convention) and the same age. Returns commits, aborts, true
/// aborts, false aborts and read-version extensions (the classification only with `CLASSIFY`).
fn stx_workload<S: Space, const CLASSIFY: bool>(sp: &S, t: usize, txns: u64) -> [u64; 5] {
    let (mut tx, mut r, n) = (STx::new(sp), seed(t), sp.locations());
    let (mut locs, mut vals, mut k) = ([0usize; 8], [0u64; 8], 0usize);
    let (mut fresh, mut tru, mut fal) = (true, 0, 0);
    while tx.commits < txns {
        if fresh {
            tx.new_transaction(t);
        }
        tx.begin();
        fresh = stx_attempt(&mut tx, &mut r, n, &mut locs, &mut vals, &mut k).is_ok();
        if CLASSIFY && !fresh {
            if truly(sp, &tx, &locs[..k], &vals[..k]) { tru += 1 } else { fal += 1 }
        }
    }
    [tx.commits, tx.aborts, tru, fal, tx.extensions]
}

// ───────────────────────────────────── harness additions ─────────────────────────────────────
/// M0's `workload` over striped locations: the same index stream, the object reference through
/// `black_box`; `PROTO = false` is the relaxed baseline over the same objects (`relaxed-object`).
fn stripe_workload<const N: usize, const F: usize, M: Mix, const PROTO: bool>(
    sp: &Stripes<N, F, M>,
    t: usize,
    ops: u64,
    write_every: u64,
) {
    let (objs, orecs, clock) = sp.parts();
    let (base, n, mut acc, mut k) = (seed(t), sp.locations(), 0u64, write_every);
    for i in 0..ops {
        let x = base.wrapping_add(i).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let (o, s) = Stripes::<N, F, M>::split(idx(x, n));
        let o = black_box(&objs[o]);
        if write_every != 0 {
            k -= 1;
            if k == 0 {
                k = write_every;
                if PROTO { Stripes::<N, F, M>::write_obj(orecs, o, s, x, clock) } else { o.slots[s].store(x, Relaxed) }
                continue;
            }
        }
        acc ^= if PROTO { Stripes::<N, F, M>::read_obj(orecs, o, s).0 } else { o.slots[s].load(Relaxed) };
    }
    black_box(acc);
}
/// Median seconds for `threads` x `ops` over `n` striped locations and 2^k stripes.
fn st_tp<const N: usize, const F: usize, M: Mix, const PROTO: bool>(
    n: usize,
    k: u32,
    threads: usize,
    ops: u64,
    write_every: u64,
) -> f64 {
    let sp = Stripes::<N, F, M>::new(n, k);
    timed(|| par(threads, |t| stripe_workload::<N, F, M, PROTO>(&sp, t, ops, write_every)))
}
/// M0's dependent chain over striped locations (one random cycle through all of them).
fn st_chain<const N: usize, const F: usize, M: Mix, const PROTO: bool>(n: usize, k: u32, ops: u64) -> f64 {
    let (mut p, mut r): (Vec<usize>, u64) = ((0..n).collect(), seed(1));
    for i in (1..n).rev() {
        p.swap(i, idx(next(&mut r), i + 1));
    }
    let sp = Stripes::<N, F, M>::new(n, k);
    let (objs, orecs, clock) = sp.parts();
    for i in 0..n {
        let (o, s) = Stripes::<N, F, M>::split(p[i]);
        Stripes::<N, F, M>::write_obj(orecs, &objs[o], s, p[(i + 1) % n] as u64, clock);
    }
    timed(|| {
        let (t, mut i) = (Instant::now(), 0usize);
        for _ in 0..ops {
            let (o, s) = Stripes::<N, F, M>::split(i);
            let o = &objs[o];
            i = (if PROTO { Stripes::<N, F, M>::read_obj(orecs, o, s).0 } else { o.slots[s].load(Relaxed) }) as usize;
        }
        black_box(i);
        t.elapsed()
    })
}

/// The fallback layout of ADR-019 D.1 (ADR-011 E.3), `global_binding { KEY, VALUE, OREC }` behind
/// the two header words, with D.2's protocol on `VALUE` and `OREC` (40 bytes, packed).
#[repr(C)]
pub struct InlineBinding {
    h0: AtomicU64,
    h1: AtomicU64,
    key: AtomicU64,
    value: AtomicU64,
    orec: AtomicU64,
}
slot!(InlineBinding, "inline-orec binding",
    |v| Self { h0: AtomicU64::new(3), h1: AtomicU64::new(0), key: AtomicU64::new(0), value: AtomicU64::new(v), orec: AtomicU64::new(UNLOCKED) },
    |self, _m| ord_read(&self.orec, &self.value).0,
    |self, v, _m| ord_write(&self.orec, &self.value, v, gvc()));

fn kib(k: u32) -> String {
    match 8usize << k {
        b if b >= 1 << 20 => format!("{} MiB", b >> 20),
        b => format!("{} KiB", b >> 10),
    }
}

// ───────────────────────────────────── benchmarks ─────────────────────────────────────
fn bench_single_threaded() {
    const OPS: u64 = 1 << 24;
    const N: usize = 1024;
    println!("\n## (6a) single-threaded ns/op over 1 024 L1-resident locations (median of {RUNS})\n");
    println!("| orecs | random read (throughput) | random write (throughput) | dependent read chain (latency) |");
    println!("|---|---:|---:|---:|");
    fn m0<S: Slot>() {
        let (a, b, c) = (tp::<S>(N, 1, OPS, 0), tp::<S>(N, 1, OPS, 1), chain::<S>(N, OPS));
        println!("| {} | {:.2} | {:.2} | {:.2} |", S::NAME, ns(a, OPS), ns(b, OPS), ns(c, OPS));
    }
    fn st<M: Mix, const PROTO: bool>(name: &str, k: u32) {
        let a = st_tp::<8, 0, M, PROTO>(N, k, 1, OPS, 0);
        let b = st_tp::<8, 0, M, PROTO>(N, k, 1, OPS, 1);
        let c = st_chain::<8, 0, M, PROTO>(N, k, OPS);
        println!("| {name} | {:.2} | {:.2} | {:.2} |", ns(a, OPS), ns(b, OPS), ns(c, OPS));
    }
    m0::<Relaxed64>();
    st::<Knuth, false>("relaxed-object (the stripes' 128 objects, no orec)", 18);
    m0::<VersionedCell>();
    m0::<NoTick>();
    for k in [16, 18, 20] {
        st::<Knuth, true>(&format!("**stripes 2^{k}**"), k);
    }
    st::<Scatter, true>("stripes-scatter 2^18 (probe: an object's slots on unrelated lines)", 18);
    st::<Direct, true>("stripes-direct 2^18 (probe: mix = h + s, no multiply)", 18);
}

fn bench_memory_resident() {
    const THREADS: [usize; 5] = [1, 2, 4, 8, 16];
    const N: usize = 1_000_000;
    const OPS: u64 = 1 << 20;
    println!("\n## (6b) memory-resident: 1 000 000 locations, aggregate Mops/s (ns/op per thread in parentheses), 2^20 ops per thread\n");
    println!("| op | orecs | 1 | 2 | 4 | 8 | 16 |");
    println!("|---|---|---:|---:|---:|---:|---:|");
    fn row(op: &str, name: &str, f: impl Fn(usize) -> f64) -> [f64; 5] {
        print!("| {op} | {name} |");
        let mut out = [0.0; 5];
        for (j, &th) in THREADS.iter().enumerate() {
            let s = f(th);
            out[j] = ns(s, OPS);
            print!(" {:.0} ({:.1}) |", mops(s, OPS * th as u64), out[j]);
        }
        println!();
        out
    }
    let relaxed = row("read", "relaxed-atomic (8 MB)", |th| tp::<Relaxed64>(N, th, OPS, 0));
    let object = row("read", "relaxed-object (10 MB: the stripes' objects, no orec)", |th| st_tp::<8, 0, Knuth, false>(N, 18, th, OPS, 0));
    let versioned = row("read", "versioned (16 MB)", |th| tp::<VersionedCell>(N, th, OPS, 0));
    let stripes: Vec<(u32, [f64; 5])> = [16, 18, 20]
        .into_iter()
        .map(|k| (k, row("read", &format!("**stripes 2^{k}** (10 MB + {})", kib(k)), |th| st_tp::<8, 0, Knuth, true>(N, k, th, OPS, 0))))
        .collect();
    row("write", "relaxed-atomic", |th| tp::<Relaxed64>(N, th, OPS, 1));
    row("write", "relaxed-object", |th| st_tp::<8, 0, Knuth, false>(N, 18, th, OPS, 1));
    row("write", "versioned-notick", |th| tp::<NoTick>(N, th, OPS, 1));
    for k in [16, 18, 20] {
        row("write", &format!("**stripes 2^{k}**"), |th| st_tp::<8, 0, Knuth, true>(N, k, th, OPS, 1));
    }
    println!("\nRead cost per thread relative to a baseline (ns/op ratio; rule 2: stripes <= 3x relaxed-atomic):\n");
    println!("| reads | over | 1 | 2 | 4 | 8 | 16 |");
    println!("|---|---|---:|---:|---:|---:|---:|");
    let ratio = |name: &str, over: &str, a: &[f64; 5], b: &[f64; 5]| {
        print!("| {name} | {over} |");
        for j in 0..5 {
            print!(" {:.2}x |", a[j] / b[j]);
        }
        println!();
    };
    ratio("versioned", "relaxed-atomic", &versioned, &relaxed);
    for (k, s) in &stripes {
        ratio(&format!("stripes 2^{k}"), "relaxed-atomic", s, &relaxed);
    }
    for (k, s) in &stripes {
        ratio(&format!("stripes 2^{k}"), "relaxed-object", s, &object);
    }
}

fn bench_global_binding() {
    const OPS: u64 = 1 << 22;
    println!("\n## (6c) global-binding pattern: 16 threads, 1 000 locations, 1 write per 10 000 reads\n");
    println!("| orecs | locations | aggregate Mops/s | ns/op per thread |");
    println!("|---|---|---:|---:|");
    let pr = |name: &str, layout: &str, s: f64| println!("| {name} | {layout} | {:.0} | {:.2} |", mops(s, OPS * 16), ns(s, OPS));
    pr("relaxed-atomic", "1 000 cells", tp::<Relaxed64>(1000, 16, OPS, 10_000));
    pr("versioned", "1 000 cells", tp::<VersionedCell>(1000, 16, OPS, 10_000));
    pr("inline orec (the fallback)", "1 000 bindings `{KEY, VALUE, OREC}`", tp::<InlineBinding>(1000, 16, OPS, 10_000));
    pr("relaxed-object", "1 000 bindings `{KEY, VALUE}`", st_tp::<2, 1, Knuth, false>(1000, 18, 16, OPS, 10_000));
    for k in [16, 18, 20] {
        pr(&format!("**stripes 2^{k}**"), "1 000 bindings `{KEY, VALUE}`", st_tp::<2, 1, Knuth, true>(1000, k, 16, OPS, 10_000));
    }
    pr("stripes 2^18", "125 objects x 8 slots (class-side state)", st_tp::<8, 0, Knuth, true>(1000, 18, 16, OPS, 10_000));
}

/// The 16 KiB pages that the orecs of a space's locations occupy (counted from their addresses).
fn pages_touched<S: Space>(sp: &S) -> usize {
    let pages: std::collections::BTreeSet<usize> =
        (0..sp.locations()).map(|l| sp.orec_at(sp.stripe(l)) as *const AtomicU64 as usize >> 14).collect();
    pages.len()
}

/// (6c') The table size in the global pattern, at 4 threads (P-cores) and at 16 (E-cores included).
fn bench_table_size() {
    const OPS: u64 = 1 << 22;
    println!("\n## (6c') table size in the global-binding pattern: 1 000 bindings, 1 write per 10 000 reads, ns/op per thread\n");
    println!("| orecs | table pages the 1 000 orecs touch (16 KiB) | 4 threads | 16 threads |");
    println!("|---|---:|---:|---:|");
    let row = |name: &str, pages: &str, f: &dyn Fn(usize) -> f64| {
        let (a, b) = (f(4), f(16));
        println!("| {name} | {pages} | {:.2} | {:.2} |", ns(a, OPS), ns(b, OPS));
    };
    row("inline orec binding (the fallback)", "-", &|th| tp::<InlineBinding>(1000, th, OPS, 10_000));
    for k in 14..=20 {
        let pages = pages_touched(&Stripes::<2, 1>::new(1000, k)).to_string();
        row(&format!("stripes 2^{k} ({})", kib(k)), &pages, &|th| st_tp::<2, 1, Knuth, true>(1000, k, th, OPS, 10_000));
    }
    let pages = pages_touched(&Stripes::<2, 1, Direct>::new(1000, 18)).to_string();
    row("stripes-direct 2^18 (probe: mix = h + s)", &pages, &|th| st_tp::<2, 1, Direct, true>(1000, 18, th, OPS, 10_000));
}

/// Runs `f(thread)` on `th` threads under `timed` and sums the counters over every run.
fn tx_timed<F: Fn(usize) -> [u64; 5] + Sync>(th: usize, f: F) -> (f64, [u64; 5]) {
    let stats: Vec<[AtomicU64; 5]> = (0..th).map(|_| std::array::from_fn(|_| AtomicU64::new(0))).collect();
    let s = timed(|| {
        par(th, |t| {
            for (c, v) in stats[t].iter().zip(f(t)) {
                c.fetch_add(v, Relaxed);
            }
        })
    });
    let mut sum = [0u64; 5];
    for st in &stats {
        for (a, c) in sum.iter_mut().zip(st) {
            *a += c.load(Relaxed);
        }
    }
    (s, sum)
}

fn bench_transactions() {
    println!("\n## (6d) transactions of 8 reads / 4 writes (RMW): commits/s, aborts and false aborts\n");
    println!("Aborts from the timed run; true and false aborts from a second, classified run (same configuration), as shares of its commits + aborts.\n");
    println!("| locations | threads | orecs | Mcommits/s | ns/commit (per thread) | aborts | true aborts | false aborts | extensions per commit |");
    println!("|---|---:|---|---:|---:|---:|---:|---:|---:|");
    fn pct(a: u64, b: u64) -> f64 {
        100.0 * a as f64 / b as f64
    }
    fn row<S: Space>(sp: &S, n: usize, th: usize, txns: u64, name: &str) {
        let (s, c) = tx_timed(th, |t| stx_workload::<S, false>(sp, t, txns));
        let (_, d) = tx_timed(th, |t| stx_workload::<S, true>(sp, t, txns));
        let (all, call) = (c[0] + c[1], d[0] + d[1]);
        println!(
            "| {n} | {th} | {name} | {:.2} | {:.0} | {:.2}% | {:.3}% | {:.3}% | {:.3} |",
            mops(s, txns * th as u64), ns(s, txns), pct(c[1], all), pct(d[2], call), pct(d[3], call), c[4] as f64 / c[0] as f64
        );
    }
    for &(n, txns) in &[(1_000_000usize, 1u64 << 17), (1024, 1 << 17)] {
        for th in [1usize, 4, 16] {
            let cs = cells::<VersionedCell>(n);
            let (s, c) = tx_timed(th, |t| {
                let (c, a) = tx_workload(&cs, t, txns);
                [c, a, 0, 0, 0]
            });
            println!(
                "| {n} | {th} | inline, M0 TM (table 3) | {:.2} | {:.0} | {:.2}% | | | |",
                mops(s, txns * th as u64), ns(s, txns), pct(c[1], c[0] + c[1])
            );
            row(&Inline::new(n), n, th, txns, "inline, D.3-D.5 TM");
            for k in [16, 18, 20] {
                row(&Stripes::<8>::new(n, k), n, th, txns, &format!("**stripes 2^{k}**"));
            }
        }
    }
}

/// 16 identity hashes whose slot-0 orecs in a 2^k table lie on one 128-byte line at distinct
/// offsets (`one_line`), or on 16 lines at least two apart.
fn probe_hashes(one_line: bool, k: u32) -> Vec<u32> {
    let mask = (1usize << k) - 1;
    let (orec, line) = (|h: u32| stripe_base(h) & mask, |h: u32| (stripe_base(h) & mask) >> 4);
    let (mut hs, mut out) = (HashStream::new(0xFA15E), Vec::<u32>::new());
    while out.len() < 16 {
        let h = hs.next_hash();
        let ok = match out.first() {
            None => true,
            Some(&f) if one_line => line(h) == line(f) && out.iter().all(|&g| orec(g) != orec(h)),
            Some(_) => out.iter().all(|&g| line(g).abs_diff(line(h)) >= 2),
        };
        if ok {
            out.push(h);
        }
    }
    out
}

fn bench_false_sharing() {
    const OPS: u64 = 1 << 18;
    const TH: [usize; 4] = [2, 4, 8, 16];
    println!("\n## (6e) false-sharing probe: T threads, each writing a location of its own (D.2 write, no tick), ns/write per thread\n");
    println!("| layout (2^18 stripes) | 2 | 4 | 8 | 16 |");
    println!("|---|---:|---:|---:|---:|");
    fn row(name: &str, f: impl Fn(usize) -> f64) {
        print!("| {name} |");
        for &th in &TH {
            print!(" {:.1} |", ns(f(th), OPS));
        }
        println!();
    }
    // Thread t writes slot 0 of object 4t: the values lie 320 bytes apart.
    for one_line in [false, true] {
        let (hs, mut other) = (probe_hashes(one_line, 18), HashStream::new(3));
        let sp = Stripes::<8>::with_hashes((0..64).map(|o| if o % 4 == 0 { hs[o / 4] } else { other.next_hash() }), 18);
        let (objs, orecs, clock) = sp.parts();
        let name = if one_line {
            "stripes: private value lines, all T orecs on one line"
        } else {
            "stripes: private value lines, private orec lines"
        };
        row(name, |th| {
            timed(|| par(th, |t| for i in 0..OPS { Stripes::<8>::write_obj(orecs, black_box(&objs[4 * t]), 0, i, clock) }))
        });
    }
    let sp = Stripes::<16>::with_hashes([HashStream::new(4).next_hash()], 18);
    let (objs, orecs, clock) = sp.parts();
    row("stripes: one 16-slot object, thread t writes slot t (value and orec lines shared)", |th| {
        timed(|| par(th, |t| for i in 0..OPS { Stripes::<16>::write_obj(orecs, black_box(&objs[0]), t, i, clock) }))
    });
    let padded: Vec<Padded<VersionedCell>> = (0..16).map(|_| Padded(VersionedCell::new(0))).collect();
    row("inline cells (versioned-notick): private lines", |th| {
        timed(|| par(th, |t| for i in 0..OPS { black_box(&padded[t].0).write_notick(i, t as u64 + 1) }))
    });
    let adjacent: Vec<VersionedCell> = (0..16).map(|_| VersionedCell::new(0)).collect();
    row("inline cells (versioned-notick): adjacent, 8 per line", |th| {
        timed(|| par(th, |t| for i in 0..OPS { black_box(&adjacent[t]).write_notick(i, t as u64 + 1) }))
    });
}

// ─────────────────── diagnostic: who sets the 16-thread time (`cargo run --release -- diag`) ───────────────────
#[cfg(target_os = "macos")]
mod cpu {
    unsafe extern "C" {
        fn pthread_cpu_number_np(cpu_number_out: *mut usize) -> i32;
        fn pthread_set_qos_class_self_np(qos_class: u32, relative_priority: i32) -> i32;
    }
    /// The CPU the calling thread runs on (macOS 11+).
    pub fn current() -> usize {
        let mut n = usize::MAX;
        // SAFETY: the call writes one `size_t` through a valid pointer.
        unsafe { pthread_cpu_number_np(&mut n) };
        n
    }
    /// The CPUs a background-QoS thread runs on: macOS keeps such threads on the E-cores.
    pub fn e_cores() -> std::collections::BTreeSet<usize> {
        std::thread::spawn(|| {
            // SAFETY: QOS_CLASS_BACKGROUND (0x09) for the calling thread, relative priority 0.
            unsafe { pthread_set_qos_class_self_np(0x09, 0) };
            let (mut seen, t) = (std::collections::BTreeSet::new(), std::time::Instant::now());
            while t.elapsed() < std::time::Duration::from_millis(300) {
                seen.insert(current());
                std::hint::black_box((0..10_000u64).sum::<u64>());
            }
            seen
        })
        .join()
        .unwrap()
    }
}

/// `par` with, per worker, its start and end (seconds after a common origin taken before the
/// threads are spawned) and the CPU it ended on; also the main thread's start, which `par` uses.
#[cfg(target_os = "macos")]
fn par_each<F: Fn(usize) + Sync>(n: usize, f: F) -> (f64, f64, Vec<(f64, f64, usize)>) {
    let b = Barrier::new(n + 1);
    let origin = Instant::now();
    let mut start = 0.0;
    let each = thread::scope(|s| {
        let hs: Vec<_> = (0..n)
            .map(|t| {
                let (b, f) = (&b, &f);
                s.spawn(move || {
                    b.wait();
                    let t0 = origin.elapsed().as_secs_f64();
                    f(t);
                    (t0, origin.elapsed().as_secs_f64(), cpu::current())
                })
            })
            .collect();
        b.wait();
        start = origin.elapsed().as_secs_f64();
        hs.into_iter().map(|h| h.join().unwrap()).collect::<Vec<_>>()
    });
    (start, origin.elapsed().as_secs_f64(), each)
}

/// (6c'') The 16-thread global pattern run by run, against the harness's wall time: the workers'
/// own times, their start skew, and the main thread's start, all per op of one thread.
#[cfg(target_os = "macos")]
pub fn diag() {
    const OPS: u64 = 1 << 22;
    let e = cpu::e_cores();
    println!("\n## (6c'') the 16-thread global-binding pattern run by run (1 000 locations, 1 write per 10 000 reads)\n");
    println!("CPUs a background-QoS thread ran on: {e:?}. Per run, in ns per op of one thread: `wall` as M0's `par` measured it (main thread's start to the last join) / `span`, which `par` now returns (earliest worker start to latest worker end) / own time of the median and of the slowest worker / start skew (latest minus earliest worker start) / main thread's start minus the earliest worker start.\n");
    println!("| layout | wall | span | median worker | slowest worker | start skew | main starts after first worker |");
    println!("|---|---|---|---|---|---|---|");
    let row = |name: &str, f: &(dyn Fn(usize) + Sync)| {
        let mut cols: [Vec<String>; 6] = Default::default();
        for _ in 0..8 {
            let (main, end, each) = par_each(16, f);
            let first = each.iter().map(|w| w.0).fold(f64::INFINITY, f64::min);
            let last = each.iter().map(|w| w.0).fold(f64::NEG_INFINITY, f64::max);
            let latest_end = each.iter().map(|w| w.1).fold(f64::NEG_INFINITY, f64::max);
            let mut own: Vec<f64> = each.iter().map(|w| w.1 - w.0).collect();
            let slowest = own.iter().cloned().fold(0.0, f64::max);
            let vals = [end - main, latest_end - first, median(&mut own), slowest, last - first, main - first];
            for (c, v) in cols.iter_mut().zip(vals) {
                c.push(format!("{:.2}", ns(v, OPS)));
            }
        }
        println!("| {name} | {} |", cols.map(|c| c.join(" ")).join(" | "));
    };
    let relaxed = cells::<Relaxed64>(1000);
    row("relaxed-atomic cells", &|t| workload::<Relaxed64>(&relaxed, t, OPS, 10_000));
    let cells_v = cells::<VersionedCell>(1000);
    row("versioned cells", &|t| workload::<VersionedCell>(&cells_v, t, OPS, 10_000));
    let inline = cells::<InlineBinding>(1000);
    row("inline-orec bindings (the fallback)", &|t| workload::<InlineBinding>(&inline, t, OPS, 10_000));
    let bindings = Stripes::<2, 1>::new(1000, 18);
    row("stripes 2^18, 1 000 bindings", &|t| stripe_workload::<2, 1, Knuth, true>(&bindings, t, OPS, 10_000));
    let objects = Stripes::<8>::new(1000, 18);
    row("stripes 2^18, 125 objects x 8 slots", &|t| stripe_workload::<8, 0, Knuth, true>(&objects, t, OPS, 10_000));
}

pub fn bench() {
    println!("\n# (6) Striped orecs (WS-T2.0, ADR-019 D.1)\n");
    println!("Objects: H0, H1, 8 slots (80 bytes); bindings: H0, H1, KEY, VALUE (32 bytes). Tables: 2^16 = {}, 2^18 = {}, 2^20 = {}.", kib(16), kib(18), kib(20));
    bench_single_threaded();
    bench_memory_resident();
    bench_global_binding();
    bench_table_size();
    bench_transactions();
    bench_false_sharing();
}

// ───────────────────────────────────── sanity tests ─────────────────────────────────────
/// Two locations: `x` = slot 0 of object 0 and `y` = slot 0 of object 4 (separate value lines).
/// `shared` gives object 4 object 0's identity hash, so `x` and `y` take one stripe.
fn two_locations(shared: bool, seed: u64) -> (Stripes<8>, usize, usize) {
    let mut hs = HashStream::new(seed);
    let mut hashes: Vec<u32> = (0..8).map(|_| hs.next_hash()).collect();
    if shared {
        hashes[4] = hashes[0];
    }
    let sp = Stripes::<8>::with_hashes(hashes, 18);
    let (x, y) = (0, 4 * 8);
    assert_eq!(sp.stripe(x) == sp.stripe(y), shared);
    (sp, x, y)
}

/// M0's strong-isolation test (spec 3.4) over two striped locations: 8 writers commit
/// `x += d, y -= d` with the D.3-D.5 TM, 8 readers read x then y ordinarily and count a pair when
/// x's stripe is unchanged after y was read. `torn`: one writer that stores both values without
/// holding the stripes, then advances them (negative control).
pub fn stripe_isolation(shared: bool, torn: bool, dur: Duration) -> (u64, u64, u64) {
    let (sp, x, y) = two_locations(shared, 0x150);
    let stop = AtomicBool::new(false);
    let (violations, pairs, commits) = (AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0));
    thread::scope(|s| {
        for t in 0..if torn { 1 } else { 8 } {
            let (sp, stop, commits) = (&sp, &stop, &commits);
            s.spawn(move || {
                let (mut tx, mut r, mut fresh) = (STx::new(sp), seed(t), true);
                while !stop.load(Relaxed) {
                    let d = (next(&mut r) & 0xff) as i64;
                    if torn {
                        let (a, b) = (space_read(sp, x).0 as i64 + d, space_read(sp, y).0 as i64 - d);
                        sp.value(x).store(a as u64, Relaxed);
                        sp.value(y).store(b as u64, Relaxed);
                        let wv = sp.clock().fetch_add(1, SeqCst) + 1;
                        for l in [x, y] {
                            sp.orec_at(sp.stripe(l)).store(wv, SeqCst);
                        }
                        commits.fetch_add(1, Relaxed);
                        continue;
                    }
                    if fresh {
                        tx.new_transaction(t);
                    }
                    tx.begin();
                    let ok = (|| {
                        let (a, b) = (tx.read(x)? as i64, tx.read(y)? as i64);
                        tx.write(x, (a + d) as u64);
                        tx.write(y, (b - d) as u64);
                        tx.commit()
                    })();
                    fresh = ok.is_ok();
                    if fresh {
                        commits.fetch_add(1, Relaxed);
                    }
                }
            });
        }
        for _ in 0..8 {
            s.spawn(|| {
                let (mut v, mut p) = (0, 0);
                while !stop.load(Relaxed) {
                    let (a, vx) = space_read(&sp, x);
                    let b = space_read(&sp, y).0;
                    if sp.orec_at(sp.stripe(x)).load(SeqCst) == vx {
                        p += 1;
                        v += (a as i64 + b as i64 != 0) as u64;
                    }
                }
                violations.fetch_add(v, Relaxed);
                pairs.fetch_add(p, Relaxed);
            });
        }
        thread::sleep(dur);
        stop.store(true, Relaxed);
    });
    let (a, b) = (sp.value(x).load(SeqCst) as i64, sp.value(y).load(SeqCst) as i64);
    assert!(torn || a + b == 0, "writers themselves broke the invariant");
    (violations.load(Relaxed), pairs.load(Relaxed), commits.load(Relaxed))
}

/// M0's store-buffering litmus (spec 3.3) with D.2's ordinary accesses over two striped
/// locations; `shared`: both on one stripe. Returns the rounds in which both reads were stale.
pub fn stripe_sb(iters: usize, shared: bool) -> usize {
    let (sp, x, y) = two_locations(shared, 0x5B);
    let gate = AtomicU64::new(0);
    let run = |me: usize| -> Vec<u64> {
        let (mine, other) = if me == 0 { (x, y) } else { (y, x) };
        let mut seen = Vec::with_capacity(iters);
        for i in 0..iters as u64 {
            gate.fetch_add(1, AcqRel);
            while gate.load(Acquire) < 2 * (i + 1) {
                spin_loop()
            }
            space_write(&sp, mine, i + 1);
            seen.push(space_read(&sp, other).0);
        }
        seen
    };
    let (a, b) = thread::scope(|s| {
        let h = s.spawn(|| run(0));
        let b = run(1);
        (h.join().unwrap(), b)
    });
    (0..iters).filter(|&i| a[i] <= i as u64 && b[i] <= i as u64).count()
}

pub fn sanity() {
    println!("\n## (6f) stripe sanity tests (also run by `cargo test --release`)\n");
    for shared in [false, true] {
        let (v, p, c) = stripe_isolation(shared, false, Duration::from_millis(500));
        let what = if shared { "x and y on one stripe" } else { "x and y on two stripes" };
        println!("- strong isolation over stripes, {what} (8 tx writers, 8 ordinary readers, 500 ms): {v} torn pairs in {p} consistent pairs, {c} commits -> {}", if v == 0 { "PASS" } else { "FAIL" });
    }
    for shared in [false, true] {
        let (v, p, c) = stripe_isolation(shared, true, Duration::from_millis(200));
        let what = if shared { "one stripe" } else { "two stripes" };
        println!("- negative control, {what} (1 writer bypassing the stripes): {v} torn pairs in {p} pairs, {c} writes -> {}", if v > 0 { "harness detects torn publication" } else { "WARNING: harness saw nothing" });
    }
    let n = 200_000;
    let (two, one) = (stripe_sb(n, false), stripe_sb(n, true));
    println!("- SC store-buffering litmus over stripes ({n} rounds): two stripes both-stale = {two}, one stripe both-stale = {one} -> {}", if two == 0 && one == 0 { "PASS" } else { "FAIL" });
    assert!(two == 0 && one == 0, "SC litmus over stripes failed");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stripe_encoding_and_index_distribution() {
        // The table: 2^k orecs from a 128-byte aligned start, every one Unlocked(0), the index mod 2^k.
        for k in [16, 18, 20] {
            let t = StripeTable::new(k);
            assert_eq!((t.len(), t.base.as_ptr() as usize % 128), (1 << k, 0));
            assert!((0..t.len()).all(|i| t.orec(i).load(Relaxed) == UNLOCKED));
            assert!(std::ptr::eq(t.orec(t.len() + 5), t.orec(5)));
        }
        // A stripe carries M0's orec words.
        let t = StripeTable::new(16);
        let o = t.orec(77);
        assert_eq!(lock_orec(o, tx_locked(42)), UNLOCKED);
        assert_eq!((tag(o.load(Relaxed)), o.load(Relaxed) & PAYLOAD), (TXLOCKED, 42));
        o.store(granted(7), Relaxed);
        assert_eq!(tag(o.load(Relaxed)), GRANTED);
        o.store(123, Relaxed);
        assert_eq!(tag(o.load(Relaxed)), UNLOCKED);
        // mix: consecutive slots take consecutive orecs; an object's slots never share a stripe,
        // under the design and both probes.
        let mut hs = HashStream::new(1);
        for _ in 0..10_000 {
            let h = hs.next_hash();
            for k in [16, 18, 20] {
                let m = (1usize << k) - 1;
                for s in 0..8 {
                    assert_eq!(Knuth::mix(h, s) & m, (Knuth::mix(h, 0) + s) & m);
                }
                for f in [Scatter::mix, Direct::mix] {
                    let mut sc: Vec<usize> = (0..8).map(|s| f(h, s) & m).collect();
                    sc.sort_unstable();
                    sc.dedup();
                    assert_eq!(sc.len(), 8);
                }
            }
        }
        // Distribution: 2^22 identity hashes, one slot, over 2^16, 2^18 and 2^20 stripes; the
        // chi-square statistic stays within 6 standard deviations of its degrees of freedom.
        for k in [16u32, 18, 20] {
            let mut c = vec![0u32; 1 << k];
            let mut hs = HashStream::new(k as u64);
            for _ in 0..1 << 22 {
                c[Knuth::mix(hs.next_hash(), 1) & ((1 << k) - 1)] += 1;
            }
            let lambda = (1u64 << 22) as f64 / (1u64 << k) as f64;
            let chi2: f64 = c.iter().map(|&x| (x as f64 - lambda).powi(2) / lambda).sum();
            let df = ((1u64 << k) - 1) as f64;
            assert!((chi2 - df).abs() < 6.0 * (2.0 * df).sqrt(), "2^{k}: chi2 {chi2} for {df} degrees of freedom");
        }
        // The (6d) objects: 1 000 000 locations over 2^18 stripes, about 3.8 per stripe; the
        // fullest stripe stays near the Poisson tail (P(>= 18) per stripe is about 1e-6).
        let sp = Stripes::<8>::new(1_000_000, 18);
        let mut c = vec![0u32; 1 << 18];
        for l in 0..sp.locations() {
            c[sp.stripe(l)] += 1;
        }
        let max = *c.iter().max().unwrap();
        assert!(max < 20, "fullest stripe covers {max} locations");
    }

    #[test]
    fn stripe_commit_whose_write_set_shares_a_stripe() {
        // Objects 0 and 1 share an identity hash, so slot 2 of both takes one stripe.
        let mut hs = HashStream::new(7);
        let h = hs.next_hash();
        let sp = Stripes::<8>::with_hashes([h, h, hs.next_hash()], 16);
        let (a, b, c) = (2, 8 + 2, 16 + 5);
        assert!(sp.stripe(a) == sp.stripe(b) && sp.stripe(a) != sp.stripe(c));
        let ab = sp.orec_at(sp.stripe(a));
        let mut tx = STx::new(&sp);
        // Both written locations on one stripe: locked once, released once above its version.
        tx.new_transaction(0);
        tx.begin();
        let (va, vb) = (tx.read(a).unwrap(), tx.read(b).unwrap());
        tx.write(a, va + 1);
        tx.write(b, vb + 10);
        let (before, clock) = (ab.load(SeqCst), sp.clock().load(SeqCst));
        tx.commit().unwrap();
        assert_eq!(tx.locked.len(), 1, "the shared stripe is locked once");
        assert_eq!((space_read(&sp, a).0, space_read(&sp, b).0), (1, 10));
        let after = ab.load(SeqCst);
        assert!(tag(after) == UNLOCKED && after > before && after == clock + 1);
        // A read-set stripe this commit locks validates against the version it remembered.
        tx.new_transaction(0);
        tx.begin();
        assert_eq!(tx.read(a).unwrap(), 1);
        tx.write(b, 99);
        tx.commit().unwrap();
        assert_eq!(space_read(&sp, b).0, 99);
        // A false conflict: an ordinary write to b advances a's stripe; the commit aborts, nothing
        // is written, c's stripe is restored, and the ground truth calls the abort false.
        tx.new_transaction(0);
        tx.begin();
        let va = tx.read(a).unwrap();
        tx.write(c, 5);
        let oc = sp.orec_at(sp.stripe(c)).load(SeqCst);
        space_write(&sp, b, 7);
        assert!(tx.commit().is_err());
        assert_eq!((space_read(&sp, c), sp.orec_at(sp.stripe(c)).load(SeqCst)), ((0, oc), oc));
        assert!(!truly(&sp, &tx, &[a], &[va]));
        // A true conflict: an ordinary write to a itself.
        tx.begin();
        let va = tx.read(a).unwrap();
        tx.write(c, 6);
        space_write(&sp, a, va + 1);
        assert!(tx.commit().is_err());
        assert!(truly(&sp, &tx, &[a], &[va]));
        assert_eq!((tx.commits, tx.aborts), (2, 2));
    }

    #[test]
    fn stripe_lazy_clock_extension_and_read_only_commit() {
        let sp = Stripes::<8>::new(64, 16);
        let (a, b) = (3, 40);
        let mut tx = STx::new(&sp);
        tx.new_transaction(0);
        tx.begin();
        assert_eq!(tx.read(a).unwrap(), 0);
        // An ordinary write does not tick: it releases b's stripe above the clock.
        let clock = sp.clock().load(SeqCst);
        space_write(&sp, b, 9);
        let vb = sp.orec_at(sp.stripe(b)).load(SeqCst);
        assert!(sp.clock().load(SeqCst) == clock && vb > clock);
        // The transactional read of b extends: the sample raises the clock to b's version first.
        assert_eq!(tx.read(b).unwrap(), 9);
        assert_eq!((tx.extensions, tx.rv, sp.clock().load(SeqCst)), (1, vb, vb));
        // A read-only commit takes no lock and no tick.
        let (clock, oa, ob) = (sp.clock().load(SeqCst), sp.orec_at(sp.stripe(a)).load(SeqCst), vb);
        tx.commit().unwrap();
        assert_eq!((sp.clock().load(SeqCst), sp.orec_at(sp.stripe(a)).load(SeqCst)), (clock, oa));
        assert_eq!(sp.orec_at(sp.stripe(b)).load(SeqCst), ob);
        // A stale read set fails the extension: the attempt retries.
        tx.new_transaction(0);
        tx.begin();
        tx.read(a).unwrap();
        space_write(&sp, a, 1);
        space_write(&sp, b, 2);
        assert!(tx.read(b).is_err() && tx.aborts == 1 && tx.current == Some((b, 2)));
        assert!(truly(&sp, &tx, &[a], &[0]));
    }

    #[test]
    fn stripe_commit_settles_held_stripes_by_age() {
        let sp = Stripes::<8>::new(64, 16);
        let a = 5;
        let orec = sp.orec_at(sp.stripe(a));
        let mut tx = STx::new(&sp);
        // The younger commit meets the older one's lock: it releases what it locked and retries.
        tx.age = 1000;
        tx.begin();
        tx.write(a, 1);
        let old = lock_orec(orec, tx_locked(10));
        assert!(tx.commit().is_err());
        assert_eq!(tx.held, Some((sp.stripe(a), tx_locked(10))));
        orec.store(old, SeqCst);
        // The older commit meets the younger one's lock: it waits for the release, then commits.
        tx.age = 10;
        tx.begin();
        tx.write(a, 2);
        let old = lock_orec(orec, tx_locked(1000));
        thread::scope(|s| {
            s.spawn(|| {
                thread::sleep(Duration::from_millis(20));
                orec.store(old, SeqCst);
            });
            assert!(tx.commit().is_ok());
        });
        assert_eq!(space_read(&sp, a).0, 2);
    }

    #[test]
    fn stripe_sc_store_buffering_never_both_stale() {
        assert_eq!((stripe_sb(100_000, false), stripe_sb(100_000, true)), (0, 0));
    }

    #[test]
    fn stripe_strong_isolation_holds() {
        for shared in [false, true] {
            let (v, p, c) = stripe_isolation(shared, false, Duration::from_millis(300));
            assert!(p > 0 && c > 0, "test did not exercise anything (pairs {p}, commits {c})");
            assert_eq!(v, 0, "ordinary readers observed partial publication over stripes (shared {shared})");
        }
    }

    #[test]
    fn stripe_strong_isolation_harness_detects_torn_publication() {
        for shared in [false, true] {
            let (v, ..) = stripe_isolation(shared, true, Duration::from_millis(300));
            assert!(v > 0, "negative control saw no torn pair (shared {shared}): the harness proves nothing");
        }
    }
}
