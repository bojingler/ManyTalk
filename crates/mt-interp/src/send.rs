//! Sends: method lookup through class objects, the method cache with its code-modification
//! epoch, primitive dispatch, `doesNotUnderstand:` and method activation. Inside a transaction's
//! attempt the send compares the attempt's code epoch before the lookup (ADR-019 B.10) and
//! applies the effect gate before a primitive runs (H.1); ordinary execution's send does neither
//! (C.1).
//!
//! **A send to a stand-in** (ADR-T01 D.2; the decision T10; slice tessera-hood-standin): a
//! receiver whose H0 has `REMOTE` — tested on the word the receiver's class is read from, so that
//! any other receiver pays one bit test — has its selector looked up in the stand-ins' protocol,
//! the own method dictionary of `RemoteStandIn` (well-known class 77), with no walk to a
//! superclass and cached under `RemoteStandIn`'s class index as any lookup is under its class's;
//! a hit runs the method with the stand-in as receiver, a miss sends
//! `remoteForward:arguments:to:` to the stand-in's own class with the selector, a fresh `Array`
//! of the arguments and the stand-in (`Interpreter::remote_forward`): no `Message`, no
//! `doesNotUnderstand:`. A lookup whose cache key is `RemoteStandIn`'s index is the protocol's
//! own whatever path fills it, so no other entry can stand for it. Since the merge of WS-J1b the
//! check is `send_prelude`'s, which the JIT's send helper goes through too, and no compiled inline
//! cache serves a stand-in: `REMOTE` is `Header0::SEND_PRELUDE_MASK` (ADR-036's notes of slice
//! WS-J1b, as amended for TESSERA).

use mt_bytecode::layout::method;
use mt_core::Oop;
use mt_core::layout::{class_object, method_dictionary, well_known_classes};
use mt_heap::Heap;
use mt_process::{
    FaultCompletion, Frame, FrameKind, Marker, NativeKind, Process, RetryWait, WaitReason,
};

use mt_authority::Plain;

use crate::placeholders::{global_names, message_object, primitive_declaration};
use crate::primitives::{PrimCall, PrimResult, PrimitiveEntry, TxClass};
use crate::runtime::{require, rt_bytes, rt_int, rt_set_slot_as, rt_slot};
use crate::transactions::{InAttempt, Level0, Level0Chain, Mode, PlainLowLatency, Speculative};
use crate::{Interpreter, Step, VmError};

/// What [`Interpreter::send_prelude`] answers: the class a send looks its method up in, and
/// whether an inline cache may record the resolution under the receiver's key (ADR-036 B.6; slice
/// WS-J1b).
#[derive(Clone, Copy, Debug)]
pub(crate) struct SendTarget {
    /// The lookup class.
    pub(crate) class: Oop,
    /// Whether the receiver needed nothing before the lookup.
    pub(crate) cacheable: bool,
    /// Whether the receiver is a stand-in (ADR-T01 D.2; H0's `REMOTE`, a bit of
    /// `Header0::SEND_PRELUDE_MASK`): its class is then the stand-ins' protocol, and a miss
    /// forwards ([`Interpreter::remote_forward`]) instead of `doesNotUnderstand:`.
    pub(crate) remote: bool,
}

/// What a method's `PRIMITIVE` header resolved to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolved {
    /// No primitive: run the body.
    Body,
    /// A marker primitive: always fails, stamps the activation with this marker.
    Marker(Marker),
    /// Index into the primitive table.
    Primitive(u16),
    /// A primitive name the table does not know: behaves as an always-failing primitive.
    Unknown,
}

#[derive(Clone, Copy, Debug)]
struct CacheEntry {
    class: u32,
    selector: Oop,
    method: Oop,
    resolved: Resolved,
    epoch: u64,
}

/// The method cache's sets (ADR-026 B.5 as amended for 0.7.0, D153; slice WS-SC1).
pub(crate) const CACHE_SETS: usize = 1024;
/// The ways of a set: two entries, one 64-byte line ([`CacheSet`]).
pub(crate) const CACHE_WAYS: usize = 2;
/// The cache's slots, sets × ways: set `s` holds slots `2s` and `2s + 1`, and restricted Level 0's
/// summary byte and record index live per slot beside its entry.
pub(crate) const CACHE_SLOTS: usize = CACHE_SETS * CACHE_WAYS;

// One LRU bit names one of two ways, and a set is one line; the sets' mask needs a power of two.
const _: () =
    assert!(CACHE_WAYS == 2 && CACHE_SETS.is_power_of_two() && CACHE_SETS.is_multiple_of(64));
const _: () = assert!(std::mem::size_of::<CacheSet>() == 64);

/// One set of the method cache: its two ways, 32 bytes each (`size_of::<Option<CacheEntry>>()`,
/// the `Option` taking a niche of [`Resolved`]), aligned so that a lookup reads one line.
#[derive(Clone, Copy, Debug, Default)]
#[repr(C, align(64))]
struct CacheSet([Option<CacheEntry>; CACHE_WAYS]);

/// The selector's key `k` in the method cache's index (ADR-026 B.5; slice WS-SC1): its identity
/// hash — for a Symbol its semantic hash, held in `H1` from its completion (ADR-001; ADR-026
/// Found 4), computed from its bytes and the image's hash salt, so the same in every image built
/// with one salt, at every base, at `--gc-frozen-code on` and `off` and after every collection or
/// re-form —: `SharedHeap::ident_hash_inline`, `locate`'s loads of the heap's base and of the
/// space's bump pointer and its two release asserts, then the load of the selector's `H1`. A
/// selector that is no heap reference, which a send can be handed (an actor message's selector
/// slot is read as it is), keys by its bits over 8, as the address index did, since it has no
/// header to read. Always inlined, and the accessor too: x86-64's inliner left this a call of
/// every lookup in 0.2.1 (slice WS-A13.1) and `SharedHeap::header1` one in 0.7.0's first build
/// (WS-SC1's review), where aarch64's inlined both.
#[inline(always)]
pub(crate) fn selector_key(heap: &Heap, selector: Oop) -> u64 {
    if selector.is_reference() {
        u64::from(heap.ident_hash_inline(selector))
    } else {
        selector.raw() >> 3
    }
}

/// The global method cache (ADR-026 B.5 as amended for 0.7.0, the administrator's decision D153;
/// slice WS-SC1): **1 024 sets of two ways**, 2 048 entries of 32 bytes, 64 KiB a worker, every
/// entry stamped with the code-modification epoch it was filled under (ADR-006 hook 8, §28.3),
/// emptied on every collection because selectors and methods are oops.
///
/// - **The index**: the set of `(ClassIndex, selector)` is `(h >> 40) mod 1 024` of the wrapping
///   `h = (class × 0x9E37_79B9_7F4A_7C15 + k) × 0xD6E8_FEB8_6659_FD93`, `k` the selector's
///   identity hash (`selector_key`): one dependent load of the selector's `H1`, where the
///   address index of 0.6.0 and before (`k = selector.raw() >> 3`) loaded nothing. A Symbol's hash
///   is its content's, so which keys share a set no longer follows where the image, the collector
///   or the frozen code region (ADR-033 stage C) places the selectors: 0.6.0's `Plain` loop lost
///   about 13 % at `--gc-frozen-code on` to two of its keys sharing one slot there (D152, WS-PL1).
/// - **The replacement**: a lookup compares the set's first way's tags (class, selector, epoch),
///   then the second's; a fill takes the first empty way — never filled since the last clear, or
///   holding another epoch's entry, which can never hit again — else the least recently used,
///   which one bit per set names, written on a hit only when it changes: a loop whose keys keep
///   to one way of each set writes nothing, while two keys of one set used in turn — the `Plain`
///   loop's `removeFirst` and `isEmpty` where they share a set — write it at every hit. Two keys
///   of one set therefore never evict each other; a third evicts the one used longest ago.
/// - **Why** (ADR-026 B.5's counts, WS-P4.1 in 0.2.1 and WS-SC1 on 0.6.0's image): the reference
///   suite's misses fall about fivefold against the 1 024 direct-mapped entries, the identity index
///   within 10 % of the address index's at this geometry, the least recently filled way more than
///   2 % above the least recently used. A miss's lookup and fill are out of line and cold, so
///   that a send's hit path is the key, the set's line and its tags.
///
/// **Restricted Level 0's summary byte** (ADR-022 B.1, C.1; slice WS-L1.1): B.1's parallel array
/// of a byte a slot beside the entries rather than a field of `CacheEntry`, whose 32 bytes stay as
/// they are — allocated at the worker's first `Level0` consideration, empty otherwise, reset to
/// `SUMMARY_UNKNOWN` when its entry is filled and emptied with the cache, so that
/// a flag-off session's fill pays one test of an empty vector on the miss path and nothing else.
/// The `Level0` mode reads the byte after its lookup: the common send — a method that may never
/// speculate — costs one bit test (D.6, G.1's `idle` row). Since slice WS-L1.2 a second parallel
/// array names each classified entry's record in the worker's predictor, so that a send of a
/// method the predictor suppresses counts its back-off down on that record without the
/// predictor's lookup, and a method suppressed for ever (until it changes, since slice WS-L2.3) is
/// no candidate at all. Both arrays — and `level0-bound`'s third — are per slot since slice WS-SC1
/// (2 048 bytes and, since slice WS-K82, 8 192 — a `u32` a slot, as the predictor's records may
/// pass 65 536 from 262 145 of the image's methods on; 10 KiB a worker beside the entries' 64 KiB,
/// allocated only when the flag considers a send): a slot's byte belongs to the entry the slot
/// holds, `lookup_cached_at` answers the slot of the hit or the fill, and a lesson learnt on
/// another worker than the issue's finds the method's way of the issue's set by its entry
/// (`level0_follow`, ADR-026 B.5).
///
/// **The byte's packing** (B.1, H.2; slices WS-L1.1 and WS-L1.2; the constants are
/// `mt_interp::level0`'s, crate-private):
///
/// | Bit | Name | Meaning |
/// |---|---|---|
/// | — | `SUMMARY_UNKNOWN` (0) | not classified yet: set at every fill and when the cache is emptied |
/// | 7 | `SUMMARY_KNOWN` | the entry was classified |
/// | 0 | `SUMMARY_CANDIDATE` | worth trying: the summary says `MAY_SPECULATE`, the cost hint holds, and the predictor neither suppresses the method nor has lost its record |
/// | 1 | `SUMMARY_NO_RECEIVER_READ` | B.3's bit: an ordinary receiver is admitted (C.1) |
/// | 2 | `SUMMARY_SUPPRESSED` | the predictor suppresses the method for a count of candidacies (H.2's back-off), `CANDIDATE` clear meanwhile; the countdown is the record's, which the parallel array of record indices names |
/// | 3–6 | — | unused, 0 |
///
/// A send of the `Level0` mode tests `SUMMARY_CANDIDATE | SUMMARY_SUPPRESSED` once; a method the
/// predictor suppresses for ever has neither bit, and costs what a method the summary rejects
/// costs. A site's lesson (ADR-028 J.4 item 1; slice WS-L2.3) leaves the byte alone: the
/// candidacy looks the site up behind its method's record, after the byte said `CANDIDATE`. The
/// predictor's reset forgets every byte (`MethodCache::level0_forget`).
pub struct MethodCache {
    /// The sets, [`CACHE_SETS`] of [`CACHE_WAYS`] entries: set `s`'s way `w` is slot
    /// `s × CACHE_WAYS + w`.
    sets: Box<[CacheSet; CACHE_SETS]>,
    /// One bit per set, set `s` at bit `s % 64` of word `s / 64`: the way a fill of the set takes
    /// when both hold entries of the current epoch — its least recently used. Every fill and
    /// every hit leaves it naming the other way, a hit writing it only when that changes it; a
    /// clear leaves it, since it matters only once both ways have been filled again, and every
    /// fill writes it.
    lru: [u64; CACHE_SETS / 64],
    /// Hits and misses since creation (diagnostics).
    pub hits: u64,
    /// Misses since creation.
    pub misses: u64,
    /// The summary byte of each slot for the `Level0` mode (empty until the first one).
    level0: Vec<u8>,
    /// The index of each classified slot's record in the worker's predictor (slice WS-L1.2;
    /// allocated with `level0`), meaningful while the slot's byte is known; a `u32` since slice
    /// WS-K82, the predictor's records sized from the image (up to 2^18).
    level0_record: Vec<u32>,
}

