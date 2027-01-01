//! Globals, the transcript, the compiler and the host operations (`corpus/PRIMITIVES.md`
//! "System"; `corpus/Web-Server/PRIMITIVES.md`); since slice WS-A11.1 the class-definition
//! primitives of ADR-021 C.3 (`classDefine`, `classSeal`, `classBind`, `classUpdate`,
//! `globalBinding`, `globalRemove`) and the inspectors' and baseline's rows (`objectId`,
//! `ownerOf`, `collectionStats`, `tagBudget`; D.3, E.1, E.4 h); since slice WS-W2.1 the weak
//! references' counts (`weakStats`, ADR-023 D.5) and `#type : #weak` in the run-time definition
//! (A.6), since slice WS-W2.2 `#type : #ephemeron` too (D.1) and the ephemerons cleared; since
//! slice WS-R1P.4 the copy threads' count-up, placement and observer (`copyThreadStats`, ADR-032
//! D.3 to D.5).

use mt_authority::{AccessFault, Denied, read_bytes};
use mt_core::layout::{
    IMAGE_SHARED_TAG, association_object, class_object, global_binding, globals_table,
    special_objects, well_known_classes,
};
use mt_core::{Branch, Format, Oop, Pid, Tag};
use mt_heap::method_dictionary::MethodDictionary;
use mt_heap::{AllocRequest, Heap, Roots, Visit, WorldStop};
use mt_process::{FaultCompletion, Marker, Process, WaitReason};

use super::{PrimCall, PrimResult, fault, int_arg};
use crate::placeholders::global_names;
use crate::runtime::{
    declares_var, globals_search, rt_binding_value, rt_int, rt_set_slot, rt_slot, small, special,
    symbol_is,
};
use crate::send::{activate_method, malformed_dictionary};
use crate::traits::{
    BindingForm, ClassDefinitionSpec, ClassSideBinding, CompileRequest, DefinedKind, DefinedShape,
    EscapeSchemaSpec, ExportProjectionSpec, NullHost, SchemaDefault,
};
use crate::transactions::Mode;
use crate::{Interpreter, VmError};

type Out = Result<PrimResult, VmError>;

fn is_symbol(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    interp.is_instance_of_well_known(heap, oop, well_known_classes::SYMBOL)
}

/// Whether `oop` is a Symbol whose bytes can no longer change: a completed value (§1.3), which
/// `==` holds identical to every completed Symbol of its spelling, the interned one among them
/// (§1.1; `==` compares values by representation). An uncompleted Symbol — `Symbol
/// basicNew:` before `complete` — is mutable and is never a global's key (slice WS-K76's review).
fn is_completed_symbol(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    is_symbol(interp, heap, oop) && heap.branch(oop) == Branch::Value && heap.is_completed(oop)
}

/// Index of `key` in the globals table: a binary search of the table, sorted by name
/// (`globals_search`; slice WS-K76, the size audit's F7, where every lookup scanned the table).
/// The run of keys of `key`'s bytes is searched for `key` itself, as the scan compared every
/// entry by identity; failing that, a completed Symbol finds the run's key, the interned Symbol
/// of its spelling, to which it is `==` (`is_completed_symbol`; slice WS-K76's review: a copy
/// made by `Symbol basicNew:` and completed is no interned Symbol, and `globalAtPut` binds the
/// interned one in its place). A key that is no byte object, or an uncompleted Symbol not itself
/// a key, is bound to nothing.
fn global_index(interp: &Interpreter, heap: &Heap, key: Oop) -> Result<Option<usize>, VmError> {
    if !key.is_reference() || heap.format(key) != Format::Bytes {
        return Ok(None);
    }
    let globals = special(heap, interp, special_objects::GLOBALS)?;
    let keys = rt_slot(heap, globals, globals_table::KEYS)?;
    let size = rt_int(heap, globals, globals_table::SIZE)? as usize;
    let name = crate::runtime::rt_bytes(heap, key)?;
    let Ok(first) = globals_search(heap, keys, size, name)? else {
        return Ok(None);
    };
    let mut i = first;
    while i < size {
        let entry = rt_slot(heap, keys, i)?;
        if entry == key {
            return Ok(Some(i));
        }
        if crate::runtime::rt_bytes(heap, entry)? != name {
            break;
        }
        i += 1;
    }
    Ok(is_completed_symbol(interp, heap, key).then_some(first))
}

/// `SystemDictionary >> primAt:`, in mode `M` (ADR-019 C.1, C.11; §16.3, §3.4): the globals
/// table is code metadata — changed only by code modification behind a world stop, which inside
/// an attempt B.10's epoch compare covers — and is read with trusted loads; the binding's `VALUE`
/// is read through the mode (`rt_binding_value`). A sealed binding (tag 1, every binding after
/// the boot phase seals them, ADR-014) is immutable, a plain load (C.9); a `var` binding (region
/// 0: the boot phase's, a hand-built image's) is the shared location `Location::Binding`, under
/// the binding's own `OREC` (D.1, D.7; WS-T2.2) — `Plain`'s versioned read, which never observes
/// a commit in part (D.2), and inside an attempt the attempt's view, its own redo first and a
/// read-set entry of the binding (D.3).
pub fn global_at<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let key = call.arg(process, 0);
    if !is_symbol(interp, heap, key) {
        return Ok(PrimResult::Fail);
    }
    let Some(i) = global_index(interp, heap, key)? else {
        return Ok(PrimResult::Fail);
    };
    let globals = special(heap, interp, special_objects::GLOBALS)?;
    let bindings = rt_slot(heap, globals, globals_table::BINDINGS)?;
    let binding = rt_slot(heap, bindings, i)?;
    let read = rt_binding_value(
        &mut M::access(&mut process.attempt),
        &interp.authority,
        heap,
        binding,
    );
    match read {
        Ok(value) => Ok(PrimResult::Return(value)),
        Err(AccessFault::NoSuchSlot) => Err(VmError::Layout("global binding")),
        // A conflict retries the attempt (ADR-019 B.6), through `raise_fault`.
        Err(f) => Ok(fault(interp, heap, process, call, f)),
    }
}

/// `SystemDictionary >> at:put:` (§1.10, §28.3; ADR-014 §3): binds a new global or rebinds an
/// existing one, sealed or not, as **code modification**. Refused before any effect inside a
/// transaction (`TransactionEffectError`: ordinary code modification is forbidden there,
/// §28.3) and for a value that may not be shared (`BoundaryViolation`, ADR-011 E.3, §4.9). Then
/// the binding holds the value and is **sealed** — read-only (tag 1), so an ordinary store
/// (`storeGlobal`) or a reflective one into it fails with `ImmutableError` — and the
/// code-modification epoch advances, invalidating every assumption that depends on the binding
/// (the method cache today; Level 0 and the change records of M7 later). A sealed binding is
/// rebound by a physical store (`rebind`): it never becomes writable to another path, so no
/// ordinary store can slip in between.
pub fn global_at_put(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    // §16.8.2 (`crate::progress`): a change of code that keeps discarding a transaction waits.
    if let Some(waits) = interp.code_change_waits(process) {
        return Ok(waits);
    }
    // ADR-035 K.2 (slice WS-MV1, the review's M1): a private primitive method changes code
    // only in the load step or for an announcing caller; elsewhere its body announces.
    if !super::code_change_permitted(interp, heap, process, call) {
        return Ok(PrimResult::Fail);
    }
    let (key, value) = (call.arg(process, 0), call.arg(process, 1));
    // Slice WS-K76's review: a key is the interned Symbol of its name, so that the table, sorted
    // by name, holds one key a name and its binary search finds every global. A Symbol not
    // completed (`Symbol basicNew:` before `complete`) could change its bytes once bound, out of
    // the table's order: refused, the primitive failing before any effect into its method's body
    // (`privateAt:put:`, which signals `Error` 'cannot bind …').
    if !is_completed_symbol(interp, heap, key) {
        return Ok(PrimResult::Fail);
    }
    if process.txn.is_some() {
        process.stack.truncate(call.base - 1);
        return Ok(
            match interp.signal_named(
                heap,
                process,
                global_names::TRANSACTION_EFFECT_ERROR,
                "binding modification inside a transaction (code modification, §28.3)",
                FaultCompletion::PushValue,
            ) {
                Some(step) => PrimResult::Control(step),
                None => PrimResult::Fail,
            },
        );
    }
    // A global binding is shared storage (ADR-011 E.3, §4.9): the value must be admissible for
    // repeated sharing; `BoundaryViolation` before any binding is created or changed.
    if let Err(f) = mt_authority::shared_store_check(&interp.authority, heap, value) {
        return Ok(fault(interp, heap, process, call, f));
    }
    // A completed Symbol that is not the interned one — a copy made by `Symbol basicNew:` and
    // completed — is `==` to the interned Symbol of its spelling (§1.1): that one is the key,
    // interned if no Symbol of the spelling is (slice WS-K76's review), so the name is bound once
    // and found by every lookup. It replaces the argument in its stack slot, a root, which the
    // loop below reads; interning is a GC point.
    let name = crate::runtime::rt_bytes(heap, key)?.to_vec();
    let interned = interp.intern(heap, process, &name)?;
    process.stack[call.base] = interned;
    // The code-modification boundary (§28.3, ADR-015 H7): the binding and larger tables are
    // allocated first, then the table is re-read and changed with the world stopped, so no worker
    // reads a global half rebound or a table half shifted; preparation made stale by another
    // worker's change meanwhile is done again. `classBind` shares the two halves
    // (`prepare_global_binding`, `insert_global_under_stop`; ADR-021 C.3, slice WS-A11.1).
    loop {
        let mark = interp.scratch.len();
        interp.scratch.push(call.arg(process, 0));
        interp.scratch.push(call.arg(process, 1));
        if global_index(interp, heap, call.arg(process, 0))?.is_none() {
            prepare_global_binding(interp, heap, process, mark, mark + 1)?;
        }
        let mut stop = interp.stop_world(heap, process);
        let (key, value) = (call.arg(process, 0), call.arg(process, 1));
        let globals = special(&stop, interp, special_objects::GLOBALS)?;
        let bindings = rt_slot(&stop, globals, globals_table::BINDINGS)?;
        if let Some(i) = global_index(interp, &stop, key)? {
            let binding = rt_slot(&stop, bindings, i)?;
            rebind(&mut stop, binding, value);
            interp.bump_code_epoch();
            drop(stop);
            interp.scratch.truncate(mark);
            return Ok(PrimResult::Return(value));
        }
        if interp.scratch.len() == mark + 2 {
            // Another worker removed the binding meanwhile: prepare one.
            drop(stop);
            interp.scratch.truncate(mark);
            continue;
        }
        let binding = interp.scratch[mark + 2];
        let larger = (interp.scratch.len() == mark + 5)
            .then(|| (interp.scratch[mark + 3], interp.scratch[mark + 4]));
        if !insert_global_under_stop(interp, &mut stop, globals, key, binding, larger)? {
            drop(stop);
            interp.scratch.truncate(mark);
            continue;
        }
        interp.bump_code_epoch();
        drop(stop);
        interp.scratch.truncate(mark);
        return Ok(PrimResult::Return(call.arg(process, 1)));
    }
}

/// The preparation of a new global binding, outside the stop (`globalAtPut`'s first half, shared
/// with `classBind`): a fresh **sealed** binding `[key, value, Unlocked(0)]` in the image-shared
/// region (a global created at run time is sealed when bound, ADR-014 §3; the inline orec of its
/// VALUE starts `Unlocked(0)`, layout version 7, ADR-019 A.2) and, when the globals table is
/// full, larger KEYS and BINDINGS arrays — pushed onto the scratch holder: one entry, or three.
/// `key` and `value` are read from the scratch slots given, since every allocation is a GC point.
fn prepare_global_binding(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    key_slot: usize,
    value_slot: usize,
) -> Result<(), VmError> {
    let array_class = interp.require_class(well_known_classes::ARRAY)?;
    let binding = interp.alloc(
        heap,
        process,
        AllocRequest::pointers(array_class, global_binding::SLOT_COUNT)
            .with_tag(Tag(IMAGE_SHARED_TAG)),
    )?;
    rt_set_slot(heap, binding, global_binding::KEY, interp.scratch[key_slot])?;
    rt_set_slot(
        heap,
        binding,
        global_binding::VALUE,
        interp.scratch[value_slot],
    )?;
    rt_set_slot(
        heap,
        binding,
        global_binding::OREC,
        small(global_binding::OREC_UNLOCKED_ZERO),
    )?;
    heap.set_tag(binding, Tag::IMMUTABLE);
    interp.scratch.push(binding);
    let globals = special(heap, interp, special_objects::GLOBALS)?;
    let size = rt_int(heap, globals, globals_table::SIZE)? as usize;
    // Full when either array is (`insert_global_under_stop` moves both together).
    let full = [globals_table::KEYS, globals_table::BINDINGS]
        .into_iter()
        .map(|slot| rt_slot(heap, globals, slot).map(|array| size >= heap.len(array)))
        .collect::<Result<Vec<bool>, VmError>>()?
        .contains(&true);
    if full {
        for slot in [globals_table::KEYS, globals_table::BINDINGS] {
            let globals = special(heap, interp, special_objects::GLOBALS)?;
            let array = rt_slot(heap, globals, slot)?;
            let class = heap.class_index(array);
            let tag = heap.tag(array);
            let larger = interp.alloc(
                heap,
                process,
                AllocRequest::pointers(class, (size * 2).max(8)).with_tag(tag),
            )?;
            interp.scratch.push(larger);
        }
    }
    Ok(())
}

/// The insertion of a prepared `binding` for `key` into the globals table, with the world
/// stopped (`globalAtPut`'s second half, shared with `classBind`): a full table moves into the
/// `larger` KEYS and BINDINGS arrays when they were prepared and still fit — `false` otherwise,
/// and nothing changed: the caller prepares again —; the entry goes in at its sorted place (the
/// builder leaves KEYS sorted by byte order) and the size grows. The caller advances the epoch.
fn insert_global_under_stop(
    interp: &Interpreter,
    stop: &mut WorldStop<'_>,
    globals: Oop,
    key: Oop,
    binding: Oop,
    larger: Option<(Oop, Oop)>,
) -> Result<bool, VmError> {
    let mut keys = rt_slot(stop, globals, globals_table::KEYS)?;
    let mut bindings = rt_slot(stop, globals, globals_table::BINDINGS)?;
    let size = rt_int(stop, globals, globals_table::SIZE)? as usize;
    // Checked before anything moves (slice WS-K81): a SIZE beyond either array is no globals
    // table, refused with nothing changed. A full table (either array) moves into the prepared
    // larger arrays when both have room past SIZE; after it both arrays have a slot for the entry.
    if size > stop.len(keys) || size > stop.len(bindings) {
        return Err(VmError::Layout("globals table"));
    }
    if size >= stop.len(keys) || size >= stop.len(bindings) {
        let Some((larger_keys, larger_bindings)) =
            larger.filter(|(k, b)| stop.len(*k) > size && stop.len(*b) > size)
        else {
            return Ok(false);
        };
        for i in 0..size {
            let (k, b) = (stop.slot(keys, i), stop.slot(bindings, i));
            stop.set_slot(larger_keys, i, k);
            stop.set_slot(larger_bindings, i, b);
        }
        rt_set_slot(stop, globals, globals_table::KEYS, larger_keys)?;
        rt_set_slot(stop, globals, globals_table::BINDINGS, larger_bindings)?;
        (keys, bindings) = (larger_keys, larger_bindings);
    }
    // The place by the binary search (slice WS-K76): after every key whose name sorts before or
    // equal to the new one's, as the scan found it. The table is a sorted Array (its layout is
    // load-bearing), so the entries after the place shift up by one: one pass of the heap's plain
    // loads and stores under the stop, both arrays together (slice WS-K81; the size audit's F20,
    // where each entry went through the trusted accessors' checks). A package's classes are bound
    // one by one, each after its own class-side `initialize` (C.3), so no bulk insertion is made.
    let name = crate::runtime::rt_bytes(stop, key)?.to_vec();
    let at = match globals_search(stop, keys, size, &name)? {
        Ok(first) => {
            let mut end = first + 1;
            while end < size && crate::runtime::rt_bytes(stop, rt_slot(stop, keys, end)?)? == name {
                end += 1;
            }
            end
        }
        Err(i) => i,
    };
    for i in (at..size).rev() {
        let (k, b) = (stop.slot(keys, i), stop.slot(bindings, i));
        stop.set_slot(keys, i + 1, k);
        stop.set_slot(bindings, i + 1, b);
    }
    rt_set_slot(stop, keys, at, key)?;
    rt_set_slot(stop, bindings, at, binding)?;
    rt_set_slot(stop, globals, globals_table::SIZE, small(size as i64 + 1))?;
    let _ = interp;
    Ok(true)
}

/// The code-modification store into a global binding (ADR-014 §3): the value is written
/// physically and the binding is left sealed (tag 1). Every other path refuses to write a
/// sealed binding — the access barrier answers `ImmutableError`, the trusted slot writer refuses
/// tag 1 — so this is the only writer of a sealed binding.
fn rebind(heap: &mut Heap, binding: Oop, value: Oop) {
    heap.set_slot(binding, global_binding::VALUE, value);
    heap.set_tag(binding, Tag::IMMUTABLE);
}

/// Whether `process` is the privileged boot process: its home region is the image-shared
/// region (`Interpreter::new_shared_process`, ADR-009), which no application process has.
fn is_boot_process(interp: &Interpreter, process: &Process) -> bool {
    process.authority.home.region == interp.authority.shared_region()
}

/// The class side's declarations record of a class object (ADR-014): its metaclass's
/// `class_object::CLASS_SIDE_DECLARATIONS` Array; `None` for anything but a class object, `Some`
/// of `nil` for a metaclass without a record.
fn class_side_declarations(
    interp: &Interpreter,
    heap: &Heap,
    class: Oop,
) -> Result<Option<Oop>, VmError> {
    let metaclass = interp.class_of(heap, class)?;
    if !interp.is_instance_of_well_known(heap, metaclass, well_known_classes::METACLASS) {
        return Ok(None);
    }
    let declarations = rt_slot(heap, metaclass, class_object::CLASS_SIDE_DECLARATIONS)?;
    let is_record = declarations.is_reference()
        && declarations != interp.nil
        && heap.format(declarations) == Format::Pointers;
    Ok(Some(if is_record { declarations } else { interp.nil }))
}

/// `Class >> privateSealClassSide` and `SystemDictionary >> privateSealGlobals` (ADR-014 §1,
/// §3): seal class-side state and global bindings, answering the receiver (idempotent).
/// **Privileged**: only the boot process (the shared-region process that runs `Smalltalk
/// bootstrap`, ADR-009) may seal; in any other process, and inside a transaction, the primitive
/// fails into the method body. The run-time code-modification paths seal without it:
/// `globalAtPut` seals what it binds, and a value class defined at run time is sealed by its
/// definition (`mt_boot::define_value_class`).
///
/// - A class: every class-variable binding of the class whose name its declarations record
///   does not list with the form `var` — the record holds `{ name. form }` pairs since runtime
///   layout version 8 (ADR-021 F.1; `runtime::declares_var`) — becomes read-only (tag 1), so
///   the access barrier refuses ordinary and reflective stores with `ImmutableError` and reads
///   stay plain loads; then the record itself becomes read-only, which the class-side store
///   path reads as "class-side instance variables not declared `var` are constants"
///   (`Interpreter::is_sealed_class_side_slot`). A metaclass without a record gets an empty one
///   first.
/// - The system dictionary (`Smalltalk`): every global binding becomes read-only — the
///   `#globals` of the manifests, the class names and every other boot-time global; rebinding
///   one is `Smalltalk at:put:`.
///
/// A sealed tag is dispatched before any authority-cache probe (ADR-002), and only the boot
/// process runs, so no quiescence handshake is needed.
pub fn bindings_seal(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if process.txn.is_some() || !is_boot_process(interp, process) {
        return Ok(PrimResult::Fail);
    }
    // Sealing changes object headers (tags) that every worker reads: it runs with the world
    // stopped, like every other header change after allocation (ADR-015 §1, §5.2). The boot
    // phase that calls it has one worker, so the stop is immediate there.
    let receiver = call.receiver(process);
    if receiver == special(heap, interp, special_objects::SMALLTALK)? {
        let stop = interp.stop_world(heap, process);
        let globals = special(&stop, interp, special_objects::GLOBALS)?;
        let bindings = rt_slot(&stop, globals, globals_table::BINDINGS)?;
        let size = rt_int(&stop, globals, globals_table::SIZE)? as usize;
        for i in 0..size {
            let binding = rt_slot(&stop, bindings, i)?;
            stop.set_tag(binding, Tag::IMMUTABLE);
        }
        drop(stop);
        return Ok(PrimResult::Return(call.receiver(process)));
    }
    let Some(declarations) = class_side_declarations(interp, heap, receiver)? else {
        return Ok(PrimResult::Fail);
    };
    // A metaclass without a record gets an empty one, allocated before the stop.
    let mark = interp.scratch.len();
    if declarations == interp.nil {
        let array_class = interp.require_class(well_known_classes::ARRAY)?;
        let fresh = interp.alloc(
            heap,
            process,
            AllocRequest::pointers(array_class, 0).with_tag(Tag::RUNTIME),
        )?;
        interp.scratch.push(fresh);
    }
    let mut stop = interp.stop_world(heap, process);
    let class = call.receiver(process);
    let fresh = interp.scratch.get(mark).copied();
    seal_class_side(interp, &mut stop, class, fresh)?;
    drop(stop);
    interp.scratch.truncate(mark);
    Ok(PrimResult::Return(call.receiver(process)))
}

