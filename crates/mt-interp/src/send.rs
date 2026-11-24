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
//! of the arguments and the stand-in ([`Interpreter::remote_forward`]): no `Message`, no
//! `doesNotUnderstand:`. A lookup whose cache key is `RemoteStandIn`'s index is the protocol's
//! own whatever path fills it, so no other entry can stand for it.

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
use crate::runtime::{require, rt_bytes, rt_int, rt_set_slot, rt_slot};
use crate::transactions::{InAttempt, Level0, Level0Chain, Mode, Speculative};
use crate::{Interpreter, Step, VmError};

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

const CACHE_SIZE: usize = 1024;

/// The global method cache: direct-mapped by `(ClassIndex, selector oop)`, every entry stamped
/// with the code-modification epoch it was filled under (ADR-006 hook 8, §28.3). Emptied on
/// every collection because selectors and methods are oops.
///
/// **Restricted Level 0's summary byte** (ADR-022 B.1, C.1; slice WS-L1.1): B.1's parallel
/// `[u8; 1024]` beside the entries rather than a field of `CacheEntry`, whose 32 bytes stay as
/// they are — allocated at the worker's first `Level0` consideration, empty otherwise, reset to
/// `SUMMARY_UNKNOWN` when its entry is filled and emptied with the cache, so that
/// a flag-off session's fill pays one test of an empty vector on the miss path and nothing else.
/// The `Level0` mode reads the byte after its lookup: the common send — a method that may never
/// speculate — costs one bit test (D.6, G.1's `idle` row). Since slice WS-L1.2 a second parallel
/// array names each classified entry's record in the worker's predictor, so that a send of a
/// method the predictor suppresses counts its back-off down on that record without the
/// predictor's lookup, and a method suppressed for ever (until it changes, since slice WS-L2.3) is
/// no candidate at all.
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
    entries: Vec<Option<CacheEntry>>,
    /// Hits and misses since creation (diagnostics).
    pub hits: u64,
    /// Misses since creation.
    pub misses: u64,
    /// The summary byte of each entry for the `Level0` mode (empty until the first one).
    level0: Vec<u8>,
    /// The index of each classified entry's record in the worker's predictor (slice WS-L1.2;
    /// allocated with `level0`), meaningful while the entry's byte is known.
    level0_record: Vec<u16>,
    /// `level0-bound` (ADR-029 K row 6): the entries a candidate method was classified on
    /// without a predictor record.
    #[cfg(feature = "level0-bound")]
    level0_no_record: Vec<bool>,
}

impl Default for MethodCache {
    fn default() -> Self {
        Self::new()
    }
}

impl MethodCache {
    /// An empty cache.
    pub fn new() -> MethodCache {
        MethodCache {
            entries: vec![None; CACHE_SIZE],
            hits: 0,
            misses: 0,
            level0: Vec::new(),
            level0_record: Vec::new(),
            #[cfg(feature = "level0-bound")]
            level0_no_record: Vec::new(),
        }
    }

    /// The entry index of `(class, selector)`: where the entry, its summary byte and its record's
    /// index live (the predictor's lessons find the byte by it, slice WS-L1.2).
    pub(crate) fn index(class: u32, selector: Oop) -> usize {
        let h = u64::from(class)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(selector.raw() >> 3)
            .wrapping_mul(0xD6E8_FEB8_6659_FD93);
        (h >> 40) as usize & (CACHE_SIZE - 1)
    }

    fn get(&mut self, class: u32, selector: Oop, epoch: u64) -> Option<(Oop, Resolved)> {
        let e = self.entries[Self::index(class, selector)]?;
        if e.class == class && e.selector == selector && e.epoch == epoch {
            self.hits += 1;
            Some((e.method, e.resolved))
        } else {
            None
        }
    }