impl Default for MethodCache {
    fn default() -> Self {
        Self::new()
    }
}

impl MethodCache {
    /// An empty cache.
    pub fn new() -> MethodCache {
        let sets: Box<[CacheSet]> = vec![CacheSet::default(); CACHE_SETS].into_boxed_slice();
        MethodCache {
            sets: sets.try_into().expect("CACHE_SETS sets"),
            lru: [0; CACHE_SETS / 64],
            hits: 0,
            misses: 0,
            level0: Vec::new(),
            level0_record: Vec::new(),
        }
    }

    /// The set of `(class, selector)`, `key` the selector's key ([`selector_key`]): bits 40 to 49
    /// of the mix in [`MethodCache`]'s documentation (ADR-026 B.5).
    #[inline]
    pub(crate) fn set_of(class: u32, key: u64) -> usize {
        let h = u64::from(class)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(key)
            .wrapping_mul(0xD6E8_FEB8_6659_FD93);
        (h >> 40) as usize & (CACHE_SETS - 1)
    }

    /// The set of slot `slot`.
    #[inline]
    pub(crate) fn set_of_slot(slot: usize) -> usize {
        slot / CACHE_WAYS
    }

    /// The way of `set` its LRU bit names.
    #[inline]
    fn lru_way(&self, set: usize) -> usize {
        ((self.lru[set / 64] >> (set % 64)) & 1) as usize
    }

    /// Way `way` of `set` was hit or filled: the bit names the other way, written only when it
    /// named this one.
    #[inline]
    fn touch(&mut self, set: usize, way: usize) {
        if self.lru_way(set) == way {
            self.lru[set / 64] ^= 1 << (set % 64);
        }
    }

    /// The method and the resolved primitive of `(class, selector)` under `epoch`, with the slot
    /// that holds them; `key` the selector's key ([`selector_key`]). The first way's tags are
    /// compared first.
    #[inline]
    pub(crate) fn get(
        &mut self,
        class: u32,
        selector: Oop,
        key: u64,
        epoch: u64,
    ) -> Option<(Oop, Resolved, usize)> {
        let set = Self::set_of(class, key);
        for way in 0..CACHE_WAYS {
            if let Some(e) = self.sets[set].0[way]
                && e.class == class
                && e.selector == selector
                && e.epoch == epoch
            {
                self.hits += 1;
                self.touch(set, way);
                return Some((e.method, e.resolved, set * CACHE_WAYS + way));
            }
        }
        None
    }

    /// The way a fill of `set` under `epoch` takes: the first empty one — never filled since the
    /// last clear, or holding another epoch's entry —, else the least recently used.
    #[inline]
    fn victim(&self, set: usize, epoch: u64) -> usize {
        self.sets[set]
            .0
            .iter()
            .position(|e| e.is_none_or(|e| e.epoch != epoch))
            .unwrap_or_else(|| self.lru_way(set))
    }

    /// Fills `(class, selector)` with its method under `epoch` after a miss (ADR-026 B.5's
    /// replacement), `key` the selector's key ([`selector_key`]), and answers the slot; the slot's
    /// summary byte is unknown again.
    pub(crate) fn put(
        &mut self,
        class: u32,
        selector: Oop,
        key: u64,
        method: Oop,
        resolved: Resolved,
        epoch: u64,
    ) -> usize {
        self.misses += 1;
        let set = Self::set_of(class, key);
        let way = self.victim(set, epoch);
        self.sets[set].0[way] = Some(CacheEntry {
            class,
            selector,
            method,
            resolved,
            epoch,
        });
        self.touch(set, way);
        let slot = set * CACHE_WAYS + way;
        if !self.level0.is_empty() {
            self.level0[slot] = crate::level0::SUMMARY_UNKNOWN;
        }
        slot
    }

    /// Empties the cache.
    pub fn clear(&mut self) {
        self.sets.fill(CacheSet::default());
        self.level0.fill(crate::level0::SUMMARY_UNKNOWN);
    }

    /// Forgets every slot's Level 0 summary byte (ADR-028 R.1, the predictor's reset; slice
    /// WS-L2.3): each entry is classified again at its next `Level0` send, from a fresh record.
    pub(crate) fn level0_forget(&mut self) {
        self.level0.fill(crate::level0::SUMMARY_UNKNOWN);
    }

    /// The `Level0` mode's summary byte of slot `index` (ADR-022 B.1), the parallel arrays
    /// allocated at the first call.
    #[inline]
    pub(crate) fn level0_byte(&mut self, index: usize) -> u8 {
        if self.level0.is_empty() {
            self.level0 = vec![crate::level0::SUMMARY_UNKNOWN; CACHE_SLOTS];
            self.level0_record = vec![0; CACHE_SLOTS];
        }
        self.level0[index]
    }

    /// Records the summary byte of slot `index` and the index of its record in the worker's
    /// predictor (slice WS-L1.2).
    #[inline]
    pub(crate) fn set_level0_byte(&mut self, index: usize, byte: u8, record: usize) {
        if let Some(b) = self.level0.get_mut(index) {
            *b = byte;
            self.level0_record[index] = record as u32;
        }
    }

    /// The index of slot `index`'s record in the worker's predictor (slice WS-L1.2), named when
    /// the slot's entry was classified or suppressed.
    #[inline]
    pub(crate) fn level0_record(&self, index: usize) -> usize {
        self.level0_record[index] as usize
    }

    /// A lesson of the predictor about `method`, sent to an instance of class index `class`,
    /// under `epoch` (ADR-022 H.2; slice WS-L1.2), on the worker that learnt it: when a way of
    /// `set` holds the method's entry for that class under that epoch (ADR-026 B.5: the issue
    /// record names the set, and the observing worker's cache may hold the entry in another way
    /// than the issuing worker's) and it is classified a candidate, its byte follows the record at
    /// `record` — suppressed for a count of candidacies ([`crate::level0::SUMMARY_SUPPRESSED`],
    /// `CANDIDATE` clear), until the method changes (`forever`: neither bit), or a candidate
    /// again. Anything else — no way holding the method's entry, an entry refilled or never
    /// classified — is left alone: its next classification reads the record.
    pub(crate) fn level0_follow(
        &mut self,
        set: usize,
        class: u32,
        method: Oop,
        epoch: u64,
        record: usize,
        suppressed: Option<bool>,
    ) {
        use crate::level0::{SUMMARY_CANDIDATE, SUMMARY_KNOWN, SUMMARY_SUPPRESSED};
        let Some(ways) = self.sets.get(set) else {
            return;
        };
        let Some(way) = ways.0.iter().position(|e| {
            e.is_some_and(|e| e.class == class && e.method == method && e.epoch == epoch)
        }) else {
            return;
        };
        let index = set * CACHE_WAYS + way;
        let Some(byte) = self.level0.get_mut(index) else {
            return;
        };
        if *byte & SUMMARY_KNOWN == 0 || *byte & (SUMMARY_CANDIDATE | SUMMARY_SUPPRESSED) == 0 {
            return;
        }
        *byte &= !(SUMMARY_CANDIDATE | SUMMARY_SUPPRESSED);
        *byte |= match suppressed {
            None => SUMMARY_CANDIDATE,
            Some(false) => SUMMARY_SUPPRESSED,
            Some(true) => 0,
        };
        self.level0_record[index] = record as u32;
    }

    /// Ends slot `index`'s countdown (slice WS-L1.2): `SUMMARY_SUPPRESSED` cleared and
    /// `SUMMARY_CANDIDATE` set again — the predictor's back-off is over.
    #[inline]
    pub(crate) fn level0_unsuppress(&mut self, index: usize) {
        use crate::level0::{SUMMARY_CANDIDATE, SUMMARY_SUPPRESSED};
        if let Some(byte) = self.level0.get_mut(index) {
            *byte = (*byte & !SUMMARY_SUPPRESSED) | SUMMARY_CANDIDATE;
        }
    }

    /// Ends slot `index`'s candidacy until its entry is filled again (slice WS-K69):
    /// `SUMMARY_CANDIDATE` and `SUMMARY_SUPPRESSED` cleared — the method's suppression lasts
    /// until it changes, as [`level0_follow`](Self::level0_follow) makes it for `Some(true)`.
    #[inline]
    pub(crate) fn level0_last(&mut self, index: usize) {
        use crate::level0::{SUMMARY_CANDIDATE, SUMMARY_SUPPRESSED};
        if let Some(byte) = self.level0.get_mut(index) {
            *byte &= !(SUMMARY_CANDIDATE | SUMMARY_SUPPRESSED);
        }
    }
}

