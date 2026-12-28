//! Helpers shared by the facility primitives: trusted slot access with layout errors, symbols,
//! and a rooting guard for oops held across allocations.

use mt_authority::{Trusted, publish_slot_once_trusted, read_slot_trusted, write_slot_trusted};
use mt_core::Pid;
use mt_core::layout::{class_object, well_known_classes};
use mt_core::{Format, Oop};
use mt_heap::Heap;
use mt_interp::{Interpreter, PrimCall, PrimResult, VmError};
use mt_process::{FaultCompletion, Process};

/// The trusted token of the facility primitives.
pub(crate) const T: Trusted = Trusted::primitive();

/// A primitive result or a fatal error.
pub(crate) type Out = Result<PrimResult, VmError>;

/// `Ok(PrimResult::Return(v))`.
pub(crate) fn ret(v: Oop) -> Out {
    Ok(PrimResult::Return(v))
}

/// `Ok(PrimResult::Fail)`: the method body signals the documented exception.
pub(crate) fn fail() -> Out {
    Ok(PrimResult::Fail)
}

/// Signals an instance of the well-known class at `position` from the primitive (before any
/// effect): the receiver and arguments are dropped and the exception's resumption value, if
/// any, becomes the value of the send.
pub(crate) fn signal_well_known(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    position: usize,
    message: &str,
) -> Out {
    process.stack.truncate(call.base - 1);
    Ok(PrimResult::Control(interp.signal_well_known(
        heap,
        process,
        position,
        message,
        FaultCompletion::PushValue,
    )))
}

/// As [`signal_well_known`] for the global class `name`; a primitive failure when the image
/// has no such class.
pub(crate) fn signal_named(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    name: &str,
    message: &str,
) -> Out {
    process.stack.truncate(call.base - 1);
    match interp.signal_named(heap, process, name, message, FaultCompletion::PushValue) {
        Some(step) => Ok(PrimResult::Control(step)),
        None => fail(),
    }
}

/// Whether the process runs under the scheduler (has a slot) and may therefore park; a
/// process a host steps itself cannot.
pub(crate) fn is_scheduled(interp: &Interpreter, process: &Process) -> bool {
    interp.sched.slot(Pid(process.pid)).is_some()
}

/// `oop`, or `nil` for the null word (an unresolved symbol).
pub(crate) fn or_nil(interp: &Interpreter, oop: Oop) -> Oop {
    if oop.is_null() { interp.nil() } else { oop }
}

/// Trusted slot read of a runtime structure; a wrong format or index is a layout error.
///
/// No ownership check. It serves runtime-protected objects and completed values, storage the
/// primitive has just allocated, and storage the barrier has admitted for this access. A
/// primitive that receives application storage reads it through the barrier instead
/// ([`mt_authority::Trusted`], ADR-002).
///
/// A plain load in every mode (ADR-019 C.11, as `mt_interp`'s own `rt_slot`): a slot that may be
/// a shared location — a region-0 object's or a shared region's object's — is read with
/// [`rt_shared_slot`] (a `var` binding's `VALUE`, which no facility reads, with
/// `mt_authority::read_binding_trusted`).
pub(crate) fn rt_slot(heap: &Heap, oop: Oop, index: usize) -> Result<Oop, VmError> {
    read_slot_trusted(heap, oop, index, T).map_err(|_| VmError::Layout("slot read"))
}

/// Trusted slot write of a runtime structure under construction, under the rule of
/// [`rt_slot`]: no ownership check, no region-0 store validation and no access mode.
///
/// **ADR-019 C.11**: inside a transaction's attempt it writes only an object the attempt
/// allocated; application storage older than the attempt is written through the mode, runtime
/// bookkeeping through [`rt_set_bookkeeping_slot`] with its reason. Debug builds panic on a store,
/// inside an attempt attached to the worker, into an object outside the attempt's chunks
/// (`mt_authority::write_slot_trusted`); a site that runs only outside attempts keeps this
/// accessor, and the check holds it to that.
pub(crate) fn rt_set_slot(
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: Oop,
) -> Result<(), VmError> {
    write_slot_trusted(heap, oop, index, value, T).map_err(|_| VmError::Layout("slot write"))
}

/// [`rt_set_slot`] for a store into **runtime bookkeeping** (ADR-019 C.11; §16.7.2), exempt from
/// the debug check because a rollback must not undo it: ledger and table state, a handle's
/// outcome slots (only settlement writes them), an object the runtime allocated outside the
/// attempt's chunks to outlive it (C.6: an export's description, a reconstruction). Every call
/// states its reason in a comment; never for application storage older than an attempt.
pub(crate) fn rt_set_bookkeeping_slot(
    heap: &mut Heap,
    oop: Oop,
    index: usize,
    value: Oop,
) -> Result<(), VmError> {
    mt_authority::write_bookkeeping_slot_trusted(heap, oop, index, value, T)
        .map_err(|_| VmError::Layout("slot write"))
}