/// Seals the class side of the class object `class` from the host, outside every process of the
/// image (ADR-035 B.7, the administrator's decision D119 question 5 (a); slice WS-AP1):
/// `bindingsSeal`'s effect on a class, for `manytalk build --project`'s load step, which seals
/// an application's class sides once their class-side `initialize` ran in ordinary processes —
/// the boot process seals the kernel's, and no application code runs in it, so no privileged
/// process could seal them without sending a message to an application class. The caller is
/// the build's host thread between two runs of the executor: no process runs and no other
/// worker exists, so the header changes need no stop. A metaclass without a declarations record
/// gets an empty one first, `class` pinned across that allocation. Fails for anything but a
/// class object.
pub fn seal_class_side_by_host(
    interp: &mut Interpreter,
    heap: &mut Heap,
    class: Oop,
) -> Result<(), VmError> {
    let Some(declarations) = class_side_declarations(interp, heap, class)? else {
        return Err(VmError::MissingSelector("a class object to seal"));
    };
    let mut class = class;
    let fresh = if declarations == interp.nil {
        let array_class = interp.require_class(well_known_classes::ARRAY)?;
        interp.pinned().push(class);
        let fresh = interp.alloc_rooted(
            heap,
            &mut [],
            AllocRequest::pointers(array_class, 0).with_tag(Tag::RUNTIME),
        );
        class = interp.pinned().pop().expect("the class pinned above");
        Some(fresh?)
    } else {
        None
    };
    seal_class_side(interp, heap, class, fresh)
}

/// Seals the class side of `class` with the world stopped (ADR-014 §1; `bindingsSeal`'s
/// mechanism, shared with `classSeal`, ADR-021 C.3, and with the host's seal of an application's
/// class sides, [`seal_class_side_by_host`]): every class-variable binding whose name the
/// declarations record does not list with the form `var` becomes read-only (tag 1), then the
/// record itself. `fresh` is the empty record prepared for a metaclass without one.
fn seal_class_side(
    interp: &Interpreter,
    stop: &mut Heap,
    class: Oop,
    fresh: Option<Oop>,
) -> Result<(), VmError> {
    let metaclass = interp.class_of(stop, class)?;
    let declarations = match fresh {
        Some(fresh) => {
            stop.set_slot(metaclass, class_object::CLASS_SIDE_DECLARATIONS, fresh);
            fresh
        }
        None => rt_slot(stop, metaclass, class_object::CLASS_SIDE_DECLARATIONS)?,
    };
    let bindings = rt_slot(stop, class, class_object::CLASS_VARIABLES)?;
    if bindings.is_reference()
        && bindings != interp.nil
        && stop.format(bindings) == Format::Pointers
    {
        for i in 0..stop.len(bindings) {
            let binding = rt_slot(stop, bindings, i)?;
            let key = rt_slot(stop, binding, global_binding::KEY)?;
            let declared_var = declares_var(stop, declarations, key, interp.selectors.var_form);
            if !declared_var {
                stop.set_tag(binding, Tag::IMMUTABLE);
            }
        }
    }
    stop.set_tag(declarations, Tag::IMMUTABLE);
    Ok(())
}

/// `RuntimeDiagnostics class >> codeModificationEpoch` and `isSealed:` (§31 diagnostics;
/// ADR-014 §3): the code-modification epoch of §28.3 as an Integer — it advances with every
/// method installation and removal and every `Smalltalk at:put:` — and whether a class side (a
/// class argument) or a global binding (a Symbol naming a global) is sealed. Implementation
/// observations outside the logical APIs; the arity selects the answer. Fails for an argument
/// that is neither a class nor the name of a global.
pub fn code_modification_state(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if call.arity == 0 {
        // A counter of code modifications: it stays far below the SmallInteger range.
        let epoch = interp.told_code_epoch().min(1 << 60) as i64;
        return Ok(PrimResult::Return(small(epoch)));
    }
    let subject = call.arg(process, 0);
    if is_symbol(interp, heap, subject) {
        let Some(i) = global_index(interp, heap, subject)? else {
            return Ok(PrimResult::Fail);
        };
        let globals = special(heap, interp, special_objects::GLOBALS)?;
        let bindings = rt_slot(heap, globals, globals_table::BINDINGS)?;
        let binding = rt_slot(heap, bindings, i)?;
        return Ok(PrimResult::Return(
            interp.boolean(heap.tag(binding) == Tag::IMMUTABLE),
        ));
    }
    Ok(match class_side_declarations(interp, heap, subject)? {
        Some(declarations) => PrimResult::Return(
            interp.boolean(declarations != interp.nil && heap.tag(declarations) == Tag::IMMUTABLE),
        ),
        None => PrimResult::Fail,
    })
}

/// `SystemDictionary >> includesKey:`.
pub fn global_includes_key(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let key = call.arg(process, 0);
    let found = is_symbol(interp, heap, key) && global_index(interp, heap, key)?.is_some();
    Ok(PrimResult::Return(interp.boolean(found)))
}

/// `SystemDictionary >> keys`.
pub fn global_keys(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let globals = special(heap, interp, special_objects::GLOBALS)?;
    let keys = rt_slot(heap, globals, globals_table::KEYS)?;
    let size = rt_int(heap, globals, globals_table::SIZE)? as usize;
    Ok(PrimResult::Return(
        interp.copy_array(heap, process, keys, size)?,
    ))
}

/// `SystemDictionary >> boundClasses`, in mode `M` (slice WS-K76; the size audit's F7): a fresh
/// Array of the classes bound to their own names — every global whose value is a recorded class
/// whose `NAME` is the global's key, by identity, a retired version or a class declared at run
/// time and never bound being none of them —, in the table's order (by name). What the tools'
/// walks `Smalltalk keys do: [ :key | (Smalltalk at: key ifAbsent: …) … ]` selected, one lookup a
/// key; here one pass. Each binding's `VALUE` is read through the mode, as `globalAt` reads it
/// (ADR-019 C.11), a fault raised as there. The pass allocates nothing, so it sees the table at
/// one moment; the classes wait on the scratch holder for the one allocation.
pub fn global_bound_classes<M: Mode>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let globals = special(heap, interp, special_objects::GLOBALS)?;
    let keys = rt_slot(heap, globals, globals_table::KEYS)?;
    let bindings = rt_slot(heap, globals, globals_table::BINDINGS)?;
    let size = rt_int(heap, globals, globals_table::SIZE)? as usize;
    let mut found = Vec::new();
    for i in 0..size {
        let key = rt_slot(heap, keys, i)?;
        let binding = rt_slot(heap, bindings, i)?;
        let read = rt_binding_value(
            &mut M::access(&mut process.attempt),
            &interp.authority,
            heap,
            binding,
        );
        let value = match read {
            Ok(value) => value,
            Err(AccessFault::NoSuchSlot) => return Err(VmError::Layout("global binding")),
            Err(f) => return Ok(fault(interp, heap, process, call, f)),
        };
        // A class is runtime-protected (`Tag::RUNTIME`): checked before any slot of the value is
        // read by trusted access, as the speculative column requires of a behavior
        // (`primitives::speculative`; slice WS-K76's review); a look-alike a program built is no
        // class here.
        if value.is_reference()
            && heap.tag(value) == Tag::RUNTIME
            && interp.is_recorded_behavior(heap, value)
            && rt_slot(heap, value, class_object::NAME)? == key
        {
            found.push(value);
        }
    }
    let mark = interp.scratch.len();
    interp.scratch.extend_from_slice(&found);
    let array = interp.new_array_to_fill(heap, process, found.len());
    let result = array.and_then(|(array, rule)| {
        for j in 0..found.len() {
            let class = interp.scratch[mark + j];
            interp.fill_slot(heap, rule, array, j, class)?;
        }
        Ok(array)
    });
    interp.scratch.truncate(mark);
    Ok(PrimResult::Return(result?))
}

/// `SystemDictionary >> allClasses` (slice WS-K76; the size audit's F17): a fresh Array of the
/// linked classes sorted by name, from the world's list kept per code-modification epoch
/// ([`crate::class_order`]) — what `(Behavior withAllSubclassesOf: Object) sorted: [ :a :b |
/// (Behavior nameOf: a) <= (Behavior nameOf: b) ]`, the method's body, answers. Fails into that
/// body when the image is not what the walk expects. The list is taken before the allocation and
/// the class objects read from the class table after it, so the answer is the image's at one
/// epoch.
pub fn linked_classes_by_name(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let Some(order) = crate::class_order::sorted_linked_classes(interp, heap)? else {
        return Ok(PrimResult::Fail);
    };
    let (array, rule) = interp.new_array_to_fill(heap, process, order.classes.len())?;
    for (i, &index) in order.classes.iter().enumerate() {
        let class = heap
            .classes()
            .get(index)
            .ok_or(VmError::Layout("class table"))?
            .class_object;
        interp.fill_slot(heap, rule, array, i, class)?;
    }
    Ok(PrimResult::Return(array))
}

/// `SystemDictionary >> linkedClassNamed: aSymbol` (slice WS-K76; the size audit's F17): the
/// first class of `Behavior allSubclassesOf: Object` whose name is `== aSymbol` — a class
/// declared at run time and never bound, a retired version —, or `nil`: a binary search of the
/// world's sorted list ([`crate::class_order::first_named`]) where `classNamed:` of a name no
/// global binds walked every class. A completed Symbol is `==` to every Symbol of its spelling
/// (§1.1), so the names are compared by bytes. Fails into the method's body, that walk, for an
/// argument that is no completed Symbol (an uncompleted one compares by identity there) or an
/// image the walk does not expect.
pub fn linked_class_named(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let name = call.arg(process, 0);
    if !is_completed_symbol(interp, heap, name) {
        return Ok(PrimResult::Fail);
    }
    let Some(order) = crate::class_order::sorted_linked_classes(interp, heap)? else {
        return Ok(PrimResult::Fail);
    };
    let found = crate::class_order::first_named(interp, heap, &order, name)?;
    Ok(PrimResult::Return(found.unwrap_or(interp.nil)))
}

/// The bytes of a String argument, read with the process's authority in its own mode (ADR-019
/// C.11: the attempt's inside one — `compilerWarnings` is a diagnostic that runs there —; since
/// WS-A9.4's audit of bulk reads a region-0 or shared region's byte object is read unit by unit
/// through the mode, `mt_authority::read_bytes`).
fn string_arg(
    interp: &mut Interpreter,
    heap: &Heap,
    process: &mut Process,
    oop: Oop,
) -> Result<Vec<u8>, AccessFault> {
    for _ in 0..2 {
        match read_bytes(
            &mut crate::transactions::InAttempt::access(&mut process.attempt),
            &interp.authority,
            &mut process.authority,
            heap,
            oop,
        ) {
            Ok(b) => return Ok(b.to_vec()),
            Err(Denied::Retry) => continue,
            Err(Denied::Fault(f)) => return Err(f),
            Err(Denied::Wait(lease)) => return Err(AccessFault::Coordinate(lease)),
            Err(Denied::Turn) => return Err(AccessFault::Turn),
            Err(Denied::HeldBack(mark)) => return Err(AccessFault::HeldBack(mark)),
        }
    }
    Err(AccessFault::Ownership)
}