/// Pushes the activation of `method` (a `CompiledMethod`) over the receiver and `arity`
/// arguments already on the stack, with `marker`.
pub(crate) fn activate_method(
    interp: &mut Interpreter,
    heap: &Heap,
    process: &mut Process,
    method: Oop,
    arity: usize,
    marker: Marker,
) -> Result<(), VmError> {
    // The measuring build `interp-stats` (slice WS-J0A): an activation.
    #[cfg(feature = "interp-stats")]
    crate::interp_stats::count(crate::interp_stats::Counter::MethodActivations);
    let num_args = rt_int(heap, method, method::NUM_ARGS)?;
    if num_args != arity as i64 {
        return Err(VmError::WrongArity {
            expected: num_args as u16,
            actual: arity as u16,
        });
    }
    let num_temps = rt_int(heap, method, method::NUM_TEMPS)? as u16;
    let bytecodes = rt_slot(heap, method, method::BYTECODES)?;
    let base = process.stack.len() - arity;
    let receiver = process.stack[base - 1];
    let nil = interp.nil;
    for _ in arity..num_temps as usize {
        process.stack.push(nil);
    }
    let mut frame = Frame::new(FrameKind::Method, method, base, num_temps, receiver);
    frame.bytecodes = bytecodes;
    frame.marker = marker;
    process.push_frame(frame);
    Ok(())
}

/// The rows of `TaskScope run:`, `fork:`, `forkAll:`, `join` and the scoped results (ADR-020 H.7):
/// refused inside a transaction by the effect gate with §10.6's reason.
const TASK_SCOPE_PRIMITIVES: [&str; 7] = [
    "scopeRun",
    "scopeFork",
    "scopeJoin",
    "scopeState",
    "scopedResultValue",
    "scopedResultOutcome",
    "scopedResultState",
];

impl Interpreter {
    /// Looks `selector` up in `class` and its superclasses (`class_object::SUPERCLASS`,
    /// `METHOD_DICTIONARY`), uncached.
    pub fn lookup_method(
        &self,
        heap: &Heap,
        class: Oop,
        selector: Oop,
    ) -> Result<Option<Oop>, VmError> {
        let mut c = class;
        while !c.is_null() && c != self.nil {
            if let Some(m) = self.own_method(heap, c, selector)? {
                return Ok(Some(m));
            }
            c = rt_slot(heap, c, class_object::SUPERCLASS)?;
        }
        Ok(None)
    }

    /// The method `class` itself defines for `selector`, if any.
    pub fn own_method(
        &self,
        heap: &Heap,
        class: Oop,
        selector: Oop,
    ) -> Result<Option<Oop>, VmError> {
        let dictionary = rt_slot(heap, class, class_object::METHOD_DICTIONARY)?;
        if dictionary.is_null() || dictionary == self.nil {
            return Ok(None);
        }
        let selectors = rt_slot(heap, dictionary, method_dictionary::SELECTORS)?;
        let size = rt_int(heap, dictionary, method_dictionary::SIZE)? as usize;
        for i in 0..size {
            if rt_slot(heap, selectors, i)? == selector {
                let methods = rt_slot(heap, dictionary, method_dictionary::METHODS)?;
                return Ok(Some(rt_slot(heap, methods, i)?));
            }
        }
        Ok(None)
    }

    /// [`lookup_cached`](Self::lookup_cached) for the `Level0` mode (ADR-022 B.1, C.1): also the
    /// class index of `class` and the slot of the method cache that holds the entry — the hit's,
    /// or the fill's (ADR-026 B.5; slice WS-SC1) —, where the summary byte lives.
    pub(crate) fn lookup_cached_at(
        &mut self,
        heap: &Heap,
        class: Oop,
        selector: Oop,
    ) -> Result<Option<(Oop, Resolved, u32, usize)>, VmError> {
        let key = self.class_index_of_class(heap, class)?.get();
        let k = selector_key(heap, selector);
        let epoch = self.code_epoch();
        if let Some((method, resolved, slot)) = self.cache.get(key, selector, k, epoch) {
            #[cfg(feature = "interp-stats")]
            crate::interp_stats::count(crate::interp_stats::Counter::CacheHits);
            return Ok(Some((method, resolved, key, slot)));
        }
        Ok(self
            .lookup_fill(heap, class, selector, key, k, epoch)?
            .map(|(method, resolved, slot)| (method, resolved, key, slot)))
    }

    /// The uncached lookup a cache fill makes under `key`, the class index of `class`: `class`
    /// and its superclasses ([`lookup_method`](Self::lookup_method)), but the own method
    /// dictionary alone when `key` is `RemoteStandIn`'s (ADR-T01 D.2: a stand-in inherits
    /// nothing). A property of the key, so no path — a super send to `RemoteStandIn`, an instance
    /// of it — fills the protocol's entries with an inherited method; the test runs on a miss only.
    #[inline]
    fn lookup_for_fill(
        &self,
        heap: &Heap,
        class: Oop,
        key: u32,
        selector: Oop,
    ) -> Result<Option<Oop>, VmError> {
        if self
            .well_known_class(well_known_classes::REMOTE_STAND_IN)
            .is_some_and(|protocol| protocol.get() == key)
        {
            return self.own_method(heap, class, selector);
        }
        self.lookup_method(heap, class, selector)
    }

    /// The class a send to `receiver` without a lookup class looks its selector up in, and whether
    /// `receiver` is a stand-in (ADR-T01 D.2): a reference's H0 read once — its class index and
    /// its `REMOTE` bit from the word [`class_of`](Self::class_of) loads —, the stand-ins'
    /// protocol `RemoteStandIn` for a stand-in, the class of the index otherwise.
    #[inline]
    fn receiver_class(&self, heap: &Heap, receiver: Oop) -> Result<(Oop, bool), VmError> {
        if !receiver.is_reference() {
            return Ok((self.class_of(heap, receiver)?, false));
        }
        let h0 = heap.header0(receiver);
        if h0.remote() {
            return Ok((self.stand_in_protocol(heap)?, true));
        }
        Ok((self.class_object(heap, h0.class_index())?, false))
    }

    /// The class object of the stand-ins' protocol, `RemoteStandIn` (well-known class 77; ADR-T01
    /// D.2), found as `MessageNotUnderstood` is, by its position among the well-known classes.
    #[cold]
    fn stand_in_protocol(&self, heap: &Heap) -> Result<Oop, VmError> {
        let index = self
            .well_known_class(well_known_classes::REMOTE_STAND_IN)
            .ok_or(VmError::MissingClass("RemoteStandIn"))?;
        self.class_object(heap, index)
    }

    /// Cached lookup: the method and its resolved primitive.
    pub(crate) fn lookup_cached(
        &mut self,
        heap: &Heap,
        class: Oop,
        selector: Oop,
    ) -> Result<Option<(Oop, Resolved)>, VmError> {
        let key = self.class_index_of_class(heap, class)?.get();
        let k = selector_key(heap, selector);
        let epoch = self.code_epoch();
        if let Some((method, resolved, _)) = self.cache.get(key, selector, k, epoch) {
            #[cfg(feature = "interp-stats")]
            crate::interp_stats::count(crate::interp_stats::Counter::CacheHits);
            return Ok(Some((method, resolved)));
        }
        Ok(self
            .lookup_fill(heap, class, selector, key, k, epoch)?
            .map(|(method, resolved, _)| (method, resolved)))
    }

    /// A miss of the method cache (ADR-026 B.5; slice WS-SC1): `selector` looked up in `class`
    /// and its superclasses, its primitive resolved, and the entry filled under `epoch` — class
    /// index `key`, selector key `k` ([`selector_key`]) —, with the slot it took; `None` when no
    /// class defines the selector, nothing filled. Out of line and cold, so that the hit path of
    /// [`lookup_cached`](Self::lookup_cached) and [`lookup_cached_at`](Self::lookup_cached_at),
    /// which `send_at::<Plain>` and `send_at::<Level0>` call out of line, is the key, the set's
    /// line and its tags alone.
    #[cold]
    #[inline(never)]
    fn lookup_fill(
        &mut self,
        heap: &Heap,
        class: Oop,
        selector: Oop,
        key: u32,
        k: u64,
        epoch: u64,
    ) -> Result<Option<(Oop, Resolved, usize)>, VmError> {
        // The measuring build `gc-census` (slice WS-R1P.1): a method lookup that fills the cache
        // is counted, its loads apart from execution's (`mt_heap::gc_census::lookup_begins`).
        #[cfg(feature = "gc-census")]
        let _lookup = mt_heap::gc_census::lookup_begins();
        // The measuring build `interp-stats` (slice WS-J0A): a miss.
        #[cfg(feature = "interp-stats")]
        crate::interp_stats::count(crate::interp_stats::Counter::CacheMisses);
        let Some(method) = self.lookup_for_fill(heap, class, key, selector)? else {
            return Ok(None);
        };
        let resolved = self.resolve_primitive(heap, method)?;
        let slot = self.cache.put(key, selector, k, method, resolved, epoch);
        Ok(Some((method, resolved, slot)))
    }

    /// Resolves the `PRIMITIVE` header of `method` against the primitive table.
    pub fn resolve_primitive(&self, heap: &Heap, method: Oop) -> Result<Resolved, VmError> {
        let declaration = rt_slot(heap, method, method::PRIMITIVE)?;
        if declaration.is_null() || declaration == self.nil {
            return Ok(Resolved::Body);
        }
        let name = rt_slot(heap, declaration, primitive_declaration::PLACEHOLDER_NAME)?;
        let bytes = rt_bytes(heap, name)?;
        Ok(match bytes {
            b"unwindMarker" => Resolved::Marker(Marker::Unwind { done: false }),
            b"handlerMarker" => Resolved::Marker(Marker::Handler { active: false }),
            _ => match self.registry.lookup(bytes) {
                Some(id) => Resolved::Primitive(id),
                None => Resolved::Unknown,
            },
        })
    }