    fn put(&mut self, class: u32, selector: Oop, method: Oop, resolved: Resolved, epoch: u64) {
        self.misses += 1;
        let index = Self::index(class, selector);
        self.entries[index] = Some(CacheEntry {
            class,
            selector,
            method,
            resolved,
            epoch,
        });
        if !self.level0.is_empty() {
            self.level0[index] = crate::level0::SUMMARY_UNKNOWN;
        }
        #[cfg(feature = "level0-bound")]
        if let Some(flag) = self.level0_no_record.get_mut(index) {
            *flag = false;
        }
    }

    /// Empties the cache.
    pub fn clear(&mut self) {
        self.entries.iter_mut().for_each(|e| *e = None);
        self.level0.fill(crate::level0::SUMMARY_UNKNOWN);
        #[cfg(feature = "level0-bound")]
        self.level0_no_record.fill(false);
    }

    /// Forgets every entry's Level 0 summary byte (ADR-028 R.1, the predictor's reset; slice
    /// WS-L2.3): each entry is classified again at its next `Level0` send, from a fresh record.
    pub(crate) fn level0_forget(&mut self) {
        self.level0.fill(crate::level0::SUMMARY_UNKNOWN);
        #[cfg(feature = "level0-bound")]
        self.level0_no_record.fill(false);
    }

    /// `level0-bound` (ADR-029 K row 6): entry `index` holds a candidate method that was
    /// classified without a predictor record.
    #[cfg(feature = "level0-bound")]
    pub(crate) fn level0_bound_no_record(&mut self, index: usize) {
        if self.level0_no_record.is_empty() {
            self.level0_no_record = vec![false; CACHE_SIZE];
        }
        self.level0_no_record[index] = true;
    }

    /// Whether entry `index` was classified without a predictor record (K row 6).
    #[cfg(feature = "level0-bound")]
    pub(crate) fn level0_bound_is_no_record(&self, index: usize) -> bool {
        self.level0_no_record.get(index).copied().unwrap_or(false)
    }

    /// The `Level0` mode's summary byte of entry `index` (ADR-022 B.1), the parallel arrays
    /// allocated at the first call.
    #[inline]
    pub(crate) fn level0_byte(&mut self, index: usize) -> u8 {
        if self.level0.is_empty() {
            self.level0 = vec![crate::level0::SUMMARY_UNKNOWN; CACHE_SIZE];
            self.level0_record = vec![0; CACHE_SIZE];
        }
        self.level0[index]
    }

    /// Records the summary byte of entry `index` and the index of its record in the worker's
    /// predictor (slice WS-L1.2).
    #[inline]
    pub(crate) fn set_level0_byte(&mut self, index: usize, byte: u8, record: usize) {
        if let Some(b) = self.level0.get_mut(index) {
            *b = byte;
            self.level0_record[index] = record as u16;
        }
    }

    /// The index of entry `index`'s record in the worker's predictor (slice WS-L1.2), named when
    /// the entry was classified or suppressed.
    #[inline]
    pub(crate) fn level0_record(&self, index: usize) -> usize {
        usize::from(self.level0_record[index])
    }

    /// A lesson of the predictor about `method` under `epoch` (ADR-022 H.2; slice WS-L1.2), on the
    /// worker that learnt it: when entry `index` is still the method's under that epoch and
    /// classified a candidate, its byte follows the record at `record` — suppressed for a count
    /// of candidacies ([`crate::level0::SUMMARY_SUPPRESSED`], `CANDIDATE` clear), until the method
    /// changes (`forever`: neither bit), or a candidate again. Anything else — the entry another
    /// method's, refilled or never classified — is left alone: its next classification reads the
    /// record.
    pub(crate) fn level0_follow(
        &mut self,
        index: usize,
        method: Oop,
        epoch: u64,
        record: usize,
        suppressed: Option<bool>,
    ) {
        use crate::level0::{SUMMARY_CANDIDATE, SUMMARY_KNOWN, SUMMARY_SUPPRESSED};
        let Some(Some(entry)) = self.entries.get(index) else {
            return;
        };
        if entry.method != method || entry.epoch != epoch {
            return;
        }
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
        self.level0_record[index] = record as u16;
    }