/// A trusted read of slot `index` of `oop` that may be a **shared location** (ADR-019 C.11, J.3):
/// a slot of a region-0 object or of a shared region's object (`mt_authority::shares`) through
/// `mode`'s `read_shared` — `Plain`'s ordinary protocol (D.2), the attempt's view (D.3) —, any
/// other slot [`rt_slot`]'s load; `mt_authority::read_shared_slot_trusted` with the mode's
/// refusal answered as the mode gave it, so that the failure encoder, its one caller, can tell a
/// read that cannot be made consistent (`ModeFault::Conflict`) from a broken layout. A slot outside
/// a pointer object is `ModeFault::Cell(CellError::Bounds)`, checked before the mode reads.
#[cfg_attr(debug_assertions, track_caller)]
pub(crate) fn rt_shared_slot<A: mt_authority::AccessMode>(
    mode: &mut A,
    tables: &mt_authority::SharedTables,
    heap: &Heap,
    oop: Oop,
    index: usize,
) -> Result<Oop, mt_authority::ModeFault> {
    let bounds = mt_authority::ModeFault::Cell(mt_authority::shared::CellError::Bounds);
    if !(oop.is_reference() && heap.format(oop).holds_oops() && index < heap.len(oop)) {
        return Err(bounds);
    }
    if mt_authority::shares(tables, heap, oop) {
        mt_authority::check_admitted(tables, heap, oop, mt_authority::Access::Read);
        return mode.read_shared(
            tables,
            heap,
            mt_authority::tm::Location::Slot {
                object: oop,
                slot: index,
            },
        );
    }
    read_slot_trusted(heap, oop, index, T).map_err(|_| bounds)
}

/// The bytes of the byte object `oop` for a trusted bulk read that may be **shared storage**
/// (ADR-019 C.11, J.3): borrowed from the heap, or — when the object `mt_authority::shares`, a
/// region-0 object or a shared region's — read unit by unit through `mode`'s `read_shared_unit`
/// into a copy, each 64-bit unit one shared access (D.1); `mt_authority::bytes_in_trusted` with
/// the mode's refusal answered as the mode gave it, as [`rt_shared_slot`] answers it. Anything
/// but a byte object is `ModeFault::Cell(CellError::Bounds)`.
#[cfg_attr(debug_assertions, track_caller)]
pub(crate) fn rt_shared_bytes<'h, A: mt_authority::AccessMode>(
    mode: &mut A,
    tables: &mt_authority::SharedTables,
    heap: &'h Heap,
    oop: Oop,
) -> Result<std::borrow::Cow<'h, [u8]>, mt_authority::ModeFault> {
    if !(oop.is_reference() && heap.format(oop) == Format::Bytes) {
        return Err(mt_authority::ModeFault::Cell(
            mt_authority::shared::CellError::Bounds,
        ));
    }
    if !mt_authority::shares(tables, heap, oop) {
        return Ok(std::borrow::Cow::Borrowed(heap.bytes(oop)));
    }
    mt_authority::check_admitted(tables, heap, oop, mt_authority::Access::Read);
    let len = heap.len(oop);
    let mut bytes = Vec::with_capacity(len);
    for unit in 0..len.div_ceil(8) {
        let word = mode.read_shared_unit(
            tables,
            heap,
            mt_authority::tm::Location::Slot {
                object: oop,
                slot: unit,
            },
        )?;
        let take = (len - unit * 8).min(8);
        bytes.extend_from_slice(&word.to_le_bytes()[..take]);
    }
    Ok(std::borrow::Cow::Owned(bytes))
}

/// Trusted publish-once of a runtime handle's slot: `value` replaces `expected` unless another
/// worker replaced it first, in which case the winner's value is kept and answered (lazily
/// materialised descriptions keep one identity across observers, §9.8.4, ADR-011 A.2). Under
/// ADR-019 C.11's debug check as [`rt_set_slot`]: its one caller, the futures' write-back of a
/// materialised description, runs only outside attempts (the futures module).
pub(crate) fn rt_publish_once(
    heap: &Heap,
    oop: Oop,
    index: usize,
    expected: Oop,
    value: Oop,
) -> Result<Oop, VmError> {
    publish_slot_once_trusted(heap, oop, index, expected, value, T)
        .map_err(|_| VmError::Layout("slot publish"))
}