    /// Sends `selector` to the receiver below the `arity` arguments on top of the stack, looking
    /// the method up in `lookup_class` (super sends) or the receiver's class, in the mode of the
    /// process (ADR-019 C.1): the entry for the callers that do not know their mode statically
    /// — a primitive that re-dispatches (`perform:`), the signal helpers, a block invocation
    /// that falls back to `value` — which pays one load of `Process.txn`. The bytecode loop and
    /// the native frames send through [`send_in`](Self::send_in) in their own mode.
    pub(crate) fn send(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        selector: Oop,
        arity: usize,
        lookup_class: Option<Oop>,
    ) -> Step {
        // ADR-022 C.4 (slice WS-L1.1): `run_for`'s order. A shell's re-dispatched send — a
        // signal's `signal`, `perform:` — runs under the guards, and a continuation's under the
        // `Level0` gate, so that no primitive is reached past them.
        if process.kind.is_shell() {
            self.send_in::<Speculative>(heap, process, selector, arity, lookup_class)
        } else if process.txn.is_some() {
            self.send_in::<InAttempt>(heap, process, selector, arity, lookup_class)
        } else if self.world.level0() {
            // ADR-037 F.3 (WS-Y2's review, carried by slice WS-Y3): Level 0's modes have no on
            // twin, as `run_level0` asserts.
            assert!(
                !heap.low_latency(),
                "Level 0 with the process-local young space engaged (ADR-037 F.3, J.6)"
            );
            // ADR-028 B.5 (slice WS-L2.1): a process with an open chain sends in its mode.
            if process.level0_chain_open() {
                self.send_in::<Level0Chain>(heap, process, selector, arity, lookup_class)
            } else {
                self.send_in::<Level0>(heap, process, selector, arity, lookup_class)
            }
        } else if heap.low_latency() {
            // ADR-037 F.3 (slice WS-Y2): `Plain`'s on twin under `--low-latency`.
            self.send_in::<PlainLowLatency>(heap, process, selector, arity, lookup_class)
        } else {
            self.send_in::<Plain>(heap, process, selector, arity, lookup_class)
        }
    }