    /// Ends entry `index`'s countdown (slice WS-L1.2): `SUMMARY_SUPPRESSED` cleared and
    /// `SUMMARY_CANDIDATE` set again — the predictor's back-off is over.
    #[inline]
    pub(crate) fn level0_unsuppress(&mut self, index: usize) {
        use crate::level0::{SUMMARY_CANDIDATE, SUMMARY_SUPPRESSED};
        if let Some(byte) = self.level0.get_mut(index) {
            *byte = (*byte & !SUMMARY_SUPPRESSED) | SUMMARY_CANDIDATE;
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
    /// class index of `class` and the entry's index in the method cache, where the summary byte
    /// lives.
    pub(crate) fn lookup_cached_at(
        &mut self,
        heap: &Heap,
        class: Oop,
        selector: Oop,
    ) -> Result<Option<(Oop, Resolved, u32, usize)>, VmError> {
        let key = self.class_index_of_class(heap, class)?.get();
        let index = MethodCache::index(key, selector);
        let epoch = self.code_epoch();
        if let Some((method, resolved)) = self.cache.get(key, selector, epoch) {
            return Ok(Some((method, resolved, key, index)));
        }
        // The measuring build `gc-census` (slice WS-R1P.1): the fill's loads apart.
        #[cfg(feature = "gc-census")]
        let _lookup = mt_heap::gc_census::lookup_begins();
        let Some(method) = self.lookup_for_fill(heap, class, key, selector)? else {
            return Ok(None);
        };
        let resolved = self.resolve_primitive(heap, method)?;
        self.cache.put(key, selector, method, resolved, epoch);
        Ok(Some((method, resolved, key, index)))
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
        let epoch = self.code_epoch();
        if let Some(hit) = self.cache.get(key, selector, epoch) {
            return Ok(Some(hit));
        }
        // The measuring build `gc-census` (slice WS-R1P.1): a method lookup that fills the cache
        // is counted, its loads apart from execution's (`mt_heap::gc_census::lookup_begins`).
        #[cfg(feature = "gc-census")]
        let _lookup = mt_heap::gc_census::lookup_begins();
        let Some(method) = self.lookup_for_fill(heap, class, key, selector)? else {
            return Ok(None);
        };
        let resolved = self.resolve_primitive(heap, method)?;
        self.cache.put(key, selector, method, resolved, epoch);
        Ok(Some((method, resolved)))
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
            // ADR-028 B.5 (slice WS-L2.1): a process with an open chain sends in its mode.
            if process.level0_chain_open() {
                self.send_in::<Level0Chain>(heap, process, selector, arity, lookup_class)
            } else {
                self.send_in::<Level0>(heap, process, selector, arity, lookup_class)
            }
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
        if M::IN_ATTEMPT && self.code_changed(process) {
            if M::SPECULATIVE {
                return self.level0_drop(heap, process, mt_process::DropCause::Epoch);
            }
            return self.retry_attempt(heap, process, RetryWait::None);
        }
        let base = process.stack.len() - arity;
        let receiver = process.stack[base - 1];
        // ADR-T01 D.2 (T10): the receiver's H0 is read once, for its class and for `REMOTE`; a
        // stand-in's lookup is the stand-ins' protocol's, a super send's (a lookup class) never.
        let (class, remote) = match lookup_class {
            Some(c) => (c, false),
            None => match self.receiver_class(heap, receiver) {
                Ok(found) => found,
                Err(e) => return Step::Error(e),
            },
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
                // ADR-029 K row 6 (`level0-bound`): a send of a candidate method left without a
                // predictor record is a candidacy lost.
                #[cfg(feature = "level0-bound")]
                if byte & crate::level0::SUMMARY_CONSIDER == 0
                    && self.cache.level0_bound_is_no_record(index)
                {
                    crate::level0_bound::no_record_send();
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
        let marker = match resolved {
            Resolved::Body | Resolved::Unknown => Marker::None,
            Resolved::Marker(m) => m,
            Resolved::Primitive(id) => {
                let entry = self.registry.entry(id);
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
                // ADR-029 A.3 (`level0-bound`): the timed run's flag around the function.
                #[cfg(feature = "level0-bound")]
                crate::level0_bound::prim_begin();
                let result = fun(self, heap, process, &call);
                #[cfg(feature = "level0-bound")]
                crate::level0_bound::prim_end();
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
                rt_set_slot(heap, arguments, i, process.stack[base + i])?;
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
            rt_set_slot(
                heap,
                message,
                message_object::PLACEHOLDER_SELECTOR,
                selector,
            )?;
            rt_set_slot(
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
        let built = (|| -> Result<Oop, VmError> {
            let arguments = self.new_runtime_array(heap, process, arity)?;
            let base = process.stack.len() - arity;
            for i in 0..arity {
                rt_set_slot(heap, arguments, i, process.stack[base + i])?;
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

    fn int(v: i64) -> Oop {
        Oop::small_integer(v).unwrap()
    }

    #[test]
    fn the_summary_byte_follows_the_predictors_suppression() {
        // ADR-022 B.1, H.2 (slice WS-L1.2): a lesson sets the suppression bit of the entry that is
        // still the method's — a countdown (`SUPPRESSED`, `CANDIDATE` clear) or until the epoch
        // moves (neither) —, the countdown's end restores `CANDIDATE`, and an entry of another
        // method, of another epoch or never a candidate is left alone; a fill resets the byte.
        let mut cache = MethodCache::new();
        let (class, selector, method) = (7, int(11), int(13));
        cache.put(class, selector, method, Resolved::Body, 1);
        let index = MethodCache::index(class, selector);
        assert_eq!(cache.level0_byte(index), SUMMARY_UNKNOWN);
        let candidate = SUMMARY_KNOWN | SUMMARY_CANDIDATE | SUMMARY_NO_RECEIVER_READ;
        cache.set_level0_byte(index, candidate, 5);
        assert_eq!(cache.level0_record(index), 5);
        cache.level0_follow(index, method, 1, 9, Some(false));
        let suppressed = SUMMARY_KNOWN | SUMMARY_SUPPRESSED | SUMMARY_NO_RECEIVER_READ;
        assert_eq!(cache.level0_byte(index), suppressed);
        assert_eq!(cache.level0_record(index), 9, "the record that counts down");
        cache.level0_unsuppress(index);
        assert_eq!(cache.level0_byte(index), candidate);
        cache.level0_follow(index, method, 1, 9, Some(true));
        assert_eq!(
            cache.level0_byte(index),
            SUMMARY_KNOWN | SUMMARY_NO_RECEIVER_READ,
            "until the epoch moves: no candidate"
        );
        // Another method's entry, or another epoch's, is left alone.
        cache.set_level0_byte(index, candidate, 5);
        cache.level0_follow(index, int(15), 1, 9, Some(false));
        cache.level0_follow(index, method, 2, 9, Some(false));
        assert_eq!(cache.level0_byte(index), candidate);
        // A method the summary rejects never gains a bit.
        cache.set_level0_byte(index, SUMMARY_KNOWN, 5);
        cache.level0_follow(index, method, 1, 9, Some(false));
        assert_eq!(cache.level0_byte(index), SUMMARY_KNOWN);
        // A fill resets the byte; emptying the cache too.
        cache.set_level0_byte(index, suppressed, 9);
        cache.put(class, selector, method, Resolved::Body, 2);
        assert_eq!(cache.level0_byte(index), SUMMARY_UNKNOWN);
        cache.set_level0_byte(index, suppressed, 9);
        cache.clear();
        assert_eq!(cache.level0_byte(index), SUMMARY_UNKNOWN);
    }
}