/// A SmallInteger slot value.
pub(crate) fn rt_int(heap: &Heap, oop: Oop, index: usize) -> Result<i64, VmError> {
    rt_slot(heap, oop, index)?
        .small_integer_value()
        .ok_or(VmError::Layout("SmallInteger slot"))
}

/// `Oop::small_integer` for values that always fit (counts, indices, ids).
pub(crate) fn small(v: i64) -> Oop {
    Oop::small_integer(v).expect("value fits a SmallInteger")
}

/// Whether `oop` is the null word or `nil`.
pub(crate) fn is_nil(interp: &Interpreter, oop: Oop) -> bool {
    oop.is_null() || oop == interp.nil()
}

/// Whether `oop` is a byte object (Symbol or String) spelled `name`. A plain read of the bytes
/// (ADR-019 C.11): the names it compares are Symbols, immutable and untracked (C.9).
pub(crate) fn symbol_is(heap: &Heap, oop: Oop, name: &[u8]) -> bool {
    oop.is_reference() && heap.format(oop) == Format::Bytes && heap.bytes(oop) == name
}

/// The interned Symbol `name` (created when absent).
pub(crate) fn sym(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    name: &str,
) -> Result<Oop, VmError> {
    interp.intern(heap, process, name.as_bytes())
}

/// Whether `oop` is an instance of `class` or of one of its subclasses: a walk of class metadata
/// (runtime-protected class objects, untracked; a code change is ADR-019 B.10's).
pub(crate) fn is_kind_of(
    interp: &Interpreter,
    heap: &Heap,
    oop: Oop,
    class_position: usize,
) -> Result<bool, VmError> {
    let Some(wanted) = interp.well_known_class(class_position) else {
        return Ok(false);
    };
    let mut class = interp.class_of(heap, oop)?;
    while !is_nil(interp, class) {
        if interp.class_index_of_class(heap, class)? == wanted {
            return Ok(true);
        }
        class = rt_slot(heap, class, class_object::SUPERCLASS)?;
    }
    Ok(false)
}

/// The 0-based slot index of the instance variable `name` of `class` (a class object), looking
/// through the superclass chain in layout order; `None` when the class has no such variable.
/// Reads class metadata only (untracked, ADR-019 C.9, B.10).
pub(crate) fn slot_index_of(
    interp: &Interpreter,
    heap: &Heap,
    class: Oop,
    name: Oop,
) -> Result<Option<usize>, VmError> {
    let mut chain = Vec::new();
    let mut c = class;
    while !is_nil(interp, c) {
        chain.push(c);
        c = rt_slot(heap, c, class_object::SUPERCLASS)?;
    }
    let wanted = if name.is_reference() && heap.format(name) == Format::Bytes {
        heap.bytes(name).to_vec()
    } else {
        return Ok(None);
    };
    let mut index = 0usize;
    for &c in chain.iter().rev() {
        let names = rt_slot(heap, c, class_object::INSTANCE_VARIABLE_NAMES)?;
        if is_nil(interp, names) {
            continue;
        }
        for i in 0..heap.len(names) {
            let n = rt_slot(heap, names, i)?;
            if symbol_is(heap, n, &wanted) {
                return Ok(Some(index));
            }
            index += 1;
        }
    }
    Ok(None)
}

/// Whether `oop` is an instance of the well-known class at `position`.
pub(crate) fn is_well_known(interp: &Interpreter, heap: &Heap, oop: Oop, position: usize) -> bool {
    interp.is_instance_of_well_known(heap, oop, position)
}

/// The Array well-known class index.
pub(crate) fn array_class(interp: &Interpreter) -> Result<mt_core::ClassIndex, VmError> {
    interp.require_class(well_known_classes::ARRAY)
}

/// Roots oops in the interpreter's pinned set for the extent of a computation that allocates.
/// `hold` pushes, `get` re-reads (the collector may have moved the object), and `release`
/// truncates back to the mark; dropping without `release` leaks pins until the next call
/// truncates below them, so every path calls `release`.
pub(crate) struct Pins {
    mark: usize,
}

impl Pins {
    /// Opens a pin frame.
    pub(crate) fn open(interp: &mut Interpreter) -> Pins {
        Pins {
            mark: interp.pinned().len(),
        }
    }

    /// Pins `oop`; answers its handle.
    pub(crate) fn hold(&self, interp: &mut Interpreter, oop: Oop) -> usize {
        let pins = interp.pinned();
        pins.push(oop);
        pins.len() - 1
    }

    /// The current oop behind `handle`.
    pub(crate) fn get(&self, interp: &Interpreter, handle: usize) -> Oop {
        interp.pinned_roots()[handle]
    }

    /// Drops every pin of this frame.
    pub(crate) fn release(self, interp: &mut Interpreter) {
        interp.pinned().truncate(self.mark);
    }
}