    /// [`send`](Self::send) in mode `M` (ADR-019 C.1): `send_in::<Plain>` calls a primitive's
    /// `fun` with no transaction test at all; `send_in::<InAttempt>` calls its `fun_in_attempt`
    /// when the primitive's behaviour depends on the mode (the reflective and builder stores
    /// through the attempt's undo log, the shared cells through TL2, the observations H.1
    /// refuses for another process), `fun` otherwise. Inside an attempt two checks come first
    /// (WS-T1.3), each compiled away in `Plain`:
    ///
    /// - **B.10** (§28.3, §16.3): before the lookup, the attempt's code epoch against the
    ///   session's (`Interpreter::code_changed`); a code change since the attempt began dooms it,
    ///   and it retries at once (`retry_attempt`, `RetryWait::None`) instead of running a method
    ///   the change installed — every send, `perform:` and every send a native frame makes;
    /// - **the effect gate** (H.1; §16.6, §4.11.5): a primitive of class `Forbidden` or `Staged`
    ///   (`PrimitiveEntry::tx`) signals `TransactionEffectError` before its function runs, its
    ///   receiver and arguments dropped and untouched, whatever it would have done — an
    ///   already-terminal producer, an empty collection, a closed actor (F-34.3-111) —, so that
    ///   refusal never depends on state; a `Staged` one names the staging.
    #[inline]
    pub(crate) fn send_in<M: Mode>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        selector: Oop,
        arity: usize,
        lookup_class: Option<Oop>,
    ) -> Step {
        self.send_at::<M>(heap, process, selector, arity, lookup_class, None)
    }

    /// [`send_in`](Self::send_in) of a `Send` or `SuperSend` instruction at `site` (ADR-022
    /// C.1; slice WS-L1.1): in the `Level0` mode a send resolved to a compiled method without a
    /// primitive is considered for a speculative attempt there (`Interpreter::level0_consider`);
    /// every other mode, and a send a native frame or a primitive makes (`site` `None`), runs
    /// it as `send_in` does. Since slice WS-L1.1 the two Level 0 modes' gates live here too:
    ///
    /// - **`Speculative`** (B.2, C.4): a moved code epoch drops the attempt (`Epoch`) instead of
    ///   retrying it; a primitive runs only through its `fun_speculative` when its row is
    ///   `L0Class::Admitted`, and every other row drops the attempt before it runs (`Guard`, a
    ///   signal's rows `Exception`); `doesNotUnderstand:` drops it (`Exception`); a primitive's
    ///   fatal error drops it (`Pressure`).
    /// - **`Level0`** (E.1): a barrier primitive ([`crate::level0::level0_barrier`]) resolves
    ///   every live slot first — waiting under a `Resend` frame, or abandoned by a rewind — and
    ///   then runs as ordinary execution's.
    pub(crate) fn send_at<M: Mode>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        selector: Oop,
        arity: usize,
        lookup_class: Option<Oop>,
        site: Option<crate::level0::SendSite>,
    ) -> Step {
        // The measuring build `interp-stats` (slice WS-J0A): every send.
        #[cfg(feature = "interp-stats")]
        crate::interp_stats::count(crate::interp_stats::Counter::Sends);
        if M::IN_ATTEMPT && self.code_changed(process) {
            if M::SPECULATIVE {
                return self.level0_drop(heap, process, mt_process::DropCause::Epoch);
            }
            return self.retry_attempt(heap, process, RetryWait::None);
        }
        // D190: `==` and `~~` are the runtime's, answered before the prelude and any lookup.
        if let Some(step) = self.identity_send(heap, process, selector, arity) {
            return step;
        }
        let base = process.stack.len() - arity;
        // ADR-T01 D.2 (T10): the prelude reads the receiver's H0 once, for its class and for
        // `REMOTE`; a stand-in's lookup is the stand-ins' protocol's, a super send's never.
        let (class, remote) = match self.send_prelude(heap, process, arity, lookup_class) {
            Ok(target) => (target.class, target.remote),
            Err(e) => return Step::Error(e),
        };
        let (method, resolved) = if M::LEVEL0 {
            let found = match self.lookup_cached_at(heap, class, selector) {
                Ok(f) => f,
                Err(e) => return Step::Error(e),
            };
            let Some((method, resolved, key, index)) = found else {
                if remote {
                    return self.remote_forward::<M>(heap, process, selector, arity);
                }
                return self.does_not_understand::<M>(heap, process, selector, arity);
            };
            // ADR-022 C.1 (slice WS-L1.1): the candidacy of a `Send` or `SuperSend` resolved to a
            // compiled method without a primitive, in the `Level0` mode alone — one test of the
            // entry's summary byte for a method that may never speculate, and since slice
            // WS-L1.2 for one the predictor suppresses for ever; a method it
            // suppresses for a count of candidacies counts one down (`level0_candidacy`).
            if let Some(site) = site
                && resolved == Resolved::Body
            {
                let mut byte = self.cache.level0_byte(index);
                if byte == crate::level0::SUMMARY_UNKNOWN {
                    byte = self.level0_classify(heap, method, selector, key, index);
                }
                if byte & crate::level0::SUMMARY_CONSIDER != 0
                    && let Some(step) = self.level0_candidacy(
                        heap, process, site, method, selector, key, index, arity, byte,
                    )
                {
                    return step;
                }
            }
            (method, resolved)
        } else {
            let found = match self.lookup_cached(heap, class, selector) {
                Ok(f) => f,
                Err(e) => return Step::Error(e),
            };
            let Some((method, resolved)) = found else {
                if remote {
                    return self.remote_forward::<M>(heap, process, selector, arity);
                }
                return self.does_not_understand::<M>(heap, process, selector, arity);
            };
            (method, resolved)
        };
        self.send_found::<M>(
            heap,
            process,
            selector,
            arity,
            lookup_class,
            base,
            method,
            resolved,
        )
    }

    /// The runtime's identity (the administrator's decision D190): whether `a == b` — the same
    /// word, or two completed values whose representations are identical
    /// (`mt_values::representation_identical`: the same class with identical fields, §1.1–1.2).
    /// What the `identityEqual` primitive answers, and since D190 what every send of `==` answers,
    /// whatever the receiver's class: no method decides it.
    #[inline]
    pub(crate) fn identical(&self, heap: &Heap, a: Oop, b: Oop) -> bool {
        a == b || mt_values::representation_identical(heap, a, b)
    }

    /// `a == b` (`negated`: `a ~~ b`) answered by the runtime as D190 asks, or `None` when an
    /// operand is a deferred reference of Level 0 (ADR-022 D) and the words differ: such a pair
    /// is left to the path that observes it, as it was before D190 (a deferred reference never
    /// reaches here from a send, D.3 resolving every operand first).
    #[inline]
    pub(crate) fn identity_answer(
        &self,
        heap: &Heap,
        a: Oop,
        b: Oop,
        negated: bool,
    ) -> Option<Oop> {
        if a != b && (a.is_deferred() || b.is_deferred()) {
            return None;
        }
        Some(self.boolean(self.identical(heap, a, b) != negated))
    }

    /// The administrator's decision D190 (identity is the VM's): a send of `==` or `~~` with one
    /// argument — the special selector's slow path, a `send` or `superSend` of either, every
    /// `perform:` form, a native frame's send, the JIT's send helper — is answered here, before
    /// the prelude and any lookup, by [`identical`](Self::identical), for every receiver:
    /// a class whose lookup is its own (a stand-in) or that understands neither selector included,
    /// and whatever `Object`'s two methods have become. No class but `Object` may define either
    /// (the policy of both compilers and of `behaviorInstallMethod`), so for every other receiver
    /// this is what the lookup would have found: `Object >> ==`'s primitive, `identityEqual`, and
    /// `Object >> ~~`'s negation of it, each pure (no barrier of Level 0's, admitted in an attempt
    /// of any mode). `Some(Step::Continue)` with the Boolean in place of the receiver and the
    /// argument, as a primitive's return leaves them; `None` for every other send, and for a pair
    /// [`identity_answer`](Self::identity_answer) leaves to the send.
    #[inline(always)]
    pub(crate) fn identity_send(
        &self,
        heap: &Heap,
        process: &mut Process,
        selector: Oop,
        arity: usize,
    ) -> Option<Step> {
        if arity != 1 {
            return None;
        }
        let negated = if selector == self.selectors.identical {
            false
        } else if selector == self.selectors.not_identical {
            true
        } else {
            return None;
        };
        let n = process.stack.len();
        let answer =
            self.identity_answer(heap, process.stack[n - 2], process.stack[n - 1], negated)?;
        process.stack.truncate(n - 2);
        process.stack.push(answer);
        Some(Step::Continue)
    }

    /// What a send does before its lookup (ADR-036's note "For slice J1b"; slice WS-J1b): the
    /// class the method is looked up in — a super send's lookup class, else the receiver's class,
    /// or the stand-ins' protocol for a stand-in (ADR-T01 D.2: `remote`, whose miss forwards) —
    /// and whether an inline cache may record the resolution under the receiver's key. One
    /// function, which the interpreter's send ([`send_at`](Self::send_at)) and the JIT's send
    /// helper ([`send_for_jit`](Self::send_for_jit)), whose answer fills the inline caches, both
    /// go through: whatever a send must do with its receiver before the lookup lands here once,
    /// and a receiver it acts on answers `cacheable: false`, so that no cache's resolution
    /// bypasses it.
    #[inline(always)]
    pub(crate) fn send_prelude(
        &mut self,
        heap: &Heap,
        process: &mut Process,
        arity: usize,
        lookup_class: Option<Oop>,
    ) -> Result<SendTarget, VmError> {
        let base = process.stack.len() - arity;
        let receiver = process.stack[base - 1];
        // ADR-T01 D.2 (T10): a stand-in — H0's `REMOTE`, read with its class index from one word
        // ([`receiver_class`](Self::receiver_class)) — is looked up in the stand-ins' protocol; a
        // super send (a lookup class) never is.
        let (class, remote) = match lookup_class {
            Some(c) => (c, false),
            None => self.receiver_class(heap, receiver)?,
        };
        // A receiver whose header carries a bit this prelude acts on is never cached
        // (`Header0::SEND_PRELUDE_MASK`: on `TESSERA` the stand-in's `REMOTE`, ADR-T01 D.2), a
        // super send's receiver included, so that no inline cache's resolution bypasses the
        // stand-ins' protocol or their forwarding.
        #[allow(clippy::bad_bit_mask)]
        let cacheable = mt_core::Header0::SEND_PRELUDE_MASK == 0
            || !receiver.is_reference()
            || heap.header0(receiver).raw() & mt_core::Header0::SEND_PRELUDE_MASK == 0;
        Ok(SendTarget {
            class,
            cacheable,
            remote,
        })
    }

    /// The JIT's send (ADR-036 A.5, B.6; slice WS-J1b): `send_at::<M>`'s for compiled code of
    /// mode `M` — `Plain`, and since slice WS-J3b1 `InAttempt` (D.3), whose send compares the
    /// attempt's code epoch first and retries the attempt where code changed (ADR-019 B.10), and
    /// whose primitives pass the effect gate and run their `fun_in_attempt` (H.1) —, through the
    /// same prelude, lookup and activation, answering beside its step whether an inline cache may
    /// record the resolution — a compiled method without a primitive or a marker
    /// (`Resolved::Body`), its receiver one the prelude did nothing to.
    pub(crate) fn send_for_jit<M: Mode>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        selector: Oop,
        arity: usize,
        lookup_class: Option<Oop>,
    ) -> (Step, bool) {
        debug_assert!(M::JIT.is_some(), "a compiled mode's send");
        // The measuring build `interp-stats` (slice WS-J0A): every send.
        #[cfg(feature = "interp-stats")]
        crate::interp_stats::count(crate::interp_stats::Counter::Sends);
        // `send_at`'s first test (B.10): the retry answers `Step::ModeSwitch`, which ends the run.
        if M::IN_ATTEMPT && self.code_changed(process) {
            return (self.retry_attempt(heap, process, RetryWait::None), false);
        }
        // D190, as `send_at` answers: no inline cache records the answer (no method was found).
        if let Some(step) = self.identity_send(heap, process, selector, arity) {
            return (step, false);
        }
        let base = process.stack.len() - arity;
        let target = match self.send_prelude(heap, process, arity, lookup_class) {
            Ok(target) => target,
            Err(e) => return (Step::Error(e), false),
        };
        let found = match self.lookup_cached(heap, target.class, selector) {
            Ok(f) => f,
            Err(e) => return (Step::Error(e), false),
        };
        let Some((method, resolved)) = found else {
            // ADR-T01 D.2: a stand-in's miss forwards, as the interpreter's send does.
            if target.remote {
                return (
                    self.remote_forward::<Plain>(heap, process, selector, arity),
                    false,
                );
            }
            return (
                self.does_not_understand::<M>(heap, process, selector, arity),
                false,
            );
        };
        let cacheable = target.cacheable && resolved == Resolved::Body;
        let step = self.send_found::<M>(
            heap,
            process,
            selector,
            arity,
            lookup_class,
            base,
            method,
            resolved,
        );
        (step, cacheable)
    }

    /// The send once its method is found (`send_at`'s rest): a marker method's activation stamped,
    /// a primitive run in mode `M` — or its method activated where it fails —, else the method
    /// activated.
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    fn send_found<M: Mode>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        selector: Oop,
        arity: usize,
        lookup_class: Option<Oop>,
        base: usize,
        method: Oop,
        resolved: Resolved,
    ) -> Step {
        let marker = match resolved {
            Resolved::Body | Resolved::Unknown => Marker::None,
            Resolved::Marker(m) => m,
            Resolved::Primitive(id) => {
                // ADR-037 F.3 (main's ruling on RV-Y2's finding 1; slice WS-Y2): `Plain`'s on
                // twin reads the on twin's table, whose store primitives test the predicate; a
                // constant, so that no twin tests the switch at a call.
                let entry = if M::LOW_LATENCY {
                    self.registry.entry_low_latency(id)
                } else {
                    self.registry.entry(id)
                };
                // The measuring build `interp-stats` (slice WS-J0A): the primitive's call.
                #[cfg(feature = "interp-stats")]
                crate::interp_stats::primitive(id, entry.name);
                // ADR-029 A.2 (`level0-bound`): `g` for a primitive an attempt cannot run.
                #[cfg(feature = "level0-bound")]
                crate::level0_bound::primitive(entry);
                // ADR-022 C.4, B.2 (slice WS-L1.1): inside a speculative attempt a primitive runs
                // only through its third column, and only when its row is admitted; any other
                // ends the attempt before it runs.
                if M::SPECULATIVE && crate::L0Class::of_entry(entry) != crate::L0Class::Admitted {
                    let cause = crate::level0::level0_guard_cause(entry);
                    return self.level0_drop(heap, process, cause);
                }
                // ADR-028 B.5, I.1 (slice WS-L2.1): in the chain a primitive runs only when its
                // effect is pure, an immutable read or a managed read or write and its class is
                // `Transactional` (the block rows of E.1 control flow, as in the `Level0` mode);
                // every other is a barrier: the chain resolved first and the send issued again in
                // the `Level0` mode.
                if M::CHAIN && crate::level0::level0_chain_barrier(entry) {
                    return self.level0_chain_park_send(
                        heap,
                        process,
                        selector,
                        arity,
                        lookup_class,
                        method,
                    );
                }
                // ADR-022 E.1 (slice WS-L1.1): a barrier of the continuation resolves every live
                // slot first (one load while none lives).
                if M::LEVEL0
                    && !M::CHAIN
                    && process.level0.as_ref().is_some_and(|t| t.live() != 0)
                    && crate::level0::level0_barrier(entry)
                {
                    let wait = match self.level0_resolve(heap, process, 0) {
                        crate::level0::Resolution::Proceed => None,
                        crate::level0::Resolution::Rewound => return Step::Continue,
                        crate::level0::Resolution::Wait(slot) => Some(WaitReason::Level0(slot)),
                        // F.4 (slice WS-L1.2): held at a checkpoint the barrier arrives at
                        // before its effect; the re-issued send arrives there again.
                        crate::level0::Resolution::Hold(id) => Some(WaitReason::Checkpoint(id)),
                    };
                    if let Some(wait) = wait {
                        return self.level0_park_send(
                            process,
                            selector,
                            arity,
                            lookup_class,
                            method,
                            wait,
                        );
                    }
                }
                // H.1: refused while an attempt runs (its record exists). Without a record — the
                // rest of the step that ended the attempt, a step whose `Process.txn` a test set
                // by hand — the send is ordinary execution's: an `Error` there finds no boundary
                // to cross, and refusing its default action's `unhandledException` would signal
                // again for ever.
                if M::IN_ATTEMPT
                    && !M::SPECULATIVE
                    && matches!(entry.tx, TxClass::Forbidden | TxClass::Staged)
                    && process.attempt.is_some()
                {
                    return self.refuse_effect(heap, process, selector, base, entry);
                }
                // The primitive may allocate: the method and selector stay reachable (and
                // current) in the scratch holder, which every collection traces.
                let mark = self.scratch.len();
                self.scratch.push(method);
                self.scratch.push(selector);
                let call = PrimCall {
                    name: entry.name,
                    method_slot: mark,
                    selector_slot: mark + 1,
                    base,
                    arity,
                };
                let frames = process.frames.len();
                let fun = if M::SPECULATIVE {
                    entry.fun_speculative.unwrap_or(entry.fun)
                } else if M::IN_ATTEMPT || M::CHAIN {
                    // ADR-028 B.5: the chain's stores reach its access through the mode-generic
                    // `InAttempt` instantiations (ADR-019 C.4).
                    entry.fun_in_attempt.unwrap_or(entry.fun)
                } else {
                    entry.fun
                };
                let (outer_call, stores) = if M::CHAIN {
                    (
                        std::mem::replace(&mut self.level0_chain_call, true),
                        crate::level0_chain::chain_call_begins(process),
                    )
                } else {
                    (false, 0)
                };
                // ADR-037 B.2 (slice WS-Y3): the on twin routes the row by its audit column — an
                // `EscapeArgs` row's receiver and arguments escape, a `Freeze` row freezes the
                // domain and allocates global while it runs; compiled away in every other mode.
                // A safe row's test inline (slice WS-Y7): the column read here, the call made for
                // the other classes alone.
                let safe = entry.escape == crate::primitives::EscapeClass::Safe;
                let blocked = M::LOW_LATENCY
                    && !safe
                    && self.local_before_row(heap, process, entry, base, arity);
                // The retention check of the safe rows (merge gate 3), `MANYTALK_LOCAL_RETAIN=1`:
                // its setting read inline (slice WS-Y7), the check out of line where it is set.
                let retained = if M::LOW_LATENCY && safe && crate::local_route::retention_set() {
                    self.local_retention_before(heap, process, entry, base, arity)
                } else {
                    None
                };
                // ADR-029 A.3 (`level0-bound`): the timed run's flag around the function.
                #[cfg(feature = "level0-bound")]
                crate::level0_bound::prim_begin();
                let result = fun(self, heap, process, &call);
                #[cfg(feature = "level0-bound")]
                crate::level0_bound::prim_end();
                if M::LOW_LATENCY && blocked {
                    heap.local_unblock();
                }
                if M::LOW_LATENCY
                    && let Some(retained) = retained
                {
                    self.local_retention_after(heap, retained);
                }
                let method = self.scratch[mark];
                // ADR-028 B.5 (slice WS-L2.1): a barrier of the chain met inside the function —
                // a refusal meant for a transaction, a conflict, a retry, noted by the faults'
                // paths or flagged by the access itself (the review's finding 1) — is resolved,
                // whatever the function answered. A function that stored nothing and left the
                // receiver and arguments in place (a failure, or the faults' `Continue`) is
                // issued again once the chain is resolved; one that stored before the barrier,
                // or answered anything else, would repeat its own stores (§23.7.3; finding 3):
                // the chain's unreleased segments are recovered from the frontier instead.
                if M::CHAIN {
                    self.level0_chain_call = outer_call;
                    let flagged = std::mem::take(&mut self.level0_chain_fault)
                        | crate::level0_chain::chain_call_flagged(process);
                    if flagged {
                        let selector = self.scratch[mark + 1];
                        self.scratch.truncate(mark);
                        let intact = matches!(
                            result,
                            Ok(PrimResult::Fail | PrimResult::Control(Step::Continue))
                        );
                        if !intact || crate::level0_chain::chain_call_stored(process, stores) {
                            return self.level0_chain_recover_frontier(heap, process);
                        }
                        return self.level0_chain_park_send(
                            heap,
                            process,
                            selector,
                            arity,
                            lookup_class,
                            method,
                        );
                    }
                }
                let result = match result {
                    Ok(r) => r,
                    Err(e) => {
                        self.scratch.truncate(mark);
                        // ADR-022 C.4: inside a speculative attempt a primitive's error (an
                        // allocation the chunks could not serve, a broken layout) ends the attempt;
                        // the inline send meets it again at its position.
                        if M::SPECULATIVE {
                            return self.level0_drop(
                                heap,
                                process,
                                mt_process::DropCause::Pressure,
                            );
                        }
                        // An exhaustion under a lease or a refused fill of fresh storage is an
                        // exception of this process, not a fatal error (ADR-018 C.3, C.6).
                        return self.primitive_error(heap, process, base, frames, e);
                    }
                };
                if !matches!(result, PrimResult::Park(_)) {
                    self.scratch.truncate(mark);
                }
                // ADR-022 B.2: an attempt never parks (a suspension is a guard before it registers
                // a waiter); a primitive that would is a guard too.
                if M::SPECULATIVE && matches!(result, PrimResult::Park(_)) {
                    self.scratch.truncate(mark);
                    return self.level0_drop(heap, process, mt_process::DropCause::Guard);
                }
                match result {
                    PrimResult::Return(value) => {
                        process.stack.truncate(base - 1);
                        process.stack.push(value);
                        return Step::Continue;
                    }
                    PrimResult::Pushed => return Step::Continue,
                    PrimResult::Control(step) => return step,
                    PrimResult::Park(reason) => {
                        #[cfg(feature = "interp-stats")]
                        crate::interp_stats::count(crate::interp_stats::Counter::PrimitiveParks);
                        // ADR-011 B.2: receiver and arguments stay in place under a `Resend`
                        // frame; the scheduler records the wait edge.
                        let selector = self.scratch[mark + 1];
                        self.scratch.truncate(mark);
                        process.push_native(
                            NativeKind::Resend {
                                selector,
                                arity: arity as u16,
                                lookup_class: lookup_class.unwrap_or(Oop::NULL),
                            },
                            Marker::None,
                            arity,
                        );
                        process.frames.last_mut().expect("just pushed").code = method;
                        return Step::Parked(reason);
                    }
                    PrimResult::Fail => {
                        #[cfg(feature = "interp-stats")]
                        crate::interp_stats::primitive_failed(id);
                        return match activate_method(
                            self,
                            heap,
                            process,
                            method,
                            arity,
                            Marker::None,
                        ) {
                            Ok(()) => Step::Continue,
                            Err(e) => Step::Error(e),
                        };
                    }
                }
            }
        };
        match activate_method(self, heap, process, method, arity, marker) {
            Ok(()) => Step::Continue,
            Err(e) => Step::Error(e),
        }
    }

    /// A barrier send of the `Level0Chain` mode (ADR-028 B.5, I.1; slice WS-L2.1): its receiver
    /// and arguments in place under a `Resend` frame, which issues the send again, the chain
    /// resolved first. Closed — every segment released — or a segment recovered, the step answers
    /// `Step::ModeSwitch`: the `Resend` frame re-issues the send in the `Level0` mode, as ordinary
    /// execution, or the recovery dropped it with the frames above its rewind point. A callee
    /// without an outcome parks the send on `WaitReason::Level0`, a hold on its checkpoint, and the
    /// re-issued send resolves again.
    pub(crate) fn level0_chain_park_send(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        selector: Oop,
        arity: usize,
        lookup_class: Option<Oop>,
        method: Oop,
    ) -> Step {
        use crate::level0_chain::ChainResolution as R;
        process.push_native(
            NativeKind::Resend {
                selector,
                arity: arity as u16,
                lookup_class: lookup_class.unwrap_or(Oop::NULL),
            },
            Marker::None,
            arity,
        );
        process.frames.last_mut().expect("just pushed").code = method;
        match self.level0_chain_resolve(heap, process) {
            R::Closed | R::Recovered | R::Again => Step::ModeSwitch,
            R::Wait(slot) => crate::level0::park_or_deliver(process, WaitReason::Level0(slot)),
            R::Hold(id) => crate::level0::park_or_deliver(process, WaitReason::Checkpoint(id)),
        }
    }

    /// The effect gate's refusal (ADR-019 H.1; §16.6, §4.11.5; WS-T1.3): the send of `selector`,
    /// whose method's primitive `entry` is `Forbidden` or `Staged`, signals
    /// `TransactionEffectError` inside the attempt before the primitive runs — its receiver and
    /// arguments, from `base - 1` on, dropped from the stack untouched — naming the selector and
    /// the primitive, and for a `Staged` one the stage that provides it. The exception is an
    /// ordinary one of the attempt: a handler inside may handle it, else it crosses and aborts.
    fn refuse_effect(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        selector: Oop,
        base: usize,
        entry: &PrimitiveEntry,
    ) -> Step {
        let selector = rt_bytes(heap, selector)
            .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
            .unwrap_or_default();
        let message = match entry.tx {
            TxClass::Staged => format!(
                "#{selector} (primitive {}) inside a transaction: a structured transaction-compatible operation, available inside a transaction only through closed child transactions, which arrive with stage 6 (ADR-019 G, H.1; §4.11.5)",
                entry.name
            ),
            // ADR-020 H.7 (§10.6; slice WS-F4.1): the task scopes' rows name why no general task
            // scope is transaction-compatible, beside the forms that are.
            _ if TASK_SCOPE_PRIMITIVES.contains(&entry.name) => format!(
                "#{selector} (primitive {}) inside a transaction: no general task scope inside a transaction (§10.6) — an extension would have to define its ordering, joins, cycles, rollback scopes and visibility —; parallelCollect:, parallelDo: and the reductions are transaction-compatible (ADR-020 H.7)",
                entry.name
            ),
            _ => format!(
                "#{selector} (primitive {}) inside a transaction: an effect without a transactional variant, refused before effect (ADR-019 H.1; §16.6, §4.11.5)",
                entry.name
            ),
        };
        process.stack.truncate(base - 1);
        self.signal_named(
            heap,
            process,
            global_names::TRANSACTION_EFFECT_ERROR,
            &message,
            FaultCompletion::PushValue,
        )
        .unwrap_or(Step::Error(VmError::MissingClass("TransactionEffectError")))
    }

    /// Lookup failed: wrap the arguments in a `Message` and send `doesNotUnderstand:`.
    fn does_not_understand<M: Mode>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        selector: Oop,
        arity: usize,
    ) -> Step {
        // The measuring build `interp-stats` (slice WS-J0A).
        #[cfg(feature = "interp-stats")]
        crate::interp_stats::count(crate::interp_stats::Counter::DoesNotUnderstand);
        // ADR-022 B.2 (slice WS-L1.1): `doesNotUnderstand:` inside a speculative attempt is a
        // signal before any handler search: the attempt is dropped, and the inline send signals it
        // at its position into the continuation's handlers.
        if M::SPECULATIVE {
            return self.level0_drop(heap, process, mt_process::DropCause::Exception);
        }
        // ADR-029 A.2 (`level0-bound`): a signal.
        #[cfg(feature = "level0-bound")]
        crate::level0_bound::guard_event();
        let dnu = match require(self.selectors.does_not_understand, "doesNotUnderstand:") {
            Ok(s) => s,
            Err(e) => return Step::Error(e),
        };
        if selector == dnu {
            return Step::Error(VmError::DoesNotUnderstandRecursion);
        }
        let mark = self.scratch.len();
        self.scratch.push(selector);
        // The Message and its arguments are objects the runtime creates for the execution itself
        // (ADR-018 C.2): in the home region, so their trusted fill never places a child-private
        // argument into fresh storage under a selected allocation lease (C.3).
        let built = (|| -> Result<Oop, VmError> {
            let arguments = self.new_runtime_array(heap, process, arity)?;
            let base = process.stack.len() - arity;
            for i in 0..arity {
                rt_set_slot_as::<M::Store>(heap, arguments, i, process.stack[base + i])?;
            }
            self.scratch.push(arguments);
            let message = self.new_runtime_object(
                heap,
                process,
                well_known_classes::MESSAGE,
                message_object::PLACEHOLDER_SLOT_COUNT,
            )?;
            let arguments = self.scratch[mark + 1];
            let selector = self.scratch[mark];
            rt_set_slot_as::<M::Store>(
                heap,
                message,
                message_object::PLACEHOLDER_SELECTOR,
                selector,
            )?;
            rt_set_slot_as::<M::Store>(
                heap,
                message,
                message_object::PLACEHOLDER_ARGUMENTS,
                arguments,
            )?;
            Ok(message)
        })();
        self.scratch.truncate(mark);
        let message = match built {
            Ok(m) => m,
            Err(e) => return Step::Error(e),
        };
        let base = process.stack.len() - arity;
        process.stack.truncate(base);
        process.stack.push(message);
        let dnu = self.selectors.does_not_understand;
        self.send_in::<M>(heap, process, dnu, 1, None)
    }

    /// The stand-ins' protocol defines no method for `selector` (ADR-T01 D.2–D.3; the decision
    /// T10): the send goes to the stand-in's own class, an ordinary send of the class object,
    /// as `remoteForward: selector arguments: anArray to: aStandIn` — `anArray` a fresh `Array` of
    /// the arguments in the home region, as the runtime creates `doesNotUnderstand:`'s (ADR-018
    /// C.2) —, which a subclass of `RemoteObject` answers on its class side and `RemoteObject`'s
    /// default refuses with `RemoteRouteMissing`. No `Message` is built and no
    /// `doesNotUnderstand:` sent. The stack's receiver and arguments become the class, the
    /// selector, the Array and the stand-in. In every mode `send_at` has — ordinary execution, a
    /// transaction's attempt, the `Level0` continuation and the chain, each sending in its own
    /// mode — but a speculative attempt of restricted Level 0, which is dropped (`Guard`) and
    /// whose inline send forwards in the continuation (ADR-022 B.2: what the forward reaches, a
    /// home's routing, is no attempt's).
    pub(crate) fn remote_forward<M: Mode>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        selector: Oop,
        arity: usize,
    ) -> Step {
        if M::SPECULATIVE {
            return self.level0_drop(heap, process, mt_process::DropCause::Guard);
        }
        let forward = match require(self.selectors.remote_forward, "remoteForward:arguments:to:") {
            Ok(s) => s,
            Err(e) => return Step::Error(e),
        };
        let mark = self.scratch.len();
        self.scratch.push(selector);
        // The Array is an object the runtime creates for the execution itself (ADR-018 C.2), as
        // `doesNotUnderstand:`'s Message is: in the home region, so its trusted fill never places
        // a child-private argument into fresh storage under a selected allocation lease (C.3).
        // Its fill stores in the mode's form, as the Message's does (ADR-037 F.3; WS-Y2).
        let built = (|| -> Result<Oop, VmError> {
            let arguments = self.new_runtime_array(heap, process, arity)?;
            let base = process.stack.len() - arity;
            for i in 0..arity {
                rt_set_slot_as::<M::Store>(heap, arguments, i, process.stack[base + i])?;
            }
            Ok(arguments)
        })();
        let selector = self.scratch[mark];
        self.scratch.truncate(mark);
        let arguments = match built {
            Ok(a) => a,
            Err(e) => return Step::Error(e),
        };
        let base = process.stack.len() - arity;
        let stand_in = process.stack[base - 1];
        let class = match self.class_of(heap, stand_in) {
            Ok(c) => c,
            Err(e) => return Step::Error(e),
        };
        process.stack.truncate(base - 1);
        process.stack.extend([class, selector, arguments, stand_in]);
        self.send_in::<M>(heap, process, forward, 3, None)
    }
}

