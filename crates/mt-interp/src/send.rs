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
use crate::transactions::{InAttempt, Mode};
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
pub struct MethodCache {
    entries: Vec<Option<CacheEntry>>,
    /// Hits and misses since creation (diagnostics).
    pub hits: u64,
    /// Misses since creation.
    pub misses: u64,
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
        self.entries[Self::index(class, selector)] = Some(CacheEntry {
            class,
            selector,
            method,
            resolved,
            epoch,
        });
    }

    /// Empties the cache.
    pub fn clear(&mut self) {
        self.entries.iter_mut().for_each(|e| *e = None);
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
        if process.txn.is_some() {
            self.send_in::<InAttempt>(heap, process, selector, arity, lookup_class)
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
    pub(crate) fn send_in<M: Mode>(
        &mut self,
        heap: &mut Heap,
        process: &mut Process,
        selector: Oop,
        arity: usize,
        lookup_class: Option<Oop>,
    ) -> Step {
        if M::IN_ATTEMPT && self.code_changed(process) {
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
        let found = match self.lookup_cached(heap, class, selector) {
            Ok(f) => f,
            Err(e) => return Step::Error(e),
        };
        let Some((method, resolved)) = found else {
            return self.does_not_understand::<M>(heap, process, selector, arity);
        };
        let marker = match resolved {
            Resolved::Body | Resolved::Unknown => Marker::None,
            Resolved::Marker(m) => m,
            Resolved::Primitive(id) => {
                let entry = self.registry.entry(id);
                // H.1: refused while an attempt runs (its record exists). Without a record — the
                // rest of the step that ended the attempt, a step whose `Process.txn` a test set
                // by hand — the send is ordinary execution's: an `Error` there finds no boundary
                // to cross, and refusing its default action's `unhandledException` would signal
                // again for ever.
                if M::IN_ATTEMPT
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
                let fun = if M::IN_ATTEMPT {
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
                        // An exhaustion under a lease or a refused fill of fresh storage is an
                        // exception of this process, not a fatal error (ADR-018 C.3, C.6).
                        return self.primitive_error(heap, process, base, frames, e);
                    }
                };
                if !matches!(result, PrimResult::Park(_)) {
                    self.scratch.truncate(mark);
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
