//! Sends: method lookup through class objects, the method cache with its code-modification
//! epoch, primitive dispatch, `doesNotUnderstand:` and method activation. Inside a transaction's
//! attempt the send compares the attempt's code epoch before the lookup (ADR-019 B.10) and
//! applies the effect gate before a primitive runs (H.1); ordinary execution's send does neither
//! (C.1).

use mt_bytecode::layout::method;
use mt_core::Oop;
use mt_core::layout::{class_object, method_dictionary, well_known_classes};
use mt_heap::Heap;
use mt_process::{FaultCompletion, Frame, FrameKind, Marker, NativeKind, Process, RetryWait};

use mt_authority::Plain;

use crate::placeholders::{global_names, message_object, primitive_declaration};
use crate::primitives::{PrimCall, PrimResult, PrimitiveEntry, TxClass};
use crate::runtime::{require, rt_bytes, rt_int, rt_set_slot, rt_slot};
use crate::transactions::{InAttempt, Level0, Mode, Speculative};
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
/// speculate — costs one bit test (D.6, G.1's `idle` row).
pub struct MethodCache {
    entries: Vec<Option<CacheEntry>>,
    /// Hits and misses since creation (diagnostics).
    pub hits: u64,
    /// Misses since creation.
    pub misses: u64,
    /// The summary byte of each entry for the `Level0` mode (empty until the first one).
    level0: Vec<u8>,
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
        }
    }

    fn index(class: u32, selector: Oop) -> usize {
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
    }

    /// Empties the cache.
    pub fn clear(&mut self) {
        self.entries.iter_mut().for_each(|e| *e = None);
        self.level0.fill(crate::level0::SUMMARY_UNKNOWN);
    }

    /// The `Level0` mode's summary byte of entry `index` (ADR-022 B.1), the parallel array
    /// allocated at the first call.
    #[inline]
    pub(crate) fn level0_byte(&mut self, index: usize) -> u8 {
        if self.level0.is_empty() {
            self.level0 = vec![crate::level0::SUMMARY_UNKNOWN; CACHE_SIZE];
        }
        self.level0[index]
    }

    /// Records the summary byte of entry `index`.
    #[inline]
    pub(crate) fn set_level0_byte(&mut self, index: usize, byte: u8) {
        if let Some(b) = self.level0.get_mut(index) {
            *b = byte;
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
        let Some(method) = self.lookup_method(heap, class, selector)? else {
            return Ok(None);
        };
        let resolved = self.resolve_primitive(heap, method)?;
        self.cache.put(key, selector, method, resolved, epoch);
        Ok(Some((method, resolved, key, index)))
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
        let Some(method) = self.lookup_method(heap, class, selector)? else {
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
            self.send_in::<Level0>(heap, process, selector, arity, lookup_class)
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
        let class = match lookup_class {
            Some(c) => c,
            None => match self.class_of(heap, receiver) {
                Ok(c) => c,
                Err(e) => return Step::Error(e),
            },
        };
        let (method, resolved) = if M::LEVEL0 {
            let found = match self.lookup_cached_at(heap, class, selector) {
                Ok(f) => f,
                Err(e) => return Step::Error(e),
            };
            let Some((method, resolved, key, index)) = found else {
                return self.does_not_understand::<M>(heap, process, selector, arity);
            };
            // ADR-022 C.1 (slice WS-L1.1): the candidacy of a `Send` or `SuperSend` resolved to a
            // compiled method without a primitive, in the `Level0` mode alone — one bit test of
            // the entry's summary byte for a method that may never speculate.
            if let Some(site) = site
                && resolved == Resolved::Body
            {
                let mut byte = self.cache.level0_byte(index);
                if byte == crate::level0::SUMMARY_UNKNOWN {
                    byte = self.level0_classify(heap, method, selector, key, index);
                }
                if byte & crate::level0::SUMMARY_CANDIDATE != 0
                    && let Some(step) = self
                        .level0_consider(heap, process, site, method, selector, key, arity, byte)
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
                return self.does_not_understand::<M>(heap, process, selector, arity);
            };
            (method, resolved)
        };
        let marker = match resolved {
            Resolved::Body | Resolved::Unknown => Marker::None,
            Resolved::Marker(m) => m,
            Resolved::Primitive(id) => {
                let entry = self.registry.entry(id);
                // ADR-022 C.4, B.2 (slice WS-L1.1): inside a speculative attempt a primitive runs
                // only through its third column, and only when its row is admitted; any other
                // ends the attempt before it runs.
                if M::SPECULATIVE && crate::L0Class::of_entry(entry) != crate::L0Class::Admitted {
                    let cause = crate::level0::level0_guard_cause(entry);
                    return self.level0_drop(heap, process, cause);
                }
                // ADR-022 E.1 (slice WS-L1.1): a barrier of the continuation resolves every live
                // slot first (one load while none lives).
                if M::LEVEL0
                    && process.level0.as_ref().is_some_and(|t| t.live() != 0)
                    && crate::level0::level0_barrier(entry)
                {
                    match self.level0_resolve(heap, process, 0) {
                        crate::level0::Resolution::Proceed => {}
                        crate::level0::Resolution::Rewound => return Step::Continue,
                        crate::level0::Resolution::Wait(slot) => {
                            return self.level0_park_send(
                                process,
                                selector,
                                arity,
                                lookup_class,
                                method,
                                slot,
                            );
                        }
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
                } else if M::IN_ATTEMPT {
                    entry.fun_in_attempt.unwrap_or(entry.fun)
                } else {
                    entry.fun
                };
                let result = fun(self, heap, process, &call);
                let method = self.scratch[mark];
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
}