// [`MethodCache`], or the measuring build's counting cache (ADR-025 H.4).
#[cfg(not(feature = "placement"))]
pub(crate) type Cache = MethodCache;
#[cfg(feature = "placement")]
pub(crate) type Cache = placement::CountingCache;
#[cfg(feature = "placement")]
pub mod placement;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level0::{
        SUMMARY_CANDIDATE, SUMMARY_KNOWN, SUMMARY_NO_RECEIVER_READ, SUMMARY_SUPPRESSED,
        SUMMARY_UNKNOWN,
    };

    use mt_core::{Branch, ClassIndex, WorkerId};
    use mt_heap::{AllocRequest, HeapConfig, RootSet};

    fn int(v: i64) -> Oop {
        Oop::small_integer(v).unwrap()
    }

    /// `n` selector keys that share one set with `class`, the first `first`.
    fn one_set(class: u32, first: u64, n: usize) -> Vec<u64> {
        let set = MethodCache::set_of(class, first);
        (first..)
            .filter(|&h| MethodCache::set_of(class, h) == set)
            .take(n)
            .collect()
    }

    /// The selector of key `key` in these tests.
    fn sel(key: u64) -> Oop {
        int(key as i64)
    }

    /// A lookup as `lookup_cached` makes it, the selector `sel(key)` and its method `int(method)`:
    /// whether it hit, and the slot that holds the key afterwards.
    fn lookup(
        cache: &mut MethodCache,
        class: u32,
        key: u64,
        method: i64,
        epoch: u64,
    ) -> (bool, usize) {
        let selector = sel(key);
        match cache.get(class, selector, key, epoch) {
            Some((m, _, slot)) => {
                assert_eq!(m, int(method));
                (true, slot)
            }
            None => (
                false,
                cache.put(class, selector, key, int(method), Resolved::Body, epoch),
            ),
        }
    }

    #[test]
    fn a_set_is_one_line_and_the_cache_64_kib_a_worker() {
        // ADR-026 B.5, A.2's price, Found 5: an entry is 32 bytes (the `Option` takes a niche of
        // `Resolved`), a set of two ways one aligned 64-byte line, the entries 64 KiB; restricted
        // Level 0's arrays add a byte and two bytes a slot, 6 KiB, when the flag allocates them.
        assert_eq!(std::mem::size_of::<Option<CacheEntry>>(), 32);
        assert_eq!(
            (
                std::mem::size_of::<CacheSet>(),
                std::mem::align_of::<CacheSet>()
            ),
            (64, 64)
        );
        assert_eq!(std::mem::size_of::<[CacheSet; CACHE_SETS]>(), 64 << 10);
        let mut cache = MethodCache::new();
        assert_eq!(cache.sets.as_ptr() as usize % 64, 0, "each set one line");
        assert!(cache.level0.is_empty(), "nothing for Level 0 until it asks");
        cache.level0_byte(0);
        assert_eq!(cache.level0.len() + 4 * cache.level0_record.len(), 10 << 10);
    }

    #[test]
    fn the_index_is_the_selectors_identity_hash_wherever_the_selector_lies() {
        // ADR-026 B.5, Found 4 (D153): the set follows the selector's identity hash — a Symbol's
        // semantic hash, from its completion —, not its address: one value at two addresses of
        // two heaps (another base, another object before it, as the frozen code region or a
        // collection places it) keys into one set. A selector that is no reference keys by its
        // bits over 8, its header unread.
        let hash = 0x5EED_1234;
        let symbol = |base: u64, filler: usize| {
            let mut heap = Heap::new(HeapConfig {
                base,
                initial_words: 1 << 12,
                max_words: 1 << 16,
                ..HeapConfig::default()
            });
            let mut roots = RootSet::new();
            let class = ClassIndex::new(1).unwrap();
            if filler > 0 {
                let request = AllocRequest::pointers(class, filler);
                let filled = heap.alloc(WorkerId(0), &mut roots, request).unwrap();
                roots.push(filled);
            }
            let request = AllocRequest::bytes(class, 3).in_branch(Branch::Value);
            let oop = heap.alloc(WorkerId(0), &mut roots, request).unwrap();
            heap.complete_value(oop, hash).unwrap();
            (heap, oop)
        };
        let (a, at_a) = symbol(HeapConfig::default().base, 0);
        let (b, at_b) = symbol(HeapConfig::default().base + 8 * 5, 7);
        assert_ne!(at_a.raw(), at_b.raw());
        assert_eq!(selector_key(&a, at_a), u64::from(hash));
        assert_eq!(selector_key(&b, at_b), u64::from(hash));
        assert_eq!(
            MethodCache::set_of(7, selector_key(&a, at_a)),
            MethodCache::set_of(7, selector_key(&b, at_b))
        );
        assert_eq!(selector_key(&a, int(5)), int(5).raw() >> 3);
        // The mix, bit for bit (WS-P4.1's simulation; 0.6.0's index over the address for 1 024
        // sets).
        let h = 7u64
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(u64::from(hash))
            .wrapping_mul(0xD6E8_FEB8_6659_FD93);
        assert_eq!(
            MethodCache::set_of(7, u64::from(hash)),
            (h >> 40) as usize & 1023
        );
    }

    #[test]
    fn two_keys_forced_into_one_set_both_hit() {
        // D153, ADR-026 B.5: two keys of one set fill its two ways and hit from then on, never
        // evicting each other; the first way holds the first key filled.
        let class = 7;
        let keys = one_set(class, 1, 2);
        let (a, b) = (keys[0], keys[1]);
        let set = MethodCache::set_of(class, a);
        assert_eq!(MethodCache::set_of(class, b), set);
        let mut cache = MethodCache::new();
        assert_eq!(lookup(&mut cache, class, a, 1, 1), (false, 2 * set));
        assert_eq!(lookup(&mut cache, class, b, 2, 1), (false, 2 * set + 1));
        for _ in 0..10 {
            assert_eq!(lookup(&mut cache, class, a, 1, 1), (true, 2 * set));
            assert_eq!(lookup(&mut cache, class, b, 2, 1), (true, 2 * set + 1));
        }
        assert_eq!((cache.hits, cache.misses), (20, 2));
    }

    #[test]
    fn a_third_key_replaces_the_least_recently_used() {
        // ADR-026 B.5's replacement: the first empty way, then the way the LRU bit names, which
        // a hit writes only when it changes it; with a third key of the set used between every two
        // of the others' lookups, those two share the one way it leaves them, the third always
        // hitting.
        let class = 3;
        let keys = one_set(class, 100, 3);
        let (a, b, c) = (keys[0], keys[1], keys[2]);
        let set = MethodCache::set_of(class, a);
        let mut cache = MethodCache::new();
        let (_, at_a) = lookup(&mut cache, class, a, 1, 1);
        let (_, at_b) = lookup(&mut cache, class, b, 2, 1);
        assert_eq!(
            (at_a, at_b),
            (2 * set, 2 * set + 1),
            "the empty ways in order"
        );
        // `a` hit: `b` is the least recently used, and the third key takes its way.
        let before = cache.lru;
        assert_eq!(lookup(&mut cache, class, a, 1, 1), (true, at_a));
        assert_ne!(cache.lru, before, "the hit on the LRU way wrote the bit");
        let after = cache.lru;
        assert_eq!(lookup(&mut cache, class, a, 1, 1), (true, at_a));
        assert_eq!(
            cache.lru, after,
            "a hit on the most recent way writes nothing"
        );
        assert_eq!(
            lookup(&mut cache, class, c, 3, 1),
            (false, at_b),
            "the third key takes `b`'s way"
        );
        assert!(lookup(&mut cache, class, a, 1, 1).0, "`a` kept");
        // `a`'s hit left the third key the least recently used: `b` comes back in its way.
        assert_eq!(lookup(&mut cache, class, b, 2, 1), (false, at_b));
        assert!(cache.get(class, sel(c), c, 1).is_none());
        assert!(lookup(&mut cache, class, a, 1, 1).0);
        assert_eq!(cache.misses, 4);
        // Three keys taking turns: the third always hits, the other two share a way.
        let mut cache = MethodCache::new();
        lookup(&mut cache, class, a, 1, 1);
        lookup(&mut cache, class, b, 2, 1);
        assert!(!lookup(&mut cache, class, c, 3, 1).0, "a third key");
        for round in 0..10 {
            let other = if round % 2 == 0 { (a, 1) } else { (b, 2) };
            assert!(!lookup(&mut cache, class, other.0, other.1, 1).0, "{round}");
            assert!(lookup(&mut cache, class, c, 3, 1).0, "{round}");
        }
        assert_eq!((cache.hits, cache.misses), (10, 13));
    }

    #[test]
    fn the_plain_loops_keys_in_one_set_never_evict_each_other() {
        // D153's regression (ADR-033's notes of WS-PL1): in 0.6.0 at `--gc-frozen-code on`,
        // `OrderedCollection >> removeFirst` and the `isEmpty` it sends shared one slot of the
        // direct-mapped cache and evicted each other once an iteration, 2 000 046 misses. Here
        // their two keys are forced into one set — whatever addresses or hashes the image gives
        // them — among the loop's other sends, and a million iterations miss once a key.
        let oc = 1234;
        let pair = one_set(oc, 0x0BAD_5EED, 2);
        let (remove_first, is_empty) = (pair[0], pair[1]);
        // The loop's other sends, each in a set of its own here: `at:put:` and `at:` to the Array,
        // `max:` and `>` to a SmallInteger, `addLast:` and `size` to the OrderedCollection.
        let (array, small) = (77, 5);
        let others: Vec<(u32, u64)> = (1..)
            .map(|k| {
                [
                    (array, k),
                    (array, k + 1),
                    (small, k + 2),
                    (oc, k + 3),
                    (oc, k + 4),
                ]
            })
            .find(|keys| {
                let mut sets: Vec<usize> = keys
                    .iter()
                    .map(|&(c, k)| MethodCache::set_of(c, k))
                    .chain([MethodCache::set_of(oc, remove_first)])
                    .collect();
                sets.sort_unstable();
                sets.dedup();
                sets.len() == keys.len() + 1
            })
            .expect("keys of their own sets")
            .to_vec();
        let mut cache = MethodCache::new();
        for _ in 0..1_000_000 {
            for (n, &(class, key)) in others.iter().enumerate() {
                lookup(&mut cache, class, key, n as i64, 1);
            }
            lookup(&mut cache, oc, remove_first, 100, 1);
            lookup(&mut cache, oc, is_empty, 101, 1);
        }
        assert_eq!(cache.misses, 7, "one fill a key");
        assert_eq!(cache.hits, 7 * 1_000_000 - 7);
    }

    #[test]
    fn another_epochs_entry_is_an_empty_way_and_the_clear_empties_all() {
        // ADR-026 B.5: the epoch's stamp and the clear stay — an entry filled under another epoch
        // never hits and is an empty way to a fill, taken before a way the LRU bit names; a clear
        // empties every way and every slot's summary byte.
        let class = 11;
        let keys = one_set(class, 7, 4);
        let set = MethodCache::set_of(class, keys[0]);
        let mut cache = MethodCache::new();
        lookup(&mut cache, class, keys[0], 1, 1);
        lookup(&mut cache, class, keys[1], 2, 1);
        assert!(
            lookup(&mut cache, class, keys[0], 1, 1).0,
            "the LRU bit names way 1"
        );
        assert!(cache.get(class, sel(keys[0]), keys[0], 2).is_none());
        // Epoch 2: both ways are another epoch's; the fills take them in order.
        assert_eq!(lookup(&mut cache, class, keys[2], 3, 2), (false, 2 * set));
        assert_eq!(
            lookup(&mut cache, class, keys[0], 1, 2),
            (false, 2 * set + 1)
        );
        assert!(lookup(&mut cache, class, keys[2], 3, 2).0);
        assert!(lookup(&mut cache, class, keys[0], 1, 2).0);
        cache.level0_byte(0);
        cache.set_level0_byte(2 * set, SUMMARY_KNOWN, 3);
        cache.set_level0_byte(2 * set + 1, SUMMARY_KNOWN | SUMMARY_CANDIDATE, 4);
        cache.clear();
        assert_eq!(cache.level0_byte(2 * set), SUMMARY_UNKNOWN);
        assert_eq!(cache.level0_byte(2 * set + 1), SUMMARY_UNKNOWN);
        assert!(cache.get(class, sel(keys[0]), keys[0], 2).is_none());
        assert!(cache.get(class, sel(keys[2]), keys[2], 2).is_none());
        assert_eq!(lookup(&mut cache, class, keys[3], 4, 2), (false, 2 * set));
    }

    #[test]
    fn each_slot_has_its_own_level0_byte() {
        // ADR-022 B.1 as WS-SC1 amends it: the summary byte and the record index are per slot, so
        // two keys of one set keep two bytes; a fill resets its own slot's byte alone, and the
        // predictor's reset forgets every byte.
        let class = 9;
        let keys = one_set(class, 50, 3);
        let mut cache = MethodCache::new();
        let (_, at_a) = lookup(&mut cache, class, keys[0], 1, 1);
        let (_, at_b) = lookup(&mut cache, class, keys[1], 2, 1);
        assert_eq!(cache.level0_byte(at_a), SUMMARY_UNKNOWN);
        cache.set_level0_byte(at_a, SUMMARY_KNOWN | SUMMARY_CANDIDATE, 3);
        cache.set_level0_byte(at_b, SUMMARY_KNOWN, 4);
        assert_eq!(
            (cache.level0_byte(at_a), cache.level0_record(at_a)),
            (SUMMARY_KNOWN | SUMMARY_CANDIDATE, 3)
        );
        assert_eq!(
            (cache.level0_byte(at_b), cache.level0_record(at_b)),
            (SUMMARY_KNOWN, 4)
        );
        // `a` hit, so the third key takes `b`'s way: `b`'s slot is unknown again, `a`'s kept.
        assert!(lookup(&mut cache, class, keys[0], 1, 1).0);
        assert_eq!(lookup(&mut cache, class, keys[2], 3, 1), (false, at_b));
        assert_eq!(cache.level0_byte(at_b), SUMMARY_UNKNOWN);
        assert_eq!(cache.level0_byte(at_a), SUMMARY_KNOWN | SUMMARY_CANDIDATE);
        cache.level0_forget();
        assert_eq!(cache.level0_byte(at_a), SUMMARY_UNKNOWN);
    }

    #[test]
    fn the_summary_byte_follows_the_predictors_suppression() {
        // ADR-022 B.1, H.2 (slice WS-L1.2): a lesson sets the suppression bit of the entry that is
        // still the method's — a countdown (`SUPPRESSED`, `CANDIDATE` clear) or until the epoch
        // moves (neither) —, the countdown's end restores `CANDIDATE`, and an entry of another
        // method, of another class, of another epoch or never a candidate is left alone; a fill
        // resets the byte.
        let mut cache = MethodCache::new();
        let (class, key, method) = (7, 11, int(13));
        let selector = sel(key);
        let index = cache.put(class, selector, key, method, Resolved::Body, 1);
        let set = MethodCache::set_of_slot(index);
        assert_eq!(set, MethodCache::set_of(class, key));
        assert_eq!(cache.level0_byte(index), SUMMARY_UNKNOWN);
        let candidate = SUMMARY_KNOWN | SUMMARY_CANDIDATE | SUMMARY_NO_RECEIVER_READ;
        cache.set_level0_byte(index, candidate, 5);
        assert_eq!(cache.level0_record(index), 5);
        cache.level0_follow(set, class, method, 1, 9, Some(false));
        let suppressed = SUMMARY_KNOWN | SUMMARY_SUPPRESSED | SUMMARY_NO_RECEIVER_READ;
        assert_eq!(cache.level0_byte(index), suppressed);
        assert_eq!(cache.level0_record(index), 9, "the record that counts down");
        cache.level0_unsuppress(index);
        assert_eq!(cache.level0_byte(index), candidate);
        cache.level0_follow(set, class, method, 1, 9, Some(true));
        assert_eq!(
            cache.level0_byte(index),
            SUMMARY_KNOWN | SUMMARY_NO_RECEIVER_READ,
            "until the epoch moves: no candidate"
        );
        // Another method's entry, another class's or another epoch's, is left alone.
        cache.set_level0_byte(index, candidate, 5);
        cache.level0_follow(set, class, int(15), 1, 9, Some(false));
        cache.level0_follow(set, class + 1, method, 1, 9, Some(false));
        cache.level0_follow(set, class, method, 2, 9, Some(false));
        assert_eq!(cache.level0_byte(index), candidate);
        // A method the summary rejects never gains a bit.
        cache.set_level0_byte(index, SUMMARY_KNOWN, 5);
        cache.level0_follow(set, class, method, 1, 9, Some(false));
        assert_eq!(cache.level0_byte(index), SUMMARY_KNOWN);
        // A fill resets the byte; emptying the cache too.
        cache.set_level0_byte(index, suppressed, 9);
        assert_eq!(
            cache.put(class, selector, key, method, Resolved::Body, 2),
            index,
            "another epoch's entry is the first empty way"
        );
        assert_eq!(cache.level0_byte(index), SUMMARY_UNKNOWN);
        cache.set_level0_byte(index, suppressed, 9);
        cache.clear();
        assert_eq!(cache.level0_byte(index), SUMMARY_UNKNOWN);
    }

    #[test]
    fn a_lesson_finds_the_method_in_the_observers_other_way() {
        // ADR-026 B.5: the issue record carries the set; the observing worker's cache holds the
        // method's entry in the other way than the issuing worker's — the lesson finds it there
        // by its entry and leaves the other way's byte alone; once no way holds it, nothing moves.
        let class = 5;
        let keys = one_set(class, 40, 3);
        let (x, y, z) = (keys[0], keys[1], keys[2]);
        let candidate = SUMMARY_KNOWN | SUMMARY_CANDIDATE;
        let mut issuing = MethodCache::new();
        let (_, at_issue) = lookup(&mut issuing, class, x, 100, 1);
        let mut observing = MethodCache::new();
        let (_, y_slot) = lookup(&mut observing, class, y, 200, 1);
        let (_, x_slot) = lookup(&mut observing, class, x, 100, 1);
        assert_ne!(at_issue, x_slot, "another way on the observer");
        let set = MethodCache::set_of_slot(at_issue);
        assert_eq!(MethodCache::set_of_slot(x_slot), set);
        observing.level0_byte(0);
        observing.set_level0_byte(x_slot, candidate, 1);
        observing.set_level0_byte(y_slot, candidate, 2);
        observing.level0_follow(set, class, int(100), 1, 6, Some(false));
        assert_eq!(
            observing.level0_byte(x_slot),
            SUMMARY_KNOWN | SUMMARY_SUPPRESSED
        );
        assert_eq!(observing.level0_record(x_slot), 6);
        assert_eq!(observing.level0_byte(y_slot), candidate, "the other way's");
        // `y` hit, then `z` takes `x`'s way: no way holds the method, the bytes stay.
        assert!(lookup(&mut observing, class, y, 200, 1).0);
        assert_eq!(lookup(&mut observing, class, z, 300, 1), (false, x_slot));
        observing.set_level0_byte(x_slot, candidate, 3);
        observing.level0_follow(set, class, int(100), 1, 7, Some(true));
        assert_eq!(observing.level0_byte(x_slot), candidate);
        assert_eq!(observing.level0_byte(y_slot), candidate);
        assert_eq!(observing.level0_record(x_slot), 3);
    }
}