/// `TranscriptStream >> primWrite:`; `TransactionEffectError` inside a transaction (§6.7).
pub fn transcript_write(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let text = call.arg(process, 0);
    if !interp.is_instance_of_well_known(heap, text, well_known_classes::STRING)
        && !interp.is_instance_of_well_known(heap, text, well_known_classes::SYMBOL)
    {
        return Ok(PrimResult::Fail);
    }
    if process.txn.is_some() {
        process.stack.truncate(call.base - 1);
        return Ok(
            match interp.signal_named(
                heap,
                process,
                global_names::TRANSACTION_EFFECT_ERROR,
                "transcript output inside a transaction",
                FaultCompletion::PushValue,
            ) {
                Some(step) => PrimResult::Control(step),
                None => PrimResult::Fail,
            },
        );
    }
    let bytes = match string_arg(interp, heap, process, text) {
        Ok(b) => b,
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    // The device may be a pipe nobody reads: a managed wait, for which a stop does not wait.
    interp.in_host(heap, process, |host| {
        host.transcript_write(&bytes);
    });
    let answer = call.receiver(process);
    Ok(interp.answer_after_a_call(process, call, answer))
}

/// `TranscriptStream >> flush`.
pub fn transcript_flush(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    interp.in_host(heap, process, |host| host.transcript_flush());
    let answer = call.receiver(process);
    Ok(interp.answer_after_a_call(process, call, answer))
}

/// Runs `f` with the host taken out of the interpreter so that both the process and the
/// interpreter can serve as roots while the host allocates.
pub(super) fn with_host<T>(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    f: impl FnOnce(&mut dyn crate::traits::Host, &mut Heap, &mut dyn Roots) -> T,
) -> T {
    let mut host = std::mem::replace(&mut interp.host, Box::new(NullHost::default()));
    let result = {
        let mut roots: [&mut dyn Roots; 2] = [process, interp];
        let mut both = Both(&mut roots);
        f(host.as_mut(), heap, &mut both)
    };
    interp.host = host;
    result
}

struct Both<'a>(&'a mut [&'a mut dyn Roots; 2]);

impl Roots for Both<'_> {
    fn trace(&mut self, visit: Visit, visitor: &mut dyn FnMut(&mut Oop)) {
        for r in self.0.iter_mut() {
            r.trace(visit, visitor);
        }
    }

    fn held(&mut self, see: &mut dyn FnMut(mt_heap::Held)) {
        self.0.iter_mut().for_each(|r| r.held(see));
    }

    fn recall(&mut self, nil: Oop, reaches: &mut dyn FnMut(mt_heap::Reached) -> bool) {
        self.0.iter_mut().for_each(|r| r.recall(nil, reaches));
    }
}

/// `Compiler class >> evaluate:` / `evaluate:for:`: the host compiles a doit, the interpreter
/// activates it on the receiver with the caller's authority and allocation domain.
pub fn compiler_evaluate(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    // The numbers of the compiler, or its reader, are those of the declared order.
    #[cfg(feature = "reshape-stress")]
    let _declared = {
        let class = interp.class_of_code_or_scope(
            heap,
            interp.class_of(
                heap,
                if call.arity > 1 {
                    call.arg(process, 1)
                } else {
                    interp.nil
                },
            )?,
        );
        class.and_then(|class| interp.in_declared_order(heap, process, Some(class)))
    };
    let source = call.arg(process, 0);
    if !interp.is_instance_of_well_known(heap, source, well_known_classes::STRING)
        || process.txn.is_some()
    {
        return Ok(PrimResult::Fail);
    }
    let bytes = match string_arg(interp, heap, process, source) {
        Ok(b) => b,
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let receiver = if call.arity > 1 {
        call.arg(process, 1)
    } else {
        interp.nil
    };
    let class = if call.arity > 1 {
        interp.class_of(heap, receiver)?
    } else {
        Oop::NULL
    };
    let request = CompileRequest { receiver, class };
    let compiled = with_host(interp, heap, process, |host, heap, roots| {
        host.compile_and_install(heap, roots, &text, request)
    });
    let method = match compiled {
        Ok(method) => method,
        // The compiler's own message names the line, column, problem and fix (ADR-012: `declare
        // | var x |`); the workspace shows it instead of the body's generic fallback.
        Err(crate::traits::HostError::Compilation(message)) => {
            process.stack.truncate(call.base - 1);
            return Ok(
                match interp.signal_named(
                    heap,
                    process,
                    "CompilationError",
                    &message,
                    FaultCompletion::PushValue,
                ) {
                    Some(step) => PrimResult::Control(step),
                    None => PrimResult::Fail,
                },
            );
        }
        Err(_) => return Ok(PrimResult::Fail),
    };
    let receiver = if call.arity > 1 {
        call.arg(process, 1)
    } else {
        interp.nil
    };
    process.stack.truncate(call.base - 1);
    process.stack.push(receiver);
    activate_method(interp, heap, process, method, 0, Marker::None)?;
    Ok(PrimResult::Pushed)
}

/// `Compiler class >> compile: aString in: aBehavior classified: aSymbol` (ADR-021 B.1, slice
/// M7.0): the method twin of [`compiler_evaluate`]. The host compiles the String as a method in
/// the scope of `aBehavior` — a class or a metaclass object — and lowers it into the image with
/// `aSymbol` (or `nil`) as its category and its source kept, installing nothing
/// (`Host::compile_method`, `mt_boot::compile_method_into_image`); the verified `CompiledMethod`
/// is answered, and `Behavior >> addSelector:withMethod:` installs it (§28.3). A syntax, scope
/// or policy error signals `CompilationError` with the compiler's own message, as `evaluate:`
/// does. Fails into the method body — which signals the generic `CompilationError` — for a
/// source that is not a String, a scope that is neither a class nor a metaclass object the class
/// table records (slice WS-K34), a
/// category that is neither a Symbol nor `nil`, and a host without a compiler. Reflective
/// modification, forbidden in a transaction (§28.3): the effect gate signals
/// `TransactionEffectError` before the primitive runs, and the primitive fails if reached.
pub fn compiler_compile(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    // The numbers of the compiler, or its reader, are those of the declared order.
    #[cfg(feature = "reshape-stress")]
    let _declared = {
        let class = interp.class_of_code_or_scope(heap, call.arg(process, 1));
        class.and_then(|class| interp.in_declared_order(heap, process, Some(class)))
    };
    let source = call.arg(process, 0);
    let scope = call.arg(process, 1);
    let category = call.arg(process, 2);
    if !interp.is_instance_of_well_known(heap, source, well_known_classes::STRING)
        || process.txn.is_some()
    {
        return Ok(PrimResult::Fail);
    }
    // Slice WS-K34: a recorded class or metaclass, never one forged by `basicNew`, whose slots
    // the host would read as the scope's instance variables and class-variable bindings and lower
    // into a runtime-protected method the install primitive then trusts.
    let is_behavior = interp.is_class_object(heap, scope)
        || interp.is_instance_of_well_known(heap, scope, well_known_classes::METACLASS);
    if !is_behavior || !interp.is_recorded_behavior(heap, scope) {
        return Ok(PrimResult::Fail);
    }
    let category = if category == interp.nil {
        None
    } else if interp.is_instance_of_well_known(heap, category, well_known_classes::SYMBOL) {
        // A Symbol under construction is storage of whoever builds it.
        match string_arg(interp, heap, process, category) {
            Ok(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
            Err(f) => return Ok(fault(interp, heap, process, call, f)),
        }
    } else {
        return Ok(PrimResult::Fail);
    };
    let bytes = match string_arg(interp, heap, process, source) {
        Ok(b) => b,
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let compiled = with_host(interp, heap, process, |host, heap, roots| {
        host.compile_method(heap, roots, &text, scope, category.as_deref())
    });
    match compiled {
        Ok(method) => Ok(PrimResult::Return(method)),
        // The compiler's own message names the line, column, problem and fix, as `evaluate:`'s
        // does (ADR-012's merge note).
        Err(crate::traits::HostError::Compilation(message)) => {
            interp.signal_from_primitive(heap, process, call, "CompilationError", &message)
        }
        Err(_) => Ok(PrimResult::Fail),
    }
}

/// `Compiler class >> warningsFor:` / `warningsFor:for:` (slice A13): the boundary-capture
/// warnings of compiling the String as `evaluate:` / `evaluate:for:` would, as an Array of
/// Strings (`line L:C: message`), without compiling anything into the image or running it.
pub fn compiler_warnings(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let source = call.arg(process, 0);
    if !interp.is_instance_of_well_known(heap, source, well_known_classes::STRING) {
        return Ok(PrimResult::Fail);
    }
    let bytes = match string_arg(interp, heap, process, source) {
        Ok(b) => b,
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let (receiver, class) = if call.arity > 1 {
        let receiver = call.arg(process, 1);
        (receiver, interp.class_of(heap, receiver)?)
    } else {
        (interp.nil, Oop::NULL)
    };
    let request = CompileRequest { receiver, class };
    let warnings = match with_host(interp, heap, process, |host, heap, _roots| {
        host.compile_warnings(heap, &text, request)
    }) {
        Ok(warnings) => warnings,
        Err(_) => return Ok(PrimResult::Fail),
    };
    let (result, rule) = interp.new_array_to_fill(heap, process, warnings.len())?;
    let mark = interp.scratch.len();
    interp.scratch.push(result);
    for (i, warning) in warnings.iter().enumerate() {
        let string = match interp.new_string(heap, process, warning) {
            Ok(s) => s,
            Err(e) => {
                interp.scratch.truncate(mark);
                return Err(e);
            }
        };
        let result = interp.scratch[mark];
        if let Err(e) = interp.fill_slot(heap, rule, result, i, string) {
            interp.scratch.truncate(mark);
            return Err(e);
        }
    }
    let result = interp.scratch[mark];
    interp.scratch.truncate(mark);
    Ok(PrimResult::Return(result))
}

/// Authorizes a Read of every byte-object argument of a host operation under the process's
/// authority, before the host runs. The bytes of `netWrite`, the path of `fileRead`, the path
/// and contents of `fileWrite`, the paths and bytes of the data directory's primitives (ADR-T01
/// F row H5) and the names and bytes of the trust suite's (row H8) are among the argument contents a host operation reads
/// ([`crate::traits::Host::net_operation`]), and the host has no authority context, so the
/// primitive is their barrier (§4.1, ADR-002): an argument another principal owns fails with
/// `OwnershipError` before anything is read or submitted. An argument with slots is asked for where it
/// is read ([`host_list`]).
fn authorize_host_arguments(
    interp: &Interpreter,
    heap: &Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<(), AccessFault> {
    for i in 0..call.arity {
        let arg = call.arg(process, i);
        if arg.is_reference() && heap.format(arg) == Format::Bytes {
            crate::local_grants::resolve_object_of(
                interp,
                heap,
                process,
                arg,
                mt_authority::Access::Read,
            )?;
        }
    }
    Ok(())
}

/// The receiver and the arguments of a host operation as the host reads them (ADR-019 J.3, C.11):
/// a byte-object argument whose 64-bit units are shared locations — a region-0 object's or a shared
/// region's — is handed over as a private copy read unit by unit through `Plain`'s versioned
/// protocol (the host has no access mode, and these primitives are refused inside transactions,
/// H.2), each unit one shared access; an object with slots, and the bytes in them, as [`host_list`]
/// answers it; every other argument as itself. The copies are allocated in the process's home region
/// (the runtime's objects, ADR-018 C.2), each a GC point: the caller has authorized the arguments
/// ([`authorize_host_arguments`]) and holds nothing across. A loan over a shared region may begin
/// there, so each argument in one is asked for again before it is read; where it is refused, the host
/// has seen nothing.
fn host_arguments(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Result<Result<Vec<Oop>, AccessFault>, VmError> {
    let mark = interp.scratch.len();
    for i in 0..call.arity {
        let arg = call.arg(process, i);
        if !arg.is_reference() || arg == interp.nil {
            continue;
        }
        let read = mt_authority::Access::Read;
        let copy = match heap.format(arg) {
            Format::Bytes if mt_authority::shares(&interp.authority, heap, arg) => {
                match crate::local_grants::resolve_again(interp, heap, process, arg, read) {
                    Ok(()) => Ok(host_bytes(interp, heap, process, arg)?),
                    Err(f) => Err(f),
                }
            }
            Format::Pointers => host_list(interp, heap, process, call, i)?,
            _ => continue,
        };
        match copy {
            Ok(copy) => interp.scratch.extend([small(i as i64), copy]),
            Err(f) => {
                interp.scratch.truncate(mark);
                return Ok(Err(f));
            }
        }
    }
    let mut args: Vec<Oop> = (0..=call.arity)
        .map(|i| process.stack[call.base - 1 + i])
        .collect();
    for pair in interp.scratch[mark..].chunks(2) {
        if let (Some(i), Some(&copy)) = (pair[0].small_integer_value(), pair.get(1)) {
            args[i as usize + 1] = copy;
        }
    }
    interp.scratch.truncate(mark);
    Ok(Ok(args))
}

/// A copy for the host of `shared`, a byte object of region 0 or a shared region, which the process has
/// just been admitted to read.
fn host_bytes(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    shared: Oop,
) -> Result<Oop, VmError> {
    let bytes = mt_authority::bytes_in_trusted(
        &mut mt_authority::Plain,
        &interp.authority,
        heap,
        shared,
        mt_authority::Trusted::primitive(),
    )
    .map_err(|_| VmError::Layout("host argument bytes"))?
    .into_owned();
    let class = heap.class_index(shared);
    let tag = interp.runtime_tag(process)?;
    let copy = interp.alloc(
        heap,
        process,
        AllocRequest::bytes(class, bytes.len())
            .with_tag(tag)
            .for_runtime(),
    )?;
    heap.set_bytes(copy, &bytes);
    Ok(copy)
}

/// Argument `i` of a host operation, an object whose slots the host reads, and the bytes of the byte
/// objects in them: the handles of `netReady`, the paths of `sourcesDiverged`. Whether the process may read
/// the object and each one in its slots is asked here, since the host cannot ask; a refusal is answered
/// before the host has seen anything. Where the object, or a byte object in it, is shared, the host is
/// given an Array of the process's own with copies. An allocation for one copy can let a loan begin, so
/// each element is asked for directly before it is read. More than [`super::GRAPH_READ_NODES`] slots are
/// `NoSuchSlot`, for which the primitive fails, and none of them is read: there may be no safepoint from
/// the first to the last.
fn host_list(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    i: usize,
) -> Result<Result<Oop, AccessFault>, VmError> {
    let read = mt_authority::Access::Read;
    let list = call.arg(process, i);
    let size = interp.logical_len(heap, list);
    // The object itself first: one without elements is refused as well.
    let elements = crate::local_grants::resolve_object_of(interp, heap, process, list, read)
        .and_then(|_| match size {
            0..=super::GRAPH_READ_NODES => super::read_arguments(interp, heap, process, list, size),
            _ => Err(AccessFault::NoSuchSlot),
        });
    let elements = match elements {
        Ok(elements) => elements,
        Err(f) => return Ok(Err(f)),
    };
    let mut copied = mt_authority::shares(&interp.authority, heap, list);
    let mark = interp.scratch.len();
    interp.scratch.extend(elements);
    for at in mark..mark + size {
        let element = interp.scratch[at];
        if !element.is_reference() {
            continue;
        }
        if let Err(f) = crate::local_grants::resolve_object_of(interp, heap, process, element, read)
        {
            interp.scratch.truncate(mark);
            return Ok(Err(f));
        }
        if heap.format(element) == Format::Bytes
            && mt_authority::shares(&interp.authority, heap, element)
        {
            interp.scratch[at] = host_bytes(interp, heap, process, element)?;
            copied = true;
        }
    }
    let list = if copied {
        let copy = interp.new_runtime_object(heap, process, well_known_classes::ARRAY, size)?;
        for slot in 0..size {
            rt_set_slot(heap, copy, slot, interp.scratch[mark + slot])?;
        }
        copy
    } else {
        call.arg(process, i)
    };
    interp.scratch.truncate(mark);
    Ok(Ok(list))
}

/// The synchronous `Web-*` host primitives: forwarded to `Host::net_operation` by name; a
/// declined operation fails into the method body. A process the host does not admit to the
/// operation (`Host::admits`; since slice WS-MC1b `manytalk mcp`'s line channel, its serving
/// process's alone) fails before anything is read or done. A byte-object argument the process may
/// not read fails with `OwnershipError` first ([`authorize_host_arguments`]), and so does an Array that
/// it may not read, or that holds such an object ([`host_list`]); a shared one is
/// handed over as a copy read through the mode ([`host_arguments`]). Every one of them may wait —
/// for the disk, or for a free thread of the service pool, which even the clock's go through —, and
/// a stop waits for it; what is queued behind the process runs on other workers meanwhile
/// (`Interpreter::in_operating_system`, §27.2).
pub fn host_operation(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if !interp.host.admits(call.name, process.pid) {
        return Ok(PrimResult::Fail);
    }
    if let Err(f) = authorize_host_arguments(interp, heap, process, call) {
        return Ok(fault(interp, heap, process, call, f));
    }
    let args = match host_arguments(interp, heap, process, call)? {
        Ok(args) => args,
        Err(AccessFault::NoSuchSlot) => return Ok(PrimResult::Fail),
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    let name = call.name;
    let caller = host_caller(interp, process);
    let result = interp.in_operating_system(|interp| {
        with_host(interp, heap, process, |host, heap, roots| {
            host.caller(caller);
            host.net_operation(heap, roots, name, &args)
        })
    });
    Ok(match result {
        Ok(v) => interp.answer_after_a_call(process, call, v),
        // The method's body begins with a push, after which the loop looks for a requested yield.
        Err(_) => PrimResult::Fail,
    })
}

/// Who runs a host primitive (`Host::caller`; slice WS-MV3b, its review's M1): the actor of an
/// actor's turn — one caller for every turn of the actor —, else the process.
fn host_caller(interp: &Interpreter, process: &Process) -> crate::traits::HostCaller {
    match interp.turn_actor(process) {
        Some(actor) => crate::traits::HostCaller::Actor(
            (u64::from(actor.generation) << 32) | u64::from(actor.slot),
        ),
        None => crate::traits::HostCaller::Process(process.pid),
    }
}

/// The blocking-service primitives (`netAccept`, `netConnect`, `netRead`, `netWrite`, `fileRead`,
/// `fileWrite`, the data directory's seven of ADR-T01 F row H5, `dataAppend` to `dataTruncate`, the
/// trust suite's nine of row H8, `trustKeyGenerate` to `trustSecretDerive`, and the seven of rows H7
/// and H8 on connections, `netSecure` to `netOpened`; ADR-011 B.3): submitted, not performed. The first execution submits through `Host::submit`, records the service against the process and parks on `WaitReason::Service`; the
/// re-executed send finds `last_wait == Service(id)`, takes the completion and answers. A host
/// without a pool (`submit` unsupported) and a process outside the scheduler fall back to the
/// synchronous `net_operation`. The arguments are authorized before the first submission
/// ([`authorize_host_arguments`]); the host copies what it needs into the operation then, so the
/// re-executed send reads no argument.
pub fn host_service(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let pid = Pid(process.pid);
    let caller = host_caller(interp, process);
    if let Some(WaitReason::Service(id)) = process.last_wait {
        process.last_wait = None;
        let completion = with_host(interp, heap, process, |host, heap, roots| {
            host.caller(caller);
            host.completion(heap, roots, id)
        });
        return Ok(match completion {
            Some(Ok(v)) => PrimResult::Return(v),
            Some(Err(_)) => PrimResult::Fail,
            None => {
                // A spurious wake: the completion has not arrived; wait for it again.
                interp.sched.register_service(id, pid);
                PrimResult::Park(WaitReason::Service(id))
            }
        });
    }
    process.last_wait = None;
    if let Err(f) = authorize_host_arguments(interp, heap, process, call) {
        return Ok(fault(interp, heap, process, call, f));
    }
    let args = match host_arguments(interp, heap, process, call)? {
        Ok(args) => args,
        Err(AccessFault::NoSuchSlot) => return Ok(PrimResult::Fail),
        Err(f) => return Ok(fault(interp, heap, process, call, f)),
    };
    let name = call.name;
    if interp.sched.slot(pid).is_some() {
        let submitted = with_host(interp, heap, process, |host, heap, roots| {
            host.caller(caller);
            host.submit(heap, roots, name, &args)
        });
        match submitted {
            Ok(id) => {
                interp.sched.register_service(id, pid);
                return Ok(PrimResult::Park(WaitReason::Service(id)));
            }
            Err(crate::traits::HostError::Unsupported) => {}
            Err(_) => return Ok(PrimResult::Fail),
        }
    }
    host_operation(interp, heap, process, call)
}

/// `SystemClock class >> sleepMillis:` (ADR-011 B.3): `WaitReason::Sleep` on the scheduler's
/// clock (`mt_sched::Clock`, ADR-011 notes "WS-K3") — the virtual clock of `manytalk test`, on
/// which the sleep ends once nothing else can run and no service operation is pending, or the
/// monotonic clock of `manytalk run`, `manytalk serve` and the parallel executor, on which it
/// lasts its duration. A process outside the scheduler sleeps synchronously through the host.
pub fn clock_sleep(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    if let Some(WaitReason::Sleep(deadline)) = process.last_wait {
        process.last_wait = None;
        if interp.sched.now() >= deadline.0 {
            return Ok(PrimResult::Return(interp.nil));
        }
        return Ok(PrimResult::Park(WaitReason::Sleep(deadline)));
    }
    process.last_wait = None;
    let Some(millis) = int_arg(call, process, 0).filter(|m| *m >= 0) else {
        return Ok(PrimResult::Fail);
    };
    if interp.sched.slot(Pid(process.pid)).is_none() {
        return host_operation(interp, heap, process, call);
    }
    if millis == 0 {
        return Ok(PrimResult::Return(interp.nil));
    }
    let deadline = interp.sched.deadline_in(millis as u64);
    Ok(PrimResult::Park(WaitReason::Sleep(deadline)))
}

// ======================================================================================
// The class-definition primitives (ADR-021 C.3, C.8; §28.3, §1.7.1, §1.8, §4.9.1; slice
// WS-A11.1), every one reflective modification and refused inside a transaction by the
// effect gate (ADR-019 H.1) before it runs; `globalBinding` is an immutable read.
// ======================================================================================

/// How deep `classDefine` and `classUpdate` authorize the read of their argument graph
/// (`authorize_reads`): the Array of pairs, the pairs, their values (Arrays, Symbols, Strings),
/// the declarations and schema entries inside those, and their elements.
const DEFINITION_DEPTH: usize = 8;

/// One class-side declaration of a `ClassDefinition` or `ClassUpdate` argument (ADR-021 F.1):
/// its name, its form, the rule's source text of a `local`, `dynamic` or `once` declaration, and
/// for `classUpdate` the initial value of an added constant or `var` binding (`nil` otherwise).
struct Declaration {
    name: String,
    form: BindingForm,
    rule: Option<String>,
    value: Oop,
}

impl Declaration {
    /// Whether the form binds a facility (`local`, `dynamic`, `once`).
    fn has_facility(&self) -> bool {
        matches!(
            self.form,
            BindingForm::Local | BindingForm::Dynamic | BindingForm::Once
        )
    }

    /// The declaration as the host reads it.
    fn binding(&self) -> ClassSideBinding {
        ClassSideBinding {
            name: self.name.clone(),
            form: self.form,
            rule: self.rule.clone(),
        }
    }
}

/// A parsed `ClassUpdate` argument (ADR-021 C.3, `classUpdate`).
struct ParsedUpdate {
    /// `Some` when the update sets the comment (to a String, or to `nil`).
    comment: Option<Oop>,
    category: Option<Option<String>>,
    package: Option<Option<String>>,
    /// The class variables added, each with its form and its rule or initial value.
    additions: Vec<Declaration>,
}

/// Authorizes the reads of a `ClassDefinition` or `ClassUpdate` argument's graph with the
/// process's authority (ADR-002, §4.2; [`super::authorize_reads`]) down to [`DEFINITION_DEPTH`],
/// **skipping class objects**: a `#superclass` entry may be the class object itself —
/// runtime-protected metadata (§28.2) that every execution reads through its primitives and that
/// the graph walk would otherwise refuse with `OwnershipError` — and nothing of a class object is
/// read here but its identity, which `parse_definition` checks. Every other node is authorized
/// before its slots are walked; a graph with more slots than [`super::GRAPH_READ_NODES`] fails the
/// primitive. Instances of `skipped` are left to who reads them.
pub(super) fn authorize_definition_reads(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    argument: Oop,
    skipped: Option<mt_core::ClassIndex>,
) -> Option<PrimResult> {
    let mut seen = std::collections::HashSet::new();
    let mut slots = 0;
    let mut queue = std::collections::VecDeque::from([(argument, 0usize)]);
    while let Some((oop, step)) = queue.pop_front() {
        // Slice WS-K34: a recorded class alone is skipped; a forged one is authorized as the
        // process's storage it is.
        if !oop.is_reference()
            || !seen.insert(oop)
            || interp.is_recorded_behavior(heap, oop)
            || skipped.is_some_and(|class| heap.class_index(oop) == class)
        {
            continue;
        }
        if let Some(refused) = super::authorize_reads(interp, heap, process, call, &[oop], 0) {
            return Some(refused);
        }
        if step < DEFINITION_DEPTH && heap.format(oop).holds_oops() {
            slots += heap.len(oop);
            if slots > super::GRAPH_READ_NODES {
                return Some(PrimResult::Fail);
            }
            queue.extend((0..heap.len(oop)).map(|i| (heap.slot(oop, i), step + 1)));
        }
    }
    None
}

/// The text of a Symbol or String argument element.
pub(super) fn text_of(interp: &Interpreter, heap: &Heap, oop: Oop) -> Option<String> {
    (is_symbol(interp, heap, oop)
        || interp.is_instance_of_well_known(heap, oop, well_known_classes::STRING))
    .then(|| String::from_utf8_lossy(heap.bytes(oop)).into_owned())
}

/// Whether `oop` is an `Array`.
pub(super) fn is_array(interp: &Interpreter, heap: &Heap, oop: Oop) -> bool {
    interp.is_array(heap, oop)
}

/// The elements of an Array argument element.
pub(super) fn elements(
    interp: &Interpreter,
    heap: &Heap,
    oop: Oop,
    what: &str,
) -> Result<Vec<Oop>, String> {
    if !is_array(interp, heap, oop) {
        return Err(format!("{what} is not an Array"));
    }
    Ok((0..heap.len(oop)).map(|i| heap.slot(oop, i)).collect())
}

/// The `(key, value)` pairs of an argument: an Array of `key -> value` Associations or of
/// two-slot Arrays `{ key. value }`, the keys Symbols. `nil` is no pairs.
pub(super) fn pairs_of(
    interp: &Interpreter,
    heap: &Heap,
    oop: Oop,
    what: &str,
) -> Result<Vec<(String, Oop)>, String> {
    if oop == interp.nil {
        return Ok(Vec::new());
    }
    let association = interp.global_class(heap, global_names::ASSOCIATION);
    let mut pairs = Vec::new();
    for entry in elements(interp, heap, oop, what)? {
        let (key, value) = if entry.is_reference()
            && association.is_some_and(|a| heap.class_index_of(entry) == Some(a))
            && heap.len(entry) >= association_object::SLOT_COUNT
        {
            (
                heap.slot(entry, association_object::KEY),
                heap.slot(entry, association_object::VALUE),
            )
        } else if is_array(interp, heap, entry) && heap.len(entry) == 2 {
            (heap.slot(entry, 0), heap.slot(entry, 1))
        } else {
            return Err(format!(
                "{what}: every entry is a key -> value Association or a {{ key. value }} pair"
            ));
        };
        let Some(key) = text_of(interp, heap, key).filter(|_| is_symbol(interp, heap, key)) else {
            return Err(format!("{what}: a key is not a Symbol"));
        };
        pairs.push((key, value));
    }
    Ok(pairs)
}

/// The names of an Array of Symbols or Strings (`#instVars`, `#fields`, `#equalityKey`).
pub(super) fn names_of(
    interp: &Interpreter,
    heap: &Heap,
    oop: Oop,
    what: &str,
) -> Result<Vec<String>, String> {
    if oop == interp.nil {
        return Ok(Vec::new());
    }
    elements(interp, heap, oop, what)?
        .into_iter()
        .map(|e| text_of(interp, heap, e).ok_or_else(|| format!("{what}: a name is not a Symbol")))
        .collect()
}

/// One class-side declaration of `#classVars` or `#classInstVars` (ADR-021 F.1): a Symbol or a
/// String in the header's own grammar (`#Limit`, `'var Hits'`, `'local Cache := [ Dictionary new
/// ]'`: the words before `:=` are an optional form and the name, the text after it the rule), or
/// an Array `{ name. form }` or `{ name. form. third }` — B6.1's `VariableDeclaration` — with
/// `form` one of `#constant #var #local #dynamic #once` or `nil` (a constant) and `third` the
/// rule's source text (a String) for `local`, `dynamic` and `once`, the binding's initial value
/// for a constant or `var` (`classUpdate` only; `classDefine` refuses it). The rule is not read
/// here: the host reads the whole declaration with the Tonel reader's grammar.
fn declaration_of(
    interp: &Interpreter,
    heap: &Heap,
    oop: Oop,
    what: &str,
) -> Result<Declaration, String> {
    if let Some(text) = text_of(interp, heap, oop) {
        let (words, rule) = match text.split_once(":=") {
            Some((words, rule)) => (words, Some(rule.trim().to_string())),
            None => (text.as_str(), None),
        };
        let words: Vec<&str> = words.split_whitespace().collect();
        let (name, form) = match words.as_slice() {
            [name] => (name.to_string(), BindingForm::Constant),
            [marker, name] => match BindingForm::from_marker(marker) {
                Some(form) => (name.to_string(), form),
                None => {
                    return Err(format!(
                        "{what}: {marker:?} is not a form marker (var, local, dynamic or once; §4.9.1)"
                    ));
                }
            },
            _ => {
                return Err(format!(
                    "{what}: {text:?} is not a declaration (a name, a form marker and a name, and a rule after :=)"
                ));
            }
        };
        return Ok(Declaration {
            name,
            form,
            rule,
            value: interp.nil,
        });
    }
    let parts = elements(interp, heap, oop, what)?;
    let (name, form, third) = match parts.as_slice() {
        [name, form] => (*name, *form, interp.nil),
        [name, form, third] => (*name, *form, *third),
        _ => {
            return Err(format!(
                "{what}: a declaration is a name, {{ name. form }} or {{ name. form. rule }}"
            ));
        }
    };
    let Some(name) = text_of(interp, heap, name) else {
        return Err(format!("{what}: a declared name is not a Symbol"));
    };
    let form = if form == interp.nil {
        BindingForm::Constant
    } else {
        match text_of(interp, heap, form).filter(|_| is_symbol(interp, heap, form)) {
            Some(word) if word == "constant" => BindingForm::Constant,
            Some(word) => BindingForm::from_marker(&word).ok_or_else(|| {
                format!("{what}: #{word} is not a form (var, local, dynamic or once; §4.9.1)")
            })?,
            None => return Err(format!("{what}: the form of {name} is not a Symbol")),
        }
    };
    let mut declaration = Declaration {
        name,
        form,
        rule: None,
        value: interp.nil,
    };
    if declaration.has_facility() {
        if third != interp.nil {
            if !interp.is_instance_of_well_known(heap, third, well_known_classes::STRING) {
                return Err(format!(
                    // ADR-021 F.1.
                    "{what}: the rule of {} is its source text, a String",
                    declaration.name
                ));
            }
            declaration.rule = Some(String::from_utf8_lossy(heap.bytes(third)).into_owned());
        }
    } else {
        declaration.value = third;
    }
    Ok(declaration)
}

/// The declarations of a definition's `#classVars` or `#classInstVars`: a constant or `var`
/// binding takes no value in a definition (the class-side `initialize` binds it).
fn declarations_of(
    interp: &Interpreter,
    heap: &Heap,
    oop: Oop,
    what: &str,
) -> Result<Vec<ClassSideBinding>, String> {
    if oop == interp.nil {
        return Ok(Vec::new());
    }
    let mut declared = Vec::new();
    for entry in elements(interp, heap, oop, what)? {
        let declaration = declaration_of(interp, heap, entry, what)?;
        if declaration.value != interp.nil {
            return Err(format!(
                "{what}: {} is bound by the class-side initialize, not by a value in the definition",
                declaration.name
            ));
        }
        declared.push(declaration.binding());
    }
    Ok(declared)
}

/// A literal reconstruction default of an escape schema's omission.
fn schema_default(interp: &Interpreter, heap: &Heap, oop: Oop) -> Result<SchemaDefault, String> {
    if oop == interp.nil {
        return Ok(SchemaDefault::Nil);
    }
    if oop == interp.true_object {
        return Ok(SchemaDefault::Boolean(true));
    }
    if oop == interp.false_object {
        return Ok(SchemaDefault::Boolean(false));
    }
    if let Some(value) = oop.small_integer_value() {
        return Ok(SchemaDefault::Integer(value));
    }
    if let Some(text) = text_of(interp, heap, oop) {
        return Ok(if is_symbol(interp, heap, oop) {
            SchemaDefault::Symbol(text)
        } else {
            SchemaDefault::Text(text)
        });
    }
    Err("escapeSchema: a reconstruction default is a literal (nil, a Boolean, an Integer, a String or a Symbol)".into())
}

/// Pairs of `name -> Symbol` (schema fields, constraints, projection fields).
fn symbol_pairs(
    interp: &Interpreter,
    heap: &Heap,
    oop: Oop,
    what: &str,
) -> Result<Vec<(String, String)>, String> {
    pairs_of(interp, heap, oop, what)?
        .into_iter()
        .map(|(key, value)| {
            match text_of(interp, heap, value).filter(|_| is_symbol(interp, heap, value)) {
                Some(symbol) => Ok((key, symbol)),
                None => Err(format!("{what}: the value of {key} is not a Symbol")),
            }
        })
        .collect()
}

/// The `#escapeSchema` of a definition (§19.11.1): `{ #tag -> Symbol. #delivery -> Symbol.
/// #fields -> pairs. #omitting -> pairs. #causalLimit -> Integer. #resumption -> Symbol.
/// #summary -> pairs }`.
fn escape_schema_of(
    interp: &Interpreter,
    heap: &Heap,
    oop: Oop,
) -> Result<EscapeSchemaSpec, String> {
    let what = "escapeSchema";
    let mut schema = EscapeSchemaSpec {
        tag: String::new(),
        delivery: None,
        fields: Vec::new(),
        omitting: Vec::new(),
        causal_limit: None,
        resumption: None,
        summary: Vec::new(),
    };
    let optional_symbol = |value: Oop, key: &str| {
        if value == interp.nil {
            return Ok(None);
        }
        text_of(interp, heap, value)
            .filter(|_| is_symbol(interp, heap, value))
            .map(Some)
            .ok_or_else(|| format!("escapeSchema: #{key} is not a Symbol"))
    };
    for (key, value) in pairs_of(interp, heap, oop, what)? {
        match key.as_str() {
            "tag" => {
                schema.tag = text_of(interp, heap, value)
                    .filter(|_| is_symbol(interp, heap, value))
                    .ok_or("escapeSchema: #tag is not a Symbol")?;
            }
            "delivery" => schema.delivery = optional_symbol(value, "delivery")?,
            "fields" => schema.fields = symbol_pairs(interp, heap, value, "escapeSchema fields")?,
            "resumption" => schema.resumption = optional_symbol(value, "resumption")?,
            "summary" => {
                schema.summary = symbol_pairs(interp, heap, value, "escapeSchema summary")?;
            }
            "omitting" => {
                schema.omitting = pairs_of(interp, heap, value, "escapeSchema omitting")?
                    .into_iter()
                    .map(|(field, default)| Ok((field, schema_default(interp, heap, default)?)))
                    .collect::<Result<_, String>>()?;
            }
            "causalLimit" => {
                schema.causal_limit = if value == interp.nil {
                    None
                } else {
                    Some(
                        value
                            .small_integer_value()
                            .filter(|n| *n >= 0)
                            .ok_or("escapeSchema: #causalLimit is not a non-negative Integer")?,
                    )
                };
            }
            other => return Err(format!("escapeSchema: unknown key #{other}")),
        }
    }
    if schema.tag.is_empty() {
        return Err("escapeSchema: #tag is required".into());
    }
    Ok(schema)
}

/// The `#exportProjection` of a definition (ADR-016 §3), the shape `valueClassDeclare`'s
/// `exportProjection:` takes: `{ #fields -> pairs. #limits -> pairs }`.
fn export_projection_of(
    interp: &Interpreter,
    heap: &Heap,
    oop: Oop,
) -> Result<ExportProjectionSpec, String> {
    let mut projection = ExportProjectionSpec::default();
    for (key, value) in pairs_of(interp, heap, oop, "exportProjection")? {
        match key.as_str() {
            "fields" => {
                projection.fields = symbol_pairs(interp, heap, value, "exportProjection fields")?;
            }
            "limits" => {
                projection.limits = pairs_of(interp, heap, value, "exportProjection limits")?
                    .into_iter()
                    .map(|(limit, value)| {
                        value
                            .small_integer_value()
                            .map(|v| (limit, v))
                            .ok_or("exportProjection: a limit is not an Integer".to_string())
                    })
                    .collect::<Result<_, String>>()?;
            }
            other => projection.unknown.push(other.to_string()),
        }
    }
    Ok(projection)
}

/// The class object a `#superclass` entry names: a class object, or the Symbol of a bound
/// class.
fn superclass_of(interp: &Interpreter, heap: &Heap, oop: Oop) -> Result<Oop, String> {
    // Slice WS-K34: a class the class table records — a forged one, given or bound under a name
    // by `Smalltalk at:put:`, would become the new class's SUPERCLASS, and the new class's
    // lookup would walk its method dictionary.
    let is_class =
        |oop: Oop| interp.is_class_object(heap, oop) && interp.is_recorded_behavior(heap, oop);
    if is_class(oop) {
        return Ok(oop);
    }
    if is_symbol(interp, heap, oop) {
        let name = String::from_utf8_lossy(heap.bytes(oop)).into_owned();
        return match interp.global(heap, &name) {
            Some(class) if is_class(class) => Ok(class),
            _ => Err(format!("superclass: #{name} is not the name of a class")),
        };
    }
    Err("superclass: not a class or the name of one".into())
}

/// ADR-023 A.6's refusal of named instance variables under `#type : #weak`, its own or inherited
/// (slice WS-W2.1): every slot of a weak object is weak, so a named one would be weak without
/// saying so. The text of `mt_syntax::tonel::WEAK_INSTANCE_VARIABLES_REFUSED`, which the boot
/// planner, the Tonel reader, `ClassDefinitionReader` and the host's `define_class` give too.
const WEAK_INSTANCE_VARIABLES_REFUSED: &str = "#type #weak takes no named instance variable, its own or inherited: every slot of a weak object is weak; keep strong state in a class that holds a WeakArray in an instance variable, as WeakIdentitySet does";

/// The classes that take no subclass in M8, by their names, with their refusals (ADR-023 A.6;
/// slice WS-W1.1): the twin of `mt_syntax::tonel::UNSUBCLASSABLE_CLASSES` and the texts of its
/// `unsubclassable_message`, after `superclass: ` — the boot planner, the Tonel reader and the
/// in-image `ClassDefinitionReader` refuse the same classes with the same texts. Since slice
/// WS-K93 (the administrator's decision D190 (4)) `UndefinedObject`, `True` and `False` too: nil,
/// true and false are the one instance of their class each. Recognised by name as the two are,
/// so a superclass given as the class or as its Symbol is refused alike, and so is a new version
/// of an existing class (a migration) re-parented under one of them.
const UNSUBCLASSABLE_CLASSES: [(&str, &str); 5] = [
    (
        "WeakArray",
        "WeakArray takes no subclass: the elements of a subclass would not be weak; keep a WeakArray in an instance variable, as WeakIdentitySet does",
    ),
    (
        "Ephemeron",
        "Ephemeron takes no subclass: a subclass would hold its key strongly; keep Ephemerons in an instance variable, as WeakIdentityKeyDictionary does",
    ),
    (
        "UndefinedObject",
        "UndefinedObject takes no subclass: nil, true and false are the one instance of their class each, by definition; a subclass's instance would inherit isNil or ifTrue: answering as nil or a Boolean, while every inlined site and the identity test take it for another object; a class that wants their protocol copies it into a hierarchy of its own",
    ),
    (
        "True",
        "True takes no subclass: nil, true and false are the one instance of their class each, by definition; a subclass's instance would inherit isNil or ifTrue: answering as nil or a Boolean, while every inlined site and the identity test take it for another object; a class that wants their protocol copies it into a hierarchy of its own",
    ),
    (
        "False",
        "False takes no subclass: nil, true and false are the one instance of their class each, by definition; a subclass's instance would inherit isNil or ifTrue: answering as nil or a Boolean, while every inlined site and the identity test take it for another object; a class that wants their protocol copies it into a hierarchy of its own",
    ),
];

/// The classes whose one instance each is nil, true and false (the administrator's decision D190):
/// `classDefine` refuses their names, so no new version of them is made (slice WS-K93).
const SINGLETON_CLASS_NAMES: [&str; 3] = ["UndefinedObject", "True", "False"];

/// Parses and validates the shape of a `ClassDefinition` argument (ADR-021 C.3, the keys of the
/// Tonel header): the problems the primitive decides before the host lowers anything — the
/// kinds of every entry, `Object` as the superclass (§1, F.7), a privileged-domain superclass
/// (§1.8), since slice WS-W1.1 a superclass that takes no subclass in M8 (`WeakArray`,
/// `Ephemeron`) — since slice WS-W2.1 `#weak` is admitted (`DefinedShape::Weak`), an identity
/// class's without named instance variables, its own or inherited, and since slice WS-W2.2
/// `#ephemeron` (`DefinedShape::Ephemeron`, ADR-023 A.6, D.1), an identity class's whose first
/// named instance variable is the key —, a bound name, an unknown key, a value given to a
/// constant or `var` binding. The declarations' grammar and their rules are the host's
/// (`mt_boot::runtime_declaration`).
fn parse_definition(
    interp: &Interpreter,
    heap: &Heap,
    definition: Oop,
) -> Result<ClassDefinitionSpec, String> {
    let mut spec = ClassDefinitionSpec {
        name: String::new(),
        superclass: Oop::NULL,
        kind: DefinedKind::Identity,
        shape: DefinedShape::Pointers,
        instance_variables: Vec::new(),
        equality_key: None,
        constraints: Vec::new(),
        class_variables: Vec::new(),
        class_instance_variables: Vec::new(),
        category: None,
        package: None,
        comment: None,
        escape_schema: None,
        export_projection: None,
    };
    let mut inst_vars = Vec::new();
    let mut fields = Vec::new();
    let mut key_given = None;
    for (key, value) in pairs_of(interp, heap, definition, "a class definition")? {
        match key.as_str() {
            "name" => {
                spec.name = text_of(interp, heap, value)
                    .filter(|_| is_symbol(interp, heap, value))
                    .ok_or("name: not a Symbol")?;
            }
            "superclass" => spec.superclass = superclass_of(interp, heap, value)?,
            "kind" => {
                spec.kind = match text_of(interp, heap, value)
                    .filter(|_| is_symbol(interp, heap, value))
                    .as_deref()
                {
                    Some("identity") => DefinedKind::Identity,
                    Some("value") => DefinedKind::Value,
                    Some("abstract") => DefinedKind::Abstract,
                    _ => return Err("kind: one of #identity, #value or #abstract".into()),
                };
            }
            "type" => {
                spec.shape = match text_of(interp, heap, value)
                    .filter(|_| is_symbol(interp, heap, value))
                    .as_deref()
                {
                    Some("pointers" | "normal") => DefinedShape::Pointers,
                    Some("variable") => DefinedShape::Variable,
                    Some("variableByte" | "bytes") => DefinedShape::Bytes,
                    Some("variableWord" | "words") => DefinedShape::Words,
                    // ADR-023 A.6, B.2 (slice WS-W2.1): admitted with the collector's weak policy;
                    // the host refuses named instance variables under it (`define_class`).
                    Some("weak") => DefinedShape::Weak,
                    // ADR-023 A.6, D.1 (slice WS-W2.2): admitted with the heap's ephemeron format
                    // and the collector's fixpoint; a value class meets the host's refusal of
                    // every shape but the pointers one.
                    Some("ephemeron") => DefinedShape::Ephemeron,
                    _ => {
                        return Err(
                            "type: one of #pointers, #variable, #variableByte, #variableWord, #weak or #ephemeron"
                                .into(),
                        );
                    }
                };
            }
            "instVars" => inst_vars = names_of(interp, heap, value, "instVars")?,
            "fields" => fields = names_of(interp, heap, value, "fields")?,
            "equalityKey" => {
                key_given = Some(if value == interp.nil {
                    None
                } else {
                    Some(names_of(interp, heap, value, "equalityKey")?)
                });
            }
            "constraints" => spec.constraints = symbol_pairs(interp, heap, value, "constraints")?,
            "classVars" => {
                spec.class_variables = declarations_of(interp, heap, value, "classVars")?;
            }
            "classInstVars" => {
                spec.class_instance_variables =
                    declarations_of(interp, heap, value, "classInstVars")?;
            }
            "category" | "package" => {
                let text = if value == interp.nil {
                    None
                } else {
                    Some(
                        text_of(interp, heap, value)
                            .ok_or_else(|| format!("{key}: not a Symbol or a String"))?,
                    )
                };
                if key == "category" {
                    spec.category = text;
                } else {
                    spec.package = text;
                }
            }
            "comment" => {
                spec.comment = if value == interp.nil {
                    None
                } else if interp.is_instance_of_well_known(heap, value, well_known_classes::STRING)
                {
                    Some(String::from_utf8_lossy(heap.bytes(value)).into_owned())
                } else {
                    return Err("comment: not a String".into());
                };
            }
            "domain" => {
                if value != interp.nil {
                    return Err(
                        "domain: a privileged equality domain is refused at run time (§1.8)".into(),
                    );
                }
            }
            "escapeSchema" => {
                if value != interp.nil {
                    spec.escape_schema = Some(escape_schema_of(interp, heap, value)?);
                }
            }
            "exportProjection" => {
                if value != interp.nil {
                    spec.export_projection = Some(export_projection_of(interp, heap, value)?);
                }
            }
            other => return Err(format!("unknown key #{other} in a class definition")),
        }
    }
    if spec.name.is_empty() {
        return Err("name: a class definition names its class".into());
    }
    if spec.superclass.is_null() {
        return Err("superclass: a class definition names its superclass".into());
    }
    // §1, F.7: `Object` has exactly two direct subclasses, `ValueObject` and `IdentityObject` —
    // three since ADR-T01's decision T10, `RemoteObject` the third, a kernel class (B.1) —; no
    // class is defined under it at run time.
    let object = interp
        .well_known_class(well_known_classes::OBJECT)
        .and_then(|index| interp.class_object(heap, index).ok());
    if object == Some(spec.superclass) {
        return Err(
            // ADR-021 F.7, ADR-T01 B.1.
            "superclass: Object has exactly three direct subclasses, ValueObject, IdentityObject and RemoteObject (§1): define the class under one of them".into(),
        );
    }
    // ADR-023 A.6 (slice WS-W1.1): `WeakArray` and `Ephemeron` take no subclass in M8, and since
    // slice WS-K93 (D190 (4)) `UndefinedObject`, `True` and `False` none at all. They are
    // recognised by the name in the superclass's NAME slot — the kernel's class or a version of
    // it, which keeps the name —, never by a well-known index, which would be a layout change.
    if let Ok(superclass_name) = rt_slot(heap, spec.superclass, class_object::NAME)
        && let Some((_, message)) = UNSUBCLASSABLE_CLASSES
            .iter()
            .find(|(name, _)| symbol_is(heap, superclass_name, name.as_bytes()))
    {
        return Err(format!("superclass: {message}"));
    }
    // §1.8: a privileged equality domain is never joined at run time.
    if rt_slot(heap, spec.superclass, class_object::DOMAIN).is_ok_and(|d| d != interp.nil) {
        return Err(
            "superclass: a class of a privileged equality domain cannot be subclassed at run time (§1.8)".into(),
        );
    }
    // The administrator's decision D190 (slice WS-K93, its review's finding 1): nil's, true's and
    // false's classes take no new version either. A version is a fresh class under the name,
    // which is not the class of nil, true or false: `basicNew` would make its instances, and they
    // would answer the version's protocol (`isNil`) while the identity test takes them for other
    // objects. `PackageManager` refuses a new version of any kernel class for every tool; this
    // refuses these three names to every caller, a test's class merely named after another
    // kernel class staying definable (`SystemChangeNotifierTest`'s `Behavior`).
    if SINGLETON_CLASS_NAMES.contains(&spec.name.as_str()) {
        return Err(format!(
            "name: #{} takes no new version: nil, true and false are the one instance of their class each, by definition, and a version's instances would answer as they do while the identity test takes them for other objects",
            spec.name
        ));
    }
    // C.3's "a Symbol not bound in Smalltalk", read with C.5: the name of a new version is bound
    // to the class it replaces when the version is defined, and `classBind` rebinds it last;
    // a name bound to anything but a class is refused here.
    let name_symbol = interp.symbol_named(heap, &spec.name).unwrap_or(Oop::NULL);
    if let Some(i) = global_index(interp, heap, name_symbol).ok().flatten() {
        let layout = |e: VmError| e.to_string();
        let globals = special(heap, interp, special_objects::GLOBALS).map_err(layout)?;
        let bindings = rt_slot(heap, globals, globals_table::BINDINGS).map_err(layout)?;
        let binding = rt_slot(heap, bindings, i).map_err(layout)?;
        let bound = heap.slot(binding, global_binding::VALUE);
        if !interp.is_class_object(heap, bound) {
            return Err(format!(
                // ADR-021 C.5.
                "name: #{} is bound in Smalltalk to something that is not a class (a new version of a class rebinds its name through classBind)",
                spec.name
            ));
        }
    }
    match spec.kind {
        DefinedKind::Identity => {
            if !fields.is_empty() || key_given.is_some() || !spec.constraints.is_empty() {
                return Err("an identity class declares instVars, not fields, an equalityKey or constraints".into());
            }
            spec.instance_variables = inst_vars;
        }
        DefinedKind::Value | DefinedKind::Abstract => {
            if !inst_vars.is_empty() {
                return Err("a value class declares fields, not instVars".into());
            }
            spec.instance_variables = fields;
            spec.equality_key = key_given.flatten();
        }
    }
    // ADR-023 A.6 (slice WS-W2.1): a weak class has no named slot, its own or inherited — the
    // superclass's named slots are the instance size its FORMAT slot records.
    if spec.shape == DefinedShape::Weak && spec.kind == DefinedKind::Identity {
        let inherited = rt_int(heap, spec.superclass, class_object::FORMAT)
            .ok()
            .and_then(class_object::decode)
            .map_or(0, |(_, size)| size);
        if !spec.instance_variables.is_empty() || inherited > 0 {
            return Err(WEAK_INSTANCE_VARIABLES_REFUSED.into());
        }
    }
    Ok(spec)
}

/// The index of the instance variable `name` in the whole layout of `class` (inherited first),
/// or `None`.
fn instance_variable_index(
    interp: &Interpreter,
    heap: &Heap,
    class: Oop,
    name: &str,
) -> Result<Option<usize>, VmError> {
    let mut chain = Vec::new();
    let mut at = class;
    while at.is_reference() && at != interp.nil && chain.len() < 256 {
        chain.push(at);
        at = rt_slot(heap, at, class_object::SUPERCLASS)?;
    }
    let mut index = 0;
    for class in chain.into_iter().rev() {
        let names = rt_slot(heap, class, class_object::INSTANCE_VARIABLE_NAMES)?;
        if names.is_reference() && names != interp.nil {
            for i in 0..heap.len(names) {
                if symbol_is(heap, rt_slot(heap, names, i)?, name.as_bytes()) {
                    return Ok(Some(index + i));
                }
            }
            index += heap.len(names);
        }
    }
    Ok(None)
}

/// Publishes the class in scratch slot `class_slot` and its metaclass in the `CLASS_TABLE`
/// special array under the world stop (ADR-021 C.3: "the table grown first, outside the stop,
/// the entry published under it so that the class-side `initialize` may instantiate"; ADR-015
/// H7), advancing the code-modification epoch. `SUBCLASSES` stays untouched — the link is
/// `classBind`'s —, so `Smalltalk allClasses` does not list the class yet.
fn publish_class_table_entries(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    class_slot: usize,
) -> Result<(), VmError> {
    let array_class = interp.require_class(well_known_classes::ARRAY)?;
    loop {
        let mark = interp.scratch.len();
        let class = interp.scratch[class_slot];
        let metaclass = interp.class_of(heap, class)?;
        let needed = interp.class_index_of_class(heap, class)?.get() as usize
            + 1
            + interp
                .class_index_of_class(heap, metaclass)?
                .get()
                .saturating_sub(interp.class_index_of_class(heap, class)?.get())
                as usize;
        let table = heap.slot(heap.image_root(), special_objects::CLASS_TABLE);
        let len = if table.is_reference() {
            heap.len(table)
        } else {
            0
        };
        if len < needed {
            let larger = interp.alloc(
                heap,
                process,
                AllocRequest::pointers(array_class, needed.max(len * 2)).with_tag(Tag::RUNTIME),
            )?;
            interp.scratch.push(larger);
        }
        let stop = interp.stop_world(heap, process);
        let class = interp.scratch[class_slot];
        let metaclass = interp.class_of(&stop, class)?;
        let class_index = interp.class_index_of_class(&stop, class)?.get() as usize;
        let meta_index = interp.class_index_of_class(&stop, metaclass)?.get() as usize;
        let needed = class_index.max(meta_index) + 1;
        let root = stop.image_root();
        let mut table = stop.slot(root, special_objects::CLASS_TABLE);
        let len = if table.is_reference() {
            stop.len(table)
        } else {
            0
        };
        if len < needed {
            let prepared = interp
                .scratch
                .get(mark)
                .copied()
                .filter(|larger| stop.len(*larger) >= needed);
            let Some(larger) = prepared else {
                drop(stop);
                interp.scratch.truncate(mark);
                continue;
            };
            for i in 0..len {
                let value = stop.slot(table, i);
                stop.set_slot(larger, i, value);
            }
            stop.set_slot(root, special_objects::CLASS_TABLE, larger);
            table = larger;
        }
        stop.set_slot(table, class_index, class);
        stop.set_slot(table, meta_index, metaclass);
        // ADR-039 C.2: the generated `initializeDeclaredBindings` comes with the metaclass, not by
        // an installation.
        for behavior in [class, metaclass] {
            let own = MethodDictionary::of_class(&stop, behavior).map_err(malformed_dictionary)?;
            interp
                .world
                .methods_added(own.map_or(0, |dictionary| dictionary.size()));
        }
        interp.bump_code_epoch();
        drop(stop);
        interp.scratch.truncate(mark);
        return Ok(());
    }
}

/// `Behavior class >> primDefine: aClassDefinition` (ADR-021 C.3, C.8, F.1; §28.3, §1.7.1,
/// §1.8, §4.9.1; slice WS-A11.1): defines a class of **any kind** from a whole `ClassDefinition`
/// — an Array of `key -> value` Associations (or `{ key. value }` pairs) with the keys of the
/// Tonel header: `#name`, `#superclass` (a class or its name), `#kind` (`#identity`, the
/// default, `#value`, `#abstract`), `#type`, `#instVars`, `#fields`, `#equalityKey`,
/// `#constraints`, `#classVars` and `#classInstVars` (each entry a header declaration such as
/// `'local Cache := [ Dictionary new ]'`, or `{ name. form }` / `{ name. form. rule }` with the
/// rule's source text: [`declaration_of`]), `#category`, `#package`, `#comment`,
/// `#escapeSchema`, `#exportProjection`; `#domain` other than `nil` and any other key are refused
/// — **validated completely before effect**: the argument's shape here (`parse_definition`),
/// `Object` as the superclass (§1's roots, F.7), a privileged-domain superclass (§1.8), a
/// name bound in `Smalltalk` to anything but a class; and in the host's `define_class`
/// (`mt_boot`) the declarations under the Tonel reader's grammar, the superclass's kind against
/// the class's, the shape, distinct non-shadowing instance variables and class-side variables, a
/// value class's fields, key and constraints under `valueClassDeclare`'s validator, an abstract
/// value class without fields, the escape schema under the boot plan's rules (an `Exception`
/// subclass only), the export projection under ADR-016's, and the generated
/// `initializeDeclaredBindings` compiled with every rule a literal or a block (a `once` rule a
/// block of no argument). Every refusal signals `InvalidDeclaration` with the problem's text, and
/// the image is as it was.
///
/// Then the host allocates the class and metaclass objects — sixteen slots, `Tag::RUNTIME`, the
/// method dictionaries empty but for the metaclass's generated `initializeDeclaredBindings`
/// (`mt_boot::plan::declared_bindings_source`'s text, character for character the boot's),
/// CLASS_VARIABLES fresh unsealed bindings, the declarations record with the forms, for a value
/// class the `ValueDescriptor` with a fresh nominal domain (`define_value_class`'s validator and
/// descriptor completer, not its sealing), SUBCLASSES untouched — and the facilities the generated
/// method would bind, built into region 0 from the rules and stored into the bindings and slots
/// (C.8, alternative (a′): `mt_boot::declared`), so the method is never run at run time; this
/// primitive publishes the class-table entries under the world stop and advances the epoch
/// ([`publish_class_table_entries`]) and answers the class **unbound and unsealed**: its
/// class-side `initialize` may store into the bindings, `classSeal` seals them, `classBind`
/// publishes the `SUBCLASSES` links and the name last. Until then the class is reachable from its
/// definer and the class table only, and `Smalltalk allClasses` does not list it. Reflective
/// modification: refused inside a transaction by the effect gate (`TransactionEffectError`); fails
/// into the body for an argument that is not an Array and when the host declines.
pub fn class_define(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    // §16.8.2 (`crate::progress`): a change of code that keeps discarding a transaction waits.
    if let Some(waits) = interp.code_change_waits(process) {
        return Ok(waits);
    }
    // ADR-035 K.2 (slice WS-MV1, the review's M1): a private primitive method changes code
    // only in the load step or for an announcing caller; elsewhere its body announces.
    if !super::code_change_permitted(interp, heap, process, call) {
        return Ok(PrimResult::Fail);
    }
    if process.txn.is_some() {
        return Ok(PrimResult::Fail);
    }
    // The superclass's layout is read by its names.
    #[cfg(feature = "reshape-stress")]
    let _declared = interp.in_declared_order(heap, process, None);
    let definition = call.arg(process, 0);
    if !is_array(interp, heap, definition) {
        return Ok(PrimResult::Fail);
    }
    if let Some(refused) = authorize_definition_reads(interp, heap, process, call, definition, None)
    {
        return Ok(refused);
    }
    let spec = match parse_definition(interp, heap, definition) {
        Ok(spec) => spec,
        Err(message) => {
            return interp.signal_from_primitive(
                heap,
                process,
                call,
                global_names::INVALID_DECLARATION,
                &message,
            );
        }
    };
    let result = with_host(interp, heap, process, |host, heap, roots| {
        host.define_class(heap, roots, &spec)
    });
    let class = match result {
        Ok(class) => class,
        Err(crate::traits::HostError::Compilation(message)) => {
            return interp.signal_from_primitive(
                heap,
                process,
                call,
                global_names::INVALID_DECLARATION,
                &message,
            );
        }
        Err(_) => return Ok(PrimResult::Fail),
    };
    let class_slot = interp.scratch.len();
    interp.scratch.push(class);
    let published = publish_class_table_entries(interp, heap, process, class_slot);
    let class = interp.scratch[class_slot];
    interp.scratch.truncate(class_slot);
    published?;
    Ok(PrimResult::Return(class))
}

/// Whether `class` is published: its name's global binding holds it, or its superclass's
/// `SUBCLASSES` lists it (both are `classBind`'s, in one publication).
fn is_published(interp: &Interpreter, heap: &Heap, class: Oop) -> Result<bool, VmError> {
    let name = rt_slot(heap, class, class_object::NAME)?;
    if is_symbol(interp, heap, name)
        && let Some(i) = global_index(interp, heap, name)?
    {
        let globals = special(heap, interp, special_objects::GLOBALS)?;
        let bindings = rt_slot(heap, globals, globals_table::BINDINGS)?;
        let binding = rt_slot(heap, bindings, i)?;
        if heap.slot(binding, global_binding::VALUE) == class {
            return Ok(true);
        }
    }
    let superclass = rt_slot(heap, class, class_object::SUPERCLASS)?;
    if superclass.is_reference() && superclass != interp.nil {
        // The counted entries (slice WS-K81: the spare room after them is `nil`).
        return crate::subclasses::links(heap, superclass, class);
    }
    Ok(false)
}

/// `Class >> privateSealDefined` (ADR-021 C.3; ADR-014 §1; slice WS-A11.1): seals the class
/// side of a class `classBind` has not published — the defining turn holds the only reference,
/// so no published binding is ever unsealed (C.8) — re-using `bindingsSeal`'s mechanism
/// ([`seal_class_side`]): under the world stop every class-variable binding not declared `var`
/// becomes read-only (tag 1), then the declarations record. Answers the receiver; idempotent.
/// Fails into the body for anything but an unpublished class the class table records (a bound
/// name, a linked subclass: the boot process keeps `bindingsSeal` for the corpus; a class forged
/// by `basicNew`, slice WS-K34) and inside a transaction.
pub fn class_seal(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let class = call.receiver(process);
    // Slice WS-K34 (M1): a class the class table records, never one forged by `basicNew`, whose
    // CLASS_VARIABLES would name the objects the seal makes read-only and whose metaclass — a real
    // one — would receive the record.
    if process.txn.is_some()
        || !interp.is_class_object(heap, class)
        || !interp.is_recorded_behavior(heap, class)
    {
        return Ok(PrimResult::Fail);
    }
    let Some(declarations) = class_side_declarations(interp, heap, class)? else {
        return Ok(PrimResult::Fail);
    };
    if is_published(interp, heap, class)? {
        return Ok(PrimResult::Fail);
    }
    let mark = interp.scratch.len();
    if declarations == interp.nil {
        let array_class = interp.require_class(well_known_classes::ARRAY)?;
        let fresh = interp.alloc(
            heap,
            process,
            AllocRequest::pointers(array_class, 0).with_tag(Tag::RUNTIME),
        )?;
        interp.scratch.push(fresh);
    }
    let mut stop = interp.stop_world(heap, process);
    let class = call.receiver(process);
    let fresh = interp.scratch.get(mark).copied();
    seal_class_side(interp, &mut stop, class, fresh)?;
    drop(stop);
    interp.scratch.truncate(mark);
    Ok(PrimResult::Return(call.receiver(process)))
}

/// `Class >> primBind` (ADR-021 C.3, C.5; §28.3, §1.10, §28.6.2; slice WS-A11.1): the last
/// step of every definition and version — under the world stop and in **one publication**,
/// links the class into its superclass's `SUBCLASSES` and its metaclass into the superclass's
/// metaclass's, and binds its name in `Smalltalk` as `globalAtPut` does (the binding sealed) or,
/// for a new version, rebinds the name whose binding holds another class (the old class stays
/// linked and reachable, retired: §28.6.6), advancing the code-modification epoch. Each link is
/// appended in place where the `SUBCLASSES` Array has room and into an Array twice the count's
/// length where it is full ([`crate::subclasses`]; slice WS-K81, the size audit's F20, where every
/// bind copied both Arrays with one entry more); that Array, the binding and larger globals arrays
/// are allocated first, outside the stop, and the preparation is redone, nothing changed, when
/// another publication made it stale. Answers the class; the caller announces `#globalBound` or
/// `#classDefined` (WS-C8.2's `PackageManager`).
/// Fails into the body for a receiver that is not a class the class table records (slice WS-K34),
/// a class whose class side is not sealed (ADR-014 §1: every published class side is sealed —
/// `classSeal` first), one already linked, or a name bound to something that is not a class;
/// inside a transaction the effect gate refuses before effect.
pub fn class_bind(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    // §16.8.2 (`crate::progress`): a change of code that keeps discarding a transaction waits.
    if let Some(waits) = interp.code_change_waits(process) {
        return Ok(waits);
    }
    // ADR-035 K.2 (slice WS-MV1, the review's M1): a private primitive method changes code
    // only in the load step or for an announcing caller; elsewhere its body announces.
    if !super::code_change_permitted(interp, heap, process, call) {
        return Ok(PrimResult::Fail);
    }
    let class = call.receiver(process);
    // Slice WS-K34 (M2): a class the class table records, never one forged by `basicNew`, which
    // would be bound under the name its NAME slot holds and linked into the SUBCLASSES of the
    // superclass its SUPERCLASS slot names (and its metaclass, a real one, into that one's
    // metaclass's).
    if process.txn.is_some()
        || !interp.is_class_object(heap, class)
        || !interp.is_recorded_behavior(heap, class)
    {
        return Ok(PrimResult::Fail);
    }
    let name = rt_slot(heap, class, class_object::NAME)?;
    let superclass = rt_slot(heap, class, class_object::SUPERCLASS)?;
    if !is_symbol(interp, heap, name) || !interp.is_class_object(heap, superclass) {
        return Ok(PrimResult::Fail);
    }
    // Slice WS-K76's review: a class is bound under the interned Symbol of its name, one key a
    // name in the sorted table, as `globalAtPut` binds. The class-definition primitives give
    // every class that NAME (`mt_boot::live` interns it); any other is refused before effect.
    if !is_completed_symbol(interp, heap, name)
        || crate::runtime::find_symbol_bytes(heap, interp, crate::runtime::rt_bytes(heap, name)?)
            != Some(name)
    {
        return Ok(PrimResult::Fail);
    }
    match class_side_declarations(interp, heap, class)? {
        Some(declarations)
            if declarations != interp.nil && heap.tag(declarations) == Tag::IMMUTABLE => {}
        _ => return Ok(PrimResult::Fail),
    }
    // Already linked, or a name bound to something that is not a class (a version rebinds a
    // class's name only). The scan of the superclass's entries is made once, here: they are only
    // ever appended (`crate::subclasses`; slice WS-K81), so under the stop only those appended
    // since — from `scanned` on — are looked at again.
    let scanned = match crate::subclasses::array_of(heap, superclass)? {
        Some(array) => {
            let count = crate::subclasses::count(heap, array);
            if crate::subclasses::holds(heap, array, class, 0, count) {
                return Ok(PrimResult::Fail);
            }
            count
        }
        None => 0,
    };
    if let Some(i) = global_index(interp, heap, name)? {
        let globals = special(heap, interp, special_objects::GLOBALS)?;
        let bindings = rt_slot(heap, globals, globals_table::BINDINGS)?;
        let binding = rt_slot(heap, bindings, i)?;
        let bound = heap.slot(binding, global_binding::VALUE);
        if !interp.is_class_object(heap, bound) {
            return Ok(PrimResult::Fail);
        }
    }
    let array_class = interp.require_class(well_known_classes::ARRAY)?;
    let runtime_array =
        |len: usize| AllocRequest::pointers(array_class, len).with_tag(Tag::RUNTIME);
    let base = interp.scratch.len();
    interp.scratch.push(class);
    loop {
        let mark = interp.scratch.len();
        // 1. The preparation, outside the stop (every allocation a GC point: oops re-read): a
        // larger SUBCLASSES Array for each side whose Array is full (`nil` for one with room;
        // `crate::subclasses::growth`), the name, and the binding with larger globals arrays.
        for side in [super::objects::Side::Class, super::objects::Side::Metaclass] {
            let lengths = super::objects::new_class_lengths(interp, heap, interp.scratch[base])?;
            let prepared = match crate::subclasses::growth(heap, lengths.owner(side))? {
                Some(capacity) => interp.alloc(heap, process, runtime_array(capacity))?,
                None => interp.nil,
            };
            interp.scratch.push(prepared);
        }
        let class = interp.scratch[base];
        let name = rt_slot(heap, class, class_object::NAME)?;
        interp.scratch.push(name);
        let bound = global_index(interp, heap, name)?.is_some();
        if !bound {
            // The binding and larger globals arrays, as `globalAtPut` prepares them.
            prepare_global_binding(interp, heap, process, mark + 2, base)?;
        }
        // 2. The change, with the world stopped and nothing allocated; every store decided
        // before the first is made.
        let mut stop = interp.stop_world(heap, process);
        let class = interp.scratch[base];
        let now = super::objects::new_class_lengths(interp, &stop, class)?;
        let metaclass = interp.class_of(&stop, class)?;
        let name = interp.scratch[mark + 2];
        let globals = special(&stop, interp, special_objects::GLOBALS)?;
        // The checks of the preparation, again under the stop: another worker may have linked
        // this class (a second `classBind` of it: an entry appended since the scan) or bound its
        // name to something that is not a class meanwhile — refused, nothing changed.
        let linked = match crate::subclasses::array_of(&stop, now.superclass)? {
            Some(array) => {
                let count = crate::subclasses::count(&stop, array);
                crate::subclasses::holds(&stop, array, class, scanned, count)
            }
            None => false,
        };
        let bound_now = global_index(interp, &stop, name)?;
        let bound_to_other = match bound_now {
            Some(i) => {
                let bindings = rt_slot(&stop, globals, globals_table::BINDINGS)?;
                let value = stop.slot(rt_slot(&stop, bindings, i)?, global_binding::VALUE);
                !interp.is_class_object(&stop, value)
            }
            None => false,
        };
        if linked || bound_to_other {
            drop(stop);
            interp.scratch.truncate(base);
            return Ok(PrimResult::Fail);
        }
        if bound_now.is_none() && interp.scratch.len() == mark + 3 {
            // Unbound now, nothing prepared: another worker removed the binding meanwhile.
            drop(stop);
            interp.scratch.truncate(mark);
            continue;
        }
        // Both appends decided first (in place, or into the prepared Array): an Array another
        // publication filled meanwhile beyond the preparation is prepared again.
        let prepared = |k: usize| Some(interp.scratch[mark + k]).filter(|p| *p != interp.nil);
        let appends = (
            crate::subclasses::plan(&stop, now.superclass, prepared(0))?,
            crate::subclasses::plan(&stop, now.super_meta, prepared(1))?,
        );
        let (Some(class_append), Some(meta_append)) = appends else {
            drop(stop);
            interp.scratch.truncate(mark);
            continue;
        };
        let inserted = match bound_now {
            Some(i) => {
                let bindings = rt_slot(&stop, globals, globals_table::BINDINGS)?;
                let binding = rt_slot(&stop, bindings, i)?;
                rebind(&mut stop, binding, class);
                true
            }
            None => {
                let binding = interp.scratch[mark + 3];
                let larger = (interp.scratch.len() == mark + 6)
                    .then(|| (interp.scratch[mark + 4], interp.scratch[mark + 5]));
                insert_global_under_stop(interp, &mut stop, globals, name, binding, larger)?
            }
        };
        if !inserted {
            drop(stop);
            interp.scratch.truncate(mark);
            continue;
        }
        crate::subclasses::apply(&mut stop, now.superclass, class, class_append);
        crate::subclasses::apply(&mut stop, now.super_meta, metaclass, meta_append);
        interp.bump_code_epoch();
        drop(stop);
        let class = interp.scratch[base];
        interp.scratch.truncate(base);
        return Ok(PrimResult::Return(class));
    }
}

/// Parses a `ClassUpdate` argument (ADR-021 C.3, `classUpdate`): `#comment` (a String or
/// `nil`), `#category` and `#package` (a Symbol, a String or `nil`), `#classVars` (declarations
/// of class variables to add, [`declaration_of`]: each with its form and, for `local`, `dynamic`
/// and `once`, the rule's source text, for a constant or `var` binding an optional initial
/// value); `#classInstVars` is refused (a class object's layout cannot grow in place: a new
/// version), and so is any other key.
fn parse_update(interp: &Interpreter, heap: &Heap, update: Oop) -> Result<ParsedUpdate, String> {
    let mut parsed = ParsedUpdate {
        comment: None,
        category: None,
        package: None,
        additions: Vec::new(),
    };
    for (key, value) in pairs_of(interp, heap, update, "a class update")? {
        match key.as_str() {
            "comment" => {
                if value != interp.nil
                    && !interp.is_instance_of_well_known(heap, value, well_known_classes::STRING)
                {
                    return Err("comment: not a String".into());
                }
                parsed.comment = Some(value);
            }
            "category" | "package" => {
                let text = if value == interp.nil {
                    None
                } else {
                    Some(
                        text_of(interp, heap, value)
                            .ok_or_else(|| format!("{key}: not a Symbol or a String"))?,
                    )
                };
                if key == "category" {
                    parsed.category = Some(text);
                } else {
                    parsed.package = Some(text);
                }
            }
            "classVars" => {
                // Every addition gets a binding — a constant without a value included — with its
                // form and its rule or initial value; a name once.
                for entry in elements(interp, heap, value, "classVars")? {
                    let declaration = declaration_of(interp, heap, entry, "classVars")?;
                    if !declaration.has_facility() && declaration.rule.is_some() {
                        return Err(format!(
                            "classVars: {} has a rule but no local, dynamic or once form; an added constant or var binding takes its initial value as {{ name. form. value }}",
                            declaration.name
                        ));
                    }
                    if parsed.additions.iter().any(|a| a.name == declaration.name) {
                        return Err(format!("classVars: {} is added twice", declaration.name));
                    }
                    parsed.additions.push(declaration);
                }
            }
            "classInstVars" => {
                return Err(
                    // ADR-021 C.3.
                    "classInstVars: a class-side instance variable cannot be added in place (the class object's layout) — define a new version".into(),
                );
            }
            other => return Err(format!("unknown key #{other} in a class update")),
        }
    }
    Ok(parsed)
}

/// Why `class` can't get the class variable that `added` declares, or `None`: it or a superclass
/// has a class variable of the name, it has a class-side instance variable of the name itself, or a
/// superclass has one that doesn't go together with it ([`class_object::class_side_names_agree`]).
fn class_side_name_taken(
    interp: &Interpreter,
    heap: &Heap,
    class: Oop,
    added: &Declaration,
) -> Result<Option<&'static str>, VmError> {
    let name = &added.name;
    let mut at = class;
    for _ in 0..256 {
        if !at.is_reference() || at == interp.nil {
            break;
        }
        let bindings = rt_slot(heap, at, class_object::CLASS_VARIABLES)?;
        if bindings.is_reference() && bindings != interp.nil {
            for i in 0..heap.len(bindings) {
                let binding = rt_slot(heap, bindings, i)?;
                if symbol_is(
                    heap,
                    rt_slot(heap, binding, global_binding::KEY)?,
                    name.as_bytes(),
                ) {
                    return Ok(Some(
                        "is a class variable of the class or a superclass already",
                    ));
                }
            }
        }
        at = rt_slot(heap, at, class_object::SUPERCLASS)?;
    }
    let metaclass = interp.class_of(heap, class)?;
    if instance_variable_index(interp, heap, metaclass, name)?.is_none() {
        return Ok(None);
    }
    let own = rt_slot(heap, metaclass, class_object::INSTANCE_VARIABLE_NAMES)?;
    let own = own.is_reference() && own != interp.nil && {
        let mut names = (0..heap.len(own)).map(|i| heap.slot(own, i));
        names.any(|slot| symbol_is(heap, slot, name.as_bytes()))
    };
    if own {
        return Ok(Some(
            "is a class-side instance variable of the class already",
        ));
    }
    let slot = slot_has_facility(interp, heap, class, name)?;
    let agree = class_object::class_side_names_agree(added.has_facility(), slot, false);
    Ok((!agree).then_some(
        "is a class-side instance variable of a superclass, and the two do not go together where \
         one is local, dynamic or once",
    ))
}

/// Whether the class-side instance variable `name`, which a superclass of `class` declares, has the
/// form `local`, `dynamic` or `once`: by the record of the nearest metaclass that has it among its
/// own.
fn slot_has_facility(
    interp: &Interpreter,
    heap: &Heap,
    class: Oop,
    name: &str,
) -> Result<bool, VmError> {
    let mut at = class;
    for _ in 0..256 {
        if !at.is_reference() || at == interp.nil {
            break;
        }
        let names = interp.class_of(heap, at)?;
        let names = rt_slot(heap, names, class_object::INSTANCE_VARIABLE_NAMES)?;
        let declares = names.is_reference()
            && names != interp.nil
            && (0..heap.len(names)).any(|i| symbol_is(heap, heap.slot(names, i), name.as_bytes()));
        if declares {
            let record = class_side_declarations(interp, heap, at)?;
            let Some(record) = record.filter(|&record| record != interp.nil) else {
                return Ok(false);
            };
            for i in 0..heap.len(record) {
                let pair = rt_slot(heap, record, i)?;
                if symbol_is(heap, rt_slot(heap, pair, 0)?, name.as_bytes()) {
                    let form = rt_slot(heap, pair, 1)?;
                    return Ok(!symbol_is(heap, form, class_object::FORM_VAR.as_bytes()));
                }
            }
            return Ok(false);
        }
        at = rt_slot(heap, at, class_object::SUPERCLASS)?;
    }
    Ok(false)
}

/// `Class >> primUpdate: aClassUpdate` (ADR-021 C.3, C.4, C.8; §28.3; slice WS-A11.1): the
/// **ordinary** header changes applied in place — the comment, the category, the package, and
/// class variables **added** with their forms (F.1) —, under the world stop with the
/// code-modification epoch advanced; nothing else (a layout change, a value class's fields or
/// key, the superclass, the kind are a new version, C.5). The argument is an Array of pairs
/// (`parse_update`): `#comment -> aString`, `#category -> #Sym`, `#package -> #Sym`,
/// `#classVars -> { declaration ... }` with the declarations of [`declaration_of`] — for a
/// constant or `var` binding an optional initial value (`{ name. form. value }`, the "optional
/// re-initialisation" C.3 names, since an existing class's `initialize` never re-runs), for
/// `local`, `dynamic` and `once` the rule's source text. An added name must not be visible
/// already (declared by the class or a superclass, or a class-side instance variable of the
/// chain); every initial value must be admissible for repeated sharing (ADR-011 E.3). For the
/// additions with a facility form the host regenerates the class's `initializeDeclaredBindings`
/// and builds their bindings with the facilities in region 0 (C.8 (a′);
/// `Host::update_declared_bindings`: the rules literals or blocks, `once` waiting for WS-C8.1);
/// the regenerated method replaces the class side's under the stop. The new bindings are sealed
/// (tag 1) unless `var`, and the declarations record gains their `{ name. form }` pairs with its
/// sealed state kept. Every refusal is `InvalidDeclaration` (a boundary problem
/// `BoundaryViolation`) before effect. Answers the receiver; fails into the body for a receiver
/// that is not a class the class table records (slice WS-K34), and when another update of the
/// class's variables won the race.
pub fn class_update(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    // §16.8.2 (`crate::progress`): a change of code that keeps discarding a transaction waits.
    if let Some(waits) = interp.code_change_waits(process) {
        return Ok(waits);
    }
    // ADR-035 K.2 (slice WS-MV1, the review's M1): a private primitive method changes code
    // only in the load step or for an announcing caller; elsewhere its body announces.
    if !super::code_change_permitted(interp, heap, process, call) {
        return Ok(PrimResult::Fail);
    }
    let class = call.receiver(process);
    let update = call.arg(process, 0);
    // Slice WS-K34 (m3): a class the class table records, never an instance of a metaclass forged
    // by `basicNew`, whose metaclass — a real one — would have its package, declarations record
    // and method dictionary rewritten under the stop.
    if process.txn.is_some()
        || !interp.is_class_object(heap, class)
        || !interp.is_recorded_behavior(heap, class)
        || !is_array(interp, heap, update)
    {
        return Ok(PrimResult::Fail);
    }
    if let Some(refused) = authorize_definition_reads(interp, heap, process, call, update, None) {
        return Ok(refused);
    }
    let base = interp.scratch.len();
    let prepared = match prepare_update(interp, heap, process, class, update) {
        Ok(Ok(prepared)) => prepared,
        Ok(Err(refusal)) => {
            interp.scratch.truncate(base);
            return refuse_update(interp, heap, process, call, refusal);
        }
        Err(error) => {
            interp.scratch.truncate(base);
            return Err(error);
        }
    };
    let result = install_update(interp, heap, process, &prepared);
    interp.scratch.truncate(base);
    Ok(if result? {
        PrimResult::Return(call.receiver(process))
    } else {
        PrimResult::Fail
    })
}

/// Carries `prepared` out in a world stop of its own. Answers `false`, with nothing changed, where
/// another update changed the class meanwhile.
fn install_update(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    prepared: &PreparedUpdate,
) -> Result<bool, VmError> {
    let mut generated = prepared
        .generated()
        .map(|(metaclass, method)| super::objects::MethodGroup::new(metaclass, method));
    let mark = interp.scratch.len();
    loop {
        interp.scratch.truncate(mark);
        if let Some(group) = &mut generated {
            group.prepare(interp, heap, process)?;
        }
        // The change, with the world stopped and nothing allocated.
        let stop = super::objects::code_stop(interp, heap, process);
        if !prepared.still_holds(interp, &stop) {
            return Ok(false);
        }
        if let Some(group) = &generated {
            if !group.fits(interp, &stop) {
                // A method was installed meanwhile: prepare again.
                continue;
            }
            group.install(interp, &stop);
        }
        prepared.install(interp, &stop);
        interp.bump_code_epoch();
        return Ok(true);
    }
}

/// Why an update of a class is not carried out. Nothing has changed.
pub(super) enum UpdateRefusal {
    /// The update itself is none: what, and why.
    Invalid(String),
    /// A value is none that the image's shared storage may hold.
    Access(mt_authority::AccessFault),
    /// The class has no class side to change, or the host no compiler.
    Unsupported,
}

/// The answer of a primitive whose update is refused.
pub(super) fn refuse_update(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
    refusal: UpdateRefusal,
) -> Out {
    match refusal {
        UpdateRefusal::Invalid(message) => interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::INVALID_DECLARATION,
            &message,
        ),
        UpdateRefusal::Access(f) => Ok(fault(interp, heap, process, call, f)),
        UpdateRefusal::Unsupported => Ok(PrimResult::Fail),
    }
}

/// An update of a class's header (ADR-021 C.3) with everything allocated that it needs, so that a
/// world stop can carry it out with other changes (§28.3; slice WS-LY3). All by places in the
/// interpreter's scratch.
#[derive(Debug)]
pub(crate) struct PreparedUpdate {
    /// The class, its metaclass, the comment or null, the Symbols of category and package or null.
    class: usize,
    /// The regenerated `initializeDeclaredBindings`, where an addition has a facility.
    generated: Option<usize>,
    /// The names of the added class variables, and the first of their bindings.
    added: Vec<String>,
    bindings: usize,
    /// The larger Array of bindings, and after it the larger declarations record.
    arrays: usize,
    /// How many bindings and how many pairs of the record there were.
    before: (usize, usize),
    /// The first of the new pairs of the record, and how many.
    pairs: (usize, usize),
    /// Whether the update names the category, and the package.
    names: (bool, bool),
}

impl PreparedUpdate {
    /// Where the metaclass lies and the method that is to be installed in it, for who installs it.
    pub(super) fn generated(&self) -> Option<(usize, usize)> {
        self.generated.map(|method| (self.class + 1, method))
    }

    /// The name of each added class variable and where its binding lies.
    pub(super) fn added(&self) -> impl Iterator<Item = (&str, usize)> {
        let names = self.added.iter().map(String::as_str);
        names.zip(self.bindings..)
    }

    /// The class's Array of class variables and its record of declarations, with their lengths.
    fn current(&self, interp: &Interpreter, heap: &Heap) -> [(Oop, usize); 2] {
        let (class, metaclass) = (interp.scratch[self.class], interp.scratch[self.class + 1]);
        [
            heap.slot(class, class_object::CLASS_VARIABLES),
            heap.slot(metaclass, class_object::CLASS_SIDE_DECLARATIONS),
        ]
        .map(|array| (array, entries(interp, heap, array)))
    }

    /// Whether no other update has changed the class since.
    pub(crate) fn still_holds(&self, interp: &Interpreter, stop: &Heap) -> bool {
        let [(_, bindings), (_, pairs)] = self.current(interp, stop);
        (bindings, pairs) == self.before
    }

    /// The change, with the world stopped and nothing allocated, where it
    /// [still holds](Self::still_holds). The [generated](Self::generated) method is the caller's.
    pub(crate) fn install(&self, interp: &Interpreter, stop: &Heap) {
        let at = |place: usize| interp.scratch[place];
        let [(bindings, _), (record, _)] = self.current(interp, stop);
        let (new_bindings, new_record) = (at(self.arrays), at(self.arrays + 1));
        for i in 0..self.before.0 {
            stop.set_slot(new_bindings, i, stop.slot(bindings, i));
        }
        for i in 0..self.added.len() {
            stop.set_slot(new_bindings, self.before.0 + i, at(self.bindings + i));
        }
        for i in 0..self.before.1 {
            stop.set_slot(new_record, i, stop.slot(record, i));
        }
        for i in 0..self.pairs.1 {
            stop.set_slot(new_record, self.before.1 + i, at(self.pairs.0 + i));
        }
        if record.is_reference() && record != interp.nil && stop.tag(record) == Tag::IMMUTABLE {
            stop.set_tag(new_record, Tag::IMMUTABLE);
        }
        let (class, metaclass) = (at(self.class), at(self.class + 1));
        stop.set_slot(class, class_object::CLASS_VARIABLES, new_bindings);
        stop.set_slot(metaclass, class_object::CLASS_SIDE_DECLARATIONS, new_record);
        let comment = at(self.class + 2);
        if !comment.is_null() {
            stop.set_slot(class, class_object::COMMENT, comment);
        }
        let or_nil = |name: Oop| if name.is_null() { interp.nil } else { name };
        if self.names.0 {
            stop.set_slot(class, class_object::CATEGORY, or_nil(at(self.class + 3)));
        }
        if self.names.1 {
            let package = or_nil(at(self.class + 4));
            stop.set_slot(class, class_object::PACKAGE, package);
            stop.set_slot(metaclass, class_object::PACKAGE, package);
        }
    }
}

/// The package of `class`, if it is one of the kernel's.
fn kernel_package_of(
    interp: &Interpreter,
    heap: &Heap,
    class: Oop,
) -> Result<Option<String>, VmError> {
    let package = rt_slot(heap, class, class_object::PACKAGE)?;
    if !package.is_reference() || package == interp.nil {
        return Ok(None);
    }
    let package = String::from_utf8_lossy(crate::runtime::rt_bytes(heap, package)?).into_owned();
    Ok(crate::reshaping::is_kernel_package(&package).then_some(package))
}

/// How many entries an Array of a class object has: none where there is no Array yet.
fn entries(interp: &Interpreter, heap: &Heap, array: Oop) -> usize {
    if array.is_reference() && array != interp.nil {
        heap.len(array)
    } else {
        0
    }
}

/// Validates the update of `class` that `update` describes and allocates what it needs, on the
/// scratch, which the caller truncates. Changes nothing. The reads of `update` are authorized
/// ([`authorize_definition_reads`]). A GC point.
pub(super) fn prepare_update(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    class: Oop,
    update: Oop,
) -> Result<Result<PreparedUpdate, UpdateRefusal>, VmError> {
    let parsed = match parse_update(interp, heap, update) {
        Ok(parsed) => parsed,
        Err(message) => return Ok(Err(UpdateRefusal::Invalid(message))),
    };
    if class_side_declarations(interp, heap, class)?.is_none() {
        return Ok(Err(UpdateRefusal::Unsupported));
    }
    // Validation before effect: the added names (a repetition is `parse_update`'s refusal) and
    // the initial values.
    for addition in &parsed.additions {
        if let Some(taken) = class_side_name_taken(interp, heap, class, addition)? {
            let name = &addition.name;
            return Ok(Err(UpdateRefusal::Invalid(format!(
                "classVars: {name} {taken}"
            ))));
        }
    }
    if let Some(package) = &parsed.package
        && let Some(stays) = kernel_package_of(interp, heap, class)?
        && package.as_ref() != Some(&stays)
    {
        // What the kernel's package protects, its layout for one, would be open to any change
        // afterwards (`reshaping::is_kernel_package`).
        return Ok(Err(UpdateRefusal::Invalid(format!(
            "package: a class of the package {stays} is the kernel's and stays there"
        ))));
    }
    let values = parsed.additions.iter().map(|addition| addition.value);
    for value in values.chain(parsed.comment) {
        if let Err(f) = mt_authority::shared_store_check(&interp.authority, heap, value) {
            return Ok(Err(UpdateRefusal::Access(f)));
        }
    }
    let metaclass = interp.class_of(heap, class)?;
    let base = interp.scratch.len();
    interp.scratch.extend([
        class,
        metaclass,
        parsed.comment.unwrap_or(Oop::NULL),
        Oop::NULL,
        Oop::NULL,
    ]);
    let values = interp.scratch.len();
    for addition in &parsed.additions {
        interp.scratch.push(addition.value);
    }
    // The additions with a facility form: the host regenerates the class's
    // `initializeDeclaredBindings` and builds their bindings, each holding its facility (C.8).
    let facility_additions: Vec<ClassSideBinding> = parsed
        .additions
        .iter()
        .filter(|a| a.has_facility())
        .map(Declaration::binding)
        .collect();
    let mut generated = None;
    if !facility_additions.is_empty() {
        let result = with_host(interp, heap, process, |host, heap, roots| {
            host.update_declared_bindings(heap, roots, class, &facility_additions)
        });
        match result {
            Ok(update) => {
                // Rooted at once: nothing allocated since the host answered.
                generated = Some(interp.scratch.len());
                interp.scratch.push(update.method);
                interp.scratch.extend(update.bindings);
            }
            Err(crate::traits::HostError::Compilation(message)) => {
                return Ok(Err(UpdateRefusal::Invalid(message)));
            }
            Err(_) => return Ok(Err(UpdateRefusal::Unsupported)),
        }
    }
    let array_class = interp.require_class(well_known_classes::ARRAY)?;
    for (place, name) in [(base + 3, &parsed.category), (base + 4, &parsed.package)] {
        if let Some(Some(name)) = name {
            interp.scratch[place] = interp.intern(heap, process, name.as_bytes())?;
        }
    }
    // The new bindings: a facility addition's from the host, every other one fresh with its
    // initial value, sealed unless `var`.
    let bindings = interp.scratch.len();
    let mut from_host = generated.map(|at| at + 1);
    for (i, addition) in parsed.additions.iter().enumerate() {
        if addition.has_facility() {
            let at = from_host.expect("the host's bindings");
            interp.scratch.push(interp.scratch[at]);
            from_host = Some(at + 1);
            continue;
        }
        let key = interp.intern(heap, process, addition.name.as_bytes())?;
        interp.scratch.push(key);
        let binding = interp.alloc(
            heap,
            process,
            AllocRequest::pointers(array_class, global_binding::SLOT_COUNT)
                .with_tag(Tag(IMAGE_SHARED_TAG)),
        )?;
        let key = interp.scratch.pop().expect("pushed above");
        rt_set_slot(heap, binding, global_binding::KEY, key)?;
        rt_set_slot(
            heap,
            binding,
            global_binding::VALUE,
            interp.scratch[values + i],
        )?;
        rt_set_slot(
            heap,
            binding,
            global_binding::OREC,
            small(global_binding::OREC_UNLOCKED_ZERO),
        )?;
        if addition.form != BindingForm::Var {
            heap.set_tag(binding, Tag::IMMUTABLE);
        }
        interp.scratch.push(binding);
    }
    // The larger CLASS_VARIABLES Array and declarations record, filled under the stop.
    let forms: Vec<(&str, &str)> = parsed
        .additions
        .iter()
        .filter(|a| a.form != BindingForm::Constant)
        .map(|a| {
            let marker = a.form.marker().expect("a form with a marker");
            (a.name.as_str(), marker)
        })
        .collect();
    let mut prepared = PreparedUpdate {
        class: base,
        generated,
        added: parsed.additions.iter().map(|a| a.name.clone()).collect(),
        bindings,
        arrays: 0,
        before: (0, 0),
        pairs: (0, forms.len()),
        names: (parsed.category.is_some(), parsed.package.is_some()),
    };
    let [(_, old_bindings), (_, old_pairs)] = prepared.current(interp, heap);
    prepared.before = (old_bindings, old_pairs);
    prepared.arrays = interp.scratch.len();
    for len in [
        old_bindings + parsed.additions.len(),
        old_pairs + forms.len(),
    ] {
        let request = AllocRequest::pointers(array_class, len).with_tag(Tag::RUNTIME);
        let array = interp.alloc(heap, process, request)?;
        interp.scratch.push(array);
    }
    prepared.pairs.0 = interp.scratch.len();
    for (name, marker) in &forms {
        let name = interp.intern(heap, process, name.as_bytes())?;
        interp.scratch.push(name);
        let form = interp.intern(heap, process, marker.as_bytes())?;
        interp.scratch.push(form);
        let pair = interp.alloc(
            heap,
            process,
            AllocRequest::pointers(array_class, 2).with_tag(Tag::RUNTIME),
        )?;
        let form = interp.scratch.pop().expect("pushed above");
        let name = interp.scratch.pop().expect("pushed above");
        rt_set_slot(heap, pair, 0, name)?;
        rt_set_slot(heap, pair, 1, form)?;
        heap.set_tag(pair, Tag::IMMUTABLE);
        interp.scratch.push(pair);
    }
    Ok(Ok(prepared))
}

/// `SystemDictionary >> bindingAt: aSymbol` and `Class >> classVariableBindingAt: aSymbol`
/// (ADR-021 C.3, B.2; immutable read; slice WS-A11.1): the `global_binding` object of a bound
/// global, or of a class variable the receiver or one of its superclasses declares — the
/// object B.2's literal frames hold by identity (`Literal::Global`, `Literal::ClassVariable`),
/// a read-only Array `{ key. value. orec }` once sealed, a region-0 cell while unsealed or
/// `var`. The receiver tells the two apart. Fails into the body (`KeyNotFound`) for an unbound
/// name and for an argument that is not a Symbol.
pub fn global_binding(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let key = call.arg(process, 0);
    if !is_symbol(interp, heap, key) {
        return Ok(PrimResult::Fail);
    }
    let receiver = call.receiver(process);
    if receiver == special(heap, interp, special_objects::SMALLTALK)? {
        let Some(i) = global_index(interp, heap, key)? else {
            return Ok(PrimResult::Fail);
        };
        let globals = special(heap, interp, special_objects::GLOBALS)?;
        let bindings = rt_slot(heap, globals, globals_table::BINDINGS)?;
        return Ok(PrimResult::Return(rt_slot(heap, bindings, i)?));
    }
    // Slice WS-K34: a recorded class, never a forged one whose CLASS_VARIABLES and SUPERCLASS
    // chain would name the objects whose first slot the walk reads as a binding's key.
    if !interp.is_class_object(heap, receiver) || !interp.is_recorded_behavior(heap, receiver) {
        return Ok(PrimResult::Fail);
    }
    let mut at = receiver;
    for _ in 0..256 {
        if !at.is_reference() || at == interp.nil {
            break;
        }
        let bindings = rt_slot(heap, at, class_object::CLASS_VARIABLES)?;
        if bindings.is_reference() && bindings != interp.nil {
            for i in 0..heap.len(bindings) {
                let binding = rt_slot(heap, bindings, i)?;
                if rt_slot(heap, binding, global_binding::KEY)? == key {
                    return Ok(PrimResult::Return(binding));
                }
            }
        }
        at = rt_slot(heap, at, class_object::SUPERCLASS)?;
    }
    Ok(PrimResult::Fail)
}

/// `SystemDictionary >> primRemoveKey: aSymbol` (ADR-021 C.3, C.6; §28.3, §28.6.6; slice
/// WS-A11.1): removes the globals table's entry for the Symbol under `globalAtPut`'s publication
/// protocol — the world stopped, the entries above it shifted down, the size decremented, the
/// code-modification epoch advanced — and answers the value that was bound. The
/// `global_binding` object is untouched: it keeps its value for the compiled code that holds it
/// as a literal (§28.6.6: a removed class stays reachable through its instances and methods).
/// `TransactionEffectError` inside a transaction before effect; fails into the body
/// (`KeyNotFound`) for an unbound name and for an argument that is not a Symbol.
pub fn global_remove(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    // §16.8.2 (`crate::progress`): a change of code that keeps discarding a transaction waits.
    if let Some(waits) = interp.code_change_waits(process) {
        return Ok(waits);
    }
    // ADR-035 K.2 (slice WS-MV1, the review's M1): a private primitive method changes code
    // only in the load step or for an announcing caller; elsewhere its body announces.
    if !super::code_change_permitted(interp, heap, process, call) {
        return Ok(PrimResult::Fail);
    }
    let key = call.arg(process, 0);
    if !is_symbol(interp, heap, key) {
        return Ok(PrimResult::Fail);
    }
    if process.txn.is_some() {
        return interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::TRANSACTION_EFFECT_ERROR,
            "binding modification inside a transaction (code modification, §28.3)",
        );
    }
    let stop = interp.stop_world(heap, process);
    let key = call.arg(process, 0);
    let Some(i) = global_index(interp, &stop, key)? else {
        drop(stop);
        return Ok(PrimResult::Fail);
    };
    let globals = special(&stop, interp, special_objects::GLOBALS)?;
    let keys = rt_slot(&stop, globals, globals_table::KEYS)?;
    let bindings = rt_slot(&stop, globals, globals_table::BINDINGS)?;
    let size = rt_int(&stop, globals, globals_table::SIZE)? as usize;
    let binding = rt_slot(&stop, bindings, i)?;
    let value = stop.slot(binding, global_binding::VALUE);
    let nil = interp.nil;
    for j in i + 1..size {
        let (k, b) = (stop.slot(keys, j), stop.slot(bindings, j));
        stop.set_slot(keys, j - 1, k);
        stop.set_slot(bindings, j - 1, b);
    }
    stop.set_slot(keys, size - 1, nil);
    stop.set_slot(bindings, size - 1, nil);
    stop.set_slot(globals, globals_table::SIZE, small(size as i64 - 1));
    interp.bump_code_epoch();
    drop(stop);
    Ok(PrimResult::Return(value))
}

// ======================================================================================
// The inspectors' and the baseline's primitives (ADR-021 D.3, D.7, E.1, E.4 (h); §2.1, §2.5,
// §31, §29.1; slice WS-A11.1).
// ======================================================================================

/// `IdentityObject >> objectId` (ADR-021 D.3; §2.1, §2.5; ADR-001's lazy ID; a corpus choice;
/// slice WS-A11.1): the numeric object ID of an identity object as an Integer — assigned by
/// ADR-001's side table when first observed (**observing reserves it**, §2.5: the inspector asks
/// on request only), the same ever after, stable across collections (the table is rebuilt for the
/// survivors) and across a save and restore of the image (§2.1). Never an address or a hash.
/// Fails into the body for a value (immediate or completed: no allocation identity, §2.1 — the
/// receiver of the corpus method is an `IdentityObject`, so this guards reflection), before any
/// reservation; signals `ResourceExhausted` when the identity domain is spent (§2.1:
/// "exhaustion signals allocation failure rather than wrapping or reusing IDs").
pub fn object_id(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let receiver = call.receiver(process);
    if !receiver.is_reference() || heap.branch(receiver) == Branch::Value {
        return Ok(PrimResult::Fail);
    }
    let worker = heap.worker();
    match heap.object_id(worker, receiver) {
        Ok(id) => match i64::try_from(id.raw()).ok().and_then(Oop::small_integer) {
            Some(oop) => Ok(PrimResult::Return(oop)),
            None => Err(VmError::Layout(
                "an object ID beyond the SmallInteger range",
            )),
        },
        Err(_) => interp.signal_from_primitive(
            heap,
            process,
            call,
            "ResourceExhausted",
            "the identity domain is exhausted: no object ID can be reserved (§2.1)",
        ),
    }
}

/// `RuntimeDiagnostics class >> ownerOf: anObject` (ADR-021 D.3; ADR-002 amendment; §31; slice
/// WS-A11.1): the owning domain of an object as a read-only record `{ domain. pid. actor.
/// referenceFree }` — a diagnostic, never a lifecycle fact. `domain` is `#value` for an
/// immediate or a completed value (no owner, §4.3), `#process` with the owning process's pid for
/// a process-owned region's object, `#actor` with the identity hash of the owning actor's
/// reference (what `RuntimeDiagnostics actors` shows as `referenceHash`; never a table index)
/// for an actor-owned region's, `#image` for region 0 (the boot's shared storage, the sealed
/// bindings and the forms' facilities), `#shared` for a shared region of ordinary objects
/// (§4.14.5), `#runtime` for runtime-protected metadata (classes, methods), `#readOnly` for a
/// read-only identity object (a read-only Array, a descriptor), `#escrow` and `#discarded` for a
/// unit in escrow or discarded, `#retired` for an object whose region retired with its owner;
/// never a tag, an address, a record index or a worker (§31, hook 10). `referenceFree` is the
/// header's mark of ADR-016 §2 (`isReferenceFree:`). Reading the domain takes no authority over
/// the object's contents, which are never read.
pub fn owner_of(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let object = call.arg(process, 0);
    let reference_free = heap.keeps_reference_free(object);
    let mut pid: Option<i64> = None;
    let mut actor: Option<mt_core::ActorId> = None;
    let domain: &[u8] = if !object.is_reference() || heap.branch(object) == Branch::Value {
        b"value"
    } else {
        match heap.tag(object) {
            Tag::RUNTIME => b"runtime",
            Tag::IMMUTABLE => b"readOnly",
            Tag(IMAGE_SHARED_TAG) => b"image",
            tag => {
                let tables = interp.authority.read();
                match tables.region_of_tag(tag).and_then(|r| tables.region(r)) {
                    Some(region) => match region.domain {
                        mt_authority::Domain::Process(owner) => {
                            pid = Some(Pid(owner).as_small());
                            b"process"
                        }
                        mt_authority::Domain::Actor(id) => {
                            actor = Some(id);
                            b"actor"
                        }
                        mt_authority::Domain::Shared => b"shared",
                        mt_authority::Domain::Escrow => b"escrow",
                        mt_authority::Domain::Discarded => b"discarded",
                        mt_authority::Domain::Runtime => b"runtime",
                    },
                    None => b"retired",
                }
            }
        }
    };
    // The actor's reference hash under the ledger's lock, after the tables' is released.
    let actor_hash = actor.and_then(|id| {
        interp
            .ledger
            .with_actor(id, |record| record.reference)
            .filter(|reference| reference.is_reference())
            .map(|reference| i64::from(heap.ident_hash(reference)))
    });
    let domain = interp.intern(heap, process, domain)?;
    let nil = interp.nil;
    let values = [
        domain,
        pid.map_or(nil, small),
        actor_hash.map_or(nil, small),
        interp.boolean(reference_free),
    ];
    let record = super::ownership::read_only_record(interp, heap, process, &values)?;
    Ok(PrimResult::Return(record))
}

/// `RuntimeDiagnostics class >> collections` (ADR-021 E.1, D.7; §29.1, §31; slice WS-A11.1):
/// the collection counters `Heap::collect` keeps always, as a read-only record `{ count.
/// totalMillis. maxMillis. lastLiveWords. lastRootsVisited }` — the collections so far, the
/// wall-clock time of all of them and the longest of them in milliseconds (Floats, since a pause
/// is a fraction of a millisecond), the words the survivors of the last one occupy (the live
/// heap it left) and the root slots it visited —, so that `gc_costs` and a served image
/// (`diag.collections`) read the same numbers. Diagnostics: runs inside a transaction unrolled
/// back.
///
/// Since slice WS-E11 (ADR-032 E, E.10; the System view's group C) the record goes on, the first
/// five in their places, with the collections by what asked for them — `byThreshold. byRequest.
/// byIdle. bySave. byBackstop. byLocalSpaceFull. byLayoutChange` (`mt_heap::Trigger`'s order; the last
/// the collections that gave objects new variables, §28.3) — and by their pause
/// — `pausesBelow1Ms. pauses1To10Ms. pauses10To50Ms. pauses50To100Ms. pausesFrom100Ms`
/// (`mt_heap::PAUSE_BOUNDS`) —, each set counted at every collection's end, each summing to
/// `count`.
pub fn collection_stats(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let stats = heap.stats();
    // Read before any allocation, so that no collection ends between the two readings.
    let counts = heap.collection_counts();
    let count = i64::try_from(stats.collections).unwrap_or(i64::MAX);
    let total =
        super::numbers::alloc_float(interp, heap, process, stats.total_pause.as_secs_f64() * 1e3)?;
    let mark = interp.scratch.len();
    interp.scratch.push(total);
    let max =
        super::numbers::alloc_float(interp, heap, process, stats.max_pause.as_secs_f64() * 1e3)?;
    let total = interp.scratch[mark];
    interp.scratch.truncate(mark);
    let tally = |n: u64| small(i64::try_from(n).unwrap_or(i64::MAX));
    let mut values = vec![
        small(count),
        total,
        max,
        small(i64::try_from(stats.last_live_words).unwrap_or(i64::MAX)),
        small(i64::try_from(stats.last_roots).unwrap_or(i64::MAX)),
    ];
    values.extend(counts.by_trigger.iter().map(|&n| tally(n)));
    values.extend(counts.pause_buckets.iter().map(|&n| tally(n)));
    let record = super::ownership::read_only_record(interp, heap, process, &values)?;
    Ok(PrimResult::Return(record))
}

/// `RuntimeDiagnostics class >> transferStops` (ADR-011's amendment "who else holds an object of a unit"; §31): the stops
/// in which a transfer has looked through the heap or through what everybody holds, a read-only record
/// `{ count. totalMicros. maxMicros }`.
pub fn transfer_stop_stats(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let counts = interp.world.transfer_stops.read();
    let values = counts.map(|n| small(i64::try_from(n).unwrap_or(i64::MAX)));
    let record = super::ownership::read_only_record(interp, heap, process, &values)?;
    Ok(PrimResult::Return(record))
}

/// `RuntimeDiagnostics class >> compactions` (ADR-034 B.4; §29.1, §31; slice WS-RC2): the sliding
/// compaction's readings, a read-only record `{ compactions. lastMillis. maxMillis. lastLiveWords.
/// lastMovedWords. densePrefixWords. lastThreads. setting. switches. sideTableWords }` — the
/// collections that compacted so far (counted among `collections`' count too), the last one's and
/// the longest one's pause in milliseconds (Floats; 0.0 before the first), the last one's live
/// words, the words it moved and its dense prefix in words (A.4), the threads that did any of its
/// work, the leader included (0 before the first), the session's setting (`#never`, `#auto` or
/// `#always`), `auto`'s switches so far (B.2 as the administrator's decision D116 left it: the
/// collections whose pause placed E's threshold, or the live words and the request that led the
/// round, past the copying bound, the heap's pages a compacting heap's from them until a
/// return, and one for a heap loaded so; the threshold's bound is C′ from the start), and the
/// words of the side tables' pages the heap holds now (A.3, C.5: 0 before the first compaction and
/// after they are given back). Counts only, never an address. Diagnostics: runs inside a
/// transaction unrolled back. `collections` is unchanged: its count and longest pause span both
/// methods.
pub fn compaction_stats(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let stats = heap.stats();
    let count = |n: u64| small(i64::try_from(n).unwrap_or(i64::MAX));
    let last = super::numbers::alloc_float(
        interp,
        heap,
        process,
        stats.last_compaction_pause.as_secs_f64() * 1e3,
    )?;
    let mark = interp.scratch.len();
    interp.scratch.push(last);
    let max = super::numbers::alloc_float(
        interp,
        heap,
        process,
        stats.max_compaction_pause.as_secs_f64() * 1e3,
    )?;
    interp.scratch.push(max);
    let setting = interp.intern(heap, process, heap.compaction().name().as_bytes())?;
    let (last, max) = (interp.scratch[mark], interp.scratch[mark + 1]);
    interp.scratch.truncate(mark);
    let values = [
        count(stats.compactions),
        last,
        max,
        count(stats.last_compaction_live_words),
        count(stats.last_words_moved),
        count(if stats.compactions > 0 {
            stats.last_dense_prefix_words
        } else {
            0
        }),
        count(u64::from(stats.last_compaction_threads)),
        setting,
        count(stats.compaction_switches),
        count(stats.side_table_words),
    ];
    let record = super::ownership::read_only_record(interp, heap, process, &values)?;
    Ok(PrimResult::Return(record))
}

/// `RuntimeDiagnostics class >> heap` (ADR-032 C.3, E.8, B, D.4; ADR-034 B.2; §29.1, §31; slice
/// WS-E10.2, the System reporter of the web tools): the heap now, a read-only record `{
/// ceilingWords. fixedWords. thresholdWords. carvedWords. touchedWords. lastMillis. elapsedMillis.
/// copyThreads. breakEvenWords. switched. copyThreadsMaximum }` — the ceiling in words
/// (`--heap-limit`, or the default; `nil` under `--heap-fixed` and for a heap without one), the
/// fixed heap (`--heap-fixed`; `nil` otherwise), the logical threshold (the live words and the
/// budget the rule placed above them, `SharedHeap::capacity_words`), the active semispace's carved
/// words (its bump pointer), the words both semispaces have had touched or are planned to be
/// touched ahead, as B.2's test counts them (`touched_words`; the side tables apart, in
/// `compactions`), the last collection's pause in milliseconds (a Float; 0.0 before the first), the
/// session's wall time so far in milliseconds (the scheduler's monotonic clock since its creation,
/// against which the pauses' share is read), the most threads a collection copies with now and V₀
/// in force (the start's, or the run-time setting's, `SharedHeap::copy_threads`), whether `auto`
/// has switched (B.2), and the most copy threads a run-time setting takes, the processors the
/// process may use less one (`SharedHeap::copy_threads_maximum`). Counts only, never an address.
/// Diagnostics: runs inside a transaction unrolled back.
pub fn heap_stats(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let stats = heap.stats();
    let count = |n: usize| small(i64::try_from(n).unwrap_or(i64::MAX));
    let last =
        super::numbers::alloc_float(interp, heap, process, stats.last_pause.as_secs_f64() * 1e3)?;
    let mark = interp.scratch.len();
    interp.scratch.push(last);
    let config = heap.config();
    let ceiling = match (config.fixed_words, config.ceiling_words) {
        (None, Some(ceiling)) => count(ceiling),
        _ => interp.nil,
    };
    let fixed = config.fixed_words.map_or(interp.nil, count);
    let elapsed = interp.sched.level0_nanos() / 1_000_000;
    let values = [
        ceiling,
        fixed,
        count(heap.capacity_words()),
        count(heap.used_words()),
        count(heap.touched_words()),
        interp.scratch[mark],
        small(i64::try_from(elapsed).unwrap_or(i64::MAX)),
        small(i64::from(heap.copy_threads())),
        count(heap.copy_break_even_words()),
        interp.boolean(heap.is_switched()),
        small(i64::from(heap.copy_threads_maximum())),
    ];
    interp.scratch.truncate(mark);
    let record = super::ownership::read_only_record(interp, heap, process, &values)?;
    Ok(PrimResult::Return(record))
}

/// `RuntimeDiagnostics class >> idleTrigger` (ADR-032 E.10; §29.1, §31; slice WS-K92, the
/// review's S2): the idle trigger's counts, a read-only record `{ on. collections. waits.
/// backstops. backstopWaits. unworthy. unfit. pendingTurns. deferred. lastPredictedMicros.
/// lastMicros. longestPredictedMicros. longestMicros }` — whether the trigger is on (`--gc-idle`,
/// `MANYTALK_GC_IDLE`, the command's default); its collections and those a process waited for
/// (became runnable, its sleep's deadline passed, or its worker turned busy, during the stop); the
/// backstop's compactions and their waits; the quiet gaps it declined, not worthwhile, the
/// predicted pause past the bound, an actor's turn pending; the decisions a timer due within the
/// predicted pause put off; the last idle collection's predicted pause and pause and the longest
/// one's, in microseconds (an idle collection of a small heap takes a fraction of a millisecond).
/// All 0 with the trigger off (`Scheduler::idle_report`). Counts only. Diagnostics: runs inside a
/// transaction unrolled back.
pub fn idle_trigger_stats(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let report = interp.sched.idle_report();
    let count = |n: u64| small(i64::try_from(n).unwrap_or(i64::MAX));
    let micros = |d: std::time::Duration| small(i64::try_from(d.as_micros()).unwrap_or(i64::MAX));
    let values = [
        interp.boolean(interp.sched.idle_setting().is_some()),
        count(report.collections),
        count(report.waits),
        count(report.backstops),
        count(report.backstop_waits),
        count(report.unworthy),
        count(report.unfit),
        count(report.pending_turns),
        count(report.deferred),
        micros(report.last_predicted),
        micros(report.last_actual),
        micros(report.longest_predicted),
        micros(report.longest_actual),
    ];
    let record = super::ownership::read_only_record(interp, heap, process, &values)?;
    Ok(PrimResult::Return(record))
}

/// `RuntimeDiagnostics class >> lowSpace` (ADR-032 E.11.4 part 1; §29.1, §31; slice WS-LS1): the
/// heap's low-space levels, a read-only record `{ state. signals. episodes. criticals. liveWords.
/// boundWords. roomWords. lowestRoomWords. inRow. sinceMillis. waiting. changes. enteredAt.
/// criticalAt }` — `#normal`, `#low` or `#critical`; the signals (entries into either level), the
/// episodes and the entries into critical so far; the last global collection's live words, the
/// bound it read and the room between them; the least room since the episode began; the critical
/// row's length; the episode's age in wall-clock milliseconds (0 when normal; a diagnostic that
/// differs between runs of a seed); the processes waiting in `awaitLowSpaceAfter:`; the level
/// changes, entries and exits; and, appended by the slice, the heap's collection count at the last
/// entry into low space and into critical (0 for none). A heap without a ceiling or a fixed size
/// has no bound: every element 0, `#normal`. Counts only. Diagnostics: runs inside a transaction
/// unrolled back.
pub fn low_space_stats(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let r = heap.low_space();
    let state = interp.intern(heap, process, r.state.name().as_bytes())?;
    let count = |n: u64| small(i64::try_from(n).unwrap_or(i64::MAX));
    let words = |n: usize| small(i64::try_from(n).unwrap_or(i64::MAX));
    let values = [
        state,
        count(r.signals),
        count(r.episodes),
        count(r.criticals),
        words(r.live_words),
        words(r.bound_words),
        words(r.room_words),
        words(r.lowest_room_words),
        count(u64::from(r.in_row)),
        count(r.since_millis),
        count(interp.sched.low_space_waiting()),
        count(r.changes),
        count(r.entered_at),
        count(r.critical_at),
    ];
    let record = super::ownership::read_only_record(interp, heap, process, &values)?;
    Ok(PrimResult::Return(record))
}

/// `RuntimeDiagnostics class >> localSpace` (ADR-037; §29.1, §31; slice WS-Y3, the brief's item
/// 11): the process-local young space's counters, a read-only record `{ on. budgetWords. objects.
/// words. collections. collectionNanos. longestNanos. markedWords. walks. escapedObjects.
/// escapedWords. largestWalk. crossings. freezeBound. freezeFootprint. freezeAttempt.
/// freezePrimitive. freezeNative. freezeOverflow. freezeReflection. frozenWords. chunksCarved.
/// chunkWordsCarved. chunksReused. domains. domainsEnded. stops. stopChunkWords. spaceFull.
/// foreign. violations. carvedWords }` — whether the session engaged it (`--low-latency`), its
/// budget, then `mt_heap::LocalCounters::pairs`' counts in their order: the footprint bound's
/// freezes apart (D193 (6)). All 0 without the switch. Counts only.
///
/// Since slice WS-Y4 (the System view's group B) appended, the earlier elements in their places:
/// `stopWords. slowCollections. framesRead. liveBoundWords. footprintBoundWords. sizeCutWords.
/// frozenPendingWords. poolWords`, the words the route left global by reason (`globalAttempt.
/// globalExecution. globalTag. globalDetached. globalBlocked. globalFormat. globalClass.
/// globalSize. globalFull`) and `topRows`, the `Freeze` rows that froze the most — an Array of
/// read-only `{ row. freezes }`, the row's name a Symbol, at most `mt_heap::TOP_ROWS`, most first.
pub fn local_space_stats(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let counters = heap.local_counters();
    let mark = interp.scratch.len();
    // The top rows' records first, each held in the scratch holder across the next allocation.
    for &(row, freezes) in &counters.top_rows {
        let name = interp.intern(heap, process, row.as_bytes())?;
        let count = small(i64::try_from(freezes).unwrap_or(i64::MAX));
        let record = super::ownership::read_only_record(interp, heap, process, &[name, count])?;
        interp.scratch.push(record);
    }
    let rows: Vec<Oop> = interp.scratch[mark..].to_vec();
    let rows = super::ownership::read_only_record(interp, heap, process, &rows)?;
    interp.scratch.truncate(mark);
    let mut values = vec![interp.boolean(counters.engaged)];
    values.extend(
        counters
            .pairs()
            .into_iter()
            .map(|(_, n)| small(i64::try_from(n).unwrap_or(i64::MAX))),
    );
    values.push(rows);
    let record = super::ownership::read_only_record(interp, heap, process, &values)?;
    Ok(PrimResult::Return(record))
}

/// `RuntimeDiagnostics class >> transactions` (ADR-019 N as amended by slice WS-E11; §31, the
/// System view's group D): the session's transaction totals, a read-only record `{ commits.
/// retries. conflicts. waits. aborts. abortsByException. abortsByCancellation. abortsByExhaustion
/// }` — the outer attempts committed; those rolled back to their retry point, and of them those
/// that waited for nothing beyond the backoff (a conflict) and those that waited for a grant or a
/// pending state; the aborts in all and by a crossing exception, a cancellation (inside the attempt
/// or delivered at its retry point) and a witness exhaustion; the retries and the aborts their
/// parts' sums, each part loaded once (`crate::transactions::TxCounters`, every worker's summed).
/// Counted where an attempt ends, never per access. Counts only. Diagnostics: runs inside a
/// transaction unrolled back — its own attempt, not ended yet, is in no count.
pub fn transaction_stats(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let values = interp
        .world
        .tx_counters()
        .snapshot()
        .map(|n| small(i64::try_from(n).unwrap_or(i64::MAX)));
    let record = super::ownership::read_only_record(interp, heap, process, &values)?;
    Ok(PrimResult::Return(record))
}

/// `RuntimeDiagnostics class >> jit` (ADR-036 A.4, B.1, E.5 as amended by slice WS-E11; §31, the
/// System view's group D): the JIT's reading, a read-only record `{ setting. entries. compiled.
/// compiledBytes. usedBytes. budgetBytes. limitBytes. flushes. grows. full. exits }` — the
/// session's setting (`#off`, `#on`, `#stress`: `--jit`, `MANYTALK_JIT_STRESS=exit`); the code
/// table's entries now (a method in a mode each, compiled, refused or waiting), those with code
/// and that code's bytes; the region's bytes published above its trampolines, its size now and
/// the size it grows up to (`--jit-code-limit`); its flushes and growths so far; whether it is
/// full, waiting for its payback; and the exits from compiled code to the interpreter by cause,
/// an Array of read-only `{ cause. count }` (the cause a Symbol, `mt_jit::EXIT_NAMES` but `none`)
/// only while `MANYTALK_JIT_STATS` merges every quantum's counts (`crate::jit::peek_totals`), `nil`
/// otherwise — an exit is counted in its worker's own record and merged nowhere else, so the
/// reading adds no count on the exit path. Without a code region (`--jit off`, the reference
/// executor's sessions, Level 0's) every count 0 and `full` false. Counts only, never an address
/// or a method. Diagnostics: runs inside a transaction unrolled back.
pub fn jit_stats(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let count = |n: u64| small(i64::try_from(n).unwrap_or(i64::MAX));
    let setting = match interp.world.jit_setting() {
        crate::JIT_ON => "on",
        crate::JIT_STRESS => "stress",
        _ => "off",
    };
    let mark = interp.scratch.len();
    let setting = interp.intern(heap, process, setting.as_bytes())?;
    interp.scratch.push(setting);
    // The exits' records first, each held in the scratch holder across the next allocation.
    let totals = crate::jit::peek_totals();
    if let Some(totals) = &totals {
        for (name, &n) in mt_jit::EXIT_NAMES.iter().zip(totals.exits.iter()).skip(1) {
            let cause = interp.intern(heap, process, name.as_bytes())?;
            let record =
                super::ownership::read_only_record(interp, heap, process, &[cause, count(n)])?;
            interp.scratch.push(record);
        }
    }
    let exits = if totals.is_some() {
        let rows: Vec<Oop> = interp.scratch[mark + 1..].to_vec();
        super::ownership::read_only_record(interp, heap, process, &rows)?
    } else {
        interp.nil
    };
    let setting = interp.scratch[mark];
    interp.scratch.truncate(mark);
    let region = interp.world.jit_region().map(std::sync::Arc::clone);
    let (census, limit, flushes, grows, full) = match &region {
        Some(region) => (
            region.census(|_| true),
            region.limit(),
            region.flushes(),
            region.grows(),
            region.full(),
        ),
        None => (mt_jit::Census::default(), 0, 0, 0, false),
    };
    let values = [
        setting,
        count(census.entries as u64),
        count(census.live_entries as u64),
        count(census.live_bytes as u64),
        count(census.used as u64),
        count(census.size as u64),
        count(limit as u64),
        count(flushes),
        count(u64::from(grows)),
        interp.boolean(full),
        exits,
    ];
    let record = super::ownership::read_only_record(interp, heap, process, &values)?;
    Ok(PrimResult::Return(record))
}

/// `RuntimeDiagnostics class >> methodCache` (ADR-039 C.2, I; §31; slice WS-M2): the method cache
/// of the worker that asks, a read-only record `{ sets. fixed. methods }` — its sets of two entries
/// in force, whether `--method-cache-sets` or its variable fixed them for the session, and the
/// image's methods as the session counts them, from which the default size follows
/// (`crate::method_cache_sets_for`), a worker resizing its own cache at its first miss after a
/// collection that found them doubled. Counts only. Diagnostics: runs inside a transaction
/// unrolled back.
pub fn method_cache_stats(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let count = |n: usize| small(i64::try_from(n).unwrap_or(i64::MAX));
    let values = [
        count(interp.method_cache().sets()),
        interp.boolean(interp.method_cache().is_fixed()),
        count(interp.world.image_methods()),
    ];
    let record = super::ownership::read_only_record(interp, heap, process, &values)?;
    Ok(PrimResult::Return(record))
}

/// `RuntimeDiagnostics class >> frozenCode` (ADR-033 stage C, H.1; §29.1, §31; slice WS-FC1): the
/// frozen code region the session's load formed, a read-only record `{ setting. words. objects.
/// outwardSlots. formMillis. loadMillis. reforms. declined. reclaimedWords. foldedWords. lastReform
/// }` — `#on` where the load formed it (`manytalk --gc-frozen-code on`, or
/// `MANYTALK_GC_FROZEN_CODE=on`; on Windows since slice WS-FC2) and `#off` otherwise
/// (`--gc-frozen-code off`, the opt-out — the region is on by default since slice WS-FC4 —); the
/// region's words and
/// objects as they stand (G.1's selection at the load, changed by each re-form since slice WS-FC3);
/// the outward list's slots, the region's slots that refer out of it, which every collection
/// visits as roots (G.3); the milliseconds the region itself cost the load — the rule's walk and
/// the layout, the outward list and the region's `IdTable` entries —; and the milliseconds the
/// whole image load took, the reservation and the relocation copy among them, at either setting
/// (both Floats; the review of slice WS-FC1, m2). **The re-forms** (G.7, H.9; slice WS-FC3): how
/// many ran (`RuntimeDiagnostics collectCodeGarbage`, a ceiling's pressure), how many a trigger
/// asked for and B.2's test declined, the words they reclaimed and folded in all, and the last
/// one's read-only `{ pauseMillis. markMillis. selectMillis. slideMillis. foldMillis. copyMillis }`
/// (Floats, all 0.0 before the first). Under `#off` every count 0 and `formMillis` 0.0. Counts
/// only, never an address. Diagnostics: runs
/// inside a transaction unrolled back.
pub fn frozen_code_stats(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let region = heap.frozen_code();
    let reforms = region.reforms;
    let count = |n: u64| small(i64::try_from(n).unwrap_or(i64::MAX));
    let mark = interp.scratch.len();
    let [mark_ns, select_ns, slide_ns, fold_ns, copy_ns] = reforms.last_phases_nanos;
    let nanos = [
        region.form_nanos,
        region.load_nanos,
        reforms.last_pause_nanos,
        mark_ns,
        select_ns,
        slide_ns,
        fold_ns,
        copy_ns,
    ];
    for nanos in nanos {
        let millis = super::numbers::alloc_float(interp, heap, process, nanos as f64 / 1e6);
        let millis = match millis {
            Ok(millis) => millis,
            Err(e) => {
                interp.scratch.truncate(mark);
                return Err(e);
            }
        };
        interp.scratch.push(millis);
    }
    let phases: Vec<Oop> = interp.scratch[mark + 2..mark + 8].to_vec();
    let last = match super::ownership::read_only_record(interp, heap, process, &phases) {
        Ok(last) => last,
        Err(e) => {
            interp.scratch.truncate(mark);
            return Err(e);
        }
    };
    interp.scratch.push(last);
    let setting = interp.intern(heap, process, if region.formed { b"on" } else { b"off" });
    let (form, load, last) = (
        interp.scratch[mark],
        interp.scratch[mark + 1],
        interp.scratch[mark + 8],
    );
    interp.scratch.truncate(mark);
    let setting = setting?;
    let values = [
        setting,
        count(region.words as u64),
        count(region.objects as u64),
        count(region.outward_slots as u64),
        form,
        load,
        count(reforms.count),
        count(reforms.declined),
        count(reforms.reclaimed_words),
        count(reforms.folded_words),
        last,
    ];
    let record = super::ownership::read_only_record(interp, heap, process, &values)?;
    Ok(PrimResult::Return(record))
}

/// `RuntimeDiagnostics class >> seed` (ADR-011 A.1; §31; slice WS-E10.2): the seed of the
/// scheduler — `manytalk --seed N`, 1 by default, the seed of the test's current repetition under
/// `--seeds` —, from which the reference executor draws every scheduling decision; under the
/// parallel executor only a label of the repetition. An Integer. Diagnostics.
pub fn scheduler_seed(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    // `--seed` takes any u64: since slice WS-L1a a seed beyond the SmallIntegers is answered as
    // a LargeInteger (it failed into the body, and `TestCase`'s seeding with every test).
    let seed = interp.sched.seed();
    Ok(PrimResult::Return(
        match i64::try_from(seed).ok().and_then(Oop::small_integer) {
            Some(small) => small,
            None => super::numbers::alloc_integer(
                interp,
                heap,
                process,
                &mt_values::Integer::from_u64(seed),
            )?,
        },
    ))
}

/// `RuntimeDiagnostics class >> copyThreads: anInteger` (ADR-032 B, D.4 as amended by slice
/// WS-E10.2; §31): sets the most threads a collection copies with, `--gc-threads N`'s meaning —
/// V₀'s rule off, every collection at most `anInteger` threads, the leader included — from the next
/// collection on, and answers the count it replaced. The world is stopped for the change, so that
/// no collection is under way (a collection is a round of the same handshake); after the stop the
/// heap creates the copy threads a higher count needs, where it creates copy threads at all (past
/// 32 MiB live, B.4), placed as the pool places every copy thread, and a lower count leaves the
/// threads beyond it parked: a round wakes only the seats it needs. The knee and V₀ the start found
/// stay in `copyThreads`; `heap` reports the count in force. Fails into the body for an argument
/// that is not an Integer from 1 to 4 096 (`InvalidArgument`); signals `InvalidArgument` naming the
/// reason for a count above the processors the process may use less one but the start's (the
/// review's m2), under the reference executor with a Level 0 form, where every copy stays at one
/// thread so that a seed repeats (ADR-032 question 2's scope), and for the oracle's serial copy.
/// The switch of `auto` is decided again, the copying bound moving with the count. Diagnostics:
/// inside a transaction never rolled back, as `collectGarbage`.
pub fn copy_threads_set(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let Some(threads) = call
        .arg(process, 0)
        .small_integer_value()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| (1..=mt_heap::MAX_COPY_THREADS).contains(n))
    else {
        return Ok(PrimResult::Fail);
    };
    let result = {
        let mut stop = interp.stop_world(heap, process);
        stop.set_copy_threads(threads)
    };
    match result {
        Ok(previous) => {
            heap.prepare_copy_threads();
            Ok(PrimResult::Return(small(i64::from(previous))))
        }
        Err(refused) => interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::INVALID_ARGUMENT,
            &refused.to_string(),
        ),
    }
}

/// `RuntimeDiagnostics class >> compactionSetting: aSymbol` (ADR-034 B.1 as amended by slice
/// WS-E10.2; §31): sets which full collections compact — `#auto`, `#always` or `#never`,
/// `--gc-compact`'s words — from the next collection's start on, and answers the setting it
/// replaced. The world is stopped for the change, so that no pause is under way. `auto` and
/// `always` are taken both ways, `auto`'s switch kept consistent
/// (`mt_heap::WorldStop::set_compaction`); `never` only where the copy fits — refused while `auto`
/// has switched, with the threshold past the copying bound, with the ceiling below twice the live
/// words (C.3) or where B.2's test fails at the threshold —, the refusal `InvalidArgument` naming
/// why, before any change. Fails into the body for any other argument. `compactions` reports the
/// setting in force. Diagnostics, as `copyThreads:`.
pub fn compaction_set(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    call: &PrimCall,
) -> Out {
    let argument = call.arg(process, 0);
    let Some(setting) = is_completed_symbol(interp, heap, argument)
        .then(|| mt_heap::Compaction::parse(&String::from_utf8_lossy(heap.bytes(argument))))
        .flatten()
    else {
        return Ok(PrimResult::Fail);
    };
    let result = {
        let mut stop = interp.stop_world(heap, process);
        stop.set_compaction(setting)
    };
    match result {
        Ok(previous) => {
            let previous = interp.intern(heap, process, previous.name().as_bytes())?;
            Ok(PrimResult::Return(previous))
        }
        Err(refused) => interp.signal_from_primitive(
            heap,
            process,
            call,
            global_names::INVALID_ARGUMENT,
            &refused.to_string(),
        ),
    }
}

/// `RuntimeDiagnostics class >> copyThreads` (ADR-032 B, D.3 to D.6; §31; slice WS-R1P.4): the copy
/// threads as the session's start chose them and as the collections used them, a read-only record
/// `{ knee. breakEvenWords. placement. countUpMicros. ended. steps. lastThreads. lastPlanned.
/// observed. lastSlowdownPermille. mismatch }` — the most threads a collection copies with (the
/// count-up's knee, `--gc-threads`' count, 1 under the reference executor with a Level 0 form), the
/// break-even volume V₀ in words (0 without a count-up: every collection at the knee), the copy
/// threads' placement (`#compact`, `#spread` or `#none`), the count-up's wall time in microseconds
/// and why it ended (`#knee`, `#cores`, `#budget`, `#noBreakEven`, `#oneCore`, `#refused`; both
/// `nil` without a count-up), its steps as an Array of read-only `{ threads. words. nanos }` (the
/// scratch heap's copy beyond the caches at each thread count, two threads first: D95), the threads
/// that copied the last collection and those it was offered, and the observer's (D.5): the full
/// collections over 64 MiB live it compared, the last one's slowdown against the count-up in per
/// mille (`nil` before one) and whether it reports a mismatch (at least 4 of the last 8 observed
/// collections past `mt_heap::count_up::OBSERVER_FACTOR`, 2 500 per mille since slice WS-P9.1),
/// and since slice WS-LS2 (RV-K99's nit; ADR-032 A.3) a twelfth, `refusedClaims`, the jobs that
/// found the copy threads' job slot holding another job's — a second heap sharing the threads —
/// and ran without helpers (`mt_heap::SharedHeap::job_slot_refusals`). Counts only, never an
/// address or a worker. Diagnostics.
///
/// **The probe** (the owner's decision D108; slice WS-R1P.9): in the measuring build
/// `count-up-knobs` under `MANYTALK_GC_PROBE=1` the record has a thirteenth field (the twelfth
/// before slice WS-LS2), a read-only `{
/// inUse. armed. ended. probes. passed }` — the count in use (the knee until a probe was kept),
/// the step the next eligible full collection probes (0 when none is armed), whether the probe
/// has ended for the session, an Array of read-only `{ collection. threads. joined. liveWords.
/// nanos. baseCollection. baseThreads. baseLiveWords. baseNanos. gainPermille. outcome }`, one a
/// probe, the outcome `#kept`, `#back` or `#void`, and the observed collections passed over,
/// neither probe nor comparison, for an open attempt's chunk (`mt_heap::count_up::GcProbe`).
/// Without the variable, and in the shipped build, twelve fields as above; with it the corpus's
/// twelve-field pin (`InspectorPrimitivesTest`) fails, as documented.
pub fn copy_thread_stats(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let stats = heap.stats();
    let count_up = heap.count_up().cloned();
    let placement = heap
        .copy_placement()
        .map_or(b"none".as_slice(), |p| p.placement().name().as_bytes());
    let count = |n: u64| small(i64::try_from(n).unwrap_or(i64::MAX));
    let knee = match &count_up {
        Some(result) => result.knee as u64,
        None => u64::from(heap.config().copy_threads.max(1)),
    };
    let break_even = heap.config().copy_break_even_words as u64;
    let steps: Vec<[u64; 3]> = count_up
        .as_ref()
        .map(|result| {
            result
                .steps
                .iter()
                .map(|r| [r.threads as u64, r.words, r.nanos])
                .collect()
        })
        .unwrap_or_default();
    let mark = interp.scratch.len();
    let array = interp.new_array(heap, process, steps.len())?;
    interp.scratch.push(array);
    for (i, step) in steps.iter().enumerate() {
        let record = super::ownership::read_only_record(
            interp,
            heap,
            process,
            &[count(step[0]), count(step[1]), count(step[2])],
        )?;
        rt_set_slot(heap, interp.scratch[mark], i, record)?;
    }
    heap.set_tag(interp.scratch[mark], Tag::VALUE);
    let placement = interp.intern(heap, process, placement)?;
    interp.scratch.push(placement);
    // D108 (measuring build `count-up-knobs`): the probe's record, on the scratch stack.
    #[cfg(feature = "count-up-knobs")]
    let probed = match heap.probe() {
        Some(probe) => {
            let record = probe_record(interp, heap, process, &probe, knee)?;
            interp.scratch.push(record);
            true
        }
        None => false,
    };
    let ended = match &count_up {
        Some(result) => interp.intern(heap, process, result.ended.name().as_bytes())?,
        None => interp.nil,
    };
    let nil = interp.nil;
    let values = [
        count(knee),
        count(break_even),
        interp.scratch[mark + 1],
        count_up.as_ref().map_or(nil, |result| {
            count(u64::try_from(result.elapsed.as_micros()).unwrap_or(u64::MAX))
        }),
        ended,
        interp.scratch[mark],
        count(u64::from(stats.last_copy_threads)),
        count(u64::from(stats.last_planned_threads)),
        count(stats.observed),
        if stats.observed > 0 {
            count(u64::from(stats.last_slowdown_permille))
        } else {
            nil
        },
        interp.boolean(stats.copy_mismatch),
        // RV-K99's nit (slice WS-LS2): the job slot's refused claims.
        count(heap.job_slot_refusals()),
    ];
    // D108 (measuring build): the probe's thirteenth field, built before the values were read.
    #[cfg(feature = "count-up-knobs")]
    let values = {
        let mut values = values.to_vec();
        if probed {
            values.push(interp.scratch[mark + 2]);
        }
        values
    };
    interp.scratch.truncate(mark);
    let record = super::ownership::read_only_record(interp, heap, process, &values)?;
    Ok(PrimResult::Return(record))
}

/// `copyThreads`' thirteenth field in the measuring build `count-up-knobs` (D108; slice WS-R1P.9;
/// [`copy_thread_stats`]): `{ inUse. armed. ended. probes. passed }`, the probes an Array of
/// read-only records, every part held on the interpreter's scratch stack while the next is
/// allocated.
#[cfg(feature = "count-up-knobs")]
fn probe_record(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    probe: &mt_heap::count_up::GcProbe,
    knee: u64,
) -> Result<Oop, VmError> {
    let count = |n: u64| small(i64::try_from(n).unwrap_or(i64::MAX));
    let readings = probe.readings();
    let at = interp.scratch.len();
    let array = interp.new_array(heap, process, readings.len())?;
    interp.scratch.push(array);
    for (i, r) in readings.iter().enumerate() {
        let outcome = interp.intern(heap, process, r.outcome.name().as_bytes())?;
        interp.scratch.push(outcome);
        let fields = [
            count(r.collection),
            count(u64::from(r.threads)),
            count(u64::from(r.joined)),
            count(r.live_words),
            count(r.nanos),
            count(r.base_collection),
            count(u64::from(r.base_threads)),
            count(r.base_live_words),
            count(r.base_nanos),
            count(u64::from(r.gain_permille)),
            interp.scratch[at + 1],
        ];
        let record = super::ownership::read_only_record(interp, heap, process, &fields)?;
        rt_set_slot(heap, interp.scratch[at], i, record)?;
        interp.scratch.truncate(at + 1);
    }
    heap.set_tag(interp.scratch[at], Tag::VALUE);
    let knee = usize::try_from(knee).unwrap_or(usize::MAX);
    let fields = [
        count(probe.in_use(knee) as u64),
        count(probe.armed().map_or(0, |s| s as u64)),
        interp.boolean(probe.ended()),
        interp.scratch[at],
        count(probe.passed()),
    ];
    let record = super::ownership::read_only_record(interp, heap, process, &fields)?;
    interp.scratch.truncate(at);
    Ok(record)
}

/// `RuntimeDiagnostics class >> tagBudget` (ADR-021 E.4 (h); ADR-018 A.7, D.2, G.3; §31; slice
/// WS-A11.1): the tag budget as a read-only record `{ issued. retired. credits. remaining.
/// reissued }` — the subdivision tags this image lineage has issued (a reissued tag counted again
/// at each issue), how many of those issues retired (issued, without a live subdivision: their
/// regions went with their owners), the tag credits admissions hold, the tags still available to
/// new credits and creations, and since slice WS-A12.3 the tags the session's full collections
/// returned to the budget, the retired tags their census proved no live object carries (ADR-022
/// J row 5) —, from which the baseline computes the horizon of a workload: the longest interval
/// between two full collections the workload's rate allows (the owner's decision D37, question
/// 10). Counting only.
pub fn tag_budget(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let (budget, live) = {
        let tables = interp.authority.read();
        (tables.tag_budget(), tables.subdivision_count())
    };
    let issued = i64::try_from(budget.issued).unwrap_or(i64::MAX);
    let retired = issued.saturating_sub(i64::try_from(live).unwrap_or(0));
    let values = [
        small(issued),
        small(retired.max(0)),
        small(i64::from(budget.credits)),
        small(i64::from(budget.available())),
        small(i64::try_from(budget.reissued).unwrap_or(i64::MAX)),
    ];
    let record = super::ownership::read_only_record(interp, heap, process, &values)?;
    Ok(PrimResult::Return(record))
}

/// `RuntimeDiagnostics class >> weakReferences` (ADR-023 D.5; §31; slice WS-W2.1): the session's
/// weak-reference counts as a read-only record `{ cleared. ephemeronsCleared. symbolsDropped.
/// actorsCollected }` — the weak slots the collections cleared because nothing else reached their
/// referent (`mt_heap::GcStats::weak_refs_cleared`, the runtime's own tables included); since
/// slice WS-W2.2 the ephemerons cleared, key and value part together, because nothing but
/// ephemerons' value parts reached their key (`mt_heap::GcStats::ephemerons_cleared`, D.1); since
/// slice WS-W2.3 the Symbols the collections dropped from the symbol table because nothing else
/// reached them (`GcStats::symbols_dropped`, D.3) and the idle actors a collection reclaimed
/// because nothing reached their reference (`Ledger::collected_actors`, D.4), which
/// `actorCounts`' reclaimed counts too — the actors' ephemeron roots are the ledger's, which
/// `ephemerons_cleared` does not count. Counts only, never a referent: diagnostics (§21.6),
/// outside the refinement guarantee and outside replay (§32.6); runs inside a transaction unrolled
/// back, and is a guard under restricted Level 0.
pub fn weak_stats(
    interp: &mut Interpreter,
    heap: &mut Heap,
    process: &mut Process,
    _: &PrimCall,
) -> Out {
    let stats = heap.stats();
    let count = |n: u64| small(i64::try_from(n).unwrap_or(i64::MAX));
    let values = [
        count(stats.weak_refs_cleared),
        count(stats.ephemerons_cleared),
        count(stats.symbols_dropped),
        count(interp.ledger.collected_actors()),
    ];
    let record = super::ownership::read_only_record(interp, heap, process, &values)?;
    Ok(PrimResult::Return(record))
}

#[cfg(test)]
mod tests {
    /// The run-time definition's twin of ADR-023 A.6's list (slices WS-W1.1 and WS-K93, D190 (4)):
    /// the same names, in the same order, with the Tonel reader's texts word for word.
    #[test]
    fn the_unsubclassable_classes_are_the_tonel_readers() {
        let names: Vec<&str> = super::UNSUBCLASSABLE_CLASSES
            .iter()
            .map(|(name, _)| *name)
            .collect();
        assert_eq!(names, mt_syntax::tonel::UNSUBCLASSABLE_CLASSES);
        for (name, text) in super::UNSUBCLASSABLE_CLASSES {
            assert_eq!(
                mt_syntax::tonel::unsubclassable_message(name).as_deref(),
                Some(text),
                "{name}"
            );
        }
    }
}
